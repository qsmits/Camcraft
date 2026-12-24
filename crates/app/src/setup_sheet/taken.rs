//! The STOCK section of a setup that takes over the stock (#8682). Its own copy does
//! not follow the block that it was copied from, so the copy is never printed.
//!
//! - **One frame.** Each size and place is in the frame of the setup of the sheet:
//!   the operator clamps by it, and PART ALIGNMENT says so.
//! - **The real extent, or a word.** The box is that of the body itself, never the box
//!   round a turned box. Where what comes in is not known, or is known to a grid cell
//!   only, the section says so.
//! - **What comes in is the program simulation** (`stock_sim::incoming_body`), when it
//!   reads the block that is on the machine: the block of the origin, or a copy that is
//!   still that block (#8681). A block that nothing cut is read by itself.
//!
//! Provenance: our own text over `setup_stock`; the extent of a turned box and of a
//! turned cylinder is plain vector geometry.

use flecs_ecs::prelude::World;

use super::mm;
use crate::geometry::{Point3, quat_rotate_point, transform_point};
use crate::schema::Location;
use crate::setup_stock::StockSource;
use crate::stock::StockShape;
use crate::stock_sim::{self, Cut};
use crate::{active_program, model, program_entry, setup, setup_align, setup_relative, setup_stock, stock_follow};

/// The room that a body takes, and its volume.
struct Room {
    lo: [f64; 3],
    hi: [f64; 3],
    volume: f64,
    /// A model: its sides can end in a point.
    model: bool,
    /// How far it is known, mm, where that is no exact reading.
    cell: Option<f64>,
}

/// The lines for setup `name`; false when the carry is refused, and nothing is said.
pub(super) fn render(world: &World, name: &str, out: &mut String) -> bool {
    let Some((origin, _, turn)) = setup_stock::carried_origin_stock(world, Some(name)) else { return false };
    let order = setup::names(world);
    let (at, here) = (setup::rank(&order, Some(&origin)), setup::rank(&order, Some(name)));
    let (mut cuts, mut left_out) = (Vec::new(), None);
    for (op_name, e) in active_program::active(world) {
        let rank = setup::rank(&order, program_entry::effective_setup(world, &e).as_deref());
        let Some(op) = model::operation_of(world, &e).filter(|_| rank < here) else { continue };
        match stock_sim::cut_of(world, &op) {
            Cut::Counted => cuts.push(rank),
            Cut::NotCounted if rank >= at => left_out = Some(op_name),
            _ => {}
        }
    }
    // An empty setup between: the simulation passes its block by.
    let passed_by = cuts.iter().any(|r| *r < at) && !cuts.contains(&at);
    let block = room(world, &origin, turn);
    let comes_in = if let Some(op) = left_out {
        Some(Err(format!("'{op}' cuts the block, and the simulation does not count that cut")))
    } else if cuts.is_empty() {
        None
    } else if let Some(copy) = old_copy(world, &order, &cuts, at, here, passed_by) {
        Some(Err(format!("the simulation reads the copy in '{copy}', and that is not the block of '{origin}' now")))
    } else {
        Some(incoming(world, name, block.as_ref().filter(|_| !passed_by)))
    };
    match (&comes_in, &block) {
        (Some(Ok(r)), _) => {
            size(r, out);
            out.push_str(&format!("  incoming {}  volume {} mm3\n", ends(r), mm(r.volume)));
            if let Some(cell) = r.cell {
                out.push_str(&format!("  these numbers are known to {} mm only: the grid of the simulation\n", mm(cell)));
            }
        }
        (no, block) => {
            if let Some(Err(why)) = no {
                out.push_str(&format!("  incoming not known: {why}\n"));
            }
            if let Some(r) = block.as_ref().filter(|_| !passed_by) {
                size(r, out);
                out.push_str(&format!("  uncut    {}\n", ends(r)));
            }
        }
    }
    if passed_by {
        out.push_str(&format!("  the block of {origin} is not counted: nothing is cut there\n"));
    } else {
        words(world, &origin, turn, out);
    }
    true
}

