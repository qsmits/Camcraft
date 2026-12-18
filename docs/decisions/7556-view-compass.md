## #7556 - View compass: Home goes home, a true isometric angle, the turn-around button, eased view changes

**Decided:**

1. **One isometric angle everywhere.** `view_frame::ISO_YAW` (-45 degrees) and `ISO_PITCH`
   (atan(1/sqrt 2) = 35.26 degrees) replace the old -0.9 / 0.5 rad in `Camera::default`,
   `Camera::frame`, `ViewFrame::Mill.home()` and `actions::view_iso`. *Why:* Fit (`FrameAll`) and a
   machine change already landed on the same house angle; if only `view_iso` moved, Fit and Isometric
   would disagree. *Dropped:* changing only `view_iso` (two "house" angles). Left as they were: the
   tool preview (`tool_model_view`, its own small view) and the headless seeded proof camera.
2. **Home is `actions::view_home`: isometric, then fit.** It is one function in `actions.rs` next to
   `view_iso`; the compass Home calls it, and the Home key of #7555 can call the same function. The
   Fit key and button stay `frame_all`.
3. **The turn-around button shows** (label "Turn around", the kit's own wording) and turns the yaw by
   half a turn about the up axis of the orbit frame, at the same pitch and distance. Two clicks are no
   change. It is camera state, like every other view move: no command, no undo.
4. **View changes ease, in the real window only.** `view_anim::begin` records the camera before an
   action moves it; the action still sets the final camera at once; the viewport frame calls
   `view_anim::step`, which (after the queued commands ran, Fit is one) replays the move from the old
   camera over 0.2, 0.4 or 0.7 s with a cubic in-out curve, yaw the short way round, the distance by
   its logarithm. Only `shell_window` sets `view_anim.live`: tests, MCP and the headless render never
   see a frame in between. *Dropped:* animating inside `State::frame_all` (it also runs on import and
   open, which must jump) and a camera field "target" that the renderer would read (every reader of
   `state.cam` would have to learn it).
5. **A second change starts where the camera is; the user stops the run.** `begin` takes the current
   (eased) camera. Every frame, a camera that is not the one the run wrote last (an orbit, pan, zoom, a
   frame change of the machine, an import) ends the run where the camera stands.
6. **The setting lives in `view.json`** (`animate_views`, default true; `view_anim_speed`, Slow,
   Normal, Fast, default Normal) with the other view settings; an old file has neither key and loads
   as on at normal speed, an unknown speed word is Normal. The rows are on the Settings window's
   Graphics page (kit checkbox and kit segmented control, as the other rows there); Cancel puts them
   back, "Restore page defaults" sets on and Normal. *Dropped:* a new "Navigation" page (SolidCraft's
   place for it): it needs a page icon and a section of its own, and there is no other navigation
   setting here yet. *Cost to change:* moving two rows.

**Second action:** a compass click during a run starts from the camera of that moment
(`a_second_change_during_a_run_starts_from_where_the_camera_is`); Fit during a simulation leaves the
playhead alone (`fit_during_a_simulation_leaves_the_playhead_alone`); undo has nothing to undo
(`undo_has_nothing_to_undo_for_a_view_change`); the run reads no window size, so a resize during a run
changes nothing; the camera is not in the project file, so save and open, patterns and setups do not meet
it; light and dark use the same widget, with a picture of each.
