# Common Whole-Call Pricing Model (`v0.5.38`, fresh `wikidata-x4` `decode_parallel`)

**Objective:** move fresh contiguous `decode_parallel(data, 10)` on `wikidata-x4.bz2` (838,800,784 B, 1,724 blocks: 928 `rank_prog`, 4 `prog`, 600 `fallback`, 192 `small`) on the i9-10900K from **125.77 ms** (6.67 GB/s) toward **83.88 ms** (10.00 GB/s) — gap **−41.89 ms wall**.

This work synthesizes — without duplicating — the three active research checkpoints (`claude/loving-goodall-dg1hv3@396adb69`, `claude/quirky-hopper-j5ap9r@e1a43808`, `claude/focused-mayer-sr9l03@b95d013c`), reconciles their contradictions against archived i9 evidence (`origin/evidence`), blind-validates on **19 independent i9 experiments** (positive wins, nulls, STOPs, and a regression), and computes a **conflict-aware, non-additive 3-tier Pareto frontier** over all competing controls (`A2`, `H81`, `b2v9`, `LB64`, `C1-mpw`, `C1-l3`, `S1a`, `S1b`, `S2`, `FlatQ`, `C3-tier2`, `C3-tile8`, `C2-clflushopt`, `hosted-links`, external `A1-front`, and held `2M-pages` reference).

## Reproducing

```sh
python3 -B research/composition-probes/whole-call-pricing-model/model/whole_call.py
python3 -B research/composition-probes/whole-call-pricing-model/model/whole_call.py --base-dram-gb 2.70
python3 -B research/composition-probes/whole-call-pricing-model/model/whole_call.py --base-dram-gb 3.45
```

Outputs: `results/report.txt`, `results/summary.json`, `results/pareto.tsv`. Zero external dependencies.

## 1. Contradictions investigated and resolved

1. **`x1` CPU vs `x4` wall (`focused-mayer` `0.385` vs `front-ranks-adopt` scaling).**
   OLS fit on post-`front-ranks` `api_s` across `x1=36.82 ms`, `x4=128.74 ms`, `x8=248.75 ms` (`R² = 0.999965`):
   - **Fixed per-call overhead** `α = 6.97 ms` (`18.9%` of `x1`, `5.4%` of `x4`).
   - **Marginal throughput** `β = 30.26 ms/x1` (`6.93 GB/s`; `x4` steady-state = `121.0 ms`).
   - **Measured marginal concurrency** `ΔCPU / Δwall = 10.13×` (`[10.02, 10.32]` across `x1/x4/x8`).
   - *Valid scope:* `focused-mayer`'s `0.385` (`4 / 10.39`) holds for **per-block** CPU work; it does **not** apply to **per-call** fixed work (scratch alloc/free, pool startup).

2. **`3 cyc/line` (`focused-mayer`/`#3666`) vs `17–32 cyc/line` (`loving-goodall`) vs `63 cyc/line` (`pool-concurrency-sweep`).**
   These are **not** conflicting measurements of the same constant — they are **four distinct DRAM congestion regimes** on the i9-10900K DDR4 controller (`peak = 33.9 GB/s`):
   - **L3-hit core-to-core handoff** (`#3666`): `~3 cyc/line`
   - **Low-BW DRAM miss** (`PK4→PK6`, `5.5–8.1 GB/s`): **`10.9–12.0 cyc/line`**
   - **Mid-BW DRAM miss** (`PK6→PK8`, `11.2–14.7 GB/s`): **`14.5–24.8 cyc/line`**
   - **Active-call saturated DRAM** (`pool-thread-counters` `PCa0nL` vs `PW9Ca0nL`, `26.6 GB/s`, `65%` DRAM stall): **`17.8` stall / `27.8` total cyc/line** (and `micro-w10-pop` RFO: `23.2 cyc/line`)
   - **Controller knee** (`PK8→PK9`, `17.2 GB/s`, `waiting 0.96→1.42 MB`): **`63.4 cyc/line`**

3. **Unit discrepancy on `0.5.35` DRAM traffic (`3.457 GB` vs `1,442 MiB + 1,850 MiB`) and `2.70 GB` vs `3.15 GB`.**
   - `1,442.09 MiB R + 1,850.50 MiB W = 1.512 GB R + 1.940 GB W = 3.452 GB` (`4.116 B/B`) — identical to `twm-LEDGER`'s `3.457 GB` (`4.121 B/B`).
   - `loving-goodall`'s `2.70 GB` replay omits OS background traffic, prefetcher overfetch, non-output faults, and cross-worker MESI snoops. `A2`'s `3.15 GB` prediction sits between `2.70` and `3.452`. Section 6 of `report.txt` reports sensitivity across **all three** (`2.70`, `3.15`, `3.45 GB`).

4. **`contended-first-touch` `insitu-8` (189.7 ms, 3.86 GB) vs `insitu-10` (135.9 ms, 3.45 GB).**
   `insitu-8` fell back to `StreamDecoder` (6 workers + scanner + ring-buffer copies), **not** 8-worker `direct`. It is **not** evidence against the `2.5 MiB → 2.0 MiB` L3-share cliff; `#4104`'s `base@W=8` vs `base@W=10` (if `W=8` enters `direct`) is the first clean test.

