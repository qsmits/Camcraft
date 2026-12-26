//! Which groups of the Setup home are open (flow slice 7): view state of the
//! page, never a command and never saved.
//! Provenance: our own page law; no vendor material.

use crate::state::{SetupPage, UiTarget};

/// The five groups of the Setup home, in the order of the work.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HomeGroup {
    Machine,
    Stock,
    WorkZero,
    Tools,
    Workholding,
}

impl HomeGroup {
    pub const ALL: [HomeGroup; 5] = [HomeGroup::Machine, HomeGroup::Stock, HomeGroup::WorkZero, HomeGroup::Tools, HomeGroup::Workholding];
}

/// The group that a target asks for; `None`: the page as the user left it.
fn asked(target: &UiTarget) -> Option<HomeGroup> {
    match target {
        UiTarget::Stock => Some(HomeGroup::Stock),
        UiTarget::Wcs => Some(HomeGroup::WorkZero),
        UiTarget::SetupNode(_, SetupPage::Machine | SetupPage::Post) => Some(HomeGroup::Machine),
        UiTarget::SetupNode(_, SetupPage::Tools) => Some(HomeGroup::Tools),
        UiTarget::SetupNode(_, SetupPage::Fixtures) => Some(HomeGroup::Workholding),
        _ => None,
    }
}

/// How many groups stay open: a third one folds the first one that was
/// opened, so the page stays close to one screen.
const OPEN_MAX: usize = 2;

#[derive(Clone, Debug)]
pub struct SetupGroups {
    /// Oldest first.
    open: Vec<HomeGroup>,
    /// The groups whose "Advanced" part is open.
    more: Vec<HomeGroup>,
    seen: UiTarget,
    /// The questions that opened their group by themselves: the setup, and the
    /// group. Each one is asked once, so a fold by the user stands, also after
    /// a look at another setup.
    asked: Vec<(String, HomeGroup)>,
    /// The setup of the page and the number of its fixtures at the last look.
    held: Option<(String, usize)>,
    /// The group that stays open after a fold to fit: the page scrolls to it once.
    pub reveal: Option<HomeGroup>,
    /// Tests of a body: draw each group / each "Advanced" part.
    #[cfg(test)]
    pub(crate) all: bool,
    #[cfg(test)]
    pub(crate) all_more: bool,
}

impl Default for SetupGroups {
    /// After an import the stock and the work zero are the next facts to check.
    fn default() -> Self {
        Self {
            open: vec![HomeGroup::WorkZero, HomeGroup::Stock],
            more: Vec::new(),
            seen: UiTarget::None,
            asked: Vec::new(),
            held: None,
            reveal: None,
            #[cfg(test)]
            all: false,
            #[cfg(test)]
            all_more: false,
        }
    }
}

impl SetupGroups {
    /// Another document: its page starts as a new one.
    pub fn restart(&mut self) {
        *self = Self {
            #[cfg(test)]
            all: self.all,
            #[cfg(test)]
            all_more: self.all_more,
            ..Self::default()
        };
    }

    /// Whether `target` is about the setup as a whole, not about one group.
    #[must_use]
    pub fn is_whole(target: &UiTarget) -> bool {
        asked(target).is_none()
    }

    #[must_use]
    pub fn is_open(&self, group: HomeGroup) -> bool {
        #[cfg(test)]
        if self.all {
            return true;
        }
        self.open.contains(&group)
    }

    pub fn set_open(&mut self, group: HomeGroup, open: bool) {
        self.open.retain(|g| *g != group);
        if open {
            self.open.push(group);
            let extra = self.open.len().saturating_sub(OPEN_MAX);
            self.open.drain(..extra);
        }
    }

    #[must_use]
    pub fn more_open(&self, group: HomeGroup) -> bool {
        #[cfg(test)]
        if self.all_more && self.seen != UiTarget::None {
            return true;
        }
        self.more.contains(&group)
    }

    pub fn toggle_more(&mut self, group: HomeGroup) {
        if self.more.contains(&group) {
            self.more.retain(|g| *g != group);
        } else {
            self.more.push(group);
        }
    }

    /// Flow v1 design 2.4 (a page never scrolls at the default sizes): with
    /// two groups open and the page longer than its card, the group opened
    /// first folds - never `keep` (the one that holds the focus). Gives
    /// back the group that stays open, for the page to scroll to.
    pub fn fold_first_opened(&mut self, keep: Option<HomeGroup>) -> Option<HomeGroup> {
        let first = *self.open.first()?;
        if self.open.len() < 2 || keep == Some(first) {
            return None;
        }
        self.open.remove(0);
        self.open.last().copied()
    }

    /// Open `group` of `setup` for a question of the page, once for each setup:
    /// the machine that it does not have, the stock that is only proposed, the
    /// workholding of a setup that holds nothing yet.
    pub fn ask(&mut self, setup: &str, group: HomeGroup) {
        if self.asked.iter().any(|(s, g)| s == setup && *g == group) {
            return;
        }
        self.asked.push((setup.to_owned(), group));
        self.set_open(group, true);
    }

    /// Forget the setups that are gone: a later one with the name starts new.
    pub fn retain_setups(&mut self, there: impl Fn(&str) -> bool) {
        self.asked.retain(|(s, _)| there(s));
        self.held.take_if(|(s, _)| !there(s));
    }

