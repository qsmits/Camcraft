//! What the user works on: the marked row of the Browser, the page that Properties
//! shows with its editor, and what Delete and the menus act on. They are one thing, so
//! one step sets them ([`State::show`] for the user, [`State::land_on`] for a command
//! that opens the page of what it made), and each change of the document brings them in
//! step again ([`State::follow_subject`]). The page and the picks are private to the
//! window's build: no other file can set one of them alone.
//!
//! A click on a body in the view is the one exception, as before: it picks the body as
//! geometry for the page that is open, so it changes the pick and leaves the page.
//! Provenance: our own view-state law; no vendor material.

use camcraft_app::selection::Selection;
use camcraft_app::{model, program_entry, setup};

use super::{CommandKind, LayoutRequest, Panel, SetupPage, State, UiTarget};

/// A page to open, with what it belongs to.
#[derive(Clone)]
struct Subject {
    target: UiTarget,
    /// The setup that becomes active first (`""`: none).
    setup: String,
    /// The picked thing when it is not the page's own: a profile, a program entry.
    pick: Option<String>,
}

/// What the subject was in step with: the page, the setup of a stock or a work zero, and
/// whether the page and the thing of the page were in the document.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Seen {
    target: Option<UiTarget>,
    seat: Option<String>,
    there: bool,
    own: bool,
}

/// The subject as it stood, for a step that is rolled back.
pub(crate) struct Kept(UiTarget, Selection, Seen);

impl State {
    /// The target of the page, also while it is not in the document
    /// ([`State::pane_target`] has the page that is drawn).
    #[must_use]
    pub fn target(&self) -> &UiTarget {
        &self.ui_target
    }

    /// The picked entities.
    #[must_use]
    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// The user goes to `target`: its page opens, its row is marked, and Delete acts on
    /// its thing (for the page of a setup, its tools or its fixtures: on nothing).
    pub(crate) fn show(&mut self, target: UiTarget) {
        self.show_subject(Subject { target, setup: String::new(), pick: None });
    }

    /// [`Self::show`] of a page that edits the setup `setup`, which becomes active first.
    pub(crate) fn show_in(&mut self, setup: &str, target: UiTarget) {
        self.show_subject(Subject { target, setup: setup.to_owned(), pick: None });
    }

    /// The profile `name` on the stock of `setup`: the Stock page has its place.
    pub(crate) fn show_profile(&mut self, setup: &str, name: &str) {
        self.show_subject(Subject { target: UiTarget::Stock, setup: setup.to_owned(), pick: Some(name.to_owned()) });
    }

    /// The program entry `name`: it has no page of its own, so the page is the one of its
    /// setup. A look: no setup becomes active.
    pub(crate) fn show_entry(&mut self, name: &str) {
        let of = model::find_by_name(&self.world, name).and_then(|e| program_entry::effective_setup(&self.world, &e)).unwrap_or_default();
        self.show_subject(Subject { target: UiTarget::SetupNode(of, SetupPage::Settings), setup: String::new(), pick: Some(name.to_owned()) });
    }

    fn show_subject(&mut self, to: Subject) {
        // Two clicks can come in one frame: the setup that will be active counts.
        let waits = self.pending.iter().rev().find_map(|c| if let CommandKind::ActivateSetup(s) = c { Some(s.clone()) } else { None });
        let active = waits.unwrap_or_else(|| setup::active(&self.world));
        let first = Some(&to.setup).filter(|s| !s.is_empty() && active.as_ref() != Some(*s)).cloned();
        // Leaving the page by a click, a key or a screen reader while a number is
        // typed: the field ends first, so that the page applies it as it leaves.
        if first.is_some() || self.pane_target() != to.target {
            let again = to.clone();
            if self.hold_for_typing(move |s| s.show_subject(again)) {
                return;
            }
        }
        // A browser retarget changes the geometric subject. A held preview
        // belongs to its press-time target, so it never follows the new row.
        crate::move_drag::cancel(self);
        crate::turn_drag::cancel(self);
        // #6571: the Post node opens the Post process window.
        if self.post_node_opens_window(&to.target) || self.machine_node_opens_window(&to.target) {
            return;
        }
        if let UiTarget::Tool(name) = &to.target {
            // #3892: the empty name is the tool library: every door opens its window.
            if name.is_empty() {
                self.open_tool_library();
                return;
            }
            if self.tool_shape_editor.is_some() {
                self.close_tool_shape_editor();
            }
        }
        if matches!(&to.target, UiTarget::Tool(_) | UiTarget::ModelGroup(_)) {
            self.layout_request = Some(LayoutRequest::Show(Panel::Properties));
        }
        let seat = if to.setup.is_empty() { active } else { Some(to.setup) };
        self.pending.extend(first.map(|s| CommandKind::ActivateSetup(Some(s))));
        self.put(to.target, to.pick, seat);
    }

    /// A command opens the page of what it made or brought back, or the page of nothing.
    pub(crate) fn land_on(&mut self, target: UiTarget) {
        let seat = setup::active(&self.world);
        self.put(target, None, seat);
    }

    /// The page of the operation `name`, which a queued command makes first.
    /// It is picked when it is there (`follow_subject`).
    pub(crate) fn show_when_made(&mut self, name: String) {
        self.land_on(UiTarget::Operation(name));
    }

