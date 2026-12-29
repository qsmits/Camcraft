//! #9632: one piece of metal has one material. A setup that takes over what an earlier setup leaves
//! behind works on the block of that setup. Where two setups of the piece state different materials,
//! one of them runs the speeds of the wrong metal, and the program cannot know which. So the post is
//! held and names them. Where a setup states no material and another one does, the tools of the first
//! do not take their numbers for that metal: that is a warning, and the post is the one of before.
//!
//! The word of a setup with no cut counts only as the reference: the one of the block, or the first
//! word of the piece where that one states none. Else nothing cuts in it, and nothing is wrong yet.
//!
//! This is a comparison at the moment of the reading ([`pieces`]). Nothing is stored, no command
//! and no number changes, and the answer is a pick of the user (`commands::piece_material`).
//!
//! The piece is the one that the pages name: from "What Setup1 leaves behind" back to the first
//! setup with "Its own stock". One walk over the setups and one over the operations read it.
//! Provenance: our own rule.

use flecs_ecs::prelude::*;

use crate::operation::OpType;
use crate::posting::GateWarning;
use crate::setup_stock::{self, StockSource};
use crate::stock_sim::{Cut, cut_of};
use crate::tools::WorkMaterial;
use crate::{model, setup, stock_material, stock_proposal};

/// The kind of the warning, as a client reads it.
pub const ONE_PIECE_NO_MATERIAL: &str = "one_piece_no_material";

/// What one setup of a piece says.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Said {
    pub setup: String,
    pub material: Option<WorkMaterial>,
    /// Its own stock has no word, so the document speaks for it.
    pub of_document: bool,
    /// The name of its own stock.
    pub stock: String,
    /// That stock, where there is one: its entity, shape and place, and whether it is a proposal.
    /// An answer to a piece that the user saw compares all of it.
    block: Option<(Entity, String)>,
    /// A setup that is not on the piece and that has the same stock (a file with one stock for two).
    shared_with: Option<String>,
    /// Its operations that take material away, in the order of the program.
    cuts: Vec<String>,
}

/// The setups that work on one block, in the order of the program: first the one that the block is of.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece(pub Vec<Said>);

/// Does the operation take material away? A laser, a torch, a wire and a jet do. A probe and the mark
/// of a center punch do not.
fn takes_away(world: &World, op: &crate::schema::Operation) -> bool {
    !op.suppressed && op.params.kind() != OpType::CenterPunch && cut_of(world, op) != Cut::Nothing
}

/// The pieces that hold the post ([`Piece::is_held`]), and those with a warning.
#[must_use]
pub fn pieces(world: &World) -> Vec<Piece> {
    let names = setup::names(world);
    let mut cuts: Vec<Vec<String>> = vec![Vec::new(); names.len()];
    for (name, e) in setup::operation_order(world) {
        let Some(op) = model::operation_of(world, &e) else {
            continue;
        };
        // An operation that names no setup is of the first one.
        let at = op
            .setup
            .as_ref()
            .map_or(Some(0), |s| names.iter().position(|n| n == s));
        if let Some(cuts) = at
            .and_then(|at| cuts.get_mut(at))
            .filter(|_| takes_away(world, &op))
        {
            cuts.push(name);
        }
    }
    let stocks: Vec<String> = names
        .iter()
        .map(|n| setup::stock_entity_name(world, Some(n)))
        .collect();
    // The setup that the block is of. Each step goes to an earlier setup, so there is no ring.
    let mut of: Vec<usize> = Vec::with_capacity(names.len());
    for (i, name) in names.iter().enumerate() {
        let before = i
            .checked_sub(1)
            .filter(|b| setup_stock::between(world, &names[*b], name) == StockSource::FromPrevious);
        of.push(before.map_or(i, |b| of[b]));
    }
    let said = |i: usize, cuts: Vec<String>| {
        let name = &names[i];
        let block = setup::stock_entity(world, Some(name)).map(|e| {
            let (shape, at) = (
                model::stock_def_of(world, &e),
                model::transform_of(world, &e),
            );
            (
                e,
                format!(
                    "{shape:?} {at:?} {} {}",
                    model::rev_of(world, &e),
                    stock_proposal::is_proposed(world, &e)
                ),
            )
        });
        Said {
            setup: name.clone(),
            material: stock_material::in_force(world, Some(name)),
            of_document: stock_material::of_setup(world, Some(name)).is_none(),
            stock: stocks[i].clone(),
            block,
            shared_with: (0..names.len())
                .find(|j| of[*j] != of[i] && stocks[*j] == stocks[i])
                .map(|j| names[j].clone()),
            cuts,
        }
    };
    let mut all: Vec<(usize, Piece)> = Vec::new();
    for (i, cuts) in cuts.into_iter().enumerate() {
        match all.iter_mut().find(|(root, _)| *root == of[i]) {
            Some((_, piece)) => piece.0.push(said(i, cuts)),
            None => all.push((i, Piece(vec![said(i, cuts)]))),
        }
    }
    // A setup without a stock leaves no block behind. So the metal is the one of the first setup of
    // the chain that has a stock, and the piece starts there.
    let from_the_block = |(_, Piece(said)): (usize, Piece)| {
        let first = said.iter().position(|s| s.block.is_some())?;
        Some(Piece(said.into_iter().skip(first).collect()))
    };
    all.into_iter()
        .filter_map(from_the_block)
        .filter(|p| p.is_held() || !p.silent().is_empty())
        .collect()
}

