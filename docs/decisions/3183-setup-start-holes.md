## #3183 - A setup keeps its start holes (flow slice 51b)

**Decided (several choices, each with its reason and what was dropped):**

1. **A component of its own on the setup entity, not a `SetupDef` field.** `SetupStartHoles` holds
   the list; absent is none. *Why:* `SetupDef` lives in `schema.rs` (over 400 lines) and has
   literal constructors in the loader, `CreateSetup` and `DeleteSetup`; a new field would grow files
   that must not grow and would make `only_setup_holds`' "shared" comparison see the holes as a
   setting. *Dropped:* the field. *Cost:* `DeleteSetup` snapshots and restores the holes itself
   (done here), and the document-copy census carries one more row.
2. **The file key is additive, with no version step.** `start_holes` rides the setup row through a
   `#[serde(flatten)]` struct (`project/setup_wire_dto.rs`), skipped when empty, so a document
   without holes saves byte for byte as before. An older reader drops the key; nothing that it posts
   reads the holes yet, so the drop changes no program. *Dropped:* a version step (unneeded while the
   generator does not read the holes). *Cost:* when a generator starts to read them, that slice must
   decide whether an old reader dropping them is still harmless. *Slice 51 final (51c):* the Setup
   home's Pick stores holes here, but a Wire Contour still takes its start from its own picks, so an
   older build that drops the key posts the same program. A version step is taken only when an older
   build that drops the key would post a different program: the slice that makes a generator thread
   from the setup's holes, not the operation's picks, asks the coordinator for the version number.
3. **The shape holds `made_by` from the start**: `{at: [x, y], made_by?: {op, at: [x, y]}}`. This
   slice stores, validates and reads it back; only slice 50 writes it. MCP `set_start_holes` accepts
   only `at` and refuses `made_by` by name, so no front end writes a tie before its slice exists.
4. **Limits**: each number finite and at most 100000 mm in size, at most 1000 holes, a tie's operation
   name not blank. A list breaking one is refused by the hole's 1-based number at the command and as
   a corrupt file at the open (before the first world write, #7822). *Dropped:* a check that the
   hole lies on the stock (the part frame and the stock can still move after the holes are stated).
5. **Two MCP tools**, `set_start_holes` and `get_start_holes`, rather than a new key in `get_job`,
   so `get_job`'s answer stays as it was.

**The tie to a drilled hole (flow slice 50).** A start hole can name the hole of
a Drill operation in an earlier setup that makes it. The tie is read from the
operation as it stands: a rename keeps it (it names the key), a copy of the
operation makes no start hole, and an undo of a deletion makes it whole again. A
tie whose operation is gone, suppressed, without a toolpath, no drill any more,
after the wire setup, or without a hole through the part at that point is broken
and said by name. It never moves to another hole. A wire that starts at a tied
hole is held at the post while the tie is broken, or when the wire does not go
through the hole. A program that is not posted holds nothing.

Only Drill makes a source for now. A bore or a milled hole can follow in
`start_hole_tie::drilled`. A tilted drilling makes none.

**Delta (final review B4 and S2): a turned setup, in this version.** A
start hole is stored in the part frame. Every reader now takes it
through one conversion (`start_hole_tie::in_setup`, the setup alignment
forward) before it filters by the profile, names the hole or copies it
into a start; a click that adds a start hole in the viewport is read
back into the part frame before it is stored; MCP's get_start_holes
shows each hole's point in the setup (`in_setup`). A hole of the top
face of a part that stands on its side in the setup is no start, said by
its number on the Start row.

Chosen for this version: in a setup that turns or flips the part, a
drilled (tied) start hole is not taken - CamCraft cannot yet keep such a
start on its hole if the setup is turned again later, because the
operation carries no identity of the hole it was taken from. The Start
row says which hole, that CamCraft cannot yet place it in a turned
setup, where it stands there, and what to do: type the start as your
own, or use a setup that does not turn the part. A start typed at that
place is not caught (the threading check still finds the drilled hole
under it). The old silent road - a start taken before the part was
turned, generated again after - is refused by name at Generate's verify
and at the post, in the same words: the start stands on the hole's part
numbers, not where the hole stands now.

Dropped for now: an identity key in the Wire Contour's parameters. The
MCP pin (every WireContourDto key listed and named in the MCP skill)
would need the skill file, a process file; the identity is no wire
parameter either. The next round keeps it on the operation's record
(saved, copied with Duplicate, one undo step, kept by an edit that keeps
the start point). Until then, a tie lost in a setup that does not turn
the part (the drilling deleted, moved or made smaller) is refused by
name while the start hole still names it; once that start hole is
cleared too, the start is a free start with no hole under it, and the
program posts without a word (pinned in wire_review).

S2: drawing the Geometry group writes no start. A start goes in at a
choice only: at the event of a choice on the page (the profile picked,
or the side changed, away from what is stored) the one fitting hole, or
for a punch with none the start from the stock's edge, goes in with that
same edit (one undo step); the hole list, "Take start hole N" and "Start
from the stock's edge" on the Start row are choices. Revert, a reopened
group and a hole added later write nothing; a cleared start (Automatic)
stays clear. Generate with no start refuses as before.

**Delta: a start in solid steel is a Review row.** A closed cut's start
that lies inside the stock (not on its edge) and on no known hole gets
one Review row in Issues, in MCP's verify and in the post gate's
warnings: "<op>: no start hole is known at X.. Y..: make sure that it is
drilled". The post still writes: CamCraft does not know every hole in
the shop's blank. Known: a start hole of the setup (tied or set by hand,
where it stands there), an earlier drilled hole wider than the wire
(where the drill plunged, placed in the setup), or a hole of the part
model (inside one of its outlines, in no steel of it). Nothing new is
said without a stated stock, for a start outside the stock or on its
edge, or for an open run. It replaces the note about a start on no tied
hole, and the lost-tie case above now has the row.

