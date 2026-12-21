## #6762 part 2 - Rotary Guided: the tangential lead-in and lead-out

Part 1a (#6770) put the shared lead in the motion kernel: the law
(`multiaxis::rotary_lead`), the emitter's planner and poster
(`rotary_flow_emit/lead.rs`) and the driver (`rotary_lead_drive::Leads`).
This part wires Rotary Guided to it and plumbs the option through the
operation.

**What was decided**

1. **The same lead as Rotary Flow.** `RotaryGuidedParams::pass_lead` and
   `OpParams::RotaryGuided::pass_lead` take `RotaryLead { None, Tangential
   { radius } }`; `None` is the default. The law is #6770's: a half circle
   of `radius`, tangent to the pass at the join, in the plane of the pass
   travel at the join and the station radial (the tool axis) there. The
   tool holds the pass's start pose through a lead-in and its end pose
   through a lead-out, so the rotary does not turn during a lead.
2. **Where a lead applies.** Where a Lift hop joins a pass, as in the
   issue: the opening onto the first pass, every retract and index-and-
   plunge between passes in `OneWay` and `BothWays`, the Lift link of an
   air split or of a radial-band re-entry, a `Spiral` end link that cannot
   stay in the cut and takes the Lift hop, and the exit feed to clearance
   off the last pass. A `Spiral` end link that stays in the cut takes no
   lead: it is posted as before and the driver never sees it. The kernel
   routes these joins through `Leads` (`open`, `retract`, `link`, `pass`);
   with the lead off every call is the emitter call it replaced.
3. **Each lead is proven, or not written.** `Emitter::plan_in` /
   `plan_out` read every lead before it is posted: it must stay at or under
   the hop cylinder, and the whole chain (the approach or the rise, the
   chords, the first pass chord) must pass the swept-ball law
   `prove_path` reads. Rotary Guided adds one read Rotary Flow does not
   take yet: **the tool column.** The tool above each lead point, along
   the pose it holds, out past the hop cylinder by the ball radius, must
   keep its own radius off the part, band by band: the ball's radius up
   the flute length, the shank's (`shank_d / 2`) above it, the holder's
   (`holder_d / 2`) above the shank length (`rotary_lead::Body`). Each
   band is read as a capsule about its stretch of the axis, which holds
   the band's cylinder, so the read can refuse a lead that would have
   cleared (a short flute under a wide shank) but never pass one that
   does not. It is read at the chord ends; between them the miss is the
   chord's sagitta, within the chord budget. A radial plunge rides its own column, which `prove_path`
   reads; a lead does not, and the ball-only read cannot see a face that
   overhangs the lead (a flange, a fixture lug, the far side of a step
   the pass stopped before). A lead that fails any read is not written:
   the pass keeps its plunge or its lift, and a note names the pass and
   the reason ("Rotary Guided: pass 3 keeps its lift - the tangential
   lead-out is not written: ..."). A last note counts the leads written.
   `prove_path` still reads the whole program after.
4. **Pass names.** A Guided pass is split by air and by the radial band
   into stretches; the notes name the pass by its number in the family
   (`Leads::at_pass`), so every stretch of pass 3 is "pass 3".
5. **Guided's own laws are kept.** Its radial-only pose refusal (lead and
   lag both refused) stands, so the lead/lag-XOR-lateral-shift rule of
   #7362 holds here trivially: the only pose offset Guided takes is the
   lateral shift, and the lead holds whatever pose the emitter states at
   the join, shifted or not. The #7176 end stops are unchanged: a pass
   still stops before a steep end face, and its lead-out, which bulges
   `radius` on past the stop, must pass the ball and the shank reads; a
   lead that would reach the face falls back with a note. Under twisting
   guides the pass travel at the join turns about the axis; the circle
   lies in that travel's plane, so it stays tangent to the pass, and the
   pose is still the join's.
6. **The leads read the model, not the stock.** At an air split, a band
   clip or a pass stop, a lead swings up to `radius` past the stretch's
   end into ground the model calls air. Where that ground is still stock
   (a hole or slot not yet roughed), the lead feeds through it sideways at
   feed, as the radial plunge would; it is a feed move, not a gouge of the
   part.
7. **Off is bit for bit.** Lead off writes no lead move and no lead note.
   The file key `pass_lead` (`{"tangential": {"radius": r}}`) is written
   only when a lead is on (absent = off, no version step), so every older
   project loads and resaves byte-identical. The edit stamp adds bytes only
   when a lead is on. Goldens and the example catalog do not change.
8. **Doors.** The kernel (`RotaryLead::validate`), the command doors and
   the file loader (`OpParams::stored_refusal`) refuse a radius that is not
   finite or not above 0 by name. MCP `add_operation` / `edit_operation`
   take the file key through the generic params patch; `null` turns the
   lead off.
9. **Page.** Rotary Guided gets the Lead in / Lead out tab: a "Tangential
   lead" group armed by its checkbox, with the radius row. Arming seeds
   2 mm.

**Why**

The issue asks for one lead law on both rotary pass kinds; #6770 built it
to be shared, so Guided takes it unchanged and adds only what its own
geometry needs. The shank column is that addition: Guided passes stop
before steep end faces and split around air, so a lead can stand beside a
face a radial plunge never meets.

**Dropped**

- Applying the shank column to Rotary Flow in this PR: Flow's lead is not
  on the operation yet (part 1b), and #7362 / #7385 are in trains on the
  same emitter. It is a one-flag change (`LeadRead::column`); proposed for
  part 1b.
- A lead on a `Spiral` end link that stays in the cut: it never lifts, so
  there is no plunge to replace.
- Refusing the program when a lead fails: the issue asks for the fallback
  with a note.

**Cost of a change later**

The column read is one `Option<Body>` on `LeadRead`; turning it on for Flow changes
only lead-on Flow programs. Another lead kind is one `RotaryLead` arm and
one file tag.

Provenance: our own design on the #6770 lead law (the 2D tangential lead
of this codebase set into the rotary pass plane); no vendor material
consulted. Clean-Room Protocol.
