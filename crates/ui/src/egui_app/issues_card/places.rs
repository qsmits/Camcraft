//! Where a finding is: the holes of a hole operation by the numbers of its
//! list, the modeled thread that stands in them, and for each other operation
//! the place of the move that "Show move" shows. It reads the path, the hole
//! list and the thread record that exist; it measures nothing, and it changes
//! no finding.
//! Provenance: our own shop words; no HSMWorks material involved.

use std::sync::Arc;

use camcraft_app::cl::Move;
use camcraft_app::drilling::Hole;
use camcraft_app::operation::{OpParams, SrcRef};
use camcraft_app::schema::{GenStamp, Operation};
use camcraft_app::thread_holes::{self, Named, ThreadAt};
use camcraft_app::units::{self, Unit};
use camcraft_app::world::{Entity, World};
use camcraft_app::{model, modeled_threads};

use super::causes::Group;

/// The contacts of the cutting edge: the ones that a modeled thread explains.
const EDGE: [&str; 2] = ["gouge", "rapid part"];
/// The contacts of the tool: their sentence takes the holes.
const CONTACT: [&str; 6] = ["gouge", "rapid ", "shank ", "enclosure ", "sweep ", "holder "];
/// The most holes that a line names one by one.
const NAMED: usize = 6;

/// What the places are read from: the inputs of the path, and the thread
/// record of the model.
pub(super) type Key = (Option<GenStamp>, Option<(u64, usize, usize)>);

pub(super) fn key(w: &World, e: &Entity) -> Key {
    let Some(op) = model::operation_of(w, e) else { return Key::default() };
    let record = part(w, &op).and_then(|m| modeled_threads::raw(w, &m)).map(|r| (r.rev, r.len, Arc::as_ptr(&r.record) as usize));
    (op.stamp, record)
}

/// The axial holes that the operation cuts, by its list; none for another kind.
fn holes(params: &OpParams) -> &[Hole] {
    match params {
        OpParams::Drill { holes, .. } | OpParams::Bore { holes, .. } | OpParams::Thread { holes, external: false, .. } => holes,
        _ => &[],
    }
}

/// The model that the operation cuts whole.
fn part(w: &World, op: &Operation) -> Option<Entity> {
    let SrcRef::Entity(name) = &op.src else { return None };
    model::find_by_name(w, name)
}

/// The one hole that the whole move stands in; `None` for a move between
/// holes, and where two holes of the list share the place.
fn hole_of(holes: &[Hole], m: &Move) -> Option<usize> {
    let inside = |h: &Hole, x: f64, y: f64| (x - h.xy.x).hypot(y - h.xy.y) <= h.radius;
    let mut at = holes.iter().enumerate().filter(|(_, h)| inside(h, m.from.x, m.from.y) && inside(h, m.to.x, m.to.y));
    let (i, _) = at.next()?;
    at.next().is_none().then_some(i)
}

/// "hole 3", "holes 3 and 4", "holes 1, 2, 3, 4, 5 and 7 more".
fn list(at: &[usize]) -> String {
    let mut words: Vec<String> = at.iter().map(|i| (i + 1).to_string()).collect();
    if words.len() > NAMED {
        let more = words.split_off(NAMED - 1).len();
        words.push(format!("{more} more"));
    }
    match words.pop() {
        Some(last) if words.is_empty() => format!("hole {last}"),
        Some(last) => format!("holes {} and {last}", words.join(", ")),
        None => String::new(),
    }
}

/// The labels of the modeled threads in the holes `at`, when each of them
/// holds one by a complete scan of the part as it stands. `None` where that is
/// not certain for each hole.
fn threads(w: &World, op: &Operation, holes: &[Hole], at: &[usize]) -> Option<String> {
    let Named::Checked { threads } = thread_holes::named(w, &part(w, op)?, op.setup.as_deref()) else { return None };
    let mut labels: Vec<String> = Vec::new();
    for hole in at.iter().map(|&i| holes.get(i)) {
        let ids = thread_holes::held_by(&threads, hole?);
        let held: Vec<&ThreadAt> = threads.iter().filter(|t| ids.contains(&t.id)).collect();
        if held.is_empty() {
            return None;
        }
        for t in held {
            if !labels.contains(&t.label) {
                labels.push(t.label.clone());
            }
        }
    }
    (!labels.is_empty()).then(|| labels.join(" and "))
}

/// The `groups` of the operation `e`, each with where it is.
pub(super) fn named(w: &World, e: &Entity, unit: Unit, mut groups: Vec<Group>) -> Vec<Group> {
    let Some(op) = model::operation_of(w, e) else { return groups };
    let holes = holes(&op.params);
    let _ = model::with_toolpath(w, e, |tp| {
        for g in groups.iter_mut().filter(|g| g.on_moves().is_some()) {
            let moves: Vec<&Move> = g.at.iter().filter_map(|&i| tp.path.moves.get(i)).collect();
            let found: Option<Vec<usize>> = moves.iter().map(|m| hole_of(holes, m)).collect();
            let mut at = found.filter(|v| !v.is_empty() && moves.len() == g.at.len()).unwrap_or_default();
            at.sort_unstable();
            at.dedup();
            if at.is_empty() {
                let Some(m) = tp.path.moves.get(g.first) else { continue };
                let [x, y, z] = [m.to.x, m.to.y, m.to.z].map(|v| units::len(v, unit, 3));
                g.more = format!("{} X {x} Y {y} Z {z}", if g.count == 1 { "at" } else { "one at" });
                continue;
            }
            if CONTACT.iter().any(|k| g.kind.starts_with(k)) {
                g.sentence = format!("{} in {}", g.sentence, list(&at));
            } else {
                g.more = list(&at);
            }
            if let Some(thread) = EDGE.contains(&g.kind).then(|| threads(w, &op, holes, &at)).flatten() {
                let (what, them) = if at.len() == 1 { ("it is", "it") } else { ("they are", "them") };
                let out = match op.params {
                    OpParams::Thread { .. } => format!("take {them} out of this operation"),
                    _ => format!("take {them} out of this {}, or use Thread for {them}", op.params.kind().info().label),
                };
                g.more = format!("{what} modeled as {thread}: {out}");
                (g.remedy, g.field) = (g.more.clone().into(), None);
            }
        }
    });
    groups
}

#[cfg(test)]
mod tests {
    use super::list;

    #[test]
    fn the_holes_are_named_by_their_numbers_in_the_list() {
        assert_eq!(list(&[2]), "hole 3");
        assert_eq!(list(&[2, 3]), "holes 3 and 4");
        assert_eq!(list(&[0, 1, 2, 3, 4, 5]), "holes 1, 2, 3, 4, 5 and 6");
        assert_eq!(list(&(0..12).collect::<Vec<_>>()), "holes 1, 2, 3, 4, 5 and 7 more");
    }
}
