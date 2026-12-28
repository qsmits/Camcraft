//! Issue #6260: generate's re-read of a convicted dive, feed plunge and undercut against the program ahead, on the sure prior grid of #6224 (`PriorCell::sure`); our own design notes (a cell-centre sample is no proof of air), no vendor material consulted.

use crate::cl::{MoveKind, Toolpath};
use crate::geo2d::Point2;
use crate::stock_sim::Columns;
use crate::tools::ToolGeom;
use crate::verify::{self, Cutter, Warning};

use super::drill_prior::PriorCell;
use super::material::{GOUGE_TOL, Z_TOL};
use super::ENTRY_CLEARANCE;

/// The program ahead cut too (#96 review): a dive the column law
/// convicted against the raw block, a feed plunge the depth law
/// convicted against this op's own floor (#3679), and a feed plunge of a
/// tool that is not centre-cutting (#7469) are re-read against what the
/// setup's earlier operations SURELY left standing. A centre-sampled grid
/// reads a ridge narrower than its cell as cut, so it is no proof of air
/// (#6260). No sure grid: the convictions stand. Cut only when one of
/// these laws convicted: the simulation is the costly half, and a clean
/// path needs no second word.
///
/// #7236: a carried stock has no sure grid. The advisory plunge law
/// alone then reads what the operations ahead in this setup surely cut
/// over the stock that entered it uncut ([`PriorCell::setup_sure`]), so
/// a plunge through a pocket that an earlier op of the setup cleared is
/// not named. The rapid law, which holds the post, keeps its conviction -
/// and so does the non-centre-cutting plunge of #7469, which holds it
/// too: an unjudged plunge over carried stock is never clean.
///
/// #9289: beside a `round` stock a dive is read wider where its contact is
/// thinner than a cell ([`verify::RoundStock::acquit_by_prior`]), and so beside
/// a `bar` that lies on its side (#9335). #9360: beside each other stock whose
/// slices can miss metal, the raw stock says what the grid can see of a contact
/// ([`verify::SlicedStock::acquit_by_prior`]).
pub(super) fn acquit_dives(path: &Toolpath, prior: &mut PriorCell, tool_r: f64, (round, bar, sliced): (Option<verify::RoundStock<'_>>, Option<verify::RoundBar>, Option<verify::SlicedStock<'_>>), zone: Option<verify::MissedZone<'_>>, warns: &mut Vec<Warning>) {
    if !warns
        .iter()
        .any(|w| matches!(w, Warning::RapidInStock { .. } | Warning::PlungeTooDeep { .. } | Warning::CenterCutPlunge { .. }))
    {
        return;
    }
    if let Some(dex) = prior.sure() {
        let prior = Columns::of_grid(dex);
        match (round, bar, sliced) {
            (Some(round), ..) => round.acquit_by_prior(path, &prior, tool_r, Z_TOL, warns),
            (None, Some(bar), _) => bar.acquit_by_prior(path, &prior, tool_r, Z_TOL, warns),
            (None, None, Some(sliced)) => sliced.acquit_by_prior(path, &prior, tool_r, Z_TOL, warns),
            (None, None, None) => verify::acquit_by_prior(path, &prior, tool_r, Z_TOL, warns),
        }
        verify::acquit_plunge_by_prior(path, &prior, tool_r, Z_TOL, warns);
        verify::acquit_center_cut_by_prior(path, &prior, tool_r, Z_TOL, zone, warns);
        return;
    }
    if !warns.iter().any(|w| matches!(w, Warning::PlungeTooDeep { .. })) {
        return;
    }
    if let Some(dex) = prior.setup_sure() {
        verify::acquit_plunge_by_prior(path, &Columns::of_grid(dex), tool_r, Z_TOL, warns);
    }
}

