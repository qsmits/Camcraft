//! #6571, flow v2 slice 33: the rows of the post library: the posts
//! searched, filtered by source, sorted and grouped by the machine kind that
//! they serve, with each cell's words ready to draw. Built when an input
//! changes (the list, the setups' posts, the marks, the search, the source or
//! the order), never on a still frame. The state words are the library
//! windows' (flow v2 2.2): "in use", "in project", "default", "refused",
//! "file missing", "this session"; nothing here says "ready" or "proven",
//! because nothing here has run the post. Which posts the list shows for the mounted machine,
//! their order and why a post does not match are `post_pick`'s (#6077): this
//! module keeps no rule of its own.
//! Provenance: our own view over `camcraft_app::post_library`; no HSMWorks
//! material involved.

use std::collections::HashMap;
use std::sync::Arc;

use camcraft_app::machine::Kind;
use camcraft_app::post_library::{PostEntry, PostSource};
use camcraft_app::prefs::LibraryPrefs;
use camcraft_app::schema::PostRef;
use camcraft_app::{machine, posting, setup, setup_mount};
use solidcraft_ui_kit::natural_cmp;

use crate::egui_app::library_view::list::ListRow;
use crate::egui_app::library_view::{Browse, favourites_first, matches, sort};
use crate::egui_app::post_pick::{self, MachineFilter, Mismatch};
use crate::state::State;

/// The source segments, in the order of [`Browse::source`] (as the Machines
/// window's).
pub(crate) const SOURCES: [&str; 5] = ["All", "Shipped", "My posts", "In project", "Favourites"];
/// Every post: the segment of a page whose user has no starred post.
pub(crate) const ALL: usize = 0;
const SHIPPED: usize = 1;
pub(crate) const MY_POSTS: usize = 2;
const IN_PROJECT: usize = 3;
pub(crate) const FAVOURITES: usize = 4;

/// The kinds of the group rows, in the order of the Machines window.
const KINDS: [Kind; 8] = [Kind::Mill, Kind::Lathe, Kind::MillTurn, Kind::Plasma, Kind::Waterjet, Kind::Laser, Kind::WireEdm, Kind::SinkerEdm];
/// The group rows: the kind that the post serves, then the scripts that
/// state none. The posts that do not match the mounted machine are the last
/// group, from each kind (#6077: they stand under the ones that match).
pub(crate) const GROUPS: [&str; 10] =
    ["Mill", "Lathe", "Mill-turn", "Plasma", "Waterjet", "Laser", "Wire EDM", "Sinker EDM", "Kind not known", "Does not match machine"];
const KIND_NOT_KNOWN: usize = 8;
/// The place in [`GROUPS`] of the posts that do not match the machine.
pub(crate) const OTHERS: usize = 9;

/// The columns: the place of a cell's text in [`Row::cells`].
pub(crate) const NAME: usize = 0;
pub(crate) const WRITES: usize = 1;
pub(crate) const UNITS: usize = 2;
pub(crate) const USED: usize = 3;
pub(crate) const STATE: usize = 4;
/// The star column: its cell text is a mark, so a sort puts the favourites first.
pub(crate) const STAR: usize = 5;

pub(crate) const IN_USE: &str = "in use";
pub(crate) const REFUSED: &str = "refused";
pub(crate) const MISSING: &str = "file missing";

/// One post of the list.
#[derive(Clone, Debug)]
pub struct Row {
    /// Its place in the list that the view was built from.
    pub index: usize,
    /// Its id (`PostEntry::id`).
    pub id: String,
    pub cells: [String; 6],
    /// The kinds that it serves, in words; empty: it states none.
    pub serves: String,
    pub favorite: bool,
    /// Whether the script did not load, or its file is missing.
    pub refused: bool,
    /// The setups that use it ("the setup" for a document with none).
    pub used_by: Vec<String>,
    /// A synthetic row for a post that a setup names and the library lacks.
    pub missing: bool,
    /// Why it does not match the mounted machine; `None`: it matches.
    pub(crate) why: Option<Mismatch>,
}

impl ListRow for Row {
    fn index(&self) -> usize {
        self.index
    }
    fn key(&self) -> &str {
        &self.id
    }
    fn cell(&self, column: usize) -> &str {
        self.cells.get(column).map_or("", String::as_str)
    }
    fn id(&self) -> &str {
        &self.id
    }
    fn favorite(&self) -> bool {
        self.favorite
    }
    fn refused(&self) -> bool {
        self.refused
    }
    fn hover(&self) -> &str {
        &self.id
    }
}

