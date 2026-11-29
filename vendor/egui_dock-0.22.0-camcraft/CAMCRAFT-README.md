# egui_dock 0.22.0, CamCraft patch

- Upstream: crates.io `egui_dock` 0.22.0 (https://github.com/Adanos020/egui_dock).
- Licence: MIT, unchanged (`LICENSE`, copyright Adam Gąsior).
- Patch: `camcraft.patch`, one file:
  `src/widgets/dock_area/show/separator.rs`.

## Why

egui 0.37's `egui_kittest` fails a test when a widget has no accessible
name. The dock's resize handles (AccessKit splitters) have no label in
0.22.0. The patch gives each handle a label:

- "Resize side-by-side dock panels" / "Resize stacked dock panels" on the
  main surface;
- "Resize side-by-side floating panels" / "Resize stacked floating panels"
  in a floating window.

No other behaviour changes.

## Remove when

An `egui_dock` release names its resize handles, or the CamCraft test
harness gives the names itself. Then delete this folder and its
`[patch.crates-io]` line.
