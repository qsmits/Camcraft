//! #9632: one piece of metal has one material. The post is held where a setup cuts what an earlier
//! setup leaves behind and the two state different materials. Each other program is the one of
//! `main`, byte for byte: no command and no number changes.
//!
//! Gate map: covers app::stock_one_piece, app::commands
//! (piece_material, SetStockMaterial::of), app::posting (the gate kind
//! one_piece_two_materials, the warning one_piece_no_material).
//! Provenance: our own tests.

#[path = "stock_one_piece/random.rs"]
mod random;
#[path = "stock_one_piece/answers.rs"]
mod answers;
#[path = "stock_one_piece/held.rs"]
mod held;
#[path = "stock_one_piece/doors.rs"]
mod doors;
#[path = "stock_one_piece/cuts.rs"]
mod cuts;
#[path = "stock_one_piece/doc.rs"]
mod doc;
#[path = "stock_one_piece/jobs.rs"]
mod jobs;
#[path = "stock_one_piece/oracle.rs"]
mod oracle;
#[path = "stock_one_piece/table.rs"]
mod table;
