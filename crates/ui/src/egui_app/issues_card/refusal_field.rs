//! #6442: the row action of a refusal that names its field. It shows the
//! Properties pane, opens the operation and, when the refusal names a spot,
//! looks at it (the Deviate bar's `frame_at`). The field itself waits for
//! the operation's own page: when that page draws the draft of that
//! operation, it opens the group that holds the field and asks for the row
//! (the field-find of #6443: the page scrolls to the row; a number field
//! also takes the focus). It writes no value: the user corrects the field
//! and generates again. Selecting is the app's ephemeral `Select`, which is
//! not on the undo timeline.
//! Provenance: our own design over the field-find request; no vendor
//! material.

use camcraft_app::chip_pair::{FLUTES_FIELD, TOOL_MATERIAL_FIELD};
use camcraft_app::machining2d::GenError;
use camcraft_app::model;
use camcraft_app::operation::{self, OpType};
use camcraft_app::schema::Operation;
use camcraft_app::world::{Entity, EntityViewGet, World};
use egui::{Context, Id};

use super::causes::TOOL_FIELD;

use crate::actions;
use crate::egui_app::layout::{field_find, field_mark};
use crate::egui_app::op_tabs::{SEC_FEEDS, SEC_GEO, SEC_HEIGHTS, SEC_PASSES, has_section};
use crate::state::{CommandKind, LayoutRequest, Panel, State, UiTarget};

/// One field that a refusal can name: the key the generator stores, the
/// kind whose page draws it, and the section that holds the row. The key
/// is the row's label on the page.
const FIELDS: &[(&str, OpType, usize)] = &[
    ("Side", OpType::Chamfer2D, SEC_GEO),
    ("Side", OpType::Contour, SEC_GEO),
    ("Source", OpType::Contour, SEC_GEO),
    // Flow slice 43w: the kinds that wait for a pick land on their Source row.
    ("Source", OpType::Pocket, SEC_GEO),
    ("Source", OpType::Adaptive2D, SEC_GEO),
    ("Source", OpType::Offset2D, SEC_GEO),
    ("Source", OpType::Slot, SEC_GEO),
    ("Source", OpType::Circular, SEC_GEO),
    // #8347: a wire tab that does not hold lands on the tab positions.
    (TABS_FIELD, OpType::WireContour, SEC_PASSES),
];

/// The row a wire tab refusal lands on (#8347): the tab positions of the
/// wire page's Tabs group (drawn while tabs are on - a tab refusal has
/// them on).
pub(crate) const TABS_FIELD: &str = "Tab positions";

/// The fix button's words for a field without a word of its own.
pub(crate) fn label_of(key: &str) -> &'static str {
    match key {
        TABS_FIELD => "Open Tabs",
        TOOL_MATERIAL_FIELD => "Open Tool material",
        FLUTES_FIELD => "Open Flutes",
        _ => "Open field",
    }
}

/// The hole row of the kinds that take a hole pick (flow slice 43w): a
/// refusal on "Source" lands there, where the Pick holes button is.
pub(crate) const HOLES_FIELD: &str = "Holes";

/// Frames a click waits for its operation's page (the selection lands and
/// the page draws in the next frames). An older want is dropped.
const FRESH_FRAMES: u64 = 10;

/// The row to find and its section, for the stored `key` of an operation
/// of `kind`; `None` when this kind's page has no such row.
pub(crate) fn find(kind: OpType, key: &str) -> Option<(&'static str, usize)> {
    let on = |key: &'static str, section: usize| has_section(kind, section).then_some((key, section));
    match key {
        // Each kind that mounts a tool has its Tool row in Feeds, and each
        // kind has a Heights section.
        TOOL_FIELD => kind.info().mounts_tool().then(|| on(TOOL_FIELD, SEC_FEEDS)).flatten(),
        TOOL_MATERIAL_FIELD => on(TOOL_MATERIAL_FIELD, SEC_FEEDS),
        FLUTES_FIELD => on(FLUTES_FIELD, SEC_FEEDS),
        // A wire cut has guides, no clearance plane.
        GenError::CLEARANCE_FIELD => (kind != OpType::WireContour).then_some((GenError::CLEARANCE_FIELD, SEC_HEIGHTS)),
        GenError::RETRACT_FIELD => RETRACT_KINDS.contains(&kind).then_some((GenError::RETRACT_FIELD, SEC_HEIGHTS)),
        GenError::BOTTOM_FIELD => BOTTOM_KINDS.contains(&kind).then_some((GenError::BOTTOM_FIELD, SEC_HEIGHTS)),
        // The Waterline's row stands under its pattern.
        GenError::STEPDOWN_FIELD if kind == OpType::Finish3D => Some((GenError::STEPDOWN_FIELD, SEC_PASSES)),
        GenError::STEPDOWN_FIELD => STEPDOWN_KINDS.contains(&kind).then_some((GenError::STEPDOWN_FIELD, SEC_HEIGHTS)),
        "Source" | HOLES_FIELD if matches!(kind, OpType::Drill | OpType::Bore | OpType::Thread) => Some((HOLES_FIELD, SEC_GEO)),
        _ => FIELDS.iter().find(|(k, t, _)| *k == key && *t == kind).map(|&(k, _, section)| (k, section)),
    }
}

