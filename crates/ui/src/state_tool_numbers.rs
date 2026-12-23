//! The controller numbers of a tool: its own one, and since D17 (flow v2 4.6)
//! one for a machine, because each control has its own tool table. The draft of
//! the tool editors holds both; Apply lands them as undoable commands.
//! Provenance: our own state glue over `SetToolNumber` and `SetToolNumberOn`.

use camcraft_app::commands::{ConfirmToolNumber, SetToolNumber, SetToolNumberOn};
use camcraft_app::world::World;
use camcraft_app::{model, tool_numbers_on};

use super::{ErrorScope, State, ToolUi};

/// The number of a tool on one machine, as an editor shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NumberOn {
    /// The mount path of the machine.
    pub path: String,
    /// The machine's name.
    pub machine: String,
    /// 0: the tool's own number counts there.
    pub number: u32,
    /// A setup is on this machine. Without one the number can only be cleared.
    pub used: bool,
}

impl ToolUi {
    /// Read the numbers of the tool `name`. The machines are the ones of the
    /// document while it has more than one; a number that is stated always
    /// shows, also on a machine that no setup uses now.
    pub(crate) fn read_numbers(&mut self, world: &World, name: &str) {
        let Some(e) = model::find_by_name(world, name) else { return };
        self.number = model::tool_number_of(world, &e).unwrap_or(0);
        let stated = tool_numbers_on::stated(world, &e);
        let machines = tool_numbers_on::machines(world);
        let many = machines.len() > 1;
        let on = |path: &str| stated.iter().find(|(p, _)| p == path).map(|(_, n)| *n);
        let unused = tool_numbers_on::unused(world, &e).into_iter().map(|(path, machine, number)| NumberOn { path, machine, number, used: false });
        self.numbers_on = machines
            .into_iter()
            .filter(|(path, _)| many || on(path).is_some())
            .map(|(path, machine)| NumberOn { number: on(&path).unwrap_or(0), path, machine, used: true })
            .chain(unused)
            .collect();
    }

    /// The numbers on machines that the draft changed for the tool `name`:
    /// the machine's path, and the number (`None`: the tool's own one).
    pub(crate) fn number_on_changes(&self, world: &World, name: &str) -> Vec<(String, Option<u32>)> {
        let Some(e) = model::find_by_name(world, name) else { return Vec::new() };
        let stated = tool_numbers_on::stated(world, &e);
        self.numbers_on
            .iter()
            .filter(|on| stated.iter().find(|(p, _)| *p == on.path).map_or(0, |(_, n)| *n) != on.number)
            .map(|on| (on.path.clone(), (on.number > 0).then_some(on.number)))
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

    /// The own number (`None`: it stays) and the ones on machines, in one step.
    pub(super) fn set_tool_numbers(&mut self, name: &str, own: Option<u32>, on: &[(String, Option<u32>)]) {
        match SetToolNumberOn::all(&self.world, name, own, on) {
            Ok(command) => {
                self.execute_edit(command);
                let machines = tool_numbers_on::machines(&self.world);
                let label = |path: &str| machines.iter().find(|(p, _)| p == path).map_or_else(|| path.to_owned(), |(_, l)| l.clone());
                let own = own.map(|n| format!("T{n}"));
                let there = on.iter().map(|(path, n)| match n {
                    Some(n) => format!("T{n} on {}", label(path)),
                    None => format!("its own number again on {}", label(path)),
                });
                *self.status = format!("tool {name}: {}", own.into_iter().chain(there).collect::<Vec<_>>().join(", "));
            }
            Err(err) => self.refuse(ErrorScope::Tool, format!("tool number not set: {err}")),
        }
    }

    /// The user read that the number changed with the machine of the setup.
    pub(crate) fn confirm_tool_number(&mut self, tool: &str, setup: &str) {
        match ConfirmToolNumber::new(&self.world, tool, setup) {
            Ok(command) => {
                self.execute_edit(command);
                *self.status = format!("the number of {tool} is confirmed");
            }
            Err(err) => self.refuse(ErrorScope::Tool, format!("not confirmed: {err}")),
        }
    }
}
