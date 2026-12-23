//! Built-in accessory state (#789): the "Add accessory…" dialog's draft,
//! each placed accessory row's size draft (one per accessory, by name),
//! and the handlers its commands land through. Placing is the undoable
//! `InsertAccessory`; resizing a placed one is the undoable
//! `SetAccessory`. The drafts are view state, never history.
//! Provenance: our own dialog state over our own accessory commands.

use camcraft_app::accessory::{self, Accessory};
use camcraft_app::commands::{AccessoryPlacement, InsertAccessory, SetAccessory, from_euler_degrees};
use camcraft_app::fixture;
use camcraft_app::geometry::Point3;
use camcraft_app::model;
use camcraft_app::schema::Location;

use super::{ErrorScope, FixtureLibDialog, State};

/// The stock's default height over the jaws for parallels: 1/4 in.
pub const DEFAULT_ABOVE: f64 = 6.35;

/// Choose which measurement stays fixed if the stock changes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ParallelFit {
    #[default]
    Above,
    Fixed,
    Floor,
}

/// "Add accessory…": the picked kind, its (editable) figures, and where
/// it goes - at a typed pose, (parallels) under the stock in a vise, or
/// (a lathe chuck, #1468; a shank holder, slice 42k) fitted to the stock.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessoryDraft {
    /// The Fixtures node's setup (`""` - the implicit setup).
    pub setup: String,
    pub params: Accessory,
    /// The setup's built-in vises, for the parallels fit.
    pub vises: Vec<String>,
    /// Parallels: fit under the stock in this vise (`None` - by pose).
    pub in_vise: Option<String>,
    /// The stock's top over the jaws, mm (the parallels fit).
    pub above: f64,
    pub parallel_fit: ParallelFit,
    /// A lathe chuck or a shank holder: fit it to the setup's stock
    /// (`false` - by pose). Ticked when a kind is picked that the stock
    /// suits: round stock for a chuck, any stock for a shank holder.
    pub on_stock: bool,
    /// Whether the setup's stock is round (`None`: it has no stock).
    pub round_stock: Option<bool>,
    /// The accessory frame's origin, mm.
    pub pos: [f64; 3],
    pub yaw_deg: f64,
    pub error: Option<String>,
}

/// Why `kind` cannot be opened: no built-in accessory of that name. The
/// words the MCP `add_accessory` tool refuses with (#7002).
fn no_builtin_accessory(kind: &str) -> String {
    format!("no built-in accessory '{kind}' (one of {})", accessory::KINDS.join(", "))
}

/// Whether a stock, round or not, suits a fit of `a` to it.
fn suits(a: &Accessory, round: Option<bool>) -> bool {
    if accessory::shank::of(a).is_some() { round.is_some() } else { round == Some(true) }
}

impl AccessoryDraft {
    /// Pick kind `kind` (an `accessory::KINDS` key): its defaults replace
    /// the draft's figures. A kind with no default is refused by name
    /// (#7002): the figures stay as they were, the reason goes in
    /// `error`, and it comes back for the caller to raise in the status.
    pub fn pick(&mut self, kind: &str) -> Option<String> {
        let Some(a) = Accessory::default_of(kind) else {
            let msg = no_builtin_accessory(kind);
            self.error = Some(msg.clone());
            return Some(msg);
        };
        self.params = a;
        self.parallel_fit = ParallelFit::Above;
        self.on_stock = suits(&self.params, self.round_stock);
        self.error = None;
        None
    }

    /// Does the Place button fit this kind (a lathe chuck, a shank holder)
    /// to the stock? An
    /// inside grip never is: the stock's box does not give its bore.
    #[must_use]
    pub fn fits_stock(&self) -> bool {
        self.on_stock && self.params.fits_to_stock() && self.params.grip() != Some(accessory::chuck::Grip::Inside)
    }

    /// Where the Place button puts it, refused by name when the yaw is not a
    /// finite angle. The yaw goes through the app's finite-angle law
    /// (#6884): `quat_from_euler` substitutes identity for a non-finite
    /// angle, so a NaN yaw used to place the accessory unrotated and say
    /// nothing.
    pub fn placement(&self) -> Result<AccessoryPlacement, String> {
        Ok(match (&self.params, &self.in_vise) {
            (Accessory::Parallels { .. }, Some(vise)) => {
                let vise = vise.clone();
                match self.parallel_fit {
                    ParallelFit::Above => AccessoryPlacement::UnderStockInVise { vise, above: self.above },
                    ParallelFit::Fixed => AccessoryPlacement::FixedParallels { vise, above: None },
                    ParallelFit::Floor => AccessoryPlacement::ViseFloor { vise },
                }
            }
            _ if self.fits_stock() => AccessoryPlacement::OnStock,
            _ => AccessoryPlacement::At(Location {
                pos: Point3::new(self.pos[0], self.pos[1], self.pos[2]),
                rot: from_euler_degrees([0.0, 0.0, self.yaw_deg])
                    .map_err(|err| format!("accessory not placed: {err}"))?,
            }),
        })
    }
}

/// One accessory row's size draft: `value` is what the fields show and
/// Apply sends; `live` the parameters it was taken from. When the live
/// parameters move (Apply, undo, redo) the draft follows them.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessorySizeDraft {
    pub live: Accessory,
    pub value: Accessory,
}

/// The words of a refused placement. What the user must do first stands alone.
fn not_placed(err: camcraft_app::commands::CommandError) -> String {
    match err {
        camcraft_app::commands::CommandError::Needs(first) => first,
        other => format!("accessory not placed: {other}"),
    }
}

