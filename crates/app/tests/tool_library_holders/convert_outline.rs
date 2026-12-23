//! #4339: what a conversion must keep for the collision laws and the
//! post. On the `convert` shop: the posted program does not change when
//! the "same" row and both kinds of shank-added "different" row (the old
//! default stick-out, and a stick-out past the shank's end) convert by
//! name; and for each row kind that converts, the converted holder body
//! is the library holder's own outline bit for bit, or the row lists the
//! outline as a difference and the new outline covers the old one
//! everywhere - a converted tool never gets a smaller holder.
//! Provenance: our own tests over our own commands.

use camcraft_app::commands::{ConvertToComponents, GenerateOperation, History};
use camcraft_app::model;
use camcraft_app::operation::{OpStatus, status_of};
use camcraft_app::posting;
use camcraft_app::schema::ToolBody;
use camcraft_app::tool_body::body_of;
use camcraft_app::tool_convert::{outline_difference, plan, Verdict};
use flecs_ecs::prelude::World;

use super::convert::{shop, DEEP, LEGACY, LONG, OPS, SIX, SIX_B};

fn post(w: &World, tag: &str) -> String {
    let out = std::env::temp_dir().join(format!("camcraft-4339-{tag}-{}.nc", std::process::id()));
    let _ = std::fs::remove_file(&out);
    posting::post_setup(w, &out).expect("posted");
    let text = std::fs::read_to_string(&out).expect("program");
    let _ = std::fs::remove_file(&out);
    text
}

fn body(w: &World, name: &str) -> ToolBody {
    body_of(w, &model::find_by_name(w, name).expect("tool")).expect("a body")
}

fn tool(w: &World, name: &str) -> camcraft_app::tools::Tool {
    model::tool_of(w, &model::find_by_name(w, name).expect("tool")).expect("a tool")
}

/// Generate again each operation the conversion left stale.
fn regenerate(w: &World, h: &mut History) {
    for (op, _) in OPS {
        let e = model::find_by_name(w, op).expect("op");
        if status_of(w, &e) == OpStatus::Stale {
            h.execute(w, GenerateOperation::new(w, op).expect("generate again"));
        }
    }
}

#[test]
fn the_posted_program_of_each_converted_row_kind_does_not_change() {
    let (w, mut h) = shop();
    let before = post(&w, "posted-before");
    assert_eq!(plan(&w, &[SIX.to_owned()]).expect("plan")[0].verdict, Verdict::Same);
    for name in [LEGACY, DEEP] {
        let row = plan(&w, &[name.to_owned()]).expect("plan").remove(0);
        assert!(matches!(row.verdict, Verdict::Different(_)), "{name}: {:?}", row.verdict);
    }
    let names = [SIX.to_owned(), LEGACY.to_owned(), DEEP.to_owned()];
    h.execute(&w, ConvertToComponents::new(&w, &names).expect("convert by name"));
    regenerate(&w, &mut h);
    let after = post(&w, "posted-after");
    assert_eq!(after, before, "the same program after the conversion: same T, H and length words");
}

