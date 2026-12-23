//! Reconcile the pose before comparing, queueing or applying page fields.
//! Provenance: CamCraft operation page and part placement commands.

use camcraft_app::commands::turn_places::Places;
use camcraft_app::commands::{EditOperationPage, PageEdit};
use camcraft_app::schema::Operation;

use super::op_of;
use crate::state::{ErrorScope, OpUi, State, World};

impl OpUi {
    pub(super) fn record_pose(&mut self, world: &World, op: &Operation) {
        self.places = Some(Places::page(world, op).into());
    }

    pub(super) fn moved(&self, state: &State, op: &Operation) -> bool {
        self.places.as_ref().is_some_and(|p| p.moved(&state.world, op))
    }

    // The caller records the new pose once, after merging the fields.
    fn follow(&mut self, world: &World, op: &Operation) -> bool {
        let (Some(base), Some(places)) = (&mut self.base, &self.places) else { return false };
        if let Some((given, _)) = self.followed.as_deref_mut() && places.moved(world, op) {
            let _ = places.follow_page(world, op, &mut base.params.clone(), given);
        }
        places.follow_page(world, op, &mut base.params, &mut self.params)
    }
}

impl State {
    fn dropped_places(&mut self, name: &str) {
        let line = format!("{}: some pending places could not follow the part and were dropped. Pick them again", self.op_label(name));
        self.op_page.dropped_places = Some(line.clone());
        *self.status = line;
    }

    pub(super) fn follow_open_page(&mut self, op: &Operation) {
        if self.op_ui.follow(&self.world, op) {
            self.dropped_places(&self.op_ui.name.clone());
        }
    }

    pub(super) fn follow_page(&mut self, draft: &mut OpUi, op: &Operation) {
        if draft.moved(self, op) {
            if draft.follow(&self.world, op) {
                self.dropped_places(&draft.name);
            }
            draft.record_pose(&self.world, op);
        }
    }

    /// The queue may contain an Undo before Apply. Rebuild the edit from
    /// its own page, even if the user has since opened another operation.
    pub(crate) fn run_page_edit(&mut self, draft: OpUi, edit: &PageEdit, n: usize) {
        let name = &draft.name;
        if op_of(self, name).is_some_and(|op| draft.moved(self, &op)) {
            self.land_draft("parameters not updated", draft);
            return;
        }
        match EditOperationPage::new(&self.world, name, edit) {
            Ok(command) => self.land_page_edit(name, command, edit, n),
            Err(why) => self.refuse(ErrorScope::Operation, format!("parameters not updated: {why}")),
        }
    }
}
