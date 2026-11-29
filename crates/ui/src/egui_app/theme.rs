//! The theme seam of the shell: the token table, its clamps and its
//! visuals live in the `camcraft-ui-kit` crate (#4394) and are re-exported
//! here, so every `egui_app::theme::...` path keeps working. This module
//! keeps what belongs to the running shell: the process-wide live table
//! (`current`, `set_current`) and `apply`, which installs it.
//! Provenance: our own module (the M6.1 A token law, split for the UI kit
//! crate of #4245); no HSMWorks material.

pub use camcraft_ui_kit::theme::*;

mod live;
pub use live::{current, set_current};

// The light-ground verdict palettes and text inks (#1120): impls on the
// shell's colour-vision types, so they stay in this crate, not the kit.
mod verdict;

/// Install the live theme. Called per Context (windowed); the switcher
/// re-calls it on change (M6.1 C).
pub fn apply(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    // The bundled Hack face has U+2192 for stitched-ring and post trace labels.
    // Keep the default proportional faces ahead of it.
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .push("Hack".to_owned());
    // #655: bind the SolidCraft kit's weight families (medium, semibold,
    // bold) to these faces, the kit's host contract. SolidCraft's own IBM
    // Plex faces are not installed: they cost the property pages their
    // fit at 1280x720 (decision 655-solidcraft-full-look).
    ctx.set_fonts(solidcraft_ui_kit::type_face::with_weight_families(fonts));
    apply_to(ctx, &current());
}

#[cfg(test)]
mod live_tests;
