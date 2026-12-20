//! The engine's result: the program and the evidence a reviewer needs.
//! Moved out of `engine.rs` to keep that file from growing (#5859).
//! Provenance: our own post engine output.

use super::{LineInfo, PostWarning, TraceBlock};

/// The finished program plus the evidence a reviewer needs.
#[derive(Clone, Debug)]
pub struct PostOutput {
    /// The G-code, one line per entry, each ended by the script's
    /// `lineEnding` (`\n`, or `\r\n` for `"crlf"`, #1882).
    pub program: String,
    /// Program line -> stream record, the viewer's sync map (the
    /// record's index doubles as the move index for motion records).
    pub line_map: Vec<LineInfo>,
    /// Block-by-block trace: every record that wrote lines (and every
    /// motion record `onCommand` swallowed, which writes none - loss
    /// stays visible, never silent). Records that legitimately emit
    /// nothing (a `PARAM` a post only stores) are absent, so the
    /// trace reads as program, not as the stream echoed back.
    pub blocks: Vec<TraceBlock>,
    /// `WARN` records plus every `message()` the script logged - the
    /// validation gate's counted warnings, in file order.
    pub warnings: Vec<String>,
    /// #5859: each of `warnings`, in the same order, with the data its
    /// `WARN` record carried; a warning of the script or the engine has none.
    pub findings: Vec<PostWarning>,
    /// Diagnostics that do not block the post (#3596): the app shows
    /// them with the program. Never counted with `warnings`.
    pub notices: Vec<String>,
    /// Records the script swallowed by returning false from
    /// `onCommand` (a post filtering coolant-only records is legal;
    /// silent loss is not - so it is counted).
    pub swallowed: usize,
}
