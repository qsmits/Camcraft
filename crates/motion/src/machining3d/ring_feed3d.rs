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

/// `lp` with its rings' feed scaled to the thinning factor of `p`'s load
/// when `p` is adaptive and the level is rings, not the HSM plan.
pub(super) fn scaled(mut lp: LevelPlan, p: &Pocket3DParams, b: &mut PathBuilder) -> LevelPlan {
    if p.strategy != PocketStrategy::Adaptive || lp.hsm || lp.passes.is_empty() {
        return lp;
    }
    let factor = camcraft_tools::cutting::thinning_factor(p.optimal_load);
    if !(factor.is_finite() && factor > 0.0 && factor < 1.0) {
        return lp;
    }
    lp.feed_scales = vec![factor; lp.passes.len()];
    b.note_once(&format!(
        "adaptive: the op feed {:.0} mm/min holds chip thinning for an optimal load of {:.0}% of D; \
         the Offset rings of this level cut up to the full tool width, {RING_FEED_WORDS} {:.0} mm/min",
        p.feed,
        p.optimal_load * 100.0,
        p.feed * factor
    ));
    lp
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
    fn adaptive_rings_run_at_the_thinning_factor_and_say_so() {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 5.0));
        let p = params(PocketStrategy::Adaptive, 0.05);
        let f = camcraft_tools::cutting::thinning_factor(0.05);
        let lp = scaled(rings(), &p, &mut b);
        assert_eq!(lp.feed_scales, vec![f, f], "each ring at the factor");
        assert!(f < 1.0 && 3242.0 * f < 3242.0, "never faster than the op feed");
        assert!(b.finish().notes.iter().any(|n| n.contains(RING_FEED_WORDS)), "the path says so");
    }

    #[test]
    fn rings_of_another_strategy_and_the_hsm_plan_keep_their_feed() {
        let mut b = PathBuilder::new(Point3::new(0.0, 0.0, 5.0));
        let lp = scaled(rings(), &params(PocketStrategy::OffsetRings, 0.05), &mut b);
        assert!(lp.feed_scales.is_empty());
        let mut hsm = rings();
        hsm.hsm = true;
        assert!(scaled(hsm, &params(PocketStrategy::Adaptive, 0.05), &mut b).feed_scales.is_empty());
        assert!(b.finish().notes.is_empty());
    }
}