/// The kinds whose Heights section draws a retract plane.
const RETRACT_KINDS: &[OpType] =
    &[OpType::Contour, OpType::Pocket, OpType::Adaptive2D, OpType::Offset2D, OpType::Chamfer2D, OpType::Circular, OpType::Bore];

/// The kinds with a Bottom height whose generators can name it.
const BOTTOM_KINDS: &[OpType] =
    &[OpType::Contour, OpType::Pocket, OpType::Adaptive2D, OpType::Offset2D, OpType::Slot, OpType::Trace, OpType::Circular];

/// The kinds whose Heights section draws a "Stepdown" row.
const STEPDOWN_KINDS: &[OpType] =
    &[OpType::Face, OpType::Contour, OpType::Pocket, OpType::Adaptive2D, OpType::Offset2D, OpType::Slot, OpType::Circular, OpType::Bore, OpType::Pocket3D];

/// The key of the field `key` when the page of `e` has it.
pub(crate) fn field_of(w: &World, e: &Entity, key: &str) -> Option<&'static str> {
    target(w, e, key).map(|(key, _)| key)
}

/// The tool of the operation `e`, by name.
pub(crate) fn tool_of(w: &World, e: &Entity) -> String {
    e.entity_view(w).try_get::<&Operation>(|o| o.tool.clone()).unwrap_or_default()
}

/// The row and section that the stored `key` names on the page of the
/// operation `e`, or `None`. The row chooses its action and the click finds
/// the row with this one lookup. It borrows the operation: no clone.
pub(crate) fn target(w: &World, e: &Entity, key: &str) -> Option<(&'static str, usize)> {
    e.entity_view(w).try_get::<&Operation>(|o| o.params.kind()).and_then(|kind| find(kind, key))
}

/// #6442: the row action of a failed operation: the field when the stored
/// refusal names one that this operation's page has. "Regenerate" only when
/// the operations ahead were not ready (`ahead`): any other failure stands
/// while the inputs are the same, so the page opens instead.
pub(crate) fn fix_of(w: &World, e: &Entity, name: String, key: Option<&str>, ahead: bool) -> super::rows::Fix {
    use super::rows::Fix;
    match key.and_then(|k| field_of(w, e, k)) {
        Some(key) => Fix::Field(name, key),
        None if ahead => Fix::Regenerate(name),
        None => Fix::Open(name),
    }
}

/// A click that waits for the page of `op`.
#[derive(Clone)]
struct Want {
    op: String,
    label: &'static str,
    section: usize,
    frame: u64,
}

fn key() -> Id {
    Id::unique("camcraft.refusal_field")
}

/// Open the operation `name` at its field `key`, and look at the spot of its
/// stored failure, if it has one.
pub(crate) fn open(state: &mut State, ctx: &Context, name: &str, key_name: &str) {
    super::of_setup::follow(state, name);
    actions::target(state, UiTarget::Operation(name.to_owned()));
    state.pending.push_back(CommandKind::Select(Some(name.to_owned())));
    // A folded, closed or hidden Properties pane opens: the field is there.
    state.layout_request = Some(LayoutRequest::Show(Panel::Properties));
    ctx.data_mut(|d| d.remove::<Want>(key()));
    let Some(entity) = model::find_by_name(&state.world, name) else { return };
    if let Some(at) = operation::failure_of(&state.world, &entity).and_then(|f| f.at) {
        actions::frame_at(state, at);
    }
    if let Some((label, section)) = target(&state.world, &entity, key_name) {
        let want = Want { op: name.to_owned(), label, section, frame: ctx.cumulative_frame_nr() };
        ctx.data_mut(|d| d.insert_temp(key(), want));
    }
}

