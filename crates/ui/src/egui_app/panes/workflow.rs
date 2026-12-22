//! The command groups of each workflow tab (#5500, UI revD slice 7b): the
//! command table's cells (#4484) and the registry's kinds, regrouped by
//! tab. The group names stand under the buttons. Provenance: our own
//! design notes and the revD mockups of 2026-11-29; no HSMWorks material.

use camcraft_app::machine::Kind;

use crate::ribbon_tabs::WorkTab;

use super::cmd::{Cmd, Group};
use super::table;

/// The group names of the workflow tabs that the command table has no
/// anchor for. The kit row draws them as written (#5889, sentence case).
pub(in crate::egui_app) const CREATE: &str = "Create";
pub(in crate::egui_app) const TOOLPATH: &str = "Toolpath";
pub(in crate::egui_app) const STOCK: &str = "Stock";
pub(in crate::egui_app) const EDIT: &str = "Edit";
/// Flow slice 20: the group pinned at the right of the ribbon on every tab.
pub(in crate::egui_app) const RUN: &str = "Run";

/// Flow slice 20 (flow v1 2.2): Generate, Simulate and Post, the last group
/// of every tab's plan; the strip draws it at a fixed place at the right.
fn run_group() -> Group {
    fixed(RUN, &[Cmd::Run, Cmd::Simulate, Cmd::Post])
}

/// One group of fixed commands.
fn fixed(title: &'static str, cells: &[Cmd]) -> Group {
    Group { title, cells: cells.to_vec(), section: None }
}

/// The groups of one workflow tab for a document on `machine` with the
/// user's `pinned` kinds. Every command of the old ribbon (`ribbon_plan`)
/// is on one tab: the file, setup, edit and view commands on Setup, the
/// kinds of a section on its tab (pinned kinds first) with the toolpath
/// and inspect commands, the simulation commands on Simulate, Save on
/// Post; and on every tab, last, the Run group (Generate, Simulate, Post).
#[must_use]
pub(in crate::egui_app) fn tab_plan(tab: WorkTab, machine: Kind, pinned: &[usize]) -> Vec<Group> {
    let mut plan = tab_groups(tab, machine, pinned);
    plan.push(run_group());
    plan
}

/// The groups of `tab` before the pinned Run group.
fn tab_groups(tab: WorkTab, machine: Kind, pinned: &[usize]) -> Vec<Group> {
    match tab {
        WorkTab::Setup => vec![
            fixed(table::FILE, &[Cmd::New, Cmd::Project, Cmd::Model, Cmd::Save, Cmd::SaveAs]),
            fixed(table::SETUP, &[Cmd::Setups, Cmd::Stock, Cmd::Origin, Cmd::Tools]),
            fixed(EDIT, &[Cmd::Undo, Cmd::Redo]),
            fixed(table::VIEW, &[Cmd::View, Cmd::Theme]),
        ],
        WorkTab::Ops(section) => {
            let kinds = section.kinds_for(machine);
            // The user's pins of this section stand first, in pin order;
            // the other kinds follow in registry order.
            let mut cells: Vec<Cmd> = pinned
                .iter()
                .copied()
                .filter(|i| kinds.contains(i))
                .map(Cmd::Create)
                .collect();
            cells.extend(kinds.iter().copied().filter(|i| !pinned.contains(i)).map(Cmd::Create));
            vec![
                Group { title: CREATE, cells, section: Some(section) },
                fixed(TOOLPATH, &[Cmd::RegenerateStale, Cmd::RegenerateAll, Cmd::Delete]),
                fixed(table::INSPECT, &[Cmd::Paths, Cmd::Frame]),
            ]
        }
        WorkTab::Simulate => vec![fixed(STOCK, &[Cmd::Deviate, Cmd::Paths]), fixed(table::VIEW, &[Cmd::Frame])],
        WorkTab::Post => vec![fixed(table::FILE, &[Cmd::Save, Cmd::SaveAs])],
    }
}

/// The tab that holds an open ribbon door, so that a door opened from
/// elsewhere (a menu, a shortcut, a test) stands on the tab it belongs to:
/// the View, Theme and recent-file doors are on Setup, a section door on
/// its section's tab.
#[must_use]
pub(in crate::egui_app) fn door_tab(state: &crate::state::State) -> Option<WorkTab> {
    if state.ribbon_view_open || state.ribbon_theme_open || state.ribbon_recent_open.is_some() {
        Some(WorkTab::Setup)
    } else {
        state.ribbon_more.map(WorkTab::Ops)
    }
}
