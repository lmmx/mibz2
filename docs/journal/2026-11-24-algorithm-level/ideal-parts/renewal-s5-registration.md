# Pre-data diagnostic registration: renewed five-factor (S, C, M, R, D) ideal-parts screen on the shipped decoder plan

*Frozen diagnostic protocol under RULES C1a (`docs/team/RULES.md`) and `frontier/MODEL.md` for claim `ideal-parts-model-renewal`. Characterisation only: it decides no production merge or release gate. Written before any renewed i9 data; any change after data requires a new registration with its reason. Supersedes `renewal-s4-registration.md` (retained intact in history) now that `v0.5.23` (`76f3a3ae`) has published and `#1943` (`cc2dfab6`, `construction-oracle-lanes-replay`) has landed on `master`.*

## 1. Purpose, supersession, and scope

Two facts make the earlier four-factor registration (`renewal-s4-registration.md`) obsolete before any i9 data was taken:

1. **Consumer-faithful `C` replay is now on `master` (`cc2dfab6`, #1943):** `Kernel::try_run` under `ideal-construction` now replays through `lanes::walk` whenever `predecessor.is_none() && lanes::fits(...)` (matching production's default bounded-slab four-lane forward walk promoted in `#1775`), copies immutable `Built::edges[..m]` into worker scratch, and exports per-phase `construct_capped`, `walk`, and `replay_edge_copy` counters (`src/ideal/construction.rs`).
2. **Performance-input fingerprint shift:** `#1943` modified `src/ideal/construction.rs` and `src/open.rs` (default walk restructured identically in behaviour) after `v0.5.23` (`76f3a3ae`), moving `frontier.performance_input_fingerprint` from `fd39ab7da67d46c7` (`v0.5.23`) to `a3608a9babf26a8b` (post-`#1943` `master`). A receipt pinned at `v0.5.23` would immediately read `STALE` on current `master`; pinning post-`#1943` `master` simultaneously restores `S×C` (and all four `C×*` interactions) and produces a `CURRENT` receipt.

This registration specifies the smallest valid hardware cell renewing direct and pairwise interaction room on the **shipped** `BzReader::parallel` plan for all five consumer-faithful oracles on `master`:

- **`S`** — serial Huffman scan (`scan-oracle`, zero-copy frozen `OnceLock` store);
- **`C`** — `OpenCells` construction (`ideal-construction`, frozen `OnceLock` `&Built` store with per-worker `edges[..m]` scratch copy before `lanes::walk`; non-Open blocks follow real `Segmented`/`Runs`);
- **`M`** — MTF/RLE2 (`ideal-mtf`, zero-copy frozen `OnceLock` store);
- **`R`** — RLE1 + CRC (`ideal-rle1`, copy-handover store backed by `RwLock` in `src/ideal/rle1.rs`);
- **`D`** — reader copy-out delivery (`ideal-delivery`, `Discard` during timing, `Check` SHA-256 verification).

**Explicit exclusions (reported, not substituted):**

- **`E` (emission)** is outside this screen; no supplied-codes oracle exists for `lanes::walk` on `master`.
- **Off-Wikidata corpora (`text`, etc.) and additional thread counts** are separate future registered cells; this cell does not extrapolate to `text` (where ~11/12 blocks take `Segmented`, outside `C`'s `OpenCells` hook) or to pinned `6W`/`7W` plans.

## 2. Target cell, arms, and sequencing

- **Machine:** physical Intel Core i9-10900K (10 cores / 20 logical CPUs, Comet Lake-S). Any other host is VOID for receipt publication (`--require-i9`).
- **Baseline pin:** pin to an exact clean `master` commit SHA at or after `#1943` (`cc2dfab6`) whose default-path behaviour matches published `v0.5.23` (current `performance_input_fingerprint` `a3608a9babf26a8bebe07d3f11048afc05b7ae1665c9303965333878dfdeac4e`), recorded in `plan.json` (`git.head`, `git.dirty == false`, `git.performance_fingerprint`).
- **Corpus:** `wikidata ×4` (four concatenated copies of `bench/wikidata.json`'s pinned 431-block Wikidata corpus; compressed SHA-256 `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`, 1,724 blocks, 932 full `OpenCells`-admitted blocks, ~839 MB decompressed). Supply the independently computed decompressed SHA-256 to every child process.
- **Requested threads & placement:** `10` requested threads, `unpinned` — the shipped unpinned plan on the 10-core i9 (expected actual plan: 8 lazy workers, 32 slots, `service=false`, `pipelined=false`, recorded directly from `BzReader::parallel` and verified invariant across every arm and round).
- **Arms (17 per paired round):**
  - 16 screen arms in `research/ideal-screen` (`none`, `S`, `C`, `M`, `R`, `D`, `SC`, `SM`, `SR`, `SD`, `CM`, `CR`, `CD`, `MR`, `MD`, `RD`), each recording all four stores (`S`, `C`, `M`, `R`) identically before its timed pass so process memory state is matched across all 16 screen arms;
  - 1 independent control arm `real-default` (`research/ideal-screen/real-control`, compiled with default `mibz2` features, zero oracle features and zero oracle stores), interleaved in every round to bound the combined oracle-store and feature-flag perturbation `none / real-default`.
- **Pairing & randomisation:** 12 complete paired rounds (exceeding `MODEL.md`'s 8-round minimum; `17 × 12 = 204` child runs, ~6–10 minutes on i9). Within each round `r ∈ 0..12`, shuffle the 17 arms deterministically with `random.Random(seed * 1000 + r)` (`seed = 20261201`), running each arm in a fresh child process via `research/ideal-screen/runner.py`.
- **Clock & cache controls:**
  - `--settle 0.0` (back-to-back; values in `(0, 1.0)` are rejected by both `runner.py` and `score.py` to avoid the i9-10900K `0.2 s` HWP clock-mode ramp-up hysteresis documented in `i9-clock-modes`).
  - Wrap each child with `perf stat -D -1 --control=fifo:<ctl>,<ack> -x, -e cycles,ref-cycles,instructions,LLC-load-misses` (`--perf --perf-scope timed`, default) so the child enables counters strictly before its timed pass and disables them immediately after (`enabled_pct >= 99.9%` checked in `score.py`).
  - Record per-child `os.wait4` `user_s`, `sys_s`, and `maxrss_kib`, exact `store_bytes_scmr` and `store_distinct_scmr`, and `c_record` / `c_timed` (`PhaseStats`) on every screen row.

## 3. Analysis, contrasts, and reported handover/cold-store diagnostics

Analysis is computed strictly by `frontier/tools/model_pressure.contrasts(normalized_rows, ["S", "C", "M", "R", "D"], min_rounds=12)` and `model_pressure.opportunities(report)` via `research/ideal-screen/score.py`:

- On log wall `y = ln(T)` per paired round `r`:
  - **Direct saving** of factor `P`: `y_none - y_P` (positive = faster with `P` ideal), 95% Student `t`-interval over the 12 paired rounds.
  - **Joint saving** of pair `(P, Q)`: `y_none - y_PQ`.
  - **Four-corner interaction**: `I(P, Q) = 4q_PQ = y_none - y_P - y_Q + y_PQ` (negative interval = supermultiplicative / complementary time saving).
  - **Conditional savings**: `P|Q = y_Q - y_PQ` and `Q|P = y_P - y_PQ`.
- A factor has **direct room** iff its direct saving 95% lower bound is `> 0`. A pair is **complementary** iff `I(P, Q)` upper bound `< 0` and all three of joint, `P|Q`, and `Q|P` lower bounds are `> 0`.
- **Reported beside contrasts (never altering C2 or substituted as an additive forecast; `registration.md` Clarifications 5–6 and `warm-paired-oracle-protocol.md` §2–3):**
  - `C` replay edge-copy handover: `c_replay_edge_copy_ms_sum_median`, `c_replay_edge_copy_ms_per_worker_median`, `c_replay_edge_copy_bytes_median`, and `edge_copy_over_construct_ratio` (`median(C.replay_edge_copy_ns) / median(none.construct_admitted_ns)`), plus per-arm ratios across `C, SC, CM, CR, CD` (warning emitted if `> 5%`);
  - `C` cold-store walk shift: `delta_walk_c_minus_none_ms_per_worker` (`Δwalk(C - none)/k`) and `delta_walk_sc_minus_s_ms_per_worker` (`Δwalk(SC - S)/k`), exposing any cold `&Built` store DRAM inflation in `lanes::walk` (`warm-paired-oracle-protocol.md` §2.2);
  - `R`'s ~200 MiB copy-handover store and cold-store `D` read inflation (`report RD alongside R and D`).

## 4. Frozen VOID and control rules

The cell is **VOID** (ineligible for `frontier/model/receipt.json`; retained as raw diagnostic evidence only) if any of the following fail:

1. **Output parity:** any arm's decompressed SHA-256 or byte count differs from the independent reference digest or from any other arm.
2. **Completeness:** any invocation exits non-zero, times out (`--timeout 180`), emits malformed JSON, or leaves fewer than 12 complete paired rounds across all 16 screen arms and `real-default` (under `--require-i9`, missing `real-default` or `< 12` rounds is VOID).
3. **Plan invariance:** actual `(threads, window, lazy, service, pipelined)` from `BzReader::parallel` differs across any screen arm, `real-default`, or round.
4. **Exact removed work (`S, M, R, D`):** on every screen arm, every ideal factor in `S/M/R` must record `(real=0, replay=blocks)` and every real factor `(real=blocks, replay=0)`; every `D` arm must record `(copied_bytes=0, discarded_bytes=out)` and every non-`D` arm `(copied_bytes=out, discarded_bytes=0)`.
5. **Exact `C` coverage, removed work, and consumer-faithful four-lane replay:**
   - Every screen row must report well-formed `c_record` and `c_timed`, with `c_record.admitted > 0`, `c_record.admitted == c_record.walk_lanes + c_record.walk_fallback`, and identical `c_record` across every screen row; under `--require-i9`, `c_record.walk_lanes > 0` is mandatory;
   - Every `C`-ideal arm (`C, SC, CM, CR, CD`) must record `constructed == 0`, `construct_admitted == 0`, `construct_refused == 0`, `construct_admitted_ns == 0`, `construct_refused_ns == 0`, `walk_lanes == 0`, `walk_fallback == 0`, `replayed == c_record.admitted`, `refused_replayed == c_record.refused`, and **exact route parity** `replay_lanes == c_record.walk_lanes` and `replay_fallback == c_record.walk_fallback`;
   - Every real-`C` arm must record `constructed == c_record.admitted + c_record.refused`, `replayed == 0`, `refused_replayed == 0`, `construct_admitted == c_record.admitted`, `construct_refused == c_record.refused`, `walk_lanes == c_record.walk_lanes`, `walk_fallback == c_record.walk_fallback`, and zero replay counters.
6. **Lock-free fast path (`S, C, M`):** every screen row must report well-formed `lock_acquires_scm` (3 ints) and `frozen_lock_free_scm` (3 bools), and every active factor in `S/C/M` must execute on the frozen `OnceLock` path (`locks == 0`, `frozen == true`).
7. **Hardware, git cleanliness & settle:** under `--require-i9`, host CPU model is not `i9-10900K`, `git.dirty` is not explicitly `false`, or `head`/`performance_fingerprint` is missing/invalid; on any host, `settle_s < 0` or `settle_s ∈ (0, 1.0)`.
8. **Scanner pin (when `scanner-pinned` placement is used in a companion cell):** `scanner_pin_ok != true` in `> 10%` of screen rows.

**Reported control diagnostics (set `paired_controls` / `cache_controls` to `review-required` and block `receipt_eligible` until independently reviewed):**

- `none / real-default` paired geometric mean outside `[0.95, 1.05]` (> 5% oracle-store / feature-flag perturbation);
- Per-arm median `cycles / ref-cycles` spread `> 5%` across arms (bimodal clock shift);
- Perf event multiplexing (`enabled_pct < 99.9%`) or `whole-process` perf scope (Record/Check dilution);
- `store_bytes_scmr` varying across screen rows.

## 5. Receipt publication gate

Only after a clean, reviewed i9 bundle is archived on `origin/evidence` with verified SHA-256, `score.py --dir <bundle> --require-i9` returns `VALID` (`receipt_eligible=true`, all three of `oracle_checks`, `paired_controls`, and `cache_controls` equal to `pass`), and an independent review checks the raw control diagnostics (including `C` edge-copy handover and cold-store `Δwalk/k`) may `frontier/model/receipt.json` be updated (e.g. via `score.py --emit-receipt`) to `state = "validated"` referencing the normalized rows under `frontier/model/`. Until then, `frontier/model/receipt.json` remains `historical`.
