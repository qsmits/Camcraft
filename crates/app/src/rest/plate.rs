//! The plate that a copy of a pattern folder stands on with the first place (#9212), and what the blocks of the other copies fill
//! past its edge (#9270).
//!
//! A copy that is as far away as the stock is wide has a block of its own, also when the pitch is that width rounded
//! ([`stretch_of`], #9402). A nearer copy stands on the plate of the first place, for
//! two blocks beside each other are at least one block apart along an axis. After an earlier setup that proves nothing, and the reader
//! asks `rest::one_part` too (#9319). Past the edge of the plate a copy meets nothing, but for the block of another copy: a copy
//! between two blocks that touch stands on the two of them.
//!
//! Provenance: our own document model of the pattern folders (#3012).

use flecs_ecs::prelude::World;

use super::copies::{Placing, V, sub};
use crate::schema::PatternKind;

/// Float noise of a size (mm).
const SAME: f64 = 1e-6;

/// x0, x1, y0, y1.
pub(super) type Rect = [f64; 4];

/// One plate holds the first place and the copy at `at`.
#[derive(Clone)]
pub(super) struct Plate {
    at: V,
    block: Rect,
    /// Where stock can stand as this copy sees it: its part of the plate of the first place, and the blocks beside it.
    parts: Vec<Rect>,
    bottom: f64,
}

/// The most (mm) that a pitch loses when it is typed in inches with three decimals (#9402): half a thousandth of an inch.
const PITCH_STEP: f64 = 0.0127 + SAME;

/// How much longer a shift can be meant than it is, as a factor (#9402): each pitch in it can be short by [`PITCH_STEP`], so two pitches
/// of 0.787 in are 40 mm. Two places are on one block only when the longer shift is inside the block too. A factor and not a length:
/// it is the same in the frame of a tilted tool. One number for each reader, from the shortest pitch of all the folders.
pub(super) fn stretch_of<'a>(kinds: impl Iterator<Item = &'a PatternKind>) -> f64 {
    let pitches_in_a_mm = |k: &PatternKind| match k {
        PatternKind::Linear {
            count: 2..,
            spacing,
            ..
        }
        | PatternKind::Grid {
            count1: 2..,
            spacing1: spacing,
            count2: ..2,
            ..
        }
        | PatternKind::Grid {
            count1: ..2,
            count2: 2..,
            spacing2: spacing,
            ..
        } => 1.0 / spacing,
        PatternKind::Grid {
            dir1,
            count1: 2..,
            spacing1,
            dir2,
            spacing2,
            ..
        } => (1.0 / spacing1 + 1.0 / spacing2) / (dir1[0] * dir2[1] - dir1[1] * dir2[0]).abs(),
        // One copy has no pitch.
        PatternKind::Linear { .. } | PatternKind::Grid { .. } => 0.0,
    };
    1.0 + PITCH_STEP * kinds.map(pitches_in_a_mm).fold(0.0, f64::max)
}

/// How much longer each shift of a folder can be meant than it is ([`stretch_of`]).
pub(crate) fn pitch_stretch(world: &World) -> f64 {
    Placing::of_each(world, "").stretch
}

/// The shift is shorter than the block along each axis, also when it is `stretch` times as long ([`stretch_of`]).
pub(super) fn in_one_block(at: V, block: Rect, stretch: f64) -> bool {
    at[0].abs() * stretch < block[1] - block[0] - SAME
        && at[1].abs() * stretch < block[3] - block[2] - SAME
}

/// For a stamp: does `stretch` change what an upright reader says of the shift? The height is not asked, so a shift along Z always can.
pub(super) fn a_step_short(at: V, block: Rect, stretch: f64) -> bool {
    /// The readers can differ by the noise of a sum.
    const NOISE: f64 = 1e-9;
    at[2] != 0.0
        || in_one_block(at, block, 1.0 - NOISE) && !in_one_block(at, block, stretch + NOISE)
}

