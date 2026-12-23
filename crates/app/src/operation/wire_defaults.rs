//! What a Wire Contour can take from the world it stands in (flow slice
//! 52d): the setup's start hole on the threading side of its profile, and
//! the tabs' first values - count 1, a width from the plate thickness, the
//! main cut's condition for the cut-off, and a position in the middle of a
//! long straight side away from the start. Each value is a proposal that
//! lands in the operation's own fields (so an older build posts the same
//! program) and stays changeable; nothing here is read by a generator.
//!
//! A start hole is taken only when exactly one of the setup's holes stands
//! on the threading side - inside the one closed profile for a die,
//! outside it for a punch. None, several, an open run or a profile that
//! cannot be read now: nothing is taken, the page asks.
//!
//! Provenance: our own rules over general wire EDM practice (a die is
//! threaded in its slug, a punch outside it; a tab is a short bridge on a
//! straight stretch, sized with the plate); no vendor material consulted.

use crate::world::World;

use crate::geo2d::{Loop, Point2, Region};
use crate::path_picks::PathPick;
use crate::schema::Operation;
use crate::setup_start_holes::StartHole;

use super::{OpParams, SrcRef, WireContourOp, WireSide, WireTabs, resolve_height};

/// A tab's width as a share of the plate thickness (decision 535-wire-tabs-
/// and-start-holes): a 20 mm plate gets a 2 mm bridge.
pub const TAB_WIDTH_SHARE: f64 = 0.1;
/// The narrowest and the widest tab the share proposes, mm.
pub const TAB_WIDTH_MIN: f64 = 1.0;
pub const TAB_WIDTH_MAX: f64 = 5.0;
/// A tab is proposed on a side at least this share of the longest side, so
/// that the side away from the start can win over a slightly longer one.
const LONG_SIDE_SHARE: f64 = 0.8;

/// The draft as an operation, for the region reader.
fn as_operation(setup: Option<&str>, tool: &str, src: &SrcRef, w: &WireContourOp) -> Operation {
    Operation {
        tool: tool.to_owned(),
        src: src.clone(),
        params: OpParams::WireContour(w.clone()),
        stamp: None,
        setup: setup.map(str::to_owned),
        area: Default::default(),
        coolant: Default::default(),
        after: Default::default(),
        suppressed: false,
        spindle_rpm: None, origins: Default::default(),
    }
}