#[derive(Clone, Debug)]
pub struct Group {
    pub slot: usize,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Default)]
pub struct View {
    pub groups: Vec<Group>,
    /// The line under the list.
    pub count: String,
    /// The group that is open at the start.
    pub first: usize,
    /// The rows that the machine filter hides ("Show all posts" is off).
    pub more: usize,
}

impl View {
    /// The row of post `id` with its group, if it passes the filters.
    pub fn row(&self, id: &str) -> Option<(usize, &Row)> {
        self.groups.iter().find_map(|g| g.rows.iter().find(|r| r.id == id).map(|r| (g.slot, r)))
    }

    /// The id of the row at `index` (what a click on the list names).
    pub fn id_at(&self, index: usize) -> Option<&str> {
        self.groups.iter().flat_map(|g| &g.rows).find(|r| r.index == index).map(|r| r.id.as_str())
    }
}

/// The library's id of `post`: the registry name (an old name reads as the
/// name of today), or the file path.
pub(crate) fn id_of(post: &PostRef) -> Option<String> {
    match post {
        PostRef::File(f) => Some(f.clone()),
        other => posting::post_name(other).map(|n| posting::aliases::current_name(n).to_owned()),
    }
}

/// The posts that the setups use, as (post id, setup).
pub(crate) fn used(state: &State) -> Vec<(String, String)> {
    let world = &state.world;
    let names = setup::names(world);
    let each: Vec<Option<&str>> = if names.is_empty() { vec![None] } else { names.iter().map(|n| Some(n.as_str())).collect() };
    each.into_iter()
        .filter_map(|n| {
            let id = id_of(&setup_mount::post_of(world, n))?;
            Some((id, n.unwrap_or("the setup").to_owned()))
        })
        .collect()
}

#[derive(Debug)]
struct Key {
    list: Arc<Vec<PostEntry>>,
    used: Vec<(String, String)>,
    marks: LibraryPrefs,
    query: String,
    source: usize,
    order: sort::Order,
    current: PostRef,
    machine: MachineFilter,
    show_all: bool,
}

/// What `post_pick` says of the listed posts, by id: the place in its order,
/// and why the post does not match the machine. A post that is not here is
/// hidden until "Show all posts".
type Fit = HashMap<String, (usize, Option<Mismatch>)>;

fn fit(current: &PostRef, scan: &posting::FolderScan, machine: Option<&machine::Machine>, show_all: bool) -> Fit {
    let choice = post_pick::choose(current, scan, machine, show_all);
    let shipped = choice.entries.iter().map(|e| (e.name.to_owned(), e.why));
    let extra = choice.extra.iter().map(|e| (e.path.display().to_string(), e.why));
    shipped.chain(extra).enumerate().map(|(place, (id, why))| (id, (place, why))).collect()
}

#[derive(Debug, Default)]
pub struct Cache {
    key: Option<Key>,
    view: Arc<View>,
    /// How many times the view was built (the frame-cost tests read it).
    pub builds: u64,
}

#[cfg(test)]
impl Cache {
    pub(crate) fn view(&self) -> Arc<View> {
        Arc::clone(&self.view)
    }
}

/// The view for the list and what the user browses by now.
pub(crate) fn view(state: &mut State) -> Arc<View> {
    let used = used(state);
    state.post_pane.follow(&used);
    let list = state.post_pane.refresh();
    let current = posting::post_of(&state.world);
    let (_, mounted) = machine::of(&state.world);
    let filter = MachineFilter::from_machine(mounted.as_ref());
    let marks = &state.session_prefs.library;
    let p = &mut state.post_pane;
    let show_all = p.show_all;
    let browse = &p.browse;
    let same = p.rows.key.as_ref().is_some_and(|k| {
        Arc::ptr_eq(&k.list, &list)
            && k.used == used
            && k.marks == *marks
            && k.query == browse.query
            && k.source == browse.source
            && k.order == browse.order
            && k.current == current
            && k.machine == filter
            && k.show_all == show_all
    });
    if !same {
        let scan = p.with_mine(post_pick::scan());
        let browse = &p.browse;
        let fit = fit(&current, &scan, mounted.as_ref(), show_all);
        let machine = mounted.as_ref().map(|m| m.model.as_str()).filter(|m| !m.trim().is_empty());
        p.rows.view = Arc::new(build(&list, (&used, id_of(&current).as_deref(), filter.kind), browse, marks, (&fit, machine)));
        p.rows.builds = p.rows.builds.saturating_add(1);
        p.rows.key = Some(Key { list, used, marks: marks.clone(), query: browse.query.clone(), source: browse.source, order: browse.order, current, machine: filter, show_all });
    }
    Arc::clone(&p.rows.view)
}

