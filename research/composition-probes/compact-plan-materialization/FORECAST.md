# Price Ceiling, L3 Simulation, Overlap & Frozen Forecasts

Base: `master` at `d870a2a507eedc3171ce3de4f20aa15831b74179`.
Calibration anchors:
- PR `#4114` (`daae1146a249690f725be8097e7dd93dae6b7bb3`, A2 i9-10900K readback, 10 unrestricted threads, Wikidata x4, 0.839 GB output): `master` (`a60552ac`) **127.09 ms**, **1.414 GB R + 1.840 GB W = 3.254 GB**; `A2` **127.55 ms** (`1.0044 [1.0019, 1.0069]`), **+160 MB R (+2,690 lines/blk), -25 MB W**, **+151 MB total [127, 175]**, **+9.6 ms user time**. Dead-line DRAM load stall vs L3: **20–24 cyc** (range `[12, 32]`); `rep stosb` fill: **12–15 cyc** `[11, 19]`; 4.89 GHz × 10 workers (`1 ms = 48.9M` core-cycles).
- PR `#4111` (`e332590763d5760baada98188a9f3f83b0f0150c`, `b2v9`): RLE1 candidate discovery while linking strips (weighted Callgrind model `0.962/0.961` on Wikidata; orthogonal to tape & `Program` dictionary layout).
- 2 KiB shared frame pool (`claude/loving-goodall-dg1hv3@54b17ed5`): pools `s.rle`, tape, and transient frames.

## 1. Calibrated 10-Worker Shared-L3 Simulation

To avoid PR `#4114`'s per-worker L3-slice flaw (2 MiB/worker missed A2's +160 MB reads), `scripts/sim_l3_fast.c` models a **shared 20 MiB 16-way inclusive L3** (20,480 sets × 16 ways) with all 10 workers contending, `Pool::take` window-40 LIFO buffer reuse, and the `rep stosb` claim flag on fresh output lines (`out` DRAM_R = 0).

Calibration (`ship_nofill - ship`, Wikidata x4, 932 Open blocks, `data/sim_l3_results.txt`):

| Policy (`S=0` file order) | Simulated Δ DRAM_R (lines/blk) | Simulated Δ R (MB) | PR `#4114` Measured A2 |
|---|---:|---:|---:|
| LRU (`P=0`) | +2,578 | +153.8 MB | +2,690 (+160 MB) |
| Random (`P=1`) | +2,743 | +163.6 MB | +2,690 (+160 MB) |
| QLRU (`P=2`) | +2,982 | +177.9 MB | +2,690 (+160 MB) |

**Caveat:** This is a calibrated trace simulation, **not** an i9 IMC measurement. Per PR `#4114`, memory-controller readback is required before attributing wall-clock gains from simulated traffic alone.

## 2. Simulated DRAM Traffic Deltas vs `ship` (Wikidata x4, 932 Open Blocks)

