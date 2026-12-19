//! The stage trace of one operation (#7534): the read-only data that the
//! hidden "DEBUG Operation graph" pane draws. One node for each stage of the
//! path kernel (guides, order, load control, cuts, links, entry and exit)
//! and one for each input (heights, boundaries), with the wires of the data
//! flow. A node shows its input, its output and one refusal reason.
//!
//! The model only reads. A [`StageProvider`] says what a stage did; this
//! module never runs a stage, never changes a toolpath or a post, and never
//! reorders a result. A stage that no provider can read is
//! [`StageResult::NotAvailable`]; there is no "pass" value that this module
//! can make on its own.
//! Provenance: our own design, specced from issue #7534 (the node, port and
//! one-error-per-node idea is general graph-editor practice).

use flecs_ecs::prelude::*;

use super::OpType;
use crate::model;

/// What the pane can say about one node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StageResult {
    /// No provider read this stage (it did not run, or the pane cannot read
    /// the result). Never shown as a pass.
    NotAvailable,
    /// A provider read the stage, and it ran.
    Ran,
    /// A provider read the stage, and it refused for this reason.
    Refused(String),
}

impl StageResult {
    /// The one line a node shows for its result.
    #[must_use]
    pub fn line(&self) -> String {
        match self {
            Self::NotAvailable => "not available".to_owned(),
            Self::Ran => "ran".to_owned(),
            Self::Refused(why) if why.trim().is_empty() => "refused (no reason given)".to_owned(),
            Self::Refused(why) => format!("refused: {}", why.trim()),
        }
    }
}

/// An input node or a stage node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StageRole {
    Input,
    Stage,
}

/// What a provider reports for one node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageReading {
    pub input: String,
    pub output: String,
    pub result: StageResult,
}

/// One node of the graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageNode {
    pub name: &'static str,
    pub role: StageRole,
    pub input: String,
    pub output: String,
    pub result: StageResult,
}

/// The graph of one operation: the nodes in flow order and the wires
/// (`from`, `to`) as indices into `nodes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageTrace {
    pub operation: String,
    pub nodes: Vec<StageNode>,
    pub wires: Vec<(usize, usize)>,
}

/// The seam to the real stages. A provider answers for one node of one
/// operation by name; `None` is "not available". It must only read.
pub trait StageProvider {
    fn read(&self, world: &World, operation: &str, node: &str) -> Option<StageReading>;
}

/// The provider that reads nothing: each node is "not available". This is
/// what runs until a follow-up wires the kernel stages.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoStages;

impl StageProvider for NoStages {
    fn read(&self, _world: &World, _operation: &str, _node: &str) -> Option<StageReading> {
        None
    }
}

/// The nodes of the 2D Pocket graph, in flow order.
pub const POCKET_NODES: [(&str, StageRole); 8] = [
    ("Boundaries", StageRole::Input),
    ("Heights", StageRole::Input),
    ("Guides", StageRole::Stage),
    ("Order", StageRole::Stage),
    ("Load control", StageRole::Stage),
    ("Cuts", StageRole::Stage),
    ("Links", StageRole::Stage),
    ("Entry and exit", StageRole::Stage),
];

/// The wires of the 2D Pocket graph, as indices into [`POCKET_NODES`].
const POCKET_WIRES: [(usize, usize); 8] = [(0, 2), (2, 3), (3, 4), (4, 5), (1, 5), (5, 6), (6, 7), (1, 7)];

/// The graph of the named operation, or `None` when the name is no
/// operation or its kind has no graph yet (the first version has the 2D
/// Pocket only). Each node that the provider cannot read is "not available".
#[must_use]
pub fn stage_trace(world: &World, name: &str, provider: &dyn StageProvider) -> Option<StageTrace> {
    let entity = model::find_by_name(world, name)?;
    let op = model::operation_of(world, &entity)?;
    if op.params.kind() != OpType::Pocket {
        return None;
    }
    let nodes = POCKET_NODES
        .iter()
        .map(|&(node, role)| match provider.read(world, name, node) {
            Some(r) => StageNode { name: node, role, input: r.input, output: r.output, result: r.result },
            None => StageNode {
                name: node,
                role,
                input: String::new(),
                output: String::new(),
                result: StageResult::NotAvailable,
            },
        })
        .collect();
    Some(StageTrace { operation: name.to_owned(), nodes, wires: POCKET_WIRES.to_vec() })
}
