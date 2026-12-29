//! Operation commands: create, edit, delete, generate, and clear the generated path.
//!
//! `GenerateOperation` is where this layer's central design choice lives:
//! generation runs in the constructor, while the world is being read
//! anyway and errors can still refuse the command (validate early). The
//! resulting path, warnings and stamp become plain fields, so `apply` and
//! `invert` are pure component writes - an undo of an unrelated edit and
//! a redo of the generation replay the identical bytes, no re-run.
//!
//! Provenance: our own domain model, following the same command pattern
//! as the import/stock siblings.

mod clear;
mod create;
mod do_not_touch;
mod edit;
mod edit_links;
mod edit_open;
mod edit_page;
mod field_refusal;
mod gates;
mod gates_heights;
mod generate;
mod geometry;
mod meta;
mod pick_filter;
mod spindle_gate;
// #6883: the params patch of the create and edit doors.
pub(crate) mod params_patch;
mod recipe;
mod record_failure;
mod regenerate;
mod regenerate_program;
mod setup_order;

pub use clear::ClearToolpath;
pub(in crate::commands) use create::append_position;
pub use create::{CreateOperation, DeleteOperation, PasteOperation};
pub use do_not_touch::SetOperationDoNotTouch;
pub use edit::{ChangeOperationKind, EditOperationParams};
pub use edit_links::EditOperationLinks;
pub use edit_open::WithOpenFeeds;
pub use edit_page::{EditOperationPage, PageEdit};
pub(in crate::commands) use gates::sketch_gate;
pub use generate::{GenerateOperation, StagedGeneration};
pub use geometry::SetOperationGeometry;
pub(crate) use geometry::valid_pick;
pub use meta::{MarkOperationReviewed, RenameOperation, ReorderOperation};
pub use pick_filter::PickFilter;
pub use recipe::ApplyCutRecipe;
pub(crate) use record_failure::set_success_stamp;
pub use record_failure::{GenRead, RecordGenerationFailure, record_refusal};
pub use regenerate::{FinishedRound, RegenerateAll, RegenerateBatch, RegenerateRound};
pub use regenerate_program::{FinishedProgramRound, ProgramBatch, ProgramRound, RegenerateProgram};
pub use setup_order::ReorderSetup;
