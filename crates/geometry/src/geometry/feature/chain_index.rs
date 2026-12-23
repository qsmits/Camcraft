//! Bulk lookup using the CamCraft pick resolver’s three units, in order.

use super::*;

/// The three pick units in resolver order. Index the first occurrence of
/// each id, including when a run coincides with a whole tangent chain.
#[derive(Debug)]
pub struct ChainIndex {
    pub chains: Vec<Chain>,
    pub runs: Vec<Chain>,
    segments: Vec<Option<ChainId>>,
    by_id: std::collections::HashMap<ChainId, Unit>,
}

#[derive(Debug)]
enum Unit {
    Chain(usize),
    Run(usize),
    Edge(u32),
}

impl ChainIndex {
    #[must_use]
    pub fn new(f: &Features, sides: Option<&[SourceSides]>) -> Self {
        let chains = chains_in(f, sides);
        let lattice = lattice_of(f);
        let mut runs = Vec::new();
        let mut by_id = std::collections::HashMap::with_capacity(f.edges.len());
        for (i, c) in chains.iter().enumerate() {
            by_id.entry(c.id).or_insert(Unit::Chain(i));
            split_into(f, &lattice, c, &mut runs);
        }
        for (i, c) in runs.iter().enumerate() {
            by_id.entry(c.id).or_insert(Unit::Run(i));
        }
        let mut segments = vec![None; f.edges.len()];
        for e in (0..f.edges.len()).filter_map(|i| u32::try_from(i).ok()) {
            if let Some(c) = run_with(f, &lattice, &[e]) {
                segments[e as usize] = Some(c.id);
                by_id.entry(c.id).or_insert(Unit::Edge(e));
            }
        }
        Self {
            chains,
            runs,
            by_id,
            segments,
        }
    }

    #[must_use]
    pub fn segment(&self, edge: u32) -> Option<ChainId> {
        self.segments.get(edge as usize).copied().flatten()
    }

    #[must_use]
    pub fn contains(&self, id: ChainId) -> bool {
        self.by_id.contains_key(&id)
    }

    #[must_use]
    pub fn get(&self, id: ChainId) -> Option<Chain> {
        match *self.by_id.get(&id)? {
            Unit::Chain(i) => self.chains.get(i).cloned(),
            Unit::Run(i) => self.runs.get(i).cloned(),
            Unit::Edge(e) => Some(Chain {
                edges: vec![e],
                closed: false,
                id,
            }),
        }
    }
}
