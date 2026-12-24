//! Provenance: original boxes on and between the depth reader's sample planes.
//! A contour follows the selected top face. The solid law must still see the entire mesh.
use super::*;
use crate::common::solid_part::{plate_cell, walls};
use camcraft_app::tools::{Tool, ToolKind};
use camcraft_app::verify::Warning;

fn flat() -> Tool {
    catalog().into_iter().find(|(n, _)| *n == TOOL).unwrap().1
}

fn run(mesh: Mesh, tool: Tool, taper: bool) -> (World, History) {
    let (world, mut h) = world_with(mesh, 130., 10., Point3::new(50., 10., 0.));
    h.execute(&world, AddTool::new(&world, "Test", tool).expect("add tool"));
    let params = if taper {
        // Only flat and bull mills can be used on a Contour. A V-bit runs through Trace.
        OpParams::Trace {
            clearance_z: Height::fixed(20.),
            retract_z: None,
            top_z: Height::fixed(10.),
            bottom_z: Height::fixed(0.),
            stepdown: 10.,
            feed: 800.,
            plunge_feed: 200.,
            climb: true,
            tilt: None,
            picks: Default::default(),
            edge: None,
        }
    } else {
        let mut p = contour_params(10., 0., Side::Outside);
        if let OpParams::Contour { stepdown, .. } = &mut p {
            *stepdown = 10.;
        }
        p
    };
    let src = SrcRef::Selection(vec![GeoSel {
        entity: "part".into(),
        feature: top_face_sel(&world, 10.),
    }]);
    let op = CreateOperation::new(&world, "Sweep", "Test", src, params).expect("create");
    h.execute(&world, op);
    h.execute(&world, GenerateOperation::new(&world, "Sweep").expect("generate"));
    (world, h)
}

fn verify_and_post(mesh: Mesh, tool: Tool, taper: bool, body: bool) -> Toolpath {
    let (world, _h) = run(mesh, tool, taper);
    let e = model::find_by_name(&world, "Sweep").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("path");
    let blockers: Vec<_> = tp.warnings.iter().filter(|w| w.blocks_post()).collect();
    assert!(!blockers.is_empty(), "unexpectedly clear path: {:?}", tp.path);
    assert!(
        blockers.iter().all(|w| if body {
            matches!(w, Warning::ShankHit { part: true, .. })
        } else {
            matches!(w, Warning::Gouge { .. })
        }),
        "{blockers:?}"
    );
    let out = std::env::current_exe().expect("test binary").with_file_name(format!(
        "blocked-{}-{:?}.nc",
        std::process::id(),
        std::thread::current().id()
    ));
    assert!(!out.exists());
    let err = posting::post_setup(&world, &out).expect_err("the full verifier must hold this program");
    assert!(!out.exists(), "a held post wrote a file");
    assert!(err.contains("blocked"), "{err}");
    tp.path.clone()
}

fn slab() -> Mesh {
    cube(Point3::ZERO, Point3::new(100., 20., 10.))
}

fn boss() -> Mesh {
    let mut f = slab().facets.to_vec();
    let boss = cube(Point3::new(24.5, -2., 0.), Point3::new(25.5, -0.1, 4.));
    f.extend_from_slice(&boss.facets);
    Mesh::from_facets(f)
}

#[test]
fn the_sweep_catches_the_x25_boss_between_samples() {
    let path = verify_and_post(boss(), flat(), false, false);
    assert!(path.moves.iter().any(|m| m.kind == MoveKind::Feed
        && m.to.z.abs() < 1e-6
        && (m.to.y + 3.).abs() < 1e-6
        && (m.from.y + 3.).abs() < 1e-6
        && m.from.x.min(m.to.x) < 1.
        && m.from.x.max(m.to.x) > 99.));
}

fn overhang(x: f64) -> Mesh {
    let mut f = Vec::new();
    let shell = rect(0., 0., 100., 20.);
    plate_cell(&shell, None, 0., 10., &mut f);
    for i in 0..=256 {
        let z = f64::from(i) / 32.;
        walls(&shell, z, if i == 256 { 10. } else { z + 1. / 32. }, true, &mut f);
    }
    let lip = cube(Point3::new(x - 1., -2., 9.), Point3::new(x + 1., -0.1, 9.02));
    f.extend_from_slice(&lip.facets);
    Mesh::from_facets(f)
}

#[test]
fn the_midpoint_shadow_stops_descent_at_the_overhang() {
    // At the segment midpoint the overhead shadow can stop the descent itself.
    // Even there, no move under the lip may silently pass verification.
    let (world, _h) = run(overhang(50.), flat(), false);
    let e = model::find_by_name(&world, "Sweep").expect("op");
    let tp = model::toolpath_of(&world, &e).expect("path");
    assert!(tp.path.moves.iter().all(|m| m.to.z >= 9.02 - 1e-6), "{:?}", tp.path);
}

#[test]
fn the_sweep_catches_the_overhang_past_the_256th_flank_height() {
    // Between the endpoint and midpoint, the lip misses the shadow samples
    // and lies above all 256 flank probes. The full sweep must stop the post.
    verify_and_post(overhang(25.), flat(), false, false);
}

#[test]
fn a_bull_nose_gouge_refuses_the_post() {
    verify_and_post(
        boss(),
        Tool {
            kind: ToolKind::BullNose,
            corner_r: 1.,
            ..flat()
        },
        false,
        false,
    );
}

#[test]
fn a_taper_gouge_refuses_the_post() {
    let v_bit = Tool {
        kind: ToolKind::Taper,
        tip_angle: 90.,
        ..flat()
    };
    verify_and_post(slab(), v_bit, true, false);
}

#[test]
fn a_wide_shank_refuses_the_post() {
    let tool = Tool {
        flute_len: 6.,
        shank_d: 10.,
        shank_len: 20.,
        ..flat()
    };
    verify_and_post(slab(), tool, false, true);
}

#[test]
fn a_holder_above_a_clear_shank_refuses_the_post() {
    let tool = Tool {
        flute_len: 6.,
        shank_d: 6.,
        shank_len: 2.,
        holder_d: 20.,
        holder_len: 30.,
        ..flat()
    };
    verify_and_post(slab(), tool, false, true);
}
