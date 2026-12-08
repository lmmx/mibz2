# Pre-data diagnostic registration: renewed four-factor (S, M, R, D) ideal-parts screen on the shipped decoder plan

*Frozen diagnostic protocol under RULES C1a (`docs/team/RULES.md`) and `frontier/MODEL.md` for claim `ideal-parts-model-renewal`. Characterisation only: it decides no production merge or release gate. Written before any renewed i9 data; any change after data requires a new registration with its reason.*

## 1. Purpose and scope

The 25 November ideal-parts matrix (`7dd7b070`, `cc8ba137`) predates the default decoder's current algorithms, scanner A2/A3 pipeline, `runs::front_avx2`, raw-AVX2 RLE1, bounded-slab four-lane forward `OpenCells` walk, and worker-count trims. `frontier/model/receipt.json` is therefore `historical` / `STALE`.

This registration specifies the smallest valid hardware cell that renews direct and pairwise interaction room on the **shipped** `BzReader::parallel` plan for the four consumer-faithful oracles currently on `master`:

- **`S`** — serial Huffman scan (`scan-oracle`, zero-copy frozen `OnceLock` store);
- **`M`** — MTF/RLE2 (`ideal-mtf`, zero-copy frozen `OnceLock` store);
- **`R`** — RLE1 + CRC (`ideal-rle1`, copy-handover store backed by `RwLock` in `src/ideal/rle1.rs`: copies each block's recorded final bytes into `out` so upstream emission stays observable);
- **`D`** — reader copy-out delivery (`ideal-delivery`, `Discard` during timing, `Check` SHA-256 verification).

**Explicit exclusions (reported, not substituted):**

- **`C` (construction)** is excluded from this cell because `Kernel::try_run` under `ideal-construction` replays through `walk_slices` (serial walk) rather than `lanes::walk` (`frontier/deltas/2026-11-30-ideal-parts-c-arm-lanes.md`, `frontier/atlas/valuations/2026-11-30-second-disposition.md`). Adding `C` and its pairs is a separate extension after `construction-oracle-lanes-replay` makes `C` consumer-faithful.
- **`E` (emission)** is outside this screen; no current `lanes::walk` supplied-codes oracle exists on `master`.
- **Off-Wikidata corpora (`text`, etc.) and additional thread counts** are separate future registered cells; this cell does not extrapolate to text or other counts.

## 2. Target cell, arms, and sequencing

- **Machine:** physical Intel Core i9-10900K (10 cores / 20 logical CPUs, Comet Lake-S). Any other host is VOID for receipt publication (`--require-i9`).
- **Baseline pin & sequencing:** pin to the exact published `v0.5.23` default commit SHA (and its full `performance_input_fingerprint`) **after `v0.5.23` publishes**. Do not queue this diagnostic during active `v0.5.23` candidate validation (`docs/RELEASING.md` §2a) so the renewed receipt does not pin a moving candidate.
- **Corpus:** `wikidata ×4` (four concatenated copies of `bench/wikidata.json`'s pinned 431-block Wikidata corpus; compressed SHA-256 `0b820d14299af637bf7f644d172f5efe91ad59e169cf2a50bd0962f5c89ce08e`, 1,724 blocks, ~839 MB decompressed). Supply the independently computed decompressed SHA-256 to every child process.
- **Requested threads & placement:** `10` requested threads, `unpinned` — the shipped unpinned plan on the 10-core i9 (expected actual plan: 8 lazy workers, 32 slots, `service=false`, `pipelined=false`, recorded directly from `BzReader::parallel` and verified invariant across every arm and round).
- **Arms (12 per paired round):**
  - 11 screen arms in `research/ideal-screen` (`none`, `S`, `M`, `R`, `D`, `SM`, `SR`, `SD`, `MR`, `MD`, `RD`), each recording all three stores (`S`, `M`, `R`) identically before its timed pass so process memory state is matched across all 11 arms;
  - 1 independent control arm `real-default` (`research/ideal-screen/real-control`, compiled with default `mibz2` features, zero oracle features and zero oracle stores), interleaved in every round to measure the oracle-store / feature-flag perturbation `none / real-default`.
- **Pairing & randomisation:** 12 complete paired rounds (exceeding `MODEL.md`'s 8-round minimum). Within each round `r ∈ 0..12`, shuffle the 12 arms deterministically with `random.Random(seed * 1000 + r)` (`seed = 20261130`), running each arm in a fresh child process via `research/ideal-screen/runner.py`.
- **Clock & cache controls:**
  - `--settle 0.0` (back-to-back; values in `(0, 1.0)` are rejected by both `runner.py` and `score.py` to prevent the i9-10900K `0.2 s` HWP clock-mode ramp-up hysteresis documented in `i9-clock-modes`).
  - Wrap each child with `perf stat -D -1 --control=fifo:<ctl>,<ack> -x, -e cycles,ref-cycles,instructions,LLC-load-misses` (`--perf --perf-scope timed`, default) so the child enables counters strictly before its timed pass and disables them immediately after (zero Record/Check/`sha256sum` dilution; `enabled_pct >= 99.9%` checked in `score.py`).
  - Record per-child `os.wait4` `user_s`, `sys_s`, and `maxrss_kib`, plus exact `store_bytes_smr` and `store_distinct_smr`.

## 3. Analysis and contrast definitions

Analysis is computed strictly by `frontier/tools/model_pressure.contrasts(normalized_rows, ["S", "M", "R", "D"], min_rounds=12)` and `model_pressure.opportunities(report)` via `research/ideal-screen/score.py`:

- On log wall `y = ln(T)` per paired round `r`:
  - **Direct saving** of factor `P`: `y_none - y_P` (positive = faster with `P` ideal), 95% Student `t`-interval over the 12 paired rounds.
  - **Joint saving** of pair `(P, Q)`: `y_none - y_PQ`.
  - **Four-corner interaction**: `I(P, Q) = 4q_PQ = y_none - y_P - y_Q + y_PQ` (negative interval = supermultiplicative / complementary time saving).
  - **Conditional savings**: `P|Q = y_Q - y_PQ` and `Q|P = y_P - y_PQ`.
- A factor has **direct room** iff its direct saving 95% lower bound is `> 0`. A pair is **complementary** iff `I(P, Q)` upper bound `< 0` and all three of joint, `P|Q`, and `Q|P` lower bounds are `> 0`.
- Remember: `R`'s copy-handover store streams ~200 MiB (10× L3) into `out` and `D`, so `R`'s measured room includes both the `RwLock` handover copy and cold-store read cost in `D` (`warm-paired-oracle-protocol.md` §2.1); report `RD` alongside `R` and `D` and never interpret oracle room as an additive wall forecast or production adoption certificate.

## 4. Frozen VOID and control rules

The cell is **VOID** (ineligible for `frontier/model/receipt.json`; retained as raw diagnostic evidence only) if any of the following fail:

1. **Output parity:** any arm's decompressed SHA-256 or byte count differs from the independent reference digest or from any other arm.
2. **Completeness:** any invocation exits non-zero, times out (`--timeout 180`), emits malformed JSON, or leaves fewer than 12 complete paired rounds across all 11 screen arms and `real-default` (under `--require-i9`, missing `real-default` or `< 12` rounds is VOID).
3. **Plan invariance:** actual `(threads, window, lazy, service, pipelined)` from `BzReader::parallel` differs across any screen arm, `real-default`, or round.
4. **Exact removed work:** on every screen arm, every ideal factor in `S/M/R` must record `(real=0, replay=blocks)` and every real factor `(real=blocks, replay=0)`; every `D` arm must record `(copied_bytes=0, discarded_bytes=out)` and every non-`D` arm `(copied_bytes=out, discarded_bytes=0)`.
5. **Lock-free fast path:** every screen row must report well-formed `lock_acquires_sm` and `frozen_lock_free_sm` (missing/malformed fields fail closed), and every `S` or `M` replay arm must execute on the frozen `OnceLock` path (`frozen_lock_free=true`, `lock_acquires=0`).
6. **Hardware, git cleanliness & settle:** under `--require-i9`, host CPU model is not `i9-10900K`, `git.dirty` is not explicitly `false`, or `head`/`performance_fingerprint` is missing/invalid; on any host, `settle_s < 0` or `settle_s ∈ (0, 1.0)`.
7. **Scanner pin (when `scanner-pinned` placement is used in a companion cell):** `scanner_pin_ok != true` in `> 10%` of screen rows.

**Reported control diagnostics (set `paired_controls` / `cache_controls` to `review-required` and block `receipt_eligible` until independently reviewed):**

- `none / real-default` paired geometric mean outside `[0.95, 1.05]` (> 5% oracle-store / feature-flag perturbation);
- Per-arm median `cycles / ref-cycles` spread `> 5%` across arms (bimodal clock shift);
- Perf event multiplexing (`enabled_pct < 99.9%`) or `whole-process` perf scope (Record/Check dilution);
- `store_bytes_smr` varying across screen rows.

## 5. Receipt publication gate

Only after a clean, reviewed i9 bundle is archived on `origin/evidence` with verified SHA-256, `score.py --dir <bundle> --require-i9` returns `VALID` (`receipt_eligible=true`, all three of `oracle_checks`, `paired_controls`, and `cache_controls` equal to `pass`), and an independent review checks the raw control diagnostics may `frontier/model/receipt.json` be updated (e.g. via `score.py --emit-receipt`) to `state = "validated"` referencing the normalized rows under `frontier/model/`. Until then, `frontier/model/receipt.json` remains `historical`.
