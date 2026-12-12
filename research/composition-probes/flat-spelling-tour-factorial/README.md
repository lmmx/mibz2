# 2×2 Factorial of Immediate Flat Spelling (`Flat`) and Absorbing-Sentinel Batched Ordering (`Tour`) across Public `BzReader` and Archived `decode_pooled`

**Investigation:** `decoder-composition--flat-spelling-tour-factorial`  
**Mechanism:** `open-flat-spelling-sentinel-tour-factorial`  
**Base pin:** `origin/master` `1f7a547d533ac73fb84e9f828a551867108e0e19`  
**No repository `src/` files, public APIs, or defaults are modified.** All overlays compile into an isolated scratch directory under `target/flat-tour/` with `#![forbid(unsafe_code)]`, Rust `1.99.1`, `-Copt-level=3 -Ccodegen-units=1 -Clto=fat`, and `--cfg feature="pooled-division"`.

## Verdict Summary

1. **F1 — Standalone `Flat` on stock 4-lane `lanes::walk` (`F` vs `C`/`U`): FAIL (STOP standalone adoption).**
   - `Flat` eliminates `Open`'s expression DAG arena, dictionary hash/comparison deduplication, and recursive expansion stack, cutting `Open Induce` by **`-30.1%`** (`686.4 -> 480.1 ms` on quiet 3-rep `seq` dissection) with minimal memory overhead (`+0.3%..+3.2%` RSS, `512 KiB/worker` tape vs `96 KiB/worker` stock spelling, `0/932` Wikidata overflows).
   - **However, `F` gives back `~75%` of its induction gain during `lanes::walk`** (`946.9 -> 1,100.7 ms`, `+16.2%` slower walk), leaving net CPU nearly flat (`F/C` `seq` CPU `0.9798`, quiet `diag` `seq` CPU `0.9911`; across 7 balanced timed rounds `F/U` CPU is **`0.993..1.019`** on parallel routes and `F/C` `seq` wall is `1.0332`, `3/7` wins).
   - **Mechanism:** Dropping hash deduplication increases `inline16` by **`+73.7%`** on average (`1,058.7 -> 1,839.1` codes; max `1,712 -> 3,891` = `27.4 -> 62.3 KiB`) and increases live spelling from `70.2 KiB` to `313.4 KiB`. In stock `lanes::walk`, `4 × 4 KiB` active slabs (`16 KiB`) compete directly with `inline16` (`29–62 KiB`) and `edges` (`905 KiB`) in the `32 KiB` L1d cache.
2. **F2 — Matched 2×2 interaction (`Flat × Tour`): SUPER-ADDITIVE COMPLEMENTARITY (`I = 0.942..0.977` on quiet worker CPU; `I = 0.929..0.984` on 7-round parallel process CPU).**
   - `Tour` separates order recovery (`edges` + `512 B` batch, zero dictionary lookups) from sequential emission (`inline16` + `out`, zero `4 KiB` slabs), leaving the `32 KiB` L1d free for `Flat`'s larger `inline16`.
   - Under `Tour`, `Flat` incurs **zero walk penalty** (`663.7 -> 645.5 ms`) and retains its full induction saving (`522.1 -> 397.6 ms`, `-23.8%`), cutting total `seq` CPU by **`-9.95%` vs `C`** (`-6.14%` vs `T`, `-6.48%` vs unpatched stock `U`: `2,521.5 -> 2,358.1 ms` exact `schedstat` ns).
   - Across all 7 routes in the 7-round timed grid, **`FT` beats unpatched stock `U` by `-3.4%` to `-7.1%` process CPU** (`FT/U = 0.9286..0.9658`) and beats `C` by **`-6.1%` to `-9.0%` process CPU** (`FT/C = 0.9097..0.9392`), with `bz_w2` wall `0.8750` (`6/7`) and `bz_w3` wall `0.8706` (`6/7`).
