//! #7035 probe (not for merge): zigzag 3D Pocket through the app
//! pipeline (stock box, verify) around two islands with a channel.

mod area_support;

use area_support::*;
use camcraft_app::commands::GenerateOperation;
use camcraft_app::geometry::{Mesh, Triangle};
use camcraft_app::links::{Link, Links};

fn voxel_mesh(xs: &[f64], ys: &[f64], zs: &[f64], solid: impl Fn(usize, usize, usize) -> bool) -> Mesh {
    let (nx, ny, nz) = (xs.len() - 1, ys.len() - 1, zs.len() - 1);
    let at = |i: isize, j: isize, k: isize| {
        let inside = |v: isize, n: usize| v >= 0 && (v as usize) < n;
        inside(i, nx) && inside(j, ny) && inside(k, nz) && solid(i as usize, j as usize, k as usize)
    };
    let mut f = Vec::new();
    let mut quad = |c: [Point3; 4], n: [f64; 3]| {
        let (a, b, d) = (c[0], c[1], c[2]);
        let u = [b.x - a.x, b.y - a.y, b.z - a.z];
        let v = [d.x - a.x, d.y - a.y, d.z - a.z];
        let cr = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
        let c = if cr[0] * n[0] + cr[1] * n[1] + cr[2] * n[2] > 0.0 { c } else { [c[3], c[2], c[1], c[0]] };
        f.push(Triangle::new(c[0], c[1], c[2]));
        f.push(Triangle::new(c[0], c[2], c[3]));
    };
    for i in 0..nx {
        for j in 0..ny {
            for k in 0..nz {
                if !solid(i, j, k) {
                    continue;
                }
                let (ii, jj, kk) = (i as isize, j as isize, k as isize);
                let (x0, x1, y0, y1, z0, z1) = (xs[i], xs[i + 1], ys[j], ys[j + 1], zs[k], zs[k + 1]);
                let p = Point3::new;
                if !at(ii - 1, jj, kk) {
                    quad([p(x0, y0, z0), p(x0, y1, z0), p(x0, y1, z1), p(x0, y0, z1)], [-1.0, 0.0, 0.0]);
                }
                if !at(ii + 1, jj, kk) {
                    quad([p(x1, y0, z0), p(x1, y1, z0), p(x1, y1, z1), p(x1, y0, z1)], [1.0, 0.0, 0.0]);
                }
                if !at(ii, jj - 1, kk) {
                    quad([p(x0, y0, z0), p(x1, y0, z0), p(x1, y0, z1), p(x0, y0, z1)], [0.0, -1.0, 0.0]);
                }
                if !at(ii, jj + 1, kk) {
                    quad([p(x0, y1, z0), p(x1, y1, z0), p(x1, y1, z1), p(x0, y1, z1)], [0.0, 1.0, 0.0]);
                }
                if !at(ii, jj, kk - 1) {
                    quad([p(x0, y0, z0), p(x1, y0, z0), p(x1, y1, z0), p(x0, y1, z0)], [0.0, 0.0, -1.0]);
                }
                if !at(ii, jj, kk + 1) {
                    quad([p(x0, y0, z1), p(x1, y0, z1), p(x1, y1, z1), p(x0, y1, z1)], [0.0, 0.0, 1.0]);
                }
            }
        }
    }
    Mesh::from_facets(f)
}

/// Plate Z 0..5 over 70 x 50, a left island to Z 20, a right island to
/// Z 20 (`tall`) or Z 7, a channel of width `c` between them.
fn part(c: f64, tall: bool) -> Mesh {
    let xs = [-35.0, -22.0, -c / 2.0, c / 2.0, 20.0, 35.0];
    let ys = [-25.0, -14.0, -10.0, 14.0, 16.0, 25.0];
    voxel_mesh(&xs, &ys, &[0.0, 5.0, 7.0, 20.0], |i, j, k| {
        k == 0 || (i == 1 && (1..=2).contains(&j)) || (i == 3 && (2..=3).contains(&j) && (k == 1 || tall))
    })
}

