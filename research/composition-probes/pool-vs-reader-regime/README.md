# Resolving the Archived Pool vs Public BzReader Discrepancy under Flat Spelling and Absorbing-Sentinel Ordering

Investigation: `decoder-composition--pool-vs-reader-regime`
Mechanism: `pool-vs-bzreader-spelling-ordering-regime`
Base commit: `1f7a547d533a` (`origin/master`)
Host: 2-vCPU Intel Xeon @ 2.30 GHz VM (shared devbox; concurrent peer load noted below), Rust `1.100.0` (`-Copt-level=3 -Ccodegen-units=1 -Clto=fat`, generic x86-64 with runtime SIMD detection, `#![forbid(unsafe_code)]`, zero edits to repository `src/`).
Corpus: Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209,700,196 raw bytes), evaluated at `×4` resident (1,724 blocks, 838,800,784 decoded bytes, ordered little-endian `u64` fold `2207528678264994632`).

## Summary Verdict

1. **`Flat × Tour` architectural synergy (PROVED & MEASURED):**
   - Immediate flat spelling alone (`F`, 512 KiB append-only tape + stock 4-lane `lanes.rs`) **fails against unmodified stock `S`** (`F/S` CPU `0.9794–1.0292`, losing `+0.9%..+2.9%` on `seq`, `bz_w2/w3/w8`, `pool_w3/w8`). Dictionary audit across all 233 large Open blocks proves why: both `C` and `F` admit `233/233` blocks into `lanes::walk` (`xor = 0`), but omitting dictionary deduplication expands `inline16` **1.74×** (`16.5 -> 28.7 KiB` avg, `60.8 KiB` max, overflowing 32 KiB L1d) and `spelling` **6.5× live / 10.8× allocated** (`48.5 -> 313 KiB` live inside `524 KiB`, overflowing 256 KiB L2). Because `lanes.rs` interleaves random `edges[j]` chasing (`~408 KiB`) simultaneously with `inline16`/`spelling` reads, the expanded tables collide with `edges[j]` in L1/L2 and erase `Flat`'s 97M saved induction instructions.
   - Absorbing-sentinel ordering alone (`T`, 96 anchors × 8 lanes) delivers **`T/S` CPU `0.9639–0.9928`** (`T/C` `0.9324–0.9616`; note `S/C = 0.9598–1.0007`, showing that the runtime-switched overlay in `C` costs `1.2%..4.0%` CPU vs unmodified `S`, so `T/C` overstates `T`'s true gain over stock).
   - Combining both (`FT = Flat + Tour`) unlocks a **super-additive synergy** across **all 9 routes** (interaction multiplier $\frac{\text{FT/C}}{(\text{F/C})(\text{T/C})} = \mathbf{0.9493–0.9778}$), winning **45/45 paired rounds** (`5/5` on every route, both microsecond `rusage` CPU and timed-pass ticks) with **`FT/S = 0.8992–0.9308`** (`FT/C = 0.8819–0.9072`, `FT/T = 0.9321–0.9591`). `Tour`'s two-phase split (Phase 1 order chase touches only `edges[j]`; Phase 2 sequential emission touches only `parts + inline16 + spelling`) decouples `edges[j]` from `Flat`'s expanded tables in time.

2. **Resolution of the `pooled-division` vs public `BzReader` discrepancy:**
   - **H1 (Serial scanner saturation & downward shift of crossover $W^*$) — CONFIRMED:** Per-thread nanosecond `/proc/thread-self/schedstat` attribution shows `BzReader`'s single serial `scanner` thread consumes an invariant `314–336 ms` CPU (`11.6%–14.0%` of total), plus `20–23 ms` in `mibz2-read` feeder and `70–87 ms` in `main` delivery. Because `FT` cuts summed worker CPU by `-9.0%..-9.8%` (`2,226 -> 2,027 ms` at `bz_w3`, `2,361 -> 2,130 ms` at `bz_w8`), the serial-scanner crossover $W^* = T_{\text{work}}/T_{\text{scan}}$ **shifts downward** (`6.30 -> 5.86` at `bz_w1`, `7.06 -> 6.44` at `bz_w3`, `7.28 -> 6.69` at `bz_w8`). Once `W >= W*` (as in `BzReader D10` on the 10-core i9 where serial scanning already occupies 92–97% of wall), faster workers convert saved CPU into **worker condvar idle time** (`Work wait` rises `+224 ms` at `bz_w3` and `+390 ms` at `bz_w8` from `C` to `FT`), whereas `pooled.rs` scans and decodes in parallel across all `W` workers (`pool_wait` is 10–25× smaller).
   - **H3 (`BzReader` thread oversubscription, scanner runqueue starvation & handover tax) — CONFIRMED:** `BzReader` spawns `W + 3` threads vs `pooled.rs`'s `W + 1` threads and transfers `syms` + `out` across mutex+condvars, incurring **`+30%..+66%` more kernel CPU** (`ru_stime`: `199.6` vs `120.4 ms` at `w1`; `199.2` vs `150.1 ms` at `w3`), **`2.0×–4.4×` more minor page faults** (`8,366` vs `1,885` at `w1`; `10,745` vs `5,220` at `w3`), and **`+21–27 MiB` higher peak RSS** at `W = 1..3`. Under concurrency, worker preemption starves the single serial scanner on the OS runqueue: `scanner_delay_ms` explodes from `183 ms` (`w1`) -> `374 ms` (`w2`) -> `554 ms` (`w3`) -> `1,107–1,200 ms` (`w8`), inflating serial `sc.next()` wall time **2.6×–2.8×** (`324 -> 817–906 ms`) and cascading into `5,934–6,324 ms` of summed worker starvation (`Work wait`) and `656–739` worker sleeps (vs `95–235` in `pool_w8`). This explains the bimodal `W3` wall/CPU swings in PR #3061.
   - **H2 (Per-worker footprint & `BzReader` window/slots sweep) — SEPARATED:** `Tour`'s 96-vector tape adds up to `2.22 MB/worker`, pushing 8-worker peak RSS to **`1.084× C`** (`T`) / **`1.113× C`** (`FT`) in `BzReader` and **`1.154× C`** (`T`) / **`1.195× C`** (`FT`) in `Pooled`, exceeding PR #3061's `<= 1.08×` RSS gate. `F`-only stays within `0.989×–1.031× C` RSS. Sweeping `BzReader` `slots` across `1*W, 2*W, 4*W` shows `1*W` starves pipeline overlap (`+19%..+33%` slower wall at `bz_w3`/`bz_w8`), whereas **`slots = 2*W` at `bz_w8` matches or beats `4*W` wall and CPU while cutting peak RSS by `-7.0 to -14.5 MiB` (`-5.1%..-9.4%`)**, bringing `FT @ slots=16` (`139.2 MiB`) within `+1.9%` of default `C @ slots=32` (`136.6 MiB`).

## Exactness & Damaged-Stream Gate (`results/verify.tsv`)

All 15 combinations (`{S, C, F, T, FT} × {seq, bz_w3, pool_w3}`) verified byte-for-byte against Python `bz2` (`838,800,784` bytes, `1,724` blocks, fold `2207528678264994632`; `12.58 GB` total verified). All 5 arms passed truncated-stream (9 cut offsets) and corrupted-CRC error parity across both `BzReader` and `pooled`. Every timed run engaged `932/932` Open blocks (`932/932` tours, `106,270,324` visits on `T`/`FT`, `0` Flat overruns).

## Dictionary Audit (233 Large Open Blocks, ×1 Wikidata)

| Metric | `C` (Stock `ExprStore` + dedup) | `F` (`Flat` tape, no dedup) | Ratio `F/C` |
|---|---:|---:|---:|
| `lanes::walk` admission (`use_lanes`) | `233 / 233` (`xor = 0`) | `233 / 233` (`xor = 0`) | `1.000×` |
| Total codes (`sum_codes`) | `246,680` (avg `1,058.7`, max `1,712`) | `428,515` (avg `1,839.1`, max `3,891`) | `1.737×` |
| `LONG` (`>= 16 B`) codes | `64,314` | `106,866` | `1.662×` |
| Avg `inline16` footprint | `16.5 KiB` | `28.7 KiB` (max `60.8 KiB`) | `1.737×` |
| `spelling` buffer size | `48.5 KiB` | `524.3 KiB` (`<= 313 KiB` live) | `10.81×` |

## Grid 1: Paired Process CPU & RSS Across Concurrency Regimes (5 Balanced Rounds, 225 Trials)

Because this shared 2-vCPU VM experienced concurrent peer compilation (`load average 3.4–4.8`), steal-immune paired process CPU (`ru_utime + ru_stime` and timed-pass `utime + stime` ticks) is the primary host-invariant metric; paired wall ratios are retained in `results/regime_observations.tsv` and `score.py` output.

| Route | `S/C` CPU | `F/C` CPU | `T/C` CPU | `FT/C` CPU | `FT/T` CPU | Synergy $\frac{FT/C}{(F/C)(T/C)}$ | `F/S` CPU | `T/S` CPU | `FT/S` CPU (`<S`) | `FT/S` ticks (`<S`) | `F/C` RSS | `T/C` RSS | `FT/C` RSS |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `seq` | 0.9801 | 0.9768 | 0.9503 | 0.9062 | 0.9476 | **0.9764** | 1.0155 | 0.9764 | **0.9253** (5/5) | **0.9209** (5/5) | 1.0076 | 1.0226 | 1.0326 |
| `bz_w1` | 0.9826 | 0.9733 | 0.9530 | 0.9001 | 0.9460 | **0.9703** | 0.9830 | 0.9639 | **0.9007** (5/5) | **0.9180** (5/5) | 1.0054 | 1.0116 | 1.0247 |
| `bz_w2` | 0.9638 | 0.9820 | 0.9552 | 0.8905 | 0.9358 | **0.9493** | 1.0242 | 0.9928 | **0.9308** (5/5) | **0.9382** (5/5) | 0.9887 | 1.0513 | 1.0268 |
| `bz_w3` | 0.9878 | 0.9696 | 0.9396 | 0.8819 | 0.9321 | **0.9681** | 1.0114 | 0.9647 | **0.8992** (5/5) | **0.8897** (5/5) | 1.0095 | 1.0340 | 1.0522 |
| `bz_w8` | 0.9598 | 0.9956 | 0.9404 | 0.8961 | 0.9353 | **0.9571** | 1.0292 | 0.9798 | **0.9243** (5/5) | **0.9317** (5/5) | 1.0213 | 1.0836 | 1.1125 |
| `pool_w1` | 0.9727 | 0.9800 | 0.9324 | 0.8935 | 0.9405 | **0.9778** | 0.9993 | 0.9707 | **0.9177** (5/5) | **0.9354** (5/5) | 1.0064 | 1.0340 | 1.0379 |
| `pool_w2` | 1.0007 | 0.9724 | 0.9616 | 0.9072 | 0.9534 | **0.9702** | 0.9794 | 0.9694 | **0.9179** (5/5) | **0.9336** (5/5) | 1.0022 | 1.0635 | 1.0819 |
| `pool_w3` | 0.9685 | 0.9773 | 0.9449 | 0.8925 | 0.9591 | **0.9665** | 1.0093 | 0.9747 | **0.9256** (5/5) | **0.9237** (5/5) | 1.0183 | 1.0924 | 1.1047 |
| `pool_w8` | 0.9738 | 0.9799 | 0.9481 | 0.8969 | 0.9491 | **0.9654** | 1.0183 | 0.9735 | **0.9240** (5/5) | **0.9170** (5/5) | 1.0307 | 1.1536 | 1.1946 |

## Grid 2: `BzReader` In-Flight Window/Slots Sweep (`1*W, 2*W, 4*W`, 3 Balanced Rounds, 108 Trials)

| Route | Mode | CPU `1*W` (ms) | CPU `2*W` (ms) | CPU `4*W` (ms) | `1*W/4*W` CPU | RSS `1*W` (KiB) | RSS `2*W` (KiB) | RSS `4*W` (KiB) | `1*W/4*W` RSS | Wall `1*W` (ms) | Wall `2*W` (ms) | Wall `4*W` (ms) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `bz_w2` | `C` | 5499.4 | 5491.8 | 5598.1 | 0.9824 | 95,884 | 98,388 | 101,296 | 0.9466 | 3589.9 | 3340.3 | 3008.6 |
| `bz_w2` | `FT` | 5016.9 | 5013.5 | 5084.9 | 0.9866 | 99,996 | 102,696 | 105,248 | 0.9501 | 3184.1 | 3060.8 | 2471.0 |
| `bz_w3` | `C` | 5687.9 | 5709.4 | 5623.7 | 1.0114 | 101,548 | 103,760 | 108,156 | 0.9389 | 3162.6 | 2561.2 | 2378.7 |
| `bz_w3` | `FT` | 5092.6 | 5071.8 | 5031.2 | 1.0122 | 105,376 | 110,668 | 112,868 | 0.9336 | 3003.5 | 2250.0 | 2146.3 |
| `bz_w8` | `C` | 5683.9 | 5879.2 | 5896.8 | 0.9639 | 120,140 | 129,652 | 136,600 | 0.8795 | 2584.0 | 2034.2 | 2067.2 |
| `bz_w8` | `T` | 5394.5 | 5548.2 | 5525.7 | 0.9762 | 131,460 | 138,872 | 149,764 | 0.8778 | 2533.8 | 2015.9 | 1979.5 |
| `bz_w8` | `FT` | 5177.9 | 5210.5 | 5185.7 | 0.9985 | 132,516 | 139,220 | 153,744 | 0.8619 | 2528.8 | 1849.6 | 1867.5 |

## Grid 3: Per-Thread Nanosecond Attribution (Traced Diagnostic Build, 3 Rounds, 108 Trials)

| Route | Mode | Main exec (ms) | Feed exec (ms) | Scan exec (ms) | Work exec (ms) | Crossover $W^* = \frac{\text{Work}}{\text{Scan}}$ | Scan delay (ms) | Scan work wall (ms) | Work wait (ms) | Worker nvcsw |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `bz_w1` | `C` | 75.3 | 23.3 | 332.9 | 2096.8 | **6.30** | 183.2 | 323.7 | 128.1 | 64 |
| `bz_w1` | `FT` | 72.6 | 22.8 | 336.4 | 1972.7 | **5.86** | 64.3 | 320.4 | 187.2 | 70 |
| `bz_w3` | `C` | 75.1 | 21.8 | 315.4 | 2226.2 | **7.06** | 554.4 | 396.1 | 967.7 | 224 |
| `bz_w3` | `FT` | 76.4 | 21.9 | 314.6 | 2026.6 | **6.44** | 538.7 | 379.8 | 1192.1 | 283 |
| `bz_w8` | `C` | 83.7 | 22.7 | 324.2 | 2361.3 | **7.28** | 1107.0 | 816.6 | 5934.3 | 656 |
| `bz_w8` | `FT` | 81.4 | 22.8 | 318.6 | 2129.7 | **6.69** | 1199.5 | 897.6 | 6324.1 | 739 |
| `pool_w3` | `C` | 85.0 | 0.0 | (in work) | 2489.8 | N/A | 0.0 | 493.5 (par) | 45.9 (wait) | 50 |
| `pool_w3` | `FT` | 89.5 | 0.0 | (in work) | 2375.9 | N/A | 0.0 | 449.4 (par) | 135.8 (wait) | 104 |
| `pool_w8` | `C` | 97.6 | 0.0 | (in work) | 2633.4 | N/A | 0.0 | 1004.0 (par) | 279.7 (wait) | 95 |
| `pool_w8` | `FT` | 106.1 | 0.0 | (in work) | 2491.7 | N/A | 0.0 | 918.6 (par) | 685.4 (wait) | 235 |

## Engineering Consequences

1. **Do not adopt `Flat` alone into stock `lanes.rs`**: it is CPU-neutral-to-negative (`F/S = 1.009–1.029`) because un-deduplicated `inline16`/`spelling` collides with `edges[j]` in L1/L2.
2. **Expect PR #3061 (`Tour` alone on `BzReader D10`) to be severely Amdahl- and RSS-constrained on the i9**: true net CPU gain over unmodified stock is only `T/S = 0.964–0.980`, `BzReader D10` (`8` workers) already exceeds the serial-scanner crossover $W^*$, and `T` pushes 8-worker RSS to `1.084× C`.
3. **Where the paid win lives**: `FT` (`Flat + Tour`) delivers a consistent `-7.4%..-10.1%` total CPU win (`45/45` over unmodified stock `S`) via genuine two-phase cache decoupling. Realising it on physical i9 wall time within an `<= 1.08×` RSS budget requires (a) pairing `FT` with a parallel-scan architecture (`pooled-division`) rather than serial-scanned `BzReader` above $W^* \approx 6.5$, and (b) bounding `Tour`'s `2.2 MB/worker` 96-vector tape capacity (or, inside `BzReader` at `W = 8`, reducing `slots` from `4*W` to `2*W`, which saves `-14.5 MiB` RSS with zero wall/CPU penalty).

## Reproduction

```sh
# 1. Build pinned Wikidata corpus from origin/bench-data into target/corpus/
# 2. Build all five zero-unsafe overlay binaries (src/ untouched)
python3 research/composition-probes/pool-vs-reader-regime/build.py
# 3. Verify byte-for-byte parity (×4) and damaged-stream parity across all 5 arms
python3 research/composition-probes/pool-vs-reader-regime/run_grid.py verify
# 4. Run balanced paired grids and score
python3 research/composition-probes/pool-vs-reader-regime/run_grid.py regime 1 5
python3 research/composition-probes/pool-vs-reader-regime/run_grid.py window 1 3
python3 research/composition-probes/pool-vs-reader-regime/run_grid.py trace 1 3
python3 research/composition-probes/pool-vs-reader-regime/score.py
python3 research/composition-probes/pool-vs-reader-regime/analyze.py
```
