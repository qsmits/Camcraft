//! Gate map: ui::egui_app::post_script_options.
//! Provenance: CamCraft's public script declarations and the UI frame-cost rule.

use std::{fs, io::Write, sync::Arc};

use camcraft_app::schema::PostRef;

use super::{Declarations, State, declarations};

/// Opening the window and drawing its Process page both ask for these.
fn read(state: &State, post: &PostRef, builds: u32) -> Arc<Declarations> {
    let (first, costs) = crate::frame_cost::record(|| {
        let first = declarations(state, post);
        assert!(Arc::ptr_eq(&first, &declarations(state, post)));
        first
    });
    let count: u32 = costs.iter().filter(|c| c.name == "post/declarations.build").map(|c| c.count).sum();
    assert_eq!(count, builds);
    first
}

#[test]
fn the_builtin_and_named_posts_supply_their_own_declarations() {
    let state = State::new();
    let first = read(&state, &PostRef::Builtin, 1);
    assert!(first.schema.iter().any(|d| d.key == "writeToolList"));
    assert_eq!(first.end_units_words, Some(("G20".into(), "G21".into())));
    read(&state, &PostRef::Builtin, 0);

    let named = PostRef::Named("Siemens 840D".into());
    let other = read(&state, &named, 1);
    assert_eq!(other.end_units_words, Some(("G700".into(), "G710".into())));
    read(&state, &named, 0);
}

#[test]
fn a_same_size_edit_and_then_a_missing_file_never_show_old_options() {
    struct Scratch(String);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    let state = State::new();
    let path = format!("camcraft-declarations-{}.cps", std::process::id());
    let mut file = fs::File::create_new(&path).expect("new test post");
    let script = Scratch(path);
    let post = PostRef::File(script.0.clone());
    let src = r#"declaredOptions = {alpha: {type:"boolean", default:true}}; endUnits = "G20 G21";"#;
    file.write_all(src.as_bytes()).expect("write script");
    let mtime = file.metadata().expect("metadata").modified().expect("time");
    drop(file);
    let before = read(&state, &post, 1);
    assert_eq!(before.schema[0].key, "alpha");
    assert_eq!(before.end_units_words, Some(("G20".into(), "G21".into())));

    let next = src.replace("alpha", "bravo").replace("G20 G21", "G80 G81");
    assert_eq!(src.len(), next.len());
    let mut file = fs::File::create(&script.0).expect("overwrite test post");
    file.write_all(next.as_bytes()).expect("edit script");
    file.set_modified(mtime).expect("restore timestamp");
    drop(file);
    let after = read(&state, &post, 1);
    assert_eq!(after.schema[0].key, "bravo");
    assert_eq!(after.end_units_words, Some(("G80".into(), "G81".into())));
    read(&state, &post, 0);

    drop(script);
    let gone = declarations(&state, &post);
    assert!(gone.schema.is_empty());
    assert_eq!(gone.end_units_words, None);
}
