//! Which posts must be held, worked out from the text of the project file and not from the app: one
//! pass over the setups in their order, then the rule of the piece, word for word.
//! Provenance: our own tests.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::Value;

use super::doc::Doc;

struct Setup {
    name: String,
    /// Its own word, else the one of the document.
    says: Option<String>,
    has_stock: bool,
    /// It takes over what the setup before it leaves behind.
    takes: bool,
    cuts: bool,
}

fn setups(file: &Value) -> Vec<Setup> {
    let entities = file["entities"].as_array().expect("entities");
    let named = |name: &Value| entities.iter().find(|e| e["name"] == *name);
    let mut order: Vec<&Value> = entities.iter().filter(|e| e["setup"].is_object()).collect();
    order.sort_by_key(|e| e["setup"]["order"].as_u64().expect("an order"));
    let mut rows = Vec::new();
    for (i, e) in order.iter().enumerate() {
        let (setup, stock) = (&e["setup"], named(&e["setup"]["stock"]));
        // Nobody picked a source: a setup that is linked to the one before, or that holds the part in
        // another way, takes over.
        let takes = i > 0
            && match setup["stock_source"].as_str() {
                Some(word) => word == "from_previous",
                None => {
                    setup["relative_to"] == order[i - 1]["name"]
                        || setup["part_alignment"] != order[i - 1]["setup"]["part_alignment"]
                }
            };
        let word = stock
            .map(|s| &s["stock_material"])
            .filter(|m| m.is_string())
            .unwrap_or(&file["material"]);
        rows.push(Setup {
            name: e["name"].as_str().expect("a name").to_owned(),
            says: word.as_str().map(str::to_owned),
            has_stock: stock.is_some(),
            takes,
            cuts: false,
        });
    }
    for e in entities
        .iter()
        .filter(|e| e["operation"].is_object() && e["operation"]["suppressed"] != Value::Bool(true))
    {
        // The Face, the laser and the others of these tests all cut; a probe and a center punch do not.
        let probe = named(&e["operation"]["tool"]).is_some_and(|t| t["tool"]["kind"] == "probe");
        let of = e["operation"]["setup"]
            .as_str()
            .map_or(Some(0), |s| rows.iter().position(|r| r.name == s));
        if let Some(row) = of
            .and_then(|i| rows.get_mut(i))
            .filter(|_| !probe && e["operation"]["params"]["center_punch"].is_null())
        {
            row.cuts = true;
        }
    }
    rows
}

/// Each setup that cuts a piece in another material than its reference, with that one.
pub fn pairs(d: &Doc) -> BTreeSet<(String, String)> {
    law(d).0
}

/// The pairs, and each setup that states no material on a piece without a pair where another one does.
pub fn law(d: &Doc) -> (BTreeSet<(String, String)>, BTreeSet<String>) {
    let rows = setups(&serde_json::from_str(&d.text()).expect("json"));
    let mut pieces: BTreeMap<usize, Vec<&Setup>> = BTreeMap::new();
    let mut metal = 0;
    for (i, row) in rows.iter().enumerate() {
        // A setup with its own stock brings another piece.
        metal = if row.takes { metal } else { i };
        pieces.entry(metal).or_default().push(row);
    }
    let (mut pairs, mut silent) = (BTreeSet::new(), BTreeSet::new());
    for piece in pieces.into_values() {
        // The metal is the one of the first setup that has a stock.
        let piece: Vec<&Setup> = piece.into_iter().skip_while(|s| !s.has_stock).collect();
        let Some(root) = piece.first() else { continue };
        let Some(reference) = piece.iter().find(|s| s.says.is_some()) else {
            continue;
        };
        let cuts: Vec<&&Setup> = piece
            .iter()
            .filter(|s| s.cuts && s.says.is_some())
            .collect();
        // "S with a cut is held if its stated material differs from the reference of the piece, or
        // from the stated material of another setup of the piece that has a cut."
        let held = cuts
            .iter()
            .any(|s| s.says != reference.says || cuts.iter().any(|t| t.says != s.says));
        let of_piece: BTreeSet<_> = cuts
            .iter()
            .filter(|s| s.says != reference.says)
            .map(|s| (s.name.clone(), reference.name.clone()))
            .collect();
        assert_eq!(held, !of_piece.is_empty());
        if !held {
            silent.extend(
                piece
                    .iter()
                    .filter(|s| {
                        s.says.is_none() && (s.cuts || (s.name == root.name && !cuts.is_empty()))
                    })
                    .map(|s| s.name.clone()),
            );
        }
        pairs.extend(of_piece);
    }
    (pairs, silent)
}
