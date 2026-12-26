# Round 2: Per-block heterogeneity census, outside-epoch phases, and 10-worker policy simulation

All measurements use SHA-256 verified `wikidata-x4.bz2` (`0b820d14...`, 1,724 blocks, 838,800,784 B out) and synthetic `text-x8.bz2` (64 blocks, 52,635,448 B out) on fresh `origin/master` (`29ce1ebc`, `v0.5.38`), default Cargo features.

## 1. Per-block cost heterogeneity and proxy correlation

Measured via `overlay_census.py` (`examples/direct_census.rs`, scratch build, 4-vCPU Xeon VM):

| Corpus | Blocks | Full (`>= 64 KiB`) | Runt (`< 64 KiB`) | `Program` | `plan_us` full (min / p50 / p95 / max) | `plan_us` runt (p50) | `finish_us` full (p50 / p95 / max) | `buf live` full (p50 / max) | `buf cap` full (p50) | `r(span_bits, plan_ns)` |
|---|---:|---:|---:|---:|---|---|---|---:|---:|---:|
| `wikidata-x4` | 1,724 | 932 (54.1%, 838.77 MB) | 792 (45.9%, 35.6 KB) | 932 | 758 / 1,314 / 2,245 / 3,776 | 7.3 | 1,061 / 1,513 / 4,753 | 318.6 / 567.9 KiB | 1,141.5 KiB | **0.958** (full: **0.727**) |
| `text-x8` | 64 | 64 (100%, 52.64 MB) | 0 | 0 | 2,004 / 6,071 / 9,804 / 13,793 | — | 841 / 1,723 / 2,245 | 879.6 / 880.4 KiB | 880.9 KiB | 0.588 |

Outside-epoch phase timings (`wikidata-x4.bz2`, 4-vCPU VM; `text-x8.bz2` in parens):
- `candidates(10)`: `6.551 ms` (`2.960 ms`) — ~2.4 ms on 10 real i9 cores (`stage-counters-i9` `magic_scan`)
- `decode_new`: `0.379 ms` (`0.190 ms`)
- `try_zeroed`: `0.011 ms` (`0.010 ms`)
- `valid`: `0.296 ms` (`0.133 ms`) — negligible; **not** a bottleneck
- `shrink_to_fit`: `0.012 ms` (`0.016 ms`) — negligible; **not** a bottleneck
- `drop_1dec_1buf`: `0.642 ms` (`0.905 ms`)
- `sum_plan` / `sum_finish`: `1,358.0 / 1,059.9 ms` (`398.3 / 58.0 ms`)

*(VM fresh-output page faults are ~2× dearer relative to `plan_ns` than i9 bare metal; `sim.py` and `sim_early.py` sweep `(scale_plan, scale_finish, chase_frac)` for sensitivity.)*

## 2. Policies falsified by simulation (`sim.py`, 10 workers)

Scale: `(scale_plan=0.65, scale_finish=0.35)` approximating i9 `v0.5.38` total core-ms.

| Policy | `wikidata-x4` ms (`idle%`) | `pkB` | `pkP` | `pkF` | `pkLvM` | `p2fF%` | `f2p%` | `rDstM` | Verdict |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `base_w40` (shipped) | 126.44 (0.85%) | 40 | 36 | 19 | 6.13 | 56.7% | 48.3% | 9.03 | baseline |
| `w20` (tighter cap) | 130.55 (3.97%) | 23 | 20 | 13 | 4.77 | 46.1% | 41.4% | 3.42 | **Reject static small window**: +3.1% idle (+4.1 ms); `slow_front_burst` +11.4% |
| `w16` | 136.98 (8.48%) | 20 | 16 | 10 | 4.03 | 35.4% | 33.9% | 2.15 | **Reject**: +7.6% idle |
| `w12` | 153.91 (18.54%) | 17 | 12 | 8 | 3.28 | 29.8% | 32.1% | 1.09 | **Reject**: +17.7% idle |
| `byte4M_w40` | 126.19 (0.65%) | 41 | 34 | 19 | 6.04 | 57.7% | 47.5% | 8.96 | **Reject fixed 4 MiB byte cap**: `text-x8` +14.2% (4.5 blocks starves 10W) |
| `lpt_w40_d20` | 129.56 (3.23%) | 43 | 40 | 23 | **9.59** | 85.1% | 57.8% | 10.34 | **STOP LPT**: beats `slow_front_burst` (`0.973×`), but delays `st.front`, inflating `pkLvM` +56% on Wikidata and +112% on `text-x8` (`27.9 MB`) and losing +2.5%/+3.3% wall |
| `lpt_f14_d10` | 224.38 (44.1%) | 38 | 34 | 14 | 6.27 | 61.8% | 53.4% | 4.06 | **STOP LPT + max_full**: near-deadlock serial chain trapping future full blocks |
| `single_scope` (`candidates`+`epoch`) | — | — | — | — | — | — | — | — | **Defer standalone**: `output-reuse` `arm=W` saved only `−0.49 ms` (`0.36%`) on i9 |

