# Unified Whole-Call Pricing Model (`v0.5.38` Fresh `decode_parallel`, i9-10900K)

Research branch only (`research/whole-call-pricing-0538`). No `src/` edits, no hardware dispatches, no CI requests, no production merges, no huge-page reopening, no release-policy changes.

**Objective:** move public Rust `decode_parallel` on fresh contiguous Wikidata ×4 (`838,800,784 B`, `204,786` 4-KiB pages, 10 unrestricted threads on i9-10900K) from **`125.77 ms` (`6.67 GB/s`)** toward **`83.88 ms` (`10.00 GB/s`)** — a **`41.89 ms` (`-33.3%`)** gap.

## Reconciled Inputs (Three Active Independent Campaigns + Released `0.5.38`)

| Campaign / Ref | Commit | Valid Scope Reconciled Here |
|---|---|---|
| `fresh-output-pay-once` | `396adb69` | `F = 1.142 us/fault`, `R = 0.291 us/page`, `serial_gap` (`2.04–2.40 ms` x4 / `4.11 ms` distinct), `pool.c` (`10.5` live buffers), `replay-4-a2`, `replay-5-places` (corrected 2 MiB boundary, **held/closed**) |
| `compressed-front-end` | `e1a43808` | Coffee Lake instruction-level model (`Huffman` 7-cyc chain, `front` 35 slots/lit), `A1` late-labels draft envelope (`-5 to -7 ms`) |
| `uc-intermediate` | `b95d013c` | Exact E0 census (`233` x1 + `119` distinct blocks), lane pool (`524–576 core-ms` x4), `twm-LEDGER` (`0.5.38` byte ledger), `pic-DECISION` calibration controls (`C1`, `C2`, `C3`) |
| `bench/release-decode-parallel-x4` | `004d9c30` | 10 archived release bundles (`212.60 -> 125.77 ms`), exact `x1` vs `x4` concurrency law |
| `PR #4111` `counts.tsv` | `00710292` | Weighted Callgrind counts for `h81`, `b2v9`, and `lb64` (`wiki-D/J`, `h06-D/J`) |

## Reproduce

```sh
python3 research/composition-probes/whole-call-pricing-0538/run_all.py
```

Zero external dependencies. Reads pinned local snapshots in `data/` and writes `results/report.json` and `results/summary.md`.

## Core Findings

1. **Exact Concurrency Law (9 parallel releases, `170.77 -> 125.77 ms`):**
   - `api_s(x) = T_fixed + (x * C_body_x1) / eta_par` with **`eta_par = 9.94 ± 0.03` cores** (`0.402 ms wall / x1 ms`), **`T_fixed = 6.62 ms`** (`2.22 ms` serial scratch free + `~2.4 ms` spawn/join/drain + `~1.6–2.0 ms` parallel scratch faults), **`C_0 = 24.0 core-ms`**.
   - Reconciles `0.5.38` bottom-up (`978.0` user + `233.9` output faults + `16.3` scratch faults + `4.7` serial = `1,232.9` core-ms) against measured **`1,208.3 core-ms`** (`+24.6` core-ms = `+2.04%` residual held explicitly inside unmeasured `chase_12lane [120,160]` and `induction [160,190]`, NOT fudged away).

2. **Blind Out-of-Sample Calibration (`25/26` decisions; `16/16` positives):**
   - Zero coefficients fitted to validation targets (`eta_par` from within-release `x4-x1`; `F`/`R` from `x4 BSW vs 0`; `serial_free` from first-call `serial_gap.py`).
   - All `16` independent positives (`output-reuse` x4 & distinct, `decode-into-r5`, `front-ranks #3940` x1/x4/x8/distinct, release span `170.77 -> 125.77 ms`) match within **`0.03–0.83 ms`** (except full 45 ms span `+2.1 ms` from `T_fixed` shrinking `9.79 -> 6.62 ms`).
   - **Genuine blind spot exposed by STOPs (`1/26` miss):** `direct-mpw-128k` and `direct-mpw-block` *reduced* CPU cycles (`-85M` to `-124M`) yet *slowed* wall time (`+0.4` to `+6.3 ms`) while surging `offcore_demand_rfo` (`+12%` to `+47%`). Blocking `mmap_lock` / offcore-RFO surges break linear `cycles / 9.94` pricing by `3–7 ms`.

