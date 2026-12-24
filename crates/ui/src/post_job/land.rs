//! What the window shows after a program post (moved from `state.rs`, #7054
//! S3): the status line, the remembered destination, the viewer, or the
//! refusal. The post in the window and the post job both end here, so the
//! two say the same.
//! Provenance: our own page law; no vendor material consulted.

use std::path::PathBuf;

use camcraft_app::posting;

use crate::state::State;

impl State {
    /// The file law's third effect (M1.7b): post, or be refused by name.
    /// Like save/open, the outcome is a status line, not a pane error -
    /// and the gate writes nothing on refusal (posting's own law), so a
    /// refused post leaves both the document and any previous program on
    /// disk exactly as they were.
    /// `result` is the post's own answer, from the window or from the job
    /// (#7054). Returns whether a program went out.
    pub(super) fn show_program_post(&mut self, path: PathBuf, result: Result<Vec<posting::PostedMount>, posting::Refusal>) -> bool {
        // #388: setups on different machines or posts write one file each.
        match result {
            Ok(files) if files.len() > 1 => {
                // A program went out: an earlier refusal no longer
                // describes the document's post (#265).
                self.post_last_dir = path
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(PathBuf::from);
                self.post_last_name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(str::to_owned);
                self.post_refusal = None; self.clear_reason("Post warning");
                self.show_posted_mounts(files);
            }
            Ok(files) => {
                let Some(first) = files.into_iter().next() else { return false };
                self.follow_program_setup(first.mount.setups.first().cloned());
                let (path, posted) = (first.path, first.posted);
                self.post_last_dir = path
                    .parent()
                    .filter(|p| !p.as_os_str().is_empty())
                    .map(PathBuf::from);
                self.post_last_name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .map(str::to_owned);
                // A program went out: an earlier refusal no longer
                // describes the document's post (#265).
                self.post_refusal = None; self.clear_reason("Post warning");
                if !posted.bundle_files.is_empty() {
                    self.post_view = None;
                    *self.status = format!(
                        "Agie Wire EDM job prepared in {} ({} controller files, zero working steps)",
                        path.display(), posted.bundle_files.len()
                    );
                    if let Some(review) = posted.controller_review {
                        self.status.push_str(&format!(" — {review}"));
                    }
                    if let Some(note) = posted.not_judged {
                        self.warn_post(&note);
                    }
                    return true;
                }
                *self.status = format!(
                    "posted {} op(s), {} lines in {} to {}",
                    posted.ops,
                    posted.lines,
                    posting::unit_word(self.units()),
                    path.display()
                );
                // A program the material sim refused to judge posts
                // only on its generator-time verdicts - and says so on
                // the status line, never silently.
                if let Some(line) = &posted.not_judged {
                    self.warn_post(line);
                }
                self.append_post_warnings(posted.warnings.iter().map(String::as_str));
                // The viewer shows what the gate just wrote - text and
                // positions from the same engine run, so highlighting a
                // line highlights the move that line posts.
                let setups = self.program_setups();
                self.take_programs(vec![crate::programs::Written::new(path, posted, setups)], true); // flow slice 28: the post selects the program row
            }
            // A refused post leaves any previous program (file and viewer)
            // exactly as it was - the gate writes nothing on refusal. The
            // reason also goes to its own window (#265), because the
            // status line is overwritten by the next click or command.
            Err(reason) => {
                *self.status = camcraft_app::post_refusal_note::status_line(&reason);
                self.post_refusal = Some(crate::egui_app::post_refusal::PostRefusal::new(self, path, reason));
                return false;
            }
        }
        true
    }

    /// The post of one program (flow slice 47a): the other programs keep their
    /// files and their rows.
    pub(super) fn show_one_program(&mut self, path: PathBuf, result: Result<posting::job::Published, posting::Refusal>) -> bool {
        let file = match result {
            Ok(posting::job::Published::Mounts(files)) => files.into_iter().next(),
            Ok(posting::job::Published::PerOp(..)) => None,
            Err(why) => return self.show_program_post(path, Err(why)),
        };
        let Some(posting::PostedMount { path: file, mount, posted }) = file else { return false };
        self.follow_program_setup(mount.setups.first().cloned());
        self.post_refusal = None;
        self.clear_reason("Post warning");
        *self.status = format!("posted only {}: {} op(s), {} lines to {}", mount.setups.join(" + "), posted.ops, posted.lines, file.display());
        if let Some(line) = &posted.not_judged {
            self.warn_post(line);
        }
        self.append_post_warnings(posted.warnings.iter().map(String::as_str));
        self.take_programs(vec![crate::programs::Written::new(file, posted, mount.setups)], false);
        true
    }
}