3. **F3 — Archived `decode_pooled` vs Public `BzReader` Discrepancy (Resolved):**
   - **H1 (Serial scanner critical-path ceiling in `BzReader::parallel`):** The single `mibz2-scan` thread burns an arm-invariant **`313–324 ms`** of pure CPU (`14–15%` of 1T CPU), whereas worker threads drop from `2,218 ms` (`C`) to `1,988 ms` (`FT`, `-10.4%`). At `1–3` workers (`739 ms/worker > 322 ms`), worker savings transfer when cores are uncontended; at `8` lazy workers (`BzReader::parallel(10)`, `d10`), per-worker CPU (`277 ms` in `C`, `248 ms` in `FT`) already sits **below the `322 ms` serial scanner floor**. `FT` shifts `BzReader`'s scanner-saturation knee leftward from `~7` to `~6` workers. By contrast, `decode_pooled` has `0 ms` serial scanner (`block_magics` takes `50 ms` parallelized; Huffman/MTF/RLE2 run inside workers), so worker CPU reductions scale through high worker counts.
   - **H2 (Working-set, RSS, and page-fault asymmetry):** `BzReader` carries **`+24.5` to `+26.3 MiB`** higher baseline RSS (`80.8 / 87.5 / 93.0 MiB` at 1/2/3W vs `pooled` `54.7 / 61.2 / 68.5 MiB`) and **`2.1×–4.4×`** more minor page faults (`8,376–10,802` vs `1,884–5,198`) due to `4*W` inflight channel buffers. `Tour` adds `2,168 KiB/worker` (96 `Vec<u16>` tapes) and `Flat` adds `+416 KiB/worker` (`512` vs `96 KiB` spelling), giving `FT/C` RSS **`1.0772`** at `bz_w3` and **`1.1256`** at `pool_w3` (`+2.58 MiB/worker` combined).
   - **H3 (Admission parity & VM contention):** Zero admission divergence (`932 / 1,724` Open blocks, `106,270,324` visits, `0` fallbacks across all 7 routes). On shared/oversubscribed VMs (`w3` on 2 vCPUs), runqueue `wait_ns` (`3.6–4.1 s`) exceeds total CPU (`2.45–2.73 s`), inflating wall jitter; pairing wall with `schedstat` CPU and independent unpatched stock `U` cleanly exposes the `+1.7%` same-binary layout overhead in `C` (`U/C = 0.980..0.996` CPU) and separates real CPU elimination from scheduler noise.
4. **Hardware gate:** **No physical i9 run queued from this investigation.** Before proposing an i9 adoption candidate for `FT`, two prerequisites follow directly from these numbers: (a) replace `Tour`'s `2,168 KiB/worker` 96-`Vec` tape with a bounded-capacity flat arena that preserves Phase-1/Phase-2 separation without `L`'s slower inner loop so `8W` RSS stays `<= 1.08x`; and (b) evaluate high-worker scaling on a parallel-scanning path (`decode_pooled`) or quantify `BzReader`'s leftward worker-count knee shift (`6W` vs `8W`).

## Exactness & Safety Verification (Pre-Timing Gate)