/// The one closed profile of the draft as the world stands now; `None`
/// when it cannot be read or is not exactly one loop.
#[must_use]
pub fn profile(world: &World, setup: Option<&str>, tool: &str, src: &SrcRef, w: &WireContourOp) -> Option<Loop> {
    // The stock's outline is no profile: only what the user picked or the
    // part is read.
    if matches!(src, SrcRef::Stock) {
        return None;
    }
    let region = super::material_region::region_of(world, &as_operation(setup, tool, src, w))?;
    match region.loops() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

/// One start hole of the setup, with its number (1-based) on the setup,
/// as stored (part frame) and where it stands in the setup (`xy`, final
/// review B4: the point a pick, a filter and a label take).
#[derive(Clone, Debug, PartialEq)]
pub struct Hole {
    pub number: usize,
    pub hole: StartHole,
    pub xy: [f64; 2],
}

impl Hole {
    /// "start hole 1, Drill1 of Setup1" (the drilling's own setup), or
    /// "start hole 1" without a tie: `start_hole_tie::label`.
    #[must_use]
    pub fn words(&self, world: &World) -> String {
        crate::start_hole_tie::label(world, self.number, &self.hole)
    }
}

/// The setup's start holes on the threading side of `profile`: inside for
/// a die, outside for a punch; none for an open run's side.
#[must_use]
pub fn holes_on_side(world: &World, setup: Option<&str>, side: WireSide, profile: &Loop) -> Vec<Hole> {
    let inside_wanted = match side {
        WireSide::Die => true,
        WireSide::Punch => false,
        WireSide::Left | WireSide::Right | WireSide::Centre => return Vec::new(),
    };
    let Ok(region) = Region::new(vec![profile.clone()]) else { return Vec::new() };
    // B4: a drilled hole in a setup that turns or flips the part is not
    // taken (`turned_drilled` says why).
    let turns = crate::start_hole_tie::turns(world, setup);
    crate::start_hole_tie::placed(world, setup)
        .into_iter()
        .filter(|p| !(turns && p.hole.made_by.is_some()))
        .filter_map(|p| p.xy.map(|xy| Hole { number: p.number, hole: p.hole, xy }))
        .filter(|h| region.contains(Point2::new(h.xy[0], h.xy[1])) == inside_wanted)
        .collect()
}

/// B4: the drilled (tied) start holes of a setup that turns or flips the
/// part, each in the words the Start row and the verifier say: CamCraft
/// cannot yet keep such a start on its hole, so it is no start to take.
#[must_use]
pub fn turned_drilled(world: &World, setup: Option<&str>) -> Vec<String> {
    if !crate::start_hole_tie::turns(world, setup) {
        return Vec::new();
    }
    let wire = setup_name(world, setup);
    crate::start_hole_tie::placed(world, setup)
        .iter()
        .filter(|p| p.hole.made_by.is_some() && p.xy.is_some())
        .map(|p| turned_words(world, &wire, p))
        .collect()
}

/// The drilled start holes of a turned setup that stand on the threading
/// side of `profile`, in [`turned_words`] (second read: a hole off that
/// side is no start to type for this cut).
#[must_use]
pub fn turned_drilled_on_side(world: &World, setup: Option<&str>, side: WireSide, profile: &Loop) -> Vec<String> {
    let Ok(region) = Region::new(vec![profile.clone()]) else { return turned_drilled(world, setup) };
    if !crate::start_hole_tie::turns(world, setup) {
        return Vec::new();
    }
    let inside_wanted = side == WireSide::Die;
    let wire = setup_name(world, setup);
    crate::start_hole_tie::placed(world, setup)
        .iter()
        .filter(|p| p.hole.made_by.is_some() && p.xy.is_some_and(|xy| region.contains(Point2::new(xy[0], xy[1])) == inside_wanted))
        .map(|p| turned_words(world, &wire, p))
        .collect()
}

/// The line under the Start row when no hole on the threading side can be
/// taken: "no start hole of Setup2 stands inside the profile - ..."; `None`
/// when that would claim more than is known (second read): a hole stands
/// on that side but may not be taken (the row names it), or a hole of the
/// setup cannot be placed (on its side, or saved before the mark).
#[must_use]
pub fn none_on_side_said(world: &World, setup: Option<&str>, side: WireSide, profile: &Loop) -> Option<String> {
    if !holes_on_side(world, setup, side, profile).is_empty() || !turned_drilled_on_side(world, setup, side, profile).is_empty() {
        return None;
    }
    if crate::start_hole_tie::placed(world, setup).iter().any(|p| p.xy.is_none()) {
        return None;
    }
    let name = setup_name(world, setup);
    let who = if name.is_empty() { "the setup".to_owned() } else { name };
    let inside = if side == WireSide::Die { "inside" } else { "outside" };
    Some(format!("no start hole of {who} stands {inside} the profile - add one on the Setup's Stock group, or type X Y"))
}

/// The words of a drilled start hole in a setup that turns or flips the
/// part (B4), with where it stands there.
#[must_use]
pub fn turned_words(world: &World, wire: &str, p: &crate::start_hole_tie::Placed) -> String {
    let here = p.xy.map_or_else(|| "it stands on its side here".to_owned(), |xy| format!("it stands at X{:.3} Y{:.3} here", xy[0], xy[1]));
    format!(
        "{}: CamCraft cannot yet place a drilled start hole in a setup that turns or flips the part - type the start ({here}) as your own start, or use a setup that does not turn the part",
        crate::start_hole_tie::hole_words(world, wire, p)
    )
}

/// The numbers of the setup's start holes that stand on their side there
/// (the part is turned onto a side): no start, said by name (B4).
#[must_use]
pub fn holes_on_their_side(world: &World, setup: Option<&str>) -> Vec<usize> {
    crate::start_hole_tie::placed(world, setup).into_iter().filter(|p| p.xy.is_none() && !p.legacy).map(|p| p.number).collect()
}

/// The numbers of the untied start holes saved by the earlier test version
/// in a setup that turns the part (second read): not used, set again.
#[must_use]
pub fn holes_saved_before(world: &World, setup: Option<&str>) -> Vec<usize> {
    crate::start_hole_tie::placed(world, setup).into_iter().filter(|p| p.legacy).map(|p| p.number).collect()
}

/// The setup's name as a hole's words say it.
#[must_use]
pub fn setup_name(world: &World, setup: Option<&str>) -> String {
    crate::setup::effective(world, setup).unwrap_or_default()
}

/// The start hole a draft without a start pick takes: the one hole on its
/// threading side; `None` when there is a start pick already, none or
/// several holes fit, or the profile cannot be read.
#[must_use]
pub fn the_start_hole(world: &World, setup: Option<&str>, tool: &str, src: &SrcRef, w: &WireContourOp) -> Option<Hole> {
    if !w.picks.start.is_empty() || w.side.is_open_side() {
        return None;
    }
    let profile = profile(world, setup, tool, src, w)?;
    match holes_on_side(world, setup, w.side, &profile).as_slice() {
        [one] => Some(one.clone()),
        _ => None,
    }
}

/// Copy the one fitting start hole into the draft's own start pick (the
/// creation doors and the page). True when a hole was taken.
pub fn take_start_hole(world: &World, setup: Option<&str>, tool: &str, src: &SrcRef, params: &mut OpParams) -> bool {
    let OpParams::WireContour(w) = params else { return false };
    let Some(hole) = the_start_hole(world, setup, tool, src, w) else { return false };
    take_hole(w, &hole);
    true
}

/// The start pick of `w` at the hole `h`, where it stands in the setup (B4).
pub fn take_hole(w: &mut WireContourOp, h: &Hole) {
    w.picks.start = vec![PathPick::xy(Point2::new(h.xy[0], h.xy[1]))];
}

/// How far past the stock's edge, beyond the kerf, a punch's start from the
/// edge stands (flow slice 52g), mm: the wire is threaded in the air there.
pub const EDGE_MARGIN: f64 = 1.0;

/// A punch's start from the stock's edge (flow slice 52g), for a punch with
/// no setup start hole outside its profile: on the stock side nearest the
/// profile, level with the profile's middle, `kerf` + [`EDGE_MARGIN`] out
/// from the stock's edge (the wire is threaded in the air and cuts in from
/// the edge; the straight lead to the path's nearest point crosses only the
/// waste between). `None` without a stock, with a kerf that is not a
/// number, or when the profile reaches past the stock on every side.
#[must_use]
pub fn edge_start(world: &World, setup: Option<&str>, profile: &Loop, kerf: f64) -> Option<[f64; 2]> {
    if !(kerf.is_finite() && kerf > 0.0) {
        return None;
    }
    let stock = crate::setup_stock::effective_stock_aabb(world, setup)?;
    let pts = profile.points();
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for p in pts {
        lo = [lo[0].min(p.x), lo[1].min(p.y)];
        hi = [hi[0].max(p.x), hi[1].max(p.y)];
    }
    if !(lo[0].is_finite() && hi[0].is_finite() && lo[1].is_finite() && hi[1].is_finite()) {
        return None;
    }
    let out = kerf + EDGE_MARGIN;
    let mid = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5];
    // (the gap between the profile and the stock's side, the start there)
    let sides = [
        (lo[0] - stock.min.x, [stock.min.x - out, mid[1]]),
        (stock.max.x - hi[0], [stock.max.x + out, mid[1]]),
        (lo[1] - stock.min.y, [mid[0], stock.min.y - out]),
        (stock.max.y - hi[1], [mid[0], stock.max.y + out]),
    ];
    sides
        .into_iter()
        .filter(|(gap, at)| gap.is_finite() && *gap >= 0.0 && at.iter().all(|v| v.is_finite()))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, at)| at)
}

