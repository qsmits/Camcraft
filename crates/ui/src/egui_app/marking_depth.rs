//! The Depth row of the marking kinds (ops proposal O11, provisional):
//! Trace, Engrave and V-Carve show the top they run on and a Depth below
//! it, not a second height. The Depth edits Bottom Z as the top's own
//! reference less the depth, so the stored heights keep their meaning. A
//! bottom on another reference (a saved operation) keeps its Bottom Z rows
//! and offers "Use a depth".
//! Provenance: our own design notes (ops proposal 3.3, O11); no vendor material.

use camcraft_app::operation::Height;

use super::fields::*;

/// The words of the row.
pub(super) const DEPTH: &str = "Depth";

/// The top as a height group ("Top", from its reference), then the Depth
/// under it, or the Bottom Z rows with "Use a depth" when the bottom does
/// not stand on the top's reference.
pub(super) fn rows(ui: &mut Ui, world: &World, cx: &Cx<'_>, (top_z, bottom_z): (&mut Height, &mut Height), tag: &str, fallback: f64) {
    let ctx = cx.op_ctx.as_deref();
    height_editor(ui, "Top", world, ctx, top_z, &format!("{tag}.top"));
    if let Some(was) = depth_of(*top_z, *bottom_z) {
        let mut depth = was;
        prop_row(ui, DEPTH, |ui| num(ui, cx.u, &mut depth));
        if depth != was && depth.is_finite() && depth >= 0.0 {
            *bottom_z = bottom_at(*top_z, depth);
        }
        hint(ui, "how deep the tool cuts below the top it runs on");
    } else {
        height_editor(ui, "Bottom Z", world, ctx, bottom_z, &format!("{tag}.bottom"));
        let tall = camcraft_app::operation::resolve_height(world, ctx, None, *top_z)
            .zip(camcraft_app::operation::resolve_height(world, ctx, None, *bottom_z))
            .map(|(t, b)| t - b)
            .filter(|d| d.is_finite() && *d >= 0.0)
            .unwrap_or(fallback);
        if small_button(ui, "Use a depth").on_hover_text("Measure the cut as a depth below the top").clicked() {
            *bottom_z = bottom_at(*top_z, tall);
        }
    }
}

/// The depth of `bottom` below `top`, when both stand on one reference.
#[must_use]
pub(super) fn depth_of(top: Height, bottom: Height) -> Option<f64> {
    (bottom.reference == top.reference).then_some(top.offset - bottom.offset)
}

/// The bottom `depth` below `top`, on the top's reference.
#[must_use]
pub(super) fn bottom_at(top: Height, depth: f64) -> Height {
    Height::of(top.reference, top.offset - depth)
}

/// O11: the Depth row reads and writes Bottom Z on the top's reference.
/// Gate map: covers ui::egui_app::marking_depth.
#[cfg(test)]
mod tests {
    use camcraft_app::operation::{Height, HeightReference};

    use super::{bottom_at, depth_of};

    #[test]
    fn the_depth_is_the_bottom_on_the_tops_reference() {
        let top = Height::of(HeightReference::TopOfModel, 1.0);
        let bottom = bottom_at(top, 0.2);
        assert_eq!(bottom.reference, HeightReference::TopOfModel);
        assert!((depth_of(top, bottom).unwrap_or(f64::NAN) - 0.2).abs() < 1e-12);
        // A saved bottom on another reference is no depth: its Bottom Z rows stay.
        assert_eq!(depth_of(top, Height::of(HeightReference::BottomOfModel, 0.0)), None);
    }
}
