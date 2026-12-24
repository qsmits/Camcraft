//! A chosen program makes its setup the active one (user, 24 Dec), by a click
//! on its row or because a post shows it: the view, the heights, the preset
//! and the status bar are then those of the program beside them. A program over
//! several setups follows the setup of the chosen line, else its first.
//! Activation is view state (`state_active_setup`): no undo step. No posted file
//! changes with it, so what was read as posted stays posted.
//! Provenance: our own design notes (flow v2 4.2 and 4.4).

use camcraft_app::{model, setup};

use crate::state::{PostView, State};

impl State {
    /// The setup of the shown program becomes the active one.
    pub(crate) fn follow_shown_program(&mut self) {
        let name = self.post_view.as_ref().and_then(|v| self.setup_of(v));
        self.follow_program_setup(name);
    }

    /// The same for a post that has a file to show: before its record is made.
    pub(crate) fn follow_program_setup(&mut self, name: Option<String>) {
        let Some(name) = name.filter(|n| setup::exists(&self.world, n)) else { return };
        if setup::active(&self.world).as_ref() == Some(&name) {
            return;
        }
        let was = self.post_stamp();
        self.follow_setup(Some(name));
        let now = self.post_stamp();
        self.restamp_programs(was, now);
        self.restamp_post_warning(was, now);
    }

    fn setup_of(&self, view: &PostView) -> Option<String> {
        let setups = &view.record.as_ref()?.setups;
        let at_line = || {
            let blocks = view.blocks.iter().filter(|b| b.label.starts_with("section"));
            let sections: Vec<usize> = blocks.map(|b| b.first).collect();
            let mut ops: Vec<Option<String>> = Vec::new();
            for (_, e) in setup::operation_order(&self.world) {
                let of = model::operation_of(&self.world, &e)?;
                let of_setup = setup::effective(&self.world, of.setup.as_deref());
                if !of.suppressed && of_setup.as_ref().is_some_and(|s| setups.contains(s)) {
                    ops.push(of_setup);
                }
            }
            // One section for each operation of the program, in its order. A
            // document that changed since has another count: no guess then.
            let at = sections.iter().rposition(|first| *first <= view.line)?;
            (sections.len() == ops.len()).then(|| ops.get(at).cloned().flatten()).flatten()
        };
        if setups.len() > 1 { at_line().or_else(|| setups.first().cloned()) } else { setups.first().cloned() }
    }
}

#[cfg(test)]
#[path = "program_setup_tests.rs"]
pub(crate) mod tests;