/// The group of `e`: the mounted machine's kind when it serves that one, else
/// the first kind that it serves.
fn slot_of(e: &PostEntry, mounted: Option<Kind>) -> usize {
    let serves = |k: Kind| match &e.source {
        PostSource::Builtin => posting::post_serves(&e.id, k),
        PostSource::File(_) | PostSource::Session => match &e.serves {
            Some(kinds) => kinds.iter().any(|word| word == k.word()),
            None => post_pick::header_kind(std::path::Path::new(&e.id)) == Some(k),
        },
    };
    mounted.filter(|k| serves(*k)).or_else(|| KINDS.into_iter().find(|k| serves(*k))).and_then(|k| KINDS.iter().position(|x| *x == k)).unwrap_or(KIND_NOT_KNOWN)
}

/// The source that the page starts on (flow v2 2.2): "Favourites" when the
/// list holds a starred post, else "All".
pub(crate) fn start_source(state: &mut State) -> usize {
    let list = state.post_pane.refresh();
    let marks = &state.session_prefs.library;
    if list.iter().any(|e| marks.post_is_favorite(&e.id)) { FAVOURITES } else { ALL }
}

/// `used`: the posts that the setups use, the active setup's post and the
/// mounted machine's kind. `fit`: what the machine filter says, and the
/// machine's name for the count line.
fn build(
    list: &[PostEntry],
    (used, current, kind): (&[(String, String)], Option<&str>, Option<Kind>),
    browse: &Browse,
    marks: &LibraryPrefs,
    (fit, machine): (&Fit, Option<&str>),
) -> View {
    // A post that a setup names and the library lacks is a row too: its file is gone.
    let gone: Vec<PostEntry> = used
        .iter()
        .map(|(id, _)| id)
        .filter(|id| !list.iter().any(|e| e.id == **id))
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .map(|id| {
            let file = id.to_ascii_lowercase().ends_with(".cps");
            let source = if file { PostSource::File(id.into()) } else { PostSource::Builtin };
            let name = std::path::Path::new(id).file_name().map_or_else(|| id.clone(), |f| f.to_string_lossy().into_owned());
            PostEntry { id: id.clone(), name, source, serves: None, extension: String::new(), units: String::new(), description: String::new(), options: Vec::new(), problem: Some("The file of this post is not in the post folder.".into()) }
        })
        .collect();
    let query = browse.query.to_lowercase();
    let hidden = list.iter().filter(|e| !fit.contains_key(&e.id)).count();
    let mut more = 0;
    let mut rows: Vec<(usize, Row)> = Vec::new();
    for (index, (e, missing)) in list.iter().map(|e| (e, false)).chain(gone.iter().map(|e| (e, true))).enumerate() {
        let fits = missing || fit.contains_key(&e.id);
        let favorite = marks.post_is_favorite(&e.id);
        // The setup's own post keeps its row under every source.
        let in_use = current == Some(e.id.as_str());
        let in_project = used.iter().any(|(id, _)| *id == e.id);
        let shown = in_use
            || match browse.place() {
                FAVOURITES => favorite,
                SHIPPED => e.source == PostSource::Builtin,
                MY_POSTS => e.source != PostSource::Builtin,
                IN_PROJECT => in_project,
                _ => true,
            };
        if !shown {
            continue;
        }
        let why = fit.get(&e.id).and_then(|(_, why)| *why);
        let row = row((index, e), (missing, favorite, in_use), used, marks, why);
        let declared = e.serves.as_deref().unwrap_or_default().join(", ");
        let text = [row.cells[NAME].as_str(), &row.serves, &declared, &row.cells[WRITES], &row.cells[STATE], &e.description].join("\n");
        if !matches(&text.to_lowercase(), &query) {
            continue;
        }
        more += usize::from(!fits);
        if fits {
            rows.push((if why.is_some() { OTHERS } else { slot_of(e, kind) }, row));
        }
    }
    // #6077: the machine's own post first, then the posts that match, then the others.
    let place = |r: &Row| fit.get(&r.id).map_or(usize::MAX, |(place, _)| *place);
    rows.sort_by(|(_, a), (_, b)| place(a).cmp(&place(b)).then_with(|| natural_cmp(&a.cells[NAME], &b.cells[NAME])).then_with(|| a.id.cmp(&b.id)));
    sort::apply(&mut rows, browse.order, |(_, r), column| r.cells.get(column).map_or("", String::as_str));
    favourites_first(browse, &mut rows, |(_, r)| r.favorite);
    let mut groups: Vec<Group> = (0..GROUPS.len()).map(|slot| Group { slot, rows: Vec::new() }).collect();
    let (shown, refused) = (rows.len(), rows.iter().filter(|(_, r)| r.refused).count());
    for (slot, row) in rows {
        if let Some(g) = groups.get_mut(slot) {
            g.rows.push(row);
        }
    }
    groups.retain(|g| !g.rows.is_empty());
    favourites_first(browse, &mut groups, |g| g.slot != OTHERS && g.rows.first().is_some_and(|r| r.favorite));
    let total = list.len() + gone.len();
    let all = if browse.filters() || hidden > 0 { format!("{shown} of {total} posts") } else { format!("{shown} posts") };
    let unfit = (hidden > 0).then(|| format!("{hidden} do not match {}", machine.unwrap_or("the machine")));
    let default_gone = marks.default_post.as_ref().is_some_and(|d| !list.iter().any(|e| e.id == *d));
    let own = current.and_then(|id| groups.iter().find(|g| g.rows.iter().any(|r| r.id == id))).map(|g| g.slot);
    View {
        count: [Some(all), unfit, (refused > 0).then(|| format!("{refused} refused")), default_gone.then(|| "default missing".to_owned())]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(" · "),
        more,
        first: own.or_else(|| groups.first().map(|g| g.slot)).unwrap_or(0),
        groups,
    }
}