3. **Eight Cross-Campaign Contradictions Resolved (`model.py:contradiction_ledger`):**
   - **C1:** `compressed-fe`'s `12.5 ms` first touch is the *net* fresh-minus-populated delta, NOT gross kernel faults (`25.2 ms` = `252 core-ms`).
   - **C2:** `compressed-fe`'s `wiring 48–55, chase 148–152` came from `par_fused` (pre-V6b), not fresh `10t_direct` (`wiring 81.7`).
   - **C3:** `uc-intermediate`'s `0.322` mixes concurrency (`9.94`) with multi-body stack attenuation (`c ≈ 0.88`).
   - **C4:** `A2` removes `133.7 MB` of `memset` stores (`~1.1 ms`), NOT cache-line fetches (`replay-4`: `+55` lines); VM `43` live buffers overstates 10-core `pool.c` (`10.5`).
   - **C5:** `LB64` cuts `-70.9M Ir/x1` in `finish` but adds **`+491k DL/x1` in `plan` (`+106 MB/x4` net)** AND overlaps `FIUW8` on width-class numbering + long-word CRC seeds.
   - **C6:** `{H81, b2v9, S, W1}` all target the same strip-constructor / AA-wire / `interval_rle::edited_length` interface (mutually exclusive).
   - **C7:** `0.5.33` `stage-counters` included `44.1 ms` of `Vec` drop inside `main`.
   - **C8:** `fresh-output` wave-1 `2 MiB` replay bug (fixed in `replay-5-places`, kept strictly as a **closed/held** boundary).

4. **Composition & Pareto Frontier (`results/summary.md`):**
   - **Best zero-unsafe proposed composition (`b2v9 + A2`):** **`122.14 ms [121.58, 122.65]`** (`6.87 GB/s`, `0` unsafe, **`8.7%` of gap**).
   - **All currently proposed PRs (`b2v9 + LB64 + A2`):** **`121.64 ms [121.00, 122.25]`** (`6.90 GB/s`, `2` unsafe, `9.9%` of gap, `BB=4.15 B/B`).
   - **Naive sum of PR headlines (`-6.8 ms`) overstates gain by `~2.7 ms` (65%).**
   - **With conditional cache+lifecycle (`+ hosted_links + worker_free`):** **`120.06 ms [119.03, 121.15]`** (`6.99 GB/s`, `13.6%` of gap).
   - **Research envelope (`uc50 + A2 + cfe_A1 + huff50 + crc50 + hosted_links + worker_free`):** **`89.83 ms [86.00, 93.61]`** (`9.34 GB/s`, `BB=2.68 B/B`, **`85.8%` of gap**).
   - **Where the remaining gap to `83.88 ms` MUST come from:** on fresh `4 KiB` output, `233.9 core-ms` (`23.5 ms`) of output faults + `~4.7 ms` serial spawn/free + fault-contention acceleration leave only **`~53 ms`** for all user code — requiring **`~70–80%`** of `uc-intermediate`'s lane pool removed + `compressed-fe A1` + `~50%` parallel/interleaved Huffman + fused CRC/RLE1 + **`<= 2.88–3.39 B/B` DRAM traffic**.

5. **Held-out Transfer (`distinct-119`, `h06`):**
   - `distinct` has `1.77×` more retained visits per byte (`m/n = 0.2247` vs `0.1267`) and `0.76×` the long-byte share (`61.9%` vs `81.3%`), explaining why `b2v9`/`H81` shrink on `h06` (`U=0.975`) and `LB64`/`FIUW8` stall or invert.

See [FORECASTS.md](FORECASTS.md) for preregistered predictions and falsification triggers.
