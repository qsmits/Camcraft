//! The Wire Contour's Taper group: vertical or a constant
//! taper angle (#536), the part's top and bottom as the wire's reference
//! planes (a wire cut has no Heights group), and the 4-axis cut (#537:
//! the pairing rule, the twist tolerance and the sync pairs; #1170: where
//! the wire stands off).
//!
//! Provenance: our own UI over our own wire parameters (general wire EDM
//! practice, cited in `motion::wire_edm`); no vendor text.

use super::super::fields::*;
use camcraft_app::operation::{WireContourOp, WireFourAxis, WirePairingRule, WireSyncPair, WireWidening};

const PAIRINGS: [&str; 2] = ["By arc length from the start hole", "By sync points"];
const WIDENINGS: [&str; 2] = ["Only where the surface twists", "The same all round"];
/// The angle a taper starts at when "Angle" is chosen: a small relief.
const FIRST_ANGLE: f64 = 1.0;

/// The 4-axis block (#537): the rule, the tolerance and the sync pairs.
fn four_axis_fields(ui: &mut Ui, u: Unit, f: &mut WireFourAxis, cx: &mut Cx<'_>) {
    let mut pi = usize::from(f.pairing == WirePairingRule::SyncPoints);
    prop_row(ui, "Pairing", |ui| combo(ui, "wire.pairing", &mut pi, &PAIRINGS));
    f.pairing = if pi == 1 { WirePairingRule::SyncPoints } else { WirePairingRule::ArcLength };
    prop_row(ui, "Twist tolerance", |ui| num(ui, u, &mut f.tolerance));
    hint(ui, "pick two profiles: the upper on the top plane, the lower on the bottom plane; where they turn against each other the wire stands this much farther off them at most, to keep its kerf out of the surface between");
    // #1170: where that standing-off is laid (the verify tolerance is on
    // Accuracy and output).
    let mut wi = usize::from(f.widening == WireWidening::Uniform);
    prop_row(ui, "Stand off", |ui| combo(ui, "wire.widening", &mut wi, &WIDENINGS));
    f.widening = if wi == 1 { WireWidening::Uniform } else { WireWidening::PerRuling };
    hint(ui, "only where the surface twists: straight stretches are cut to size and the wire stands off at the twist alone; the same all round: every stretch stands off as far as the worst one needs");
    if f.pairing != WirePairingRule::SyncPoints {
        return;
    }
    let mut drop = None;
    for (i, s) in f.sync.iter_mut().enumerate() {
        for (which, q) in [("upper", &mut s.upper), ("lower", &mut s.lower)] {
            match q {
                Some(xy) => {
                    prop_row(ui, &format!("Sync {} {which} X", i + 1), |ui| num(ui, u, &mut xy[0]));
                    prop_row(ui, &format!("Sync {} {which} Y", i + 1), |ui| num(ui, u, &mut xy[1]));
                }
                None => {
                    if button(ui, format!("State sync {} {which} point", i + 1)).clicked() {
                        *q = Some([0.0, 0.0]);
                    }
                }
            }
        }
        if button(ui, format!("Remove sync pair {}", i + 1)).clicked() {
            drop = Some(i);
        }
    }
    if let Some(i) = drop {
        f.sync.remove(i);
    }
    if button(ui, "Add sync pair").clicked() {
        f.sync.push(WireSyncPair { upper: Some([0.0, 0.0]), lower: Some([0.0, 0.0]) });
    }
    // #1171: state the pairs by two vertex clicks in the viewport.
    let label = if cx.sync_armed { "Stop picking sync points" } else { "Pick sync points in the viewport" };
    prop_row(ui, "Sync pick", |ui| {
        if button(ui, label).clicked() {
            cx.sync_toggle = true;
        }
    });
    if cx.sync_armed {
        crate::pick_home::drawn(ui, crate::pick_collectors::Collector::WireSync);
        list_row(ui, format!("Next: {}", crate::wire_sync_pick::next_click(&f.sync)));
    }
    hint(ui, "the first click of a pair is a vertex of the upper profile (the higher one), the second a vertex of the lower profile; Apply stores the pairs");
    hint(ui, "each sync pair is one point of the upper profile and the point of the lower profile the wire passes through with it; between pairs the profiles are walked at the same share of their length");
}

/// Vertical or a constant angle (#536): "Angle" starts at a small relief;
/// "Vertical" is a zero taper.
fn taper_rows(ui: &mut Ui, taper_deg: &mut f64) {
    let mut angled = *taper_deg != 0.0;
    let opts = [Seg::new(false, "Vertical"), Seg::new(true, "Angle")];
    if prop_row(ui, "Taper", |ui| kit_segments(ui, "Taper", &mut angled, &opts, Look::Fill)) {
        *taper_deg = if angled { FIRST_ANGLE } else { 0.0 };
    }
    if *taper_deg != 0.0 {
        prop_row(ui, "Taper angle", |ui| drag_row(ui, taper_deg, -45.0..=45.0, super::super::fields::numeric::Field { suffix: "°", ..super::super::fields::numeric::Field::new(0.1) }));
        hint(ui, "a positive taper widens the profile downward from the top plane (a die's relief), a negative one narrows it - the machine's edm.max_taper_deg bounds it");
    }
}

/// The rows of the Taper group.
pub(super) fn fields(ui: &mut Ui, world: &World, p: &mut WireContourOp, cx: &mut Cx<'_>) {
    let (u, setup) = (cx.u, cx.op_ctx.as_deref());
    taper_rows(ui, &mut p.taper_deg);
    height_editor(ui, "Part top", world, setup, &mut p.top_z, "wire.top");
    height_editor(ui, "Part bottom", world, setup, &mut p.bottom_z, "wire.bottom");
    hint(ui, "the wire cuts through from top to bottom in one pass; its path is programmed on the bottom plane");
    // #537: two profiles paired into a ruled surface.
    let mut on = p.four_axis.is_some();
    check_row(ui, "4-axis (upper and lower profiles)", &mut on);
    match (on, p.four_axis.as_mut()) {
        (true, Some(f)) => four_axis_fields(ui, u, f, cx),
        (true, None) => p.four_axis = Some(WireFourAxis::default()),
        (false, _) => p.four_axis = None,
    }
}
