//! Mirroring the document into the pane drafts, and the operation param edits (#6203 split).
//! Provenance: our own app state, moved out of state.rs along its domain seams (#6203).

use super::*;

impl State {
    /// Refetch the Setup pane's drafts from the world after any document
    /// change (Apply, Undo, Open...). Between bumps the user's in-progress
    /// typing is left alone; a refused command changes nothing, so the
    /// offending values stay visible for correction (Prime Directive).
    pub fn sync_setup_ui(&mut self) {
        // An edit in progress is the user's: it lands first (`setup_commit`).
        if self.ui_synced_doc == self.doc_version || self.stock_ui.edit.is_some() || self.wcs_ui.edited {
            return;
        }
        self.ui_synced_doc = self.doc_version;
        // The drafts mirror the ACTIVE setup's furniture (M3.2 A): with
        // no setups declared this is the legacy `Stock`/`G54` entities,
        // byte for byte; with them, the pane edits where the user works.
        let active = camcraft_app::setup::active(&self.world);
        let stock_name = camcraft_app::setup::stock_entity_name(&self.world, active.as_deref());
        if let Some(entity) = model::find_by_name(&self.world, &stock_name)
            && model::is_stock(&self.world, &entity)
        {
            if let Some(loc) = model::transform_of(&self.world, &entity) {
                self.stock_ui.x = loc.pos.x;
                self.stock_ui.y = loc.pos.y;
                self.stock_ui.z = loc.pos.z;
                // #2576: the whole turn reads back, not only its Z twist.
                (self.stock_ui.axis, self.stock_ui.angles_deg) = stock_axis_of(loc.rot);
            }
            match model::stock_def_of(&self.world, &entity) {
                Some(StockShape::Box { dx, dy, dz }) => {
                    self.stock_ui.shape = 0;
                    self.stock_ui.dx = dx;
                    self.stock_ui.dy = dy;
                    self.stock_ui.dz = dz;
                }
                Some(StockShape::Cylinder { diameter, height }) => {
                    self.stock_ui.shape = 1;
                    self.stock_ui.diameter = diameter;
                    self.stock_ui.height = height;
                }
                Some(StockShape::FromModel { source }) => {
                    self.stock_ui.shape = 2;
                    self.stock_ui.source = source;
                }
                None => {}
            }
        }
        self.sync_stock_room(active.as_deref(), &stock_name);
        let placed =
            camcraft_app::setup::wcs_entity(&self.world, active.as_deref())
                .and_then(|entity| model::transform_of(&self.world, &entity));
        match placed {
            Some(loc) => {
                self.wcs_ui.x = loc.pos.x;
                self.wcs_ui.y = loc.pos.y;
                self.wcs_ui.z = loc.pos.z;
                let (roll, pitch, yaw) = quat_to_euler(loc.rot);
                self.wcs_ui.roll_deg = roll.to_degrees();
                self.wcs_ui.pitch_deg = pitch.to_degrees();
                self.wcs_ui.yaw_deg = yaw.to_degrees();
                self.wcs_ui.placed = true;
            }
            None => {
                // Show zero only when an origin this slot *had* disappeared
                // (undo): stale numbers for a deleted entity are a lie.
                // Typing into a never-placed slot survives other edits.
                if self.wcs_ui.placed {
                    self.wcs_ui.x = 0.0;
                    self.wcs_ui.y = 0.0;
                    self.wcs_ui.z = 0.0;
                    self.wcs_ui.roll_deg = 0.0;
                    self.wcs_ui.pitch_deg = 0.0;
                    self.wcs_ui.yaw_deg = 0.0;
                    self.wcs_ui.placed = false;
                }
            }
        }
        // The Model page's placement draft (M5.2 G) follows the same
        // law as the WCS one: whenever the document moves under the
        // pane - an undo, a sibling command - the world's numbers
        // re-enter the draft for the model actually on screen.
        if let UiTarget::Model(name) = self.pane_target()
            && let Some(entity) = model::find_by_name(&self.world, &name)
            && let Some(loc) = model::transform_of(&self.world, &entity)
        {
            self.model_ui.name = name;
            self.model_ui.x = loc.pos.x;
            self.model_ui.y = loc.pos.y;
            self.model_ui.z = loc.pos.z;
            let (roll, pitch, yaw) = quat_to_euler(loc.rot);
            self.model_ui.roll_deg = roll.to_degrees();
            self.model_ui.pitch_deg = pitch.to_degrees();
            self.model_ui.yaw_deg = yaw.to_degrees();
        }
    }