#[test]
fn the_converted_holder_outline_is_the_library_outline_or_a_listed_wider_difference() {
    for name in [SIX, SIX_B, LONG, LEGACY, DEEP] {
        let (w, mut h) = shop();
        let (old, now) = (body(&w, name), tool(&w, name));
        let row = plan(&w, &[name.to_owned()]).expect("plan").remove(0);
        if name == LONG {
            assert!(matches!(row.verdict, Verdict::NoMatch(_)), "Long: the shorter built-in holder is narrower: {:?}", row.verdict);
        }
        let diffs = match &row.verdict {
            Verdict::Same => Vec::new(),
            Verdict::Different(d) => d.clone(),
            Verdict::NoMatch(why) => {
                assert!(why.contains("narrower than the library holder"), "{name}: {why}");
                assert!(ConvertToComponents::new(&w, &[name.to_owned()]).is_err(), "{name}: a narrower outline never converts");
                continue;
            }
        };
        h.execute(&w, ConvertToComponents::new(&w, &[name.to_owned()]).expect("convert"));
        let (new, next) = (body(&w, name), tool(&w, name));
        let same = old.spun == new.spun && old.profile() == new.profile();
        let listed = diffs.iter().any(|d| d.starts_with("holder outline"));
        assert_eq!(
            listed,
            !same,
            "{name}: an outline that is not bit for bit the library holder's is listed\nold {:?}\nnew {:?}",
            old.profile(),
            new.profile()
        );
        let judged = outline_difference(&old, &now, Some(&new), &next);
        assert!(judged.is_ok(), "{name}: never narrower: {judged:?}");
        if name == SIX || name == SIX_B {
            assert!(same, "{name}: the 'same' row keeps the library outline\nold {:?}\nnew {:?}", old.profile(), new.profile());
        }
    }
}

#[test]
fn drill_chuck_refuses_an_oversize_shank_edit_before_and_after_conversion() {
    use camcraft_app::commands::{ChangeTool, SetToolBody};
    let (w, mut h) = shop();
    let t = tool(&w, SIX);
    let held = Some(t.flute_len + t.shank_len - 10.0);
    h.execute(&w, SetToolBody::library(&w, SIX, "BT40 Keyless drill chuck 1-13 mm", None, held).expect("pick"));
    let refused = || {
        let next = camcraft_app::tools::Tool { shank_d: 13.01, ..tool(&w, SIX) };
        let Err(reason) = ChangeTool::new(&w, SIX, next) else { panic!("oversize shank accepted") };
        assert!(reason.to_string().contains("13.01"), "{reason}");
        assert_eq!(tool(&w, SIX).shank_d, t.shank_d);
    };
    refused();
    h.execute(&w, ConvertToComponents::new(&w, &[SIX.to_owned()]).expect("component stack"));
    refused();
    assert!(h.undo(&w));
    refused();
}

#[test]
fn drill_chuck_import_over_drawn_steel_and_unchanged_assembly_redraw_keep_review() {
    use camcraft_app::commands::{AddTool, ImportMode, SetToolBody};
    use camcraft_app::tool_library::export_tool_library;

    let (w, mut h) = shop();
    let t = tool(&w, SIX);
    let held = Some(t.flute_len + t.shank_len - 10.0);
    let chuck = "BT40 Keyless drill chuck 1-13 mm";
    let src = camcraft_app::world::new_world();
    let mut source_history = History::default();
    source_history.execute(&src, AddTool::new(&src, SIX, t).expect("tool"));
    source_history.execute(&src, SetToolBody::library(&src, SIX, chuck, None, held).expect("pick"));
    let file = export_tool_library(&src).expect("export");

    let points = |world: &World| body(world, SIX).spun.expect("spun holder").points().to_vec();
    let review = || posting::verification_report(&w).warnings.iter().any(|r| r.kind == "drill_chuck" && r.op == "FaceSix");
    h.execute(&w, SetToolBody::spun(&w, SIX, Some(points(&src))).expect("custom copy"));
    regenerate(&w, &mut h);
    assert!(!review());
    assert!(body(&w, SIX).library.is_none());
    let report = super::import_as(&w, &mut h, &file, ImportMode::Update, true).expect("the reference is a change");
    assert_eq!(report.holders, 1);
    assert_eq!(body(&w, SIX).library.expect("holder reference").entry, chuck);
    regenerate(&w, &mut h);
    assert!(review());
    h.execute(&w, ConvertToComponents::new(&w, &[SIX.to_owned()]).expect("component stack"));
    let stack = body(&w, SIX);
    h.execute(&w, SetToolBody::spun(&w, SIX, Some(points(&w))).expect("unchanged outline"));
    regenerate(&w, &mut h);
    assert_eq!(body(&w, SIX), stack);
    assert!(review());
}
