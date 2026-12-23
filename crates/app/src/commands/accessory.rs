//! Built-in accessory commands (#789): place a generated workholding
//! accessory into a setup, and resize a placed one - each ONE undo unit.
//! Placing goes through the fixture library's insert path
//! (`InsertFixture`, marked with the accessory's parameters), so an
//! accessory is an ordinary meshed fixture to the collision laws, the
//! project file and every fixture command. Parallels fitted under the
//! stock inside a built-in vise also drop the vise (`MoveFixture`) in the
//! same unit. Exchanging a pair keeps the existing fixture identity.
//! Resizing regenerates the mesh through `UpdateModel` (the
//! revision moves, so caches see the new steel) and swaps the marker.
//!
//! Provenance: our own composition of the insert, move, update and marker
//! commands over `accessory`'s generated geometry (the #788 vise pattern).

use flecs_ecs::prelude::World;

#[path = "parallel_pair.rs"]
mod pair;
pub(crate) use pair::existing;
pub use pair::{Preview, pair_in, preview};

use crate::accessory::{self, Accessory};
use crate::commands::{BatchCommand, Command, CommandError, InsertFixture, UpdateModel, shank_turn};
use crate::fixture;
use crate::fixture_library::FixtureEntry;
use crate::geometry::{IDENTITY_Q, Mesh, Point3};
use crate::held_stock;
use crate::model;
use crate::schema::{FixtureDef, Location};

/// Where a new accessory goes.
#[derive(Clone, Debug, PartialEq)]
pub enum AccessoryPlacement {
    /// The accessory frame's origin at this pose.
    At(Location),
    /// Parallels only: under the setup's stock inside built-in vise
    /// `vise`, so the stock's top stands `above` mm over the jaws - the
    /// parallels' height is set to fit and the vise drops to suit.
    UnderStockInVise { vise: String, above: f64 },
    /// Keep the pair's physical height. A stated above must agree.
    FixedParallels { vise: String, above: Option<f64> },
    /// Remove this vise's pair and seat the vise on the stock again.
    ViseFloor { vise: String },
    /// Lathe chucks only (#1442): closed on the setup's round stock,
    /// standing on its axis - the grip (or collet bore) set to the
    /// stock's diameter, the face at its underside (a collet chuck's
    /// nose face its nose length above, the stock that deep in it). A shank
    /// holder too (slice 42k): upright, the end of its shank under the
    /// middle of the stock, whatever the stock's shape.
    OnStock,
}

/// Place accessory `params` into setup context `setup` (`None` - the
/// implicit first setup).
pub struct InsertAccessory {
    name: String,
    at: Location,
    params: Option<Accessory>,
    batch: BatchCommand,
}

impl InsertAccessory {
    /// Refused when the accessory breaks its law (named), the setup is
    /// gone, the pose is not a finite rigid frame, or (fitting parallels)
    /// the vise is not a built-in vise, the setup has no stock, the
    /// stock already stands that high, or the pair does not fit the jaws;
    /// (fitting on the stock) the accessory is no chuck or shank holder, the
    /// setup has no stock, the stock is not round about a vertical axis,
    /// or the chuck cannot close on it.
    pub fn new(world: &World, params: &Accessory, setup: Option<&str>, placement: AccessoryPlacement) -> Result<Self, CommandError> {
        let (params, at) = match placement {
            AccessoryPlacement::At(loc) => (params.clone(), loc),
            AccessoryPlacement::OnStock => fit_on_stock(world, params, setup)?,
            AccessoryPlacement::UnderStockInVise { vise, above } => {
                return pair::place(world, setup, &vise, params, pair::Fit::Above(above), None);
            }
            AccessoryPlacement::FixedParallels { vise, above } => {
                return pair::place(world, setup, &vise, params, pair::Fit::Fixed(above), None);
            }
            AccessoryPlacement::ViseFloor { vise } => return pair::floor(world, setup, &vise),
        };
        let inner = insert(world, &params, setup, at)?;
        let name = inner.name().to_owned();
        let at = inner.location();
        Ok(Self {
            name,
            at,
            params: Some(params),
            batch: BatchCommand::new("place an accessory", vec![Box::new(inner)]),
        })
    }

    /// The inserted or updated fixture name. On removal, the seated vise.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The pose of the accessory frame, or the seated vise on removal.
    #[must_use]
    pub fn location(&self) -> Location {
        self.at
    }

    /// The landed parameters, including the fitted height. None on removal.
    #[must_use]
    pub fn params(&self) -> Option<&Accessory> {
        self.params.as_ref()
    }
}

fn insert(world: &World, params: &Accessory, setup: Option<&str>, pick: Location) -> Result<InsertFixture, CommandError> {
    let entry = FixtureEntry {
        name: params.label().to_owned(),
        note: None,
        datum: Location {
            pos: Point3::ZERO,
            rot: IDENTITY_Q,
        },
        facets: params.mesh().map_err(CommandError::Invalid)?,
        step_source: None,
        profile: None,
        fits: None,
    };
    Ok(InsertFixture::new(world, &entry, setup, pick)?.with_accessory(params.clone()))
}

