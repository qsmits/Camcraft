//! The program of `camcraft-sim check` (#2586): the NC file parsed into
//! sections in the work frame, each move with its NC line, and each move
//! whose position this run cannot know marked to skip.
//! Provenance: RS-274/NGC (NISTIR 6556) and ISO 6983 for the G28, G30
//! and G53 words and the work offsets; the parser is `camcraft-gcode`.

use std::collections::BTreeMap;

use camcraft_gcode::{Dialect, ParseOptions, ReferencePositions};
use camcraft_sim::cl::Move;
use camcraft_sim::geometry::Point3;

/// One section of the program: one tool, one work offset.
#[derive(Clone, Debug)]
pub struct Section {
    pub tool: Option<u32>,
    /// 1 = G54 .. 6 = G59.
    pub offset: u8,
    /// The machine position of the offset while the section ran: the
    /// `--wcs` value or a program `G10 L2` value, or `None`.
    pub origin: Option<[f64; 3]>,
    /// The moves in the frame of the section's work offset, in mm.
    pub moves: Vec<Move>,
    /// The 1-based NC line of each move.
    pub lines: Vec<usize>,
    /// A move whose start or end this run cannot know: a G28, G30 or
    /// G53 move in an offset with no `--wcs`, and the move after it.
    pub skip: Vec<bool>,
}

