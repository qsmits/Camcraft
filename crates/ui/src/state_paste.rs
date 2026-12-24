//! Paste of a copied operation under a free name: the name skips each
//! document name, model group labels included (#4596), and each operation label.
//! Provenance: our own Browser copy/paste law; no vendor material consulted.

use camcraft_app::model;

use super::{CommandKind, State};

impl State {
    /// Paste into the setup that the copy came from.
    pub(crate) fn paste_operation(&mut self) {
        let from = self.operation_clipboard.as_ref().and_then(|clip| clip.operation.setup.clone());
        self.paste_operation_into(from.as_deref());
    }

    /// Paste at the end of the setup `setup` (`None`: the unnamed one).
    pub(crate) fn paste_operation_into(&mut self, setup: Option<&str>) {
        let Some(mut clip) = self.operation_clipboard.clone() else {
            *self.status = String::from("nothing to paste: copy an operation first");
            return;
        };
        let base = format!("{} Copy", clip.label);
        let mut suffix = 1usize;
        let name = loop {
            let candidate = if suffix == 1 { base.clone() } else { format!("{base} {suffix}") };
            let taken = !model::name_is_free(&self.world, &candidate)
                || camcraft_app::setup::operation_order(&self.world)
                    .into_iter()
                    .any(|(key, entity)| model::operation_label(&self.world, &key, &entity) == candidate);
            if !taken {
                break candidate;
            }
            let Some(next) = suffix.checked_add(1) else {
                *self.status = String::from("paste failed: too many copies of this operation");
                return;
            };
            suffix = next;
        };
        let mut operation = camcraft_app::schema::Operation { setup: setup.map(str::to_owned), ..clip.operation };
        // #8412: the part can have turned since the copy.
        if let Err(why) = clip.places.place(&self.world, &name, &mut operation, &mut clip.needs_review) {
            *self.status = format!("paste failed: {why}");
            return;
        }
        self.pending.push_back(CommandKind::PasteOperation { name, operation, needs_review: clip.needs_review });
    }
}
