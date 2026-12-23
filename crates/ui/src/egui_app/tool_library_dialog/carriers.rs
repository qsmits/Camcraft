//! Flow v2 slice 34a: which machine carries which tool, for the check "Group
//! by machine" of the page "This document" (flow v2 design 4.6).
//! JOIN (flow slice 49): `camcraft_app::tool_machines::of(&World)` gives this
//! answer, in this shape. At the join [`of`] becomes that call, and the
//! reading of the setups here goes; the list reads nothing else about
//! machines. This file reads tool numbers nowhere
//! and changes none (slice 49b).
//! Provenance: our own view over the document's setups; no HSMWorks
//! material involved.

use camcraft_app::{machine, setup};

use crate::egui_app::tool_list_page::tools_of;
use crate::state::State;

/// One machine of the document, the setups that run on it and the tools that
/// their operations use.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Carrier {
    /// The machine as the document names it: two files can state one model.
    path: String,
    pub machine: String,
    pub setups: Vec<String>,
    pub tools: Vec<String>,
}

impl Carrier {
    /// The words of the group row: "Fehlmann Picomax 55 · Setup1, Setup2".
    #[must_use]
    pub fn label(&self) -> String {
        if self.setups.is_empty() { self.machine.clone() } else { format!("{} · {}", self.machine, self.setups.join(", ")) }
    }
}

/// The machines of the document in the order of its setups. A tool that two
/// machines use stands under both; a machine whose setups use no tool is left
/// out.
pub(crate) fn of(state: &State) -> Vec<Carrier> {
    let w = &state.world;
    let names = setup::names(w);
    let setups: Vec<Option<String>> = if names.is_empty() { vec![None] } else { names.into_iter().map(Some).collect() };
    let mut out: Vec<Carrier> = Vec::new();
    for s in setups {
        let used: Vec<String> = tools_of(state, s.as_deref()).into_iter().map(|(t, _)| t).collect();
        if used.is_empty() {
            continue;
        }
        let (path, m) = machine::of_setup(w, s.as_deref());
        let name = m.map_or_else(|| "no machine".to_owned(), |m| if m.model.trim().is_empty() { "Machine without a name".to_owned() } else { m.model });
        let at = out.iter().position(|c| c.path == path && c.machine == name).unwrap_or_else(|| {
            out.push(Carrier { path, machine: name, setups: Vec::new(), tools: Vec::new() });
            out.len() - 1
        });
        if let Some(c) = out.get_mut(at) {
            c.setups.extend(s);
            for t in used {
                if !c.tools.contains(&t) {
                    c.tools.push(t);
                }
            }
        }
    }
    out
}