/// The setup whose own copy the program simulation reads on its way to setup `here`,
/// where that copy is another block than the one of setup `at`. It starts on the stock
/// of the first cut, and it clips to the own stock of a setup that holds the part as the
/// last cut did (`stock_sim::carry::entry`).
fn old_copy(world: &World, order: &[String], cuts: &[usize], at: usize, here: usize, passed_by: bool) -> Option<String> {
    let mut last = if passed_by {
        cuts.iter().copied().filter(|r| *r < at).max()?
    } else {
        cuts.iter().copied().filter(|r| *r >= at).min()?
    };
    let mut read = Vec::new();
    if last > at {
        read.push(last);
    }
    let mut steps: Vec<usize> = cuts.iter().copied().filter(|r| *r > last).chain([here]).collect();
    steps.sort_unstable();
    steps.dedup();
    for to in steps {
        if setup_stock::between(world, &order[last], &order[to]) == StockSource::Own {
            read.push(to);
        }
        last = to;
    }
    read.into_iter().map(|r| &order[r]).find(|m| passed_by || !same_block(world, &order[at], m)).cloned()
}

/// What the program simulation leaves for `name`: never past the `block` that it is
/// cut from.
fn incoming(world: &World, name: &str, block: Option<&Room>) -> Result<Room, String> {
    let body = stock_sim::incoming_body(world, name)?;
    // A hull is too large, by up to the whole cut.
    if body.is_hull() {
        return Err("after this turn, or with an open mesh, the simulation has only a hull of it".into());
    }
    let (lo, hi) = body.holding_bounds().ok_or_else(|| format!("no material reaches setup '{name}'"))?;
    let (mut lo, mut hi) = ([lo.x, lo.y, lo.z], [hi.x, hi.y, hi.z]);
    // The grid reads the sides on its lines: a point of a side between two of them is
    // not seen. A side that nothing cut is the one of the block.
    let mut rough = block.is_none_or(|b| b.model);
    if let Some(b) = block {
        for k in 0..3 {
            (lo[k], hi[k]) = (lo[k].max(b.lo[k]), hi[k].min(b.hi[k]));
            rough |= k < 2 && (lo[k] - b.lo[k] > 1e-6 || b.hi[k] - hi[k] > 1e-6);
        }
    }
    // The next line can be a cell off, and a turned face half a cell more
    // (`carry::side_on_note`).
    let cell = rough.then_some(1.5 * body.dex.cell);
    Ok(Room { lo, hi, volume: body.volume(), model: false, cell })
}

/// Is the own copy of `setup` still the block of `origin`: the same room and volume?
fn same_block(world: &World, origin: &str, setup: &str) -> bool {
    let Ok(turn) = setup_relative::transform_between(world, origin, setup) else { return false };
    let (Some(a), Some(b)) = (room(world, origin, turn), room(world, setup, Location::default())) else { return false };
    let near = |k: usize| (a.lo[k] - b.lo[k]).abs() < 1e-6 && (a.hi[k] - b.hi[k]).abs() < 1e-6;
    (0..3).all(near) && (a.volume - b.volume).abs() < 1e-3
}

