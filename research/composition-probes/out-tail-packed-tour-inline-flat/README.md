# Zero-RSS `out`-Tail Paged Tour × Out-Scratch Flat (`OT2_U16_OSF`)

**Investigation:** `decoder-composition--out-tail-packed-tour-inline-flat`  
**Mechanism:** `out-tail-paged-packed-tour-rank-inline-flat`  
**Base pin:** `origin/master` `4a099ad671c4f08ca6ab8c06fd35eaf7c1795347` (continued from preserved snapshot `0c0e63fde2b4d9811175e6f295c8aff9fe2e1c5d`)  
**Safety & isolation:** `#![forbid(unsafe_code)]`; zero edits to repository `src/`; isolated builds in `target/out-tail-tour/`.  
**Corpus:** Pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) and `wikidata.raw` (SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).  
**Host:** Shared 2-vCPU cloud VM (`Intel Xeon @ 2.30 GHz`, `32 KiB` L1d, `256 KiB` L2, `45 MiB` L3, `7.8 GiB` RAM; Rust `1.99.1`). VM diagnostic only — no production `src/` edit and no i9 speed claim.

---

## Executive Summary

PRs #3070 and #3072 demonstrated that composing immediate flat spelling (`Flat`) with 96-anchor absorbing-sentinel touring (`Tour`) yields super-additive CPU reductions (`FT/U ≈ 0.90–0.94`), but at a prohibitive memory cost (`+2,584 KiB/worker`: `2,168 KiB/w` for 96 independent `Vec<u16>` tapes + `416 KiB/w` for `Flat`'s `512 KiB` `spelling` arena), causing the i9 paid readback (`2026-12-12-sentinel-tour-paid-readback.md`, `2026-12-12-1607-physical-issue.md`) to fail the RSS gate (`1.0899×`) and inflate DRAM traffic by `+0.43–0.55 GB/pass`.

This investigation resolves that physical-cost obstruction through two stages of `#![forbid(unsafe_code)]` architectural iteration:

1. **Stage 1 (Negative / Diagnostic Results):** Tested the initial 12 arms (`OT_U16`, `OT_P12`, `OT_FR`, `IF_SH`, `RK_IF_SH` and compositions; all 100% byte-exact).
   - **12-bit packing (`OT_P12`)**: Cut tour tape `-25.0%` (`247.6 -> 185.7 KiB/blk`) and evacuation bytes `-43.8%` (`67.3 -> 37.8 KiB/blk`), but branchless pack/unpack added `+194 ms` CPU (`1.060× C`).
   - **Frontier-priority LIFO recycling (`OT_FR`)**: Cut peak live bytes `-25.0%` (`247.6 -> 185.8 KiB/blk`), verifying streaming page reuse, but interleaving Phase 1 and Phase 2 plus a pre-scan added `+196 ms` CPU (`1.061× C`).
   - **Short-bypass on stock `Elim` (`IF_SH`)**: Kept `spelling` at `96 KiB` (`+0 KiB`), but retaining stock `Elim`'s DAG rule table + `u128` shifts + stack `append()` forfeited ~`150 ms` of `FlatElim`'s induction speedup (`0.983× C` on `seq`, losing on `bz_w2`/`pool_w2`).
   - **Band-width frequency ranking (`RK_IF_SH`)**: Captured **`91.0%` of all visits** in `inline16[0..256]` (`4.0 KiB`, 12.5% of L1d) and rescued `IF_SH` on `bz_w2` (`2371.6 -> 2274.2 ms` worker CPU), but added net overhead once paired with a clean 2-phase tour.
   - **Initial `OutTailU16` (`OT_U16`)**: Eliminated the `2,168 KiB` tour tape (`RSS/C <= 1.003`), but retained `256–505 KiB` in `evac_u16` and lost ~`80–110 ms` to per-visit `if !evacuated && d + INLINE > safe_top` branching (106M checks) and dynamic-slice byte-by-byte LE loops.

