//! Test helpers for the card grammar (ui/card-layout): the ways a user
//! reaches what moved into menus and folds - the group's "Add workholding"
//! menu, an item's "···" menu, the Advanced folds - and typing into a field.
//! Provenance: our own test helpers; no vendor material.

use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

use crate::egui_app::test_harness::Harness;

/// Click the node labelled `label` that stands lowest on the screen
/// (a menu item over the button that opened it).
fn click_last<S>(h: &mut Harness<'static, S>, label: &str) {
    h.query_all_by_label(label)
        .max_by(|a, b| a.rect().top().total_cmp(&b.rect().top()))
        .unwrap_or_else(|| panic!("no {label:?} on the screen"))
        .click();
    h.run_steps(2);
}

/// "Add workholding" > `item` (G6).
pub(crate) fn add_workholding<S>(h: &mut Harness<'static, S>, item: &str) {
    h.get_by_label(super::fixtures_page::ADD).click();
    h.run_steps(2);
    click_last(h, item);
}

/// Fixture `name`'s "···" menu > `item` (G6): Place…, Locate part…,
/// Unmark, Delete.
pub(crate) fn item_menu<S>(h: &mut Harness<'static, S>, name: &str, item: &str) {
    h.get_by_label(&format!("{name} {}", super::fixture_rows::ITEM_MENU)).click();
    h.run_steps(2);
    click_last(h, item);
}

/// Open every closed "Advanced" fold on the screen.
pub(crate) fn open_folds<S>(h: &mut Harness<'static, S>) {
    let n = h.query_all_by_role_and_label(Role::Button, super::layout::grammar::ADVANCED).count();
    for i in 0..n {
        if let Some(node) = h.query_all_by_role_and_label(Role::Button, super::layout::grammar::ADVANCED).nth(i) {
            node.scroll_to_me();
        }
        h.run_steps(2);
        if let Some(node) = h.query_all_by_role_and_label(Role::Button, super::layout::grammar::ADVANCED).nth(i) {
            node.click();
        }
        h.run_steps(2);
    }
}

/// Click the value field labelled `label`, type `text` and press Enter.
pub(crate) fn type_into<S>(h: &mut Harness<'static, S>, label: &str, text: &str) {
    h.get_by_role_and_label(Role::SpinButton, label).click();
    h.run_steps(2);
    h.query_all_by(|n| n.is_focused()).next().unwrap_or_else(|| panic!("{label} took no focus")).type_text(text);
    h.run();
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
}

/// Open the fold whose row says `words` ("Import detail", "Mesh repair").
pub(crate) fn open_fold<S>(h: &mut Harness<'static, S>, words: &str) {
    use egui_kittest::kittest::NodeT;
    let closed = h.query_all_by_role_and_label(Role::Button, words).any(|n| n.accesskit_node().data().is_expanded() != Some(true));
    if closed {
        if let Some(n) = h.query_all_by_role_and_label(Role::Button, words).next() {
            n.scroll_to_me();
        }
        h.run_steps(2);
        if let Some(n) = h.query_all_by_role_and_label(Role::Button, words).next() {
            n.click();
        }
        h.run_steps(3);
    }
}
