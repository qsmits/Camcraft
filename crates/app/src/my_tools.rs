//! Flow v2 slice 35: "My tools", the user's own tool library: one
//! `camcraft-tools` file (`tool_library`, the format that Export writes) in
//! the user data folder. A tool goes in with all that its document states of
//! it: its cutting data, its holder or body, its drawn cutter and its
//! component stack. The file states no tool number of a job. An edit is
//! planned in an empty world through the same export and import that a user
//! runs, so the format has one writer and one reader, and it is written
//! whole or not at all. Nothing here touches a document or its history.
//! Provenance: our own store over our own format, the folder order of the
//! user machines folder (`machine::store`); no HSMWorks material involved.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use flecs_ecs::prelude::World;

use crate::commands::{History, ImportTools};
use crate::file_change::alone;
use crate::machine::store::write_atomic;
use crate::tool_library::{EXTENSION, LibraryTool, export_tool_library, parse_tool_library};
use crate::tools::Tool;

/// The override: an absolute folder for the user's tool library.
pub const ENV_VAR: &str = "CAMCRAFT_TOOLS";

/// The user tools folder from an environment lookup, for the named platform.
/// `None`: no home to put one in.
#[must_use]
pub fn user_dir_for(os: &str, get: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let abs = |k: &str| get(k).map(PathBuf::from).filter(|p| p.is_absolute());
    if let Some(dir) = abs(ENV_VAR) {
        return Some(dir);
    }
    let data = match os {
        "windows" => abs("APPDATA"),
        "macos" => abs("HOME").map(|h| h.join("Library").join("Application Support")),
        _ => abs("XDG_DATA_HOME").or_else(|| abs("HOME").map(|h| h.join(".local").join("share"))),
    }?;
    Some(data.join("camcraft").join("tools"))
}

/// The user tools folder for this process.
#[must_use]
pub fn user_dir() -> Option<PathBuf> {
    user_dir_for(std::env::consts::OS, |k| std::env::var_os(k))
}

/// The library file in `dir`.
#[must_use]
pub fn library_path(dir: &Path) -> PathBuf {
    dir.join(format!("my-tools.{EXTENSION}"))
}

/// The tools of the file. A file that does not exist yet holds none; a file
/// that does not read is refused by name, and never written over.
pub fn load(path: &Path) -> Result<Vec<LibraryTool>, String> {
    read(path, false).map(|(tools, _)| tools)
}

/// Show each readable tool even if another row is broken. Never use this
/// partial list for edits. Those reload the entire library strictly.
pub fn browse(path: &Path) -> Result<(Vec<LibraryTool>, Option<String>), String> {
    read(path, true)
}

