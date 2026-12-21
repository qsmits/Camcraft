## #7534 - Operation graph: plain short labels and editable inputs

**Decided.** The maintainer tested the combined graph pane and ordered:
"we need to make the inputs editable now so it affects the operation
generation correctly.. a read only graph is useless for most.. and we need
to make better / shorter labels for stuff.. its not people language". This
slice does both for the 2D Pocket.

### 1. Labels

Each row label is now the name that the Properties panel shows for the
same value ("Stepover", "Top Z", "Plunge feed", "Pass starts at",
"Climb milling"). A label has at most three words and no code sign. The
direction, the node at the other end and the technical detail (ae/D, the
contact angle, "0 is Auto", where to turn a value on) moved into the
hover text (`Port::tip`). Units stand next to each value ("2.5 mm",
"800.0 mm/min", "14.64 %"; inches in an inch document).

The panel labels are plain English literals (`prop_row(ui, "Stepover", ..)`);
the UI does not read `assets/i18n` at run time and no lint asks for a
catalog. The graph follows the same pattern: literals in
`crates/app/src/operation/stage_ports.rs`, the same English words as the
panel, so a later catalog finds one key for both.

Node titles:

| Old | New | Why |
|---|---|---|
| Boundaries | Boundary | The panel's word for the area the pocket clears (singular: one selection). |
| Heights | Heights | Already the panel's tab name. |
| Guides | Passes | "Guides" is kernel language; the stage makes the passes of one level (the panel's Passes tab). |
| Order | Cut order | "Order" alone does not say what is ordered. |
| Load control | Tool load | Says what is checked: the load on the tool. |
| Cuts | Depth cuts | The stage stacks the passes at each depth (Stepdown). |
| Links | Linking | The panel's group name for the moves between cuts. |
| Entry and exit | Entry and exit | Already plain. |

Rows (old "direction from node · data" label -> new label):

| Node | Old | New |
|---|---|---|
| Boundary | Out to Guides · boundary / · loops | Boundary / Outlines |
| Heights | Out to Cuts · levels | Depth range ("20.0 mm to 10.0 mm") |
| Heights | Out to Entry and exit · planes | Safe heights |
| Heights | (new In rows) | Top Z, Bottom Z, Clearance Z, Retract Z |
| Passes | In from operation · tool / strategy | Tool / Strategy |
| Passes | In from operation · stepover | Stepover |
| Passes | In from operation · stock to leave ("wall .., floor ..") | Stock to leave, Floor stock (two rows) |
| Passes | In from operation · pass start | Pass starts at |
| Passes / Cut order | Out to Order · guides | Passes |
| Cut order | In from operation · direction | Climb milling (on / off) |
| Cut order / Tool load | ordered guides | Ordered passes |
| Tool load | In from operation · load limit ("ae/D ..") | Optimal load ("14.64 %"; ae/D in the hover) |
| Tool load / Depth cuts | checked passes | Checked passes |
| Depth cuts | In from operation · stepdown | Stepdown |
| Depth cuts | In from operation · feed ("cut .., plunge ..") | Feed, Plunge feed (two rows) |
| Depth cuts / Linking | cuts | Cuts |
| Linking | In from operation · links ("level .., pass .., max stay-down ..") | Between levels, Between passes, Max stay-down (three rows) |
| Linking / Entry and exit | linked passes | Linked cuts |
| Entry and exit | In from operation · entry ("plunge, helix radius ..") | Entry type, Helix radius (two rows) |
| Entry and exit | In from operation · leads ("arc radius .., sweep ..") | Arc radius, Arc sweep (two rows) |
| Entry and exit | Out to toolpath · toolpath | Toolpath |

Enum values read as the panel's combos read them ("Zigzag", "Offset
rings", "Clearance plane", "Keep down", "Plunge"), never as code names.

### 2. Editable fields

Editable now (each exactly where the panel shows its field for the
operation as it stands):

- Stepover (not with a strategy that steps by load), Stock to leave,
  Floor stock, Pass starts at (combo).
- Climb milling (check box).
- Optimal load (percent; only with a strategy that steps by load).
- Stepdown, Feed, Plunge feed.
- Top Z, Bottom Z, Clearance Z, Retract Z (the offset; the reference
  stays and shows beside the field; Retract Z only while the retract hop
  is on).
- Entry type (combo), Helix radius (only with a Helix entry), Arc radius
  and Arc sweep (only while the horizontal arc entry is on; 0 is Auto).

**The command path.** A row draws the panel's own field
(`fields::num`, `num_feed`, `num_unit`, `fields::numeric::add`,
`combo`), so the commit policy is the panel's: typed text commits on
Enter, Tab or focus loss, Escape drops it, and text that is no finite
number shows "Enter a finite number; previous value kept." at the field.
A committed value makes a copy of the parameters with that one value
(`camcraft_app::operation::stage_edit::write`) and gives the copy to
`EditOperationParams::new`, the check that the panel's Apply runs at the
drain. A refusal shows at the field as "parameters not updated: <reason>",
the drain's words, and nothing is queued. An accepted copy is queued as
`CommandKind::EditOperationParams { name, params }`, the command that the
panel's Apply queues (`State::push_param_edit`). The drain checks again,
executes it as one undo step, bumps `doc_version` (the Properties draft
re-mirrors from the operation) and the command drops the stamp, so the
operation reads changed and its toolpath regenerates as after a panel
edit. There is no second write path: the pane never writes the world.

Why the check runs once at the field: the drain's refusal goes to the
status line, far from the field. The same constructor run at commit time
gives the refusal at the field with the same text, and costs nothing on a
still frame (it runs only on a commit).

**Read-only.** Tool, Strategy, Between levels, Between passes and Max
stay-down (follow-up; the combos carry per-kind rules), the boundary, every
stage output ("not available" until #7536), every wire (no connect or
disconnect), and the node status lines.

**Frame cost.** The rows read the stored operation each frame (string
formatting only, as before). The edit check runs only on a commit.

**Dropped.** A new per-field command (a second write path that the panel
would not share); writing the panel's draft `op_ui.params` and pressing
Apply for the user (an unapplied panel draft of other values would ride
along without the user's word). A graph edit while the panel holds an
unapplied draft re-mirrors that draft from the operation, as an undo does.

**Cost to change.** Another editable value is one `Param` arm in
`stage_edit.rs` and one `when(..)` in `stage_ports.rs`; the field kind
picks the widget.
