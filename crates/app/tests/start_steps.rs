//! A new operation starts with steps that its tool can cut, also a small one: it
//! plans before the user changes a number.
//!
//! Gate map: covers app::operation (tool_seed, seed_for_tool, numbers),
//! app::cutting_rows (steps_mut), app::commands (CreateOperation,
//! GenerateOperation, EditOperationLinks, SetStockMaterial).
//! Provenance: our own tests over our own planners.

use camcraft_app::commands::{AddTool, CreateOperation, GenerateOperation, History, ImportModel, SetStock};
use camcraft_app::operation::{KindInfo, OpParams, SrcRef, seed_for_tool, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tools::{Tool, catalog};
use camcraft_app::world::new_world;
use flecs_ecs::prelude::World;

/// A shipped cutter in another size; its flutes are three diameters long.
fn sized(name: &str, d: f64) -> Tool {
    let t = catalog().into_iter().find(|(n, _)| *n == name).map(|(_, t)| t).expect("catalog tool");
    let corner_r = t.corner_r * d / t.diameter;
    let flute_len = if name.starts_with("CM") { d * 0.5 } else { 3.0 * d };
    Tool { diameter: d, corner_r, flute_len, shank_d: d, cutting: Vec::new(), ..t }
}

fn job(tool: &Tool, part: &std::path::Path) -> (World, History) {
    let (w, mut h) = (new_world(), History::default());
    h.execute(&w, ImportModel::new(part).expect("part"));
    h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 13.0, dy: 13.0, dz: 1.5 }, Default::default()).expect("stock"));
    h.execute(&w, AddTool::new(&w, "T", tool.clone()).expect("tool"));
    (w, h)
}

/// The reason why a new operation of `kind` does not plan with `tool`.
fn plans(tool: &Tool, part: &std::path::Path, kind: usize, src: &SrcRef) -> Result<OpParams, String> {
    let (w, mut h) = job(tool, part);
    let mut p = seed_params(kind);
    seed_for_tool(&w, &mut p, tool);
    h.execute(&w, CreateOperation::new(&w, "Op", "T", src.clone(), p.clone()).map_err(|e| format!("create: {e}"))?);
    GenerateOperation::new(&w, "Op").map(|_| p).map_err(|e| e.to_string())
}

/// Every kind that plans on this block with a 6 mm cutter plans with a small one too,
/// with the numbers that it starts with. The kinds that need other work (picked
/// holes, a lathe, a rotary axis) are named in the output. Two kinds start with a
/// size of the part that a very small cutter does not make, the width of a chamfer
/// or of a broken edge: those are refused by name.
#[test]
fn a_new_untouched_operation_plans_with_a_small_mill() {
    let dir = std::env::temp_dir().join(format!("camcraft-start-steps-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let part = dir.join("part.obj");
    let corners = |z: f64| format!("v 0 0 {z}\nv 11 0 {z}\nv 11 11 {z}\nv 0 11 {z}\n");
    let faces = "f 1 4 3\nf 1 3 2\nf 5 6 7\nf 5 7 8\nf 1 2 6\nf 1 6 5\nf 2 3 7\nf 2 7 6\nf 3 4 8\nf 3 8 7\nf 4 1 5\nf 4 5 8\n";
    std::fs::write(&part, format!("{}{}{faces}", corners(0.0), corners(1.0))).expect("part");
    const SIZES: [(&str, &str, f64); 2] = [("2D Chamfer", "mm chamfer reaches", 1.0), ("Deburr", "the break reaches", 2.0)];
    let (mut planned, mut other, mut refused) = (Vec::new(), Vec::new(), Vec::new());
    for (kind, info) in KindInfo::ALL.iter().enumerate() {
        let src = SrcRef::Entity("part".into());
        let mut why = String::new();
        let mut any = false;
        for name in ["EM-0600-4FL", "BN-0600", "CM-0600-90"] {
            if let Err(e) = plans(&sized(name, 6.0), &part, kind, &src) {
                why = e;
                continue;
            }
            any = true;
            // The loops of these two take a minute to plan with a finer cutter in a
            // debug build.
            let loops = ["2D Adaptive", "Trochoidal slot"].contains(&info.label);
            for d in [3.0, 2.0, 1.0].into_iter().filter(|d| !loops || *d == 3.0) {
                if let Err(e) = plans(&sized(name, d), &part, kind, &src) {
                    if SIZES.iter().any(|(kind, why, most)| info.label == *kind && e.contains(why) && d <= *most) {
                        continue;
                    }
                    refused.push(format!("{} with {name} of {d} mm: {e}", info.label));
                }
            }
        }
        if any { planned.push(info.label) } else { other.push(format!("{}: {why}", info.label)) }
    }
    let _ = std::fs::remove_dir_all(&dir);
    eprintln!("{} kinds plan: {planned:?}\nnot on this block: {other:#?}", planned.len());
    assert!(refused.is_empty(), "{refused:#?}");
    assert!(planned.len() >= 18, "the kinds were reached: {planned:?}");
}

/// The first depth and the first stepover of each kind that cuts in levels, with a
/// mill of 1 mm: inside its flutes and its diameter.
#[test]
fn no_kind_starts_deeper_than_the_flutes_or_wider_than_the_cutter() {
    let mut seen = Vec::new();
    for d in [1.0_f64, 3.0, 50.0] {
        for name in ["EM-0600-4FL", "BN-0600"] {
            let t = Tool { flute_len: 2.0 * d.min(10.0), ..sized(name, d) };
            for (kind, info) in KindInfo::ALL.iter().enumerate() {
                let mut p = seed_params(kind);
                seed_for_tool(&new_world(), &mut p, &t);
                let (down, over) = camcraft_app::cutting_rows::steps_mut(&mut p);
                if let Some(down) = down {
                    assert!(*down <= t.flute_len.min(d.max(0.5)), "{} D{d}: {down} deep", info.label);
                    seen.push(info.label);
                }
                if let Some(over) = over {
                    assert!(*over <= d, "{} D{d}: {over} wide", info.label);
                }
            }
        }
    }
    for kind in ["Face", "Trace", "Engrave", "Bore", "Multi-Axis Rough", "Rotary Offset", "V-Carve"] {
        assert!(seen.contains(&kind), "{kind} was not read: {seen:?}");
    }
}
