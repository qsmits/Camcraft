//! Inputs of the viewport height notes. Provenance: CamCraft's
//! resolve_params and stock_only_model.

use camcraft_app::operation::{Height, OpParams};
use flecs_ecs::prelude::{Entity, World};

/// Without any raw-stock mark, no stock can qualify. Avoid collecting
/// the whole program just to find that a rectangular block has no mark.
pub(super) fn excluded_part(world: &World) -> Option<Entity> {
    let mut marked = false;
    world.each_entity::<&camcraft_app::schema::StockSourceOnly>(|_, _| marked = true);
    if marked { camcraft_app::stock_source::stock_only_model(world) } else { None }
}

#[derive(PartialEq)]
pub(super) enum Inputs {
    Drill(Height, Height, Option<Height>, Option<Height>),
    Other(Box<OpParams>),
}

impl Inputs {
    /// Drill resolves these four planes, regardless of which holes it cuts.
    /// Keep the full input for other kinds, including Face stock refusal.
    pub(super) fn of(params: &OpParams) -> Self {
        match params {
            OpParams::Drill { clearance_z, top_z, bottom_z, retract_z, .. } => {
                Self::Drill(*clearance_z, *top_z, *bottom_z, *retract_z)
            }
            _ => Self::Other(Box::new(params.clone())),
        }
    }
}