/// The part of `block` that `block` moved by `v` fills.
fn met(block: Rect, v: V) -> Option<Rect> {
    let [x0, x1, y0, y1] = block;
    let m = [
        x0.max(x0 + v[0]),
        x1.min(x1 + v[0]),
        y0.max(y0 + v[1]),
        y1.min(y1 + v[1]),
    ];
    (m[1] - m[0] > SAME && m[3] - m[2] > SAME).then_some(m)
}

fn holds(a: Rect, b: Rect) -> bool {
    a[0] <= b[0] && a[1] >= b[1] && a[2] <= b[2] && a[3] >= b[3]
}

impl Plate {
    /// The plate of the copy at `at`; none for a copy that can have a block of its own. `others`: the places of the program so far
    /// that have a block of their own.
    pub(super) fn of(
        at: V,
        others: &[V],
        (block, stretch): (Rect, f64),
        bottom: f64,
    ) -> Option<Self> {
        // The first place is at `-at` as this copy sees it.
        let mut parts =
            vec![met(block, sub([0.0; 3], at)).filter(|_| in_one_block(at, block, stretch))?];
        for r in others.iter().filter_map(|c| met(block, sub(*c, at))) {
            if !parts.iter().any(|b| holds(*b, r)) {
                parts.push(r);
            }
        }
        Some(Self {
            at,
            block,
            parts,
            bottom,
        })
    }

    pub(super) fn parts(&self) -> &[Rect] {
        &self.parts
    }