| Arm | Policy / Order | Δ DRAM_R (lines/blk, MB) | Δ DRAM_W (lines/blk, MB) | Δ Total (MB) | R-stall Budget (`22 cyc/R`, `[12, 32]`) |
|---|---|---:|---:|---:|---:|
| `tag128_256` | LRU S=0 | -1,586 (-94.6) | -2,294 (-136.8) | -231.4 | -0.67 ms `[-0.97, -0.36]` |
| `tag128_256` | Random S=0 | -1,303 (-77.7) | -1,884 (-112.4) | -190.1 | -0.55 ms `[-0.79, -0.30]` |
| `tag128_256` | QLRU S=0 | -1,849 (-110.3) | -2,349 (-140.1) | -250.4 | -0.78 ms `[-1.13, -0.42]` |
| `tag128_256` | Random S=1 | -1,473 (-87.9) | -1,980 (-118.1) | -206.0 | -0.62 ms `[-0.90, -0.34]` |
| `tag128_256` | QLRU S=2 | -2,011 (-120.0) | -2,263 (-135.0) | -254.9 | -0.84 ms `[-1.23, -0.46]` |
| `tag128_512` | Random / QLRU S=0 | -1,163 / -1,651 | -1,675 / -2,083 | -169.3 / -222.7 | -0.49 / -0.69 ms |
| `mask8_256` | Random / QLRU S=0 | -1,131 / -1,609 | -1,630 / -2,033 | -164.7 / -217.2 | -0.47 / -0.67 ms |
| `d1d2` (`inline8`) | Random S=0 / QLRU S=2 | -313 / -404 | -242 / -284 | -33.1 / -41.0 | -0.13 / -0.17 ms |
| **`tag128_d2`** | LRU S=0 | **-1,899 (-113.3)** | **-2,579 (-153.8)** | **-267.1** | **-0.80 ms `[-1.16, -0.43]`** |
| **`tag128_d2`** | Random S=0 | **-1,593 (-95.0)** | **-2,111 (-125.9)** | **-220.9** | **-0.67 ms `[-0.97, -0.36]`** |
| **`tag128_d2`** | QLRU S=0 | **-2,214 (-132.1)** | **-2,641 (-157.5)** | **-289.6** | **-0.93 ms `[-1.35, -0.51]`** |
| **`tag128_d2`** | Random S=1 | **-1,784 (-106.4)** | **-2,217 (-132.2)** | **-238.7** | **-0.75 ms `[-1.09, -0.41]`** |
| **`tag128_d2`** | QLRU S=2 | **-2,390 (-142.6)** | **-2,546 (-151.9)** | **-294.4** | **-1.00 ms `[-1.46, -0.55]`** |
| `m5` (drop copy) | LRU / Random / QLRU S=0 | +4 / -1 / +66 | +4 / +1 / +93 | +0.5 / +0.0 / +9.5 | **0.00 to +0.03 ms (noise/worse)** |

## 3. Overlap with `b2v9` (`#4111`) and 2 KiB Shared Frame Pool (`54b17ed5`)

- **With `b2v9` (PR `#4111`):** ~**0% overlap** in mechanism (`b2v9` moves RLE1 start detection into strip linking; `tag128-biased` / `inline8` alter `out_tail_tour` tape and `Program` dictionary representation).
- **With 2 KiB shared frame pool (`fp_tag128_d2 - frame_pool`):**

| Policy / Order | Solo Δ (R, W) lines/blk | Residual on Pool (R, W) | Overlap (R, W) | Peak Live 2 KiB Frames | Pool RSS Δ |
|---|---:|---:|---:|---:|---:|
| LRU S=0 | (-1,899, -2,579) | (-258, -254) | (86.4%, 90.2%) | 1,790 → 1,110 (**-38.0%**) | **-1.33 MiB** |
| Random S=0 | (-1,593, -2,111) | (-300, -256) | (81.2%, 87.9%) | 1,790 → 1,110 (**-38.0%**) | **-1.33 MiB** |
| QLRU S=0 | (-2,214, -2,641) | (-290, -260) | (86.9%, 90.2%) | 1,790 → 1,110 (**-38.0%**) | **-1.33 MiB** |
| Random S=1 | (-1,784, -2,217) | (-491, -424) | (72.5%, 80.9%) | 1,851 → 1,149 (**-37.9%**) | **-1.37 MiB** |
| QLRU S=2 | (-2,390, -2,546) | (-445, -395) | (81.4%, 84.5%) | 1,818 → 1,154 (**-36.5%**) | **-1.30 MiB** |

Interpretation: ~**85–95% of `tag128`'s tape DRAM saving overlaps with the frame pool**, while **`Program` dictionary savings (`d1d2`: -313 to -404 R, -242 to -293 W) account for essentially the entire residual**. Separately, `tag128` materially lowers the pool's **peak live frame count by 36.5–38.0% (-1.30 to -1.37 MiB)**.

## 4. Constructor-First Price Ceiling vs Measured Callgrind CPU Cost

Pure DRAM R-stall price ceiling for `tag128_d2` vs `ship` on Wikidata x4 (4 × 26.57M = 106.3M visits; computed by `scripts/model_forecast.py`):

