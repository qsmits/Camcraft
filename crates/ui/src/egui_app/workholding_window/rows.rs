//! Workholding library slice 42b: the catalogue of the Workholding window
//! (the shipped entries, then the user's library file) and its rows,
//! searched, filtered by source, sorted and grouped by kind, with each
//! cell's words ready to draw. Built when an input changes, never on a
//! still frame (the frame-cost rule). A row carries its index into the
//! catalogue, so an action always reads the entry that the row shows.
//! Provenance: our own view over `camcraft_app::fixture_library` (flow v2
//! 2.1, workholding DESIGN 3); no HSMWorks material involved.

use std::sync::Arc;

use camcraft_app::fixture_library::{Fits, FixtureEntry, ItemKind, Library, LibraryError, LibraryItem};
use camcraft_app::geometry::{Aabb, Point3};
use camcraft_app::units::{Unit, len};
use camcraft_app::vise::ViseStyle;
use solidcraft_ui_kit::natural_cmp;

use crate::egui_app::library_view::{Browse, favourites_first, list::ListRow, matches, sort};

/// The source segments, in the order of `Browse::source`.
pub(crate) const SOURCES: [&str; 5] = ["All", "Shipped", "My fixtures", "In project", "Favourites"];
pub(crate) const ALL: usize = 0;
pub(crate) const SHIPPED: usize = 1;
pub(crate) const MINE: usize = 2;
pub(crate) const IN_PROJECT: usize = 3;
/// Slice 42c: the starred items; the window starts on it when one exists.
pub(crate) const FAVOURITES: usize = 4;

/// The group rows, in their order (set-ups first: a whole stack is the
/// shortest way to a held part).
pub(crate) const GROUPS: [&str; 6] = ["Set-ups", "Vises", "Pallets and plates", "Accessories", "Own shapes", "Zero-point systems"];
pub(crate) const VISES: usize = 1;
pub(crate) const PLATES: usize = 2;
pub(crate) const ACCESSORIES: usize = 3;
pub(crate) const OWN: usize = 4;
/// Slice 42j: the systems an item can fit, last: they are not placed.
pub(crate) const SYSTEMS: usize = 5;

/// The columns: the place of a cell's text in [`Row::cells`].
pub(crate) const NAME: usize = 0;
pub(crate) const JAW: usize = 1;
pub(crate) const OPENS: usize = 2;
pub(crate) const FIT: usize = 3;
pub(crate) const STATE: usize = 4;
/// The star column (slice 42c); a sort puts the starred first.
pub(crate) const STAR: usize = 5;

/// What an entry builds.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// A parameter entry (a vise, a plate, an accessory).
    Item(ItemKind),
    /// A saved mesh: its facet count and the size of its box (mm).
    Mesh { original: Arc<FixtureEntry>, size: [f64; 3] },
}

/// One entry of the catalogue.
#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub name: String,
    pub note: Option<String>,
    /// A shipped entry is read-only and is not in the file.
    pub shipped: bool,
    pub what: What,
    /// The zero-point system it states that it fits (slice 42j).
    pub fits: Option<Fits>,
}

impl Entry {
    fn item(e: LibraryItem, shipped: bool) -> Self {
        Self { name: e.name, note: e.note, shipped, what: What::Item(e.kind), fits: e.fits }
    }

    pub(crate) fn mesh(&self) -> Option<&FixtureEntry> {
        match &self.what {
            What::Mesh { original, .. } => Some(original),
            What::Item(_) => None,
        }
    }

    /// Check the full catalogue entry inside the library write lock.
    pub(super) fn check_original(&self, lib: &Library) -> Result<(), LibraryError> {
        let same = match &self.what {
            What::Mesh { original, .. } => lib.fixtures.contains(original),
            What::Item(kind) => lib.items.iter().any(|e| {
                e.name == self.name && e.note == self.note && &e.kind == kind && e.fits == self.fits
            }),
        };
        if !self.shipped && !lib.cannot_read(&self.name) && same {
            Ok(())
        } else {
            Err(LibraryError::Refused(format!("'{}' changed or was removed. Refresh the list.", self.name)))
        }
    }

