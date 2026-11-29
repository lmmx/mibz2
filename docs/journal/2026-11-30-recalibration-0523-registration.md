# Pre-release §5c worker-count recalibration for v0.5.23 (frozen registration)

**Pinned decoder:** `d025effb6ea7f07034d99a8152d927a91426ffae` (`origin/master`, #1775; post-`v0.5.22` `88178376434fea67bcdb08db1eecc4f73f2ed1f6`)
**Recipe:** `just bench-recalibrate-0523` on branch `bench/recalibrate-0523` (zero changes to `src/`, `Cargo.toml` or `Cargo.lock` relative to `d025effb`; the recipe checks it with `git diff --quiet`)
**Policy:** `docs/RELEASING.md` §3.4, §5c and §5.4; `docs/team/PERFORMANCE-POLICY.md` §2
**Design:** identical to `docs/journal/2026-11-30-recalibration-0522-registration.md` (on `bench/recalibrate-0522`, `d966f73c`; itself 0.5.20's and the 0.5.18 §3 design: same arms, counts, corpora, rounds, settles, Holm families and α), re-pinned. The recipe is `bench-recalibrate-0522` (`d966f73c`) cherry-picked onto `d025effb` with only its name, pin and registration path changed. One mechanical merge: `examples/ab.rs` on master already carried the lazy occupancy arm (`mibz2-occ-N-S`, from #1732); the recipe's identical-behaviour `occ_arm`/`oce_arm` pair and its superset tests are kept and master's duplicate removed (`cargo test --example ab` 33/33). `src/parallel.rs` (the trims) is byte-identical between `91b7d73f` and `d025effb`, so the arms' references are unchanged.

**One input differs from 0.5.22's run:** since #1740 `ab gen`'s text corpus is read from the `v0.5.22` tree in git objects rather than from the checkout's own sources. Both arms of every pair read the same corpus, so the judged ratios are unaffected; absolute text times are not comparable to 0.5.22's bundle.

## 1. Why §5c applies to v0.5.23

`bench/release_preflight.py classify_paths(["src/open.rs", "Cargo.toml"])` puts `src/open.rs` in the worker-cost set, so `requires_recalibration = true`. The one software change since `v0.5.22`:

- `#1775` (`d025effb`): the `<= 80 KiB`/worker bounded-slab four-lane forward emission walk (`src/open/lanes.rs`, `#![forbid(unsafe_code)]`) becomes the default `OpenCells` emission walk, with the XOR walk as fallback when `lanes::fits` is false. It changes the work per block inside every lazy worker on Wikidata-like blocks, not admission or the window. Its C6 i9 bundle (`origin/evidence 22f2d7d6`) measured Wikidata wall `0.919` at 8 workers (CPU `0.900`) and `0.918` at 10.

This is the largest change to a worker's cost since the trims were last moved, so the sweep is required on its merits as well as mechanically.

## 2. Traffic-model prediction (§5c.3, frozen before data)

From `frontier/DECODER.md` (nineteenth, twenty-sixth and twenty-seventh passes; the "no 8-worker tie" explore): before #1775 the shipped i9 Wikidata plans were worker-bound at every count (W/k − S of +78.5 ms at pinned 8T 6/24, +39.6 at pinned 10T 7/28, +19 to +29 at unpinned 10–20T 8/32). The lanes cut W by about 10% (CPU `0.900` at 8W), putting post-lanes k* ≈ 7.2–7.9 (derived), and the bounded slab adds no L3 tax to the scanner (`1950f77f`).

- **Pinned 8 (6/24), pinned 6 (5/20), pinned 4 (eager 3/12):** still worker-bound (k below k*); the trims hold.
- **Pinned 10 (7/28):** near the tie. The 0.5.18–0.5.22 split finding, `8/32` faster on Wikidata (0.906 [0.900, 0.912] in 0.5.22) and slower on text, is predicted to **shrink on Wikidata** (its ratio nearer 1 than 0.906), because an eighth cheaper worker buys less against a scanner it now nearly matches. It stays `A FINDING, NOT ADOPTED` or disappears; it does not become `ADOPTS` (text still loses).
- **Unpinned 8–20 (lazy 8/32):** W/8 now at or below S, so the eighth worker buys little wall. `7/28` may tie `8/32` on Wikidata but is not predicted to beat it under Holm; `9/36`, `9/27` and `10/40..10/80` do not beat it. The trims hold.
- **Unpinned 6, 4 (lazy 6/24, 4/16):** hold.
- **Text and random:** text's lazy plans run Segmented fallback walks as well as the lane walk; the shipped trims are not beaten by more than one step. Random is a guard corpus.

## 3. Decision rule (unchanged from 0.5.22)

- `NOT ADOPTED` (or `A FINDING, NOT ADOPTED`) in both families: the trims stay. Record `preflight_recalibration = completed` at commit `d025effb` with this bundle's evidence commit and SHA-256 in the `v0.5.23` receipt, and the verdict in `CHANGELOG.md` (§5c.4).
- Any `ADOPTS` cell (Holm α 0.025, no primary or guard loss, no RSS violation): the retune of `src/parallel.rs` is a separate C6 trim PR, and `bench-release-preflight` is re-run on the resulting candidate before `v0.5.23` publishes.
- A VOID family is not a pass. Repair the cause and re-run that family under this same rule. Re-scorers use `hold_max` 9 for the pinned family (`2026-11-28-release-0-5-19-recal-rescore.md`).
- **Diagnostic (decides nothing):** system-wide IMC DRAM counters when `kernel.perf_event_paranoid <= 0`.
