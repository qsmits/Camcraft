## #5000 - Machine page: cap the Library combo at its cell width

**Decided.** The Library combo of the Machine page takes the width that is
left in its grid cell after the Refresh button
(`ComboBox::width(ui.available_width())`). It truncates a longer label
(`ComboBox::truncate()`). The full label is the hover text of the combo.
The AccessKit value of the combo stays the full label.

**Why.** In egui 0.36 `ComboBox::width` is a minimum, not a maximum. The
combo had no cap, so its width was the width of its selected text. In the
right-to-left row, a wide combo moved the content rectangle to the left,
out of the Properties pane, and each row under it used that rectangle.
With the width set to the cell width and truncation on, the combo is
exactly the cell width, for a short or a long label.

**Dropped.**
- Wrap the label on two or more lines (`ComboBox::wrap()`). A refused
  file label can be long, and the page has little height (#2105).
- Shorten `library_label` itself. Other surfaces (the guided setup and
  the list of the combo) use the full words.
- A fixed pixel width (`CTRL_W`). It does not follow the pane width.

**Cost to change.** One call in `machine_page::library_row`. The pin test
`a_long_library_label_keeps_the_machine_page_rows_inside_the_pane` reads
the row rectangles, not a pixel width.