/// What the gate says of the pieces, read one time for a post.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reading(Vec<Piece>);

impl Reading {
    #[must_use]
    pub fn of(world: &World) -> Self {
        Self(pieces(world))
    }

    /// What holds the post: one line for each piece with two materials.
    #[must_use]
    pub fn problems(&self) -> Vec<String> {
        self.0
            .iter()
            .filter(|p| p.is_held())
            .map(Piece::problem)
            .collect()
    }

    /// One warning for each other piece, at the first operation of `ops` (or of all) that it is about.
    #[must_use]
    pub fn warnings(&self, ops: Option<&[String]>) -> Vec<GateWarning> {
        let warning = |piece: &Piece| {
            let op = piece
                .about()
                .into_iter()
                .find(|op| ops.is_none_or(|ops| ops.contains(op)))?
                .clone();
            Some(GateWarning {
                op,
                kind: ONE_PIECE_NO_MATERIAL,
                message: piece.problem(),
            })
        };
        self.0
            .iter()
            .filter(|p| !p.is_held())
            .filter_map(warning)
            .collect()
    }

    /// [`Self::warnings`] as lines.
    #[must_use]
    pub fn texts(&self, ops: Option<&[String]>) -> Vec<String> {
        self.warnings(ops)
            .into_iter()
            .map(|w| format!("{}: {}", w.op, w.message))
            .collect()
    }
}

/// "Setup1", "Setup1 and Setup2", "Setup1, Setup2 and Setup3".
#[must_use]
pub fn list(said: &[&Said]) -> String {
    let names: Vec<&str> = said.iter().map(|s| s.setup.as_str()).collect();
    match names.as_slice() {
        [] => String::new(),
        [one] => (*one).to_owned(),
        [most @ .., last] => format!("{} and {last}", most.join(", ")),
    }
}

/// The verb for one setup or for several.
fn verb<'a>(said: &[&Said], one: &'a str, more: &'a str) -> &'a str {
    if said.len() == 1 { one } else { more }
}

/// The setup that the others are compared with: the one of the block if it states a material, else
/// the first one that does. With a cut or without.
fn reference(said: &[Said]) -> Option<&Said> {
    said.iter().find(|s| s.material.is_some())
}

/// The setups that cut in another material than the reference. Where two setups with a cut state
/// different materials, one of them is here.
fn differing(said: &[Said]) -> Vec<&Said> {
    let first = reference(said).and_then(|s| s.material);
    said.iter()
        .filter(|s| !s.cuts.is_empty() && s.material.is_some() && s.material != first)
        .collect()
}

impl Piece {
    /// The setups that cut the piece in another material than its reference.
    #[must_use]
    pub fn differing(&self) -> Vec<&Said> {
        differing(&self.0)
    }

    /// The name of the setup that they are compared with.
    #[must_use]
    pub fn reference(&self) -> &str {
        reference(&self.0).map_or("", |s| &s.setup)
    }

