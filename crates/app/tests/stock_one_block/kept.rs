//! #9632: a project of before in which a setup runs another material than the block that it takes
//! over posts the same program, and says it: at the open, and at each post.
//! Provenance: our own tests.

use super::doors::op;
use super::*;

/// A file of an older build: steel in Setup1, and brass in Setup2, which takes over the block. A
/// Face in each setup of `cut`.
fn of_before(cut: &[usize]) -> Value {
    let mut d = Doc::empty((4000.0, 800.0), &[(STEEL, 1500.0, 120.0)]);
    for (i, m) in [(1, STEEL), (2, BRASS)] {
        d.setup(None);
        d.on(i);
        d.stock();
        d.material(i, m);
        if cut.contains(&i) {
            d.face(i);
        }
    }
    let mut file: Value = serde_json::from_str(&project::save_text(&d.w).expect("save")).expect("json");
    let setup = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Setup2").expect("Setup2");
    setup["setup"]["stock_source"] = json!("from_previous");
    file
}

fn open(text: &str) -> (Doc, Vec<String>) {
    let w = new_world();
    let notes = project::open_noted(&w, text).expect("open");
    (Doc { w, h: History::default() }, notes)
}

fn posts(d: &mut Doc) -> (String, Vec<String>) {
    for name in ["Op1", "Op2"] {
        if model::find_by_name(&d.w, name).is_some() {
            d.h.execute(&d.w, GenerateOperation::new(&d.w, name).expect("generate"));
        }
    }
    let posted = posting::post_setup_unwritten(&d.w).expect("the post");
    (posted.program, posted.warnings)
}

fn names_all(line: &str) -> bool {
    ["Setup1", "Setup2", "Mild steel", "Brass", "stock page"].iter().all(|word| line.contains(word))
}

#[test]
fn a_setup_that_keeps_another_material_is_named_at_the_open_and_at_the_post() {
    let (mut d, notes) = open(&of_before(&[1, 2]).to_string());
    let (program, warnings) = posts(&mut d);
    assert!(program.contains("S1500") && program.contains("S4000"), "the program of before: {program}");
    assert!(notes.len() == 1 && names_all(&notes[0]), "{notes:?}");
    let gate = posting::verification_report(&d.w);
    let of_gate: Vec<_> = gate.warnings.iter().filter(|w| w.kind == camcraft_app::stock_material_kept::KEPT_STOCK_MATERIAL).collect();
    assert!(of_gate.len() == 1 && of_gate[0].op == "Op2" && names_all(&of_gate[0].message), "{:?}", gate.warnings);
    let named: Vec<&String> = warnings.iter().filter(|w| names_all(w)).collect();
    assert_eq!(named.len(), 1, "{warnings:?}");
    // The file says it by itself after a save, and both lines come again.
    let text = project::save_text(&d.w).expect("save");
    assert!(text.contains("\"block_material\": false"));
    let (mut again, notes) = open(&text);
    assert!(notes.len() == 1 && names_all(&notes[0]), "{notes:?}");
    assert_eq!(posts(&mut again).1.iter().filter(|w| names_all(w)).count(), 1);
    // A pick gives both one material, and nothing is said.
    d.material(2, STEEL);
    let (program, warnings) = posts(&mut d);
    assert!(!program.contains("S4000") && !warnings.iter().any(|w| names_all(w)), "{warnings:?}");
    assert!(open(&project::save_text(&d.w).expect("save")).1.is_empty());
}

/// Nothing is said of a setup without a cut, of an operation that is off, and while both materials
/// are the same.
#[test]
fn a_setup_that_cuts_nothing_or_has_one_material_is_not_named() {
    let (mut d, notes) = open(&of_before(&[1]).to_string());
    assert!(notes.is_empty() && posts(&mut d).1.iter().all(|w| !names_all(w)), "{notes:?}");
    let (mut d, _) = open(&of_before(&[1, 2]).to_string());
    d.h.execute(&d.w, EditOperationParams::with_suppressed(&d.w, "Op2", true).expect("off"));
    assert!(posts(&mut d).1.iter().all(|w| !names_all(w)));
    let mut file = of_before(&[1, 2]);
    let stock = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Setup2/Stock").expect("its stock");
    stock.as_object_mut().expect("an object").retain(|key, _| key != "stock_material");
    file["material"] = json!("mild_steel");
    let (_, notes) = open(&file.to_string());
    assert!(notes.is_empty(), "{notes:?}");
    // It keeps its own word, and that is the one of the block.
    let (d, _) = open(&of_before(&[1, 2]).to_string());
    let mut file: Value = serde_json::from_str(&project::save_text(&d.w).expect("save")).expect("json");
    let stock = file["entities"].as_array_mut().expect("entities").iter_mut().find(|e| e["name"] == "Setup2/Stock").expect("its stock");
    stock["stock_material"] = json!("mild_steel");
    let (d, notes) = open(&file.to_string());
    assert!(camcraft_app::stock_material::keeps_its_own(&d.w, Some("Setup2")) && notes.is_empty(), "{notes:?}");
}

/// One file for each operation: the one of Setup2 has the line.
#[test]
fn the_file_of_the_operation_has_the_line() {
    let (mut d, _) = open(&of_before(&[1, 2]).to_string());
    let _ = posts(&mut d);
    let of = |name: &str| camcraft_app::stock_material_kept::texts(&d.w, Some(&[name.to_owned()]));
    assert_eq!((of("Op1").len(), of("Op2").len()), (0, 1), "{:?}", op(&d, "Op2").setup);
}
