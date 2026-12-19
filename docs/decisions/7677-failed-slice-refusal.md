## #7677 - One refusal per path when a verify slice fails

**What was decided**

Added `Warning::SectionUnjudged { at, z_mm }` (post-blocking, `CheckClass::Unjudged`)
and per-`Rest` tracking of failed model slices (`Rest::failed_slice` and a per-law
`law_failed` latch). When any cut plane or overhead plane read by a section-dependent law
fails to slice, `Rest` records the first `(at, z_mm)` failure, makes low-level
column queries (`island_holds`, `clears`, `surface_before`) fail closed instead of
reading `None` as cleared air, and `verify_bodies_with_prior` runs each
section-dependent law (`section::tangency`, `reach::band_reach`, `kerf_reach`,
`rapids_in_stock`, `plunge_depth`, `thin_stock`) through `run_law` so any law that
touches a failed plane stands down for that path and emits one `SectionUnjudged`
refusal at the end. Updated the `Rest::island_cache` doc comment to match.

**Why**

Previously, `Rest::island_holds` mapped `None` to `false` (no island -> column
cleared), `sample_batch::part_at` mapped `None` to no part, and `reach_slice` mapped
`None` to empty samples, while `section::tangency` emitted a misleading `Gouge` per
move. Reporting one `SectionUnjudged` refusal naming the plane and move and standing
the dependent laws down tells the user what is wrong with the model once and never
interprets a failed slice as material or as air.

**What was considered and dropped**

- Having every reader independently take worst-case fallbacks (`island_holds` = true,
  `part_at` = true, per-move failure warnings). Dropped because an open mesh spanning
  many Z planes floods the report with false `ShankHit` / per-move warnings instead
  of reporting the failed model section once.

**Cost to change later**

Localized to `crates/sim/src/verify/` and the exhaustive `Warning` matches in
`crates/app` and `crates/ui`. Reversing to per-reader worst-case fallbacks only needs
removing `run_law` truncation and `SectionUnjudged`.