- **Low (`12 cyc/R`):** `22.5M` core-cycles = **0.46 ms** `[0.36, 0.55]` → **0.21 cyc/visit**
- **Mid (`22 cyc/R`):** `41.2M` core-cycles = **0.84 ms** `[0.67, 1.00]` → **0.39 cyc/visit**
- **High (`32 cyc/R`):** `60.0M` core-cycles = **1.23 ms** `[0.97, 1.46]` → **0.56 cyc/visit** (upper corner `0.67 cyc/visit`)
- **Stacked on 2 KiB frame pool (mid `22 cyc/R`):** `0.11 – 0.21 ms` → **~0.05 – 0.10 cyc/visit**.

(Write-traffic savings of `-126` to `-158 MB` add secondary headroom only when DRAM bandwidth is saturated; PR `#4114` showed A2's `-25 MB W` did not prevent slowdown when R rose.)

Deterministic Callgrind (`--branch-sim=yes`, `bench_mat --time ... 1 1 1`, which runs **1 warmup + 1 timed decode** plus one FNV-1a pass in `bench_mat::main`; exact per-function sums via `scripts/analyze_cg_exact.py`):

| Corpus / Arm | ex-main Ir | Δ Ir (ex-main) | Total Bcm | Δ Bcm | `chase` Ir / Bcm | `spell` (avx2+scalar+emit) Ir / Bcm |
|---|---:|---:|---:|---:|---:|---:|
| **Wikidata x1** `p0-base` | 5,114.61M | — | 23.04M | — | 473.40M / **0.87M** | 782.26M / **5.94M** |
| **Wikidata x1** `p1-m5-nostrips` | 5,155.33M | +40.72M (+0.80%) | 22.61M | -0.43M | 473.40M / 0.86M | 782.26M / 5.94M |
| **Wikidata x1** `p2-d1d2-inline8` (scalar spell) | 5,073.61M | -41.00M (-0.80%) | 29.87M | +6.83M | 473.40M / 0.86M | scalar |
| **Wikidata x1** `p4-tag128-d2-12l-avx2` | 6,003.19M | +888.59M (+17.37%) | 40.18M | +17.14M | 1,498.83M / 13.40M | 603.19M / 9.60M |
| **Wikidata x1** `p5-tag128-d2-branchless` | 6,027.90M | +913.30M (+17.86%) | 32.31M | +9.27M | 1,521.80M / 5.55M | 603.19M / 9.60M |
| **Wikidata x1** `p6-tag128-d2-tight` | 5,989.89M | **+875.28M (+17.11%)** | **31.73M** | **+8.69M** | **1,485.40M / 4.98M** | **603.19M / 9.60M** |
| **Distinct c00** `p0-base` | 12,624.58M | — | 47.12M | — | 1,256.74M / 2.09M | 1,963.63M / 9.57M |
| **Distinct c00** `p5-tag128-d2-branchless` | 15,545.46M | **+2,920.88M (+23.14%)** | **77.20M** | **+30.07M** | 4,170.40M / 16.46M | 1,826.98M / 22.59M |

### Exact Root-Cause Attribution (Line-Level Callgrind)
1. **`chase` (`run_out_tag128_const_bits`):** In `p6`, `while i < take` accounts for **3.16M Bcm** (63.5% of `chase`'s 4.98M Bcm) and scalar per-code packing adds **+1,012M Ir** (2× pass = **+19.0 Ir/code**).
2. **`spell` (`spell_tag128_d2_avx2`):** Saves **-179.07M Ir (-22.9%)** on Wikidata and **-136.65M Ir (-7.0%)** on distinct, **but `inline8` breaks branch predictability**: `if len != LONG` alone causes **3.47M Bcm** on Wikidata (`>8` = **46.67%** of word visits, near maximum 50/50 entropy!) and **11.16M Bcm** on distinct (`>8` = **33.3%** of word visits!). The 18-byte scalar page-tail fallback adds another `58.5M Ir / 1.06M Bcm` (Wikidata) and `174.2M Ir / 3.41M Bcm` (distinct).

## 5. Frozen Whole-Call Forecast (Unmeasured on i9)

Comparing `p6` (`tag128-biased` + `inline8`, scalar `chase` encoder) against `master` (`a60552ac` / `d870a2a5`, **127.09 ms** at 10 threads on i9-10900K, Wikidata x4):

- **Single-pass x4 added CPU work** (`dIr` = `4 × 437.6M = +1,750.6M Ir`; `dBcm` = `4 × 4.35M = +17.4M Bcm`):
  - At i9 IPC `[2.0, 3.0]` Ir/cyc: `+11.9` to `+17.9 ms`
  - Branch mispredict penalty (`15 cyc/Bcm`): **`+5.3 ms`**
- **DRAM R-stall saving:** `-0.84 ms` `[-1.46, -0.36] ms` (solo); `-0.11` to `-0.21 ms` (stacked on 2 KiB frame pool).
- **Frozen whole-call ratio (`p6 / master`, Wikidata x4, 10 threads, unmeasured i9):**
  - **Solo:** **~`1.09 – 1.16×` (slower by `+11` to `+20 ms`)** — **VERDICT: `STOP`**.
  - **Stacked on 2 KiB frame pool:** **~`1.10 – 1.17×`** — **VERDICT: `STOP`**.
  - **Distinct blocks:** strictly worse (`+23.1% Ir`, `+30.1M Bcm`).

## 6. Joint Ranking and Reopening Condition

| Rank | Mechanism | Active-Set / Traffic Win | CPU Cost (Callgrind) | Verdict |
|---:|---|---|---|---|
| 1 (future reopen only) | `tag128-biased` **with SIMD/table `chase` encoder + `inline16`** (no `D2`) | -104 to -167 KiB/blk tape; **-38% peak 2 KiB frames (-1.33 MiB)**; -190 to -255 MB DRAM solo | Untested; **must hit `<= 0.39 cyc/visit` net solo** (or `<= 0.08` on pool) with zero `LONG` Bcm regression | **Not built; only viable reopen path** |
| 2 | `p6`: `tag128-biased` + `inline8` (scalar `chase` encoder) | -221 to -294 MB DRAM solo; -36.5 to -38.0% peak 2 KiB frames | **+875.3M Ir (+17.1%), +8.69M Bcm** (wikidata); **+2,920.9M Ir (+23.1%), +30.07M Bcm** (distinct `p5`) | **STOP** (fails price ceiling by >10×) |
| 3 | `D1` alone (elide `0..256`, keep `inline16`) | -4.25 KiB/blk (~-0.03 ms R-stall) | Small `idx - 256` overhead, 0 `LONG` Bcm penalty | **Not pursued** (too small alone) |
| 4 | `D2` (`inline8` dictionary shrinking) | -13.0 / -21.0 KiB/blk (-0.13 to -0.17 ms R-stall) | **+3.47M Bcm (wikidata) / +11.16M Bcm (distinct)** on `len != LONG` | **STOP** |
| 5 | `M5` (drop `r.strips` copy) | 0 B `edges.len()`, 0 L3 lines (`-1` to `+66` sim R) | **+40.7M Ir (+0.80%)**, -0.43M Bcm | **STOP** |
| 6 | `mask8` (1 B tag per 8 codes) | Dominated by `tag128` (-165 to -217 MB vs -190 to -255 MB) | — | **STOP** (dominated) |
| 7 | `fixed-b` bit packing | Dominated by `tag128` (155.6 / 306.4 KiB vs 131.9 / 253.3 KiB) | Bitstream unpack overhead | **STOP** (dominated) |
| 8 | `D4` (flat slab + `u32(off,len)`) | Only 3.8 / 6.3 KiB over `D2` | Dependent load on 18–24% of visits | **STOP** |
| 9 | `strips` 12 B → 8 B packing | Fails fit (0.64% / 0.52% `>4,095`, `max_w=32,050`) | Escape overhead | **STOP** |
| 10 | `D3` (dead-word pruning) | 0.26 / 0.11 KiB/blk (0.11% / 0.05% dead codes) | Pruning pass | **STOP** |
