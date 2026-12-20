# #6570: the dock Machines tab and the View > Machines row retire

Decided by: worker, from the plan that the owner accepted on 16 Dec 2026 (decision 4 of 11 Dec).

- **Chosen:** the Machines window is the one place for machines. The dock tab, `Panel::Machines`, `PanelsOpen::machines` and the View > Panels row are gone. The Browser doors ("Machines...", the Machine node, the Issues card) are unchanged.
- **Saved layouts:** `Tab::Machines` stays as a retired pane kind, like `Tab::Tools`. A saved setup that holds it loads without it (`workspace::setups::drop_retired`); the card that held only it goes too. The old-form converter is unchanged.
- **Dropped:** the narrow dock form of the Library page is no longer drawn. `library_view::split` keeps its narrow form for the later Post library.
- **Tests:** the dock tests use the AI Chat tab where they only need a second tab. `open_machines` opens the window on the Library page. One new pin: a saved setup with the retired tab loads without it.
