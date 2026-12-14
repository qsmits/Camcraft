//! #6550: the detected hole centres of the public plate
//! `testdata/models/plate/interface_plate_y.step` sit on the axes of the
//! model's own cylinder faces (its STEP B-rep), within 0.005 mm.
//!
//! The axes below are the `CYLINDRICAL_SURFACE` placements of the STEP
//! file. The two M8 holes (thread minor radius 3.38975, major 4.085) have
//! their axis at X 6.05701265953979 and X 38.0570126595398, Y 131 in the
//! model itself, not at X 6.0 and X 38.0.
//!
//! Gate map: covers app::operation::material_holes, motion::drilling::recognize.

use super::Client;
use serde_json::{json, Value};

const PLATE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../testdata/models/plate/interface_plate_y.step");

/// Hole axes (X, Y) of the plate, read from its `CYLINDRICAL_SURFACE` entities.
const AXES: [(f64, f64); 12] = [
    (6.05701265953979, 131.0),
    (38.0570126595398, 131.0),
    (6.0, 20.0),
    (38.0, 20.0),
    (6.0, 56.0),
    (38.0, 56.0),
    (6.0, 123.0),
    (38.0, 123.0),
    (6.0, 159.0),
    (38.0, 159.0),
    (6.0, 111.0),
    (38.0, 111.0),
];

/// Done means of #6550: a centre within 0.005 mm of the model.
const TOL: f64 = 0.005;

fn detected() -> Vec<Value> {
    let mut c = Client::new();
    c.request("initialize", json!({ "protocolVersion": "2025-06-18" }));
    let model = c.ok("import_model", json!({ "path": PLATE }))["model"].as_str().expect("the model's name").to_owned();
    c.ok("add_tool", json!({ "catalog": "DR-0400" }));
    c.ok("add_operation", json!({ "kind": "drill", "tool": "DR-0400", "source": model, "name": "H1" }));
    c.ok("detect_holes", json!({ "name": "H1" }));
    let job = c.ok("get_job", json!({}));
    let op = job["operations"].as_array().and_then(|o| o.iter().find(|o| o["name"] == "H1")).cloned().expect("H1");
    op["params"]["drill"]["holes"].as_array().cloned().unwrap_or_default()
}

fn xy(h: &Value) -> (f64, f64) {
    (h["xy"][0].as_f64().expect("x"), h["xy"][1].as_f64().expect("y"))
}

fn off(p: (f64, f64), a: (f64, f64)) -> f64 {
    (p.0 - a.0).hypot(p.1 - a.1)
}

#[test]
fn the_plate_m8_centres_sit_on_the_model_cylinder_axes_within_five_microns() {
    let holes = detected();
    let list: Vec<String> = holes
        .iter()
        .map(|h| format!("xy {:?} r {} z {}..{}", xy(h), h["radius"], h["entry_z"], h["floor_z"]))
        .collect();
    eprintln!("#6550 detected holes:\n{}", list.join("\n"));
    for m8 in &AXES[..2] {
        let best = holes.iter().map(|h| off(xy(h), *m8)).fold(f64::INFINITY, f64::min);
        assert!(best <= TOL, "M8 axis {m8:?}: nearest detected centre is {best:.6} mm off; holes:\n{}", list.join("\n"));
    }
    for h in &holes {
        let best = AXES.iter().map(|a| off(xy(h), *a)).fold(f64::INFINITY, f64::min);
        assert!(best <= TOL, "detected centre {:?} is {best:.6} mm off every model axis", xy(h));
    }
}
