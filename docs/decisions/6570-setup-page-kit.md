# #6570: the "This setup" page on the kit

Decided by: worker, from the accepted mockups and the plan of 16 Dec 2026.

- **Chosen:** the rotary and trunnion sections are kit sections with kit `value_row` and `row`; the machine overview is kit value rows (the raw `egui::Grid` of `machine_grid.rs` is gone); the hint lines of the own / document choice are kit notes. The setup column is 600 pt wide (was 520): wider, and a test column would reach into the Properties leaf at 1280 px.
- **Properties:** the setup's Settings page shows the machine and the post as one kit row each, with "Change...". A click opens the window of that choice and queues no command.
- **First steps (#7017 carry-in):** the Machine step of the guide, in the Browser footer and in Properties, has a "Choose machine..." button that opens the Machines window for the active setup. The earlier pin "Properties has no machine button" now reads: both guides have the same button.
- **Kept:** the summary row of the page keeps the label "Library", because tests and the Library page use that word. Load other / Edit / Clear stay as equal buttons (kit buttons already).
- **Pinned by the seam guard:** the two section files and `first_steps.rs` join the "machine" family with no raw egui call.
- **Dropped:** the 520 pt column; the label "Machine file: ..." as one sentence (now a label and a value).
- **Finding:** at 1280 x 720 the last rows of the setup Settings page (Place origin) are under the fold now, because kit rows are 28 pt. The page scrolls. The structural test scrolls each control into view before it checks the pane's edge.
