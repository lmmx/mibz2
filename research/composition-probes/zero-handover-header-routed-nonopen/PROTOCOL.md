# Pre-Data Protocol: `decoder-composition--zero-handover-header-routed-nonopen`

- **Investigation ID:** `decoder-composition--zero-handover-header-routed-nonopen`
- **Programme:** `decoder-composition`
- **Base commit (`origin/master`):** `cf19d5d62a0558e5f946f142367d1971f27d6026`
- **Session:** `ef408a6d3ec6`
- **Branch:** `research/zero-handover-header-routed-nonopen`
- **Draws on (provenance):**
  - `research/composition-probes/denser-anchor-quadspell-cycle-pool@cf19d5d62a0558e5f946f142367d1971f27d6026` (`#2391`)
  - `research/composition-probes/zero-handover-high-concurrency-pipeline@cf19d5d62a0558e5f946f142367d1971f27d6026` (`#2436`)
  - `research/composition-probes/zero-outq-forward-dense-anchor@cf19d5d62a0558e5f946f142367d1971f27d6026` (`#2440`)
  - Physical i9-10900K evidence: `#2422` (`origin/evidence:composition-transfer/run-20261203T010743Z.tar.gz`), `bench-forward-slot4-transfer` (`73510938`), `fallback-walk-footprint` (`text-walk-l3`/`text-walk-snoop`), and cooperative lifecycle (`bench/cooperative/LIFECYCLE.md`).
- **Frozen date:** 2026-12-04 (before any timing or census measurements)

---

## 1. Research Question & Physical Motivation