All exactness checks passed 100% before timing (`results/exact.json`, `results/verify_wikidata_x4.tsv`):
- **`test_edge`:** `PASS test_edge: valid=11 damaged=45 (errs=45) flat_calls=1 lanes_flat=1 tour_calls=2 flat_overflows=0` — byte-exact on empty, 1-byte, single-run, alternating, Fibonacci 500k, long periodic mixed (levels 1 & 9, crossing 4 KiB slabs), doubling 880k, random 300k, all-256-byte, and multi-stream inputs, and exact Ok/Err parity on 45 truncated/corrupt/bit-flipped streams across `C`, `F`, `T`, `FT` and `seq`, `bz_w2`, `pool_w2`.
- **Full Wikidata ×4 byte parity:** `35 / 35` full decodes (`5 arms × 7 routes`, `838,800,784 B × 35 = 29.36 GB` checked byte-for-byte against independent Python `bz2.decompress`, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`, fold `2207528678264994632`). Exact engagement invariants on every route: `932` Open admissions, `0` `Flat` overflows, `932` `lanes::walk` (`C`, `F`), `932` `Tour` / `106,270,324` visits (`T`, `FT`), `0` pool fallbacks.

## Measured Tables (2-vCPU Xeon 2.30 GHz VM, AVX2, `rustc 1.99.1`, Wikidata ×4)

### 1. Timed 2×2 Factorial — Process CPU, Unpatched Control `U`, RSS & Capacity (7 balanced rounds, 245 observations)

| Route | `C` CPU ticks | `U/C` CPU | `F/C` CPU | `T/C` CPU | `FT/C` CPU | `F/U` CPU | `T/U` CPU | **`FT/U` CPU** | CPU Inter. `I` | `C` RSS MiB | `F/C` RSS | `T/C` RSS | `FT/C` RSS | `minflt` (`C/F/T/FT`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---|
| `seq` | 257 | 0.9805 | 0.9798 | 0.9533 | **0.9355** | 1.0079† | 0.9915† | **0.9628†** | 1.0016 | 52.9 | 1.0089 | 1.0272 | 1.0372 | 1522/1628/1351/1458 |
| `bz_w1` | 270 | 0.9676 | 0.9892 | 0.9468 | **0.9202** | 1.0000 | 0.9807 | **0.9658** | 0.9825 | 80.8 | 1.0033 | 1.0216 | 1.0151 | 8376/7899/7755/8019 |
| `bz_w2` | 276 | 0.9891 | 0.9962 | 0.9709 | **0.9236** | 1.0150 | 0.9924 | **0.9389** | 0.9549 | 87.5 | 1.0113 | 1.0241 | 1.0441 | 9223/9577/8404/9214 |
| `bz_w3` | 279 | 0.9747 | 0.9675 | 0.9559 | **0.9097** | 0.9926 | 0.9741 | **0.9286** | 0.9837 | 93.0 | 1.0323 | 1.0599 | 1.0772 | 10802/10772/9979/10986 |
| `pool_w1` | 266 | 0.9879 | 0.9890 | 0.9757 | **0.9312** | 1.0000 | 0.9729 | **0.9426** | 0.9650 | 54.7 | 1.0077 | 1.0515 | 1.0590 | 1884/1997/2204/1963 |
| `pool_w2` | 274 | 0.9961 | 1.0000 | 1.0107 | **0.9392** | 1.0188 | 1.0000 | **0.9451** | 0.9293 | 61.2 | 1.0263 | 1.0846 | 1.1010 | 3452/3946/3779/4050 |
| `pool_w3` | 285 | 0.9789 | 0.9927 | 0.9579 | **0.9144** | 1.0103 | 0.9752 | **0.9474** | 0.9616 | 68.5 | 1.0118 | 1.0956 | 1.1256 | 5198/5337/5445/5964 |

† On `seq`, exact nanosecond `schedstat` (`main_run_ns`) medians across the 7 timed rounds give: `U = 2,521.5 ms`, `C = 2,564.9 ms`, `F = 2,466.1 ms` (`F/U = 0.9780`), `T = 2,445.1 ms` (`T/U = 0.9697`), **`FT = 2,358.1 ms` (`FT/U = 0.9352`, `FT/C = 0.9194`)**. Retained per-worker peak capacities across all routes: `spelling` `96 KiB` (`C`/`T`) vs `512 KiB` (`F`/`FT`), `edges` `905 KiB` (all arms, bounded by `m`), `tour` `0 KiB` (`C`/`F`) vs `2,130–2,168 KiB` (`T`/`FT`).

### 2. Timed 2×2 Factorial — Wall Medians & `[2nd, 6th]` Order Statistics (7 rounds)

| Route | `C` med ms | `U/C` wall | `F/C` wall (wins) | `T/C` wall (wins) | `FT/C` wall (wins) | `FT/F` | `FT/T` | Wall Inter. `I` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `seq` | 3752.7 | 0.9331 [0.6789,1.1135] | 1.0332 [0.6504,1.1375] (3/7) | 0.9569 [0.6920,1.2315] (4/7) | **0.9267** [0.6214,1.1258] (5/7) | 0.9044 | 0.9592 | 0.9257 |
| `bz_w1` | 4341.9 | 0.8503 [0.8381,1.0320] | 0.9294 [0.7603,1.0447] (5/7) | 0.9984 [0.7665,1.1523] (4/7) | **0.8879** [0.8623,1.1219] (4/7) | 0.9763 | 0.8852 | 0.9905 |
| `bz_w2` | 3261.5 | 1.0040 [0.8540,1.1003] | 1.0224 [0.8094,1.1846] (3/7) | 1.0739 [0.8392,1.2716] (3/7) | **0.8750** [0.7708,0.9441] (6/7) | 0.7460 | 0.8363 | 0.6947 |
| `bz_w3` | 2336.0 | 0.9723 [0.9208,1.1250] | 0.9401 [0.8730,1.1356] (5/7) | 0.9383 [0.8741,1.1217] (5/7) | **0.8706** [0.7852,0.9488] (6/7) | 0.8994 | 0.9405 | 0.8608 |
| `pool_w1` | 4006.9 | 1.2096 [0.9939,2.2625] | 1.0027 [0.8427,1.4231] (2/7) | 0.9787 [0.6388,1.0924] (4/7) | 0.9947 [0.9336,1.5528] (4/7) | 0.9320 | 1.1890 | 1.3634 |
| `pool_w2` | 3494.9 | 1.1072 [0.9569,1.3424] | 1.0067 [0.9797,1.2725] (3/7) | 1.0327 [0.9863,1.1260] (2/7) | 1.0850 [0.9715,1.1517] (3/7) | 1.0136 | 0.9636 | 0.9022 |
| `pool_w3` | 2720.1 | 0.9452 [0.9385,1.0175] | 0.9649 [0.8846,1.3835] (4/7) | 0.9551 [0.8530,1.3398] (5/7) | 0.9952 [0.8916,1.2025] (4/7) | 0.9121 | 0.9829 | 0.9656 |

*(Rounds 1–4 experienced concurrent VM sibling load; wall intervals reflect 2-vCPU hypervisor contention. Quiet 3-rep `diag` and `schedstat` CPU below separate true work from runqueue wait.)*

### 3. Quiet 3-Rep Stage-by-Stage Dissection on `seq` (Wikidata ×4, medians in ms)

| Arm | Wall ms | `Main CPU` ms | Scan ms | Open Pass1+OutQ ms | **Open Induce ms** | Open Wire ms | **Open Walk ms** | Other/RLE1+CRC ms | Max codes | Mean codes | Max spelling B |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `C` | 3082.7 | 2432.2 | 332.8 | 396.5 | **686.4** | 105.3 | **946.9** | 583.7 | 1,712 | 1,058.7 | 70,159 |
| `F` | 3030.0 | 2410.6 | 368.4 | 365.1 | **480.1** (-30.1%) | 121.5 | **1100.7** (+16.2%) | 559.7 | 3,891 | 1,839.1 | 313,398 |
| `T` | 2371.1 | 2333.6 | 286.6 | 308.8 | **522.1** | 95.9 | **663.7** (-29.9%) | 465.6 | 1,712 | 1,058.7 | 70,159 |
| `FT` | 2197.2 | **2190.3** | 281.4 | 298.8 | **397.6** (-23.8% vs T) | 90.1 | **645.5** (-2.7% vs T) | 454.6 | 3,891 | 1,839.1 | 313,398 |

### 4. Quiet 3-Rep Per-Thread Nanosecond CPU & Runqueue Wait (`schedstat`, medians in ms)

| Route | Arm | Wall ms | Main run ms | Scanner run (wait) ms | Workers run (wait) ms | Magic run ms | Total CPU ms | Workers/C CPU |
|---|---|---:|---:|---|---|---:|---:|---:|
| `bz_w1` | `C` / `F` / `T` / `FT` | 2176 / 2376 / 2515 / 2503 | 76.5 / 71.5 / 71.3 / 57.8 | 319.4 / 323.3 / 321.3 / 320.9 | 2133.8 / 2110.4 / 2002.3 / **1906.4** | 0 | 2530 / 2505 / 2395 / **2285** | 1.000 / 0.989 / 0.938 / **0.893** |
| `bz_w2` | `C` / `F` / `T` / `FT` | 2446 / 2561 / 2507 / 2334 | 81.2 / 79.5 / 79.2 / 75.4 | 321.6 / 324.1 / 324.5 / 323.0 | 2218.1 / 2209.8 / 2095.2 / **1987.5** | 0 | 2621 / 2613 / 2499 / **2386** | 1.000 / 0.996 / 0.945 / **0.896** |
| `bz_w3` | `C` / `F` / `T` / `FT` | 2150 / 2112 / 2072 / 2035 | 74.7 / 74.7 / 75.7 / 73.6 | 312.8 / 316.3 / 315.1 / 315.9 | 2268.0 / 2253.0 / 2127.9 / **2065.3** | 0 | 2656 / 2644 / 2519 / **2455** | 1.000 / 0.993 / 0.938 / **0.911** |
| `pool_w1` | `C` / `F` / `T` / `FT` | 2612 / 3747 / 3753 / 2362 | 68.0 / 72.5 / 76.5 / 63.6 | 0 | 2478.8 / 2420.0 / 2350.7 / **2229.0** | 51.4–54.7 | 2598 / 2546 / 2482 / **2345** | 1.000 / 0.976 / 0.948 / **0.899** |
| `pool_w2` | `C` / `F` / `T` / `FT` | 2568 / 2611 / 2556 / 2394 | 46.7 / 74.8 / 68.5 / 71.8 | 0 | 2487.0 / 2471.9 / 2455.4 / **2297.9** | 50.2–50.7 | 2584 / 2597 / 2574 / **2420** | 1.000 / 0.994 / 0.987 / **0.924** |
| `pool_w3` | `C` / `F` / `T` / `FT` | 2316 / 2309 / 2200 / 2248 | 79.3 / 78.4 / 90.8 / 81.5 | 0 | 2570.4 / 2605.1 / 2517.1 / **2409.3** | 47.0–51.3 | 2701 / 2735 / 2655 / **2540** | 1.000 / 1.014 / 0.979 / **0.937** |

## Reproduction

From the repository root with `target/flat-tour/wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) and `target/flat-tour/wikidata.raw` (SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`):

```sh
P=research/composition-probes/flat-spelling-tour-factorial
python3 "$P/build.py"
python3 "$P/run_grid.py" --exact
for r in 1 2 3 4 5 6 7; do python3 "$P/run_grid.py" --rounds 7 "$r" "$r"; done
python3 "$P/run_grid.py" --diag 3
python3 "$P/run_grid.py" --host 7 3
python3 "$P/analyze.py"
```

## Files

- `PROTOCOL.md`: frozen experimental design, arms, exactness gates, and decision rules F1–F3
- `flat_arena.rs`, `flat_induce.rs`, `sentinel_tour.rs`: `#![forbid(unsafe_code)]` overlay modules
- `build.py`: isolated scratch-directory builder (`stock`, `factorial`, `diag`, `test_edge`)
- `driver.rs`, `test_edge.rs`: matched 5-arm × 7-route driver and edge/malformed/LONG-boundary test suite
- `run_grid.py`, `analyze.py`: deterministic balanced runner and statistical analysis
- `results/{exact.json,verify_wikidata_x4.tsv,observations.tsv,diag.tsv,host.json,SUMMARY.md}`: raw receipts and summary
- `findings.tsv`: structured research findings