    /// The box round all of [`Self::parts`].
    pub(super) fn bounds(&self) -> (f64, f64, f64, f64) {
        let none = [
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        let [x0, x1, y0, y1] = self.parts.iter().fold(none, |b, p| {
            [
                b[0].min(p[0]),
                b[1].max(p[1]),
                b[2].min(p[2]),
                b[3].max(p[3]),
            ]
        });
        (x0, x1, y0, y1)
    }

    /// Its numbers, for a key.
    pub(super) fn numbers(&self) -> impl Iterator<Item = f64> {
        self.at
            .into_iter()
            .chain(self.block)
            .chain([self.bottom, self.parts.len() as f64])
            .chain(self.parts.iter().flatten().copied())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: Rect = [-50.0, 50.0, -20.0, 20.0];

    fn plate(at: f64, others: &[f64]) -> Option<Plate> {
        let others: Vec<V> = others.iter().map(|y| [0.0, *y, 0.0]).collect();
        Plate::of([0.0, at, 0.0], &others, (BLOCK, 1.0), 0.0)
    }

    #[test]
    fn a_copy_sees_the_first_plate_and_each_block_that_reaches_it() {
        let parts = |at, others: &[f64]| plate(at, others).expect("on the plate").parts().to_vec();
        assert_eq!(
            parts(-20.0, &[]),
            [[-50.0, 50.0, 0.0, 20.0]],
            "one plate: air past its edge"
        );
        assert_eq!(
            parts(-20.0, &[-40.0]),
            [[-50.0, 50.0, 0.0, 20.0], [-50.0, 50.0, -20.0, 0.0]],
            "two blocks that touch"
        );
        assert_eq!(
            parts(-30.0, &[-60.0]),
            [[-50.0, 50.0, 10.0, 20.0], [-50.0, 50.0, -20.0, -10.0]],
            "20 mm of air between them"
        );
        assert_eq!(
            parts(0.0, &[-40.0]),
            [BLOCK],
            "the first place sees its own block"
        );
        assert!(plate(-40.0, &[-40.0]).is_none(), "a block of its own");
    }

    fn along_y(spacing: f64) -> PatternKind {
        PatternKind::Linear {
            dir: [0.0, -1.0, 0.0],
            count: 4,
            spacing,
        }
    }

    /// Each row: the pitch, how many of them, is it one block, and does the stamp change.
    #[test]
    fn a_pitch_a_rounding_step_under_the_width_is_two_blocks() {
        for (pitch, n, one, asked) in [
            (40.0, 1.0, false, false),
            (1.574_803 * 25.4, 1.0, false, true),
            (1.5748 * 25.4, 1.0, false, true),
            (40.0 - 0.0127, 1.0, false, true),
            (40.0 - 0.0128, 1.0, true, false),
            (39.9, 1.0, true, false),
            (0.7874 * 25.4, 2.0, false, true),
            (0.787 * 25.4, 2.0, false, true),
            (0.787 * 25.4, 1.0, true, false),
            (19.98, 2.0, true, false),
            (40.0 / 3.0 - 0.0126, 3.0, false, true),
            (40.1, 1.0, false, false),
        ] {
            let (at, stretch) = ([0.0, -pitch * n, 0.0], stretch_of([along_y(pitch)].iter()));
            assert_eq!(in_one_block(at, BLOCK, stretch), one, "{n} x {pitch}");
            assert_eq!(
                Plate::of(at, &[], (BLOCK, stretch), 0.0).is_some(),
                one,
                "{n} x {pitch}"
            );
            assert_eq!(a_step_short(at, BLOCK, stretch), asked, "{n} x {pitch}");
        }
        assert!(a_step_short([0.0, 0.0, 5.0], BLOCK, 1.0), "along Z");
    }

    /// Two pitches of 1.968 in along X are 100 mm, and one of 1.5748 in along Y is 40 mm: each axis has its own steps.
    #[test]
    fn a_grid_counts_the_pitches_of_the_two_directions() {
        let grid = |spacing1, spacing2| PatternKind::Grid {
            dir1: [1.0, 0.0, 0.0],
            count1: 3,
            spacing1,
            dir2: [0.0, 1.0, 0.0],
            count2: 3,
            spacing2,
        };
        let of = |k: PatternKind| stretch_of([k].iter());
        let (x, y) = (1.968 * 25.4, 1.5748 * 25.4);
        assert!(
            !in_one_block([2.0 * x, 0.0, 0.0], BLOCK, of(grid(x, 60.0))),
            "along X"
        );
        assert!(
            !in_one_block([x, y, 0.0], BLOCK, of(grid(x, y))),
            "along the two"
        );
        assert!(
            in_one_block([x, 20.0, 0.0], BLOCK, of(grid(x, 20.0))),
            "one plate"
        );
        assert_eq!(stretch_of([].iter()), 1.0, "no folder");
        let line = |n1, n2, spacing1, spacing2| {
            of(PatternKind::Grid {
                dir1: [1.0, 0.0, 0.0],
                count1: n1,
                spacing1,
                dir2: [0.0, 1.0, 0.0],
                count2: n2,
                spacing2,
            })
        };
        assert_eq!(
            [line(1, 3, 0.05, 40.0), line(3, 1, 40.0, 0.05)],
            [of(along_y(40.0)); 2],
            "one line of a grid"
        );
        assert_eq!(line(1, 1, 0.05, 0.05), 1.0, "one copy has no pitch");
        assert_eq!(
            of(PatternKind::Linear {
                dir: [0.0, -1.0, 0.0],
                count: 1,
                spacing: 0.05
            }),
            1.0,
            "one copy has no pitch"
        );
        assert_eq!(
            stretch_of([along_y(40.0), along_y(20.0)].iter()),
            of(along_y(20.0)),
            "the shortest pitch"
        );
    }

    #[test]
    fn the_box_round_the_parts_holds_the_block_beside() {
        assert_eq!(
            plate(-20.0, &[-40.0]).expect("plate").bounds(),
            (-50.0, 50.0, -20.0, 20.0)
        );
        assert_eq!(
            plate(-20.0, &[]).expect("plate").bounds(),
            (-50.0, 50.0, 0.0, 20.0)
        );
    }

    #[test]
    fn a_block_beside_is_in_the_key() {
        let key = |others: &[f64]| {
            plate(-20.0, others)
                .expect("plate")
                .numbers()
                .collect::<Vec<_>>()
        };
        assert_ne!(key(&[]), key(&[-40.0]));
    }
}