    /// Its id in the favourites: the source and the name.
    #[must_use]
    pub fn id(&self) -> String {
        format!("{}:{}", if self.shipped { "shipped" } else { "mine" }, self.name)
    }

    /// The vise of a vise entry or of a saved set-up (slice 42e).
    #[must_use]
    pub fn vise(&self) -> Option<&camcraft_app::vise::ViseParams> {
        match &self.what {
            What::Item(ItemKind::Vise(p)) => Some(p),
            What::Item(ItemKind::Setup(st)) => Some(&st.vise),
            _ => None,
        }
    }

    /// Its group's place in [`GROUPS`].
    #[must_use]
    pub fn slot(&self) -> usize {
        match &self.what {
            What::Item(ItemKind::Vise(_)) => VISES,
            What::Item(ItemKind::Plate(_)) => PLATES,
            What::Item(ItemKind::Accessory(_)) => ACCESSORIES,
            What::Item(ItemKind::Setup(_)) => 0,
            What::Item(ItemKind::System(_)) => SYSTEMS,
            What::Mesh { .. } => OWN,
        }
    }

    /// The kind in a word, for the about line.
    #[must_use]
    pub fn kind_word(&self) -> &'static str {
        match &self.what {
            What::Item(ItemKind::Vise(p)) if matches!(p.style, ViseStyle::SelfCentering(_)) => "Self-centering vise",
            What::Item(ItemKind::Vise(_)) => "Vise",
            What::Item(ItemKind::Plate(_)) => "Fixture plate",
            What::Item(ItemKind::Accessory(a)) => a.label(),
            What::Item(ItemKind::Setup(_)) => "Saved set-up",
            What::Item(ItemKind::System(_)) => "Zero-point system",
            What::Mesh { .. } => "Own shape",
        }
    }

    /// The key that ties a fixture of the document to this entry: the vise
    /// or plate size, the accessory kind, the mesh's name.
    #[must_use]
    pub fn key(&self) -> String {
        match &self.what {
            What::Item(ItemKind::Vise(p)) => format!("vise:{}", p.size),
            What::Item(ItemKind::Plate(p)) => format!("plate:{}", p.size),
            What::Item(ItemKind::Accessory(a)) => format!("accessory:{}", a.kind()),
            What::Item(ItemKind::Setup(st)) => format!("vise:{}", st.vise.size),
            What::Item(ItemKind::System(_)) => format!("system:{}", self.name),
            What::Mesh { .. } => format!("mesh:{}", self.name),
        }
    }
}

/// The key of fixture `name` (its definition `d`) of the document, as
/// [`Entry::key`] names the entry it came from.
#[must_use]
pub fn fixture_key(name: &str, d: Option<&camcraft_app::schema::FixtureDef>) -> String {
    match d.map(|d| (&d.vise, &d.plate.plate, &d.accessory)) {
        Some((Some(v), _, _)) => format!("vise:{}", v.size),
        Some((_, Some(p), _)) => p.params.as_ref().map_or_else(|| format!("mesh:{name}"), |p| format!("plate:{}", p.size)),
        Some((_, _, Some(a))) => format!("accessory:{}", a.kind()),
        _ => format!("mesh:{name}"),
    }
}

/// The catalogue: the shipped entries, then the file's parameter entries,
/// then its meshes.
#[must_use]
pub fn catalogue(lib: Library) -> Vec<Entry> {
    let shipped = camcraft_app::fixture_library::shipped().into_iter().map(|e| Entry::item(e, true));
    let items = lib.items.into_iter().map(|e| Entry::item(e, false));
    let meshes = lib.fixtures.into_iter().map(|e| {
        let (lo, hi) = e.facets.iter().flat_map(|t| [t.a, t.b, t.c]).fold(([f64::MAX; 3], [f64::MIN; 3]), |(lo, hi), p| {
            ([lo[0].min(p.x), lo[1].min(p.y), lo[2].min(p.z)], [hi[0].max(p.x), hi[1].max(p.y), hi[2].max(p.z)])
        });
        let size = [0, 1, 2].map(|k| (hi[k] - lo[k]).max(0.0));
        Entry { name: e.name.clone(), note: e.note.clone(), shipped: false, fits: e.fits.clone(), what: What::Mesh { original: Arc::new(e), size } }
    });
    shipped.chain(items).chain(meshes).collect()
}