2. **Stage 2 Rescue (`OT2_U16_OSF`, `OSF`, `PL_U16_OSF` — Confirmed Positive Result):**
   - **`OutScratchFlat` (`OSF`)**: Runs `FlatSliceElim` directly inside the **already-allocated, disjoint `out[outq_end..]` tail** during `induced()` (`0/932` overflows on Wikidata; clean fallback to `induced_inline_short`), sealing short bands directly into `inline16` and copying+deduplicating only the ~6% surviving `LONG` bands into L2-resident `self.spelling` via a `4 KiB` table in dead `edges`. This retains **100% of `FlatElim`'s induction saving**, sets `FLAT_LONG = false`, keeps `self.spelling` at exact stock **`43.5 KiB` live / `96.0 KiB` cap (`+0 KiB` RSS)**, and even rescues **standalone `Flat` on stock `lanes::walk`** (`OSF` `diag` `seq`: `2588.1 ms` vs `C` `2786.0 ms`, `-7.1%` CPU, `+0.0 MiB` RSS).
   - **`OutTailU16_V2` (`OT2_U16`)**: Uses fixed-size `[u8; 64]`/`[u8; 512]` `u64`-chunked LE transfers, proves a **hoisted per-page invariant** (`d + cnt * INLINE <= safe_top`, eliminating ~100M per-word `safe_top`/`evacuated` checks on short words), and evacuates the remaining ~`68.3 KiB/blk` at the ~72% crossover directly into **dead `self.edges[..m]`** (`904.7 KiB` already allocated, 100% dead after Phase 1). Total retained tour state collapses from **`2,167.8 KiB` to `2.0 KiB`** (`1,084×` reduction; `0.0 KiB` retained `evac` buffer; `78 KiB` *less* walk arena than stock `lanes::walk`).
   - **Composed `OT2_U16_OSF`** (3 balanced randomized rounds × all 7 routes = 21 paired comparisons against both `C` and unpatched stock `U`):
     - **`21/21` paired CPU wins over `C`** (`0.8955–0.9329× C`, `-6.7%` to `-10.5%`),
     - **`21/21` paired CPU wins over unpatched stock `U`** (`0.8949–0.9372× U`, `-6.3%` to `-10.5%`),
     - **`7/7` routes `RSS/C <= 1.0137`** (5 of 7 routes `RSS/C < 1.000`, vs `FT_REF`'s `1.0308–1.1359× C`),
     - **Dominates `FT_REF` on `decode_pooled` (`pool_w2` `0.8955× C` vs `0.9539×`, `pool_w3` `0.9108× C` vs `0.9239×`)** while cutting peak RSS `-6.2` to `-8.8 MiB` (`61.1 vs 67.3 MiB` at `pool_w2`; `69.0 vs 77.8 MiB` at `pool_w3`).

---

## Reconsideration Against #3173, #3183, and Seat D (#3153 / #3178)

The 12–13 December physical and validation findings sharpen where `OT2_U16_OSF` actually has leverage:
- **Public `BzReader` (serial scanner regime):** As Seat D (`2026-12-12-1607-physical-issue.md`) and #3153 (`scanner-worker-swap`) proved, at 8+ workers the sole serial scanner caps wall time and hides worker CPU savings behind `JobRecv` idle wait. Eliminating the `2.58 MiB/w` RSS and L3 bloat fixes `Tour`'s RSS gate failure and DRAM traffic surge, **not** `BzReader`'s serial scanner floor.
- **Whole-block parallel pool (`decode_pooled` / PSHL, the current `5.52 GB/s` / `151.92 ms` ×4 baseline cited in `2026-12-13-validation-and-implementation-review.md`):** PSHL removes the serial scanner altogether, so worker CPU and DRAM traffic directly determine wall time. In our `pool_w2`/`pool_w3` measurements (no serial scanner), `OT2_U16_OSF` both outperforms `FT_REF` in CPU (`0.8955–0.9108× C`) and eliminates `FT_REF`'s `+9.1%..+13.6%` RSS penalty (`0.9946–1.0126× C`), with coarse whole-block output granularity (zero reader-fold fragmentation, respecting #3178).
- **Recommended next step:** Prepare a clean, frozen, single-mechanism production port / cooperative i9 workstation recipe testing `OT2_U16_OSF` inside PSHL (`decode_pooled`) and `BzReader` on i9-10900K (measuring IMC DRAM traffic, peak RSS, and wall time at 8–10 workers). No workstation run is queued here.

---

## Pre-Timing Exactness Verification

All 20 overlay arms + unpatched stock `U` passed 100% before timing:
1. `test_edge`: `PASS test_edge: valid=11 damaged=45 (errs=45) arms=20` — 11 synthetic/adversarial valid corpora (empty, 1-byte, single-run 100k, alternating 200k, Fibonacci 500k, periodic mixed levels 1 & 9, doubling 880k, random 300k, all-256-bytes 400k, multi-stream) + 45 truncated/corrupt/bit-flipped streams across `seq`, `bz_w2`, `pool_w2`.
2. Full Wikidata ×4 byte-for-byte parity (`838,800,784` B, `1,724` blocks, fold `2207528678264994632`) across `seq`, `bz_w2`, `pool_w2`: 36/36 Stage 1 checks (`results/verify_wikidata_x4.tsv`) + 27/27 Stage 2 checks (`results/verify_rescue_x4.tsv`), `932/932` Open admissions, `932/932` tours (`106,270,324` visits), `0/932` `OSF` overflows.
3. Zero edits to repository `src/` (`git diff origin/master -- src/` empty).

---

## Stage 1 & Stage 2 Diagnostic Dissection (`results/diag.tsv`, `results/diag_rescue.tsv`)

### Stage 1 Diagnostic (`seq` timed `main_run_ns` & parallel `worker_run_ns`, Wikidata ×4)

| Arm | `seq` Main CPU ms | `bz_w2` Worker CPU ms | `pool_w2` Worker CPU ms | `pool_w2` RSS MiB | Peak Tour+Evac KiB | Peak Spell KiB | Tape KiB/blk | Evac KiB/blk | Top256 Hit% |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `C` | 2795.5 | 2312.8 | 2608.8 | 61.8 | 0.0 | 96.0 | 0.0 | 0.0 | — |
| `FT_REF` | 2523.4 | 2142.6 | 2387.1 | 67.5 | 2167.8 | 512.0 | 222.7 | 0.0 | — |
| `OT_U16` | 2770.1 | 2322.1 | 2642.6 | 62.0 | 408.0 | 96.0 | 247.6 | 67.3 | — |
| `OT_P12` | 2964.1 | 2470.2 | 2764.8 | 61.6 | 258.0 | 96.0 | 185.7 | 37.8 | — |
| `OT_FR` | 2966.2 | 2487.9 | 2743.8 | 62.2 | 259.0 | 96.0 | 185.8 | 50.5 | — |
| `IF_SH` | 2747.3 | 2371.6 | 2656.4 | 63.2 | 0.0 | 96.0 | 0.0 | 0.0 | — |
| `RK_IF_SH` | 2739.8 | 2274.2 | 2631.5 | 62.7 | 0.0 | 96.0 | 0.0 | 0.0 | 91.0% |
| `OT_U16_IF` | 2681.3 | 2351.4 | 2642.3 | 63.0 | 507.0 | 96.0 | 247.6 | 67.3 | — |
| `OT_U16_RKIF` | 2677.5 | 2369.6 | 2644.6 | 63.3 | 408.0 | 96.0 | 247.6 | 67.3 | 91.0% |

### Stage 2 Rescue Diagnostic (`results/diag_rescue.tsv`)

| Arm | `seq` Main CPU ms | `bz_w2` Worker CPU ms | `pool_w2` Worker CPU ms | `seq` / `bz_w2` / `pool_w2` RSS MiB | Peak Tour+Evac KiB | Peak Spell KiB |
|---|---:|---:|---:|---|---:|---:|
| `C` | 2786.0 | 2351.1 | 2657.0 | 53.3 / 88.1 / 61.9 | 0.0 | 96.0 |
| `T_REF` | 2526.0 | 2218.8 | 2609.1 | 54.8 / 90.4 / 66.8 | 2167.8 | 96.0 |
| `FT_REF` | 2494.0 | 2149.4 | 2499.4 | 55.5 / 91.6 / 68.2 | 2167.8 | 512.0 |
| `OSF` | 2588.1 | 2229.2 | 2652.6 | 53.3 / 89.5 / 63.2 | 0.0 | 96.0 |
| `OT2_U16` | 2629.2 | 2279.6 | 2655.3 | 53.3 / 88.8 / 61.4 | **2.0** | 96.0 |
| `OT2_U16_OSF` | 2526.4 | **2179.7** | 2577.5 | **53.2 / 87.8 / 63.0** | **2.0** | **96.0** |
| `OT2_U16_RKOSF` | **2462.5** | 2251.9 | 2586.5 | **53.2 / 87.4 / 63.4** | **2.0** | **96.0** |
| `PL_U16_OSF` | 2560.5 | 2191.6 | **2483.1** | 54.1 / 89.5 / 63.6 | 1093.0 | 96.0 |

---

## Stage 2 Balanced Randomized Confirmation (`results/stage2_confirm.tsv`)

3 balanced randomized rounds across all 7 routes (`U`, `C`, `FT_REF`, `OT2_U16_OSF`; Round 1 also includes `OT2_U16_RKOSF` and `PL_U16_OSF`; `98` timed ×4 runs, `seed=20262212`). Note: stopped at 3 full rounds (rather than 7) to honour the 14:21 UTC custody cutoff on the shared 2-vCPU VM; all raw rows are preserved in `results/stage2_confirm.tsv` and summarized in `results/SUMMARY.md`.

| Route | `OT2_U16_OSF` CPU/C [lo,hi] (wins) | `OT2_U16_OSF` CPU/U (wins) | `FT_REF` CPU/U (wins) | `OT2_U16_OSF` RSS MiB (`RSS/C`) | `FT_REF` RSS MiB (`RSS/C`) |
|---|---|---|---|---:|---:|
| `seq` | **0.9278** [0.8633,0.9579] (3/3) | **0.9012** (3/3) | 0.9028 (3/3) | **53.0** (`0.9996`) | 55.0 (`1.0359`) |
| `bz_w1` | **0.9012** [0.8897,0.9027] (3/3) | **0.8949** (3/3) | 0.9116 (3/3) | **81.0** (`1.0137`) | 82.3 (`1.0308`) |
| `bz_w2` | **0.9329** [0.9046,0.9414] (3/3) | **0.9372** (3/3) | 0.9358 (3/3) | **86.9** (`0.9965`) | 91.2 (`1.0400`) |
| `bz_w3` | **0.9041** [0.9008,0.9120] (3/3) | **0.9101** (3/3) | 0.8958 (3/3) | **93.5** (`0.9961`) | 100.2 (`1.0615`) |
| `pool_w1` | **0.9063** [0.8736,0.9240] (3/3) | **0.9081** (3/3) | 0.9072 (3/3) | **55.0** (`0.9980`) | 57.4 (`1.0400`) |
| `pool_w2` | **0.8955** [0.8819,0.9087] (3/3) | **0.9125** (3/3) | 0.9551 (3/3) | **61.1** (`0.9946`) | 67.3 (`1.0912`) |
| `pool_w3` | **0.9108** [0.9088,0.9163] (3/3) | **0.9236** (3/3) | 0.9316 (3/3) | **69.0** (`1.0126`) | 77.8 (`1.1359`) |

**Retained per-worker capacities (`OT2_U16_OSF` vs `FT_REF` vs stock `C`):**
- Tour + evac scratch: **`2.0 KiB`** (`OT2_U16_OSF`) vs **`2,167.8 KiB`** (`FT_REF`, `1,084×` reduction) vs `80.0 KiB` (`lanes::Arena`, unused by `OT2_U16_OSF`)
- `self.spelling` cap: **`96.0 KiB`** (`OT2_U16_OSF`) vs **`512.0 KiB`** (`FT_REF`, `5.3×` reduction) vs `96.0 KiB` (`C`)
- `self.inline16` cap: `64.0 KiB` (`OT2_U16_OSF`) vs `96.0 KiB` (`FT_REF`) vs `28.0 KiB` (`C`)
- Net retained OpenCells scratch delta vs stock `C`: **`-42 KiB/worker`** (`+2 KiB` tour `+36 KiB` inline16 `-80 KiB` unused `lanes::Arena`), vs **`+2,584 KiB/worker`** for `FT_REF`.

---

## Reproduction

```bash
python3 research/composition-probes/out-tail-packed-tour-inline-flat/build.py
python3 research/composition-probes/out-tail-packed-tour-inline-flat/run_grid.py --exact
python3 research/composition-probes/out-tail-packed-tour-inline-flat/run_grid.py --exact \
  --arms T_REF,OSF,RK_OSF,OT2_U16,PL_U16,OT2_U16_OSF,OT2_U16_RKOSF,PL_U16_OSF,PL_U16_RKOSF \
  --out-name verify_rescue_x4.tsv
python3 research/composition-probes/out-tail-packed-tour-inline-flat/run_grid.py --confirm 3 \
  --arms U,C,FT_REF,OT2_U16_OSF --routes seq,bz_w1,bz_w2,bz_w3,pool_w1,pool_w2,pool_w3
python3 research/composition-probes/out-tail-packed-tour-inline-flat/analyze.py --save
```