/// What the post writes, in words: a file by its extension, or the job folder
/// of the Agie post.
fn writes(e: &PostEntry) -> String {
    if posting::agie::is_native(&PostRef::Named(e.id.clone())) {
        return "Job folder".to_owned();
    }
    let ext = e.extension.trim_start_matches('.');
    if ext.is_empty() { String::new() } else { format!(".{ext} file") }
}

fn row((index, e): (usize, &PostEntry), (missing, favorite, in_use): (bool, bool, bool), used: &[(String, String)], marks: &LibraryPrefs, why: Option<Mismatch>) -> Row {
    let used_by: Vec<String> = used.iter().filter(|(id, _)| *id == e.id).map(|(_, s)| s.clone()).collect();
    let state = if missing {
        MISSING
    } else if e.problem.is_some() {
        REFUSED
    } else if in_use {
        IN_USE
    } else if !used_by.is_empty() {
        "in project"
    } else if marks.default_post.as_deref() == Some(e.id.as_str()) {
        "default"
    } else if e.source == PostSource::Session {
        "this session"
    } else {
        ""
    };
    let serves = match &e.serves {
        Some(kinds) if !kinds.is_empty() => kinds
            .iter()
            .map(|word| Kind::from_word(word).map_or(word.as_str(), |kind| kind.label()))
            .collect::<Vec<_>>()
            .join(", "),
        _ if e.source == PostSource::Builtin && !missing => builtin_serves(&e.id),
        _ => String::new(),
    };
    let users = match used_by.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        many => format!("{} setups", many.len()),
    };
    Row {
        index,
        id: e.id.clone(),
        cells: [e.name.clone(), writes(e), e.units.clone(), users, state.to_owned(), if favorite { "*" } else { "" }.to_owned()],
        serves,
        favorite,
        refused: e.problem.is_some() || missing,
        used_by,
        missing,
        why,
    }
}

/// The kinds that the registry lets a shipped post serve, in words.
fn builtin_serves(name: &str) -> String {
    KINDS.into_iter().filter(|k| posting::post_serves(name, *k)).map(Kind::label).collect::<Vec<_>>().join(", ")
}
