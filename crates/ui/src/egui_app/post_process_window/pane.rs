//! #6571: the view state of the Post process window's Library page: the
//! page, what the user browses by, the selected post, the post list as last
//! read and the rows built from it. View state: never saved, never a command.
//! Flow v2 slice 33: the list holds the scripts of the user's own post
//! folder too ("My posts").
//! Provenance: our own state; no HSMWorks material involved.

use std::path::PathBuf;
use std::sync::Arc;

use camcraft_app::post_library::PostEntry;
use camcraft_app::post_store;
use camcraft_app::posting::FolderScan;

use super::rows;
use crate::egui_app::library_view::Browse;
use crate::egui_app::machines_window::Page;

#[derive(Default)]
pub struct PostPane {
    /// The page that the window shows.
    pub page: Page,
    /// "Change..." was pressed: the host opens the Library for its setup.
    pub ask: bool,
    /// The search, the source filter, the order and the open groups.
    pub browse: Browse,
    /// The selected post, by its id (not by a place in the list: a re-read
    /// can move it).
    pub selected: Option<String>,
    /// "Show all posts" (#6077): the posts that do not match the mounted
    /// machine are in the list too.
    pub show_all: bool,
    /// The post whose row the next frame scrolls into view.
    pub reveal: Option<String>,
    /// The posts as last read; `None` = read them on the next draw.
    pub entries: Option<Arc<Vec<PostEntry>>>,
    /// What `entries` was read for: the folder scans so far, and the posts
    /// of this session. A new scan or a new session post reads again.
    read_for: (u64, Vec<String>),
    /// The rows built from `entries`.
    pub rows: rows::Cache,
    /// The user posts folder: `None` = not resolved yet; `Some(None)` = there
    /// is none. A test points it at a temp folder.
    pub user_dir: Option<Option<PathBuf>>,
    /// The scripts of that folder, and the scan count they were listed for.
    mine: Option<(u64, Vec<PathBuf>)>,
    /// The script files that the document's setups name, and those of them
    /// that are on the disk (a script can be loaded from any folder).
    named: (Vec<String>, Vec<PathBuf>),
    /// The outcome of the last file action.
    pub note: Option<String>,
    /// The script that the Remove question asks about.
    pub remove: Option<(PathBuf, Arc<str>)>,
    /// Text that supplied each row of My posts, kept until the next scan.
    pub(super) scripts: std::collections::HashMap<PathBuf, Arc<str>>,
}

impl PostPane {
    /// The user posts folder, resolved once.
    pub(crate) fn user_dir(&mut self) -> Option<PathBuf> {
        // A test reads no folder of the person who runs it.
        self.user_dir.get_or_insert_with(|| if cfg!(test) { None } else { post_store::user_dir() }).clone()
    }

    /// `scan` with the scripts of the user's own folder. The folder is listed
    /// again only after a re-scan.
    pub(crate) fn with_mine(&mut self, mut scan: FolderScan) -> FolderScan {
        let at = camcraft_app::posting::scan_reads();
        if self.mine.as_ref().is_none_or(|(for_scan, _)| *for_scan != at) {
            let files = self.user_dir().and_then(|dir| post_store::user_files(&dir).ok()).unwrap_or_default();
            self.mine = Some((at, files));
        }
        for path in self.mine.iter().flat_map(|(_, files)| files).chain(&self.named.1) {
            if !scan.extra.iter().any(|(_, p)| p == path) {
                let name = path.file_name().map_or_else(|| path.display().to_string(), |n| n.to_string_lossy().into_owned());
                scan.extra.push((name, path.clone()));
            }
        }
        scan
    }

    /// The posts that the setups use now (`rows::used`): a script file that is
    /// new among them joins the list.
    pub(crate) fn follow(&mut self, used: &[(String, String)]) {
        let files: Vec<String> = used.iter().map(|(id, _)| id).filter(|id| id.to_ascii_lowercase().ends_with(".cps")).cloned().collect();
        if files != self.named.0 {
            let there = files.iter().map(PathBuf::from).filter(|p| p.is_file()).collect();
            self.named = (files, there);
            self.entries = None;
        }
    }

    /// Read the folders and the scripts again (Refresh, and after a file edit).
    pub(crate) fn reread(&mut self) {
        camcraft_app::posting::rescan();
        self.entries = None;
        self.mine = None;
        self.named = Default::default();
    }

    /// The post list, read again only when the folder was scanned again, a
    /// session post came or went, or `entries` was dropped (Refresh).
    pub(crate) fn refresh(&mut self) -> Arc<Vec<PostEntry>> {
        let key = (camcraft_app::posting::scan_reads(), camcraft_app::session_files::post_names());
        if self.entries.is_none() || self.read_for != key {
            let scan = self.with_mine(super::super::post_pick::folder_scan());
            self.scripts.clear();
            self.entries = Some(Arc::new(post_store::library_with_scripts(&scan, |path, text| {
                if path.parent() == self.user_dir.as_ref().and_then(|dir| dir.as_deref()) {
                    self.scripts.insert(path.to_owned(), text.into());
                }
            })));
            self.read_for = key;
        }
        self.entries.clone().unwrap_or_default()
    }

    /// The selected entry.
    pub(crate) fn selected_entry(&self) -> Option<&PostEntry> {
        let id = self.selected.as_deref()?;
        self.entries.as_ref()?.iter().find(|e| e.id == id)
    }
}
