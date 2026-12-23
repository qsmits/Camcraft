//! A name typed by the user as the name of one file in one folder: the one
//! check for each folder of the user's own files (machines, posts).
//!
//! Provenance: our own check, from Microsoft's published "Naming Files,
//! Paths, and Namespaces" (reserved characters and device names) and the 255
//! byte limit of a name on the common file systems. The rules of Windows hold
//! on every platform: a folder of files moves between machines.

use std::fmt;

/// The longest name, in bytes: under the 255 of the file systems, with room
/// for what the temp file of a save adds.
pub const MAX_BYTES: usize = 200;

/// Why a name is not taken.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BadName {
    Empty,
    /// It names a folder, a hidden file, or holds a control character.
    NotPlain(String),
    /// It holds a character that Windows keeps for itself.
    Character(String, char),
    /// A device of Windows, with or without an extension.
    Device(String),
    TooLong,
}

impl fmt::Display for BadName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BadName::Empty => write!(f, "is empty"),
            BadName::NotPlain(n) => write!(f, "'{}' must be a plain name, not a path", n.replace(char::is_control, " ")),
            BadName::Character(n, c) => write!(f, "'{n}' has a {c} in it, which Windows does not allow"),
            BadName::Device(n) => write!(f, "'{n}' is a reserved Windows device name"),
            BadName::TooLong => write!(f, "is too long (more than {MAX_BYTES} bytes)"),
        }
    }
}

/// `name` as a plain file name that ends in `.ext` (added when missing).
pub fn plain(name: &str, ext: &str) -> Result<String, BadName> {
    let n = name.trim();
    if n.is_empty() {
        return Err(BadName::Empty);
    }
    if n.contains(['/', '\\', ':']) || n.starts_with('.') || n.chars().any(char::is_control) {
        return Err(BadName::NotPlain(n.to_owned()));
    }
    if let Some(c) = n.chars().find(|c| kept_by_windows(*c)) {
        return Err(BadName::Character(n.to_owned(), c));
    }
    let lower = n.to_ascii_lowercase();
    if device(lower.split('.').next().unwrap_or_default().trim_end()) {
        return Err(BadName::Device(n.to_owned()));
    }
    let file = if lower.ends_with(&format!(".{ext}")) { n.to_owned() } else { format!("{n}.{ext}") };
    if file.len() > MAX_BYTES { Err(BadName::TooLong) } else { Ok(file) }
}

/// `name` made into a name (no extension) that [`plain`] takes: what a copy
/// of a file with an older name is offered under.
#[must_use]
pub fn usable(name: &str) -> String {
    let clean: String = name.chars().map(|c| if c.is_control() || matches!(c, '/' | '\\' | ':') || kept_by_windows(c) { '-' } else { c }).collect();
    let clean = clean.trim_start_matches(|c: char| c == '.' || c.is_whitespace());
    let mut end = clean.len().min(MAX_BYTES - 40);
    while !clean.is_char_boundary(end) {
        end -= 1;
    }
    let s = clean[..end].trim_end();
    if s.is_empty() {
        "copy".to_owned()
    } else if device(s.to_ascii_lowercase().split('.').next().unwrap_or_default().trim_end()) {
        format!("my {s}")
    } else {
        s.to_owned()
    }
}

fn kept_by_windows(c: char) -> bool {
    matches!(c, '<' | '>' | '"' | '|' | '?' | '*')
}

