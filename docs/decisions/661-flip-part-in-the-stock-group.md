## #661 - Flip part stands in the Stock group (flow slice 45b)

- **Decided.** "Flip part: Over X / Over Y" under "Part turned" in the Stock
  group of the Setup page. It queues the part alignment command that the
  presets under Work zero > Advanced use, about the part centre, so there is
  one stored turn and one undo step for each click.
- **Why:** a second setup starts with turning the part over. The only way to
  it was two folds deep, under the work zero. The turn about Z already stands
  in the Stock group, before the workholding.
- **Also:** a flipped part can still be turned in quarters (it read as a tilt
  and lost the choice). The heights planes are drawn only for the open or
  selected operation of the active setup, and a change of the active setup
  drops a selected operation of the setup that was left.
- **Dropped:** a refit of the vise after a flip. The presets do not do it
  either; the vise is placed after the part is turned.
