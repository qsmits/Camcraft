# egui_kittest 0.37.0, CamCraft patch

- Upstream: crates.io `egui_kittest` 0.37.0 (https://github.com/emilk/egui).
- Licence: MIT OR Apache-2.0, unchanged (`LICENSE-MIT`, `LICENSE-APACHE`,
  added from the egui repository because the crates.io archive has no
  licence file).
- Patch: `camcraft.patch`, one line in `src/wgpu.rs`.

## Why

CamCraft builds egui-wgpu from SolidCraft's patched egui 0.37.0. In that
egui-wgpu, `NativeAdapterSelectorMethod` returns
`Result<Option<wgpu::Adapter>, String>` (`Ok(None)` means "use the normal
adapter request"). Stock kittest 0.37.0 returns `Result<wgpu::Adapter,
String>` and does not compile against it. The patch adds `.map(Some)` to the
headless adapter selector. The selected adapter is the same.

## Remove when

SolidCraft's vendored egui carries an `egui_kittest` that CamCraft can take
from the same git revision, or the selector type returns to upstream's.
Then delete this folder and its `[patch.crates-io]` line.
