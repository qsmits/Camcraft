//! #5957: a row of the Settings window on the kit's own block. The kit's
//! Preferences window searches what its pages draw: a block is found by its
//! label or its help, kept and outlined while the search shows it, and
//! scrolled to when Enter opens it. Every page draws its rows through
//! `block` (the Appearance rows too, since #5957 slice rest-a).
//! Provenance: our own adapter over SolidCraft's public `settings_block_hint`
//! (MIT OR Apache-2.0 at the pinned rev; decision 655).

use egui::Ui;

/// The label column of a kit block (`settings_block_hint`), in points.
const BLOCK_LABEL_W: f32 = 200.0;

/// #5957 part 2: a page row on the kit's own block: the label and the help
/// on the left, the control on the right, searched and followed by the kit.
/// The kit's `checkbox` with an empty label takes this row's label as its
/// name.
pub(crate) fn block<R>(ui: &mut Ui, label: &str, help: Option<&str>, add: impl FnOnce(&mut Ui) -> R) -> R {
    solidcraft_ui_kit::settings_block_hint(ui, label, help, BLOCK_LABEL_W, add)
}
