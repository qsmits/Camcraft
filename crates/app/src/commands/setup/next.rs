//! The setup that comes next (flow v2 4.1): it takes what the last setup
//! leaves of the stock, the next free work offset of its machine, and no work
//! zero and no workholding yet, because the part is clamped again. One undo
//! step.
//! Provenance: our own design notes; standard machine-shop practice.

use flecs_ecs::prelude::World;

use super::CreateSetup;
use crate::commands::{CommandError, History, SetSetupMachine, SetSetupStockSource, SetSetupWorkOffset};
use crate::machine::{Kind, Machine};
use crate::setup;
use crate::setup_mount::{kind_of_setup, machine_of};
use crate::setup_stock::StockSource;

/// What [`add_next`] made, and what it could not take over.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NextSetup {
    pub name: String,
    /// The setup before it.
    pub from: String,
    /// Why the setup starts from a copy of the stock block and not from what
    /// `from` leaves; `None` when it takes what `from` leaves.
    pub own_stock: Option<String>,
    /// Why it keeps the first work offset, when the next free one was refused.
    pub offset_refused: Option<String>,
}

impl CreateSetup {
    /// The setup after `from`: its stock block and its part alignment, no
    /// work zero, and the first work offset. `machine`: `None` keeps the
    /// machine and the post of `from`; a machine is mounted on the new setup
    /// only, and what belongs to the machine of `from` stays there.
    ///
    /// # Errors
    /// Those of [`CreateSetup::new`], and a machine that cannot be mounted.
    pub fn after(world: &World, from: &str, machine: Option<(String, Machine)>) -> Result<Self, CommandError> {
        let mut create = Self::new(world, None, Some(from))?;
        create.wcs = None;
        create.def.work_offset = None;
        create.def.work_datum = None;
        // On one mill the setup takes what `from` leaves, so nobody has to
        // confirm its copy of the block: the stock of `from` asks for that.
        if let Some(stock) = create.stock.as_mut().filter(|_| machine.is_none() && kind_of_setup(world, Some(from)) == Kind::Mill) {
            stock.proposed = false;
        }
        if let Some((path, machine)) = machine {
            let def = &mut create.def;
            (def.machine, def.post, def.post_source) = (None, None, Default::default());
            (def.post_options, def.post_properties) = (None, None);
            (def.nose_to_axis, def.workholding_max_rpm, def.trunnion_pivot) = (None, None, None);
            let mount = SetSetupMachine::for_def(world, &create.name, &create.def, Some((path, Some(machine))))?;
            mount.apply_to_def(&mut create.def);
        }
        Ok(create)
    }
}

/// Add the setup that comes after the last one, as one undo step. A document
/// that names no setup names its first one in the same step. The new setup is
/// the active one.
///
/// # Errors
/// Those of [`CreateSetup::after`]; the document and the history are then as
/// before.
pub fn add_next(world: &World, history: &mut History, machine: Option<(String, Machine)>) -> Result<NextSetup, CommandError> {
    history.begin_group("New setup");
    match steps(world, history, machine) {
        Ok(made) => {
            history.commit_group();
            Ok(made)
        }
        Err(err) => {
            history.rollback_group(world);
            Err(err)
        }
    }
}

fn steps(world: &World, history: &mut History, machine: Option<(String, Machine)>) -> Result<NextSetup, CommandError> {
    if setup::names(world).is_empty() {
        history.execute(world, CreateSetup::new(world, None, None)?);
    }
    let from = setup::names(world).pop().ok_or_else(|| CommandError::Invalid("the document has no setup to follow".into()))?;
    let create = CreateSetup::after(world, &from, machine)?;
    let name = create.name().to_owned();
    history.execute(world, create);
    let own_stock = match SetSetupStockSource::new(world, &name, StockSource::FromPrevious) {
        Ok(take) => {
            history.execute(world, take);
            None
        }
        // The carry is refused by name (another machine, a machine that is no
        // mill): the copy of the block stands, and the caller says so.
        Err(err) => Some(err.to_string()),
    };
    let offset_refused = match free_slot(world, &name) {
        0 => None,
        slot => match SetSetupWorkOffset::new(world, &name, Some(slot)) {
            Ok(set) => {
                history.execute(world, set);
                None
            }
            Err(err) => Some(err.to_string()),
        },
    };
    Ok(NextSetup { name, from, own_stock, offset_refused })
}

/// The first work offset that no other setup on the machine of `name` posts.
/// The offsets of another machine are another table.
fn free_slot(world: &World, name: &str) -> usize {
    let machine = machine_of(world, Some(name)).0;
    let used: Vec<usize> = setup::names(world)
        .iter()
        .filter(|n| *n != name && machine_of(world, Some(n)).0 == machine)
        .map(|n| setup::wcs_slot(world, Some(n)))
        .collect();
    (0..=used.len()).find(|slot| !used.contains(slot)).unwrap_or(used.len())
}
