## #655 - Use the SolidCraft UI kit from a pinned git revision

**Permission.** SolidCraft's `LICENSE-BRAND` covers its UI kit
(`crates/ui-kit`), look (`crates/look`) and theme (`crates/theme`). Section
3a requires the maintainers' written permission before another program links
to them. CamCraft asked for that permission in
tangency-labs/solidcraft#15340 (2026-11-12). The NeoTech/Camcraft maintainer
reported the answer on Discord on 2026-11-29:

> "we got OK on using Solidcrafts-UI kit, so we could look at reusing that
> skinning model, should be a complete look n feel essentially"

This entry records that grant as the written permission of `LICENSE-BRAND`
3a. The grant covers use of the kit in CamCraft. It does not cover the
SolidCraft name, logo or app icon (3d): CamCraft does not use them.

**What is used.**

| Item | Source | Licence |
|---|---|---|
| `solidcraft-ui-kit` 0.49.1 | git `https://github.com/tangency-labs/solidcraft`, rev `76270f287431560d5d62555e933b4ca63493c4a4` | `LICENSE-BRAND`, with permission (3a) |
| `solidcraft-theme` 0.49.1 | same rev | `LICENSE-BRAND`, with permission (3a) |
| the kit's other workspace crates (`solidcraft-ui-registry`, `-ui-text`, `-color`, `-viewport`, `-viewport-egui`, `-viewport-gpu`) | same rev, pulled in by the kit | MIT OR Apache-2.0 |
| SolidCraft's vendored solidcore (`solidcore`, `-convert`, `-record`, `-tess`) | same rev, pulled in by the viewport crates; a second copy beside camcraft-kernel's solidcore | Apache-2.0 |
| patched egui 0.37.0 family (`ecolor`, `eframe`, `egui`, `egui-wgpu`, `egui-winit`, `egui_glow`, `emath`, `epaint`, `epaint_default_fonts`) | same rev, SolidCraft's `vendor/egui` | MIT OR Apache-2.0 |
| patched `winit` 0.30.13 | same rev, SolidCraft's `vendor/winit` | Apache-2.0 |
| `egui_dock` 0.22.0 + one patch | `vendor/egui_dock-0.22.0-camcraft/` in this repository | MIT |
| `egui_kittest` 0.37.0 + one patch | `vendor/egui_kittest-0.37.0-camcraft/` in this repository | MIT OR Apache-2.0 |

All SolidCraft items use the same rev. Root `Cargo.toml` takes the egui
family and winit through `[patch.crates-io]` with that git URL and rev. Cargo
finds each package by name in the repository. `crates/ui/Cargo.toml` takes
the kit and the theme. Change the rev in all places in one commit.

**Why a git rev.** The repository is public, so a git dependency gives
contributors, CI runners and the cut runner the same source without a
sibling checkout. `Cargo.lock` records the commit. This replaces the local
path dependencies of #4601 (`../solidcraft/...` and the untracked
`.local-solidcraft/` folder).

**Why two crates are vendored here.** SolidCraft's repository has no
`egui_dock`. It has an `egui_kittest` in `vendor/egui`, but SolidCraft does
not build it, and it does not compile against SolidCraft's patched
`egui-wgpu` (its adapter selector returns `Result<Option<Adapter>, String>`).
So CamCraft keeps each crate as its crates.io archive plus one small patch.
`vendor/README.md` lists them. Each folder has its original licence files,
`camcraft.patch` (the exact diff) and `CAMCRAFT-README.md`. The workspace
excludes `vendor/`.

**Dropped.**

- Path dependencies on a sibling checkout: they do not build on another
  machine.
- A copy of the kit crates into this repository: `LICENSE-BRAND` 3b needs a
  separate permission to distribute the Brand Material, and a copy drifts
  from upstream. The git dependency fetches it from SolidCraft's own
  repository.
- `cargo vendor` of the full dependency closure: large, and the same
  redistribution question.
- A controls-only kit package: the kit has no such feature. The adapter
  stays in `camcraft-ui` (decision 4601).

**Notices.** `assets/ui/LICENSES.md` has the SolidCraft section: the brand
licence notice, the IBM Plex OFL note, and the two vendored crates.

**Cost to change later.** One rev in two manifests and a `cargo update`.
Removal of the kit: drop the two `crates/ui` dependencies and the
`layout/solidcraft.rs` adapter; the native form rows stay as the fallback.
