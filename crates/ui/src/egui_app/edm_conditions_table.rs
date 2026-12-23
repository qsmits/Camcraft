//! The EDM conditions of a wire machine as one read-only table in the Tools
//! group of the Setup home (flow slice 51a, flow v2 3.3): Condition · Role ·
//! Gap · Offset, read from the machine file's `edm.conditions`. The offset
//! is the kerf offset that a cut with the condition rides: the wire radius
//! plus the condition's spark gap, the radius from the condition's own wire
//! when it states one, else from the setup's wire. A condition that states
//! no gap reads "not stated": no number is made up for it. The rows are the
//! pure `rows()`; `draw` puts them on the kit table (`kit_rows`). Nothing
//! here edits the machine: its conditions are edited in the Machines window.
//!
//! Provenance: our own page design over the machine file's condition table
//! (#531) and its offset law (wire radius + gap); no vendor material.

use egui::Ui;

use camcraft_app::machine::Condition;
use camcraft_app::units::{self, Unit};

use super::kit_rows::{self, Row, Section, Spec};

/// The heads of the table.
pub(crate) const HEADS: [&str; 4] = ["Condition", "Role", "Gap", "Offset"];
/// What a cell says of a value that the machine file does not state.
pub(crate) const NOT_STATED: &str = "not stated";
/// What an offset cell says when neither the condition nor the setup names a wire.
pub(crate) const NO_WIRE: &str = "no wire";
/// The line under the table: where the rows come from and what the offset is.
pub(crate) const SOURCE: &str = "From the machine file \u{b7} offset = wire radius + gap";
/// What the table says when the machine file states no condition.
pub(crate) const NONE: &str = "The machine file states no EDM condition: a Wire Contour refuses until it does.";

/// One row of the table, as it reads.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CondRow {
    pub id: String,
    pub role: String,
    pub gap: String,
    pub offset: String,
}

/// The kerf offset of a cut with `c`, mm: the wire radius plus the gap.
/// The wire is the condition's own when it states one, else `wire` (the
/// setup's). `None` when the gap or the wire is not stated, or not a
/// positive number.
pub(crate) fn offset(c: &Condition, wire: Option<f64>) -> Option<f64> {
    let positive = |v: &f64| v.is_finite() && *v > 0.0;
    let gap = c.gap.filter(positive)?;
    let d = c.wire_diameter.filter(positive).or(wire.filter(positive))?;
    Some(d * 0.5 + gap)
}

/// The role as a word with a capital ("Rough"); an empty role is not stated.
fn role_word(role: &str) -> String {
    let mut chars = role.chars();
    match chars.next() {
        None => NOT_STATED.to_owned(),
        Some(first) => first.to_uppercase().chain(chars).collect(),
    }
}

/// The rows of `conditions` in the file's order, lengths in `u`. `wire` is
/// the setup's wire diameter, mm, when it has one.
pub(crate) fn rows(conditions: &[Condition], wire: Option<f64>, u: Unit) -> Vec<CondRow> {
    let len = |v: f64| units::len(v, u, 3);
    conditions
        .iter()
        .map(|c| CondRow {
            id: c.id.clone(),
            role: role_word(&c.role),
            gap: c.gap.filter(|g| g.is_finite()).map_or_else(|| NOT_STATED.to_owned(), len),
            offset: match (c.gap.filter(|g| g.is_finite()), offset(c, wire)) {
                (None, _) => NOT_STATED.to_owned(),
                (Some(_), Some(o)) => len(o),
                (Some(_), None) => NO_WIRE.to_owned(),
            },
        })
        .collect()
}

/// Draw `rows` on the kit table. A row is read-only: a pick does nothing.
pub(crate) fn draw(ui: &mut Ui, rows: &[CondRow]) {
    let shown: Vec<Row> = rows
        .iter()
        .map(|r| Row { id: r.id.clone(), cells: vec![r.id.clone(), r.role.clone(), r.gap.clone(), r.offset.clone()] })
        .collect();
    let spec = Spec { id: "edm-conditions", heads: &HEADS, selected: None, hint: "A condition of the machine file", empty: NONE };
    let _ = kit_rows::rows(ui, &spec, &[Section::plain(shown)]);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cond(id: &str, gap: Option<f64>, wire: Option<f64>, role: &str) -> Condition {
        Condition { id: id.into(), gap, wire_diameter: wire, role: role.into(), ..Condition::default() }
    }

    /// Flow slice 51a: the offset is the wire radius plus the gap,
    /// 0.165 = 0.125 + 0.040, from the condition's own wire first.
    #[test]
    fn the_offset_is_wire_radius_plus_gap_own_wire_first() {
        let table = [cond("C001", Some(0.04), Some(0.25), "rough"), cond("C002", Some(0.02), None, "skim"), cond("C903", Some(0.01), Some(0.2), "finish")];
        let rows = rows(&table, Some(0.3), Unit::Millimeters);
        let got: Vec<[&str; 4]> = rows.iter().map(|r| [r.id.as_str(), r.role.as_str(), r.gap.as_str(), r.offset.as_str()]).collect();
        assert_eq!(
            got,
            [["C001", "Rough", "0.040", "0.165"], ["C002", "Skim", "0.020", "0.170"], ["C903", "Finish", "0.010", "0.110"]],
            "the condition's own wire wins; the setup's wire stands in where it states none"
        );
        assert!(offset(&table[0], None).is_some_and(|o| (o - 0.165).abs() < 1e-12));
    }

    /// A condition without a gap reads "not stated", and so does its
    /// offset: no number is made up. No wire at all reads "no wire".
    #[test]
    fn a_condition_without_gap_reads_not_stated() {
        let table = [cond("C110", None, Some(0.25), ""), cond("C120", Some(0.03), None, "rough")];
        let rows = rows(&table, None, Unit::Millimeters);
        assert_eq!((rows[0].gap.as_str(), rows[0].offset.as_str(), rows[0].role.as_str()), (NOT_STATED, NOT_STATED, NOT_STATED));
        assert_eq!((rows[1].gap.as_str(), rows[1].offset.as_str()), ("0.030", NO_WIRE));
        assert_eq!(offset(&table[0], Some(0.25)), None, "no gap, no offset");
    }

    /// The table reads in the document's unit.
    #[test]
    fn the_condition_rows_follow_the_unit() {
        let rows = rows(&[cond("C001", Some(0.0254), Some(0.254), "rough")], None, Unit::Inches);
        assert_eq!((rows[0].gap.as_str(), rows[0].offset.as_str()), ("0.00100", "0.00600"));
    }
}
