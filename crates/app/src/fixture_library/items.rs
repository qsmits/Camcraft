//! Workholding library slice 42a: the entries of the library file that are
//! built from parameters, not from a mesh - a built-in vise, a fixture plate
//! or an accessory with the user's own figures - and the shipped entries
//! that CamCraft makes from its own tables (the built-in vise sizes, the
//! plate presets and the accessory defaults). A shipped entry is read-only
//! and is never stored in the file. A parameter entry is stored in the
//! file's version 2 (`"kind"` and one parameter key); the mesh entries of
//! version 1 are unchanged.
//! Provenance: our own format over this repo's vise, plate and accessory
//! parameters (`project::ViseDto`, `PlateParams`, `Accessory`); no vendor
//! fixture library or asset was read.

use serde_json::{Value, json};

use crate::accessory::{self, Accessory};
use crate::plate::{PlateParams, table as plates};
use crate::project::ViseDto;
use crate::vise::{self, ViseParams};

use super::{Fits, FixtureEntry, ZeroPointSystem, system};

/// The entry kinds of version 2, as the file names them.
pub const MESH: &str = "mesh";
pub const VISE: &str = "vise";
pub const PLATE: &str = "plate";
pub const ACCESSORY: &str = "accessory";
/// Slice 42e: a saved set-up (a stack).
pub const SETUP: &str = "setup";
/// Slice 42j: a zero-point system.
pub const SYSTEM: &str = "system";

/// What a parameter entry builds.
#[derive(Clone, Debug, PartialEq)]
pub enum ItemKind {
    /// A built-in vise with these figures (its opening is fitted when placed).
    Vise(ViseParams),
    /// A fixture plate with these figures.
    Plate(PlateParams),
    /// An accessory (parallels, a block, a chuck...) with these figures.
    Accessory(Accessory),
    /// Slice 42e: a saved set-up: a vise, parallels in it, the stock seat.
    Setup(Box<super::SetupStack>),
    /// Slice 42j: a zero-point system (not workholding by itself).
    System(ZeroPointSystem),
}

impl ItemKind {
    /// The kind as the file names it.
    #[must_use]
    pub fn key(&self) -> &'static str {
        match self {
            ItemKind::Vise(_) => VISE,
            ItemKind::Plate(_) => PLATE,
            ItemKind::Accessory(_) => ACCESSORY,
            ItemKind::Setup(_) => SETUP,
            ItemKind::System(_) => SYSTEM,
        }
    }

    /// The law of the figures (the one each command holds them to).
    pub fn check(&self) -> Result<(), String> {
        match self {
            ItemKind::Vise(p) => p.check(),
            ItemKind::Plate(p) => p.check(),
            ItemKind::Accessory(a) => a.check(),
            ItemKind::Setup(st) => st.check(),
            ItemKind::System(s) => s.check(),
        }
    }
}

/// One parameter entry: a shipped one, or one of the user's file.
#[derive(Clone, Debug, PartialEq)]
pub struct LibraryItem {
    pub name: String,
    pub note: Option<String>,
    pub kind: ItemKind,
    /// The zero-point system it fits (slice 42j; none for a system itself).
    pub fits: Option<Fits>,
}

/// Everything a library file holds: the mesh entries (version 1 and 2) and
/// the parameter entries (version 2 only). A name is used once in the file.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Library {
    pub fixtures: Vec<FixtureEntry>,
    pub items: Vec<LibraryItem>,
    /// The entries of the file that this version cannot read.
    pub unread: Vec<Unread>,
    /// None means the user has not yet saved a set. An empty set is intentional.
    pub parallels: Option<Vec<super::ParallelSize>>,
}

/// An entry of the file that this version cannot read (a kind of a newer
/// CamCraft, a wrong figure). It is left out by name, and each save writes it
/// back as it stood.
#[derive(Clone, Debug, PartialEq)]
pub struct Unread {
    /// Its name, or "#3" for one without a name.
    pub name: String,
    pub why: String,
    pub(super) row: Value,
    /// The version of the file it came from (the rows of version 1 name no kind).
    pub(super) from: u64,
}