/// A part turn already refits the vise. A fixed pair follows that refit
/// as part of the same step, including the spacing and both poses.
pub(super) fn turned_pair(
    world: &World,
    setup: Option<&str>,
    vise: &str,
    turned: &(crate::vise::ViseParams, Location),
) -> Result<Option<InsertAccessory>, CommandError> {
    let Some((_, params, true)) = existing(world, setup, vise)? else {
        return Ok(None);
    };
    pair::place(world, setup, vise, &params, pair::Fit::Fixed(None), Some(turned.clone())).map(Some)
}

/// A lathe chuck closed on the setup's round stock, or a shank holder under
/// the middle of it, and its pose.
fn fit_on_stock(world: &World, params: &Accessory, setup: Option<&str>) -> Result<(Accessory, Location), CommandError> {
    if let Accessory::ShankHolder(h) = params {
        let at = shank_turn::seat(world, setup, h)?;
        return Ok((params.clone(), Location { pos: at, rot: IDENTITY_Q }));
    }
    if !accessory::chuck::is_chuck(params) {
        return Err(CommandError::Invalid(format!(
            "only a lathe chuck or a shank holder fits on the stock, not a {}",
            params.label().to_lowercase()
        )));
    }
    let named = |e: String| CommandError::Invalid(format!("{} on the stock: {e}", params.label()));
    let stock = match held_stock::held(world, setup).map_err(named)? {
        Some(h) => accessory::chuck::box_in(params, &h).map_err(named)?,
        None => model::stock_world_aabb_for(world, setup)
            .ok_or_else(|| CommandError::Needs(crate::vise_fit::no_stock_message(setup, "the chuck on")))?,
    };
    let (fit, at) = accessory::chuck::fit_to_stock(params, &stock).map_err(named)?;
    Ok((fit, Location { pos: at, rot: IDENTITY_Q }))
}

impl Command for InsertAccessory {
    fn apply(&self, world: &World) {
        self.batch.apply(world);
    }

    fn invert(&self, world: &World) {
        self.batch.invert(world);
    }
}

/// Resize a placed built-in accessory: the mesh is regenerated and the
/// marker updated together.
pub struct SetAccessory {
    name: String,
    update: UpdateModel,
    prev: FixtureDef,
    next: FixtureDef,
}

impl SetAccessory {
    /// Set accessory `name` to `params`. Refused when `name` is not a
    /// built-in accessory, `params` is another kind, or breaks the law.
    pub fn new(world: &World, name: &str, params: Accessory) -> Result<Self, CommandError> {
        let cmd = Self::resize(world, name, params)?;
        if cmd.prev.fixed_parallels && cmd.prev.accessory != cmd.next.accessory {
            return Err(CommandError::Invalid(format!(
                "'{name}' is a fixed pair: change its size on the vise's Parallels row"
            )));
        }
        Ok(cmd)
    }

    /// The fit and SeatFixture update the spacing along with the jaw
    /// opening. A free resize cannot detach a chosen pair from its seat.
    pub(super) fn resize(world: &World, name: &str, params: Accessory) -> Result<Self, CommandError> {
        let prev = accessory_def(world, name)?;
        let was = prev.accessory.as_ref().map_or("", Accessory::kind);
        if was != params.kind() {
            return Err(CommandError::Invalid(format!(
                "'{name}' is a {}; it cannot become a {}",
                accessory::label_of(was).to_lowercase(),
                params.label().to_lowercase()
            )));
        }
        let facets = params.mesh().map_err(|e| CommandError::Invalid(format!("'{name}': {e}")))?;
        if let Some(m) = &prev.plate.mount
            && accessory::subplate::figures(&params).is_some()
        {
            crate::commands::fixture_plate::still_seated(world, name, m, &params, &facets)?;
        }
        let update = UpdateModel::new(world, name, Mesh::from_facets(facets))?;
        let next = FixtureDef {
            accessory: Some(params),
            ..prev.clone()
        };
        Ok(Self {
            name: name.to_owned(),
            update,
            prev,
            next,
        })
    }

    /// The parameters the edit lands.
    #[must_use]
    pub fn params(&self) -> Option<&Accessory> {
        self.next.accessory.as_ref()
    }
}

/// The accessory marker of fixture `name`, or why not.
pub fn accessory_def(world: &World, name: &str) -> Result<FixtureDef, CommandError> {
    let entity = model::find_by_name(world, name).ok_or_else(|| CommandError::NotFound(name.to_owned()))?;
    let def = fixture::def_of(world, &entity).ok_or_else(|| CommandError::Invalid(format!("'{name}' is not a fixture")))?;
    if def.accessory.is_none() {
        return Err(CommandError::Invalid(format!(
            "'{name}' is not a built-in accessory (an imported fixture has a fixed shape)"
        )));
    }
    Ok(def)
}

impl Command for SetAccessory {
    fn apply(&self, world: &World) {
        self.update.apply(world);
        if let Some(e) = model::find_by_name(world, &self.name) {
            e.entity_view(world).set(self.next.clone());
        }
    }

    fn invert(&self, world: &World) {
        self.update.invert(world);
        if let Some(e) = model::find_by_name(world, &self.name) {
            e.entity_view(world).set(self.prev.clone());
        }
    }
}
