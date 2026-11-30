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
| `solidcraft-ui-kit` 0.49.1 | git `https://github.com/qsmits/solidcraft` (fork of `tangency-labs/solidcraft`), rev `ca7e3ef05fd1962676f236646aea712679d48f25`: upstream `76270f287431560d5d62555e933b4ca63493c4a4` plus two commits (branch `camcraft/kittest-adapter-option`) | `LICENSE-BRAND`, with permission (3a) |
| `solidcraft-theme` 0.49.1 | same rev | `LICENSE-BRAND`, with permission (3a) |
| `solidcraft-look` 0.49.1 (IBM Plex) | same rev | `LICENSE-BRAND`, with permission (3a); the faces OFL 1.1 |
| the kit's other workspace crates (`solidcraft-ui-registry`, `-ui-text`, `-color`, `-viewport`, `-viewport-egui`, `-viewport-gpu`) | same rev, pulled in by the kit | MIT OR Apache-2.0 |
| SolidCraft's vendored solidcore (`solidcore`, `-convert`, `-record`, `-tess`) | same rev, pulled in by the viewport crates; a second copy beside camcraft-kernel's solidcore | Apache-2.0 |
| patched egui 0.37.0 family (`ecolor`, `eframe`, `egui`, `egui-wgpu`, `egui-winit`, `egui_glow`, `emath`, `epaint`, `epaint_default_fonts`, `egui_kittest`) | same rev, SolidCraft's `vendor/egui` | MIT OR Apache-2.0 |
| patched `winit` 0.30.13 | same rev, SolidCraft's `vendor/winit` | Apache-2.0 |
| `egui_dock` 0.22.0 | crates.io, unchanged | MIT |

All SolidCraft items use the same rev. Root `Cargo.toml` takes the egui
family (with `egui_kittest`) and winit through `[patch.crates-io]` with that git URL and rev. Cargo
finds each package by name in the repository. `crates/ui/Cargo.toml` takes
the kit and the theme. Change the rev in all places in one commit.

**Why a git rev.** The repository is public, so a git dependency gives
contributors, CI runners and the cut runner the same source without a
sibling checkout. `Cargo.lock` records the commit. This replaces the local
path dependencies of #4601 (`../solidcraft/...` and the untracked
`.local-solidcraft/` folder).

**The two commits on the fork rev.** The rev is upstream `76270f28` plus
two commits on `qsmits/solidcraft`:

1. `41b75bb8` (`camcraft/number-field-focus-loss`): a `DragValue` that is
   left without typing keeps its exact value (#4603).
2. `ca7e3ef0` (`camcraft/kittest-adapter-option`): `egui_kittest`'s wgpu test
   adapter selector returns `Ok(Some(adapter))`. SolidCraft's patched
   `egui-wgpu` selector returns `Result<Option<Adapter>, String>`, and
   SolidCraft does not build its `egui_kittest` with the `wgpu` feature, so
   upstream does not have this line. Each commit has its entry in SolidCraft's
   `vendor/README.md`.

**No vendored crates here.** CamCraft has no `vendor/` folder. The trial
branch had two (an `egui_dock` and an `egui_kittest` archive, each with one
patch); both are gone:

- `egui_kittest` comes from the fork rev above, like the rest of the egui
  family.
- `egui_dock` is the unchanged crates.io 0.22.0. Its resize handles
  (`Role::Splitter`) have no accessible name, and egui_kittest 0.37 fails a
  test on an unnamed input. Each UI test builds its harness through
  `crates/ui/src/egui_app/test_harness.rs`. That harness turns kittest's
  check off and runs the same check itself, after a settled `run` and before
  a snapshot. It skips only a splitter with the dock's shape: a fraction
  value with the range exactly 0 to 1, an orientation, a step, and the
  Increment, Decrement and SetValue actions. Every other unnamed input fails
  the test (`tests/harness_check.rs` pins an unnamed button and an unnamed
  splitter). A screen reader still reads the dock's handles without a name;
  an upstream change to `egui_dock` can name them later, and then the
  exception goes.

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
licence notice, the IBM Plex OFL note, and the patched egui family with
`egui_kittest`.

**Cost to change later.** One rev in three manifests (root, `crates/ui`,
`crates/ui-kit`) and a `cargo update`.
Removal of the kit: drop the two `crates/ui` dependencies and the
`layout/solidcraft.rs` adapter; the native form rows stay as the fallback.
