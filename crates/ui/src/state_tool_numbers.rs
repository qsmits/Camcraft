//! The controller numbers of a tool: its own one, and since D17 (flow v2 4.6)
//! one for a machine, because each control has its own tool table. The draft of
//! the tool editors holds both; Apply lands them as undoable commands.
//! Provenance: our own state glue over `SetToolNumber` and `SetToolNumberOn`.

use camcraft_app::commands::{SetToolNumber, SetToolNumberOn};
use camcraft_app::world::World;
use camcraft_app::{model, tool_numbers_on};

use super::{CommandKind, ErrorScope, State, ToolUi};

/// The number of a tool on one machine, as an editor shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberOn {
    /// The mount path of the machine.
    pub path: String,
    /// The machine's name.
    pub machine: String,
    /// 0: the tool's own number counts there.
    pub number: u32,
}

impl ToolUi {
    /// Read the numbers of the tool `name`. The machines are the ones of the
    /// document while it has more than one; a number that is stated for one of
    /// them always shows.
    pub(crate) fn read_numbers(&mut self, world: &World, name: &str) {
        let Some(e) = model::find_by_name(world, name) else { return };
        self.number = model::tool_number_of(world, &e).unwrap_or(0);
        let stated = tool_numbers_on::stated(world, &e);
        let machines = tool_numbers_on::machines(world);
        let many = machines.len() > 1;
        let on = |path: &str| stated.iter().find(|(p, _)| p == path).map(|(_, n)| *n);
        self.numbers_on = machines
            .into_iter()
            .filter(|(path, _)| many || on(path).is_some())
            .map(|(path, machine)| NumberOn { number: on(&path).unwrap_or(0), path, machine })
            .collect();
    }

    /// The commands that land the numbers on the machines that the draft
    /// changed for the tool `name`.
    pub(crate) fn number_on_changes(&self, world: &World, name: &str) -> Vec<CommandKind> {
        let Some(e) = model::find_by_name(world, name) else { return Vec::new() };
        let stated = tool_numbers_on::stated(world, &e);
        self.numbers_on
            .iter()
            .filter(|on| stated.iter().find(|(p, _)| *p == on.path).map_or(0, |(_, n)| *n) != on.number)
            .map(|on| CommandKind::SetToolNumberOn { name: name.to_owned(), machine: on.path.clone(), number: (on.number > 0).then_some(on.number) })
            .collect()
    }
}

impl State {
    pub(super) fn set_tool_number(&mut self, name: &str, number: Option<u32>) {
        match SetToolNumber::new(&self.world, name, number) {
            Ok(command) => {
                let n = command.number();
                self.execute_edit(command);
                *self.status = format!("tool {name} is now T{n}");
            }
            Err(err) => self.refuse(ErrorScope::Tool, format!("tool number not set: {err}")),
        }
    }

    pub(super) fn set_tool_number_on(&mut self, name: &str, machine: &str, number: Option<u32>) {
        match SetToolNumberOn::new(&self.world, name, machine, number) {
            Ok(command) => {
                self.execute_edit(command);
                let on = tool_numbers_on::machines(&self.world).into_iter().find(|(p, _)| p == machine).map_or_else(|| machine.to_owned(), |(_, label)| label);
                *self.status = match number {
                    Some(n) => format!("tool {name} is now T{n} on {on}"),
                    None => format!("tool {name} has its own number again on {on}"),
                };
            }
            Err(err) => self.refuse(ErrorScope::Tool, format!("tool number not set: {err}")),
        }
    }
}
