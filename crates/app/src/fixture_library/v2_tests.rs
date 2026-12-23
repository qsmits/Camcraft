//! Slice 42a pins: the library file's version 2 (parameter entries beside
//! the meshes), the version 1 file that stays version 1, the backup before
//! the first version 2 write, and the shipped entries.

use super::super::{
    FixtureEntry, Library, LibraryItem, add_entries, add_item, backup_path, delete_entry, library_path, library_text, load,
    load_library, parse, parse_library, to_text,
};
use super::{ItemKind, shipped};
use crate::geometry::{IDENTITY_Q, Point3, Triangle};
use crate::schema::Location;

fn mesh(name: &str) -> FixtureEntry {
    let p = Point3::new;
    FixtureEntry {
        name: name.into(),
        note: None,
        datum: Location { pos: Point3::ZERO, rot: IDENTITY_Q },
        facets: vec![Triangle::new(p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(0.0, 1.0, 0.0))],
        step_source: None,
        profile: None,
        fits: None,
    }
}

fn vise(name: &str, jaw: f64) -> LibraryItem {
    let mut p = crate::vise::size("150 mm").expect("shipped size").half_open();
    p.jaw_width = jaw;
    LibraryItem { name: name.into(), note: Some("my own".into()), kind: ItemKind::Vise(p), fits: None }
}

