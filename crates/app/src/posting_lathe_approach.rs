//! The first rapid of a turning operation, from wherever the operation
//! before it left the tool (#8351).
//!
//! A post writes the END of each move, so the start point of a path is
//! never in the program. The turning kernels open a path in front of the
//! bar, outside its radius, and a groove, a part-off, a thread or a
//! left-hand pass then goes along the bar to its first station. Posted, the
//! two are one straight rapid from the last point of the operation before:
//! after a drill on the axis that line goes through the bar. So the opening
//! point is written first, as a rapid of its own. Both ends of that rapid
//! stand in front of the bar - each lathe operation ends on its clearance
//! plane - and the rapid after it is the one the kernel laid and the rapid
//! laws judged. A path that opens beside the bar (its clearance height is
//! under the bar's free end) is brought in the same way, at its own radius.
//!
//! A path whose first rapid already ends in front of the bar is not
//! changed. A boring bar that would be left inside the bar is held by name:
//! the next rapid would leave from there.
//!
//! Provenance: the shop rule that a lathe tool goes to a safe point in
//! front of the work before it goes along it (machine-tool handbooks). Our
//! own design; no vendor material consulted.

use std::borrow::Cow;

use crate::cl::{Move, MoveKind, Toolpath};
use crate::geometry::Point3;
use crate::operation::{Family, OpParams};

/// Heights this near are one height (mm): the stream's half-micron lattice.
const EPS: f64 = 0.0005;
/// How far in front of the bar a path that opens beside it is brought in (mm).
const FRONT: f64 = 1.0;

/// `path` as a lathe's post is handed it: with its opening point stated
/// when its first rapid ends beside the bar. `bar_top` is the free end of
/// the setup's stock; `None` states no stock, and then every first rapid
/// that goes down the axis is opened. Each other kind keeps its path.
pub(super) fn opened<'a>(params: &OpParams, path: Cow<'a, Toolpath>, bar_top: Option<f64>) -> Result<Cow<'a, Toolpath>, String> {
    if params.kind().info().family() != Family::Turn {
        return Ok(path);
    }
    if let (OpParams::BoringTurning { .. }, Some(z), Some(last)) = (params, bar_top, path.moves.last())
        && last.to.z < z - EPS
    {
        return Err(format!(
            "the bar is left at Z {:.3}, inside the hole of the stock that ends at Z {z:.3}, and the next rapid would leave from there - set the clearance height in front of the stock",
            last.to.z
        ));
    }
    let Some(first) = path.moves.first().copied().filter(|m| m.kind == MoveKind::Rapid) else { return Ok(path) };
    let top = bar_top.filter(|z| z.is_finite());
    if first.to.z >= top.unwrap_or(first.from.z) - EPS {
        return Ok(path);
    }
    let path_len = path.moves.len();
    let mut out = path.into_owned();
    let mut lead = vec![Move { to: first.from, ..first }];
    if let Some(z) = top.filter(|z| first.from.z < z - EPS) {
        let front = Point3 { z: z + FRONT, ..first.from };
        lead = vec![Move { from: front, to: front, ..first }, Move { from: front, ..first }];
        out.moves.remove(0);
    }
    out.moves.splice(0..0, lead);
    let added = out.moves.len() - path_len;
    for c in &mut out.threads {
        c.first += added;
        c.last += added;
    }
    Ok(Cow::Owned(out))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::PathBuilder;
    use crate::operation::Height;

    fn groove() -> OpParams {
        OpParams::GrooveFinish {
            tolerance: 0.05,
            clearance_z: Height::fixed(20.0),
            top_z: Height::fixed(-3.6),
            bottom_z: Height::fixed(-6.8),
            feed: 150.0,
            plunge_feed: 60.0,
            picks: Default::default(),
        }
    }

    fn path(from_z: f64, to_z: f64) -> Toolpath {
        let at = |x, z| Point3::new(x, 0.0, z);
        let mut b = PathBuilder::new(at(8.0, from_z));
        b.push(MoveKind::Rapid, at(8.0, to_z), None);
        b.push(MoveKind::Feed, at(4.0, to_z), Some(60.0));
        b.finish()
    }

    #[test]
    fn a_first_rapid_beside_the_bar_states_its_opening_point() {
        let t = path(20.0, -5.0);
        let got = opened(&groove(), Cow::Borrowed(&t), Some(16.0)).expect("opens");
        assert_eq!(got.moves.len(), t.moves.len() + 1);
        assert_eq!((got.moves[0].kind, got.moves[0].to), (MoveKind::Rapid, t.moves[0].from));
        assert_eq!(got.moves[1..], t.moves[..]);
        assert!(got.is_chained());
        // No stock: the bar's end is not known, so the point is stated too.
        assert_eq!(opened(&groove(), Cow::Borrowed(&t), None).expect("opens").moves.len(), t.moves.len() + 1);
    }

    #[test]
    fn a_first_rapid_in_front_of_the_bar_is_kept() {
        let t = path(20.0, 17.0);
        assert_eq!(opened(&groove(), Cow::Borrowed(&t), Some(16.0)).expect("kept").moves, t.moves);
    }

    #[test]
    fn a_path_that_opens_beside_the_bar_is_brought_in_from_its_front() {
        // The clearance height 10 stands under the bar's end at 16.
        let t = path(10.0, -5.0);
        let got = opened(&groove(), Cow::Borrowed(&t), Some(16.0)).expect("opens");
        let ends: Vec<(MoveKind, f64, f64)> = got.moves.iter().take(3).map(|m| (m.kind, m.to.x, m.to.z)).collect();
        assert_eq!(ends, [(MoveKind::Rapid, 8.0, 17.0), (MoveKind::Rapid, 8.0, -5.0), (MoveKind::Feed, 4.0, -5.0)]);
        assert!(got.is_chained());
    }

    #[test]
    fn a_boring_bar_left_inside_the_stock_is_held() {
        let bore = OpParams::BoringTurning {
            tolerance: 0.05,
            clearance_z: Height::fixed(10.0),
            top_z: Height::fixed(8.0),
            bottom_z: Height::fixed(0.0),
            feed: 100.0,
            plunge_feed: 50.0,
            picks: Default::default(),
        };
        let mut t = path(20.0, 5.0);
        t.moves.push(Move { kind: MoveKind::Rapid, from: Point3::new(4.0, 0.0, 5.0), to: Point3::new(4.0, 0.0, 10.0), feed: None, ..t.moves[1] });
        let e = opened(&bore, Cow::Borrowed(&t), Some(16.0)).expect_err("inside the hole");
        assert!(e.contains("Z 10.000") && e.contains("Z 16.000") && e.contains("clearance height"), "{e}");
        assert!(opened(&bore, Cow::Borrowed(&t), Some(9.0)).is_ok());
    }
}