/// Called by the operation page of `page_op` before it draws its groups:
/// a waiting click for that operation, with the draft of that operation
/// loaded, opens the group of the field, asks for its row and marks it
/// (`layout::field_mark`). A click for
/// another operation waits; a stale one is dropped. No want: no work.
pub(crate) fn pump(ctx: &Context, state: &mut State, page_op: &str) {
    field_mark::on_page(ctx, page_op, state.doc_version);
    let Some(want) = ctx.data_mut(|d| d.get_temp::<Want>(key())) else { return };
    if ctx.cumulative_frame_nr().saturating_sub(want.frame) > FRESH_FRAMES {
        ctx.data_mut(|d| d.remove::<Want>(key()));
        return;
    }
    if want.op != page_op || state.op_ui.name != page_op {
        return;
    }
    ctx.data_mut(|d| d.remove::<Want>(key()));
    state.op_tab = want.section;
    // The group opens also when `op_tab` already names it but the user
    // folded it.
    let kind = state.op_ui.params.kind();
    state.op_groups.show_only(kind, want.section);
    field_find::request_row(ctx, want.label, page_op);
    field_mark::set(ctx, page_op, want.label, want.section, state.doc_version);
}

/// The number of waiting clicks (0 or 1); for the leak pin.
#[cfg(test)]
pub(crate) fn open_wants(ctx: &Context) -> usize {
    usize::from(ctx.data_mut(|d| d.get_temp::<Want>(key())).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_finds_its_row_only_on_the_kind_that_draws_it() {
        assert_eq!(find(OpType::Chamfer2D, "Side"), Some(("Side", SEC_GEO)));
        assert_eq!(find(OpType::Contour, "Side"), Some(("Side", SEC_GEO)));
        assert_eq!(find(OpType::Pocket, "Side"), None, "another kind");
        assert_eq!(find(OpType::Chamfer2D, "Stepdown"), None, "another key");
    }

    fn pass(ctx: &Context) {
        ctx.run_ui(Default::default(), |_| {}).textures_delta.clear();
    }

    fn wait_for(ctx: &Context, op: &str) {
        let want = Want { op: op.to_owned(), label: "Side", section: SEC_GEO, frame: ctx.cumulative_frame_nr() };
        ctx.data_mut(|d| d.insert_temp(key(), want));
    }

    /// The page of another operation, or a draft of another operation,
    /// leaves the click waiting; the page of its operation runs it once.
    #[test]
    fn a_click_runs_only_on_the_page_of_its_operation() {
        let ctx = Context::default();
        let mut state = State::new();
        state.op_tab = 3;
        wait_for(&ctx, "A");
        state.op_ui.name = "B".into();
        pump(&ctx, &mut state, "B");
        assert_eq!((open_wants(&ctx), field_find::open_requests(&ctx), state.op_tab), (1, 0, 3), "another page");
        pump(&ctx, &mut state, "A");
        assert_eq!((open_wants(&ctx), field_find::open_requests(&ctx)), (1, 0), "the draft is still B's");
        state.op_ui.name = "A".into();
        pump(&ctx, &mut state, "A");
        assert_eq!((open_wants(&ctx), field_find::open_requests(&ctx), state.op_tab), (0, 1, SEC_GEO), "its page");
        assert!(field_find::take(&ctx, "Side"));
        pump(&ctx, &mut state, "A");
        assert_eq!(field_find::open_requests(&ctx), 0, "it runs once");
    }

    /// A click whose page never comes is dropped: nothing grows.
    #[test]
    fn a_stale_click_is_dropped() {
        let ctx = Context::default();
        let mut state = State::new();
        wait_for(&ctx, "A");
        for _ in 0..=FRESH_FRAMES {
            pass(&ctx);
        }
        state.op_ui.name = "A".into();
        pump(&ctx, &mut state, "A");
        assert_eq!((open_wants(&ctx), field_find::open_requests(&ctx)), (0, 0));
    }
}
