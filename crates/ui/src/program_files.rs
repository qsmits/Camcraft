//! The files that a posted program was made with (flow slice 46): its machine
//! file and its post script. A change of one outside CamCraft moves no document,
//! so each is looked at about once a second while a program shows, as the file
//! of a linked model is (`model_link_watch`). Its text is read again only when
//! its size or its time changed.
//! Provenance: our own code; std file metadata.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use camcraft_app::clock::Instant;

use crate::model_link_watch::INTERVAL;
use crate::state::State;

/// The size and the time of a file; `None`: it is not there.
type Meta = Option<(u64, Option<SystemTime>)>;

/// The files of one program as they were when it was posted.
pub(crate) type Files = Vec<(PathBuf, Option<u64>)>;

#[derive(Default)]
pub(crate) struct Disk {
    next: Option<Instant>,
    now: HashMap<PathBuf, (Meta, Option<u64>)>,
}

fn meta(path: &Path) -> Meta {
    std::fs::metadata(path).ok().map(|m| (m.len(), m.modified().ok()))
}

/// The text of the file, or of the one that was dropped into the session.
fn print(path: &Path) -> Option<u64> {
    let session = || camcraft_app::session_files::read_post(&path.to_string_lossy()).ok().map(String::into_bytes);
    std::fs::read(path).ok().or_else(session).map(|text| crate::program_check::text_print(&text))
}

/// The files as they are now, for a program that was just posted.
pub(crate) fn read(paths: Vec<PathBuf>) -> Files {
    paths.into_iter().map(|p| { let text = print(&p); (p, text) }).collect()
}

impl Disk {
    /// Whether one of `files` is not the one that the program was posted with.
    pub(crate) fn changed(&self, files: &Files) -> bool {
        files.iter().any(|(path, posted)| self.now.get(path).is_some_and(|(_, now)| now != posted))
    }
}

impl Disk {
    /// A post landed: look at its files now, not in a second.
    pub(crate) fn look_now(&mut self) {
        self.next = None;
    }
}

/// The frame timer must come back for the next look.
pub(crate) fn wants_ticks(state: &State) -> bool {
    state.programs().iter().filter_map(|v| v.record.as_ref()).any(|r| !r.files.is_empty())
}

/// Look at the files of the programs when it is time. Returns whether one moved.
pub(crate) fn check(state: &mut State, now: Instant) -> bool {
    if state.post_jobs.programs.disk.next.is_some_and(|t| now < t) || !wants_ticks(state) {
        return false;
    }
    let paths: Vec<PathBuf> = state.programs().iter().filter_map(|v| v.record.as_ref()).flat_map(|r| r.files.iter().map(|(p, _)| p.clone())).collect();
    let disk = &mut state.post_jobs.programs.disk;
    disk.next = now.checked_add(INTERVAL);
    let mut moved = false;
    for path in paths {
        let is = meta(&path);
        if is.is_none() || disk.now.get(&path).is_none_or(|(was, _)| *was != is) {
            let text = print(&path);
            moved |= disk.now.get(&path).map(|(_, t)| *t) != Some(text);
            disk.now.insert(path, (is, text));
        }
    }
    moved
}