5. **`C2` (`clflushopt`, `−6.9 ms` claimed) vs `E1 EvictOutput` (`STOP`, `−1.9 ms x1` checked).**
   Breakeven across `13.11M` flushed lines on `x4` (`results/report.txt` §7):
   - At `561–745 MB` saved and `17.8 cyc/miss` (`pool-thread-counters` stall rate): gross gain is **`3.19–4.23 ms` wall**; breakeven flush + RMW-drain penalty is **`11.9–15.8 cyc/line`**.
   - At `27.8 cyc/miss` (total decode cycles): gross gain is **`4.98–6.61 ms` wall**; breakeven is **`18.6–24.7 cyc/line`**.
   - At `3.0 cyc/miss`: gross gain is **`0.54–0.71 ms` wall** (almost certainly loses).
   - `ten-worker-l3-residency`'s `−6.9 ms` assumes ~`29 cyc/miss` with zero `clflushopt` superqueue / locked-RMW drain cost (~220 demand-zero faults + mutex lock per block).

6. **`output-reuse` `B` + `S` vs `BSW` non-additivity (discovered in blind validation!).**
   - `B` alone saved `14.22 ms` vs predicted `17.36 ms` (`−3.14 ms` residual).
   - `S` alone saved `6.25 ms` vs predicted `3.97 ms` (`+2.28 ms` residual).
   - `BSW` together saved `21.65 ms` vs predicted `21.41 ms` (`+0.24 ms`, exact!).
   - Kept here explicitly rather than fitted away: it reveals a `~2.3–3.1 ms` coupling between scratch allocation/free and fresh-output page-fault/RFO costs.

## 2. Blind validation (`n = 19` archived i9 experiments, zero intervention fitting)

- **RMSE:** `1.20 ms` | **MAE:** `0.72 ms` | **Signed bias:** `+0.14 ms`
- **Strict 95% CI coverage:** `16 / 19` (the 3 misses are `or-B`, `or-S` above, and `fr-x8` at `+3.07 ms` because `quirky-hopper`'s blind `sim` estimate is 12% conservative — matching `sim/README.md`'s `0.89×`).
- **Class accuracy:** `18 / 19` (only miss: `pf-128k` predicted `136.11` vs measured `136.60`, error `−0.49 ms`, crossing the arbitrary `0.988` label).

## 3. Three-tier Pareto frontier (`base_dram = 3.15 GB`, non-additive `c = 0.88 [0.71, 1.02]`, `N = 10,000` MC)

| Tier | Stack | Wall p50 [p10, p90] (ms) | DRAM (GB / B/B) | WS (KiB/w) | Gap left (ms) | New `unsafe` |
|---|---|---:|---:|---:|---:|---:|
| **Tier 1 (SAFE, self-contained)** | `b2v9 + A2 + C1-mpw + FlatQ + C3-tile8` | **117.8** [116.3, 119.3] | 2.74 / 3.27 | **1,976** (`< 2 MiB`) | +34.0 | **0** |
| **Tier 2 (risk-bearing, no EXT-A1)** | `b2v9 + A2 + C1-mpw + FlatQ + C2` | **114.4** [110.9, 117.7] | 1.99 / 2.37 | 1,097 | +30.5 | 1 |
| **Tier 3 (full non-HELD, +EXT-A1)** | `A1 + b2v9 + A2 + C1-mpw + C2` | **110.1** [106.5, 113.6] | 1.96 / 2.33 | 1,088 | +26.2 | 2 |
| *Tier 3 alt (+LB64, `h06` risk!)* | `A1 + b2v9 + LB64 + A2 + C1-mpw + C2` | *109.5* [105.8, 112.9] | 2.04 / 2.44 | 1,152 | +25.6 | 3 |
| *HELD ref (DO NOT REOPEN)* | `2M-pages + A1 + b2v9 + A2 + C1-mpw` | *105.8* [102.8, 108.5] | 3.06 / 3.65 | 1,967 | +21.9 | 1 |

**Key strategic findings:**
- **`b2v9` beats `H81`**, **`C1-mpw` beats `C1-l3`/`S1a`/`S1b`/`S2`**, **`FlatQ` dominates `C3-tier2`**, and **`LB64` adds only `−0.36 to −0.63 ms` on Wikidata while pushing WS `+64 KiB`, DRAM `+0.08 GB`, `+1` `unsafe`, and regressing `h06` `+0.59% D / +0.53% J`**.
- **Wave 2 build recommendation:** `b2v9 + A2` (`122.2 ms [121.3, 123.0]`, `0` new `unsafe`, `0` `h06` risk) — disjoint patches (`retained.rs` vs `program.rs` / `open.rs` / `contiguous.rs`) — verified directly with exactness, `h06`, malformed inputs, and `2M_10w` Cachegrind.
- **Where the remaining gap MUST come from:** Even after `A1 + b2v9 + A2 + C1-mpw + C2` (`110.1 ms`), **`26.2 ms` wall (`~266 core-ms`, `39.6%` of remaining algorithmic work)** must come from **`Huffman` (14.0 ms) + remaining `A1` front (9.5 ms) + `UC` inverse-BWT pool (47.0 ms)**.

## Pins & Sources

- Base: `origin/master` `29ce1ebc829a26a7701a88988df7dc0b1af9ec30c` (`v0.5.38` + `#4027`)
- Checkpoints: `claude/loving-goodall-dg1hv3@396adb69`, `claude/quirky-hopper-j5ap9r@e1a43808`, `claude/focused-mayer-sr9l03@b95d013c`
- Competing controls: `research/ten-worker-memory-traffic@b4c206f9` (`A2`), `research/combined-h81-s-lb64-i9@b12a6570` (`H81+LB64`), `research/cheap-strip-constructor@c57a5706` (`b2v9`), `research/ten-worker-l3-residency@68dcc974` (`C1/C2/C3`), `research/decode-parallel-multicore-scaling@16b955ae` (`C1/C2/C3`), `research/direct-multicore-scaling@578e0e12` (`S1a/S1b/S2/F1`), `claude/kind-davinci-g6kqat@a7e2fee2` (`E1 STOP`).
