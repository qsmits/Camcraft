//! The 3D Pocket and Multi-Axis Rough levels under an adaptive load that
//! the HSM plan did not plan (rest, shell, seam and fallback rings): their
//! Offset rings cut up to the full tool width, so they run at the op feed
//! times the chip-thinning factor of the optimal load - the 2-D pocket's
//! law (`machining2d::ring_feed`, #7113) - and say so once. Never faster
//! than the op feed. (The reader of #8151 v7, S1: the rings ran the raised
//! feed at full width, F3242 = x1.72 at 5 % load.)
//! Provenance: our own law, the same as the 2-D pocket's.

use crate::cl::PathBuilder;
use crate::machining2d::{PocketStrategy, RING_FEED_WORDS};

use super::hsm::LevelPlan;
use super::params::Pocket3DParams;

/// The feed of level `lp`: the op feed, lowered to the ring law when `p`
/// is adaptive and the level is rings, not the HSM plan.
fn level_feed(lp: &LevelPlan, p: &Pocket3DParams) -> f64 {
    if p.strategy != PocketStrategy::Adaptive || lp.hsm || lp.passes.is_empty() {
        return p.feed;
    }
    let factor = camcraft_tools::cutting::thinning_factor(p.optimal_load);
    if factor.is_finite() && factor > 0.0 && factor < 1.0 { p.feed * factor } else { p.feed }
}

/// The params the whole of level `lp` runs on (its rings, the links between
/// them, an Auto ramp or helix into it, the side entry and the lead-out), as
/// the 2-D pocket hands the ring feed to its whole level (`Motion`). Said
/// once on the path where the feed is lowered.
pub(super) fn level_params(lp: &LevelPlan, p: &Pocket3DParams, b: &mut PathBuilder) -> Pocket3DParams {
    let feed = level_feed(lp, p);
    if feed < p.feed {
        b.note_once(&format!(
            "adaptive: the op feed {:.0} mm/min holds chip thinning for an optimal load of {:.0}% of D; \
             the Offset rings of this level cut up to the full tool width, {RING_FEED_WORDS} {feed:.0} mm/min",
            p.feed,
            p.optimal_load * 100.0
        ));
    }
    Pocket3DParams { feed, ..lp.params(p) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entry::Entry3D;
    use crate::geo2d::Point2;
    use crate::geometry::Point3;

    fn params(strategy: PocketStrategy, load: f64) -> Pocket3DParams {
        Pocket3DParams {
            pass_start: Default::default(),
            tool_diameter: 10.0,
            stepover: 4.0,
            stock_to_leave: 0.0,
            clearance_z: 5.0,
            top_z: 0.0,
            bottom_z: 0.0,
            stepdown: 1.0,
            feed: 3242.0,
            plunge_feed: 300.0,
            climb: true,
            strategy,
            retract_z: None,
            entry: Entry3D::Plunge,
            helix_radius: 1.0,
            optimal_load: load,
            links: crate::links::Links::ROUGH3D,
        }
    }

    fn rings() -> LevelPlan {
        let ring = vec![Point2::new(0.0, 0.0), Point2::new(5.0, 0.0), Point2::new(5.0, 5.0)];
        LevelPlan::rings(vec![ring.clone(), ring], 1.0)
    }

    /// S1 of the #8151 v7 read: at 5 % load the rings ran F3242 at full width.
    #[test]
    fn an_adaptive_ring_level_runs_at_the_thinning_factor_and_says_so() {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 5.0));
        let p = params(PocketStrategy::Adaptive, 0.05);
        let f = camcraft_tools::cutting::thinning_factor(0.05);
        let level = level_params(&rings(), &p, &mut b);
        assert!((level.feed - 3242.0 * f).abs() < 1e-9 && f < 1.0, "the level at the ring law: {}", level.feed);
        assert!((level.links.approach.descent_feed(level.feed) - level.feed).abs() < 1e-9, "an Auto ramp follows it");
        assert!((level.plunge_feed - p.plunge_feed).abs() < 1e-12, "the plunge feed stays");
        assert!(b.finish().notes.iter().any(|n| n.contains(RING_FEED_WORDS)), "the path says so");
    }

    #[test]
    fn rings_of_another_strategy_and_the_hsm_plan_keep_their_feed() {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 5.0));
        assert_eq!(level_params(&rings(), &params(PocketStrategy::OffsetRings, 0.05), &mut b).feed, 3242.0);
        let mut hsm = rings();
        hsm.hsm = true;
        assert_eq!(level_params(&hsm, &params(PocketStrategy::Adaptive, 0.05), &mut b).feed, 3242.0);
        assert!(b.finish().notes.is_empty());
    }
}
