//! Which fold groups of the operation page are open (#5502, plan B): the
//! Contour page draws its sections as fold groups in one scrolling column
//! in place of the tab bar. The fold bits are view state, like the tab
//! (`State::op_tab`): never a command, never saved. `op_tab` keeps its
//! meaning, "the section revealed last": code that sets it to reveal a
//! section opens that section's group on the next frame (`sync_tab`).
//!
//! Provenance: our own code; no HSMWorks material involved.

use camcraft_app::operation::OpType;

use crate::state::State;

/// The section index of the Geometry group (`op_tabs::SEC_GEO`).
const GEO: usize = 0;

/// Whether `kind` draws the plan-B page (fold groups, status band, action
/// band of three): the kinds of the page's table. Every other kind keeps the
/// tab bar until its page family follows.
#[must_use]
pub fn plan_b(kind: OpType) -> bool {
    crate::egui_app::op_page::table::page_of(kind).is_some()
}

/// The open fold groups of each plan-B kind, and the section that the
/// page last synced from `op_tab`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OpGroups {
    open: Vec<(OpType, usize)>,
    seen: Option<(OpType, usize)>,
    /// The group that stays open after a fold to fit: the page scrolls to it once.
    pub reveal: Option<(OpType, usize)>,
    /// The one group that `show_only` opened: an `op_tab` left from before
    /// does not open a second one beside it (the fold rule would fold it).
    only: Option<(OpType, usize)>,
}

impl Default for OpGroups {
    /// Geometry is open on first show: viewport picking is locked while it is
    /// folded, and picking is the first step.
    fn default() -> Self {
        Self { open: crate::egui_app::op_page::table::PAGES.iter().map(|p| (p.kind, GEO)).collect(), seen: None, reveal: None, only: None }
    }
}

impl OpGroups {
    /// Whether the group `sec` of `kind` is open.
    #[must_use]
    pub fn is_open(&self, kind: OpType, sec: usize) -> bool {
        self.open.contains(&(kind, sec))
    }

    /// Open or fold the group `sec` of `kind`.
    pub fn set_open(&mut self, kind: OpType, sec: usize, open: bool) {
        let key = (kind, sec);
        match (open, self.open.contains(&key)) {
            (true, false) => self.open.push(key),
            (false, true) => self.open.retain(|k| *k != key),
            _ => {}
        }
    }

    /// Follow `op_tab`: when `tab` differs from the section synced last for
    /// `kind`, open its group, remember it and return it (the page scrolls
    /// that header into view). `None` when nothing changed.
    pub fn sync_tab(&mut self, kind: OpType, tab: usize) -> Option<usize> {
        // Only the first sync after `show_only` reads it.
        let only = self.only.take();
        if self.seen == Some((kind, tab)) {
            return None;
        }
        if only.is_some_and(|(k, s)| k == kind && s != tab) {
            self.seen = Some((kind, tab));
            return None;
        }
        self.set_open(kind, tab, true);
        self.seen = Some((kind, tab));
        Some(tab)
    }

    /// Remember `tab` as synced for `kind` without a scroll (a header click
    /// opened it).
    pub fn mark_seen(&mut self, kind: OpType, tab: usize) {
        self.seen = Some((kind, tab));
    }

    /// Flow v1 design 2.4 (a page never scrolls at the default sizes): fold
    /// the group of `kind` opened first when another one is open - never
    /// `keep` (the one that holds the focus). Gives back the group opened
    /// last, for the page to scroll to.
    pub fn fold_first_opened(&mut self, kind: OpType, keep: Option<usize>) -> Option<usize> {
        let mine: Vec<usize> = self.open.iter().filter(|(k, _)| *k == kind).map(|(_, s)| *s).collect();
        let last = *mine.last()?;
        // Every group opened before the last one folds at once (one frame),
        // except the one that holds the focus, and Geometry: folding it
        // would lock viewport picking, the first step of an operation.
        let gone: Vec<usize> = mine.iter().copied().filter(|s| *s != last && Some(*s) != keep && *s != GEO).collect();
        if gone.is_empty() {
            return None;
        }
        self.open.retain(|(k, s)| *k != kind || !gone.contains(s));
        Some(last)
    }

    /// Open only the group `sec` of `kind` (tests, and a reader that needs
    /// exactly one section on screen).
    pub fn show_only(&mut self, kind: OpType, sec: usize) {
        self.open.retain(|(k, _)| *k != kind);
        self.open.push((kind, sec));
        self.seen = Some((kind, sec));
        self.only = Some((kind, sec));
    }

    /// Fold every group of `kind`, and mark `tab` synced so that the next
    /// frame does not open it again.
    pub fn fold_all(&mut self, kind: OpType, tab: usize) {
        self.open.retain(|(k, _)| *k != kind);
        self.seen = Some((kind, tab));
    }
}

impl State {
    /// Whether the section `sec` of the edited operation is on screen: its
    /// fold group is open on a plan-B page, else it is the open tab.
    #[must_use]
    pub fn section_shown(&self, sec: usize) -> bool {
        let kind = self.op_ui.params.kind();
        if plan_b(kind) { self.op_groups.is_open(kind, sec) } else { self.op_tab == sec }
    }
}

#[cfg(test)]
#[path = "op_groups_tests.rs"]
mod tests;
