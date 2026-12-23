//! Workholding library slice 42j: a zero-point system in the Workholding
//! window: its figures in the detail card, its form in the editor (the fold
//! sections Pattern, Clamping, Datum and Body), the words of its pattern,
//! and "Fits", the row in which an item states the system that it fits (a
//! copy of the figures goes with the item). It edits a draft of the library
//! file; nothing here places a fixture or moves a work zero.
//! Provenance: our own form over `camcraft_app::fixture_library::system` and
//! the SolidCraft kit's sections and segments (workholding DESIGN 5); no
//! HSMWorks material involved.

use egui::Ui;
use solidcraft_ui_kit::{CheckStatus, StatusTone, Text, check_status_line, section, status_line, text, value_row};

use camcraft_app::fixture_library::system::{Datum, MAX_SIDE, MAX_TURNS, Pattern, SystemBody};
use camcraft_app::fixture_library::{Fits, ItemKind, ZeroPointSystem};
use camcraft_app::units::{Unit, len};

use super::rows::{Entry, What};
use crate::egui_app::fields::{combo_owned, int_range_row, num_row};
use crate::egui_app::layout::{Look, Seg, kit_segments, prop_row, readout};

/// Why the primary does not add a system to the setup.
pub(crate) const NOT_PLACED: &str = "A zero-point system is not workholding by itself: Edit... an item and state that it fits it";
/// What a system does today, on its card and in its editor.
pub(crate) const FOR_NOW: &str = "It only says what fits together. It is not checked for collisions, it places no fixture and it sets no work zero.";
/// The words of "Fits" with no system.
const NO_SYSTEM: &str = "No system";

fn mm(v: f64, u: Unit) -> String {
    format!("{} {}", len(v, u, 3), u.suffix())
}

/// The system of a catalogue entry, if it is one.
pub(super) fn of(e: &Entry) -> Option<&ZeroPointSystem> {
    match &e.what {
        What::Item(ItemKind::System(s)) => Some(s),
        _ => None,
    }
}

/// The pattern in words: "One stud + key", "2 × 1 studs".
#[must_use]
pub(crate) fn pattern_words(p: Pattern) -> String {
    match p {
        Pattern::StudKey => "One stud + key".to_owned(),
        Pattern::Studs { columns, rows, .. } => format!("{columns} × {rows} studs"),
    }
}

/// The turns in words: "0° only", "every 90°".
#[must_use]
pub(crate) fn turns_words(turns: u32) -> String {
    match turns {
        0 => "none".to_owned(),
        1 => "0° only".to_owned(),
        n => {
            let step = format!("{:.3}", 360.0 / f64::from(n));
            format!("every {}°", step.trim_end_matches('0').trim_end_matches('.'))
        }
    }
}

/// The figures of `s` in the detail card, then the items of `list` that fit
/// it (their copy of the figures agrees).
pub(super) fn figures(ui: &mut Ui, s: &ZeroPointSystem, list: &[Entry], u: Unit) {
    // First, so nobody takes the body for one that is checked.
    text(ui, FOR_NOW, Text::Note("workholding-system-now"));
    section(ui, ("workholding-sheet", "Pattern"), "Pattern", true, |ui| {
        value_row(ui, "Pattern", &pattern_words(s.pattern));
        if let Pattern::Studs { columns, rows, spacing_x, spacing_y } = s.pattern {
            if columns > 1 {
                value_row(ui, "Spacing in X", &mm(spacing_x, u));
            }
            if rows > 1 {
                value_row(ui, "Spacing in Y", &mm(spacing_y, u));
            }
        }
        value_row(ui, "Stud diameter", &mm(s.stud_diameter, u));
    });
    section(ui, ("workholding-sheet", "Clamping"), "Clamping", true, |ui| {
        value_row(ui, "Clamping height", &mm(s.clamping_height, u));
        value_row(ui, "Turns", &turns_words(s.turns));
        value_row(ui, "Datum", datum_words(s));
        let body = s.body.map_or_else(|| "none".to_owned(), |b| body_words(&b, u));
        value_row(ui, "Body", &body);
    });
    section(ui, ("workholding-sheet", "Items that fit"), "Items that fit", true, |ui| {
        let names: Vec<&str> = list.iter().filter(|e| e.fits.as_ref().is_some_and(|f| s.differs(&f.system).is_none())).map(|e| e.name.as_str()).collect();
        let words = if names.is_empty() { "None yet: Edit... an item and pick the system under Fits".to_owned() } else { names.join(", ") };
        text(ui, &words, Text::Note("workholding-fitters"));
    });
}