impl Unread {
    /// The entry as one line of the file. A version 2 file names each kind.
    pub(super) fn text(&self, v2: bool) -> Result<String, String> {
        let mut row = self.row.clone();
        if v2
            && self.from == super::VERSION
            && let Some(o) = row.as_object_mut()
        {
            o.entry("kind").or_insert_with(|| json!(MESH));
        }
        serde_json::to_string(&row).map_err(|e| format!("fixture library not written: {e}"))
    }
}

impl Library {
    /// The lowest version whose readers know each entry (`VERSION_3`). An entry
    /// that is not read keeps the version of the file it came from: only that
    /// one says for certain who can read it.
    #[must_use]
    pub fn version(&self) -> u64 {
        if self.parallels.is_some() || self.items.iter().any(|e| matches!(&e.kind, ItemKind::Setup(s) if s.fixed_parallels)) {
            return super::VERSION_4;
        }
        let new = |e: &LibraryItem| e.fits.is_some() || matches!(e.kind, ItemKind::System(_) | ItemKind::Accessory(Accessory::ShankHolder(_)));
        let own = if self.fixtures.iter().any(|e| e.fits.is_some()) || self.items.iter().any(new) {
            super::VERSION_3
        } else if self.items.is_empty() {
            super::VERSION
        } else {
            super::VERSION_2
        };
        self.unread.iter().map(|u| u.from).fold(own, u64::max)
    }

    /// Whether each entry of the file names its kind (version 2 and later).
    #[must_use]
    pub fn is_v2(&self) -> bool {
        self.version() >= super::VERSION_2
    }

    /// Whether `name` is an entry of the file, also one that is not read.
    #[must_use]
    pub fn has(&self, name: &str) -> bool {
        self.fixtures.iter().any(|e| e.name == name) || self.items.iter().any(|e| e.name == name) || self.cannot_read(name)
    }

    /// Whether `name` is an entry that this version cannot read.
    #[must_use]
    pub fn cannot_read(&self, name: &str) -> bool {
        self.unread.iter().any(|e| e.name == name)
    }

    /// What is left out, and why, in one line; `None` when each entry reads.
    #[must_use]
    pub fn left_out(&self) -> Option<String> {
        let n = self.unread.len();
        let why: Vec<&str> = self.unread.iter().map(|u| u.why.as_str()).collect();
        (n > 0).then(|| format!("{n} not shown and kept in the file: {}", why.join("; ")))
    }
}

/// The per-item law the reader and every writer share: the name rules of a
/// mesh entry, and the figures' own law.
pub fn check_item(e: &LibraryItem) -> Result<(), String> {
    let name = &e.name;
    if name.trim().is_empty() {
        return Err("a fixture has no name".into());
    }
    if name.trim() != name {
        return Err(format!("fixture '{name}': the name has leading or trailing spaces"));
    }
    if name == crate::fixture::MACHINE_TABLE {
        return Err(format!("fixture '{name}': that name is the derived machine table"));
    }
    if let Some(fits) = &e.fits {
        if matches!(e.kind, ItemKind::System(_)) {
            return Err(format!("fixture '{name}': a zero-point system does not fit another system"));
        }
        fits.check().map_err(|why| format!("fixture '{name}': {why}"))?;
    }
    e.kind.check().map_err(|why| format!("fixture '{name}': {why}"))
}