/// The parsed program.
#[derive(Clone, Debug)]
pub struct Program {
    pub sections: Vec<Section>,
    /// The unit words that the program states (`G20`, `G21`).
    pub inch: bool,
    pub mm: bool,
    /// The NC line of the first move whose start is not known, and why.
    pub first_sweep: Option<(usize, &'static str)>,
}

impl Program {
    /// The lines of the moves that are skipped, in order.
    #[must_use]
    pub fn skipped_lines(&self) -> Vec<usize> {
        let mut out: Vec<usize> = self
            .sections
            .iter()
            .flat_map(|s| s.skip.iter().zip(&s.lines).filter(|(k, _)| **k).map(|(_, l)| *l))
            .collect();
        out.dedup();
        out
    }
}

/// The text of one NC line in capitals, comments removed.
fn code(line: &str) -> String {
    let mut text = String::new();
    let mut depth = 0usize;
    for c in line.chars() {
        match c {
            ';' if depth == 0 => break,
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            c if depth == 0 => text.push(c.to_ascii_uppercase()),
            _ => {}
        }
    }
    text
}

/// The G words of one NC line, comments removed.
fn g_words(line: &str) -> Vec<f64> {
    let text = code(line);
    let mut out = Vec::new();
    let mut rest = text.as_str();
    while let Some(at) = rest.find('G') {
        let tail = &rest[at + 1..];
        let end = tail.find(|c: char| !(c.is_ascii_digit() || c == '.' || matches!(c, ' ' | '\t'))).unwrap_or(tail.len());
        let word: String = tail[..end].chars().filter(|c| !c.is_whitespace()).collect();
        if let Ok(v) = word.parse::<f64>() {
            out.push(v);
        }
        rest = &tail[end..];
    }
    out
}

/// [`read_with`] with no passive M codes.
///
/// # Errors
/// The parser's line-numbered refusal, as text.
pub fn read(text: &str, dialect: Dialect, wcs: &BTreeMap<u8, [f64; 3]>, start: Option<[f64; 3]>) -> Result<Program, String> {
    read_with(text, dialect, wcs, start, &[])
}

/// Parse `text` with `dialect`. `wcs` maps the offsets that the run
/// knows to their machine positions. G28 and G30 return to machine
/// zero, the reference point of a control that states no other.
/// `start` is the tool tip before the first move, in its work frame.
/// `passive_m` lists the machine M codes that move no axis (`--passive-m`,
/// #4723).
///
/// # Errors
/// The parser's line-numbered refusal, as text.
pub fn read_with(
    text: &str,
    dialect: Dialect,
    wcs: &BTreeMap<u8, [f64; 3]>,
    start: Option<[f64; 3]>,
    passive_m: &[u16],
) -> Result<Program, String> {
    // The parse below gets the caller's passive M codes.
    let parse_with = |text: &str, options: &ParseOptions| {
        camcraft_gcode::parse_with(text, &ParseOptions { passive_m: passive_m.to_vec(), ..options.clone() })
    };
    let mut references = ReferencePositions {
        g28: Some(Point3::ZERO),
        g30: Some(Point3::ZERO),
        // An offset with no `--wcs` uses this shared default so that the
        // parse completes; each move that depends on it is marked to skip
        // below. It is not a known origin: a G10 L2 of the active offset
        // after a move is refused when no `--wcs` gives the old origin (#4722).
        g53_origin: Some(Point3::ZERO),
        ..ReferencePositions::default()
    };
    // Each `--wcs` value is a known origin of its offset.
    for (i, slot) in references.wcs_origins.iter_mut().enumerate() {
        let n = u8::try_from(i + 1).unwrap_or(u8::MAX);
        let Some(at) = wcs.get(&n).copied() else { continue };
        *slot = Some(Point3::new(at[0], at[1], at[2]));
    }
    let parsed = parse_with(text, &ParseOptions { dialect, references, ..Default::default() }).map_err(|e| e.to_string())?;
    let source: Vec<&str> = text.lines().collect();
    let words_at = |line: usize| source.get(line.wrapping_sub(1)).map(|l| g_words(l)).unwrap_or_default();
    let mut sections = Vec::with_capacity(parsed.sections.len());
    // The end of the last move is a point that this run cannot know.
    let mut end_unknown = false;
    let mut last_frame: Option<(u8, Option<[f64; 3]>)> = None;
    for s in parsed.sections {
        let offset = s.work_offset.number();
        // The origin that the parser used: `--wcs` or a program G10 L2.
        let origin = s.work_origin.map(|o| [o.x, o.y, o.z]);
        // A change of frame after motion moves the cursor by the two
        // origins; with one of them unknown, the next start is unknown.
        if last_frame.is_some_and(|(o, at)| (o, at) != (offset, origin) && (origin.is_none() || at.is_none())) {
            end_unknown = true;
        }
        last_frame = Some((offset, origin));
        let mut skip = Vec::with_capacity(s.toolpath.moves.len());
        for line in &s.move_lines {
            let reference = words_at(*line).iter().any(|g| [28.0, 30.0, 53.0].contains(g));
            let here = origin.is_none() && reference;
            skip.push(here || end_unknown);
            end_unknown = here;
        }
        sections.push(Section {
            tool: s.tool_number,
            offset,
            origin,
            moves: s.toolpath.moves,
            lines: s.move_lines,
            skip,
        });
    }
    // The first move starts where the machine stands. Only `--start` says
    // where; without it only the end is judged (the parser's start is a
    // guess).
    let mut first_sweep = None;
    let first = sections.iter_mut().find_map(|s| {
        let at = (s.lines.first().copied()?, s.skip.first().copied().unwrap_or(true));
        s.moves.first_mut().map(|m| (m, at))
    });
    if let Some((mv, (line, skip))) = first {
        let why = if start.is_none() { Some(NO_START) } else { start_refusal(&source, line, mv, skip) };
        match (start, why) {
            (Some(at), None) => mv.from = Point3::new(at[0], at[1], at[2]),
            (_, why) => {
                mv.from = mv.to;
                mv.arc = None;
                first_sweep = Some((line, why.unwrap_or(NO_START)));
            }
        }
    }
    let all: Vec<f64> = source.iter().flat_map(|l| g_words(l)).collect();
    Ok(Program { sections, inch: all.contains(&20.0), mm: all.contains(&21.0), first_sweep })
}

const NO_START: &str = "no --start is given";

/// Whether `text` (from [`code`]) has the axis word `letter` with a value.
fn has_axis(text: &str, letter: char) -> bool {
    text.char_indices().any(|(i, c)| {
        c == letter && text[i + c.len_utf8()..].trim_start().starts_with(|d: char| d.is_ascii_digit() || matches!(d, '-' | '+' | '.'))
    })
}

/// Why `--start` cannot start the first move (NC `line`), or `None`.
/// It can when the move is a linear G0 or G1 in G90 that states X, Y and
/// Z: then its end does not depend on the start that the parser assumed.
fn start_refusal(source: &[&str], line: usize, mv: &Move, skip: bool) -> Option<&'static str> {
    const NEEDS: &str = "--start needs a first move G0 or G1 in G90 that states X, Y and Z";
    if skip || mv.arc.is_some() {
        return Some(NEEDS);
    }
    let (mut absolute, mut arc, mut cycle, mut shifted) = (false, false, false, false);
    for l in source.iter().take(line) {
        for g in g_words(l).into_iter().filter(|g| g.fract() == 0.0) {
            match g as i64 {
                90 => absolute = true,
                91 => absolute = false,
                0 | 1 => arc = false,
                2 | 3 => arc = true,
                73 | 76 | 81..=89 => cycle = true,
                80 => cycle = false,
                92 => shifted = true,
                _ => {}
            }
        }
    }
    let here = source.get(line.wrapping_sub(1)).copied().unwrap_or_default();
    let reference = g_words(here).iter().any(|g| [28.0, 30.0, 53.0].contains(g));
    let text = code(here);
    let axes = ['X', 'Y', 'Z'].iter().all(|a| has_axis(&text, *a));
    (!absolute || arc || cycle || shifted || reference || !axes).then_some(NEEDS)
}
