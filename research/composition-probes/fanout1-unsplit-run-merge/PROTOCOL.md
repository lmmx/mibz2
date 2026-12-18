# Frozen Protocol & Kill Rule: Pre-Construction Merging of Unsplit Runs

- **Claim ID:** `decoder-composition--fanout1-unsplit-run-merge`
- **Mechanism:** `fanout1-zero-split-run-pullback-u16-edges`
- **Base `origin/master`:** `4436c674769ec1d356b824c0f74da2a398c7b239`
- **Sources:** `docs/journal/2026-12-17-moonshots/README.md` (rank 4), `docs/journal/2026-12-17-neon-moonshots.md` (#4), `docs/journal/2026-12-17-carbon-moonshots.md` (#3, #4), `docs/journal/2026-12-17-moonshots/claude-moonshots.md` (#7).
- **Status:** Frozen prior to any measurement or timing.

## 1. Research Question

Can pre-construction merging of BWT runs that never split under `LF` — specifically:
1. **M1 (Neon #4 — Fanout-1 zero-split pullback):** absorbing thin runs (`w <= 16`, not containing `p`) whose entire `LF` image falls inside a single eliminated thick strip (`w > 16`), with and without `w >= 2` filtering and dictionary-byte caps;
2. **M2 (Carbon #3 — Exact 1:1 bijective thin-run chain welding):** welding thin runs (`w <= 16`) with exact 1:1 `LF` tunnels (`to_i == from_j && w_i == w_j`, `p not in D_j`) into multi-byte ribbons before construction, with zero added strips in `endpoint.rs`;
3. **M3 (Combined M2 + M1):** 1:1 thin-run welding composed with fanout-1 thick pullback;
4. **M4 (Carbon #3/#4 — Unsplit `w >= 2` contraction):** contracting non-splitting `w >= 2` runs on dense non-Wikidata blocks where `Open(16)` falls back to `Segmented`;

reduce retained rows `m` (testing whether `m < 65,536` enables 16-bit links fitting inside a core's 256 KiB L2 cache), reduce per-block memory, and reduce paid end-to-end BWT-inverse + RLE1 + CRC32 CPU time against `origin/master` (`4436c674`) on Wikidata and non-Wikidata corpora (`rust_src`, `docs_md`) in both `default` and `jcc32` (32-byte branch-aligned) builds?

Also evaluate structural composability with:
- **Session 3:** construction without placeholder pieces or word copying (Neon #5 / Carbon #5)
- **Session 5:** backward last-to-first construction deleting sort queues (Neon #3 / Carbon #2)

## 2. Correctness & Safety Contract

- Prototype lives strictly outside `src/` under `research/composition-probes/fanout1-unsplit-run-merge/`.
- `#![forbid(unsafe_code)]` in the prototype crate (zero new `unsafe` code).
- 100% byte-exact output and CRC-32 parity against `mibz2::decode` on every block of every corpus.
- Exhaustive small-column verification: all binary columns `n <= 8` and ternary columns `n <= 5` across all marks `p`, plus malformed-input rejection checks (invalid `orig_ptr`, bad CRC, truncated stream).

## 3. Measurement Contract

- **Corpora:**
  - `wikidata`: canonical `wikidata.bz2` rebuilt from `origin/bench-data` (`bench/wikidata.json`, SHA-256 `82f65ace...`, 233 Open blocks).
  - `rust_src`: `src/**/*.rs` concatenated and compressed with `bzip2 -9`.
  - `docs_md`: `docs/**/*.md` concatenated and compressed with `bzip2 -9`.
- **Builds:**
  - `default`: `cargo build --release`
  - `jcc32`: `RUSTFLAGS="-C llvm-args=-x86-branches-within-32B-boundaries" cargo build --release`
- **Cost accounting:**
  - Charge 100% of pre-merge/discovery, construction (`Pass1` + induction + wiring), walk/tour, spelling, RLE1, CRC-32, and fresh memory allocation per block.
  - Report: retained rows `m` (`m/n`, % below `65,536`), strips `ns`, bands, unique words, dictionary bytes, edge table bytes (`u16` next vs packed `(u16 next, u16 code)` vs `u32`), total working-set memory per block vs 256 KiB L2 cache, and stage-by-stage + total paid CPU time (`CLOCK_THREAD_CPUTIME_ID`, alternating control/treatment sweeps, `N >= 5`).

## 4. Frozen Kill Rule

The idea is **KILLED (STOP)** — and NO i9 workstation run is registered — if:
1. **Wikidata paid CPU:** No tested unsplit-run merge arm achieves at least **-3.0% paid end-to-end BWT-inverse + RLE1 + CRC32 CPU reduction (`ratio <= 0.970`)** on `wikidata` in **BOTH** `default` and `jcc32` builds; **AND**
2. **Non-Wikidata paid CPU:** No tested unsplit-run merge arm beats shipped `mibz2` (`Segmented` / `Open`) by at least **-10.0% (`ratio <= 0.900`)** on **BOTH** `rust_src` and `docs_md` in **BOTH** `default` and `jcc32` builds with per-block working set `< 256 KiB`.

If (1) clears on Wikidata (in both `default` and `jcc32` builds with `>= 25%` retained-row reduction and median `m < 65,536`), verdict is **CLEARED (Wikidata)** and an i9 run may be registered behind existing queue work. If (1) fails but (2) clears, verdict is **KILLED (Wikidata) / CLEARED (non-Wikidata)**. If both fail, verdict is **KILLED** and NO i9 run is registered.
