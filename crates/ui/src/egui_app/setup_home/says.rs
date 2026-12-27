//! What the page of a setup says about a group. For the workholding these are its rows
//! of the Issues card. For the others it is what is no row there: the warnings, the refusals of the post and the notes that the pages of before
//! drew between their fields. They stand under the header of the group, so a fold
//! hides none of them, and the header has no tick beside one. A line that a row
//! behind "Advanced" says too (`Line::More`) leaves the header while that row is drawn.
//! Provenance: our own page design; no vendor material.

use camcraft_app::schema::PostRef;
use camcraft_app::{posting, setup_mount, setup_wcs_flip, setup_wcs_tilt, sketch, stock_source, tool_list, tool_numbers};

use crate::state::State;

use super::super::tool_list_page;

/// One line, and where the body of the group says it.
pub(super) enum Line {
    /// Only here.
    Here(String),
    /// Beside its control behind "Advanced" too.
    More(String),
}

impl Line {
    /// The text, unless its control says it on the same page.
    pub(super) fn under_header(self, more_drawn: bool) -> Option<String> {
        match self {
            Line::Here(text) => Some(text),
            Line::More(text) => (!more_drawn).then_some(text),
        }
    }
}

/// A post by a name that this version does not have.
pub(super) fn machine(state: &mut State, ctx: Option<&str>) -> Vec<Line> {
    let post = setup_mount::post_of(&state.world, ctx);
    let gone = matches!(&post, PostRef::Named(name) if !posting::BUILTINS.iter().any(|(n, _)| n == name));
    gone.then(|| Line::Here(format!("Post {}: this version does not have it. Choose another post.", posting::post_ref_label(&post)))).into_iter().collect()
}

/// A profile that hangs over the stock, and a raw-stock mark that is void.
pub(super) fn stock(state: &mut State, ctx: Option<&str>) -> Vec<Line> {
    let (w, u) = (&state.world, state.units());
    let profiles = sketch::placed_in(w, ctx).into_iter().filter_map(|name| crate::off_stock_memo::off_stock_warning(w, u, &name));
    profiles.map(Line::More).chain(stock_source::void_note_of(w, ctx).map(Line::Here)).collect()
}

/// A zero that is tilted or turned, and a flip: what the post makes of it.
pub(super) fn work_zero(state: &mut State, ctx: Option<&str>) -> Vec<Line> {
    let _span = crate::frame_cost::span("ui/properties.wcs.says");
    let mut out = Vec::new();
    if setup_wcs_tilt::setup_problem(&state.world, ctx).is_some() {
        out.push("This milling WCS is tilted off machine Z and generation will refuse it. Click Level, then turn the part with Part alignment on the Setup page.".to_owned());
    }
    out.extend(posting::bake_yaw_setup_warning(&state.world, ctx, None, None, None));
    let mut out: Vec<Line> = out.into_iter().map(Line::Here).collect();
    out.extend(flip(state, ctx).map(Line::More));
    out
}

/// What the post makes of a flipped zero (#2497: the same refusal as the status, from
/// a cache for display only).
pub(in crate::egui_app) fn flip(state: &mut State, ctx: Option<&str>) -> Option<String> {
    if let Some(why) = state.wcs_flip_refusal() {
        return Some(format!("The post refuses this flip: {why}"));
    }
    setup_wcs_flip::of_setup(&state.world, ctx).contains(&true).then(|| {
        "The posted program is mirrored: the machine control must run the flipped axis reversed. \
         Toolpaths do not change. Probing does not post in a flipped setup."
            .to_owned()
    })
}

/// Two tools with one number, and a time without the turns of a rotary axis.
pub(super) fn tools(state: &mut State, ctx: Option<&str>) -> Vec<Line> {
    let rows = tool_list::for_setup(&state.world, ctx);
    let names: Vec<String> = tool_list_page::table_rows(state, ctx).into_iter().map(|(tool, _)| tool).collect();
    let rate = rows.iter().any(|r| r.rotary_rate_missing).then(|| format!("Time: {}", camcraft_app::op_time::ROTARY_RATE_MISSING_NOTE));
    tool_numbers::clash(&state.world, &names).into_iter().map(Line::Here).chain(rate.map(Line::More)).collect()
}

/// The Issues lines about the fixtures of the setup: a hold is not behind the fold of
/// the group whose buttons answer it.
pub(super) fn workholding(state: &mut State, ctx: Option<&str>) -> Vec<Line> {
    super::super::fixture_says::lines(state, ctx).into_iter().map(Line::Here).collect()
}
