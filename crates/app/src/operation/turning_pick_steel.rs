//! A turning tool's cutting edge, and a boring bar's head and shank,
//! against the setup's fixtures and chuck on every move (#8352).
//!
//! The path of an insert carries its nose CENTRE. The edge reaches one nose
//! radius past it toward the chuck, so steel is read against the full
//! outline of the edge and never from the centre up. Steel that turns with
//! the part is read revolved: it passes the tool's plane once in each turn,
//! at whatever angle it stands in the model. A round nose is read as the
//! circle it is: its box only finds what the circle then decides.
//!
//! Provenance: the existing lathe insert footprints, bore spans and continuous holder/steel intersection law.

use camcraft_tools::lathe_holder::Reach;

use crate::cl::{MoveKind, Toolpath};
use crate::fixture::FixtureBox;
use crate::geometry::{Point3, Triangle};
use crate::tools::{Tool, ToolKind};
use crate::turning::profile::Frame;
use crate::verify::{FixturePart, Warning};

use super::OpParams;
use super::kinds::Section;
use super::turning_holder::pieces_of;
use super::turning_holder_steel::{disc_meets, meets, read};
use super::turning_pick_verdict::{Links, picks};
use super::turning_rapids::SignedMeridian;

/// A conservative box around the full cutting profile in the tool frame.
/// On a boring bar the head and the shank also extend up the bore from
/// the nose. The holder, if modelled, has its own independent steel check.
fn tool_bands(tool: &Tool) -> Result<Vec<(f64, f64, Reach, FixturePart)>, String> {
    let profile = crate::stock_sim::lathe::profile_of(tool).ok_or("no turning tool profile")?;
    let (outline, round) = profile.swept_outline(0.0, 0.0, 0.0, 0.0).map_err(|e| e.to_string())?;
    let span = |axis: usize| {
        outline.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), p| {
            (lo.min(p[axis] - round), hi.max(p[axis] + round))
        })
    };
    let reach = |(x_lo, x_hi), half| Reach {
        x_lo,
        x_hi,
        y_lo: 0.0,
        y_hi: half,
    };
    let (lo, hi) = span(1);
    let lateral = if tool.kind == ToolKind::Bore {
        tool.nose_radius
    } else {
        tool.diameter.max(tool.width) * 0.5
    };
    let mut bands = vec![(lo, hi, reach(span(0), lateral), FixturePart::Flute)];
    if tool.kind == ToolKind::Bore {
        let [head, shank] = crate::turning::bar_spans(tool.diameter, tool.shank_d);
        bands.push((
            0.0,
            tool.flute_len,
            reach(head, tool.diameter * 0.5),
            FixturePart::Flute,
        ));
        bands.push((
            tool.flute_len,
            tool.flute_len + tool.shank_len,
            reach(shank, tool.shank_d * 0.5),
            FixturePart::Shank,
        ));
    }
    Ok(bands)
}

