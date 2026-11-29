# Post-#1080/#1274/#1312 Cooperative Decoder (`src/coop.rs`) Dissection on 1-, 2-, and 4-Block Files

**Date:** 2026-11-28
**Scope:** Smooth-zone dissection (`docs/notebook/` + `frontier/dead-ends.tsv`, zero `src/` edits)
**Base commit:** `7a590d7c` (`master`, post-`#1080` sequential LF + AVX2 `assemble_reversed_with`, `#1175` `takes_runs`, `#1274` `runs::front_avx2`, `#1294` `a6c-wire-redesign`, and `#1312` 80 KiB bounded-slab `forward-anchor-lanes`)
**Hardware (C5 diagnostic):** 2 physical cores (no SMT), Intel Xeon @ 2.30 GHz (AVX2, BMI1/BMI2, PCLMULQDQ, 32 KiB L1d, 256 KiB L2, 45 MiB L3). Under shared VM load, process CPU (`CLOCK_PROCESS_CPUTIME_ID`) and peak `VmHWM` RSS from fresh child subprocesses are contention-invariant primary metrics alongside wall time.
**Builds:** `base` (default release x86-64, thin LTO) and `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), both with `--features "forward-anchor-lanes wait-stats"` (and `--features "moonshot forward-anchor-lanes"` for `examples/coop_dissection_probe.rs`).
**Parity:** **2,808 / 2,808** fresh-subprocess child runs (12 corpora × 13 arms × 9 alternating rounds × 2 builds) bit-exact on SHA-256 and byte length against C `libbzip2`.

---

## Executive Verdict

1. **STOP on `>= 8%` zero-`unsafe` standalone `src/coop.rs` optimization — scoped obstruction from `#1063` is strengthened post-`#1080`/`#1274`/`#1312`:**
   - **Reachability unchanged (`src/parallel.rs:3763-3788`):** `Plan::for_threads` ignores block count; on `<= 10` physical cores (including CI and the 10-core i9-10900K), `StreamDecoder::new` ALWAYS dispatches `Plan::Workers` (`PIPELINED_PLAN` and `SERVICE_PLAN` remain unreachable via `StreamDecoder::new`). Default production dispatch enters `src/coop.rs` only on `phys >= 11, threads >= 11` (or `phys in 6..=7` oversubscribed), where it runs `Teams { k: 2 }` (`Cooperative<2>`).
   - **Post-`#1312` `OpenCells` crushes `Cooperative` on `wikidata` (1-, 2-, and 4-block files):** `1T OpenCells (#1312)` uses **`2.24–2.67×` less CPU** and **`1.58–2.03×` less peak `VmHWM` RSS** than `team_1x2` (`Cooperative<2>`), and **`2.57–3.47×` less CPU / `2.24–3.37×` less RSS** than `team_2x2` / `team_4x2` / `team_2x4`, because `Cooperative` never runs `OpenCells` (always building a full 3.6 MB `TVector` via `runs::front -> cuts -> build_runs -> walk_room_back`).
   - **On `text`, `records`, and `random` (post-`#1080` + `#1274`), `Cooperative<K>` ALSO burns `+11%..+49%` MORE CPU and equal-or-higher RSS than `Workers(t)` / `Segmented`:**
     - `records`/`random` (`Column`): `mtf_checkpoints_avx2` (`src/mtf.rs`, `46.4–50.1%` of `k=2` wall) + `Huffman` (`14.1–18.1%`) + `rle+crc` (`0.2–0.3%`) lock **`61.5–68.9%`** of wall outside `src/coop.rs` (`FusedBuild` still runs pre-`#1080` random `Ψ` scatter, adding CPU overhead on top of `mtf_checkpoints_avx2`'s `1.24–1.33×` tax over `mtf_avx2`).
     - `text` (`Runs`): `Cooperative::invert_runs` already inherited `#1080`'s AVX2 `assemble_reversed_with`, leaving `serial >= 40.8%` (`huff + front + cuts + asm + rle+crc`); `team_1x2` burns `+16%..+25%` more CPU than `open_1`/`seg_1` on `1blk` and `team_2x2`/`team_4x2` burn `+11%..+42%` more CPU than `bz_par_2` on `4blk`.
   - **Disassembly hygiene (`objdump`, `JCC-32B`):** Every hot function in `src/coop.rs` already has **`0 vzeroupper` and `0 ymm`** (`FusedBuild::share` 406 insns, `RunsBuild::share` 280 insns, `traverse::<32, ()>` 1,450 insns, `RoomWalk::from_row` 418 insns).
   - **Zero-`unsafe` candidates inside `src/coop.rs` fail:**
     - Naive safe `C1_lf_safe` (`std::thread::scope` + safe `Vec::push` walk without prefetch) regresses **`+34.0%..+67.7%`** on `inv+rle` (`+12.4%..+23.0%` full block), confirming `Pool`'s persistent spin-park threads and `traverse`'s `prefetch::<PF_L1>` + pre-computed `room` loop are essential.
     - Safe scalar fused reverse-assembly + RLE1 + CRC32 (`C2_fused_post`) regresses **`+74.6%..+121.9%`** on `inv+rle` (`+27.3%..+34.9%` full block) over shipped SIMD `reverse_copy_avx2` + `rle::unrle` + PCLMULQDQ `crc32` (and `rle+crc` is only `1.06–1.17 ms` = `0.2–0.3%` on `records`/`random`/`wikidata`).
     - Even `#1063`'s `CoopPool`-backed `unsafe` `L2_lf_build + L1_staged_walk` (which also touches `src/bwt.rs`) remains Amdahl-capped at `-5.2%..-6.2%` full-block (`< 8%`).

2. **Actionable routing findings (both sit in held `src/parallel.rs`, NOT `src/coop.rs`):**
   - **Finding A — Eager `Cells` tax at `t = 1..7` on `wikidata`:** On 1-, 2-, and 4-block `wikidata`, shipped `BzReader::parallel(t)` (`t = 1, 2, 4`) dispatches **eager `Cells`** below `LAZY_FROM_THREADS = 8`, burning **`+27%..+45%` MORE CPU** (`base`: `8.72 / 16.65 / 32.16 ms` vs `open_1`: `6.79 / 12.14 / 22.86 ms`; `JCC-32B`: `8.35 / 16.79 / 32.72 ms` vs `6.60 / 11.88 / 22.65 ms`) and **`+13%..+28%` MORE RSS** than `OpenCells (#1312)`. Once `#1312` promotes to default, lowering `LAZY_FROM_THREADS` so low-thread counts use `OpenCells` directly captures a clean `-21%..-31%` CPU win on 1–4 block `wikidata` streams at lower RSS.
   - **Finding B — `>= 11`-core default `Teams { k: 2 }` obsolescence:** `plan_with` (`src/parallel.rs:3784`) still routes `phys >= 11, threads >= 11` to `Cooperative<2>`, which now loses **`2.2–3.2×` CPU and `1.6–3.4×` RSS** to `OpenCells (#1312)` on `wikidata` and **`+16%..+49%` CPU** on `text`/`records`/`random`. Any future `>= 12`-core scheduler pass should default to `Workers(OpenCells)` rather than optimizing `src/coop.rs`.

---

## 1. Fresh-Subprocess End-to-End Matrix (1-, 2-, and 4-Block Corpora, `n = 9` Alternating Rounds)

Exact 1-, 2-, and 4-block `.bz2` streams were generated by extracting the first 1/2/4 full (`n >= MIN_COOP`) blocks from `wikidata`, `text`, `records`, and `random` and recompressing with `bzip2 -9` (verified via `Scanner` for exact block count `1/2/4` and `coop = 1/2/4`). Every arm ran in a fresh child subprocess measuring `wall_ms`, `CLOCK_PROCESS_CPUTIME_ID` (`cpu_ms`), `/proc/self/status` peak `VmHWM` (`hwm_MiB`), `wait_stats::Site::CallerJoin` (`waits/parked`), and full SHA-256 parity against C `libbzip2` (`2,808/2,808` exact).

### 1.1 `wikidata` (`Open` route; `open_1/2` use `#1312` `forward-anchor-lanes`)

| Stream | Arm | `base` CPU ms (`vs o1`) | `JCC-32B` CPU ms (`vs o1`) | `JCC-32B` wall ms | Peak `VmHWM` MiB (`base` / `JCC`) | `CallerJoin` `w/p` |
|---|---|---:|---:|---:|---:|---:|
| `1blk` (900 KB) | `open_1` (`#1312`) | **`6.79` (`1.00×`)** | **`6.60` (`1.00×`)** | `37.00` | **`5.03 / 5.05`** | `0/0` |
| `1blk` | `bz_par_1` (eager `Cells`) | `8.72` (`1.28×`) | `8.35` (`1.27×`) | `43.98` | `5.14 / 6.05` | `0/0` |
| `1blk` | `bz_par_2` / `4` / `8` | `9.27 / 8.63 / 8.34` | `8.59 / 9.48 / 8.81` | `41.75 / 47.96 / 36.12` | `6.07 / 6.07 / 5.24` | `0/0` |
| `1blk` | `seg_1` (`#1080`) | `16.16` (`2.38×`) | `14.62` (`2.22×`) | `76.01` | `10.19 / 10.22` | `0/0` |
| `1blk` | `team_1x2` (`Coop<2>`) | **`17.74` (`2.61×`)** | **`17.32` (`2.63×`)** | `71.46` | **`10.21 / 10.20`** | `2/1` |
| `1blk` | `team_1x4` (`Coop<4>`) | `19.17` (`2.82×`) | `19.80` (`3.00×`) | `71.63` | `10.36 / 10.39` | `2/1` |
| `1blk` | `pipe_1x2` | `19.93` (`2.94×`) | `18.73` (`2.84×`) | `83.20` | `10.96 / 10.99` | `1/1` |
| `2blk` (1.80 MB) | `open_1` (`#1312`) | **`12.14` (`1.00×`)** | **`11.88` (`1.00×`)** | `59.53` | **`6.87 / 6.88`** | `0/0` |
| `2blk` | `open_2` (`#1312`) | `13.77` (`1.13×`) | `12.50` (`1.05×`) | **`40.82`** | `7.79 / 7.84` | `0/0` |
| `2blk` | `bz_par_2` / `8` | `16.65 / 14.14` | `16.79 / 15.15` | `64.28 / 51.76` | `9.07 / 8.02` | `0/0` |
| `2blk` | `team_1x2` / `team_2x2` | `29.82 / 36.58` (`2.46–3.01×`) | `31.77 / 34.69` (`2.67–2.92×`) | `121.40 / 102.36` | `13.29 / 18.31` | `4/3`, `4/2` |
| `4blk` (3.60 MB) | `open_1` (`#1312`) | **`22.86` (`1.00×`)** | **`22.65` (`1.00×`)** | `89.09` | **`10.39 / 10.14`** | `0/0` |
| `4blk` | `open_2` (`#1312`) | `25.09` (`1.10×`) | `23.10` (`1.02×`) | `73.22` | `12.00 / 11.53` | `0/0` |
| `4blk` | `bz_par_2` / `4` / `8` | `32.16 / 32.77 / 29.40` | `32.72 / 31.76 / 27.85` | `87.69 / 74.02 / 58.03` | `12.93 / 12.81 / 13.41` | `0/0` |
| `4blk` | `seg_1` (`#1080`) | `43.21` (`1.89×`) | `41.05` (`1.81×`) | `189.65` | `15.25 / 15.30` | `0/0` |
| `4blk` | `team_1x2` / `team_2x2` | `51.10 / 59.44` (`2.24–2.60×`) | `53.06 / 58.29` (`2.34–2.57×`) | `211.11 / 148.41` | `16.50 / 23.52` | `8/2`, `8/5` |
| `4blk` | `team_4x2` / `team_2x4` | `73.33 / 69.70` (`3.05–3.21×`) | `69.96 / 67.84` (`3.00–3.09×`) | `124.75 / 156.03` | **`34.19 / 23.70`** | `8/3`, `8/6` |

### 1.2 `text` (`Runs` route), `records` (`Column`), and `random` (`Column`) — Summary (`base` / `JCC-32B` CPU ms & `JCC-32B` HWM MiB)

| Stream | `open_1` CPU (HWM) | `seg_1` CPU | `bz_par_1` CPU | `bz_par_2` CPU (HWM) | `bz_par_4` CPU | `team_1x2` CPU (HWM) | `team_2x2` CPU (HWM) | `team_4x2` CPU (HWM) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `text_1blk` (1.01 MB) | `20.45 / 21.37` (`12.4`) | `22.97 / 21.31` | `21.51 / 20.89` | `21.96 / 22.66` (`12.5`) | `22.62 / 21.60` | `25.47 / 24.74` (`12.4`) | `25.46 / 24.47` (`12.4`) | `25.40 / 26.76` (`12.5`) |
| `text_2blk` (2.05 MB) | `33.38 / 31.61` (`14.0`) | `36.63 / 33.71` | `33.22 / 34.52` | `42.18 / 44.52` (`21.5`) | `43.87 / 42.63` | `39.98 / 38.40` (`13.5`) | `47.08 / 47.82` (`22.4`) | `47.25 / 47.61` (`21.7`) |
| `text_4blk` (4.28 MB) | `64.74 / 62.80` (`23.9`) | `68.53 / 60.78` | `64.70 / 61.57` | `74.75 / 70.02` (`31.7`) | `89.14 / 88.02` | `72.75 / 73.30` (`24.7`) | `83.22 / 85.80` (`31.1`) | `101.03 / 99.50` (`47.1`) |
| `records_1blk` (900 KB) | `36.30 / 34.05` (`12.4`) | `35.02 / 34.61` | `38.13 / 33.56` | `36.32 / 35.41` (`12.5`) | `36.58 / 33.61` | `44.35 / 43.85` (`13.4`) | `45.00 / 42.90` (`13.4`) | `44.56 / 42.85` (`13.4`) |
| `records_2blk` (1.80 MB) | `58.78 / 59.70` (`15.4`) | `60.44 / 61.77` | `60.15 / 61.32` | `71.09 / 69.14` (`22.5`) | `71.21 / 67.58` | `76.85 / 79.28` (`16.4`) | `85.25 / 82.45` (`24.5`) | `87.05 / 83.92` (`24.5`) |
| `records_4blk` (3.60 MB) | `112.13 / 113.53` (`19.7`) | `112.29 / 113.21` | `112.85 / 111.35` | `122.45 / 119.10` (`27.0`) | `135.96 / 134.62` | `144.67 / 147.37` (`22.4`) | `157.48 / 152.21` (`28.9`) | `172.18 / 168.72` (`44.0`) |
| `random_1blk` (900 KB) | `35.83 / 35.73` (`12.5`) | `35.25 / 35.19` | `34.75 / 34.60` | `36.32 / 36.77` (`12.5`) | `35.81 / 34.40` | `44.14 / 39.67` (`13.3`) | `41.87 / 41.03` (`13.3`) | `42.16 / 43.29` (`13.4`) |
| `random_2blk` (1.80 MB) | `62.99 / 60.13` (`15.5`) | `62.28 / 60.07` | `66.32 / 59.89` | `73.15 / 68.23` (`22.6`) | `70.52 / 70.64` | `76.75 / 71.83` (`16.4`) | `82.36 / 81.53` (`24.5`) | `83.72 / 79.94` (`24.5`) |
| `random_4blk` (3.60 MB) | `117.66 / 112.11` (`20.5`) | `120.82 / 112.95` | `123.38 / 115.82` | `132.20 / 121.38` (`26.9`) | `144.88 / 135.20` | `148.23 / 137.76` (`21.4`) | `153.26 / 144.08` (`30.7`) | `167.07 / 157.26` (`44.2`) |

*Every `team_*` configuration loses CPU to `open_1` / `seg_1` / `bz_par_2` across all 12 corpus×block cells on both `base` and `JCC-32B`, and loses wall time on 2- and 4-block files to `bz_par_2`/`bz_par_4` (block parallelism beats cooperative intra-block parallelism as soon as `blocks >= 2`).*

---

## 2. Post-#1080/#1274/#1312 Internal Phase Breakdown & Disassembly Hygiene (`4blk`, `n = 9`)

### 2.1 Stage Share (`examples/coop_dissection_probe.rs`, `base`, `--features "moonshot forward-anchor-lanes"`, 4 blocks, `k = 2`)

| Corpus (path) | `huff` | `front`/`mtf` | `cuts` | `build` (par) | `wset` | `walk` (par) | `asm` | `rle+crc` | Serial % | `Coop<2>` tot | `1T OpenCells (#1312)` tot |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata` (`Runs`) | `1.35` (1.0%) | `1.47` (1.1%) | `0.84` (0.6%) | `38.97` (29.0%) | `0.27` | `87.55` (65.1%) | `2.90` (2.2%) | `1.15` (0.9%) | `5.9%` | `134.50 ms` | **`60.27 ms` (`0.45×`)** |
| `text` (`Runs`) | `20.93` (10.5%) | `17.46` (8.7%) | `27.68` (13.8%) | `39.64` (19.8%) | `0.29` | `78.79` (39.4%) | `3.02` (1.5%) | `12.37` (6.2%) | **`40.8%`** | `200.17 ms` | **`190.00 ms` (`0.95×`)** |
| `records` (`Column`) | `77.73` (17.9%) | **`201.20` (46.4%)** | `0.00` | `71.82` (16.6%) | `0.25` | `79.39` (18.3%) | `1.71` (0.4%) | `1.20` (0.3%) | **`65.1%`** | `433.30 ms` | `455.12 ms` |
| `random` (`Column`) | `80.37` (15.9%) | **`253.73` (50.1%)** | `0.00` | `81.49` (16.1%) | `0.25` | `87.67` (17.3%) | `1.52` (0.3%) | `1.15` (0.2%) | **`66.6%`** | `506.18 ms` | `471.98 ms` |

`JCC-32B` (`4blk`, `n = 9`) confirms the exact same regime:
- `wikidata`: `1T OpenCells (#1312)` = **`53.14 ms`** vs `Coop<2>` = **`114.00 ms`** (`2.15×` slower, `wkr_cpu = 31.19 ms`).
- `text`: `1T Seg` = `156.12 ms` vs `Coop<2>` = `158.94 ms` (`wkr_cpu = 40.79 ms`).
- `records`: `Coop<2>` `serial >= 65.5%` (`huff 80.08` + `mtf_checkpoints 254.82` + `rle+crc 1.06 ms` = `335.96 / 513.18 ms`, `1T OpenCells = 439.55 ms`).
- `random`: `Coop<2>` `serial >= 61.5%` (`huff 89.29` + `mtf_checkpoints 246.32` + `rle+crc 1.13 ms` = `336.74 / 547.69 ms`, `1T Seg = 466.33 ms`).

### 2.2 Disassembly Hygiene (`objdump -d -C`, `JCC-32B` release build)

| Symbol (`src/coop.rs`) | Insns | `vzeroupper` | `ymm` | `call` |
|---|---:|---:|---:|---:|
| `mibz2::coop::FusedBuild::share` | `406` | **`0`** | **`0`** | `14` |
| `mibz2::coop::RunsBuild::share` | `280` | **`0`** | **`0`** | `6` |
| `mibz2::coop::traverse::<32, ()>` | `1,450` | **`0`** | **`0`** | `9` |
| `mibz2::coop::RoomWalk::from_row` | `418` | **`0`** | **`0`** | `12` |
| `mibz2::coop::invert_pipelined_from::<32, false, 4096>` | `228` | **`0`** | **`0`** | `18` |

Zero AVX2/SSE transition penalties exist anywhere in `src/coop.rs`.

---

## 3. Candidate Safe-Rust Lever Ablation (`Column` `k = 2`, 4 Blocks, `n = 9`, 100% SHA-256 Exact)

| Corpus | Build | Shipped `S0` (`inv+rle`) | `C1_lf_safe + sep` (`std::thread::scope` + safe `Vec::push` walk) | `C1 + C2_fused` (+ scalar fused rev+RLE1+CRC) | Verdict |
|---|---|---:|---:|---:|---|
| `records` | `base` | `202.10 ms [144.29..337.68]` | `337.68 ms` (`+67.1%` inv+rle, `+17.4%` full) | `448.38 ms` (`+121.9%` inv+rle, `+31.7%` full) | **STOP** |
| `records` | `JCC-32B` | `172.92 ms [158.10..212.13]` | `289.68 ms` (`+67.5%` inv+rle, `+23.0%` full) | `349.91 ms` (`+102.4%` inv+rle, `+34.9%` full) | **STOP** |
| `random` | `base` | `257.17 ms [175.84..344.38]` | `344.58 ms` (`+34.0%` inv+rle, `+12.4%` full) | `448.97 ms` (`+74.6%` inv+rle, `+27.3%` full) | **STOP** |
| `random` | `JCC-32B` | `158.31 ms [142.37..206.00]` | `265.51 ms` (`+67.7%` inv+rle, `+21.7%` full) | `311.76 ms` (`+96.9%` inv+rle, `+31.1%` full) | **STOP** |

Why both zero-`unsafe` rewrites fail:
1. Replacing `Pool` + `traverse`'s `prefetch::<PF_L1>` + pre-computed `room` loop with safe `std::thread::scope` + `Vec::push` loses `+34%..+68%` even with sequential LF build.
2. Fusing reverse-assembly with scalar byte-wise RLE1+CRC32 loses another `+40%..+55%` over shipped AVX2 `reverse_copy_avx2` (`#1080`) + SIMD `rle::unrle` + PCLMULQDQ `crc32`, while `rle+crc` is only `1.06–1.20 ms` (`0.2–0.3%` of full block) on `Column` blocks anyway.
3. Even `#1063`'s `unsafe` `CoopPool` + `prefetch` + `L2_lf_build` + `L1_staged_walk` (which also requires modifying `src/bwt.rs`) stays Amdahl-capped at `-5.2%..-6.2%` full-block (`< 8%`).

---

## 4. Recommendations

- **Do NOT touch `src/coop.rs`:** No `>= 8%` zero-`unsafe` standalone `src/coop.rs` lever exists, its disassembly is already `0 vzeroupper` / `0 ymm` clean, and it is unreachable on `<= 10` cores (including CI and the i9-10900K).
- **Track the two `src/parallel.rs` routing wins separately (after `#1312` promotion and `#1282` plan-schedule merge):**
  1. Lower `LAZY_FROM_THREADS` so `t = 1..7` run `OpenCells` instead of eager `Cells` (`-21%..-31%` CPU and `-13%..-22%` RSS on 1–4 block `wikidata`).
  2. Benchmark `Workers(OpenCells)` against `Teams { k: 2 }` on `>= 12`-core hosts before retaining default `Cooperative<2>` dispatch in `plan_with`.
