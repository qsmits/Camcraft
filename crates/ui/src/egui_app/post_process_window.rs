//! #6571: the Post process window: the post of one setup (the own /
//! document choice, the post picker, the output and program options, the
//! post's own options). Flow slice 27b: it is the "Post process" page of
//! the Post window now (`post_dialog_tabs::process`), so one window posts
//! and holds the post's settings. `State::post_window` names the setup that
//! the page edits while the Post window is open. Every change is the
//! command that the Properties page queued before; the window itself is
//! view state, never saved, never undoable. The Browser's Post node, the
//! Browser's View menu and the Issues card open it through
//! `actions::target` / `open_post_window`.
//! Provenance: our own window over the kit `Window` glue (`kit_window`);
//! no HSMWorks material involved.

use crate::egui_app::post_dialog::{PostDialogState, PostDialogTab};
use crate::state::{SetupPage, State, UiTarget};

/// The page's title (the old window's title); the tests find the page by it.
#[cfg(test)]
pub(crate) const TITLE: &str = super::post_dialog_tabs::process::PAGE;

impl State {
    /// Open the Post window at its Post process page for setup `name` (`""`:
    /// the implicit context). A second call retargets the open window.
    pub(crate) fn open_post_window(&mut self, name: &str) {
        self.post_window = Some(name.to_owned());
        let mut dlg = match self.post_dialog.take() {
            Some(d) => d,
            None => {
                self.post_jobs.hold.forget();
                PostDialogState::open(self)
            }
        };
        dlg.tab = PostDialogTab::Process;
        self.post_dialog = Some(dlg);
    }

    /// The door of `actions::target`: a setup's Post node opens the window
    /// for that setup (and nothing else changes). `false` for each other target.
    pub(crate) fn post_node_opens_window(&mut self, t: &UiTarget) -> bool {
        let UiTarget::SetupNode(name, SetupPage::Post) = t else { return false };
        self.open_post_window(name);
        true
    }
}

/// The page's setup lives only while the Post window is open: a closed
/// window (Post, Cancel, Escape, a new document) forgets it.
pub(crate) fn window(_ctx: &egui::Context, state: &mut State) {
    if state.post_dialog.is_none() {
        state.post_window = None;
    }
}