**Delta (second read of the final review).**
- *A symmetric pair.* The start check first asks whether any placed hole
  stands exactly under the start; only when none does is the start read
  as an old place (taken before the turn). Two holes at part X10 Y5 and
  X-10 Y-5 in a setup turned 180: the right typed point is accepted.
- *Holes saved by the earlier test version.* That version stored an
  untied hole picked in a turned setup in the setup's X Y. Every untied
  record now carries `"part_frame": true`. On load, an untied hole
  without the mark in a setup that turns or flips the part is not used
  by the defaults, does not count as a passage, and stands for review by
  name ("start hole N was saved by an earlier test version: set its
  place again"); in a setup that does not turn the part the two frames
  are one, so it is used and marked at the next save. Tied holes come
  from the drilling and are not touched. No project version change; an
  older version ignores the key and reads the point as before.
- *One law for the passage and the footprint*
  (`operation/wire_verify_passage.rs`), read by the start check, the tab
  law and the threading words: a passage is clear for the wire's radius
  plus 0.02 mm over the whole plate (a through drilling wide enough, a
  start hole set by hand at its very point, or a model opening clear at
  every judged height); a blind hole, a spot, a start on a hole's wall or
  an opening at one height only is no passage, and the start's Review row
  stays. A drilling takes the drill's cone to the depth it reached, its
  widest section carried through the plate, rounded up 0.001 mm; a depth
  or a point angle not known takes the full diameter. A 2 mm spot of the
  8 mm drill at X0 Y-14.05 now takes a 2 mm cone: the 2.7 mm of steel to
  the tab's kerf is read as there, and the tab holds. A cross drilling
  (plunges in X or Y) is named as not placed, and a tabbed cut beside it
  is not certified. A start is outside the stock only when the wire and
  its margin are; one between (X-30.01 at an edge at X-30) is a Review
  row ("the wire touches the edge of the plate") and gets no edge words.
- A fixed-seed property test (through, blind, spot and hand-set holes,
  setups turned 0, 90, 180, 270 and flipped, a start on and beside each)
  checks the start law against its own small calculation of the passage.
- *The Start row's lines agree.* The line "no start hole of Setup2
  stands inside the profile" is said only when it is true: not when the
  row names a drilled hole on that side to type (a turned setup), nor
  when a hole of the setup cannot be placed (on its side, or saved
  before the mark). A drilled hole named for typing is one on the
  threading side of this cut.

**Delta (third read of the final review).**
- *F6, an unregistered opposite hole.* Before the old-place test, the
  start check asks whether a DRILLED passage stands at the start (an
  earlier drilling that goes through, clear for the wire and the margin):
  then it is a real hole, registered or not. Only the drilled part of the
  passage law is asked: a modeled opening is what this cut makes, and
  would let a stale start through.
- *R6, depth and breakthrough.* A drilling goes through only when its
  full diameter goes through the stock that the WIRE setup cuts, in that
  setup's frame (a turn or flip between the setups included) - and through
  the part, as before, so no tie, default or row reads looser. A blank
  with steel left under the drill's point is not gone through. A spot's
  depth is read from the material's top at the drilling (the entry
  surface of the hole it drills: its own list, else the holes of its
  source), not from the box of all parts nor from its R plane; not
  known, the full diameter is taken. A part on its side in the wire
  setup keeps B4's own words (no start of its top face). Dropped: the
  operation's Top height (it is the R plane, a gap above the steel).
- *The opening this cut makes is no passage.* An opening of the part
  model is a passage only when it is another opening than this
  operation's profile (compared by geometry: an opening that overlaps the
  profile by 90 % both ways is this cut's). A start in the opening being
  cut, with nothing drilled or registered, is a Review row; the post
  still writes. A start where an earlier wire cut already took the piece
  out (a finish after the rough) is in the air: known. The die-pair test
  that counted the opening being cut as known had the wrong expectation;
  it now expects the row for DieL and DieR. Dropped: telling the
  opening by the pick (an edge, a chain or a whole body pick read the
  same opening three ways).
- The fixed-seed property test also takes an unregistered opposite hole
  and a blank 4 mm under the part in each turn; the taller second part
  is pinned unturned (the reach is read in the drilling setup, the same
  for each wire turn).
- *A way through (walk road s-b4).* A drilled hole is a way through for
  the wire when, at every height of the stock the wire setup cuts (and of
  the part), its real section - the cone of the drill's point included -
  leaves the wire's radius and 0.02 mm; a wire off the hole's axis needs
  that much more. The full diameter is no longer asked at the far face: a
  drill whose point passes the stock's bottom by 1.4 mm (an 8 mm hole about
  4.6 mm wide there) is offered. The wire judged on the Setup page before
  a wire cut is the largest wire of the machine, else 0.3 mm, and the
  words say which. A hole drilled through the part that is no way through
  is said on the Start holes row with what helps ("ends 1.400 mm above the
  bottom - drill at least ... deeper", "leaves only 0.100 mm for the wire
  at the bottom"); a blind hole of the part says nothing. The tab and the
  clear-plate checks keep the safe side: the full diameter is taken out.
  Dropped: the full diameter through the stock (refused the normal job
  with no word).
