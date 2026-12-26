//! The door to the copies of a pattern folder (#9212).
//!
//! All that a folder changes for its member goes through [`Placing::of`]. While the door is closed it knows no folder, so each
//! reading of the program ahead is the one of an operation in no folder: its list, its grid, its holes, and no cut of a folder with
//! copy 1 off (#9101). A member is made that way first, and a refusal there stands. Then it is made with its copies, which can
//! refuse too. So a folder never ends a refusal, whatever is wrong in the reading of the copies.
//!
//! Provenance: our own design notes.

use std::cell::Cell;

use flecs_ecs::prelude::World;

use super::across::{Chain, chain_of};
use super::copies::{Credited, Placing, credited, declares};

thread_local! {
    static CLOSED: Cell<bool> = const { Cell::new(false) };
}

pub(super) fn closed() -> bool {
    CLOSED.get()
}

/// `read` with the door closed: each operation is in no folder.
pub(crate) fn as_alone<T>(read: impl FnOnce() -> T) -> T {
    struct Before(bool);
    impl Drop for Before {
        fn drop(&mut self) {
            CLOSED.set(self.0);
        }
    }
    let _before = Before(CLOSED.replace(true));
    read()
}

/// Is the program ahead of `name` the same data with the door open and closed? Then one reading gives the two answers. What cannot be
/// compared is not the same.
pub(crate) fn same_as_alone(world: &World, name: &str, setup: Option<&str>) -> bool {
    if Placing::of(world, name).is_none() {
        return true;
    }
    let Ok(Credited::Whole(open)) = credited(world, name, setup, false) else { return false };
    let Ok(shut) = as_alone(|| chain_of(world, name, setup, false)) else { return false };
    declares(world, &open).is_none() && same(&open, &shut)
}

fn same(a: &Chain, b: &Chain) -> bool {
    a.segments.len() == b.segments.len() && a.segments.iter().zip(&b.segments).all(|(a, b)| a.setup == b.setup && a.turn == b.turn && a.ops == b.ops)
}
