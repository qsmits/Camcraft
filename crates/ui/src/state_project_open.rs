//! Opening a project and the window title (#6203 split).
//! Provenance: our own app state, moved out of state.rs along its domain seams (#6203).

use super::*;

impl State {
    pub(crate) fn open_project_path(&mut self, path: PathBuf) -> bool {
        if let Some(id) = self.document_for_path(&path) {
            let cancelled = id != self.document_id() && self.post_jobs.busy() && self.post_jobs.stop();
            if self.activate_document(id) {
                self.clear_reason("Open");
                *self.status = if cancelled {
                    format!("project is already open: {} (post cancelled)", path.display())
                } else {
                    format!("project is already open: {}", path.display())
                };
            }
            return false;
        }
        let loaded = new_world();
        // #3608: stamped before the read, so a write during the load asks at the next Save.
        let stamp = camcraft_app::project::DiskStamp::of(&path);
        match project::load_noted(&loaded, &path) {
            Ok(notes) => {
                if !self.adopt_loaded_document(loaded) {
                    return false;
                }
                self.project_path = Some(path.clone());
                self.save_guard.stamp = stamp;
                self.note_recent(camcraft_app::recent::RecentKind::Project, &path);
                // The loaded document is the new clean point (#107).
                self.history.mark_clean();
                self.doc_version += 1;
                // #342: what a migration changed is said, never silent.
                *self.status = if notes.is_empty() {
                    format!("opened {}", path.display())
                } else {
                    format!("opened {} - {}", path.display(), notes.join("; "))
                };
                true
            }
            Err(err) => {
                self.fail("Open", "open failed", format!("{}: {err}", path.display()));
                false
            }
        }
    }

    /// Install a fully loaded replacement (disk or browser bytes, #1613).
    /// User preferences belong to the session (#6893), not to either document.
    pub(super) fn reset_for_open(&mut self, loaded: World) {
        self.guided_tool = None;
        self.reset_document_work();
        self.setups_ui.guide = None;
        self.project_path = None;
        self.project_read_only = false;
        self.hidden_stocks.clear();
        self.hidden_offsets.clear();
        self.shown_setups.clear();
        model::clear_named(&self.world);
        self.history.clear();
        self.post_view = None; // the old document's program is not this one's
        self.post_refusal = None; self.clear_reasons(); // nor its refused post
        self.program_sim = None; // and neither is its stock verdict
        self.field_view = None; // nor its traced stock
        self.field_play = None; // nor its playback
        self.stock_mesh.clear(); // nor the mesh extracted from it
        self.machine_editor = None; // nor a draft over its machine's numbers
        self.post_dialog = None;
        self.post_window = None; // nor a window for a setup of the old document
        self.post_last_dir = None; self.post_last_name = None;
        self.rename_draft = None;
        self.setup_groups.restart();
        self.selection.clear(); self.selection_undo = None; // #6894: ids do not cross worlds
        self.live_approval.new_document(); // #7033: no approval of the old document applies
        self.hole_scan = HoleScan::default();
        self.reset_model_group_view();
        self.browser = solidcraft_ui_kit::browser::BrowserState::default();
        // #3608: the old document's stamp and a held Save are dropped; a
        // desktop open stamps its own file after this.
        self.save_guard = crate::save_guard::SaveGuard::default();
        self.world = loaded;
        // A later command in the same drain must see the session planner.
        self.sync_planner_choice();
        self.forget_closed_document();
        // #1997: the orbit pivot is the new document's part and stock, never
        // the old document's target (the envelope is not in the bounds).
        self.frame_all();
    }

    #[must_use]
    pub fn window_title(&self) -> String {
        let filename = self.project_path.as_ref().and_then(|path| path.file_name());
        // A leading '*' while the document has unsaved changes (#107).
        let mark = if self.history.is_dirty() { "*" } else { "" };
        // #3609: a project open read-only says so.
        let read_only = if self.project_read_only { " (read-only)" } else { "" };
        match filename {
            Some(name) => format!("{mark}CamCraft - {}{read_only}", name.to_string_lossy()),
            None => format!("{mark}CamCraft - Untitled"),
        }
    }
}
