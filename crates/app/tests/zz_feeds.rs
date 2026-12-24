//! Throwaway: S and the feeds of each kind, new, after a material and after a tool.
use camcraft_app::commands::{AddTool, CreateOperation, EditOperationLinks, EditOperationParams, History, SetStock, SetStockMaterial};
use camcraft_app::operation::{KindInfo, SrcRef, seed_for_tool, seed_params};
use camcraft_app::stock::StockShape;
use camcraft_app::tool_cutting_rows::CuttingRow;
use camcraft_app::tools::{Tool, WorkMaterial, catalog};
use camcraft_app::world::new_world;
use camcraft_app::model;

fn numbers(w: &flecs_ecs::prelude::World) -> String {
    let e = model::find_by_name(w, "Op").expect("op");
    let op = model::operation_of(w, &e).expect("op");
    let t = model::find_by_name(w, &op.tool).and_then(|t| model::tool_of(w, &t)).expect("tool");
    let v = serde_json::to_value(&op.params).expect("json");
    let mut s = format!("S{:.0}", camcraft_app::posting::posted_rpm_in(w, &op, &t));
    fn walk(v: &serde_json::Value, s: &mut String) {
        if let serde_json::Value::Object(m) = v {
            for k in ["feed", "plunge_feed", "stepover", "stepdown", "peck", "helix_radius"] {
                if let Some(n) = m.get(k).and_then(serde_json::Value::as_f64) { s.push_str(&format!(" {k}={n:.3}")); }
            }
            for x in m.values() { if x.is_object() { walk(x, s); } }
        }
    }
    walk(&v, &mut s);
    s
}

#[test]
#[ignore]
fn zz_feed_table() {
    let get = |n: &str| catalog().into_iter().find(|(m, _)| *m == n).map(|(_, t)| t).expect("tool");
    let rows = |t: Tool, k: f64| Tool { cutting: vec![CuttingRow { stepdown: Some(1.0), ..CuttingRow::plain(Some(WorkMaterial::MildSteel), 1500.0 * k, 120.0 * k) }, CuttingRow::plain(Some(WorkMaterial::Aluminium6061), 9000.0 * k, 1800.0 * k)], ..t };
    for (i, k) in KindInfo::ALL.iter().enumerate() {
        for (a, b) in [("EM-0600-4FL", "EM-1000-4FL"), ("DR-0600", "DR-0800")] {
            for typed in [false, true] {
                let (w, mut h) = (new_world(), History::default());
                let old = rows(get(a), 1.0);
                h.execute(&w, AddTool::new(&w, "OLD", old.clone()).expect("old"));
                h.execute(&w, AddTool::new(&w, "NEW", rows(get(b), 0.8)).expect("new"));
                h.execute(&w, SetStock::new(&w, StockShape::Box { dx: 60.0, dy: 60.0, dz: 20.0 }, Default::default()).expect("stock"));
                let mut p = seed_params(i);
                seed_for_tool(&w, &mut p, &old);
                let Ok(c) = CreateOperation::new(&w, "Op", "OLD", SrcRef::Stock, p) else { continue };
                h.execute(&w, c);
                if typed {
                    let e = model::find_by_name(&w, "Op").expect("op");
                    let mut v = serde_json::to_value(&model::operation_of(&w, &e).expect("op").params).expect("json");
                    fn put(v: &mut serde_json::Value) -> bool {
                        if let serde_json::Value::Object(m) = v {
                            if m.contains_key("feed") { m.insert("feed".into(), serde_json::json!(777.0)); return true; }
                            return m.values_mut().any(put);
                        }
                        false
                    }
                    if !put(&mut v) { continue; }
                    let Ok(p) = serde_json::from_value(v) else { continue };
                    let Ok(c) = EditOperationParams::new(&w, "Op", p) else { continue };
                    h.execute(&w, c);
                }
                let tag = format!("FEED {}|{a}|{}", k.label, if typed { "typed F777" } else { "untouched" });
                println!("{tag}|1 new|{}", numbers(&w));
                h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::MildSteel)).expect("steel"));
                println!("{tag}|2 steel|{}", numbers(&w));
                h.execute(&w, SetStockMaterial::new(&w, Some(WorkMaterial::Aluminium6061)).expect("alu"));
                println!("{tag}|3 aluminium|{}", numbers(&w));
                if let Ok(c) = EditOperationLinks::new(&w, "Op", Some("NEW".into()), None) { h.execute(&w, c); println!("{tag}|4 other tool|{}", numbers(&w)); }
            }
        }
    }
}