    /// `n` fixtures in `setup`. One more than at the last look is the user's
    /// last act: its group is the newest, so a page that gets too long folds
    /// another one.
    pub fn saw_holding(&mut self, setup: &str, n: usize) {
        let grew = self.held.as_ref().is_some_and(|(s, was)| s == setup && n > *was);
        if self.held.as_ref().is_none_or(|(s, was)| s != setup || n != *was) {
            self.held = Some((setup.to_owned(), n));
        }
        if grew {
            self.set_open(HomeGroup::Workholding, true);
        }
    }

    /// Follow the target: a new one that asks for a group opens that group and
    /// folds the others, and gives it back so the page scrolls to it.
    pub fn follow(&mut self, target: &UiTarget) -> Option<HomeGroup> {
        if self.seen == *target {
            return None;
        }
        self.seen = target.clone();
        let group = asked(target)?;
        self.open = vec![group];
        Some(group)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_vise_that_was_just_added_keeps_its_group_open() {
        let mut g = SetupGroups::default();
        g.saw_holding("Setup2", 0);
        g.set_open(HomeGroup::Workholding, true);
        g.set_open(HomeGroup::Stock, true);
        g.saw_holding("Setup2", 1);
        g.fold_first_opened(None);
        assert!(g.is_open(HomeGroup::Workholding) && !g.is_open(HomeGroup::Stock));
        // Another setup's workholding is no act of the user here.
        g.set_open(HomeGroup::Workholding, false);
        g.saw_holding("Setup1", 2);
        assert!(!g.is_open(HomeGroup::Workholding));
    }

    /// A fold by the user stands when they look at another setup and come back;
    /// fifty looks leave one entry for each question; a new setup with the name
    /// of a deleted one is asked again.
    #[test]
    fn a_question_is_asked_once_for_each_setup() {
        let mut g = SetupGroups::default();
        for _ in 0..50 {
            g.ask("Setup1", HomeGroup::Workholding);
            g.set_open(HomeGroup::Workholding, false);
            g.ask("Setup2", HomeGroup::Workholding);
            g.set_open(HomeGroup::Workholding, false);
        }
        g.ask("Setup1", HomeGroup::Workholding);
        assert!(!g.is_open(HomeGroup::Workholding));
        assert_eq!(g.asked.len(), 2);
        g.retain_setups(|s| s != "Setup1");
        g.ask("Setup1", HomeGroup::Workholding);
        assert!(g.is_open(HomeGroup::Workholding));
    }

    #[test]
    fn a_third_open_group_folds_the_oldest() {
        let mut g = SetupGroups::default();
        assert!(g.is_open(HomeGroup::Stock) && g.is_open(HomeGroup::WorkZero));
        g.set_open(HomeGroup::Tools, true);
        assert!(!g.is_open(HomeGroup::WorkZero), "the first one that was opened folds");
        assert!(g.is_open(HomeGroup::Stock) && g.is_open(HomeGroup::Tools));
        g.set_open(HomeGroup::Tools, false);
        assert!(!g.is_open(HomeGroup::Tools) && g.is_open(HomeGroup::Stock));
    }

    #[test]
    fn a_missing_machine_opens_its_group_once() {
        let mut g = SetupGroups::default();
        g.ask("Setup1", HomeGroup::Machine);
        assert!(g.is_open(HomeGroup::Machine) && g.is_open(HomeGroup::Stock));
        g.set_open(HomeGroup::Machine, false);
        g.ask("Setup1", HomeGroup::Machine);
        assert!(!g.is_open(HomeGroup::Machine));
        g.ask("Setup2", HomeGroup::Machine);
        assert!(g.is_open(HomeGroup::Machine), "another setup asks again");
        g.set_open(HomeGroup::Machine, false);
        g.restart();
        g.ask("Setup2", HomeGroup::Machine);
        assert!(g.is_open(HomeGroup::Machine), "and so does another document");
    }

    /// The machine is chosen: the proposed stock is the next question, once.
    #[test]
    fn a_proposed_stock_opens_its_group_once() {
        let mut g = SetupGroups::default();
        g.set_open(HomeGroup::Stock, false);
        g.ask("Setup1", HomeGroup::Stock);
        assert!(g.is_open(HomeGroup::Stock));
        g.set_open(HomeGroup::Stock, false);
        g.ask("Setup1", HomeGroup::Stock);
        assert!(!g.is_open(HomeGroup::Stock), "a fold by the user stands");
    }

    #[test]
    fn a_target_opens_its_group_once() {
        let mut g = SetupGroups::default();
        assert_eq!(g.follow(&UiTarget::SetupNode("Setup1".into(), SetupPage::Settings)), None, "the setup row opens the page as it was left");
        assert!(g.is_open(HomeGroup::Stock) && g.is_open(HomeGroup::WorkZero));
        assert_eq!(g.follow(&UiTarget::Wcs), Some(HomeGroup::WorkZero));
        assert!(!g.is_open(HomeGroup::Stock));
        g.set_open(HomeGroup::WorkZero, false);
        assert_eq!(g.follow(&UiTarget::Wcs), None, "a fold by the user stands");
        assert!(!g.is_open(HomeGroup::WorkZero));
        assert_eq!(g.follow(&UiTarget::Stock), Some(HomeGroup::Stock));
    }
}