/// Whether `stem` (lower case) is a device of Windows.
fn device(stem: &str) -> bool {
    matches!(stem, "con" | "prn" | "aux" | "nul" | "conin$" | "conout$")
        || ["com", "lpt"].iter().filter_map(|p| stem.strip_prefix(p)).any(|n| matches!(n, "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "\u{b9}" | "\u{b2}" | "\u{b3}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plain_name_gets_its_extension_once() {
        for (typed, file) in [("mill", "mill.mch"), (" my mill ", "my mill.mch"), ("Mill.MCH", "Mill.MCH"), ("v1.2", "v1.2.mch"), ("Fr\u{e4}se \u{d8}8", "Fr\u{e4}se \u{d8}8.mch")] {
            assert_eq!(plain(typed, "mch").as_deref(), Ok(file), "{typed:?}");
        }
    }

    /// The rules of Windows, on every platform.
    #[test]
    fn a_name_that_a_file_system_refuses_or_reads_otherwise_is_refused() {
        for bad in ["", "  ", "\u{a0}"] {
            assert_eq!(plain(bad, "mch"), Err(BadName::Empty), "{bad:?}");
        }
        for bad in ["..", "../x", "a/b", "a\\b", "C:x", "x:stream", ".hidden", "a\nb", "a\0b", "a\u{7f}b"] {
            assert_eq!(plain(bad, "mch"), Err(BadName::NotPlain(bad.to_owned())), "{bad:?}");
        }
        for bad in ["a<b", "a>b", "a\"b", "a|b", "a?b", "a*b"] {
            assert!(matches!(plain(bad, "mch"), Err(BadName::Character(..))), "{bad:?}");
        }
        for bad in ["CON", "nul", "Aux.mch", "PRN .mch", "com1", "LPT9.old.mch", "COM\u{b9}", "CONIN$", "conout$.mch"] {
            assert_eq!(plain(bad, "mch"), Err(BadName::Device(bad.to_owned())), "{bad:?}");
        }
        for good in ["CONSOLE", "COM0", "COM10", "LPT", "nulx", "my con"] {
            assert!(plain(good, "mch").is_ok(), "{good:?} is an ordinary name");
        }
    }

    #[test]
    fn the_length_counts_bytes_with_the_extension() {
        let longest = "a".repeat(MAX_BYTES - 4);
        assert!(plain(&longest, "mch").is_ok());
        assert_eq!(plain(&format!("{longest}a"), "mch"), Err(BadName::TooLong));
        assert_eq!(plain(&"\u{d8}".repeat(MAX_BYTES / 2), "mch"), Err(BadName::TooLong), "two bytes each");
    }

    #[test]
    fn a_usable_name_is_always_taken_and_a_good_one_stays() {
        for good in ["Shop post", "v1.2", "Fr\u{e4}se"] {
            assert_eq!(usable(good), good);
        }
        for (bad, good) in [("a?b", "a-b"), ("CON", "my CON"), ("nul.old", "my nul.old"), ("..", "copy"), ("", "copy"), (" .x", "x"), ("a/b\n", "a-b-")] {
            assert_eq!(usable(bad), good, "{bad:?}");
        }
        for bad in ["..", "com1 .x", "\u{d8}\u{20ac}".repeat(100).as_str(), "a\0:*|<>\"", "\u{a0}"] {
            assert!(plain(&usable(bad), "mch").is_ok(), "{bad:?}");
            assert!(plain(&format!("{} 999", usable(bad)), "cps").is_ok(), "{bad:?} with a number");
        }
    }

    /// The names that a user could give before this check, where the disk took
    /// them.
    #[cfg(unix)]
    const OLD: [&str; 4] = ["what?", "a|b", "con", "com1.old"];

    /// A machine file with such a name is in the list, opens, saves over itself
    /// and saves under a new name.
    #[cfg(unix)]
    #[test]
    fn a_machine_file_with_an_older_name_still_loads_and_saves() {
        use crate::machine::{draft::MachineDraft, library, store::SaveError};
        let dir = std::env::temp_dir().join(format!("camcraft_old_names_m_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("folder");
        let text = crate::posting::builtin_machine_text("Lathe").expect("shipped");
        for name in OLD.map(str::to_owned).into_iter().chain(["m".repeat(220)]) {
            let old = dir.join(format!("{name}.mch"));
            std::fs::write(&old, text).expect("write");
            let source = library::scan_dir(&dir).into_iter().map(|e| e.source).find(|s| *s == library::MachineSource::File(old.clone())).expect("in the list");
            let mut m = MachineDraft::open(&source).expect("opens");
            assert_eq!(m.save(), Ok(old.clone()), "over itself");
            assert!(matches!(m.save_as(Some(&dir), &name, true), Err(SaveError::BadName(_))), "{name}: no second one");
            assert_eq!(m.save_as(Some(&dir), &usable(&format!("new {name}")), false).map(|p| p.is_file()), Ok(true), "{name}");
            assert!(old.is_file(), "the old one stays");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The same for a post script.
    #[cfg(unix)]
    #[test]
    fn a_post_file_with_an_older_name_still_loads_and_saves_under_a_new_one() {
        use crate::post_store;
        let dir = std::env::temp_dir().join(format!("camcraft_old_names_p_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("folder");
        let script = "description = \"Shop\"; function onSection() {}";
        for name in OLD.map(str::to_owned).into_iter().chain(["p".repeat(220)]) {
            let old = dir.join(format!("{name}.cps"));
            std::fs::write(&old, script).expect("write");
            assert!(post_store::user_files(&dir).expect("reads").contains(&old), "{name} is in the list");
            let read = std::fs::read_to_string(&old).expect("reads");
            post_store::runs_alone(&read).expect("it loads");
            assert!(post_store::save(&dir, &name, &read, true).is_err(), "{name}: no second one");
            let (new, replaced) = post_store::save(&dir, &usable(&format!("new {name}")), &read, false).expect("a new name");
            assert!(new.is_file() && !replaced && old.is_file(), "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A refusal is one line, also for a name that holds a line break.
    #[test]
    fn a_refusal_is_one_line() {
        let why = plain("a\nb", "mch").expect_err("refused").to_string();
        assert!(!why.contains('\n') && why.contains("plain name"), "{why}");
    }
}