/// The real extent of the uncut block of `setup`, seen through `turn`.
fn room(world: &World, setup: &str, turn: Location) -> Option<Room> {
    let e = setup::stock_entity(world, Some(setup))?;
    let to = setup_align::compose(turn, model::transform_of(world, &e).unwrap_or_default());
    let axis = |x: f64, y: f64, z: f64| {
        let v = quat_rotate_point(to.rot, Point3::new(x, y, z));
        [v.x, v.y, v.z]
    };
    let (x, y, z) = (axis(1.0, 0.0, 0.0), axis(0.0, 1.0, 0.0), axis(0.0, 0.0, 1.0));
    // Half the room on each axis, round the middle of the body.
    let round = |high: f64, half: [f64; 3], volume: f64| {
        let c = transform_point(Point3::new(0.0, 0.0, 0.5 * high), to.pos, to.rot);
        let c = [c.x, c.y, c.z];
        Room { lo: std::array::from_fn(|k| c[k] - half[k]), hi: std::array::from_fn(|k| c[k] + half[k]), volume, model: false, cell: None }
    };
    let room = match model::stock_def_of(world, &e)? {
        StockShape::Box { dx, dy, dz } => {
            let half = std::array::from_fn(|k| 0.5 * (x[k].abs() * dx + y[k].abs() * dy + z[k].abs() * dz));
            round(dz, half, dx * dy * dz)
        }
        StockShape::Cylinder { diameter, height } => {
            let half = std::array::from_fn(|k| 0.5 * (z[k].abs() * height + (1.0 - z[k] * z[k]).max(0.0).sqrt() * diameter));
            round(height, half, std::f64::consts::FRAC_PI_4 * diameter * diameter * height)
        }
        StockShape::FromModel { .. } => {
            let mut r = Room { lo: [f64::INFINITY; 3], hi: [f64::NEG_INFINITY; 3], volume: 0.0, model: true, cell: None };
            for t in model::facets_of(world, &e)?.iter() {
                let [a, b, c] = [t.a, t.b, t.c].map(|p| {
                    let p = transform_point(p, to.pos, to.rot);
                    [p.x, p.y, p.z]
                });
                for (k, v) in [a, b, c].into_iter().flat_map(|p| p.into_iter().enumerate()) {
                    (r.lo[k], r.hi[k]) = (r.lo[k].min(v), r.hi[k].max(v));
                }
                let n = [b[1] * c[2] - b[2] * c[1], b[2] * c[0] - b[0] * c[2], b[0] * c[1] - b[1] * c[0]];
                r.volume += (a[0] * n[0] + a[1] * n[1] + a[2] * n[2]) / 6.0;
            }
            r
        }
    };
    (0..3).all(|k| room.lo[k].is_finite() && room.hi[k].is_finite()).then_some(room)
}

/// What the block was before any cut, and if its box is only the room that it takes.
fn words(world: &World, origin: &str, turn: Location, out: &mut String) {
    let Some(e) = setup::stock_entity(world, Some(origin)) else { return };
    let rot = setup_align::compose(turn, model::transform_of(world, &e).unwrap_or_default()).rot;
    let (what, square) = match model::stock_def_of(world, &e) {
        Some(StockShape::Cylinder { diameter, height }) => {
            let v = quat_rotate_point(rot, Point3::new(0.0, 0.0, 1.0));
            let along = [("X", v.x), ("Y", v.y), ("Z", v.z)].into_iter().find(|(_, c)| c.abs() > 1.0 - 1e-9);
            let lies = along.map_or_else(String::new, |(axis, _)| format!(" along {axis}"));
            (format!("a round bar, DIA {}  LENGTH {}{lies}", mm(diameter), mm(height)), along.is_some())
        }
        Some(StockShape::FromModel { source }) => (format!("from model '{source}'"), stock_follow::is_square(rot)),
        _ => ("a box".to_owned(), stock_follow::is_square(rot)),
    };
    out.push_str(&format!("  uncut it is the block of {origin}: {what}\n"));
    if !square {
        out.push_str("  the block leans in this setup: the box is the room that it takes, not its size\n");
    }
}

fn size(r: &Room, out: &mut String) {
    let d = |k: usize| tidy(r.hi[k] - r.lo[k]);
    out.push_str(&format!("  box      X {}  Y {}  Z {}\n", d(0), d(1), d(2)));
}

fn ends(r: &Room) -> String {
    let p = |v: [f64; 3]| v.map(tidy).join(", ");
    format!("min ({})  max ({})", p(r.lo), p(r.hi))
}

/// A turn leaves its last digits: no "-0.000" on the sheet.
fn tidy(v: f64) -> String {
    mm(if v.abs() < 5e-4 { 0.0 } else { v })
}
