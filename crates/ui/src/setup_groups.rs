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
            open: vec![HomeGroup::Stock, HomeGroup::WorkZero],
            more: Vec::new(),
            seen: UiTarget::None,
            #[cfg(test)]
            all: false,
            #[cfg(test)]
            all_more: false,
        }
    }
}

impl SetupGroups {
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
    fn a_third_open_group_folds_the_oldest() {
        let mut g = SetupGroups::default();
        assert!(g.is_open(HomeGroup::Stock) && g.is_open(HomeGroup::WorkZero));
        g.set_open(HomeGroup::Tools, true);
        assert!(!g.is_open(HomeGroup::Stock), "the first one that was opened folds");
        assert!(g.is_open(HomeGroup::WorkZero) && g.is_open(HomeGroup::Tools));
        g.set_open(HomeGroup::Tools, false);
        assert!(!g.is_open(HomeGroup::Tools) && g.is_open(HomeGroup::WorkZero));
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