/// One entry of the list.
#[derive(Clone, Debug)]
pub struct Row {
    pub index: usize,
    pub key: String,
    pub cells: [String; 6],
    pub id: String,
    pub favorite: bool,
    pub from: String,
}

impl ListRow for Row {
    fn index(&self) -> usize {
        self.index
    }
    fn key(&self) -> &str {
        &self.key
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
        false
    }
    fn hover(&self) -> &str {
        &self.from
    }
}

/// One kind's rows.
#[derive(Clone, Debug)]
pub struct Group {
    pub slot: usize,
    pub rows: Vec<Row>,
}

/// What the list draws.
#[derive(Clone, Debug, Default)]
pub struct View {
    pub groups: Vec<Group>,
    /// The line under the list.
    pub count: String,
    /// The rows that "Fits the stock" hides.
    pub more: usize,
}

impl View {
    /// The row of catalogue entry `index`, with its group, if it shows.
    pub fn row(&self, index: usize) -> Option<(usize, &Row)> {
        self.groups.iter().find_map(|g| g.rows.iter().find(|r| r.index == index).map(|r| (g.slot, r)))
    }
}

/// Everything the view is built from.
#[derive(Clone, Debug, PartialEq)]
pub struct Inputs {
    /// The keys of the fixtures in the document (`Entry::key`).
    pub used: Vec<String>,
    pub unit: Unit,
    /// The starred ids (slice 42c).
    pub stars: Vec<String>,
    /// Slice 42d: the setup's stock box (min, max), if it has a stock.
    pub stock: Option<[f64; 6]>,
    /// Slice 42d: "Fits the stock" is on: a vise that does not open to the
    /// stock is hidden.
    pub fits: bool,
}

impl Inputs {
    /// The stock as a box.
    #[must_use]
    pub fn stock_box(&self) -> Option<Aabb> {
        self.stock.map(|[a, b, c, d, e, f]| Aabb { min: Point3::new(a, b, c), max: Point3::new(d, e, f) })
    }
}

/// How a vise holds the stock (slice 42d): as it stands, or not at all.
/// Turning the part to suit the vise is the setup page's job.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    AsItStands,
    Neither,
}

/// The two widths that the verdict names: the stock across the jaws and how
/// far the vise opens (mm).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Widths {
    pub across: f64,
    pub opens: f64,
}

/// Slice 42d: how a vise entry (or a set-up's vise, 42e) holds the stock
/// (`None`: no vise, or no stock).
#[must_use]
pub fn fit_of(e: &Entry, stock: Option<&Aabb>) -> Option<(Fit, Widths)> {
    let (vise, stock) = (e.vise()?, stock?);
    let widths = Widths { across: stock.max.y - stock.min.y, opens: vise.max_opening };
    let fit = if camcraft_app::vise::fit_to_stock(vise, stock).is_ok() { Fit::AsItStands } else { Fit::Neither };
    Some((fit, widths))
}

/// The Fit cell's words.
#[must_use]
pub fn fit_words(fit: Fit) -> &'static str {
    match fit {
        Fit::AsItStands => "fits",
        Fit::Neither => "does not fit",
    }
}