pub(super) fn hits(
    params: &OpParams,
    path: &Toolpath,
    part: &[Triangle],
    tool: &Tool,
    (turning, fixed): (&[FixtureBox], &[FixtureBox]),
) -> Result<Vec<Warning>, String> {
    if (turning.is_empty() && fixed.is_empty()) || params.kind().info().section != Section::Turning {
        return Ok(Vec::new());
    }
    let frame = Frame::about(part).map_err(|e| format!("the cutting edge cannot be judged against the fixtures: no spindle fits the part ({e})"))?;
    let links = match picks(params) {
        Some(_) => Some(Links::of(params, path, &frame).ok_or("no turning pick path to check against the fixtures")?),
        None => None,
    };
    let sm = SignedMeridian::of(&frame, path);
    let boxes = turning
        .iter()
        .map(|b| (b, true))
        .chain(fixed.iter().map(|b| (b, false)));
    let steel = boxes
        .map(|(b, turns)| {
            read(&sm, b, turns, super::GOUGE_TOL, 1.0)
                .map(|st| (st, turns))
                .ok_or("the fixture box is not finite")
        })
        .collect::<Result<Vec<_>, _>>()?;
    let bands = tool_bands(tool)?;
    // An insert and a boring bar cut with a round nose at the path's point.
    let nose = matches!(tool.kind, ToolKind::Turning | ToolKind::Bore).then_some(tool.nose_radius);
    let mut hits = Vec::new();
    for (i, m) in path.moves.iter().enumerate() {
        let link = links.as_ref().is_some_and(|l| l.role(i).is_some());
        if link && (m.arc.is_some() || !sm.in_plane(m.from, super::Z_TOL) || !sm.in_plane(m.to, super::Z_TOL)) {
            return Err("cannot check a turning pick link outside the straight meridian path".into());
        }
        let Some((pieces, _)) = pieces_of(m, &sm, super::Z_TOL) else {
            return Err(format!("the cutting edge cannot be judged against the fixtures: move {i} leaves the turning plane"));
        };
        if let Some((_, _, _, band)) = bands.iter().enumerate().find_map(|(n, b)| {
            let (z0, z1, reach, _) = b;
            let struck = steel.iter().any(|(st, turns)| {
                // The edge stands at centre height, and a circular boring
                // bar's full signed diameter already gives both extreme
                // radii: against spinning steel neither has a width.
                let revolved = Reach { y_hi: 0.0, ..*reach };
                let band = if *turns && (tool.kind == ToolKind::Bore || !link) { &revolved } else { reach };
                // The first band is the edge.
                let round = nose.filter(|_| n == 0);
                pieces.iter().any(|&(p, q)| meets(p, q, *z0, *z1, band, st) && round.is_none_or(|r| disc_meets(p, q, r, st)))
            });
            struck.then_some(b)
        }) {
            let fixture_part = if *band == FixturePart::Flute && m.kind == MoveKind::Rapid {
                FixturePart::Rapid
            } else {
                *band
            };
            hits.push(Warning::FixtureHit { at: i, fixture_part });
        }
    }
    Ok(hits)
}

/// Does `tool` meet steel anywhere in the rectangle between the points `a`
/// and `b` (world), on its way to `op`? Two operations are joined by one rapid, and a control
/// need not run it as a straight line: X can arrive before Z. The index of the struck box, turning ones first.
pub(crate) fn between(
    world: &flecs_ecs::prelude::World,
    op: &crate::schema::Operation,
    (a, b): (Point3, Point3),
    tool: &Tool,
    (turning, fixed): (&[FixtureBox], &[FixtureBox]),
) -> Result<Option<usize>, String> {
    let part = super::material_of(world, op.setup.as_deref(), &op.src).map_err(|e| e.to_string())?;
    let frame = Frame::about(&part.facets).map_err(|e| e.to_string())?;
    let mut line = crate::cl::PathBuilder::new(a);
    line.push(MoveKind::Rapid, b, None);
    let sm = SignedMeridian::of(&frame, &line.finish());
    let (p, q) = (sm.sr(a), sm.sr(b));
    let corner = (p.0.min(q.0), p.1.min(q.1));
    let (ds, dx) = ((q.0 - p.0).abs(), (q.1 - p.1).abs());
    // A drill stands on the spindle: the turning laws have no profile of it.
    let bands = match crate::stock_sim::lathe::profile_of(tool) {
        Some(_) => tool_bands(tool)?,
        None => {
            let half = tool.diameter.max(tool.shank_d) * 0.5;
            let reach = Reach { x_lo: -half, x_hi: half, y_lo: 0.0, y_hi: half };
            vec![(0.0, tool.flute_len + tool.shank_len, reach, FixturePart::Rapid)]
        }
    };
    for (n, (b, turns)) in turning.iter().map(|b| (b, true)).chain(fixed.iter().map(|b| (b, false))).enumerate() {
        let steel = read(&sm, b, turns, super::GOUGE_TOL, 1.0).ok_or("the fixture box is not finite")?;
        let struck = bands.iter().any(|(z0, z1, r, _)| {
            let y_hi = if turns { 0.0 } else { r.y_hi };
            let wide = Reach { x_hi: r.x_hi + dx, y_hi, ..*r };
            meets(corner, corner, *z0, *z1 + ds, &wide, &steel)
        });
        if struck {
            return Ok(Some(n));
        }
    }
    Ok(None)
}