    /// Two materials are stated for it, and the post is held.
    #[must_use]
    pub fn is_held(&self) -> bool {
        !self.differing().is_empty()
    }

    /// The setups that state no material where another one does: each one with a cut, and the one of
    /// the block also without, when a setup cuts it in a stated material.
    #[must_use]
    pub fn silent(&self) -> Vec<&Said> {
        if reference(&self.0).is_none() {
            return Vec::new();
        }
        let stated_cut = self
            .0
            .iter()
            .any(|s| s.material.is_some() && !s.cuts.is_empty());
        self.0
            .iter()
            .enumerate()
            .filter(|(i, s)| {
                s.material.is_none() && (!s.cuts.is_empty() || (*i == 0 && stated_cut))
            })
            .map(|(_, s)| s)
            .collect()
    }

    /// The operations that the warning is about: the cuts of the silent setups, or the cuts in what a
    /// silent setup leaves behind that has none.
    fn about(&self) -> Vec<&String> {
        let silent: Vec<&String> = self.silent().into_iter().flat_map(|s| &s.cuts).collect();
        if silent.is_empty() {
            self.0.iter().flat_map(|s| &s.cuts).collect()
        } else {
            silent
        }
    }

    /// The materials that an answer can give, the one of the reference first. For a warning that one alone.
    #[must_use]
    pub fn materials(&self) -> Vec<WorkMaterial> {
        let mut out = Vec::new();
        for m in self.0.iter().filter_map(|s| s.material) {
            if !out.contains(&m) {
                out.push(m);
            }
        }
        if !self.is_held() {
            out.truncate(1);
        }
        out
    }

    /// "Setup1 says Mild steel, Setup2 and Setup3 say Brass (document)"
    fn says(&self) -> String {
        let mut groups: Vec<(WorkMaterial, bool, Vec<&Said>)> = Vec::new();
        for said in &self.0 {
            let Some(m) = said.material else { continue };
            match groups
                .iter_mut()
                .find(|(n, of_document, _)| (*n, *of_document) == (m, said.of_document))
            {
                Some((.., all)) => all.push(said),
                None => groups.push((m, said.of_document, vec![said])),
            }
        }
        let words = groups.iter().map(|(m, of_document, all)| {
            format!(
                "{} {} {}{}",
                list(all),
                verb(all, "says", "say"),
                m.label(),
                if *of_document { " (document)" } else { "" }
            )
        });
        words.collect::<Vec<_>>().join(", ")
    }

    /// "One piece, two materials: Setup1 says Mild steel, Setup2 says Brass", or
    /// "Setup2 states no material. Setup1 says Mild steel for the same piece"
    #[must_use]
    pub fn title(&self) -> String {
        if !self.is_held() {
            let silent = self.silent();
            return format!(
                "{} {} no material. {} for the same piece",
                list(&silent),
                verb(&silent, "states", "state"),
                self.says()
            );
        }
        let many = match self.materials().len() {
            2 => "two".to_owned(),
            3 => "three".to_owned(),
            n => n.to_string(),
        };
        format!("One piece, {many} materials: {}", self.says())
    }

    /// "Setup2 cuts what Setup1 leaves behind", or
    /// "its tools do not take their numbers for Mild steel"
    #[must_use]
    pub fn facts(&self) -> String {
        if self.is_held() {
            let cut = self.differing();
            return format!(
                "{} {} what {} leaves behind",
                list(&cut),
                verb(&cut, "cuts", "cut"),
                self.reference()
            );
        }
        let silent = self.silent();
        if silent.iter().all(|s| s.cuts.is_empty()) {
            return "nothing cuts there yet".to_owned();
        }
        let m = reference(&self.0)
            .and_then(|s| s.material)
            .map_or("", |m| m.label());
        format!(
            "{} tools do not take their numbers for {m}",
            verb(&silent, "its", "their")
        )
    }

