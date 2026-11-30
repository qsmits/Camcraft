//! Validate saved spindle work before loading any entities (#3406).
//! Provenance: our own project grammar and command validation rules.

use super::*;

/// Select the version that can represent all records in the document.
pub(super) fn written_version(entities: &[EntityDto]) -> u32 {
    let holds_tip_form = entities
        .iter()
        .filter_map(|entity| entity.tool.as_ref())
        .any(|tool| !tool.tip_form.is_sharp());
    let ordinary = written_project_version(holds_tip_form);
    let holds_part_in_spindle = entities
        .iter()
        .filter_map(|entity| entity.setup.as_ref())
        .any(|setup| setup.part_in_spindle.is_some());
    if holds_part_in_spindle {
        ordinary.max(PART_IN_SPINDLE_PROJECT_VERSION)
    } else {
        ordinary
    }
}

pub(super) fn check(file: &ProjectFile) -> Result<(), ProjectError> {
    for dto in &file.entities {
        let Some(setup) = &dto.setup else { continue };
        let Some(mode) = &setup.part_in_spindle else {
            continue;
        };
        if let Some(why) = crate::part_in_spindle::invalid(mode) {
            return Err(corrupt(format!("setup '{}': {why}", dto.name)));
        }
        let machine = match &setup.machine {
            Some(own) => own.machine.as_ref(),
            None => file.machine.as_ref().map(|m| &m.machine),
        };
        let kind = crate::machine::kind(machine);
        if kind != crate::machine::Kind::Mill {
            return Err(corrupt(format!(
                "setup '{}': part-in-spindle mode requires a mill; its machine is a {}",
                dto.name,
                kind.word()
            )));
        }
        for station in &mode.stations {
            if !file.entities.iter().any(|tool| {
                tool.name == station.tool
                    && tool.kind == Some(EntityKind::Tool)
                    && tool.tool.is_some()
            }) {
                return Err(corrupt(format!(
                    "setup '{}': table station '{}' does not name a tool",
                    dto.name, station.tool
                )));
            }
        }
    }
    Ok(())
}