/// The view for `list` under `browse`.
#[must_use]
pub fn build(list: &[Entry], inputs: &Inputs, browse: &Browse) -> View {
    let query = browse.query.to_lowercase();
    let stock = inputs.stock_box();
    let (mut hidden, mut narrowest) = (0_usize, f64::MAX);
    let mut rows: Vec<(usize, Row)> = Vec::new();
    for (index, e) in list.iter().enumerate() {
        let in_use = inputs.used.contains(&e.key());
        let favorite = inputs.stars.contains(&e.id());
        let shown = match browse.place() {
            SHIPPED => e.shipped,
            MINE => !e.shipped,
            IN_PROJECT => in_use,
            FAVOURITES => favorite,
            _ => true,
        };
        if !shown {
            continue;
        }
        let fit = fit_of(e, stock.as_ref());
        let mut row = row(index, e, (in_use, favorite), inputs.unit);
        if let Some((f, _)) = fit {
            row.cells[FIT] = fit_words(f).to_owned();
        }
        let text = [row.cells[NAME].as_str(), GROUPS[e.slot()], e.kind_word(), e.note.as_deref().unwrap_or("")].join("\n");
        if !matches(&text.to_lowercase(), &query) {
            continue;
        }
        if inputs.fits
            && let Some((Fit::Neither, w)) = fit
        {
            hidden += 1;
            narrowest = narrowest.min(w.across);
            continue;
        }
        rows.push((e.slot(), row));
    }
    rows.sort_by(|(_, a), (_, b)| natural_cmp(&a.cells[NAME], &b.cells[NAME]).then_with(|| a.key.cmp(&b.key)));
    sort::apply(&mut rows, browse.order, |(_, r), column| r.cells.get(column).map_or("", String::as_str));
    favourites_first(browse, &mut rows, |(_, r)| r.favorite);
    let shown = rows.len();
    let mut groups: Vec<Group> = (0..GROUPS.len()).map(|slot| Group { slot, rows: Vec::new() }).collect();
    for (slot, row) in rows {
        if let Some(g) = groups.get_mut(slot) {
            g.rows.push(row);
        }
    }
    groups.retain(|g| !g.rows.is_empty());
    favourites_first(browse, &mut groups, |g| g.rows.first().is_some_and(|r| r.favorite));
    let all = if browse.filters() || hidden > 0 { format!("{shown} of {} items", list.len()) } else { format!("{shown} items") };
    let count = if hidden > 0 {
        let what = if hidden == 1 { "vise does" } else { "vises do" };
        format!("{all} · {hidden} {what} not open to {} {}", crate::egui_app::stock_info::shown_len(narrowest, inputs.unit), inputs.unit.suffix())
    } else {
        all
    };
    View { groups, count, more: hidden }
}

fn row(index: usize, e: &Entry, (in_use, favorite): (bool, bool), unit: Unit) -> Row {
    let (jaw, opens) = e.vise().map_or_else(Default::default, |p| (len(p.jaw_width, unit, 3), len(p.max_opening, unit, 3)));
    let state = if in_use { "in project" } else { "" };
    Row {
        index,
        key: e.name.clone(),
        cells: [e.name.clone(), jaw, opens, String::new(), state.to_owned(), if favorite { "*" } else { "" }.to_owned()],
        id: e.id(),
        favorite,
        from: if e.shipped { "Shipped with CamCraft".to_owned() } else { "My fixtures".to_owned() },
    }
}

/// Slice 42c: the source the window starts on: Favourites when an item of
/// the catalogue carries a star, else All (as the Machines window, #7699).
#[must_use]
pub fn start_source(list: &[Entry], stars: &[String]) -> usize {
    if list.iter().any(|e| stars.contains(&e.id())) { FAVOURITES } else { ALL }
}

/// What a view was built from: the catalogue, the inputs, the search, the
/// source and the order.
type Key = (Arc<Vec<Entry>>, Inputs, String, usize, sort::Order);

/// The view as last built, replaced when an input changes.
#[derive(Debug, Default)]
pub struct Cache {
    key: Option<Key>,
    view: Arc<View>,
    /// How many times the view was built (the frame-cost test reads it).
    pub builds: u64,
}

impl Cache {
    /// The view that the last frame drew.
    #[cfg(test)]
    pub(crate) fn view_now(&self) -> Arc<View> {
        Arc::clone(&self.view)
    }

    /// The view for these inputs: the cached one when nothing changed.
    pub fn view(&mut self, list: &Arc<Vec<Entry>>, inputs: Inputs, browse: &Browse) -> Arc<View> {
        let same = self.key.as_ref().is_some_and(|(l, i, q, s, o)| {
            Arc::ptr_eq(l, list) && *i == inputs && *q == browse.query && *s == browse.source && *o == browse.order
        });
        if !same {
            self.view = Arc::new(build(list, &inputs, browse));
            self.builds = self.builds.saturating_add(1);
            self.key = Some((Arc::clone(list), inputs, browse.query.clone(), browse.source, browse.order));
        }
        Arc::clone(&self.view)
    }
}
