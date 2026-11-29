# vendor/

Third-party crates that CamCraft builds with a small local change. Each
folder is the unchanged crates.io archive of the named version, plus one
patch. Root `Cargo.toml` points `[patch.crates-io]` at these folders. The
workspace excludes `vendor/`, so CamCraft's lints and gates do not run on
this code.

| Folder | Upstream | Licence | Change |
|---|---|---|---|
| `egui_dock-0.22.0-camcraft/` | crates.io `egui_dock` 0.22.0 | MIT (`LICENSE`) | the dock resize handles get accessible names |
| `egui_kittest-0.37.0-camcraft/` | crates.io `egui_kittest` 0.37.0 | MIT OR Apache-2.0 (`LICENSE-MIT`, `LICENSE-APACHE`) | the test adapter selector matches the patched egui-wgpu |

Each folder holds:

- `camcraft.patch`: the exact diff against the crates.io archive
  (`patch -p1 < camcraft.patch` in an unpacked archive gives this tree);
- `CAMCRAFT-README.md`: why the change is necessary and when to remove it.

The patched egui family (ecolor, eframe, egui, egui-wgpu, egui-winit,
egui_glow, emath, epaint, epaint_default_fonts) and winit are not here. They
come from SolidCraft's own `vendor/` tree through a git dependency pinned to
one revision (see `docs/decisions/655-solidcraft-ui-kit.md`).

To update a crate: unpack the new crates.io version, apply `camcraft.patch`
(or drop the folder if upstream has the change), regenerate the patch, and
change the folder name and the `[patch.crates-io]` path.