impl State {
    /// Open the accessory dialog over `setup`'s Fixtures node, on
    /// parallels - fitted into the setup's first built-in vise, if any.
    pub fn open_accessory_dialog(&mut self, setup: String) {
        self.open_accessory_dialog_on(accessory::KINDS[0], setup);
    }

    /// Open the dialog on `kind` rather than on `KINDS[0]` (#7002: the
    /// kind is a parameter so the refusal below has one honest test).
    /// A kind with no default is refused by name and opens nothing: no
    /// size is ever made up for it.
    pub fn open_accessory_dialog_on(&mut self, kind: &str, setup: String) {
        let declared = (!setup.is_empty()).then_some(setup.as_str());
        let vises: Vec<String> = fixture::tagged(&self.world, declared)
            .into_iter()
            .filter(|(_, e)| fixture::def_of(&self.world, e).is_some_and(|d| d.vise.is_some()))
            .map(|(n, _)| n)
            .collect();
        let Some(params) = Accessory::default_of(kind) else {
            self.refuse(ErrorScope::Setup, no_builtin_accessory(kind));
            return;
        };
        let in_vise = vises.first().cloned();
        let round_stock = camcraft_app::setup_stock::effective_stock_aabb(&self.world, declared).map(|b| accessory::chuck::stock_is_round(&b));
        let on_stock = suits(&params, round_stock);
        self.fixture_lib = Some(FixtureLibDialog::Accessory(AccessoryDraft {
            setup,
            params,
            vises,
            in_vise,
            above: DEFAULT_ABOVE,
            parallel_fit: ParallelFit::Above,
            on_stock,
            round_stock,
            pos: [0.0; 3],
            yaw_deg: 0.0,
            error: None,
        }));
    }

    /// `CommandKind::InsertAccessory`: one `InsertAccessory`. Closes the
    /// dialog on success; a refusal is named in it and in the status.
    pub(super) fn insert_accessory(&mut self, setup: Option<String>, params: &Accessory, placement: AccessoryPlacement) {
        let floor = matches!(placement, AccessoryPlacement::ViseFloor { .. });
        match InsertAccessory::new(&self.world, params, setup.as_deref(), placement).map_err(not_placed) {
            Ok(command) => {
                let name = command.name().to_owned();
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                *self.status = if floor { "Stock seated on the vise floor".into() } else { format!("placed {name}") };
                self.fixture_lib = None;
            }
            Err(msg) => {
                if let Some(FixtureLibDialog::Accessory(d)) = self.fixture_lib.as_mut() {
                    d.error = Some(msg.clone());
                }
                self.refuse(ErrorScope::Setup, msg);
            }
        }
    }

    /// A height entered on a seated pair is a physical size, just as on
    /// the vise card. Resolve the owner at commit time, never per frame.
    fn refit_height(&mut self, name: &str, params: &Accessory) -> bool {
        let Accessory::Parallels { height, .. } = params else { return false };
        let Some(def) = model::find_by_name(&self.world, name).and_then(|e| fixture::def_of(&self.world, &e)) else { return false };
        let Some(Accessory::Parallels { height: old, .. }) = def.accessory else { return false };
        if *height == old {
            return false;
        }
        let setup = def.setup.as_deref();
        let mut owners = fixture::tagged(&self.world, setup).into_iter().filter_map(|(vise, e)| {
            fixture::def_of(&self.world, &e)?.vise?;
            let (pair, ..) = camcraft_app::commands::accessory::pair_in(&self.world, setup, &vise)?;
            (pair == name).then_some(vise)
        });
        let owner = owners.next();
        let ambiguous = owners.next().is_some();
        if owner.is_none() && !def.fixed_parallels {
            return false;
        }
        // A refusal also restores the actual height in the card.
        self.accessory_sizes.remove(name);
        if let Some(vise) = owner.filter(|_| !ambiguous) {
            self.insert_accessory(def.setup, params, AccessoryPlacement::FixedParallels { vise, above: None });
        } else {
            self.refuse(ErrorScope::Setup, format!("Cannot identify a single vise for '{name}'. Check the parallels first."));
        }
        true
    }

    /// `CommandKind::SetAccessory`: one checked fit or a free resize.
    pub(super) fn set_accessory(&mut self, name: &str, params: Accessory) {
        if self.refit_height(name, &params) {
            return;
        }
        match SetAccessory::new(&self.world, name, params) {
            Ok(command) => {
                self.history.execute(&self.world, command);
                self.doc_version += 1;
                self.accessory_sizes.remove(name);
                *self.status = format!("{name}: resized");
            }
            Err(err) => self.refuse(ErrorScope::Setup, format!("accessory not changed: {err}")),
        }
    }

    /// Accessory `name`'s size draft, `live` its parameters in the world
    /// now: kept while they stand still, refreshed once they move. Each
    /// row has its own, so two rows never reset each other's typing.
    pub fn accessory_size_draft(&mut self, name: &str, live: &Accessory) -> &mut Accessory {
        let d = self
            .accessory_sizes
            .entry(name.to_owned())
            .or_insert_with(|| AccessorySizeDraft { live: live.clone(), value: live.clone() });
        if &d.live != live {
            *d = AccessorySizeDraft { live: live.clone(), value: live.clone() };
        }
        &mut d.value
    }

    /// Drop the drafts of accessories that are gone (deleted, renamed or
    /// no longer built-in accessories).
    pub fn retire_accessory_size_drafts(&mut self) {
        let world = &self.world;
        self.accessory_sizes.retain(|name, _| {
            model::find_by_name(world, name)
                .and_then(|e| fixture::def_of(world, &e))
                .is_some_and(|d| d.accessory.is_some())
        });
    }
}
