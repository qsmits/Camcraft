//! Browser folds (#5952). Per-document view state kept in the user's
//! saved place, outside the command history and the shared project.
//! Provenance: our own keys over the SolidCraft kit's fold memory.

use std::collections::BTreeSet;

use camcraft_app::{fixture, model, model_group, program_entry, setup, sketch};

use crate::egui_app::browser_tree::{BrowserSection, Prop};
use crate::state::{SetupPage, State, UiTarget};

const BRANCHES: [Prop; 2] = [Prop::Tools, Prop::Fixtures];

/// The prefix of a model group's fold key.
const GROUP_FOLD: &str = "group:";

/// A model group's fold key.
pub(crate) fn model_group_fold_key(key: &str) -> String {
    format!("{GROUP_FOLD}{key}")
}

fn setup_fold_key(name: &str) -> String {
    format!("setup:{name}")
}

fn prop_fold_key(name: &str, prop: Prop) -> String {
    format!("{}:{name}", prop.key())
}

fn setup_keys(name: &str) -> impl Iterator<Item = String> + '_ {
    std::iter::once(setup_fold_key(name)).chain(BRANCHES.map(|prop| prop_fold_key(name, prop)))
}

impl State {
    /// Whether a Browser section is open: open until folded.
    #[must_use]
    pub(crate) fn section_open(&self, section: BrowserSection) -> bool {
        self.browser_folds.is_open(section.key(), true)
    }

    pub(crate) fn set_section_open(&mut self, section: BrowserSection, open: bool) {
        self.browser_folds.set_open(section.key(), true, open);
    }

    /// Whether the rows of a setup show (`""` - the implicit setup).
    #[must_use]
    pub(crate) fn setup_open(&self, name: &str) -> bool {
        self.browser_folds.is_open(&setup_fold_key(name), true)
    }

    pub(crate) fn set_setup_open(&mut self, name: &str, open: bool) {
        self.browser_folds.set_open(&setup_fold_key(name), true, open);
        if !open {
            self.track_setup_fold(name);
        }
    }

    #[must_use]
    pub(crate) fn prop_open(&self, name: &str, prop: Prop) -> bool {
        self.browser_folds.is_open(&prop_fold_key(name, prop), true)
    }

    pub(crate) fn set_prop_open(&mut self, name: &str, prop: Prop, open: bool) {
        self.browser_folds.set_open(&prop_fold_key(name, prop), true, open);
        if !open {
            self.track_setup_fold(name);
        }
    }

    pub(crate) fn set_model_group_expanded(&mut self, key: &str, open: bool) {
        self.browser_folds.set_open(&model_group_fold_key(key), true, open);
    }

    /// Forget the fold of each model group whose key `gone` names.
    pub(crate) fn forget_group_folds(&mut self, gone: impl Fn(&str) -> bool) {
        let folds = &mut self.browser_folds;
        for set in [&mut folds.collapsed, &mut folds.expanded] {
            set.retain(|fold| !fold.strip_prefix(GROUP_FOLD).is_some_and(&gone));
        }
    }

    /// Enumerate the complete tree only for a bulk action or a restore.
    /// A property with no children today starts open when it gets its first.
    fn browser_fold_keys(&self) -> BTreeSet<String> {
        let mut keys = BTreeSet::from([BrowserSection::Models.key().to_owned()]);
        let mut names = setup::names(&self.world);
        if names.is_empty() {
            names.push(String::new());
        }
        for name in names {
            keys.insert(setup_fold_key(&name));
            for prop in BRANCHES {
                if self.has_prop_children(&name, prop) {
                    keys.insert(prop_fold_key(&name, prop));
                }
            }
        }
        for (key, def) in model_group::groups(&self.world) {
            if !def.members.is_empty() {
                keys.insert(model_group_fold_key(&key));
            }
        }
        keys
    }

    pub(crate) fn set_browser_open(&mut self, open: bool) {
        self.browser_folds = Default::default();
        if !open {
            self.browser_folds.collapsed = self.browser_fold_keys();
        }
        self.reconcile_setup_folds();
    }

    pub(crate) fn restore_browser_folds(&mut self, mut closed: BTreeSet<String>) {
        if !closed.is_empty() {
            let present = self.browser_fold_keys();
            closed.retain(|key| present.contains(key));
        }
        self.browser_folds = Default::default();
        self.browser_folds.collapsed = closed;
        self.reconcile_setup_folds();
    }