fn datum_words(s: &ZeroPointSystem) -> &'static str {
    match (s.pattern, s.datum) {
        (Pattern::StudKey, _) => "stud axis, on the seat",
        (_, Datum::PatternCentre) => "pattern centre, on the seat",
        (_, Datum::FirstStud) => "first stud, on the seat",
    }
}

fn body_words(b: &SystemBody, u: Unit) -> String {
    if b.round { format!("Ø{} × {} high", len(b.size, u, 3), mm(b.height, u)) } else { format!("{0} × {0} × {1} high", len(b.size, u, 3), mm(b.height, u)) }
}

/// "Zero point" in the detail card of an item: the system it fits, and in
/// words when the library's system of that name has other figures now.
pub(super) fn fits_section(ui: &mut Ui, fits: &Fits, list: &[Entry], u: Unit) {
    section(ui, ("workholding-sheet", "Zero point"), "Zero point", true, |ui| {
        value_row(ui, "Fits", &fits.name);
        value_row(ui, "Pattern", &format!("{}, Ø{}", pattern_words(fits.system.pattern), mm(fits.system.stud_diameter, u)));
        let now = list.iter().filter(|e| e.name == fits.name).filter_map(of);
        if let Some(figure) = now.map(|s| s.differs(&fits.system)).reduce(|a, b| a.and(b)).flatten() {
            check_status_line(ui, "workholding-fits-differs", &format!("The library's {} has another {figure} now", fits.name), CheckStatus::Warning);
        }
    });
}

/// The row "Fits" of the editor: the systems of the library, or none. The
/// pick copies the figures; a copy that no system of the library has any
/// more stays in the list under its name.
pub(super) fn fits_row(ui: &mut Ui, fits: &mut Option<Fits>, list: &[Entry]) {
    let systems: Vec<(&str, &ZeroPointSystem)> = list.iter().filter_map(|e| Some((e.name.as_str(), of(e)?))).collect();
    let mut names = vec![NO_SYSTEM.to_owned()];
    names.extend(systems.iter().map(|(n, _)| (*n).to_owned()));
    let found = fits.as_ref().map(|f| systems.iter().position(|(n, s)| *n == f.name && s.differs(&f.system).is_none()));
    let now = match found {
        None => 0,
        Some(Some(k)) => k + 1,
        Some(None) => {
            names.push(fits.as_ref().map_or_else(String::new, |f| format!("{} (saved copy)", f.name)));
            names.len() - 1
        }
    };
    let mut at = now;
    prop_row(ui, "Fits", |ui| combo_owned(ui, "workholding-fits", &mut at, &names));
    if at != now {
        *fits = at.checked_sub(1).and_then(|k| systems.get(k)).map(|(n, s)| Fits { name: (*n).to_owned(), system: **s });
    }
}

/// The form of a system in the editor, in fold sections, and its law in
/// words as long as a figure breaks it.
pub(super) fn form(ui: &mut Ui, u: Unit, s: &mut ZeroPointSystem) {
    text(ui, FOR_NOW, Text::Note("workholding-system-now"));
    section(ui, ("workholding-system", "Pattern"), "Pattern", true, |ui| pattern(ui, u, s));
    section(ui, ("workholding-system", "Clamping"), "Clamping", true, |ui| {
        prop_row(ui, "Clamping height", |ui| num_row(ui, u, &mut s.clamping_height));
        turns(ui, s);
    });
    section(ui, ("workholding-system", "Datum"), "Datum", true, |ui| {
        if s.pattern == Pattern::StudKey {
            prop_row(ui, "Datum", |ui| readout(ui, "Stud axis, on the seat"));
        } else {
            let opts = [Seg::new(Datum::PatternCentre, "Centre"), Seg::new(Datum::FirstStud, "First stud")];
            prop_row(ui, "Datum", |ui| kit_segments(ui, "Datum", &mut s.datum, &opts, Look::Fill));
        }
    });
    section(ui, ("workholding-system", "Body"), "Body", true, |ui| body(ui, u, s));
    if let Err(why) = s.check() {
        status_line(ui, &why, StatusTone::Error);
    }
}

