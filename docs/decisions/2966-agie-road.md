## #2966 - the Agie wire road by click: its post, its quality, its refusal (flow slice 52f)

**Decided:**

- `agiecut-classic-2s.mch` names its post (`controller.post`: Agie Wire
  EDM (AgieVision)), as the Sodick, G-EDM and Brother files do. A mount
  selects it unless the user picked a post by hand (#6542); over a hand
  pick the Setup home offers it under the Post row (the Post page's banner
  and "Switch post"). The file still states no condition: the pin "no
  vendor conditions ship" stays.
- The Machine group of the Setup home (and the Post window's Machine line,
  which reads it) shows no tick while the setup's post does not serve the
  machine's kind, also when the machine names no post. Before, a milling
  post on the Sodick ALC400G showed a tick.
- On a setup whose post is the native Agie post and whose machine states no
  condition that requests a native quality, the Tools group of the Setup
  home and the Passes group of the Wire Contour ask: "Choose the quality
  name that you use on your control", with a kit dropdown of the four
  qualities that the post knows. Each entry is the quality name, the Ra it
  requests and its wire, as the post's quality table states them
  (`camcraft_post::agie::Quality::{name, ra, wire}`), plus the one job that
  a measured row holds for (one 20 mm punch, one 40 mm punch, as the user
  guide states). No control menu path is named: no note of ours states one.
- A choice writes the row (the condition id of the quality, role rough,
  wire 0.25 mm, gap `PREVIEW_GAP`) to the machine of this document with the
  existing `EditMachineApply`: one undo step. On the Wire Contour page the
  id also goes into a draft that names no condition.
- After a choice on a shipped machine the page offers "Save this machine
  as your own...", which opens the existing "Save machine as" of the
  Machines window on a copy of the shipped file that holds the conditions
  of the mounted machine. No second save road.
- Another wire machine with no condition says "Add a cutting condition:
  read the offset from the technology table of your control", with a
  button that opens the machine editor, scrolled to its conditions.
- A wire that is not 0.25 mm on the native Agie post is named on the
  Setup home (Tools) and the Wire Contour (Tool) before Generate. The page
  and the job check read one rule (`posting::agie::wire_fits`).
- "Refused - see Issues" in the machine file editor is a link: its hover is
  the reason, and a click opens the Issues card at that row (the card marks
  a row of no operation by its cause). The window still shows the state
  word only (#6300, #7413).

**Why:** the owner's first walk on his own machine met a milling post, a
refusal in file words, and a state word without a way to its reason.

**Dropped:** shipping the quality rows in the machine file (they are the
user's choice, and the pin says no vendor condition ships); a fifth "other"
entry in the dropdown (the post refuses any other id, so the honest road is
the Generic ISO Wire EDM post); a control menu path (no source of ours
states one); the "Save machine as" offer for a user's own machine file (the
page cannot tell cheaply whether the file already holds the row).

**Cost to change later:** the words are constants in
`crates/ui/src/egui_app/agie_ask.rs`; the row and the wire rule are in
`crates/app/src/posting_agie_ask.rs`.
