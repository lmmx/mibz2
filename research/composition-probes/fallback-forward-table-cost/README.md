# Cutting fallback CPU and memory cost with a front-fed, shared-arena forward table

**`cand1` (`front-hist-strip-shared`) survives.** On the 4-CPU Xeon VM (directional screen only, not an i9 timing claim), it outperforms shipped `0.5.38` (`a60552acc`) end-to-end across **both** construction and walk (`F + C + E`) **and** cuts 10-worker peak RSS by **23.8% on fresh text** and **21.0% on fresh English Wikipedia** — while bounding mixed-stream dual-table retention to **`3,683,148 B` (`+2.3%` over stock, `-38.4%` vs PR #4037's `5,979,982 B`)**. Wikidata stays level (`10`-thread default planner: wall `0.960 [0.878, 1.050]`, CPU `0.953 [0.875, 1.038]`, RSS `0.998 [0.975, 1.022]`). All outputs match reference bytes and all 56 damaged/truncated/CRC cases produce byte-identical error transcripts on both serial and 4-worker parallel readers.

This is the record of `decoder-composition--fallback-forward-table-cost` (investigation mechanisms: `forward-psi-fast-constructor`, `shared-worker-fallback-arena`) against base `a60552acc7deef25c68515f50932acc87cb3634f`. English Wikipedia is a separately reported secondary target. No production change, queue row, signal, or release is made here.

## 1. Separating construction, walk, and shared-cache pressure

### Existing i9-10900K receipts (`stream-pool-gate-i9`, `stream-placement-i9`, `text-walk-l3`, `text-walk-snoop`)

The verified i9 receipts isolate concurrency pressure from placement:

- In `stream-pool-gate-i9` (`20261224T143615Z`, `text-x8`, 10 unrestricted threads, same placement):
  - `pool` (10 simultaneous walks): **84.03 ms wall, 740 ms CPU**, 110.3 MiB RSS.
  - `pool-c7` (7 concurrent walks): **71.88 ms wall, 525 ms CPU** (-29% CPU).
  - `pool-c6` (6 concurrent walks): **69.69 ms wall, 465 ms CPU** (-37% CPU).
  - `pool-c5` (5 concurrent walks): **70.80 ms wall, 425 ms CPU** (-43% CPU).
  - On `pinned t=10` (same 10 threads, same pinning, only concurrency cap changing): `c5` 410 ms CPU → `c6` 450 ms (+40 ms) → `c7` 520 ms (+70 ms, +5.0 ms wall).
- In `stream-placement-i9` (`20261225T211418Z`, shipped `api`, `text-x8` unrestricted):
  - `t=10` (72.9 MiB RSS, ~6 workers): **59.41 ms wall, 340 ms CPU**.
  - `t=12` (79.2 MiB RSS, ~7 workers): **65.04 ms wall, 430 ms CPU** (+90 ms CPU).
  - `t=8, 16, 20` (89.7–90.0 MiB RSS, ~8 workers): **68.95–70.64 ms wall, 510–520 ms CPU** (+170–180 ms CPU).
- `text-walk-l3` / `text-walk-snoop` established that instructions (`0.997`), L1D misses (`1.001`), and snoop hits (`1.054`) stay flat across the cliff, while stall time per request rises sharply when >6 concurrent `3.43 MiB` walks run simultaneously on the ring/L3.

### Exact 20 MiB 16-way LRU L3 simulation (i9-10900K table footprint)

Source: [l3-sim.txt](results/l3-sim.txt) (table lines alone; streaming `seg.bufs` of `3.18 MiB/w` for `TT` vs `0.88 MiB/w` for Forward add additional pressure not modelled here):

| Active workers | `TT` MiB | `TT` L3 miss % | Forward MiB | Forward L3 miss % |
|---:|---:|---:|---:|---:|
| 5 | 17.17 | 0.00% | 9.59 | 0.00% |
| **6** | **20.60** | **3.48%** | **11.51** | **0.00%** |
| **7** | **24.03** | **16.78%** | **13.43** | **0.00%** |
| **8** | **27.47** | **27.15%** | **15.35** | **0.00%** |
| **10** | **34.33** | **41.72%** | **19.18** | **0.00%** |
| 12 | 41.20 | 51.37% | 23.02 | 13.14% |

The simulated `TT` knee (**6 → 7 → 8 → 10**: 3.5% → 16.8% → 27.2% → 41.7%) matches the real i9 `api` CPU knee (340 → 430 → 510 → 740 ms). Forward cuts the per-worker table from `3.43 MiB` to `1.92 MiB` (payload + bank), keeping 10 concurrent tables inside 20 MiB (though real L3 also serves `seg.bufs`, `ll`, and `out`, and comets' ring/fill-buffer contention remains unmeasured without an i9 run).

### Constructor phase dissection and route choice

Dissecting PR #4037's `strip` on 20 blocks of strictly non-overlapping `text-fresh` and `enwiki-fresh` ([phase-dissection.txt](results/phase-dissection.txt)):

| Phase | `text-fresh` (20 blocks, 6.92M recs) | Share | `enwiki-fresh` (20 blocks, 6.39M recs) | Share |
|---|---:|---:|---:|---:|
| `scatter` | 12.05 ms | 51.3% | 11.45 ms | 50.5% |
| **`hist`** | **7.59 ms** | **32.3%** | **7.01 ms** | **30.9%** |
| `expand` | 2.02 ms | 8.6% | 2.09 ms | 9.2% |
| `ramp` | 1.22 ms | 5.2% | 1.28 ms | 5.6% |
| `exits` + `plan` + `alloc` | 0.65 ms | 2.8% | 0.81 ms | 3.6% |
| **`strip` total `C`** | **23.50 ms** | 100% | **22.66 ms** | 100% |
| `base` (`runs::fill_avx2_trusted`) `C` | **13.83 ms** | — | **11.65 ms** | — |

Key finding: **`strip`'s `scatter` (12.05 ms) is already faster than `base`'s entire fill (13.83 ms).** The entire constructor deficit comes from the redundant second scan over `entries` (`hist`, 7.59 ms — 32% of `C`), `expand` (2.02 ms), and `ramp` (1.22 ms).

**Why Route A (cheaper forward-Ψ constructor) beats Route B (smaller backward-LF table at shipped construction cost):**
- All byte-packed backward-LF routes at 2.25–2.50 MB (`paired`, `six`, `cursor`, `staged` in #4031; `LF16` in #4033; common-letter folding in `enwiki-fallback-route`) are already stopped.
- A 3-byte `LF` layout (`2.70 MB`) is still 35% larger than forward-Ψ (`2.00 MiB`), requires a separate `F` lookup for the emitted byte, and either touches two cache lines per step (split plane) or divides by 21 per step (interleaved).
- Meanwhile, `runs::front_avx2_u8` **already** has `(c, len, pos)` in registers on the fallback path (separate from Wikidata's `front_ranks` / `split16`), so moving the per-tile histogram into `front_avx2_u8` eliminates the redundant `hist` pass completely.

Micro-isolation ([phase-dissection.txt](results/phase-dissection.txt), [cache_sim.py](cache_sim.py)) also explained the L2/VM trade-off:
- Constructor cache simulation (i9-10900K: 32 KiB 8w L1D, 256 KiB 4w L2, 64-entry 4w DTLB):
  - `shipped_fill`: `67.7k` L2 misses, `52.6k` wb, `1.1k` DTLB, **`8.55 B/row`**
  - `strip_build`: `96.0k` L2 misses, `63.0k` wb, `8.6k` DTLB, **`11.31 B/row`**
  - `direct_staged` (30-entry L1D line buffer, no `ramp`/`expand`): `54.0k` L2 misses (**-44% vs strip**), `28.2k` wb (**-55%**), `2.6k` DTLB (**-70%**), **`5.85 B/row` (-32% vs shipped)**
- However, on the 2 MiB-L2 Xeon VM, `stage_only` (13.35 ms) and `direct_line` (16.88 ms) were both slower than `strip`'s branchless `scatter` (12.08 ms), because `strip`'s 1.8 MiB arena fits in a 2 MiB L2. We therefore kept `strip`'s branchless `ramp` + `scatter` + `expand` for both candidates and noted `direct_staged` as an i9-only follow-up if constructor L2/DTLB pressure shows up physically.

## 2. Two candidates built and verified

Built from clean git archives of `a60552acc` via [build_arms.py](build_arms.py) and [forward_shared.rs](forward_shared.rs):

- **`cand1` (`front-hist-strip-shared`)**:
  1. `runs::front_avx2_u8` emits lazy `tile_hist` (`Box<[[u16; 256]; 19]>`, zeroed per active tile row only) + `tile_hi` directly while writing run records (`b.max_len <= 900_000`; cleared on any `Runs` mutation or error return).
  2. Shared `Segmented::tt` backing (`tt.0: Vec<u32>`): `arena` (2.00 MiB, 64B-aligned), `ramp` (128 KiB), and `tag` (64 KiB) all fit in **`574,499 u32` (`2,297,996 B`)**.
  3. On fallback to ordinary `runs::fill`, `try_reserve_exact(n + 8 - tt.len())` prevents `Vec::reserve` from doubling `574k → 1.15M` (`4.60 MB → 3.60 MB`).
  4. Sparse `tag` clearing: clears only the ~550 lines tagged on the previous call instead of zeroing 64 KiB (full-zeros once whenever `note_tt_overwritten()` fires).
- **`cand2` (`strip-shared-no-front`)**:
  - Identical shared `tt.0` + `try_reserve_exact` + sparse `tag` clear, **with zero changes to `src/runs.rs`**, using an internal `u32` histogram (measured ~10% faster than `strip`'s `u16` histogram).

### Dual-table retention bound (mixed stream `A B A C B A B A`, 6,399,636 bytes)

Source: [retention-fixed.txt](results/retention-fixed.txt). `A` (899,950 rows) hits the forward table; `B` (899,948 rows) genuinely refuses geometry and runs ordinary `runs::fill`; `C` (99,992 rows) is below minimum.

| Implementation | Pure-hit link (`step 0 A`) | Mixed-stream peak link (`step 1–7`) | Excess vs stock | `seg.bufs` on `A` | `seg.bufs` on `B` |
|---|---:|---:|---:|---:|---:|
| `base` (stock 0.5.38) | `3,599,832 B` | `3,599,832 B` | `+0 B` (`0.0%`) | `2,143,821 B` | `2,401,509 B` |
| `strip` (PR #4037) | `2,380,158 B` | `5,979,982 B` | `+2,380,150 B` (`+66.1%`) | `915,310 B` | `3,041,236 B` |
| `cand1`/`cand2` (before `try_reserve_exact`) | `2,381,320 B` | `4,679,316 B` | `+1,079,484 B` (`+30.0%`) | `915,310 B` | `3,051,973 B` |
| **`cand1`/`cand2` (with `try_reserve_exact`)** | **`2,381,320 B`** | **`3,683,148 B`** | **`+83,316 B` (`+2.3%`, `-38.4%` vs `strip`)** | **`915,310 B`** (`-57.3%`) | `3,051,973 B` |

The remaining `+83 KiB` is `pieces` (`78 KiB`) + `marks` (`4 KiB`) + `used_tag_lines` (`1.1 KiB`). All 56 `seg.bufs` on `B` reflect `seg.bufs[0]` having grown to `915,310 B` during `A`.

## 3. Non-overlapping benchmarks (VM directional screen only)

Inputs ([corpora.sha256](results/corpora.sha256), [fresh-enwiki-windows.tsv](results/fresh-enwiki-windows.tsv)):
- `text-fresh.bz2` (`49,600,000 B`): built from `frontier/deltas/*.md` + `docs/site/**/*.md` (strictly disjoint from `docs/journal/`).
- `enwiki-fresh.bz2` (`95,400,000 B`, 106 blocks): 12 fresh 2 MB ranges (`f00..f11`) from `enwiki-20261201-pages-articles.xml.bz2`, checked **0 bytes overlap** against all 49 prior windows (`u00..u11`, `e00..e11`, `h00..h11`, `v00..v11`, `v12`).
- `pattern.bz2` (`10,040,000 B`), `random.bz2` (`4,500,000 B`), `wikidata.bz2` (`209,700,196 B`, 431 blocks, `wikidata-20261019`).

### Exact `F + C + E` stage breakdown (9 rounds, median ms, [stage-bench.txt](results/stage-bench.txt))

| Corpus | Arm | `tile_hist` hits | `F` (`front_compact`) | `C + E` (`invert_runs`) | **`F + C + E`** | vs `base` | vs `cand2` |
|---|---|---:|---:|---:|---:|---:|---:|
| `text-fresh` (50 blks) | `base` | 0/50 | 44.55 | 150.01 | **193.95** | 1.000× | 0.999× |
| `text-fresh` (50 blks) | `cand2` | 0/50 | 44.63 | 149.18 | **194.08** | 1.001× | 1.000× |
| `text-fresh` (50 blks) | **`cand1`** | **50/50** | 53.01 (+8.46) | **123.83 (-26.18)** | **177.54** | **0.915× (-8.5%)** | **0.915× (-8.5%)** |
| `enwiki-fresh` (50 blks) | `base` | 0/50 | 38.29 | 129.44 | **168.64** | 1.000× | 0.922× |
| `enwiki-fresh` (50 blks) | `cand2` | 0/50 | 39.97 | 143.02 | **183.00** | 1.085× | 1.000× |
| `enwiki-fresh` (50 blks) | **`cand1`** | **50/50** | 47.17 (+8.88) | **117.25 (-12.19)** | **161.00** | **0.955× (-4.5%)** | **0.880× (-12.0%)** |
| `pattern` (12 blks) | `base` | 0/12 | 0.11 | 24.88 | **25.00** | 1.000× | 1.218× |
| `pattern` (12 blks) | `cand2` | 0/12 | 0.11 | 20.42 | **20.53** | 0.821× | 1.000× |
| `pattern` (12 blks) | **`cand1`** | **12/12** | 0.20 (+0.09) | **17.20 (-7.68)** | **17.40** | **0.696× (-30.4%)** | **0.848× (-15.2%)** |

Moving `tile_hist` into `front_avx2_u8` (`cand1`) paid +8.5–8.9 ms in `F` to save 25.4–25.8 ms in `C + E` (**net −16.5 ms on text, −22.0 ms on Wikipedia vs `cand2`**).

### Paired fresh-process streaming panel (264 calls, 6 rounds/cell, [panel.txt](results/panel.txt))

Ratios are paired geometric means `arm / base` with two-sided 95% log-t intervals (VM 4-CPU Xeon Platinum 8581C; **not** i9 evidence):

| Input | Mode | Arm | Wall ratio [95% CI] | CPU ratio [95% CI] | Peak RSS ratio [95% CI] | Faults (vs base) |
|---|---|---|---:|---:|---:|---:|
| `text-fresh` | `0` | `cand1` | 0.949 [0.868, 1.037] | 0.951 [0.874, 1.035] | **0.954** [0.952, 0.955] | 15,613 (16,570) |
| `text-fresh` | `w6` | `cand1` | 1.010 [0.950, 1.073] | 0.992 [0.933, 1.055] | **0.803** [0.773, 0.833] | 23,732 (29,216) |
| `text-fresh` | `w10` | `cand1` | 0.918 [0.766, 1.100] | 0.912 [0.764, 1.088] | **0.762** [0.736, 0.789] | 28,968 (37,496) |
| `text-fresh` | `w10` | `cand2` | 0.921 [0.799, 1.062] | 0.911 [0.773, 1.074] | **0.755** [0.745, 0.765] | 28,898 (37,496) |
| `enwiki-fresh` | `0` | `cand1` | 1.021 [0.960, 1.086] | 1.003 [0.928, 1.085] | **0.924** [0.923, 0.924] | 27,858 (30,647) |
| `enwiki-fresh` | `w6` | `cand1` | 0.976 [0.919, 1.037] | 0.957 [0.871, 1.051] | **0.829** [0.811, 0.848] | 37,064 (44,036) |
| `enwiki-fresh` | `w10` | `cand1` | **0.878** [0.826, 0.933] | **0.884** [0.847, 0.923] | **0.790** [0.780, 0.800] | 41,930 (52,511) |
| `enwiki-fresh` | `w10` | `cand2` | **0.897** [0.856, 0.940] | **0.913** [0.872, 0.955] | **0.789** [0.773, 0.805] | 41,706 (52,511) |
| `pattern` | `w10` | `cand1` | **0.641** [0.535, 0.768] | **0.546** [0.453, 0.658] | **0.605** [0.559, 0.654] | 11,750 (19,477) |
| `random` | `w10` | `cand1` | 0.970 [0.817, 1.152] | 1.021 [0.844, 1.235] | 1.005 [0.977, 1.034] | 12,488 (12,482) |
| `wikidata` | `w6` | `cand1` | 1.014 [0.965, 1.065] | 1.020 [0.969, 1.073] | 0.999 [0.996, 1.002] | 58,884 (58,912) |
| `wikidata` | `w10` | `cand1` | 1.036 [0.972, 1.104] | 0.999 [0.941, 1.060] | 0.996 [0.987, 1.004] | 61,441 (61,684) |
| `wikidata` | `10` | `cand1` | 0.960 [0.878, 1.050] | 0.953 [0.875, 1.038] | 0.998 [0.975, 1.022] | 64,306 (64,298) |

All A/A intervals contain 1.0 except `enwiki-fresh` `0` wall (`1.061 [1.008, 1.117]`, single-core VM jitter).

## 4. Verification and B5 safety note

- **Exact output**: every single byte across all 264 streaming calls, all 50+50+12 stage calls, and all 8 mixed-stream blocks matched the reference.
- **Malformed input**: [errors.txt](results/errors.txt) — 56 valid and damaged cases (empty, tiny, trailing garbage, bad headers, truncations, block/combined CRC flips, 20 single-bit flips, real text/Wikipedia stream cuts) across `serial` and `par4` (112 transcripts) match `base` byte-for-byte (`sha256=aa0677ac490b3c3e7b142292cbafe4dac9bdde6af877d520a49ef586d3c573d1`).
- **Public integration tests**: [integration-tests.txt](results/integration-tests.txt) all **30/30 passed** on `cand1` (`decode` 14, `in_place` 7, `lazy_workers` 1, `read_api` 7, `reader_panic` 1).
- **Changed `unsafe` requires independent B5 review before any production merge**:
  1. `forward_shared.rs::words_mut`: 2-line `slice::from_raw_parts_mut` casting `&mut [u32]` → `&mut [[u8; 2]]` (identical invariants to `bytemuck::cast_slice_mut`: align 1 ≤ 4, byte len preserved, all bit patterns valid).
  2. `src/runs.rs::front_avx2_u8`: raw pointer `cur` into `Box<[[u16; 256]; 19]>` bounded by `tile < 19` (checked before advance) and `c < 256` (`u8`).

## 5. Disposition and i9 registration

`cand1` (`front-hist-strip-shared`) is the surviving candidate. It is registered for a **separate** exploratory i9 check in [PRESSURE.md](PRESSURE.md) that **does not duplicate PR #4077**:
- **PR #4077** tests unmodified PR #4037 `strip` on pin `10ffe9de1` (separate `arena`, `5.98 MB` mixed-stream link cap, standalone `u16` `hist` pass).
- **This registration** tests **`cand1`** on pin `a60552acc` (0.5.38) with `front_avx2_u8` `tile_hist`, shared `tt.0` + `try_reserve_exact` (`3.68 MB` mixed-stream link cap), sparse `tag` clear, fresh non-overlapping `text-fresh` & `enwiki-fresh`, and a mixed-stream `A B A C B A B A` RSS cell.