    /// What the context panes actually edit this frame: the explicit
    /// target while it resolves, else the world selection, else nothing
    /// (the creation forms). Panes and drafts route through this instead
    /// of reading the raw target - a vanished one never leaves them
    /// pointing at a ghost.
    #[must_use]
    pub fn pane_target(&self) -> UiTarget {
        if self.ui_target.resolves_in(&self.world) {
            return self.ui_target.clone();
        }
        match self.selected_operation() {
            Some(name) => UiTarget::Operation(name),
            None => UiTarget::None,
        }
    }

    /// Refetch the Properties pane's draft after any document or selection
    /// change. Since M9.1 the operation page's target is always a real
    /// operation - the "new operation" draft form died with its Type
    /// dropdown and Add footer, creation goes through the ribbon's doors
    /// or the tree - so this only ever mirrors the world into the pane.
    pub fn sync_ops_ui(&mut self) {
        let ident = match self.pane_target() {
            UiTarget::Operation(name) => name,
            _ => String::new(),
        };
        if self.op_synced == (ident.clone(), self.doc_version) {
            return;
        }
        self.op_synced = (ident, self.doc_version);
        let name = self.op_synced.0.clone();
        if name.is_empty() {
            return;
        }
        if let Some(entity) = model::find_by_name(&self.world, &name)
            && let Some(op) = model::operation_of(&self.world, &entity)
        {
            crate::hole_pick::remirror(self, &name, &op);
        }
    }

    /// Arm the Operations page's Apply click: a draft that differs from
    /// the operation queues the edit for the next drain (validated,
    /// undoable, as always); a draft that does not differ changes nothing,
    /// so nothing goes into the history - but the click still answers
    /// through the status strip. Silence on a click reads as a dead
    /// button; this is the same ephemeral-ack pattern the feature picks
    /// use, not a command.
    pub fn apply_operation_params(&mut self, name: &str) {
        let live = model::find_by_name(&self.world, name).and_then(|e| model::operation_of(&self.world, &e));
        let unchanged = live
            .as_ref()
            .is_some_and(|op| op.params == self.op_ui.params && op.area == self.op_ui.area);
        if unchanged {
            *self.status = String::from("parameters already applied - nothing changed");
        } else {
            self.push_param_edit(name, live.is_some_and(|op| op.area != self.op_ui.area));
        }
    }

    /// Queue the page draft as one edit: the plain parameter edit, or -
    /// when the Boundary group moved too - the edit that carries both.
    fn push_param_edit(&mut self, name: &str, area_dirty: bool) {
        let (name, params) = (name.to_string(), self.op_ui.params.clone());
        self.pending.push_back(if area_dirty {
            CommandKind::EditOperationBoundary { name, params, area: self.op_ui.area.clone() }
        } else {
            CommandKind::EditOperationParams { name, params }
        });
    }

    /// Before a run that reads the document (Simulate, Post, Regenerate): queue
    /// the edits of the open operation page, so the run never works with a depth
    /// that the page no longer shows (flow design 10.1). False when the document
    /// would refuse them: the run then does not start, and the status says why.
    /// An edit makes the path stale, and the post holds a stale path.
    pub(crate) fn apply_open_page(&mut self, what: &str) -> bool {
        let UiTarget::Operation(name) = self.pane_target() else { return true };
        if name != self.op_ui.name {
            return true;
        }
        let Some(op) = model::find_by_name(&self.world, &name).and_then(|e| model::operation_of(&self.world, &e)) else { return true };
        let area_dirty = op.area != self.op_ui.area;
        if op.params == self.op_ui.params && !area_dirty {
            return true;
        }
        let refused = crate::feedback::apply_refusal(Some(&op.params), &self.op_ui.params).or_else(|| {
            area_dirty.then(|| operation::area_pick_issue(&self.world, op.setup.as_deref(), &self.op_ui.area, &self.op_ui.params)).flatten()
        });
        if let Some(why) = refused {
            self.refuse(ErrorScope::Operation, format!("{what}: the edits of {name} are not applied - {why}"));
            return false;
        }
        self.push_param_edit(&name, area_dirty);
        true
    }