    /// Names survive undo and redo (which can re-create an entity).
    /// Within the same world the entity also lets a change of name move
    /// the folds. No world lookup on painting a row.
    fn track_setup_fold(&mut self, name: &str) {
        if !name.is_empty() && let Some(id) = model::find_by_name(&self.world, name) {
            self.model_groups.fold_setups.insert(id, name.to_owned());
        }
    }

    pub(super) fn reconcile_setup_folds(&mut self) {
        let previous = std::mem::take(&mut self.model_groups.fold_setups);
        if self.browser_folds.collapsed.is_empty() {
            return;
        }
        for (name, id) in setup::setups(&self.world) {
            if let Some(old) = previous.get(&id) && *old != name {
                self.rename_setup_folds(old, &name);
            }
            if setup_keys(&name).any(|key| self.browser_folds.collapsed.contains(&key)) {
                self.model_groups.fold_setups.insert(id, name);
            }
        }
    }

    pub(crate) fn rename_setup_folds(&mut self, before: &str, after: &str) {
        let folds = &mut self.browser_folds;
        for (old, new) in setup_keys(before).zip(setup_keys(after)) {
            let closed = folds.collapsed.remove(&old);
            folds.expanded.remove(&old);
            folds.set_open(&new, true, !closed);
        }
    }

    /// A freshly created setup may reuse the name of a deleted one.
    pub(crate) fn forget_setup_folds(&mut self, name: &str) {
        for key in setup_keys(name) {
            self.browser_folds.collapsed.remove(&key);
            self.browser_folds.expanded.remove(&key);
        }
    }

    /// Reveal on a new selection, never on a paint. A subsequent explicit
    /// fold therefore stays closed while that row remains selected.
    pub(crate) fn reveal_browser_target(&mut self, target: &UiTarget) {
        if self.browser_folds.collapsed.is_empty() {
            return;
        }
        match target {
            UiTarget::Stock | UiTarget::Wcs => {
                let active = setup::active(&self.world).unwrap_or_default();
                self.set_setup_open(&active, true);
            }
            UiTarget::SetupNode(name, SetupPage::Tools | SetupPage::Fixtures) => self.set_setup_open(name, true),
            UiTarget::Tool(name) | UiTarget::Operation(name) | UiTarget::Model(name) | UiTarget::ModelGroup(name) => {
                self.reveal_browser_entity(name);
            }
            _ => {}
        }
    }

    pub(crate) fn reveal_browser_entity(&mut self, name: &str) {
        if self.browser_folds.collapsed.is_empty() || name.is_empty() {
            return;
        }
        let w = &self.world;
        let Some(id) = model::find_by_name(w, name) else { return };
        if model::is_tool(w, &id) {
            // A row of a shared tool that already shows needs no other branch.
            let shows = self.browser_children().setups.iter().any(|s| {
                s.tools.iter().any(|t| t == name) && self.setup_open(&s.name) && self.prop_open(&s.name, Prop::Tools)
            });
            if !shows && let Some(owner) = self.browser_tool_owner(name) {
                self.set_setup_open(&owner, true);
                self.set_prop_open(&owner, Prop::Tools, true);
            }
        } else if let Some(def) = fixture::def_of(w, &id) {
            let owner = setup::effective(w, def.setup.as_deref()).unwrap_or_default();
            self.set_setup_open(&owner, true);
            self.set_prop_open(&owner, Prop::Fixtures, true);
        } else if program_entry::is_sequenced(w, &id) {
            let owner = program_entry::effective_setup(w, &id).unwrap_or_default();
            self.set_setup_open(&owner, true);
        } else if model::is_stock(w, &id) || model::is_wcs(w, &id) {
            let owners: Vec<_> = setup::names(w).into_iter().filter(|s| {
                setup::stock_entity_name(w, Some(s)) == name || setup::wcs_entity_name(w, Some(s)) == name
            }).collect();
            if !owners.iter().any(|s| self.setup_open(s)) {
                self.set_setup_open(owners.first().map_or("", String::as_str), true);
            }
        } else if model::is_model(w, &id) || model_group::is_group(w, &id) || sketch::is_sketch(w, &id) {
            if let Some((group, _)) = model_group::group_of_model(w, name) {
                self.set_model_group_expanded(&group, true);
            }
            self.set_section_open(BrowserSection::Models, true);
        }
    }
}
