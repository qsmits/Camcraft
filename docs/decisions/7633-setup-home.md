## #7633, #7017 - The Setup home: one page for a setup

**Decided.**

- A setup has one Properties page with five fold groups in the order of the work: Machine, Stock, Work zero, Tools, Workholding. It is the page of the setup row and the page for no selection. The "No operation selected" page and the separate pages for the stock, the work zero, the tools and the fixtures go.
- A group hosts the body of the page that it replaces. No command, refusal or check changed with the move.
- What a job needs now and then is behind "Advanced" in its group. The part orientation comes first in "Work zero", because a second setup starts with it.
- At most two groups are open; a third one folds the oldest. A link that names a group (a Browser row, an Issues button) opens that group and scrolls to it. Which groups are open is view state: no undo step, not saved.
- The groups come from a table by machine kind (`setup_home::groups_for`, a match without a rest arm). All kinds share one table now; turning, wire EDM and sheet work can get their own bodies later.
- The setup row in the Browser activates its setup, as each row under it did. The bodies edit the active setup, and a page of another setup would only offer "Make active".
- The page has no Close button: closing it would show the same page.
- The verbs of a setup are in the "Setup actions" menu of the page header. An item that cannot run says why on hover.

**Considered and dropped.** One long page without folds: the work zero alone is taller than a 1366 x 768 window.

**Cost to change.** The table in `setup_home.rs` and the bodies in `setup_home/bodies.rs`.