/// Whether `at` stands outside the stock: a start from the stock's edge.
#[must_use]
pub fn outside_stock(world: &World, setup: Option<&str>, at: [f64; 2]) -> bool {
    crate::setup_stock::effective_stock_aabb(world, setup)
        .is_some_and(|s| at[0] < s.min.x || at[0] > s.max.x || at[1] < s.min.y || at[1] > s.max.y)
}

/// The law of a wire cut's tabs (flow slice 52e, walk f12): with stated
/// positions the count IS the number of positions. Refused at the command
/// door (the page and MCP alike), not first at Generate.
#[must_use]
pub fn tab_count_refusal(w: &WireContourOp) -> Option<String> {
    let t = w.tabs.as_ref()?;
    let (c, n) = (t.count?, t.at.len());
    // A count of 0 is the generator's own refusal ("1 to 64"), by name.
    (n > 0 && c > 0 && usize::try_from(c).ok() != Some(n)).then(|| {
        format!(
            "the tab count is {c} but {n} tab position(s) are stated - with stated positions the count is the number of positions: set the count to {n}, or state one position for each tab"
        )
    })
}

/// `n` places on `profile` at equal steps of its length, the first at the
/// point of the profile nearest `from` (the first tab); the first place is
/// `from`'s own, so callers take places 1.. as the new ones.
#[must_use]
pub fn tab_places(profile: &Loop, n: usize, from: [f64; 2]) -> Vec<[f64; 2]> {
    let pts = profile.points();
    let m = pts.len();
    if m < 2 || n == 0 {
        return Vec::new();
    }
    let seg = |i: usize| (pts[i % m], pts[(i + 1) % m]);
    let len = |i: usize| {
        let (a, b) = seg(i);
        (b.x - a.x).hypot(b.y - a.y)
    };
    // The foot of `from` on the ring: the segment and the length before it.
    let mut best = (f64::INFINITY, 0usize, 0.0_f64);
    for i in 0..m {
        let (a, b) = seg(i);
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let l2 = dx * dx + dy * dy;
        let t = if l2 > 0.0 { (((from[0] - a.x) * dx + (from[1] - a.y) * dy) / l2).clamp(0.0, 1.0) } else { 0.0 };
        let d = (a.x + t * dx - from[0]).hypot(a.y + t * dy - from[1]);
        if d < best.0 {
            best = (d, i, t * len(i));
        }
    }
    let total: f64 = (0..m).map(len).sum();
    if !(total.is_finite() && total > 0.0) {
        return Vec::new();
    }
    let start: f64 = (0..best.1).map(len).sum::<f64>() + best.2;
    (0..n)
        .filter_map(|k| {
            let mut s = (start + total * k as f64 / n as f64) % total;
            for i in 0..m {
                let l = len(i);
                if s <= l || i + 1 == m {
                    let (a, b) = seg(i);
                    let t = if l > 0.0 { (s / l).min(1.0) } else { 0.0 };
                    return Some([a.x + t * (b.x - a.x), a.y + t * (b.y - a.y)]);
                }
                s -= l;
            }
            None
        })
        .collect()
}