## 3. Winning orthogonal mechanisms (`sim_early.py`, 10 workers)

When `edited_length` publishes a block's exact decoded length **before** `chase_pages` (**C1: `early_len_direct_emit`**), the pool advances `offset_front` through all contiguous blocks with published lengths and assigns exact `dst` slices without waiting for `chase_pages` or `Finish`:
- **Direct bypass (~64–69% of full blocks):** `i < offset_front` right after `edited_length` → chase into `Decoder`'s **own private hot tape** (`10 × ~250 KiB = 2.5 MiB`, never swapped with `s.ll`!) and immediately call `emit` into `dst[i]`. Zero `Buffer`, zero `pending`, zero cross-worker handoff, zero `Buffer` migration.
- **Inline front finish (C2: `inline_front` + `producer_sticky_buf` + `notify_one`):** if `i` becomes `< offset_front` *during* `chase_pages`, finish immediately without releasing the mutex or broadcasting `notify_all()`. For the remaining `~10–14%` that still queue into `pending`, recycle `Buffer`s producer-sticky (falling back to global LIFO / steal only when empty).

| Corpus / stress | Config | `ms` (`idle%`) | `pkB` | `pkP` | `pkF` | `pkLvM` | `pkCpM` | `bypF%` | `p2fF%` | `p2fLvM` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata-x4` | `base_w40` | 126.44 (0.85%) | 40 | 36 | 19 | 6.13 | 36.97 | 0.0% | 56.7% | 182.7 MB |
| `wikidata-x4` | `C2_in_st_w40` | **126.19 (0.66%)** | 40 | 34 | 18 | 5.76 | 34.63 | 0.0% | 39.1% | 127.5 MB |
| `wikidata-x4` | **`C1_early_w40`** | **126.41 (0.83%)** | **28** | **22** | **10** | **3.20** | **20.39** | **64.1%** | **11.1%** | **37.9 MB** |
| `wikidata-x4` | **`C1_early_w28`** | **126.42 (0.83%)** | **26** | **21** | **10** | **3.20** | **20.39** | **65.8%** | **10.9%** | **37.0 MB** |
| `slow_front_burst` | `base_w40` | 175.85 (25.24%) | 40 | 40 | 40 | 17.88 | 46.51 | 0.0% | 45.1% | 147.3 MB |
| `slow_front_burst` | **`C1_early_w40`** | **158.88 (17.25%)** | 39 | 39 | **33** | **10.45** | 38.38 | **63.0%** | **27.1%** | **87.7 MB** |
| `alternating_runt_full` | `base_w40` | 130.87 (4.21%) | 40 | 40 | 15 | 5.55 | — | 0.0% | 53.3% | — |
| `alternating_runt_full` | **`C1_early_w40`** | **127.25 (1.48%)** | 39 | 39 | **9** | **2.91** | — | **66.3%** | **10.7%** | — |
| `text-x8` | `base_w40` | 29.08 (3.99%) | 25 | 16 | 16 | 13.17 | 14.43 | 0.0% | 57.8% | 28.4 MB |
| `text-x8` | **`C1_early_w40`** | 29.12 (4.11%) | **17** | 16 | 16 | 13.17 | 14.43 | **39.1%** | 53.1% | 26.3 MB |

**Robustness across all 6 `(scale_plan, scale_finish, chase_frac)` points:** `C1_early_w40` keeps `idle` within ±0.1 pp of `base_w40` while achieving `bypF = 62.8–69.3%`, `pkB = 27–32` (vs 40), `pkF = 9–13` (vs 19), and `p2fF = 9.2–14.4%` (vs 53.5–59.5%). Keeping `window = 4 * W = 40` avoids starving bursts (`−9.65%` vs `−6.53%` for `w28` on `slow_front_burst`; `−2.77%` vs `−1.30%` on `alternating_runt_full`).

**Overlap disclosure:** `A2` (PR #4104/#4109) eliminates `Program::tape` `memset` across the 43 pooled `Buffer`s; `C1` bypasses `Buffer` and `pending` entirely for ~65% of full blocks using `Decoder`'s private hot tape (and composes orthogonally with `A2` on the remaining ~35%). `local-finish-schedule` (`MODE 1`) tested oracle/early length publication *without* a `Decoder`-owned bypass tape or `inline_front`/`producer_sticky_buf`.