    /// What the page of `setup` says: which other material the piece has, and that the post waits.
    #[must_use]
    pub fn note(&self, setup: &str) -> Option<String> {
        let its = self.0.iter().find(|s| s.setup == setup)?;
        let counts = |s: &Said| !s.cuts.is_empty() || s.setup == self.reference();
        if !self.is_held() || its.material.is_none() || !counts(its) {
            return None;
        }
        // Two setups are compared where both cut, or where one of them is the reference.
        let others: Vec<&Said> = self
            .0
            .iter()
            .filter(|s| s.material.is_some() && s.material != its.material && counts(s))
            .collect();
        let says: Vec<String> = others
            .iter()
            .filter_map(|s| Some(format!("{} says {}", s.setup, s.material?.label())))
            .collect();
        let agree = verb(&others, "the two", "they");
        (!says.is_empty()).then(|| {
            format!(
                "{} for the same piece. The post waits until {agree} agree.",
                says.join(", ")
            )
        })
    }

    /// The setups whose stock must get `material`: each one that says another one, also with no cut,
    /// so that no old word stays behind; and for a warning those that say none.
    #[must_use]
    pub fn to_change(&self, material: WorkMaterial) -> Vec<&Said> {
        let silent = if self.is_held() {
            Vec::new()
        } else {
            self.silent()
        };
        self.0
            .iter()
            .filter(|s| s.material.is_some_and(|m| m != material) || silent.contains(s))
            .collect()
    }

    /// Why no answer can give `material` to the piece: a setup with no stock has no place for it, and
    /// a stock that a setup beside the piece has too would change that one. `None`: one can.
    #[must_use]
    pub fn why_not(&self, material: WorkMaterial) -> Option<String> {
        let change = self.to_change(material);
        let bare: Vec<&Said> = change
            .iter()
            .copied()
            .filter(|s| s.block.is_none())
            .collect();
        if !bare.is_empty() {
            return Some(format!(
                "{} {} no stock of its own to state {} on",
                list(&bare),
                verb(&bare, "has", "have"),
                material.label()
            ));
        }
        let (setup, other) = change
            .into_iter()
            .find_map(|s| Some((&s.setup, s.shared_with.as_ref()?)))?;
        Some(format!(
            "the stock of {setup} is the one of {other} too, which works on another piece"
        ))
    }

    /// The first setup that needs a stock of its own before an answer can give it a material.
    #[must_use]
    pub fn without_stock(&self) -> Option<&str> {
        let change = self.materials().into_iter().flat_map(|m| self.to_change(m));
        change
            .into_iter()
            .find(|s| s.block.is_none())
            .map(|s| s.setup.as_str())
    }

    /// The first setup that this is about and that can start from its own stock, as another piece.
    /// Not where one of the two pieces would still have two materials.
    #[must_use]
    pub fn with_own_stock(&self) -> Option<&str> {
        let about = if self.is_held() {
            self.differing()
        } else {
            self.silent()
        };
        let can = |s: &&Said| {
            let at = self.0.iter().position(|t| t == *s).filter(|at| *at > 0);
            s.block.is_some()
                && at.is_some_and(|at| {
                    differing(&self.0[..at]).is_empty() && differing(&self.0[at..]).is_empty()
                })
        };
        about.into_iter().find(can).map(|s| s.setup.as_str())
    }

    /// How to give `material` to the piece, in words.
    #[must_use]
    pub fn way(&self, material: WorkMaterial) -> String {
        let (m, change) = (material.label(), self.to_change(material));
        match (
            self.why_not(material),
            change.iter().find(|s| s.block.is_none()),
        ) {
            (None, _) => format!("state {m} on the stock of {}", list(&change)),
            (Some(_), Some(bare)) => format!("give {} a stock and state {m} there", bare.setup),
            (Some(why), None) => format!("give {m} by hand ({why})"),
        }
    }

    /// The line of the gate or of the warning, with each way out.
    #[must_use]
    pub fn problem(&self) -> String {
        let mut ways: Vec<String> = self.materials().iter().map(|m| self.way(*m)).collect();
        if let Some(name) = self.with_own_stock() {
            ways.push(format!(
                "let {name} start from its own stock if it is another piece"
            ));
        }
        let (title, ways) = (self.title(), ways.join(", or "));
        if self.is_held() {
            format!(
                "{}, and {} - {ways}",
                title.replacen("One", "one", 1),
                self.facts()
            )
        } else {
            format!("{title}: {} - {ways}", self.facts())
        }
    }
}
