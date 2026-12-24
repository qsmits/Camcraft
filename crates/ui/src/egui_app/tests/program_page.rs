//! Flow slice 28 in the shell: after a post the Browser shows the program
//! row ("Posted", "Out of date" once the document moved), and its page lists
//! the program, finds a text or goes to a line number, marks the clicked
//! line's move, and closes to the Setup home. A New document has no row.
//! Provenance: our own tests over our own shell; no HSMWorks material.

use std::path::PathBuf;

use super::structural::painted;
use super::*;
use super::post_refusal::make_the_seed_postable;
use crate::egui_app::program_page::{self, FIND_HINT, OUT_OF_DATE, POSTED};

type Shell = Harness<'static, ShellUi>;

const ROW: &str = "Browser: part.nc";

/// A folder of its own, removed on drop.
struct Folder(PathBuf);

impl Folder {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("camcraft-program-page-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("folder");
        Folder(dir)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The seed, posted to `part.nc` in the window (no background job).
fn posted(tag: &str) -> (Shell, Folder) {
    let mut h = shell_harness();
    make_the_seed_postable(&mut h);
    let dir = Folder::new(tag);
    let st = &mut h.state_mut().state;
    st.post_jobs.background = false;
    st.pending.push_back(CommandKind::PostProgramFile(dir.0.join("part.nc")));
    st.drain_actions();
    assert!(st.post_view.as_ref().is_some_and(|v| v.record.is_some()), "the post landed: {}", *st.status);
    h.run_steps(3);
    (h, dir)
}

/// Close the G-code window, so the page alone lists the program.
fn window_closed(h: &mut Shell) {
    if let Some(v) = h.state_mut().state.post_view.as_mut() {
        v.open = false;
    }
    h.run_steps(2);
}

fn count(h: &Shell, text: &str) -> usize {
    painted(h).iter().filter(|(t, _)| t == text).count()
}

fn word(h: &Shell) -> Option<String> {
    h.query_by_label(ROW).and_then(|n| n.value())
}

fn open_page(h: &mut Shell) {
    h.get_by_label(ROW).click();
    h.run_steps(3);
    assert_eq!(h.state().state.ui_target, UiTarget::Program, "the row opens the Program page");
}

/// Type into the find field, then press Enter.
fn find_enter(h: &mut Shell, text: &str) {
    h.get_by_label(FIND_HINT).click();
    h.run_steps(2);
    h.get_by_label(FIND_HINT).type_text(text);
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(5);
}

/// The page's Close (the shell has other buttons of that name): the rightmost.
fn page_close(h: &Shell) -> egui_kittest::Node<'_> {
    h.query_all_by_label("Close").max_by(|a, b| a.rect().center().x.total_cmp(&b.rect().center().x)).expect("a Close button")
}

fn lines(h: &Shell) -> usize {
    h.state().state.post_view.as_ref().map_or(0, |v| v.line_pos.len())
}

fn cursor(h: &Shell) -> usize {
    h.state().state.post_view.as_ref().map_or(usize::MAX, |v| v.line)
}

#[test]
fn a_post_adds_the_program_row_and_it_reads_posted() {
    let mut h = shell_harness();
    h.run();
    assert!(h.query_by_label(ROW).is_none(), "no row before a post");
    let (mut h, _dir) = posted("row");
    h.run_steps(5);
    assert_eq!(word(&h).as_deref(), Some(POSTED), "a still document keeps its program current");
}

#[test]
fn an_operation_edit_makes_the_program_out_of_date() {
    let (mut h, _dir) = posted("stale");
    let mut params = {
        let st = &h.state().state;
        let e = model::find_by_name(&st.world, "Contour1").expect("the seed's op");
        model::operation_of(&st.world, &e).expect("op").params.clone()
    };
    if let OpParams::Contour { bottom_z, .. } = &mut params {
        *bottom_z = Height::fixed(29.0);
    }
    window_closed(&mut h);
    h.state_mut().state.pending.push_back(CommandKind::EditOperationParams { name: "Contour1".into(), params });
    h.run_steps(3);
    assert_eq!(word(&h).as_deref(), Some(OUT_OF_DATE));
    // The post selected the program row: leave its page to count the row alone.
    h.state_mut().state.ui_target = UiTarget::None;
    h.run_steps(3);
    let before = count(&h, OUT_OF_DATE);
    open_page(&mut h);
    assert!(count(&h, OUT_OF_DATE) > before, "the band says it too");
}

#[test]
fn the_row_opens_the_program_page_with_its_band_and_line_count() {
    let (mut h, _dir) = posted("page");
    window_closed(&mut h);
    open_page(&mut h);
    let n = lines(&h);
    assert!(n > 3, "a real program: {n} lines");
    let texts: Vec<String> = painted(&h).into_iter().map(|(t, _)| t).collect();
    assert!(texts.iter().any(|t| t.starts_with(POSTED)), "the band's word: {texts:?}");
    assert!(texts.iter().any(|t| t == "part.nc") && texts.iter().any(|t| t == "Program"), "the header: {texts:?}");
    assert!(texts.iter().any(|t| t.contains(&format!("{n} lines"))), "the band counts the lines: {texts:?}");
    assert!(h.query_by_label(FIND_HINT).is_some(), "the find field");
    assert!(h.query_by_label("Post again\u{2026}").is_some(), "the footer");
    let close = page_close(&h).rect();
    assert!(close.center().x > h.get_by_label(FIND_HINT).rect().center().x, "the footer's Close is the page's");
}

#[test]
fn a_line_number_and_enter_selects_that_line_while_the_window_is_open() {
    let (mut h, _dir) = posted("goto");
    assert!(h.state().state.post_view.as_ref().is_some_and(|v| !v.open), "the post shows the page, not the G-code window");
    assert_eq!(h.state().state.ui_target, UiTarget::Program, "the post selects the program row");
    h.get_by_label(program_page::OPEN_IN_WINDOW).click();
    h.run_steps(3);
    assert!(h.state().state.post_view.as_ref().is_some_and(|v| v.open), "the page's button opens the window");
    window_closed(&mut h);
    open_page(&mut h);
    let before = cursor(&h);
    h.get_by_label(FIND_HINT).click();
    h.run_steps(2);
    h.get_by_label(FIND_HINT).type_text("3");
    h.run_steps(2);
    assert_eq!(cursor(&h), before, "a number waits for Enter");
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(cursor(&h), 2, "line 3 is the cursor");
    if let Some(v) = h.state_mut().state.post_view.as_mut() {
        v.open = true;
    }
    h.run_steps(5);
    assert_eq!(cursor(&h), 2, "the G-code window does not take the cursor while the page is open");
}

#[test]
fn a_click_on_a_line_marks_its_move_in_the_view() {
    let (mut h, _dir) = posted("click");
    window_closed(&mut h);
    open_page(&mut h);
    let (at, text, pos) = {
        let v = h.state().state.post_view.clone().expect("the program");
        let all: Vec<&str> = v.program.lines().collect();
        let i = (1..all.len())
            .find(|&i| v.line_pos.get(i).copied().flatten().is_some() && all.iter().filter(|l| **l == all[i]).count() == 1)
            .expect("a move line with a text of its own");
        (i, all[i].to_owned(), v.line_pos[i].expect("its move"))
    };
    // Go next to it first, so its row is in view; the cursor is the next line.
    find_enter(&mut h, &(at + 2).to_string());
    assert_eq!(cursor(&h), at + 1);
    h.get_by_label(&text).click();
    h.run_steps(3);
    assert_eq!(cursor(&h), at, "the clicked line is the cursor");
    let segment = crate::egui_app::shell::gcode_segment(&h.state().state).map(|(_, to)| to);
    assert_eq!(segment, Some(pos), "the view marks the move of that line, with the window closed");
}

/// A program over two setups: the line that the user goes to names the setup.
#[test]
fn a_line_of_the_other_setup_makes_that_setup_active() {
    let (mut h, dir) = posted("two-setups");
    let st = &mut h.state_mut().state;
    *st = crate::program_setup::tests::job();
    st.post_jobs.background = false;
    st.pending.push_back(CommandKind::PostProgramFile(dir.0.join("part.nc")));
    st.drain_actions();
    window_closed(&mut h);
    open_page(&mut h);
    let active = |h: &Shell| camcraft_app::setup::active(&h.state().state.world);
    assert_eq!(active(&h).as_deref(), Some("Setup1"));
    let view = h.state().state.post_view.clone().expect("the program");
    let second = view.blocks.iter().filter(|b| b.label.starts_with("section")).nth(1).expect("two sections").first;
    find_enter(&mut h, &(second + 2).to_string());
    assert_eq!((cursor(&h), active(&h).as_deref()), (second + 1, Some("Setup2")));
    // The field keeps its text: the first line of the first section now.
    h.get_by_label(FIND_HINT).click();
    h.run_steps(2);
    for _ in 0..4 {
        h.key_press(egui::Key::Backspace);
        h.run_steps(1);
    }
    find_enter(&mut h, "6");
    assert_eq!((cursor(&h), active(&h).as_deref()), (5, Some("Setup1")));
}

#[test]
fn close_returns_to_the_setup_home_and_new_drops_the_row() {
    let (mut h, _dir) = posted("close");
    window_closed(&mut h);
    open_page(&mut h);
    page_close(&h).click();
    h.run_steps(3);
    assert_eq!(h.state().state.ui_target, UiTarget::None, "Close leaves the Setup home");
    assert!(h.query_by_label(FIND_HINT).is_none(), "the page is gone");
    assert_eq!(word(&h).as_deref(), Some(POSTED), "the row stays");
    h.state_mut().state.pending.push_back(CommandKind::NewDocument);
    h.run_steps(3);
    assert!(h.query_by_label(ROW).is_none(), "a new document has no program row");
}

#[test]
fn find_goes_to_the_next_line_that_holds_the_text_and_wraps() {
    let program = "%\nG00 X0\nG01 X10\nM30\ng01 x20\n%";
    assert_eq!(program_page::find(program, "g01", 0, false), Some(2), "typing finds the first from the cursor");
    assert_eq!(program_page::find(program, "G01", 2, true), Some(4), "Enter finds the next, case aside");
    assert_eq!(program_page::find(program, "G01", 4, true), Some(2), "past the end it wraps");
    assert_eq!(program_page::find(program, "T7", 0, true), None, "a text no line holds");
    assert_eq!(program_page::find(program, "4", 0, false), None, "a number waits for Enter");
    assert_eq!(program_page::find(program, " 4 ", 0, true), Some(3), "line 4, counted from 1");
    assert_eq!(program_page::find(program, "99", 0, true), Some(5), "past the last line: the last line");
    assert_eq!(program_page::find("", "G01", 0, true), None, "an empty program");
}

/// The coordinator's review of 23 Dec: a Klartext program numbers its own
/// blocks, so the listing shows only those and a typed number is a block.
#[test]
fn a_program_with_its_own_block_numbers_finds_by_block() {
    let klartext = "0 BEGIN PGM CAMCRAFT MM\n1 BLK FORM 0.1 Z X-32 Y-32 Z-7\n2 BLK FORM 0.2 X+32 Y+22 Z+22\n3 ; CONFIRM SPINDLE STOPPED\n4 END PGM CAMCRAFT MM";
    assert!(program_page::own_numbers(klartext));
    assert!(!program_page::own_numbers("%\nO0001\nN10 G00 X0\n%"), "an ISO program counts lines");
    assert!(!program_page::own_numbers(""), "an empty program");
    assert!(program_page::own_numbers("12 CYCL DEF 247 DATUM SETTING ~\n  Q339=+1\n13 M137"), "an indented line goes on its block");
    assert_eq!(program_page::find(klartext, "3", 0, true), Some(3), "block 3 is the fourth line");
    assert_eq!(program_page::find(klartext, "0", 2, true), Some(0), "block 0 is the first line");
    assert_eq!(program_page::find(klartext, "9", 0, true), Some(4), "past the last block: the last line");
    assert_eq!(program_page::find(klartext, "CONFIRM", 0, true), Some(3), "a text still finds its line");
}

/// Let the background comparison run until the row has a word again.
fn compared(h: &mut Shell) -> String {
    h.state_mut().state.post_jobs.background = true;
    let since = std::time::Instant::now();
    loop {
        h.state_mut().state.advance_program_check();
        h.run_steps(1);
        let now = word(h).expect("the row");
        if now != program_page::NOT_CHECKED {
            return now;
        }
        assert!(since.elapsed() < std::time::Duration::from_secs(300), "no answer");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// Flow slice 46: after a change that no input of the program sees, the row is
/// "Not checked" until a post of this document, run in the background with
/// nothing written, gives the same text; a different text is "Out of date".
#[test]
fn a_program_is_posted_again_only_when_its_text_is_the_same() {
    let (mut h, dir) = posted("compared");
    window_closed(&mut h);
    let file = std::fs::read(dir.0.join("part.nc")).expect("the file");
    let name = |n: &str| CommandKind::RenameOperation { name: "Contour1".into(), label: n.into() };
    let st = &mut h.state_mut().state;
    st.pending.push_back(name("Outside"));
    st.drain_actions();
    st.pending.push_back(CommandKind::Undo);
    st.drain_actions();
    h.run_steps(2);
    assert_eq!(word(&h).as_deref(), Some(program_page::NOT_CHECKED), "undone, and nobody compared it");
    assert_eq!(count(&h, program_page::NOT_CHECKED), 1, "the word stands on the row, not only in its tooltip");
    assert_eq!(compared(&mut h), POSTED, "the same text");
    assert_eq!(std::fs::read(dir.0.join("part.nc")).expect("the file"), file, "nothing is written");

    // The quick test cannot know each input. A program that is not the text of a
    // post now is out of date also when the quick test sees nothing.
    let st = &mut h.state_mut().state;
    st.post_view.as_mut().and_then(|v| v.record.as_mut()).expect("the record").forge_text();
    st.doc_version += 1;
    h.run_steps(2);
    assert_eq!(word(&h).as_deref(), Some(program_page::NOT_CHECKED));
    assert_eq!(compared(&mut h), OUT_OF_DATE, "another text");
}