fn scratch(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("camcraft-fixlib-v2-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

/// Every shipped entry passes its own law and has a name of its own: a
/// shipped entry the commands would refuse must never be listed.
#[test]
fn each_shipped_entry_passes_its_law_with_a_name_of_its_own() {
    let all = shipped();
    assert!(all.len() >= crate::vise::presets().count() + crate::plate::table::PRESETS.len(), "vises and plates");
    for e in &all {
        super::check_item(e).unwrap_or_else(|why| panic!("{}: {why}", e.name));
    }
    let mut names: Vec<&str> = all.iter().map(|e| e.name.as_str()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), all.len());
    assert!(names.contains(&"Vise 150 mm") && names.contains(&"Parallels"));
}

/// A library of meshes only is still written as version 1, byte for byte;
/// one parameter entry makes it version 2, which reads back the same and
/// writes the same bytes again.
#[test]
fn a_parameter_entry_makes_version_2_and_it_reads_back_byte_stable() {
    let v1 = to_text(&[mesh("Jig")]).expect("v1");
    assert!(v1.contains("\"version\": 1") && !v1.contains("\"kind\""), "{v1}");
    let lib = Library { fixtures: vec![mesh("Jig")], items: vec![vise("My vise", 160.0), shipped().remove(0)], ..Library::default() };
    let text = library_text(&lib).expect("v2");
    assert!(text.contains("\"version\": 2") && text.contains("\"kind\": \"mesh\""), "{text}");
    let back = parse_library(&text).expect("reads");
    assert_eq!(back.fixtures, lib.fixtures);
    assert_eq!(back.items.iter().find(|i| i.name == "My vise"), Some(&vise("My vise", 160.0)));
    assert_eq!(library_text(&back).expect("again"), text, "byte-stable");
    assert_eq!(parse(&text).expect("the meshes"), vec![mesh("Jig")], "the mesh reader of version 1 callers");
}

/// The reader refuses a bad parameter entry by name: an unknown kind, a
/// missing parameter key, figures the vise law refuses, a name twice.
#[test]
fn a_bad_parameter_entry_is_refused_by_name() {
    let text = library_text(&Library { fixtures: vec![], items: vec![vise("My vise", 160.0)], ..Library::default() }).expect("v2");
    let refuse = |t: &str, says: &str| {
        let err = parse_library(t).expect_err(says);
        assert!(err.contains(says), "{err:?} should say {says:?}");
    };
    refuse(&text.replace("\"kind\":\"vise\"", "\"kind\":\"chuck\""), "kind 'chuck' is not known");
    refuse(&text.replace("\"vise\":{", "\"other\":{"), "has no \"vise\" key");
    refuse(&text.replace("\"jaw_width\":160.0", "\"jaw_width\":-1.0"), "'My vise'");
    let lib = Library { fixtures: vec![mesh("A")], items: vec![vise("A", 160.0)], ..Library::default() };
    assert!(library_text(&lib).expect_err("twice").contains("'A' appears twice"));
}

/// A link in the place of the backup is not written through, and without a
/// backup the library stays as it is.
#[cfg(unix)]
#[test]
fn a_link_in_the_place_of_the_backup_is_refused() {
    let dir = scratch("backup-link");
    let path = library_path(&dir);
    add_entries(&path, vec![mesh("Jig")], false).expect("v1 write");
    let v1 = std::fs::read_to_string(&path).expect("v1");
    let elsewhere = dir.join("elsewhere");
    std::os::unix::fs::symlink(&elsewhere, backup_path(&path)).expect("link");
    let why = add_item(&path, vise("My vise", 160.0), false).expect_err("refused").to_string();
    assert!(why.contains("backup"), "{why}");
    assert!(!elsewhere.exists(), "nothing through the link");
    assert_eq!(std::fs::read_to_string(&path).expect("reads"), v1);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The first write of version 2 keeps the version 1 file beside it; a mesh
/// edit and a delete keep each parameter entry; the backup is not written
/// again over a newer one.
#[test]
fn the_first_version_2_write_keeps_the_version_1_file_and_edits_keep_the_items() {
    let dir = scratch("backup");
    let path = library_path(&dir);
    add_entries(&path, vec![mesh("Jig")], false).expect("v1 write");
    let v1 = std::fs::read_to_string(&path).expect("v1");
    assert!(!backup_path(&path).exists(), "a version 1 write needs no backup");
    add_item(&path, vise("My vise", 160.0), false).expect("v2 write");
    assert_eq!(std::fs::read_to_string(backup_path(&path)).expect("backup"), v1);
    assert!(matches!(add_item(&path, vise("Jig", 160.0), false), Err(super::super::LibraryError::Exists(_))), "a mesh name clashes too");
    add_entries(&path, vec![mesh("Plate")], false).expect("a mesh beside");
    let lib = load_library(&path).expect("reads");
    assert_eq!((lib.fixtures.len(), lib.items.len()), (2, 1), "the item stays");
    assert_eq!(load(&path).expect("meshes").len(), 2);
    delete_entry(&path, "My vise").expect("delete the item");
    assert!(load_library(&path).expect("reads").items.is_empty());
    add_item(&path, vise("Other", 160.0), false).expect("v2 again");
    assert_eq!(std::fs::read_to_string(backup_path(&path)).expect("backup"), v1, "the first backup stays");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A file says version 3 only for what a reader of version 2 does not know: a
/// system, a shank holder, a system that an entry fits. Without them it goes
/// back to the version before, and each version reads.
#[test]
fn only_a_new_kind_or_key_makes_version_3() {
    let all = shipped();
    let pick = |f: &dyn Fn(&LibraryItem) -> bool| all.iter().find(|e| f(e)).expect("shipped").clone();
    let system = pick(&|e| matches!(e.kind, ItemKind::System(_)));
    let holder = pick(&|e| matches!(e.kind, ItemKind::Accessory(crate::accessory::Accessory::ShankHolder(_))));
    let ItemKind::System(own) = system.kind.clone() else { panic!("a system") };
    let fits = Some(super::Fits { name: system.name.clone(), system: own });
    let fitted = LibraryItem { fits: fits.clone(), ..vise("Fitted", 160.0) };
    let of = |fixtures: Vec<FixtureEntry>, items: Vec<LibraryItem>| {
        let lib = Library { fixtures, items, ..Library::default() };
        let text = library_text(&lib).expect("text");
        assert_eq!(parse_library(&text).expect("reads"), lib);
        (1..=3).find(|v| text.contains(&format!("\"version\": {v}"))).expect("a version")
    };
    assert_eq!(of(vec![mesh("Jig")], vec![]), 1);
    assert_eq!(of(vec![mesh("Jig")], vec![vise("My vise", 160.0)]), 2);
    for new in [system, holder, fitted] {
        assert_eq!(of(vec![], vec![new.clone()]), 3, "{}", new.name);
    }
    assert_eq!(of(vec![FixtureEntry { fits, ..mesh("Jig") }], vec![]), 3);
    let later = to_text(&[mesh("Jig")]).expect("v1").replace("\"version\": 1", "\"version\": 5");
    assert!(parse_library(&later).expect_err("a later one").contains("version 5 is not supported"));
}

/// An entry of a newer CamCraft: it is left out by name, the others work, and
/// each edit writes it back as it stood. Its name is not free.
#[test]
fn an_entry_that_does_not_read_is_left_out_by_name_and_kept_by_each_save() {
    let dir = scratch("unread");
    let path = library_path(&dir);
    add_item(&path, vise("My vise", 160.0), false).expect("written");
    let row = serde_json::json!({ "name": "Zero point", "kind": "of tomorrow", "of tomorrow": { "pitch": 0.1, "deep": [1, { "x": 1e-7 }], "text": "\u{d8}" }, "extra": null });
    let mut v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("reads")).expect("json");
    v["fixtures"].as_array_mut().expect("rows").insert(0, row.clone());
    std::fs::write(&path, v.to_string()).expect("write");
    let lib = load_library(&path).expect("the others read");
    assert_eq!((lib.items.len(), lib.unread.len()), (1, 1));
    assert!(lib.left_out().is_some_and(|w| w.starts_with("1 not shown") && w.contains("'Zero point'") && w.contains("'of tomorrow'")), "{:?}", lib.left_out());
    let kept = || {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("reads")).expect("json");
        v["fixtures"].as_array().expect("rows").iter().filter(|r| r["name"] == "Zero point").cloned().collect::<Vec<_>>()
    };
    add_item(&path, vise("Other", 100.0), false).expect("added");
    add_entries(&path, vec![mesh("Jig")], false).expect("added");
    delete_entry(&path, "My vise").expect("removed");
    delete_entry(&path, "Other").expect("removed");
    assert_eq!(kept(), std::slice::from_ref(&row), "each value as it stood");
    for replace in [false, true] {
        let why = add_item(&path, vise("Zero point", 100.0), replace).expect_err("not free").to_string();
        assert!(why.contains("cannot read"), "{why}");
    }
    assert!(delete_entry(&path, "Zero point").is_err());
    delete_entry(&path, "Jig").expect("removed");
    assert_eq!(kept(), [row], "also as the last one");
    assert!(parse_library(&std::fs::read_to_string(&path).expect("reads")).is_err(), "a file to import is still read whole or not");
    let _ = std::fs::remove_dir_all(&dir);
}

/// A mesh of a version 1 file that does not read stays a mesh, in the version
/// 1 file and when a vise makes it version 2.
#[test]
fn a_version_1_entry_that_does_not_read_keeps_its_kind() {
    let dir = scratch("unread-v1");
    let path = library_path(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    std::fs::write(&path, r#"{"format":"camcraft-fixtures","version":1,"units":"mm","fixtures":[{"name":"Bad","facets":[]}]}"#).expect("write");
    add_entries(&path, vec![mesh("Jig")], false).expect("added");
    let text = std::fs::read_to_string(&path).expect("reads");
    assert!(text.contains("\"version\": 1") && text.contains("\"Bad\"") && !text.contains("\"kind\""), "{text}");
    add_item(&path, vise("My vise", 160.0), false).expect("added");
    let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&path).expect("reads")).expect("json");
    let bad = v["fixtures"].as_array().expect("rows").iter().find(|r| r["name"] == "Bad").expect("kept").clone();
    assert_eq!(bad, serde_json::json!({ "name": "Bad", "kind": "mesh", "facets": [] }));
    let _ = std::fs::remove_dir_all(&dir);
}

/// A version 3 file with an entry that this version cannot read: a save never
/// lowers its version, also when nothing else in it needs one, and it reads
/// again with the entry as it stood.
#[test]
fn a_file_with_an_entry_that_does_not_read_keeps_its_version() {
    let dir = scratch("unread-v3");
    let path = library_path(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let row = serde_json::json!({ "name": "Tomorrow", "kind": "of tomorrow", "of tomorrow": { "x": 0.1 } });
    for version in [super::super::VERSION_2, super::super::VERSION_3] {
        let doc = serde_json::json!({ "format": super::super::FORMAT, "version": version, "units": "mm", "fixtures": [row] });
        std::fs::write(&path, doc.to_string()).expect("write");
        let version_now = || serde_json::from_str::<serde_json::Value>(&std::fs::read_to_string(&path).expect("reads")).expect("json")["version"].as_u64();
        add_entries(&path, vec![mesh("Jig")], false).expect("added");
        assert_eq!(version_now(), Some(version), "a mesh alone would say 1");
        add_item(&path, vise("My vise", 160.0), false).expect("added");
        assert_eq!(version_now(), Some(version), "a vise alone would say 2");
        delete_entry(&path, "My vise").expect("removed");
        delete_entry(&path, "Jig").expect("removed");
        assert_eq!(version_now(), Some(version));
        let lib = load_library(&path).expect("reads again");
        assert_eq!((lib.unread.len(), &lib.unread[0].row), (1, &row));
    }
    let system = shipped().into_iter().find(|e| matches!(e.kind, ItemKind::System(_))).expect("shipped");
    let low = serde_json::json!({ "format": super::super::FORMAT, "version": 2, "units": "mm", "fixtures": [row] });
    std::fs::write(&path, low.to_string()).expect("write");
    add_item(&path, system, false).expect("added");
    assert_eq!(load_library(&path).expect("reads").version(), 3, "a system raises it");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bench_parallels_require_a_version_four_reader() {
    let text = r#"{"format":"camcraft-fixtures","version":4,"units":"mm","fixtures":[],"parallels":[{"height":16.0,"thickness":8.0}]}"#;
    let library = parse_library(text).expect("valid own set");
    assert_eq!(library.version(), 4);
    let saved = library_text(&library).expect("save");
    assert!(saved.contains("16.0"), "{saved}");
}

#[test]
fn bench_parallels_two_windows_keep_fixtures_and_the_last_seen_set() {
    use super::super::{ParallelSize, save_parallels, starter_parallels};
    let dir = scratch("windows");
    let path = library_path(&dir);
    let initial = load_library(&path).expect("empty");
    assert_eq!(initial.parallels, None, "the starter set is not the user's");
    let shown = starter_parallels();
    assert_eq!(shown.iter().map(|p| p.height).collect::<Vec<_>>(),
        [14., 16., 18., 20., 22., 24., 26., 28., 30., 32., 35., 40., 45., 50.]);
    assert!(shown.iter().all(|p| p.thickness == 8. && p.length.is_none()));
    let own = vec![ParallelSize { height: 17., thickness: 5., length: Some(84.) }];
    add_entries(&path, vec![mesh("Plate")], false).expect("v1");
    save_parallels(&path, None, own.clone()).expect("first window");
    assert!(backup_path(&path).exists());
    assert!(save_parallels(&path, None, shown.clone()).is_err(), "stale second window");
    let latest = load_library(&path).expect("v4");
    assert_eq!(latest.parallels.as_ref(), Some(&own));
    assert_eq!(latest.fixtures, [mesh("Plate")]);
    add_item(&path, vise("Second vise", 150.), false).expect("unrelated change");
    save_parallels(&path, Some(&own), shown.clone()).expect("seen set still current");
    assert!(save_parallels(&path, Some(&own), vec![]).is_err(), "stale second edit");
    let latest = load_library(&path).expect("v4");
    assert_eq!(latest.parallels, Some(shown));
    assert!(latest.has("Second vise"));
    super::super::save(&path, &[mesh("New plate")]).expect("legacy mesh-only writer");
    let after = load_library(&path).expect("reread");
    assert_eq!(after.parallels, latest.parallels);
    assert_eq!(after.items, latest.items);
    assert_eq!(after.fixtures, [mesh("New plate")]);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn bench_parallels_bad_or_future_files_are_never_overwritten() {
    use super::super::{ParallelSize, check_parallels, matching_parallel, save_parallels};
    let dir = scratch("protected");
    std::fs::create_dir_all(&dir).expect("folder");
    let path = library_path(&dir);
    let size = ParallelSize { height: 16., thickness: 8., length: None };
    assert_eq!(matching_parallel(&[size], 16.0099), Some(size));
    assert_eq!(matching_parallel(&[size], 16.0101), None);
    for n in [0., -1., f64::INFINITY, f64::NAN] {
        assert!(check_parallels(&[ParallelSize { height: n, ..size }]).is_err());
        assert!(check_parallels(&[ParallelSize { thickness: n, ..size }]).is_err());
        assert!(check_parallels(&[ParallelSize { length: Some(n), ..size }]).is_err());
    }
    for text in [
        "{",
        r#"{"format":"camcraft-fixtures","version":5,"units":"mm","fixtures":[]}"#,
        r#"{"format":"camcraft-fixtures","version":4,"units":"mm","fixtures":[]}"#,
        r#"{"format":"camcraft-fixtures","version":4,"units":"mm","fixtures":[],"parallels":[{"height":-1,"thickness":8}]}"#,
    ] {
        std::fs::write(&path, text).expect("write");
        assert!(save_parallels(&path, None, vec![size]).is_err(), "{text}");
        assert_eq!(std::fs::read_to_string(&path).expect("unchanged"), text);
    }
    let _ = std::fs::remove_dir_all(dir);
}