fn read(path: &Path, recover: bool) -> Result<(Vec<LibraryTool>, Option<String>), String> {
    match std::fs::read_to_string(path) {
        Ok(text) => crate::tool_library::read::read(&text, recover).map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok((Vec::new(), None)),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

/// Write `tools` as the whole file. A library with no tool has no file.
fn save(path: &Path, tools: Vec<LibraryTool>) -> Result<(), String> {
    if tools.is_empty() {
        return match std::fs::remove_file(path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", path.display())),
            _ => Ok(()),
        };
    }
    let count = tools.len();
    let scratch = crate::world::new_world();
    // A number belongs to a job: the empty world gives each tool a free one,
    // and no number of a job reaches the file's reader as a wish.
    let tools = tools.into_iter().map(|t| LibraryTool { number: None, ..t }).collect();
    let import = ImportTools::new(&scratch, tools).map_err(|e| e.to_string())?;
    History::default().execute(&scratch, import);
    let text = export_tool_library(&scratch)?;
    // What the file will give back is checked before it takes the old one's place.
    let read = parse_tool_library(&text)?;
    if read.len() != count {
        return Err(format!("{} of {count} tools would be kept; nothing is written", read.len()));
    }
    write_atomic(path, &text).map_err(|e| e.to_string())
}

/// `name`, or the first "name (2)", "name (3)"... that `tools` does not hold.
pub fn free_name(tools: &[LibraryTool], name: &str) -> Result<String, String> {
    let taken = |n: &str| tools.iter().any(|t| t.name == n);
    if !taken(name) {
        return Ok(name.to_owned());
    }
    (2..10_000).map(|k| format!("{name} ({k})")).find(|n| !taken(n)).ok_or_else(|| format!("My tools has no free name for another '{name}'"))
}

/// Put a copy of the document's tool `name` into the file. A name that the
/// file holds gets a number, so no tool is ever replaced. Returns the name
/// that the copy has.
pub fn add_from(world: &World, name: &str, path: &Path) -> Result<String, String> {
    let all = parse_tool_library(&export_tool_library(world)?)?;
    let tool = all.into_iter().find(|t| t.name == name).ok_or_else(|| format!("the document has no tool '{name}'"))?;
    add(tool, path)
}

/// Put a bare tool (a shipped one) into the file, as [`add_from`] does.
pub fn add_tool(name: &str, tool: Tool, path: &Path) -> Result<String, String> {
    add(LibraryTool::bare(name, tool), path)
}

/// Put `tool` into the file under a free name, as [`add_from`] does.
pub fn add(mut tool: LibraryTool, path: &Path) -> Result<String, String> {
    alone(path, |why| why, || {
        let mut tools = load(path)?;
        tool.name = free_name(&tools, &tool.name)?;
        let name = tool.name.clone();
        tools.push(tool);
        save(path, tools)?;
        Ok(name)
    })
}

/// Remove only the complete entry that was shown. A concurrent addition to
/// the library is kept. A replacement under the old name is never removed.
pub fn remove(path: &Path, seen: &LibraryTool) -> Result<(), String> {
    alone(path, |why| why, || {
        let mut tools = load(path)?;
        let Some(index) = tools.iter().position(|t| t == seen) else {
            return Err(format!("'{}' has changed or gone. Press Refresh to read My tools again.", seen.name));
        };
        tools.remove(index);
        save(path, tools)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{AddTool, SetToolBody};
    use crate::{model, tool_body};

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("camcraft_my_tools_{tag}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        d
    }

    fn shipped(name: &str) -> Tool {
        crate::tools::catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("shipped")
    }

    /// A tool goes in with its holder and comes out the same; a taken name
    /// gets a number; the document does not change.
    #[test]
    fn a_tool_of_the_document_goes_in_whole_and_never_replaces_one() {
        let path = library_path(&dir("whole"));
        let (w, mut h) = (crate::world::new_world(), History::default());
        h.execute(&w, AddTool::new(&w, "Shop", shipped("EM-0600-4FL")).expect("tool"));
        h.execute(&w, SetToolBody::library(&w, "Shop", "BT30 ER20", None, None).expect("holder"));
        let before = export_tool_library(&w).expect("export");
        assert!(load(&path).expect("no file yet").is_empty());
        assert_eq!(add_from(&w, "Shop", &path).as_deref(), Ok("Shop"));
        assert_eq!(add_from(&w, "Shop", &path).as_deref(), Ok("Shop (2)"));
        let tools = load(&path).expect("reads");
        let e = model::find_by_name(&w, "Shop").expect("tool");
        for t in &tools {
            assert_eq!(Some(&t.tool), model::tool_of(&w, &e).as_ref(), "{}: the same definition", t.name);
            let holder = |b: &crate::schema::ToolBody| b.library.as_ref().map(|r| (r.entry.clone(), r.projection));
            assert_eq!(t.body.as_ref().and_then(holder), tool_body::body_of(&w, &e).as_ref().and_then(holder), "{}: the same holder", t.name);
        }
        assert_eq!(tools.len(), 2);
        assert_eq!(export_tool_library(&w).expect("export"), before, "the document does not change");
        assert!(add_from(&w, "Gone", &path).is_err_and(|why| why.contains("Gone")));
        let _ = std::fs::remove_dir_all(dir("whole"));
    }

    /// Several windows at once: each tool is kept, whoever writes last.
    #[test]
    fn windows_that_add_at_the_same_moment_keep_each_tool() {
        let folder = dir("at-once");
        let path = library_path(&folder);
        std::thread::scope(|s| {
            for window in 0..3 {
                let path = &path;
                s.spawn(move || {
                    for k in 0..3 {
                        let name = format!("W{window} {k}");
                        // A slow machine may refuse one: nothing is lost, so ask again.
                        while let Err(why) = add_tool(&name, shipped("EM-0600-4FL"), path) {
                            assert!(why.contains("another CamCraft window"), "{why}");
                        }
                    }
                });
            }
        });
        assert_eq!(load(&path).expect("reads").len(), 9);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// The last tool is removed while another window adds one: the file that
    /// the other wrote stays.
    #[test]
    fn a_remove_of_the_last_tool_keeps_what_another_window_adds() {
        let folder = dir("last");
        let path = library_path(&folder);
        add_tool("Mine", shipped("EM-0600-4FL"), &path).expect("added");
        let seen = load(&path).expect("reads").remove(0);
        std::thread::scope(|s| {
            let removes = alone(&path, |why| why, || {
                let mut tools = load(&path)?;
                let removes = s.spawn(|| remove(&path, &seen));
                std::thread::sleep(std::time::Duration::from_millis(200));
                tools.push(LibraryTool::bare("Theirs", shipped("BN-0600")));
                save(&path, tools)?;
                Ok(removes)
            });
            removes.expect("written").join().expect("ends").expect("removed");
        });
        assert_eq!(load(&path).expect("reads").iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["Theirs"]);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_name_without_a_free_number_is_refused_not_given_twice() {
        let one = shipped("EM-0600-4FL");
        let names = std::iter::once("X".to_owned()).chain((2..10_000).map(|k| format!("X ({k})")));
        let mut tools: Vec<LibraryTool> = names.map(|n| LibraryTool::bare(&n, one.clone())).collect();
        assert!(free_name(&tools, "X").is_err_and(|why| why.contains("'X'")));
        tools.pop();
        assert_eq!(free_name(&tools, "X").as_deref(), Ok("X (9999)"));
    }

    /// Remove takes one tool out; the last one takes the file away; a file
    /// that does not read is refused and stays as it is.
    #[test]
    fn remove_keeps_the_others_and_a_broken_file_is_never_written_over() {
        let folder = dir("remove");
        let path = library_path(&folder);
        for n in ["EM-0600-4FL", "BN-0600"] {
            add_tool(n, shipped(n), &path).expect("added");
        }
        let seen = load(&path).expect("reads");
        let entry = |name: &str| seen.iter().find(|t| t.name == name).expect("a saved tool");
        assert!(remove(&path, &LibraryTool::bare("gone", shipped("BN-0600"))).is_err());
        remove(&path, entry("BN-0600")).expect("removed");
        assert_eq!(load(&path).expect("reads").iter().map(|t| t.name.as_str()).collect::<Vec<_>>(), ["EM-0600-4FL"]);
        remove(&path, entry("EM-0600-4FL")).expect("removed");
        assert!(!path.exists() && load(&path).expect("none").is_empty());
        std::fs::write(&path, "{ not a library").expect("write");
        assert!(add_tool("BN-0600", shipped("BN-0600"), &path).is_err_and(|why| why.contains("my-tools")));
        assert_eq!(std::fs::read_to_string(&path).ok().as_deref(), Some("{ not a library"));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
