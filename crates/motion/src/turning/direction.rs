//! Which way a nose ride cuts along the bar (#8351): toward the chuck or
//! toward the free end, as the tool's lathe orientation says, and what the
//! ride needs of the insert beyond its radial contact.
//!
//! An insert cuts with the side of its nose that its tip points to
//! (`camcraft_tools::orientation`, `covers`). A ride needs the nose contact
//! it leads with: -Z toward the chuck, +Z toward the free end. A corner
//! tip has one of the two, so it has one way; a tip that points straight at
//! the wall (6 outside, 8 inside) has both and takes the lathe's usual way,
//! toward the chuck. Code 9 names the nose centre and no insert, so no way
//! can be read from it: it is refused by name.
//!
//! A wall that falls away behind the edge - an outside radius that gets
//! smaller along the cut, a bore that gets wider - needs the OTHER contact
//! too. Only a tip with both can follow it; for each other tip the trailing
//! flank would cut, and the ride is refused.
//!
//! Provenance: LinuxCNC Lathe User Information (tool orientation, public
//! docs) and machine-tool handbook practice (a right-hand tool turns toward
//! the headstock). Our own reading; no vendor material consulted.

use camcraft_tools::orientation::{self, Contact};

/// The way a ride cuts along the spindle axis.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Way {
    /// From the free end toward the chuck (-Z). `both`: the tip also has
    /// the +Z contact, so it can follow a wall that falls away.
    Chuck { both: bool },
    /// From the chuck end toward the free end (+Z); `both` the same.
    FreeEnd { both: bool },
}

/// The contact an outside ride or a bore holds its wall with.
#[must_use]
pub fn wall_contact(inside: bool) -> Contact {
    if inside { Contact::PlusX } else { Contact::MinusX }
}

impl Way {
    /// The way a tool of orientation `q` cuts, outside or `inside` a hole;
    /// a refusal by name for a code that states none.
    pub fn of(q: u8, inside: bool) -> Result<Way, String> {
        let has = |c| orientation::covers(q, c);
        if q == orientation::CENTRE {
            return Err(format!(
                "orientation {q} names the nose centre and does not say which way the insert cuts - set the orientation to match how the tool is mounted (1 to 8)"
            ));
        }
        if !has(wall_contact(inside)) || !(has(Contact::MinusZ) || has(Contact::PlusZ)) {
            return Err(format!(
                "a tool of orientation {q} cannot cut {} along the spindle, which calls for orientation {:?}",
                if inside { "a bore" } else { "an outside diameter" },
                orientation::fitting(&[wall_contact(inside)])
            ));
        }
        Ok(if has(Contact::MinusZ) { Way::Chuck { both: has(Contact::PlusZ) } } else { Way::FreeEnd { both: false } })
    }

    /// The contact the ride leads with.
    #[must_use]
    pub fn leads(self) -> Contact {
        match self {
            Way::Chuck { .. } => Contact::MinusZ,
            Way::FreeEnd { .. } => Contact::PlusZ,
        }
    }

    /// The other end's contact, which a falling wall needs.
    #[must_use]
    pub fn trails(self) -> Contact {
        match self {
            Way::Chuck { .. } => Contact::PlusZ,
            Way::FreeEnd { .. } => Contact::MinusZ,
        }
    }
}

/// How far the wall falls away from the nose along a ride's radii, taken in
/// cutting order (mm): the most a radius drops below one before it, or
/// `inside` a hole the most it grows above one before it.
#[must_use]
pub fn fall(radii: impl IntoIterator<Item = f64>, inside: bool) -> f64 {
    let sign = if inside { -1.0 } else { 1.0 };
    let (mut high, mut worst) = (f64::NEG_INFINITY, 0.0f64);
    for r in radii {
        high = high.max(sign * r);
        worst = worst.max(high - sign * r);
    }
    worst
}

/// The fall a ride may have before it needs the other contact, for an
/// operation of tolerance `tol`: the facets of a straight wall and the
/// chords of the ride each stand within the tolerance.
#[must_use]
pub fn fall_allowed(tol: f64) -> f64 {
    2.0 * tol
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_orientation_has_the_way_its_tip_points() {
        let chuck = |both| Ok(Way::Chuck { both });
        for (q, outside, inside) in [
            (1, Some(Ok(Way::FreeEnd { both: false })), None),
            (2, Some(chuck(false)), None),
            (3, None, Some(chuck(false))),
            (4, None, Some(Ok(Way::FreeEnd { both: false }))),
            (5, Some(Ok(Way::FreeEnd { both: false })), Some(Ok(Way::FreeEnd { both: false }))),
            (6, Some(chuck(true)), None),
            (7, Some(chuck(false)), Some(chuck(false))),
            (8, None, Some(chuck(true))),
            (9, None, None),
        ] {
            for (want, inside) in [(outside, false), (inside, true)] {
                match want {
                    Some(w) => assert_eq!(Way::of(q, inside), w, "orientation {q}, inside {inside}"),
                    None => assert!(Way::of(q, inside).is_err_and(|e| e.contains(&format!("orientation {q}"))), "orientation {q}, inside {inside}"),
                }
            }
        }
    }

    #[test]
    fn a_fall_is_read_in_cutting_order() {
        assert_eq!(fall([5.0, 5.0, 8.0], false), 0.0, "a shoulder that rises");
        assert_eq!(fall([8.0, 5.0, 6.0], false), 3.0, "a neck behind a shoulder");
        assert_eq!(fall([8.0, 5.0], true), 0.0, "a bore that steps down");
        assert_eq!(fall([5.0, 8.0], true), 3.0, "a bore that opens out");
    }
}