    /// Arm the Generate click (the pane's button and the menu's item for
    /// the selected operation both route here): a draft that differs from
    /// the operation's committed parameters is applied first - one click,
    /// two honest commands - so the path is never generated from stale
    /// numbers while the panel shows edited ones. A draft that mirrors a
    /// different page (another op's mirror, the new-op form) never flushes
    /// into this operation; it generates the committed parameters alone.
    pub fn generate_operation(&mut self, name: &str) {
        let dirty = name == self.op_ui.name
            && model::find_by_name(&self.world, name)
                .and_then(|e| model::operation_of(&self.world, &e))
                .is_some_and(|op| op.params != self.op_ui.params || op.area != self.op_ui.area);
        let area_dirty = dirty
            && model::find_by_name(&self.world, name)
                .and_then(|e| model::operation_of(&self.world, &e))
                .is_some_and(|op| op.area != self.op_ui.area);
        // A Boundary draft the Apply door would refuse (an open chain in an
        // include / exclude, M11.5 UX) stops here, named, before anything
        // generates from the committed boundary behind the user's back.
        if area_dirty {
            let setup = model::find_by_name(&self.world, name)
                .and_then(|e| model::operation_of(&self.world, &e))
                .and_then(|op| op.setup);
            if let Some(why) =
                operation::area_pick_issue(&self.world, setup.as_deref(), &self.op_ui.area, &self.op_ui.params)
            {
                self.refuse(ErrorScope::Operation, format!("not generated: {why}"));
                return;
            }
        }
        if dirty {
            self.push_param_edit(name, area_dirty);
        }
        self.pending
            .push_back(CommandKind::GenerateOperation(name.to_string()));
    }

    /// Arm the Drill page's "Detect holes" click: recognize against the
    /// operation's source geometry *now* - one pass per click, never per
    /// paint frame - and commit the result as an undoable parameter edit.
    /// The geometry comes from the draft when this pane targets the
    /// operation (what the user sees is what gets stored, so a dirty
    /// draft's other edits ride along and the panel never shows holes the
    /// world does not have); a click aimed at another operation refetches
    /// from the world instead of silently flushing some other pane's
    /// unsaved typing.
    pub fn detect_holes(&mut self, name: &str) {
        let Some(entity) = model::find_by_name(&self.world, name) else {
            self.refuse(
                ErrorScope::Operation,
                format!("no operation named '{name}'"),
            );
            return;
        };
        let Some(op) = model::operation_of(&self.world, &entity) else {
            self.refuse(
                ErrorScope::Operation,
                format!("'{name}' is not an operation"),
            );
            return;
        };
        let draft = name == self.op_ui.name;
        let current = if draft { &self.op_ui.params } else { &op.params };
        // The rule (which list, the turret's radial half, the refusals)
        // lives in the app, shared with the MCP `detect_holes` tool
        // (#312), so a click and an agent store the same holes.
        match operation::detect_holes_for_ui(&self.world, name, current, op.setup.as_deref(), &op.src) {
            Err(why) => self.refuse(ErrorScope::Operation, why),
            Ok(operation::DetectedHoles { params, skipped, undersize, counterbores }) => {
                if draft {
                    self.op_ui.params = params.clone();
                }
                self.pending.push_back(CommandKind::DetectedHoles {
                    name: name.to_string(),
                    params,
                    notes: skipped.into_iter().chain(undersize).chain(counterbores).collect(),
                });
            }
        }
    }
}