/// #7469: a feed plunge that goes straight down a hole a Drill ahead of
/// the operation proved open for this tool cuts only air the program
/// proved, so the law (d4) `CenterCutPlunge` conviction for it stands
/// down. The proof's own disc is read: a proved hole is open over the
/// tool's disc plus [`ENTRY_CLEARANCE`] a side down to its proved floor,
/// so a plunge whose centre stands within that clearance ring of the
/// hole's centre and whose tip is at or above the floor is a descent
/// into air. Only a straight axial feed descent is re-read here
/// (#7469 review): an arc or a leaning move is no plunge the proof
/// spoke to. A typed entry point proves no hole open (#1449), so it is
/// not in the list. The list is staged only where the grid the program
/// ahead surely left can be read (#7236: the generate site gates the
/// staging on the sure grid). Empty list: nothing stands down. A dive
/// whose disc stands on the missed zone ([`verify::MissedZone`]) keeps
/// its conviction (#7469 review): the acquittals are the prism
/// footprint's alone. The block reads the zone's touch alone, not
/// metal above the tip, so a flange in a hole drilled ahead is refused
/// although `main` posts it when no metal stands above the tip; the
/// strict answer stays.
pub(super) fn acquit_plunges_in_proved_holes(path: &Toolpath, holes: &[(Point2, f64)], zone: Option<verify::MissedZone<'_>>, warns: &mut Vec<Warning>) {
    if holes.is_empty() {
        return;
    }
    warns.retain(|w| match w {
        Warning::CenterCutPlunge { at } => {
            let Some(m) = path.moves.get(*at) else { return true };
            let (dx, dy) = (m.to.x - m.from.x, m.to.y - m.from.y);
            let descent = m.kind != MoveKind::Rapid
                && m.arc.is_none()
                && dx * dx + dy * dy <= Z_TOL * Z_TOL
                && m.to.z < m.from.z;
            let in_zone = zone.is_some_and(|z| z.blocks(Point2::new(m.to.x, m.to.y)));
            let proved = descent
                && !in_zone
                && holes.iter().any(|(centre, floor)| {
                    (m.to.x - centre.x).hypot(m.to.y - centre.y) <= ENTRY_CLEARANCE && m.to.z >= floor - Z_TOL
                });
            !proved
        }
        _ => true,
    });
}

/// #5447: an entry the ramp law convicted as steeper than the tool's
/// maximum ramp angle is re-read against what the program ahead SURELY
/// left, on the same sure grid as the dives (#6260). No sure grid: the
/// (advisory) findings stand.
pub(super) fn acquit_ramps(path: &Toolpath, cx: &verify::VerifyContext, prior: &mut PriorCell, warns: &mut Vec<Warning>) {
    if !warns.iter().any(|w| matches!(w, Warning::RampTooSteep { .. })) {
        return;
    }
    let Some(dex) = prior.sure() else { return };
    verify::acquit_ramp_by_prior(path, cx, &Columns::of_grid(dex), warns);
}

/// #1444: an undercut's Z-move and neck convictions re-read against
/// what the program ahead SURELY left - a slot cut earlier for the neck,
/// a pocket cut earlier for the entry - on the sure grid (#6260). No
/// sure grid: the convictions stand.
pub(super) fn acquit_undercut(path: &Toolpath, geom: &ToolGeom, cutter: Cutter, prior: &mut PriorCell, warns: &mut Vec<Warning>) {
    let ours = |w: &Warning| matches!(w, Warning::UndercutLift { .. } | Warning::ShankHit { part: false, .. });
    if !warns.iter().any(ours) {
        return;
    }
    let Some(dex) = prior.sure() else { return };
    let judged = Cutter::judged(geom, Some(cutter));
    verify::acquit_undercut_by_prior(path, &judged, &Columns::of_grid(dex), Z_TOL, GOUGE_TOL, warns);
}

/// #7112: a sketch mark's depth convictions against the raw stock re-read
/// on what the program ahead SURELY left (a faced top), so the budget is
/// measured from the surface the mark is cut into. `tool_r` is the
/// cutter's widest cutting radius. No sure grid: the convictions stand.
pub(super) fn acquit_marks(path: &Toolpath, prior: &mut PriorCell, tool_r: f64, budget: f64, deep: &mut Vec<Warning>) {
    let Some(dex) = prior.sure() else { return };
    verify::acquit_marks_by_prior(path, &Columns::of_grid(dex), tool_r, budget, GOUGE_TOL, deep);
}

#[cfg(test)]
#[path = "prior_reread_tests.rs"]
mod tests;
