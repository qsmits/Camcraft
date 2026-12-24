//! The holes with a drawn thread that Generate would refuse to a Drill: its
//! tap drill cuts the drawn wall. A new Drill and Detect holes leave them out.
//! The judge is Generate's own: the solid law of `generate::contain_into`, with
//! the allowance of a Tap or Thread on the same hole (`tap_pair`, #6125), read
//! for one stroke down each hole. No second rule is made here.
//! Provenance: our own glue over our own laws.

use std::sync::Mutex;

use flecs_ecs::prelude::World;

use super::generate::{DepthLaw, contain_into};
use super::{Hole, OpParams, SrcRef, material, material_holes::hole_scan, tap_core, tap_pair};
use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Point3;
use crate::tools::Tool;
use crate::verify::{Cutter, Warning};

/// Answers for one recognition of one placed model: the drill's diameter and
/// its allowance as bits, and the holes that it cuts or not.
type Key = (u64, u64);
#[derive(Default)]
pub(super) struct Strokes(Mutex<Vec<(Key, Hole, bool)>>);

/// Which of `holes` the drill `tool` cuts into the finished part, as Generate
/// judges the operation `name` on that one hole. A model that cannot be read
/// says nothing here; Generate then refuses it by name.
pub(super) fn cut(world: &World, name: &str, setup: Option<&str>, src: &SrcRef, params: &OpParams, tool: &Tool, holes: &[Hole]) -> Vec<bool> {
    let allow: Vec<Option<f64>> = holes
        .iter()
        .map(|h| tap_pair::allowance(tap_pair::pair_with(world, name, tool, &on(params, &[*h]), setup).as_ref()))
        .collect();
    let mut out = vec![false; holes.len()];
    let mut groups: Vec<Option<f64>> = Vec::new();
    for a in &allow {
        if !groups.contains(a) {
            groups.push(*a);
        }
    }
    for a in groups {
        let at: Vec<usize> = (0..holes.len()).filter(|&i| allow.get(i) == Some(&a)).collect();
        let part: Vec<Hole> = at.iter().filter_map(|&i| holes.get(i).copied()).collect();
        for (i, hit) in at.into_iter().zip(strokes(world, setup, src, params, tool, a, &part)) {
            if let Some(o) = out.get_mut(i) {
                *o = hit;
            }
        }
    }
    out
}

/// As [`cut`], once a Tap of the thread `major` x `pitch` stands on the holes.
pub(super) fn cut_after_a_tap(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, tool: &Tool, (major, pitch): (f64, f64), holes: &[Hole]) -> bool {
    let Some(allow) = tap_pair::tap_allowance(major, pitch, tool.diameter) else {
        return true;
    };
    strokes(world, setup, src, params, tool, Some(allow), holes).contains(&true)
}

fn on(params: &OpParams, holes: &[Hole]) -> OpParams {
    let mut p = params.clone();
    if let OpParams::Drill { holes: list, cross, .. } = &mut p {
        *list = holes.to_vec();
        cross.clear();
    }
    p
}

fn strokes(world: &World, setup: Option<&str>, src: &SrcRef, params: &OpParams, tool: &Tool, allow: Option<f64>, holes: &[Hole]) -> Vec<bool> {
    let none = vec![false; holes.len()];
    let Ok(scan) = hole_scan::read(world, setup, src) else { return none };
    let key: Key = (tool.diameter.to_bits(), allow.map_or(0, f64::to_bits));
    let known = |h: &Hole| {
        let memo = scan.strokes.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
        memo.iter().find(|(k, at, _)| *k == key && at == h).map(|(_, _, hit)| *hit)
    };
    if let Some(all) = holes.iter().map(known).collect::<Option<Vec<bool>>>() {
        return all;
    }
    let Ok(m) = material::judged_material(world, setup, src) else { return none };
    let params = on(params, holes);
    let judged = tap_core::core_tool(tool, &params, allow).unwrap_or_else(|| tool.clone());
    // Down the wall and not to the floor: the drill's point is not judged here.
    let stroke = |h: &Hole| {
        let deep = (h.entry_z - h.floor_z).max(0.0);
        let to = h.entry_z - (deep - h.radius).max(deep * 0.5);
        Move::new(MoveKind::Feed, Point3::new(h.xy.x, h.xy.y, h.entry_z), Point3::new(h.xy.x, h.xy.y, to), Some(100.0))
    };
    let path = Toolpath { moves: holes.iter().map(stroke).collect(), ..Toolpath::default() };
    let mut warns = Vec::new();
    contain_into(&mut warns, &path, &m.facets, &Cutter::of(&judged), DepthLaw::Contain, 0.0, m.excess, m.file_tolerance, &params, &[]);
    let hits: Vec<bool> = (0..holes.len()).map(|i| warns.iter().any(|w| matches!(w, Warning::Gouge { at } if *at == i))).collect();
    let mut memo = scan.strokes.0.lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    if memo.len() > 4096 {
        memo.clear();
    }
    memo.extend(holes.iter().zip(&hits).map(|(h, hit)| (key, *h, *hit)));
    hits
}
