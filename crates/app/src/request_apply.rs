//! Dispatch of serialized [`super::Request`] values onto a [`Session`] (#6898).
//! Provenance: our own design over existing `camcraft_app::commands`.

use crate::commands::set_wcs::SetWcsOrigin;
use crate::commands::set_wcs_flip::SetWcsFlip;
use crate::commands::tool_number::SetToolNumber;
use crate::commands::{
    CommandError, DeleteEntity, DeleteTool, DuplicateModel, DuplicateTool, FaceToSize,
    FaceToSizeSpec, LoadMachine, RenameTool, SetPartInSpindle, SetSetupWcsFromPivot,
    SetSetupWorkholdingRpm, SetSheetJob, SetStock, SetStockMaterial, SetStockSourceOnly,
    SetTableStation, SetUnits,
};
use crate::geometry::Point3;
use crate::schema::Location;
use crate::session::Session;
use crate::stock::StockShape;
use crate::tools::WorkMaterial;

use super::Request;

fn loc(pos: [f64; 3], rot: [f64; 4]) -> Location {
    Location { pos: Point3::new(pos[0], pos[1], pos[2]), rot }
}

/// Apply one [`Request`] to `session`.
///
/// Returns `Ok(true)` when the document changed, `Ok(false)` for a no-op
/// (`Undo`/`Redo` with an empty stack), or `Err(reason)` on validation or undo refusal.
pub(crate) fn apply(session: &mut Session, request: &Request) -> Result<bool, String> {
    let err = |e: CommandError| e.to_string();
    match request {
        Request::Undo {} => session.try_undo().map_err(str::to_owned),
        Request::Redo {} => Ok(session.redo()),
        Request::SetUnits { unit } => {
            let cmd = SetUnits::new(session.world(), (*unit).into()).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::SetStockBox { dx, dy, dz, pos, rot } => {
            let cmd = SetStock::new(session.world(), StockShape::Box { dx: *dx, dy: *dy, dz: *dz }, loc(*pos, *rot)).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::SetStockCylinder { diameter, height, pos, rot } => {
            let cmd = SetStock::new(session.world(), StockShape::Cylinder { diameter: *diameter, height: *height }, loc(*pos, *rot)).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::SetStockFromModel { source } => {
            // `SetStock` reads the default location as "on the model".
            let cmd = SetStock::new(session.world(), StockShape::FromModel { source: source.clone() }, Location::default()).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::SetRawStockOnly { raw_only } => {
            let cmd = SetStockSourceOnly::new(session.world(), *raw_only).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::SetStockMaterial { material } => {
            let parsed = match material.as_deref() {
                None => None,
                Some(word) => Some(WorkMaterial::from_word(word).ok_or_else(|| format!("unknown work material '{word}'"))?),
            };
            let cmd = SetStockMaterial::new(session.world(), parsed).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::SetWcs { pos, rot } => {
            let cmd = SetWcsOrigin::new(session.world(), loc(*pos, *rot)).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::SetWcsFlip { flip } => {
            let cmd = SetWcsFlip::for_setup(session.world(), None, *flip).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::ClearMachine {} => {
            let cmd = LoadMachine::new(session.world(), String::new(), None).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::LoadBuiltinMachine { name } => {
            let cmd = LoadMachine::builtin(session.world(), name).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::SetToolNumber { name, number } => {
            let cmd = SetToolNumber::new(session.world(), name, *number).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::DeleteTool { name } => {
            let cmd = DeleteTool::new(session.world(), name).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::DuplicateTool { name } => {
            let cmd = DuplicateTool::new(session.world(), name).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::RenameTool { from, to } => {
            let cmd = RenameTool::new(session.world(), from, to).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::DeleteEntity { name } => {
            let cmd = DeleteEntity::new(session.world(), name).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::DuplicateModel { source, new_name } => {
            let cmd = DuplicateModel::new(session.world(), source, new_name.as_deref()).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::SetSetupWorkholdingRpm { setup, max_rpm } => {
            let cmd = SetSetupWorkholdingRpm::new(session.world(), setup, *max_rpm).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::SetSetupWcsFromPivot { setup, value } => {
            let cmd = SetSetupWcsFromPivot::new(session.world(), setup, *value).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::SetSheetJob { job } => {
            let cmd = match job {
                Some(j) => SetSheetJob::new(session.world(), *j),
                None => SetSheetJob::clear(session.world()),
            }
            .map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::SetPartInSpindle { setup, holding } => {
            let cmd = SetPartInSpindle::new(session.world(), setup, *holding).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::SetTableStation { setup, tool, station } => {
            let cmd = match station {
                Some(s) => {
                    if s.tool != *tool {
                        return Err(format!(
                            "set_table_station tool '{tool}' does not match station tool '{}'",
                            s.tool
                        ));
                    }
                    SetTableStation::put(session.world(), setup, s.clone())
                }
                None => SetTableStation::remove(session.world(), setup, tool),
            }
            .map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
        Request::FaceToSize { name, tool, stock, top_z, final_z, stepdown, stepover, climb, feed, plunge_feed } => {
            let spec = FaceToSizeSpec::new(name.clone(), tool.clone(), *stock, *top_z, *final_z, *stepdown, *stepover, *climb, *feed, *plunge_feed);
            let cmd = FaceToSize::new(session.world(), &spec).map_err(err)?;
            session.execute(cmd);
            Ok(true)
        }
    }
}
