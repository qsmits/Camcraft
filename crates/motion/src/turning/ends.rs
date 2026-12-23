//! Where a lathe operation starts and ends (#8351): in front of the bar.
//!
//! A program writes only the end of each move, so the first rapid of an
//! operation runs from wherever the one before it left the tool. Two rules
//! make that safe, and both are moves of the path itself - the viewport
//! draws them and each check judges them:
//!
//! - the path opens with a rapid to a point in front of the bar, and goes
//!   along the bar from there;
//! - it leaves its cut as its kernel does (off the work radially, or
//!   centred in a hole), then goes along the axis to the front of the bar.
//!   Only the next operation moves it in or out from there.
//!
//! "In front" is read with the whole edge, never with the point that the
//! path carries: `below` is how far the edge reaches past that point toward
//! the chuck (a nose radius, half a blade).
//!
//! Provenance: the shop rule that a lathe tool goes to a safe point in
//! front of the work before it goes along it, and leaves along the axis
//! before it goes across (machine-tool handbooks). Our own design; no
//! vendor material consulted.

use crate::cl::{Move, MoveKind, Toolpath};

use super::profile::Frame;

/// The air between the edge and the bar in front of it (mm).
pub(crate) const FRONT_GAP: f64 = 1.0;
/// Two stations or radii this near are one (mm).
const EPS: f64 = 1e-9;

/// The station a path point stands at with its edge [`FRONT_GAP`] in front
/// of a bar that ends at `top`.
#[must_use]
pub fn front(top: f64, below: f64) -> f64 {
    top + below.max(0.0) + FRONT_GAP
}

/// `path` opened and closed in front of the bar that ends at station `top`.
/// A path that does both already is given back as it is.
#[must_use]
pub fn in_front(mut path: Toolpath, f: &Frame, top: f64, below: f64) -> Toolpath {
    let (Some(first), true) = (path.moves.first().copied(), top.is_finite() && below.is_finite()) else { return path };
    let front = front(top, below);
    let rapid = |from, to| Move { kind: MoveKind::Rapid, from, to, feed: None, arc: None, ..first };

    let (s0, r0) = f.sr(first.from);
    let (s1, r1) = f.sr(first.to);
    let opens = first.kind == MoveKind::Rapid && s0 >= front - EPS && s1 >= front - EPS;
    if !opens {
        // The point the path opens at, brought to the front along the axis.
        // A path seeded nearer the axis than its first point goes out in
        // front, never at its own height inside the bar.
        let out = first.kind == MoveKind::Rapid && (s1 - s0).abs() <= EPS && r1 > r0;
        let (at, r) = if out { (first.to, r1) } else { (first.from, r0) };
        let home = if s0 >= front - EPS { at } else { f.point(r, front) };
        let mut lead = vec![rapid(home, home)];
        if home != at {
            lead.push(rapid(home, at));
        }
        let dropped = usize::from(out);
        let n = lead.len() - dropped;
        path.moves.splice(0..dropped, lead);
        for c in &mut path.threads {
            (c.first, c.last) = (c.first + n, c.last + n);
        }
        for c in &mut path.comps {
            (c.first, c.last) = (c.first + n, c.last + n);
        }
        for c in &mut path.cycles {
            c.first_move += n;
        }
    }
    if let Some(&last) = path.moves.last() {
        let (s, r) = f.sr(last.to);
        if s < front - EPS {
            path.moves.push(rapid(last.to, f.point(r, front)));
        }
    }
    path
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cl::PathBuilder;
    use crate::geometry::cylinder;

    fn bar() -> Frame {
        Frame::about(&cylinder(6.0, 20.0, 32).facets).expect("a bar")
    }

    /// (kind, station, radius) of each move's end.
    fn ends(f: &Frame, t: &Toolpath) -> Vec<(MoveKind, f64, f64)> {
        t.moves.iter().map(|m| (m.kind, (f.sr(m.to).0 * 1e6).round() / 1e6, (f.sr(m.to).1 * 1e6).round() / 1e6)).collect()
    }

    #[test]
    fn a_path_beside_the_bar_opens_and_closes_in_front_of_it() {
        use MoveKind::{Feed, Rapid};
        let f = bar();
        for (open, close) in [(30.0, 30.0), (15.0, 15.0)] {
            let mut b = PathBuilder::new(f.point(8.0, open));
            b.push(Rapid, f.point(8.0, 5.0), None);
            b.push(Feed, f.point(4.0, 5.0), Some(60.0));
            b.push(Rapid, f.point(8.0, 5.0), None);
            b.push(Rapid, f.point(8.0, close), None);
            let t = in_front(b.finish(), &f, 20.0, 1.5);
            let e = ends(&f, &t);
            // 20 + 1.5 of blade + 1 of air.
            assert!(e[0].0 == Rapid && e[0].1 >= 22.5 && e[0].2 == 8.0, "{e:?}");
            let (k, s, r) = e[e.len() - 1];
            assert!(k == Rapid && s >= 22.5 && r == 8.0, "{e:?}");
            assert!(t.is_chained(), "{e:?}");
        }
    }

    #[test]
    fn a_path_whose_first_move_is_a_feed_is_opened_with_a_rapid() {
        let f = bar();
        let mut b = PathBuilder::new(f.point(4.0, 30.0));
        b.push(MoveKind::Feed, f.point(6.0, 30.0), Some(60.0));
        let t = in_front(b.finish(), &f, 20.0, 0.4);
        assert!(t.moves[0].kind == MoveKind::Rapid && t.moves[0].from == t.moves[0].to, "{:?}", t.moves[0]);
        assert_eq!(t.moves.len(), 2);
    }

    #[test]
    fn a_path_in_front_of_the_bar_is_kept() {
        let f = bar();
        let mut b = PathBuilder::new(f.point(8.0, 30.0));
        b.push(MoveKind::Rapid, f.point(8.0, 23.0), None);
        b.push(MoveKind::Feed, f.point(8.0, 5.0), Some(60.0));
        b.push(MoveKind::Rapid, f.point(9.0, 5.0), None);
        b.push(MoveKind::Rapid, f.point(9.0, 30.0), None);
        let t = b.finish();
        assert_eq!(in_front(t.clone(), &f, 20.0, 0.8).moves, t.moves);
    }
}