/// The proposed tab width for a plate `thickness` mm thick: the share of
/// the thickness, within the bounds, to 0.1 mm.
#[must_use]
pub fn tab_width(thickness: f64) -> f64 {
    if !(thickness.is_finite() && thickness > 0.0) {
        return TAB_WIDTH_MIN;
    }
    ((thickness * TAB_WIDTH_SHARE).clamp(TAB_WIDTH_MIN, TAB_WIDTH_MAX) * 10.0).round() / 10.0
}

/// The plate thickness the draft cuts: its top less its bottom.
#[must_use]
pub fn thickness(world: &World, setup: Option<&str>, src: &SrcRef, w: &WireContourOp) -> Option<f64> {
    let top = resolve_height(world, setup, Some(src), w.top_z)?;
    let bottom = resolve_height(world, setup, Some(src), w.bottom_z)?;
    let t = top - bottom;
    (t.is_finite() && t > 0.0).then_some(t)
}

/// The middle of a long straight side of `profile`, the one farthest from
/// `start` among the sides at least [`LONG_SIDE_SHARE`] of the longest.
#[must_use]
pub fn tab_position(profile: &Loop, start: Option<Point2>) -> Option<[f64; 2]> {
    let pts = profile.points();
    let n = pts.len();
    if n < 2 {
        return None;
    }
    let sides: Vec<(f64, Point2)> = (0..n)
        .filter_map(|i| {
            let (a, b) = (pts.get(i)?, pts.get((i + 1) % n)?);
            let len = (b.x - a.x).hypot(b.y - a.y);
            len.is_finite().then(|| (len, Point2::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)))
        })
        .collect();
    let longest = sides.iter().map(|(l, _)| *l).fold(0.0_f64, f64::max);
    if longest <= 0.0 {
        return None;
    }
    let away = |m: &Point2| start.map_or(0.0, |s| (m.x - s.x).hypot(m.y - s.y));
    sides
        .iter()
        .filter(|(l, _)| *l >= LONG_SIDE_SHARE * longest)
        .max_by(|a, b| away(&a.1).total_cmp(&away(&b.1)).then(a.0.total_cmp(&b.0)))
        .map(|(_, m)| [m.x, m.y])
}

/// The tabs that "Hold with tabs" starts from: one tab, the width from the
/// plate thickness, the main cut's condition for the cut-off (the door
/// wants the cut-off on the main cut's offset), and a position on the
/// profile when it can be read. Unknown parts stay unstated, asked at
/// their field.
#[must_use]
pub fn tab_defaults(world: &World, setup: Option<&str>, tool: &str, src: &SrcRef, w: &WireContourOp) -> WireTabs {
    let start = w.picks.start.first().map(|p| p.xy);
    let at = profile(world, setup, tool, src, w).and_then(|p| tab_position(&p, start));
    WireTabs {
        count: Some(1),
        width: Some(thickness(world, setup, src, w).map_or(TAB_WIDTH_MIN, tab_width)),
        at: at.into_iter().collect(),
        cutoff_condition: w.condition.clone(),
    }
}

#[cfg(test)]
#[path = "wire_defaults_tests.rs"]
mod tests;