fn count(ui: &mut Ui, label: &str, n: &mut u32, most: u32) {
    prop_row(ui, label, |ui| int_range_row(ui, n, 1..=most));
}

fn pattern(ui: &mut Ui, u: Unit, s: &mut ZeroPointSystem) {
    let mut grid = matches!(s.pattern, Pattern::Studs { .. });
    let opts = [Seg::new(false, "Stud + key"), Seg::new(true, "Studs")];
    if prop_row(ui, "Pattern", |ui| kit_segments(ui, "Pattern", &mut grid, &opts, Look::Fill)) {
        s.pattern = if grid { ZeroPointSystem::studs(2, 1).pattern } else { Pattern::StudKey };
        // A grid permits fewer turns than a key: all of its own then.
        if !s.pattern.own_turns().is_multiple_of(s.turns) {
            s.turns = s.pattern.own_turns();
        }
    }
    if let Pattern::Studs { columns, rows, spacing_x, spacing_y } = &mut s.pattern {
        count(ui, "Studs in X", columns, MAX_SIDE);
        if *columns > 1 {
            prop_row(ui, "Spacing in X", |ui| num_row(ui, u, spacing_x));
        }
        count(ui, "Studs in Y", rows, MAX_SIDE);
        if *rows > 1 {
            prop_row(ui, "Spacing in Y", |ui| num_row(ui, u, spacing_y));
        }
    }
    prop_row(ui, "Stud diameter", |ui| num_row(ui, u, &mut s.stud_diameter));
}

/// The permitted turns: a count for a key, a choice of the pattern's own
/// turns for studs.
fn turns(ui: &mut Ui, s: &mut ZeroPointSystem) {
    if s.pattern == Pattern::StudKey {
        count(ui, "Key positions", &mut s.turns, MAX_TURNS);
        prop_row(ui, "Turns", |ui| readout(ui, turns_words(s.turns)));
        return;
    }
    let four = (s.pattern.own_turns() < 4).then_some("Only a square pattern of studs comes onto itself each 90°");
    let opts = [Seg::new(1, "0°"), Seg::new(2, "180°"), Seg::new(4, "90°").off(four)];
    prop_row(ui, "Turns every", |ui| kit_segments(ui, "Turns every", &mut s.turns, &opts, Look::Fill));
}

fn body(ui: &mut Ui, u: Unit, s: &mut ZeroPointSystem) {
    let mut shape = s.body.map_or(0_u8, |b| if b.round { 1 } else { 2 });
    let opts = [Seg::new(0, "None"), Seg::new(1, "Round"), Seg::new(2, "Square")];
    if prop_row(ui, "Body", |ui| kit_segments(ui, "Body", &mut shape, &opts, Look::Fill)) {
        let b = s.body.unwrap_or(SystemBody { round: true, size: first_size(s), height: 30.0 });
        s.body = (shape > 0).then_some(SystemBody { round: shape == 1, ..b });
    }
    if let Some(b) = s.body.as_mut() {
        prop_row(ui, if b.round { "Body diameter" } else { "Body side" }, |ui| num_row(ui, u, &mut b.size));
        prop_row(ui, "Body height", |ui| num_row(ui, u, &mut b.height));
    }
}

/// A first body size that carries every stud with room around, in whole
/// tens of millimetres.
fn first_size(s: &ZeroPointSystem) -> f64 {
    let far = s.stud_points().iter().map(|[x, y]| x.hypot(*y)).fold(0.0_f64, f64::max);
    ((2.0 * far + 3.0 * s.stud_diameter) / 10.0).ceil() * 10.0
}