Physical i9-10900K transfer `#2422` established that `#2391` (`da:ov:V2`, zero-handover SWAR parallel block discovery + fused Open `CO-L1RC`) beats shipped `BzReader` on real Wikidata x4 at `1T` (`1,058.8 vs 1,288.9 ms`, `-17.9%`) and `4T` (`290.4 vs 311.0 ms`, `-6.6%`) while eliminating production's `~140 ms` (`5.99 GB/s`) serial Huffman scanner ceiling on the path toward `10 GB/s` (`83.9 ms`), yet failed physical transfer because of:
1. 8T–12T pool collapse (diagnosed and repaired by `#2436`'s L3-bounded `cap8` + `SegGate` pool, now queued in PR `#2456`); and
2. **A fatal `+47%` 1T / `+11%..+22%` 4–12T `text` veto**, which `#2436`'s external `M1` (`ColumnDirectPrefetched`) reduced by only `-3.4%` (`128.0 vs 91.0 ms` shipped `BzReader`, still `+40.7%` slower at 1T).

Source inspection of `#2436`'s `LeanFusedWorker::decode_block` and `mibz2`'s public API exposes three concrete causes of that `+40.7%` `text` penalty:
1. **Eager `OutQ16` `memset(0)` before route classification:** `self.open.stream_parts(out, bound)` calls `out.resize(bound + 16, 0)` (`900 KiB`) on *every* block before `read_item_fused` even parses the block header — wasting `900 KiB` of zeroing on 100% of Non-Open blocks.
2. **Double-materialisation (`V2MaximalSink` -> `expand_maxruns_to_ll` -> scalar `bwt::build`):** For `est_syms < 42%` (`10/14` `text` blocks), `#2436` still buffers `v2.maximal`, expands to `900 KiB` `ll`, and builds `3.6 MiB` `TVector` via scalar `bwt::build(&ll)`.
3. **Unused public AVX2 `Runs` -> `TVector` pipeline:** `mibz2` publicly exports `Bits::at`, `block::read_item_with_scratch`, `runs::takes_runs`, `runs::front`, `runs::fill`, `mtf::mtf`, and `bwt::Segmented::invert_runs` (`#![forbid(unsafe_code)]` callers can invoke the exact production BMI2 Huffman + AVX2 `vptest` MTF + AVX2 `runs::fill` -> `TVector` + 32-lane hardware-prefetched `walk_segments_room` pipeline directly at any SWAR-discovered block bit offset, with zero `ll: Vec<u8>` and zero serial scanner).

**Question:** Can two composable zero-unsafe mechanisms —
- **M1 (`header-mass-prehuff-nonopen-route`):** Lightweight pre-Huffman bzip2 block-header classification (inspecting `orig_ptr`, `n_in_use`, `n_groups`, `n_selectors`, and selector-weighted `RUNA`/`RUNB` code-length mass before decoding any Huffman symbol) that routes Non-Open blocks inside zero-handover workers directly to `mibz2::block::read_item_with_scratch -> runs::front -> Segmented::invert_runs` (when `takes_runs`) or `mtf -> Segmented::invert_in_place` (when `!takes_runs`), with zero `out.resize` before route decision and zero `V2MaximalSink`/`ll` overhead; and
- **M2 (`zero-handover-seggate-dual-route-pool`):** L3-bounded `cap8` + `SegGate` LIFO zero-handover worker pool unifying deferred-init/zero-memset Open (`#2391` `V2_a32_k12_{inllong,dual2inl}` + `#2440` `V6c` no-clear recycled slot retention) with parallel header-routed Non-Open blocks —
cure `#2422`/`#2436`'s `+41%..+47%` `text` 1T regression to `<= 1.03x` shipped `BzReader` (and beat shipped `BzReader` at multi-thread `text` by breaking the serial scanner), while preserving `233/233` real `wikidata.bz2` Open blocks, `<= 0.80x` shipped Wikidata 1T CPU, zero guard regressions, and L3-bounded parallel RSS?

---

## 2. Safety, Exactness & Build Contract (Rule 0 — Mandatory)

- **Safety:** `#![forbid(unsafe_code)]` across the entire standalone crate (`src/{lib,header_route,worker,pool,main}.rs`). Zero edits to production `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.
- **Matched production profile:** `[profile.release]` matches root `Cargo.toml` (`opt-level = 3`, `codegen-units = 1`, `lto = "fat"`, `debug = "line-tables-only"`), correcting the missing `fat LTO` constraint flagged in `zero-outq-forward-dense-anchor/PHYSICAL-READBACK.md`.
- **Exactness:**
  - 100% byte-exact SHA-256 parity vs `mibz2::BzReader` across all 13 corpora (`wikidata.bz2` 431 blocks / 209.7 MB, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; `ab gen` `text`, `records`, `random`, `runs`, `pattern`, `onebyte`; `#2392` `keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn`, `repo_docs_md`, `repo_src_rs`), multi-stream concatenations, and synthetic edge cases (empty block, single-byte block, `alpha=258`, false block magic, chimeric block).
  - Exact `14/14` malformed-input `ErrorKind` parity on both sequential (`t=1`) and parallel (`t=4`) paths.
  - **Fail-safe header peek invariant:** Any malformed, truncated, or ambiguous header observed by `peek_header_route` returns `HeaderRoute::Uncertain` (never inventing or altering an `ErrorKind`), delegating error production exclusively to the canonical full parser.
- **Measurement separation (`PERFORMANCE-POLICY.md §2c`):**
  - 2-vCPU Haswell VM runs are diagnostic only (never presented as physical i9-10900K wall proof).
  - Report both elapsed wall (`CLOCK_MONOTONIC` / `Instant`) and CPU time (`/proc/thread-self/schedstat` at 1T pinned CPU 0; process CPU `/proc/self/stat` + wall at `t >= 2`).
  - Dual-build confirmation: `default` AND `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), both `WARM` and `COLD64M` (64 MiB cache-flush buffer read/written between cells).
  - Deterministic Valgrind Callgrind (`D1 = 32 KiB`, `L2_256K` and `L3_2M` models) for hardware-independent `Ir`, `Dw`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`, `Bi`.

---

## 3. Staged Plan, Arms & Frozen Decision Rules

### Stage 0 — Pre-Huffman Header Feature Census (No Timing)
Measure exact block-level header features (`n_selectors`, `est_syms/max_len`, `n_in_use`, `n_groups`, selector-weighted `RUNA`/`RUNB` probability mass `p_run_mass`, weighted mean literal code length, and actual `r/n` + `Open` eligibility) across all 13 corpora (>600 blocks).
Freeze one simple, closed-form, non-overfit classification rule before any timing run:
- Target: `0/233` false Non-Open routes on real `wikidata.bz2` Open blocks (and `0` on `open_low_rn`, `open_mid_rn`, `keyed_r08`, `pattern`, `onebyte`), while capturing `>= 90%` of Non-Open blocks on `text`, `records`, `random`, `repo_docs_md`, `repo_src_rs`.
- Explicit out-of-sample check: verify classifier behaviour on synthetic chimeric blocks (`keyed_r13`) and held-out regime blocks without per-corpus magic constants.

### Stage 1 — Controlled Ablation & Callgrind Attribution
Matched arms (all compiled in the same `fat LTO` binary):
- `C0_ship`: shipped `mibz2::BzReader` (`parallel_workers_with::<OpenCells>(1)` at 1T; `parallel(t)` at multi-thread; also `BzReader::new` 1T reference).
- `C1_2391`: matched `#2391` (`da_bar_inllong` / `da_ov_inllong`, legacy `KeepMaxRuns -> ll -> Segmented`).
- `C2_2436`: matched `#2436` (`m1_inllong` / `v_pool_inllong_cap8`, `ColumnDirectPrefetched` + `cap8` + `SegGate`).
- `V1_hdr_runs`: **M1 alone** (`header-mass-prehuff-nonopen-route` -> `read_item_with_scratch` -> `runs::front -> Segmented::invert_runs` when `takes_runs`, else `mtf -> Segmented::invert_in_place`; Open blocks use deferred-init `#2391` `V2_a32_k12_inllong` so Non-Open blocks never trigger `out.resize(bound + 16, 0)`).
- `V2_hdr_dual_nomemset`: **M1 + M2** (`V2_a32_k12_dual2inl` + `V6c` no-clear recycled-slot `OutQ16` retention at `0 B` extra heap + `cap8` + `SegGate` dual-route pool).
- `V3_rescue` (conditional, only if Stage 1 reveals a distinct cost in `V1/V2`, e.g., `takes_runs=false` `records`/`random` preferring `ColumnDirect` over `read_item_with_scratch + mtf`, or chimeric `keyed_r13` header/prefix bailout).

### Stage 2 — Confirmation & Frozen Pass/Fail Gates
1. **Rule 1 (Exactness & Safety):** 100% SHA-256 parity across all 13 corpora x all arms x both builds; `14/14` malformed `ErrorKind` parity (1T + 4T); `#![forbid(unsafe_code)]`; `clippy -D warnings`; `cargo fmt --check`.
2. **Rule 2 (`text` Cure Gate — Primary):**
   - 1T `text` (`COLD64M`, both `default` and `JCC-32B` CPU, `n = 9`): candidate beats `C2_2436` by `>= 20%` (`ratio <= 0.80x`, CI upper `< 0.85x`) AND reaches `<= 1.03x` of `C0_ship` (curing the `+41%..+47%` regression).
   - 2T `text` (`COLD64M` pool, both builds, `n = 9`): candidate beats `C2_2436` disjointly AND beats `C0_ship` in process CPU (`<= 0.95x`) or elapsed wall.
3. **Rule 3 (Wikidata & Guard Non-Regression Gate):**
   - `233/233` real `wikidata.bz2` Open blocks preserved (`0` misrouted, `0` chimeric, `0 B` `Segmented`/`ScanScratch` allocated on Wikidata Open workers).
   - 1T & 2T `wikidata.bz2` (`COLD64M`, `n = 7`, both builds): `V1/V2 <= 1.01x C2_2436` and `<= 0.82x C0_ship` (with `V2` targeting `<= 0.97x C1_2391` via zero-memset `OutQ16`).
   - All other corpora (`records`, `random`, `repo_docs_md`, `repo_src_rs`, `keyed_r13`, `keyed_r08`, `open_low_rn`, `open_mid_rn`, `runs`, `pattern`, `onebyte`): zero `VALID` regressions (`CI_lo > 1.03`) vs `C2_2436`, and `<= 1.03x C0_ship` on `records`/`random`/`runs`/`pattern`/`onebyte`.
4. **Rule 4 (L3-Bounded Parallel RSS Gate):**
   - Isolated-process `VmHWM` at `t in {1, 4, 8, 10, 12}` on `wikidata.bz2` and `text`: `<= 1.02x C2_2436` (retaining `-35%..-55%` parallel RSS overhead reduction vs `#2391` and `<= 1.00x C0_ship` at 12T).

### Stage 3 — Early Physical Experimentation Handoff
Produce an exact schema-2 cooperative physical i9 validation specification (`bench/cooperative/LIFECYCLE.md`), addressing every 3 December physical trap (equal-total-thread accounting, `fat LTO`, A/A validity margin calibrated for short guard corpora so 5 ms `runs/8`/`onebyte/8` jitter does not cause spurious VOIDs). No queue edits or physical runs are issued under this investigation lease.

---

## 4. Finite Budget & Stop Conditions

- **Effort budget:** 2.5 hours wall time, 30 CPU minutes local compilation/benchmark/Callgrind.
- **Stop conditions:**
  - Any unresolved exactness or malformed-input parity failure -> stop and repair before timing.
  - Stage 0 census falsifies header separability (cannot separate `text` from `wikidata` without misrouting Open blocks) -> record scoped obstruction and pivot to a changed mechanism (e.g., fast chunk-0/prefix bailout into `read_item_with_scratch` or `Runs`-direct fallback) or stop cleanly.
  - Stage 2 confirms Rule 1–4 PASS or establishes a decisive scoped obstruction -> write `REPORT.md`, `findings.tsv`, delta, verify `frontier.py check`, integrate cleanly, and depart.