/// `hits` of moves that no fixture warning in `known` names yet: one
/// finding for each move, whichever check saw it first.
pub(crate) fn unnamed(known: &[Warning], hits: Vec<Warning>) -> Vec<Warning> {
    let at = |w: &Warning| match w {
        Warning::FixtureHit { at, .. } => Some(*at),
        _ => None,
    };
    let named: std::collections::HashSet<usize> = known.iter().filter_map(at).collect();
    hits.into_iter().filter(|w| at(w).is_none_or(|i| !named.contains(&i))).collect()
}

/// The same check against live fixtures at post time: their placement can
/// change while the generated toolpath remains current.
pub(crate) fn cutting_edge_steel_hits(
    world: &flecs_ecs::prelude::World,
    op: &crate::schema::Operation,
    path: &Toolpath,
    tool: &Tool,
    steel: (&[FixtureBox], &[FixtureBox]),
) -> Result<Vec<Warning>, String> {
    if op.params.kind().info().section != Section::Turning || (steel.0.is_empty() && steel.1.is_empty()) {
        return Ok(Vec::new());
    }
    let part = super::material_of(world, op.setup.as_deref(), &op.src).map_err(|e| e.to_string())?;
    hits(&op.params, path, &part.facets, tool, steel)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::PathBuilder;
    use crate::operation::Height;
    use crate::path_picks::{PathPick, PathPicks};

    #[test]
    fn the_centred_boring_bar_clears_a_spinning_jaw_outside_its_circular_reach() {
        let part = crate::geometry::cylinder(20.0, 100.0, 32);
        let f = Frame::about(&part.facets).unwrap();
        let centre = 4.8;
        let at = |r, z| f.point(r, f.station_of(z));
        let mut b = PathBuilder::new(at(centre, 60.0));
        b.push(MoveKind::Rapid, at(centre, 20.0), None);
        b.push(MoveKind::Feed, at(centre, 0.0), Some(40.0));
        b.push(MoveKind::Feed, at(5.6, 0.0), Some(40.0));
        let path = b.finish();
        let start = PathPick {
            xy: crate::geo2d::Point2::new(centre, 0.0),
            z: Some(20.0),
        };
        let p = OpParams::BoringTurning {
            feed: 120.0,
            plunge_feed: 40.0,
            tolerance: 0.05,
            clearance_z: Height::fixed(60.0),
            bottom_z: Height::fixed(0.0),
            top_z: Height::fixed(40.0),
            picks: PathPicks {
                start: vec![start],
                exit: vec![], tabs: Vec::new(),
            },
        };
        let bar = crate::tools::catalog()
            .into_iter()
            .find(|(name, _)| *name == "BR-1000")
            .unwrap()
            .1;
        let jaw = |r| FixtureBox {
            min: Point3::new(r, -0.05, 5.0),
            max: Point3::new(r + 0.2, 0.05, 6.0),
        };
        assert!(
            hits(&p, &path, &part.facets, &bar, (&[jaw(6.0)], &[]))
                .unwrap()
                .is_empty()
        );
        // The last feed takes the bar 0.8 mm out, its head with it (#8352).
        assert!(
            !hits(&p, &path, &part.facets, &bar, (&[jaw(5.6)], &[]))
                .unwrap()
                .is_empty()
        );
        assert!(
            !hits(&p, &path, &part.facets, &bar, (&[jaw(5.0)], &[]))
                .unwrap()
                .is_empty()
        );
    }
}