    /// The tool of the open page has a new name.
    pub(crate) fn follow_tool_name(&mut self, new: String) {
        self.ui_target = UiTarget::Tool(new);
        self.subject_seen.target = Some(self.ui_target.clone());
    }

    pub(crate) fn keep_subject(&self) -> Kept {
        Kept(self.ui_target.clone(), self.selection.clone(), self.subject_seen.clone())
    }

    pub(crate) fn put_subject_back(&mut self, was: Kept) {
        (self.ui_target, self.selection, self.subject_seen) = (was.0, was.1, was.2);
        self.selection_version = self.selection_version.wrapping_add(1);
    }

    /// The one step: the page and its thing.
    fn put(&mut self, target: UiTarget, pick: Option<String>, seat: Option<String>) {
        // The Fixtures page marks a picked model as a fixture: that pick, and its mark
        // in the Browser, stay.
        let stays = matches!(target, UiTarget::SetupNode(_, SetupPage::Fixtures)) && self.a_body_is_picked();
        let own = pick.or_else(|| self.own_thing(&target, seat.as_deref()));
        self.settle_queue(if stays { None } else { own.as_deref() });
        self.setup_groups.go();
        self.ui_target = target;
        if !stays {
            self.pick_own(own.as_deref());
        }
        self.subject_seen = self.look(seat);
    }

    /// A Delete or a click in the view that waits in the queue was for what was picked
    /// then: a key and a click can come in one frame.
    fn settle_queue(&mut self, own: Option<&str>) {
        let picked = self.selected_names();
        for command in &mut self.pending {
            match (&*command, picked.as_slice()) {
                (CommandKind::DeleteSelected, [one]) => *command = CommandKind::DeleteByName(one.clone()),
                (CommandKind::DeleteSelected, []) | (CommandKind::Select(_), _) => *command = CommandKind::Select(own.map(str::to_owned)),
                _ => {}
            }
        }
    }

    fn pick_own(&mut self, name: Option<&str>) {
        let name = name.filter(|n| model::find_by_name(&self.world, n).is_some());
        if self.selected_names() != name.as_slice() {
            self.select(name);
        }
    }

    /// The thing of a page, by its name; also one that is not in the document yet.
    fn own_thing(&self, target: &UiTarget, seat: Option<&str>) -> Option<String> {
        match target {
            UiTarget::Operation(n) | UiTarget::Model(n) | UiTarget::ModelGroup(n) => Some(n.clone()),
            UiTarget::Stock => Some(setup::stock_entity_name(&self.world, seat)),
            UiTarget::Wcs => Some(setup::wcs_entity_name(&self.world, seat)),
            UiTarget::None | UiTarget::Tool(_) | UiTarget::SetupNode(..) => None,
        }
    }

    fn look(&self, seat: Option<String>) -> Seen {
        let seat = seat.filter(|_| matches!(self.ui_target, UiTarget::Stock | UiTarget::Wcs));
        let own = self.own_thing(&self.ui_target, seat.as_deref()).is_some_and(|n| model::find_by_name(&self.world, &n).is_some());
        Seen { target: Some(self.ui_target.clone()), there: self.ui_target.resolves_in(&self.world), own, seat }
    }

    /// The document changed, by whatever door (undo, redo, the radio, a new setup, an
    /// agent). The Stock and the Work zero page are of the active setup, so the pick goes
    /// to its stock or zero; the page of a thing that came back has its thing again.
    pub(crate) fn follow_subject(&mut self) {
        let now = self.look(setup::active(&self.world));
        if now == self.subject_seen {
            return;
        }
        let was = std::mem::replace(&mut self.subject_seen, now.clone());
        // The operation of the page is gone while another one is picked: that one is the
        // page now (`pane_target`), and it stays when the first comes back. (A tool that
        // is gone can have a new name.)
        if was.there && !now.there && matches!(self.ui_target, UiTarget::Operation(_)) && let Some(op) = self.selected_operation() {
            return self.land_on(UiTarget::Operation(op));
        }
        let moved = now.seat != was.seat;
        let came = (now.there && !was.there) || (now.own && !was.own);
        if now.target != was.target || !(moved || came) || self.a_body_is_picked() || (!moved && self.an_entry_is_picked()) {
            return;
        }
        let own = self.own_thing(&now.target.unwrap_or(UiTarget::None), now.seat.as_deref());
        self.pick_own(own.as_deref());
    }

    fn picked_is(&self, is: impl Fn(&camcraft_app::world::World, &camcraft_app::world::Entity) -> bool) -> bool {
        let names = self.selected_names();
        !names.is_empty() && names.iter().all(|n| model::find_by_name(&self.world, n).is_some_and(|e| is(&self.world, &e)))
    }

    fn a_body_is_picked(&self) -> bool {
        self.picked_is(model::is_model)
    }

    fn an_entry_is_picked(&self) -> bool {
        self.picked_is(program_entry::is_entry)
    }

    /// Whether the row of a page has the mark: only while nothing else than its own
    /// thing `own` is picked, as the marked row is the one that Delete acts on.
    pub(crate) fn page_row_marked(&self, own: Option<&str>) -> bool {
        let picked = self.selected_names();
        picked.is_empty() || own.is_some_and(|own| picked == [own])
    }

    /// The tests of this folder outside the crate look at the page alone.
    #[doc(hidden)]
    pub fn set_target_for_test(&mut self, target: UiTarget) {
        self.ui_target = target;
    }
}