/// The item as one line of the file (compact JSON), checked first.
pub(super) fn item_text(e: &LibraryItem) -> Result<String, String> {
    check_item(e)?;
    let params = match &e.kind {
        ItemKind::Vise(p) => serde_json::to_value(ViseDto::from_params(p)),
        ItemKind::Plate(p) => serde_json::to_value(p),
        ItemKind::Accessory(a) => serde_json::to_value(a),
        ItemKind::Setup(st) => serde_json::to_value(st.to_disk()),
        ItemKind::System(s) => serde_json::to_value(s),
    }
    .map_err(|err| format!("fixture library not written: {err}"))?;
    let mut v = json!({ "name": e.name, "kind": e.kind.key() });
    if let (Some(note), Some(o)) = (&e.note, v.as_object_mut()) {
        o.insert("note".into(), json!(note));
    }
    if let (Some(fits), Some(o)) = (&e.fits, v.as_object_mut()) {
        o.insert("fits".into(), serde_json::to_value(fits).map_err(|err| format!("fixture library not written: {err}"))?);
    }
    if let Some(o) = v.as_object_mut() {
        o.insert(e.kind.key().into(), params);
    }
    serde_json::to_string(&v).map_err(|err| format!("fixture library not written: {err}"))
}

/// The `fits` key of entry `name`, if it has one.
pub(super) fn read_fits(row: &Value, name: &str) -> Result<Option<Fits>, String> {
    match row.get("fits") {
        None | Some(Value::Null) => Ok(None),
        Some(v) => serde_json::from_value(v.clone()).map(Some).map_err(|e| format!("fixture '{name}': invalid fits: {e}")),
    }
}

/// Read a version 2 entry whose kind is not `"mesh"`. Refused by name.
pub(super) fn read_item(row: &Value, name: String, kind: &str) -> Result<LibraryItem, String> {
    let note = match row.get("note") {
        None | Some(Value::Null) => None,
        Some(v) => Some(v.as_str().ok_or_else(|| format!("fixture '{name}': the note is not text"))?.to_owned()),
    };
    if ![VISE, PLATE, ACCESSORY, SETUP, SYSTEM].contains(&kind) {
        return Err(format!("fixture '{name}': the kind '{kind}' is not known"));
    }
    let params = row.get(kind).ok_or_else(|| format!("fixture '{name}': a {kind} entry has no \"{kind}\" key"))?;
    let bad = |e: serde_json::Error| format!("fixture '{name}': invalid {kind}: {e}");
    let kind = match kind {
        VISE => ItemKind::Vise(serde_json::from_value::<ViseDto>(params.clone()).map_err(bad)?.to_params()),
        PLATE => ItemKind::Plate(serde_json::from_value(params.clone()).map_err(bad)?),
        ACCESSORY => ItemKind::Accessory(serde_json::from_value(params.clone()).map_err(bad)?),
        SETUP => ItemKind::Setup(Box::new(super::SetupStack::from_disk(serde_json::from_value(params.clone()).map_err(bad)?))),
        SYSTEM => ItemKind::System(serde_json::from_value(params.clone()).map_err(bad)?),
        other => return Err(format!("fixture '{name}': the kind '{other}' is not known")),
    };
    let fits = read_fits(row, &name)?;
    let item = LibraryItem { name, note, kind, fits };
    check_item(&item)?;
    Ok(item)
}

/// The shipped entries, made from the built-in tables each time: the vise
/// sizes (standard, then self-centering), the plate presets, each
/// accessory kind with a default and the generic zero-point patterns. Read-only; never in the file.
#[must_use]
pub fn shipped() -> Vec<LibraryItem> {
    let vises = vise::presets().map(|s| LibraryItem { name: format!("Vise {}", s.label), note: None, kind: ItemKind::Vise(s.half_open()), fits: None });
    let plates = plates::PRESETS.iter().map(|p| LibraryItem { name: format!("Grid plate {}", p.label), note: None, kind: ItemKind::Plate(p.params()), fits: None });
    let accessories = accessory::KINDS.iter().filter_map(|k| {
        let a = Accessory::default_of(k)?;
        Some(LibraryItem { name: accessory::label_of(k).to_owned(), note: None, kind: ItemKind::Accessory(a), fits: None })
    });
    let systems = system::shipped().into_iter().map(|(name, s)| LibraryItem { name: name.to_owned(), note: Some(system::GENERIC.to_owned()), kind: ItemKind::System(s), fits: None });
    vises.chain(plates).chain(accessories).chain(systems).collect()
}

#[cfg(test)]
#[path = "v2_tests.rs"]
mod tests;
