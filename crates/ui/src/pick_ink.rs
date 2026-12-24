//! The viewport's pick marks (#1505): one style for what an
//! operation's Geometry has selected and one, clearly different, for what
//! the pointer is over - the edge a click would take (the Geometry-list row
//! hover is `pick_highlight_mesh::paint_row_hover`, #1507). Both
//! are screen-space strokes drawn over the model with a dark halo, so they
//! read on the shaded and the wireframe model in either theme. Hover is
//! ephemeral view state: nothing here is a command.
//!
//! Provenance: our own overlay styling; the stroke widths are plain UI
//! choices, no vendor material consulted.

use crate::egui_app::ground_ink::{Overlay, overlay};
use crate::state::State;

/// Width of a selected pick's stroke, logical px.
pub const SELECTED_PX: f32 = 3.0;
/// Width of the hover stroke, logical px: thicker than the selected one, so
/// the two never read as the same mark.
pub const HOVER_PX: f32 = 5.0;
/// How much wider the dark halo under either stroke is, px.
pub const HALO_EXTRA_PX: f32 = 2.5;
/// The halo's alpha (black): a rim that separates the stroke from a light
/// or a dark model.
pub const HALO_ALPHA: u8 = 200;

/// Paint the selected picks, then the hover over them. `to_px` maps a
/// viewport uv into the pane; `ink` turns an overlay rgb into a colour.
pub(crate) fn paint(
    painter: &egui::Painter,
    state: &State,
    aspect: f64,
    to_px: impl Fn([f32; 2]) -> egui::Pos2,
    ink: impl Fn([f32; 3]) -> egui::Color32,
) {
    let halo = crate::egui_app::theme::current().pick_halo;
    let hover = ink(overlay(Overlay::Hover));
    let mvp = state.cam.mvp(aspect);
    match state.pick_preview.mark {
        Some(crate::interact::Mark::Point(at)) => {
            if let Some(uv) = crate::interact::project_uv(&mvp, at) {
                painter.circle_stroke(to_px(uv), 7.0, egui::Stroke::new(3.0, hover));
            }
        }
        Some(crate::interact::Mark::Axis(from, to)) => {
            painter.line_segment([egui::pos2(from[0], from[1]), egui::pos2(to[0], to[1])], egui::Stroke::new(HOVER_PX, hover));
        }
        None => {}
    }
    // A model click takes the entire body. Show its bounds in the same
    // pose the pick ray used. Look at takes just the facet under the ray.
    if let Some(hit) = &state.hover
        && hit.feature.is_none() && state.hover_mesh.is_none()
        && let Some(e) = camcraft_app::model::find_by_name(&state.world, &hit.entity)
        && let Some(tris) = camcraft_app::model::facets_of(&state.world, &e)
    {
        let pose = camcraft_app::setup_align::view_pose(&state.world, &e).unwrap_or_default();
        if state.look_at_armed {
            if let Some(tri) = tris.get(hit.facet) {
                let project = |p| {
                    let w = camcraft_app::geometry::transform_point(p, pose.pos, pose.rot);
                    crate::interact::project_uv(&mvp, [w.x, w.y, w.z]).map(&to_px)
                };
                if let [Some(a), Some(b), Some(c)] = [tri.a, tri.b, tri.c].map(project) {
                    painter.add(egui::Shape::convex_polygon(vec![a, b, c], crate::egui_app::ground_ink::facet_veil(hover), egui::Stroke::new(1.5, hover)));
                }
            }
        } else {
            let bounds = state.frame_cache.extents.bounds(&tris, &pose);
            if bounds.any {
                let corner = |i: usize| {
                    let at = std::array::from_fn(|k| if i & (1 << k) == 0 { bounds.min[k] } else { bounds.max[k] });
                    crate::interact::project_uv(&mvp, at).map(&to_px)
                };
                for i in 0..8 {
                    for bit in [1, 2, 4] {
                        if i & bit == 0 && let (Some(a), Some(b)) = (corner(i), corner(i | bit)) {
                            painter.line_segment([a, b], egui::Stroke::new(1.5, hover));
                        }
                    }
                }
            }
        }
    }
    crate::pick_highlight_mesh::paint_selected(
        painter,
        state,
        aspect,
        &to_px,
        SELECTED_PX,
        SELECTED_PX + HALO_EXTRA_PX,
        ink(overlay(Overlay::Pick)),
        halo,
    );
    // The start and exit marks stay plain strokes - a handful of
    // segments, no feature resolution.
    let stroke = |segs: Vec<([f32; 2], [f32; 2])>, px: f32, rgb: [f32; 3]| {
        for (a, b) in &segs {
            painter.line_segment([to_px(*a), to_px(*b)], egui::Stroke::new(px + HALO_EXTRA_PX, halo));
        }
        for (a, b) in &segs {
            painter.line_segment([to_px(*a), to_px(*b)], egui::Stroke::new(px, ink(rgb)));
        }
    };
    let (start_marks, exit_marks) = crate::start_exit_pick::marks(state, aspect);
    stroke(start_marks, SELECTED_PX, overlay(Overlay::Pick));
    stroke(exit_marks, SELECTED_PX, overlay(Overlay::Region));
    // #5319: the open sheet profile's tabs - manual and automatic.
    let (manual_tabs, auto_tabs) = crate::sheet_tab_pick::marks(state, aspect);
    stroke(manual_tabs, SELECTED_PX, overlay(Overlay::Pick));
    stroke(auto_tabs, SELECTED_PX, overlay(Overlay::Region));
    crate::pick_highlight_mesh::paint_hover(
        painter,
        state,
        aspect,
        &to_px,
        HOVER_PX,
        HOVER_PX + HALO_EXTRA_PX,
        ink(overlay(Overlay::Hover)),
        halo,
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::egui_app::ground_ink::overlay_ink;

    /// The style law: a selected pick is a real stroke, the hover is
    /// thicker, and their inks differ on both grounds.
    #[test]
    fn selected_and_hover_styles_are_strong_and_tell_apart() {
        const { assert!(SELECTED_PX >= 3.0, "a selected edge is no hairline") };
        const { assert!(HOVER_PX > SELECTED_PX, "hover reads as the stronger mark") };
        const { assert!(HALO_EXTRA_PX > 0.0 && HALO_ALPHA >= 128) };
        for light in [false, true] {
            assert_ne!(overlay_ink(Overlay::Pick, light), overlay_ink(Overlay::Hover, light));
        }
    }
}