fn world(c: f64, tall: bool) -> World {
    let world = new_world();
    let mut h = History::default();
    h.execute(&world, ImportModel::from_mesh("part", part(c, tall)));
    let stock = StockShape::Box { dx: 70.0, dy: 50.0, dz: 22.0 };
    h.execute(&world, SetStock::new(&world, stock, Location::default()).expect("stock"));
    let tool = catalog().into_iter().find(|(n, _)| *n == TOOL).map(|(_, t)| t).expect("catalog");
    h.execute(&world, AddTool::new(&world, TOOL, tool).expect("tool"));
    world
}

fn params(strategy: PocketStrategy, level: Link, shell: bool, stl: f64, stepdown: f64) -> OpParams {
    OpParams::Pocket3D {
        pass_start: Default::default(),
        links: Links { level, ..Links::ROUGH3D },
        stepover: 4.0,
        stock_to_leave: stl,
        clearance_z: Height::fixed(40.0),
        retract_z: Some(Height::fixed(26.0)),
        top_z: Height::fixed(22.0),
        bottom_z: Height::fixed(5.0),
        stepdown,
        feed: 1200.0,
        plunge_feed: 300.0,
        climb: true,
        strategy,
        entry: Entry3D::Helix,
        helix_radius: 2.0,
        rest_rough: false,
        optimal_load: camcraft_app::load::DEFAULT_OPTIMAL_LOAD,
        feed_opt: false,
        shell,
        method: camcraft_app::machining2d::AdaptiveMethod::Spiral,
        picks: Default::default(),
    }
}

#[test]
fn probe_7035_app_zigzag_crossings() {
    let mut bad = Vec::new();
    let mut runs = 0;
    for strategy in [PocketStrategy::Zigzag, PocketStrategy::Auto] {
        for level in [Link::KeepDown, Link::Clearance] {
            for shell in [false, true] {
                for c in [11.0, 13.0, 16.0] {
                    for tall in [true, false] {
                        for (stl, sd) in [(0.0, 3.0), (0.5, 2.0)] {
                            let w = world(c, tall);
                            let mut h = History::default();
                            let p = params(strategy, level, shell, stl, sd);
                            h.execute(&w, CreateOperation::new(&w, "p", TOOL, SrcRef::Entity("part".into()), p).expect("create"));
                            h.execute(&w, GenerateOperation::new(&w, "p").expect("generate"));
                            let e = model::find_by_name(&w, "p").expect("op");
                            let case = format!("{strategy:?} {level:?} shell{shell} c{c} tall{tall} stl{stl} sd{sd}");
                            let Some(cached) = model::toolpath_of(&w, &e) else {
                                bad.push(format!("{case}: no path, status {:?}", operation::status_of(&w, &e)));
                                continue;
                            };
                            runs += 1;
                            let cross: Vec<String> =
                                cached.warnings.iter().filter(|x| format!("{x:?}").contains("Crossing")).map(|x| format!("{x:?}")).collect();
                            if !cross.is_empty() {
                                let t = &cached.path;
                                let mut ctx = Vec::new();
                                for x in &cross {
                                    let nums: Vec<usize> = x.split(|ch: char| !ch.is_ascii_digit()).filter_map(|s| s.parse().ok()).collect();
                                    for &i in nums.iter().take(2) {
                                        for k in i.saturating_sub(3)..=(i + 2).min(t.moves.len() - 1) {
                                            let m = &t.moves[k];
                                            ctx.push(format!(
                                                "#{k} {:?} ({:.3},{:.3},{:.3})->({:.3},{:.3},{:.3})",
                                                m.kind, m.from.x, m.from.y, m.from.z, m.to.x, m.to.y, m.to.z
                                            ));
                                        }
                                    }
                                }
                                bad.push(format!("{case}: {cross:?}\n  {}\n  notes {:?}", ctx.join("\n  "), t.notes));
                            }
                        }
                    }
                }
            }
        }
    }
    eprintln!("app runs {runs}");
    assert!(bad.is_empty(), "{} of {runs} cases:\n{}", bad.len(), bad.join("\n"));
}
