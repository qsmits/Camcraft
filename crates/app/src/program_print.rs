//! What one program is made of, as a number to compare (flow slice 46, flow v2
//! 4.4): a program is out of date when an input of its own setups moved, and
//! not when another program changed. Read from the operations with their state
//! and their toolpath stamp (the staleness law answers for the geometry), the
//! tools with their numbers, the setups with their machine, post, stock, work
//! zero and fixtures, and the settings that hold for the whole document.
//! Provenance: our own design notes (flow v2 4.4).

use std::fmt::Write as _;
use std::hash::Hasher;

use flecs_ecs::prelude::World;

use crate::operation::status_of;
use crate::{fixture, model, posting, program_entry, setup, setup_mount, tool_numbers_on};

/// A hash that takes text and keeps none of it.
#[derive(Default)]
struct Text(std::hash::DefaultHasher);

impl std::fmt::Write for Text {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.0.write(s.as_bytes());
        Ok(())
    }
}

/// The program of `setups` (`""`: the implicit one) as it would be posted now.
/// Two equal numbers: the same inputs. A name of a setup that is gone counts.
#[must_use]
pub fn of(world: &World, setups: &[String]) -> u64 {
    let mut out = Text::default();
    // Writing into the hash cannot fail.
    let mut put = |what: &dyn std::fmt::Debug| {
        let _ = write!(out, "{what:?}|");
    };
    put(&crate::units::of(world));
    put(&posting::program_info(world));
    let at = |name: &str| model::find_by_name(world, name).and_then(|e| model::transform_of(world, &e)).map(|l| (l.pos, l.rot));
    for name in setups {
        let declared = Some(name.as_str()).filter(|n| !n.is_empty());
        put(name);
        put(&declared.and_then(|n| setup::def_of(world, n)));
        let (path, machine) = setup_mount::machine_of(world, declared);
        put(&(path, machine));
        let post = setup_mount::post_of(world, declared);
        put(&crate::setup_post_options::script_for_post(world, declared, &post));
        put(&post);
        put(&crate::setup_post_options::of(world, declared));
        let stock = setup::stock_entity_name(world, declared);
        put(&(model::find_by_name(world, &stock).and_then(|e| model::stock_def_of(world, &e)), at(&stock)));
        put(&crate::setup_stock_standing::standing(world, declared).map(|b| (b.shape, b.at)));
        put(&(setup::wcs_name(world, declared), at(&setup::wcs_entity_name(world, declared)), crate::setup_wcs_flip::of_setup(world, declared)));
        for (fixture, entity) in fixture::tagged(world, declared) {
            put(&(at(&fixture), fixture::def_of(world, &entity), fixture));
        }
    }
    for (key, entity) in program_entry::sequence(world) {
        let of = program_entry::effective_setup(world, &entity).unwrap_or_default();
        if !setups.contains(&of) {
            continue;
        }
        put(&(&key, &of, model::operation_label(world, &key, &entity)));
        put(&program_entry::entry_of(world, &entity));
        let Some(op) = model::operation_of(world, &entity) else { continue };
        let tool = model::find_by_name(world, &op.tool).and_then(|t| model::tool_of(world, &t));
        put(&(tool_numbers_on::in_setup(world, op.setup.as_deref(), &op.tool), tool));
        put(&status_of(world, &entity));
        put(&model::toolpath_of(world, &entity).map(|t| t.path.moves.len()));
        put(&op);
    }
    out.0.finish()
}

/// The files on disk that the program of `setups` is made with: the machine
/// files and the post scripts that are not built in.
#[must_use]
pub fn files(world: &World, setups: &[String]) -> Vec<std::path::PathBuf> {
    let mut out: Vec<std::path::PathBuf> = Vec::new();
    for name in setups {
        let declared = Some(name.as_str()).filter(|n| !n.is_empty());
        let (machine, _) = setup_mount::machine_of(world, declared);
        let machine = Some(machine).filter(|p| !p.is_empty() && !p.starts_with(&posting::builtin_path("")));
        let script = match setup_mount::post_of(world, declared) {
            crate::schema::PostRef::File(path) => Some(path),
            _ => None,
        };
        for path in machine.into_iter().chain(script).map(std::path::PathBuf::from) {
            if !out.contains(&path) {
                out.push(path);
            }
        }
    }
    out
}
