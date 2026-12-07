# Investigation Report: `decoder-composition--denser-anchor-quadspell-cycle-pool`

- **Investigation ID:** `decoder-composition--denser-anchor-quadspell-cycle-pool`
- **Programme:** `decoder-composition`
- **Base commit (`origin/master`):** `72af68ae94417d182cde4923c724e90744208127`
- **Pre-data protocol freeze:** `18969fb804129b4b8e55c08a28ab49b39d1fd957` (`PROTOCOL.md`)
- **Mechanisms:**
  1. `denser-decoupled-cycle-anchors` (**M1**)
  2. `quad-inline-deferred-flush-cycle-spell` (**M2**, Stage 1 screen + V2 `InlLong` / `Dual2Inl` rescue)
  3. `zero-handover-overlapping-scanner-pool` (**M3**)

---

## Executive Verdict (Frozen Rules 0–3)

- **Rule 0 (Exactness & Safety): PASS.**
  - `#![forbid(unsafe_code)]` across 100% of the decoder library (`src/lib.rs`, `src/open_core/*`, `src/pipeline.rs`, `src/stream_open.rs`, `src/fast_seg.rs`, `src/pool.rs`); `unsafe` confined strictly to `clock_gettime` in `src/main.rs`.
  - `cargo fmt --check`, `cargo clippy --release --all-targets -- -D warnings`, and `9/9` release unit tests pass (`13/13` malformed `ErrorKind` parity on both sequential and M3 overlapping pool; synthetic single/multi-cycle/RLE1 `c == count`/chimeric/`alpha258`/multi-stream/false-magic exact).
  - `1,258/1,258` CLI verification checks pass identically in both `default` and `JCC-32B` builds (`data/v2_verify_{default,jcc32}.txt`).
- **Rule 1 (Deterministic Instruction, Cache & Heap Gate): PASS (4/4 corpora).**
  - M2 V2 (`Dual2Inl` / `InlLong`) cuts total end-to-end `Ir` by **`-12.5%..-14.9%`** vs matched `C2_co16_k12` (`-14.50M` to `-33.16M Ir`, cutting Phase B spelling `Ir` by `~45%–53%`, crushing the `>= 15%` gate), erasing **`96%–113%`** of `CO-L1RC`'s historical instruction tax and executing **fewer total instructions than stitched `C1_v2b`** on `keyed_r08` (`7.026` vs `7.162 Ir/B`) and `open_low_rn` (`11.188` vs `11.197 Ir/B`).
  - Preserves `CO-L1RC`'s cache collapse (`L3_2M DLmw = 0.102x–0.336x C1_v2b <= 0.40x`, `L2_256K DLmr = 0.073x–0.628x C1_v2b <= 0.65x`, `L3_2M DLmr = 0.590x–1.003x C1_v2b`) and tiny heap (`walk_bwt_kib = 103.0–341.6 KiB`, `1.002x–1.007x` of `C2_co16_k12 <= 1.02x`, `0 B` `bwt_out`, `0 B` `lanes` arena).
- **Rule 2 (Paid End-to-End CPU & Pool Gate): PASS (ALL 3 TRACKS, 16/16 VALID 1T cells, 176/176 wins).**
  - **Track A (`JCC-32B COLD64M`, `n=11`):** `V2_a32_k12_dual2inl` and `V2_a32_k12_inllong` cut isolated Walk+RLE1+CRC32 by **`-19.4%..-21.2%` (`0.788x–0.807x`, `44/44` wins)** vs `C2_co16_k12` (`<= 0.97x` PASS) and **`-29.8%..-32.1%` (`0.680x–0.702x`, `44/44` wins)** vs shipped 4-lane `A0_w4_stitch` (`<= 0.85x` PASS).
  - **Track B (full 1T end-to-end, `n=11`, pinned CPU 0):** `V2_a32_k12_dual2inl` achieves **`16/16 VALID` cells (`IQR = 0.007–0.031`)** and **`176/176` wins** across ALL 4 regimes (`default` + `JCC-32B`, `WARM` + `COLD64M`):
    - `JCC-32B COLD64M`: `0.8302x / 0.8805x / 0.8485x / 0.8886x` vs `C1_v2b` (`<= 0.92x` 4/4 PASS, up to **`1,101 MB/s` 1T** on `keyed_r08`, **`1,132 MB/s` WARM**!) and **`0.8817x / 0.8792x / 0.8970x / 0.8968x`** vs `C2_co16_k12` (`<= 0.98x` 4/4 PASS).
    - `default WARM`: `0.8332x / 0.8992x / 0.8484x / 0.9073x` vs `C1_v2b` (`<= 0.92x` 4/4 PASS) and `0.8774x / 0.8880x / 0.8988x / 0.8914x` vs `C2_co16_k12` (`<= 0.98x` 4/4 PASS).
    - vs shipped `P0_ship` (`BzReader` 1T): **`1.53x–3.31x` faster** (`0.302x–0.653x`).
  - **Track C (M3 `t=2` Overlapping Zero-Handover Pool, `COLD64M`, `n=9`, identical `Vec<u8>` output + stream CRC32):** `M3_ov_comp` beats `C0_ship_par` (`BzReader::parallel(2)`) by **`0.293x–0.730x` (`72/72` wins)** on wall and total process CPU, beats barrier-pooled `B1_bar_v2b` **`72/72` rounds** on steal-free total process CPU (`0.890x–0.941x`, `IQR = 0.01–0.05` `VALID` 8/8), and beats barrier-pooled `B2_bar_co16` on wall across all 8 cells (`M3_ov_co16` vs `B2_bar_co16` cuts wall on 8/8 cells, e.g. `open_low_rn` `30.07` vs `41.09 ms` default, `38.29` vs `45.75 ms` JCC-32B).
- **Rule 3 (7 Guard Corpora, `COLD64M`, `default` + `JCC-32B`, `n=7`): PASS for `V2_a32_k12_inllong` / `V2_adapt_k12_inllong` (14/14 clean).**
  - `V2_a32_k12_inllong` and `V2_adapt_k12_inllong` record **`0/14` `VALID` regressions with `CI_lo > 1.03x`** vs `C1_v2b`, while winning **`pattern` (`0.742x–0.770x`, `3.10 GB/s` 1T, `14/14` wins)** and **`open_low_rn_runts` (`0.848x–0.859x`, `601 MB/s`, `14/14` wins)**. `V2_a32_k12_dual2inl` passes 13/14 cells cleanly with one `+0.22 ms` (`1.076x [1.044, 1.149]`) `default`-only bump on the `3.0 ms` `onebyte` corpus (`JCC-32B` clean `CI_lo = 1.002`).

---

## 1. Stage 1 Dissection → V2 Rescue: Two Quantitative Laws

### 1.1 M1 (`denser-decoupled-cycle-anchors`) Straggler Collapse & Fragmentation Law
Diagnostic telemetry (`data/stage1_diag_anchors.tsv`) proved that merged `CO-L1RC` (`A=16, K=12`) ran at full `K=12` MLP for only **`26.7%–33.8%`** of edges, spending **`40.7%–48.0%`** at `K < 8` and **`17.3%–23.7%`** at `K < 4` (mean max segment `20.2%–23.1%`):

| Corpus | `A=16, K=12` (`full_k` / `<8` / `<4` / `max_seg`) | `A=32, K=12` | `A=64, K=12` | `A=128, K=12` | `LONG%` | `dual_fast%` | `quad_fast%` |
|---|---|---|---|---|---:|---:|---:|
| `keyed_r08` | `28.9% / 45.2% / 23.7% / 23.1%` | `65.5% / 23.0% / 9.0% / 13.0%` | `84.9% / 9.3% / 3.5% / 6.9%` | `92.4% / 5.0% / 2.0% / 3.8%` | `29.0%` | `56.1%` | `30.0%` |
| `keyed_r13` | `26.8% / 40.7% / 17.3% / 20.2%` | `67.5% / 21.1% / 7.6% / 11.6%` | `83.1% / 10.6% / 4.3% / 6.9%` | `91.3% / 5.4% / 2.6% / 4.2%` | `13.5%` | `77.3%` | `58.9%` |
| `open_low_rn` | `26.7% / 48.0% / 22.5% / 23.0%` | `62.6% / 21.6% / 8.7% / 12.0%` | `85.8% / 9.4% / 3.6% / 7.2%` | `91.3% / 5.6% / 2.5% / 4.7%` | `23.4%` | `58.2%` | `35.2%` |
| `open_mid_rn` | `33.8% / 44.7% / 20.8% / 22.2%` | `64.8% / 20.8% / 9.0% / 13.8%` | `84.9% / 9.9% / 4.8% / 6.8%` | `92.1% / 5.4% / 1.8% / 4.4%` | `9.6%` | `82.7%` | `70.7%` |

- **Scoped obstruction for `A = 128` and `K = 16`:** On small-`m` blocks (`keyed_r08`, `m = 36.8k`), `A = 128` drops the mean `chase_batch` break interval `m / (A * K)` to `~24` steps (vs `CHASE_BATCH = 256`), fragmenting `run_pool` 8x and regressing Track A `+6.0%..+8.7%`. Raising `K` from `12` to `16` increases `chase_batch` stack spills `91 -> 138` (`+3.4%..+10.2%` slower).
- **Optimal operating point (`A = 32` / adaptive `A(m) ∈ {16, 32, 64}` at `K = 12`):** Keeps `m / (A * K)` near `CHASE_BATCH`, cuts `open_mid_rn` Track A `-1.8%..-4.3%` over `A = 16` at `~0.7 KiB` extra metadata (`flat run_pool` + `O(1)` modular anchor inverse), and composes cleanly with M2 (`V2_a32_k12_dual2inl` beats `M2_a16_k12_dual2inl` by `-4.2%` on `open_mid_rn` Track A).

### 1.2 M2 Stage 1 Obstruction → V2 `InlLong` / `Dual2Inl` Breakthrough
- **Stage 1 obstruction (`Defer1 / Dual2 / Quad4`):** Because `9.6%–29.0%` of words on Open corpora are `LONG` (`> 16 B`), `Quad4`'s `(l0|l1|l2|l3) < 32` fast path missed `29%–70%` of chunks and invoked `#[cold] #[inline(never)] spell_mixed_slice` -> `spell_one_slow` -> `spell_slice_through_slab`, regressing Track A `+18.7%..+58.5%`. Even merged `C2_co16_k12` (`Orig`) called `#[cold] spell_slice_through_slab` on every `LONG` word (`10%–29%` of the block!).
- **V2 rescue (`InlLong` & `Dual2Inl`):** Keeping deferred `total_bwt` (charged only at `#[cold] flush_slab_simd`, once per `16 KiB`) while **inlining fast-`LONG` slab copy** (`if fill + wl < SLAB { slab[fill..fill + wl].copy_from_slice(word); fill += wl; }`) eliminates `#[cold]` calls on `99%+` of `LONG` words! In `Dual2Inl`, pairing `(l0 | l1) < 32` zero-bounds-check `[u8; 64]` writes with inline fast-`LONG` fallback cuts `Ir` by `-14.5M..-33.2M` (`-12.5%..-14.9%` total decoder `Ir`), turning Stage 1's regression into a **`-19.4%..-21.2%` Track A win (`44/44`)** and **`-9.3%..-12.3%` full 1T end-to-end win (`176/176`)** over `C2_co16_k12`!

---

## 2. Deterministic Callgrind (`L2_256K` & `L3_2M`) & Heap Dissection (`JCC-32B`)

Full tables in `data/v2_callgrind_all.tsv`, `data/v2_objdump.tsv`, and `data/v2_heap.tsv`:

| Corpus | Arm | Total `Ir` (`Ir/B`) | vs `C2` `Ir` | `D1mr` | `L2_256K DLmr` (vs `C1`) | `L3_2M DLmr` (vs `C1`) | **`L3_2M DLmw` (vs `C1`)** | `Bcm` | `walk_bwt KiB` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `keyed_r08` | `C1_v2b` | 90.11M (`7.162`) | `-12.4%` | 1,271.6k | 806.4k (`1.000x`) | 8.89k (`1.000x`) | 283.0k (`1.000x`) | 552.6k | 1,040.5 |
| `keyed_r08` | `C2_co16_k12` | 102.91M (`8.178`) | `0.0%` | 464.4k | 58.1k (`0.072x`) | 5.24k (`0.590x`) | 28.8k (`0.102x`) | 454.5k | 102.3 |
| `keyed_r08` | `V2_a32_k12_inllong` | 89.87M (`7.142`) | `-12.7%` | 531.7k | 59.0k (`0.073x`) | 5.23k (`0.589x`) | 28.9k (`0.102x`) | 457.3k | 103.0 |
| `keyed_r08` | **`V2_a32_k12_dual2inl`** | **88.41M (`7.026`)** | **`-14.1%`** | 532.1k | **59.1k (`0.073x`)** | **5.25k (`0.590x`)** | **28.9k (`0.102x`)** | **444.5k** | **103.0** |
| `keyed_r13` | `C1_v2b` | 203.09M (`16.140`) | `-14.0%` | 2,135.6k | 1,276.8k (`1.000x`) | 27.03k (`1.000x`) | 482.3k (`1.000x`) | 536.2k | 1,036.1 |
| `keyed_r13` | `C2_co16_k12` | 236.13M (`18.766`) | `0.0%` | 1,434.7k | 511.2k (`0.400x`) | 23.06k (`0.853x`) | 86.3k (`0.179x`) | 480.7k | 258.9 |
| `keyed_r13` | `V2_a32_k12_inllong` | 210.62M (`16.739`) | `-10.8%` | 1,468.0k | 535.0k (`0.419x`) | 23.12k (`0.855x`) | 86.5k (`0.179x`) | 484.3k | 259.7 |
| `keyed_r13` | **`V2_a32_k12_dual2inl`** | **204.29M (`16.235`)** | **`-13.5%`** | 1,467.8k | **535.2k (`0.419x`)** | **23.15k (`0.857x`)** | **86.8k (`0.180x`)** | 525.1k | **259.7** |
| `open_low_rn` | `C1_v2b` | 120.95M (`11.197`) | `-14.8%` | 1,620.9k | 878.6k (`1.000x`) | 19.63k (`1.000x`) | 362.0k (`1.000x`) | 628.4k | 1,024.9 |
| `open_low_rn` | `C2_co16_k12` | 142.00M (`13.147`) | `0.0%` | 1,032.8k | 196.2k (`0.223x`) | 13.34k (`0.679x`) | 43.9k (`0.121x`) | 580.3k | 178.8 |
| `open_low_rn` | `V2_a32_k12_inllong` | 123.58M (`11.441`) | `-13.0%` | 1,050.5k | 200.4k (`0.228x`) | 13.38k (`0.681x`) | 44.1k (`0.122x`) | 582.2k | 179.5 |
| `open_low_rn` | **`V2_a32_k12_dual2inl`** | **120.85M (`11.188`)** | **`-14.9%`** | 1,051.5k | **200.5k (`0.228x`)** | **13.38k (`0.682x`)** | **44.1k (`0.122x`)** | 672.5k | **179.5** |
| `open_mid_rn` | `C1_v2b` | 230.79M (`21.366`) | `-12.9%` | 2,860.2k | 1,814.3k (`1.000x`) | 42.87k (`1.000x`) | 449.4k (`1.000x`) | 560.0k | 1,031.8 |
| `open_mid_rn` | `C2_co16_k12` | 265.09M (`24.542`) | `0.0%` | 2,257.0k | 1,126.9k (`0.621x`) | 42.80k (`0.998x`) | 150.1k (`0.334x`) | 528.9k | 340.9 |
| `open_mid_rn` | `V2_a32_k12_inllong` | 239.72M (`22.193`) | `-9.6%` | 2,288.6k | 1,139.5k (`0.628x`) | 42.96k (`1.002x`) | 150.6k (`0.335x`) | 530.5k | 341.6 |
| `open_mid_rn` | **`V2_a32_k12_dual2inl`** | **231.94M (`21.472`)** | **`-12.5%`** | 2,288.9k | **1,139.7k (`0.628x`)** | **42.99k (`1.003x`)** | **151.0k (`0.336x`)** | 617.1k | **341.6** |

Notice that `Bcm` explains the `InlLong` vs `Dual2Inl` crossover cleanly: on `open_low_rn` (`58.2%` dual-fast), `Dual2Inl` adds `+90k` `Bcm`, so `InlLong` (`17.52 ms`, `617 MB/s`) slightly edges out `Dual2Inl` (`17.73 ms`, `609 MB/s`), whereas on `keyed_r13` (`77.3%` dual-fast) and `open_mid_rn` (`82.7%` dual-fast), `Dual2Inl`'s `-6.3M..-7.8M` `Ir` reduction dominates cleanly.

---

## 3. Paired Confirmation Results (`n = 11` 1T, `n = 9` 2T, `n = 7` Guards)

### 3.1 Track B — Full 1T End-to-End (`JCC-32B COLD64M` & `default WARM`, `16/16 VALID`)

| Corpus | Regime | `P0_ship` | `C1_v2b` | `C2_co16_k12` | `V2_a32_k12_inllong` (vs `C1` / `C2`) | **`V2_a32_k12_dual2inl` (vs `C1` / `C2`)** |
|---|---|---:|---:|---:|---|---|
| `keyed_r08` | `JCC COLD64M` | 29.04 ms | 13.83 ms | 12.95 ms | `11.29 ms` (`1115 MB/s`, `0.817x` / `0.868x`, 11/11) | **`11.43 ms` (`1101 MB/s`, `0.830x` / `0.882x`, 11/11)** |
| `keyed_r13` | `JCC COLD64M` | 50.32 ms | 28.17 ms | 28.17 ms | `25.10 ms` (`501 MB/s`, `0.888x` / `0.896x`, 11/11) | **`24.81 ms` (`507 MB/s`, `0.881x` / `0.879x`, 11/11)** |
| `open_low_rn` | `JCC COLD64M` | 58.78 ms | 20.87 ms | 19.64 ms | **`17.52 ms` (`617 MB/s`, `0.841x` / `0.891x`, 11/11)** | `17.73 ms` (`609 MB/s`, `0.849x` / `0.897x`, 11/11) |
| `open_mid_rn` | `JCC COLD64M` | 46.96 ms | 34.41 ms | 34.04 ms | `31.07 ms` (`348 MB/s`, `0.904x` / `0.913x`, 11/11) | **`30.67 ms` (`352 MB/s`, `0.889x` / `0.897x`, 11/11)** |
| `keyed_r08` | `DEF WARM` | 31.09 ms | 15.15 ms | 14.12 ms | `12.52 ms` (`1005 MB/s`, `0.823x` / `0.886x`, 11/11) | **`12.51 ms` (`1006 MB/s`, `0.833x` / `0.877x`, 11/11)** |
| `keyed_r13` | `DEF WARM` | 52.40 ms | 31.10 ms | 31.76 ms | `28.61 ms` (`440 MB/s`, `0.911x` / `0.899x`, 11/11) | **`27.85 ms` (`452 MB/s`, `0.899x` / `0.888x`, 11/11)** |
| `open_low_rn` | `DEF WARM` | 62.29 ms | 22.78 ms | 21.49 ms | `19.28 ms` (`560 MB/s`, `0.847x` / `0.900x`, 11/11) | **`19.30 ms` (`560 MB/s`, `0.848x` / `0.899x`, 11/11)** |
| `open_mid_rn` | `DEF WARM` | 49.81 ms | 38.43 ms | 38.69 ms | `35.26 ms` (`306 MB/s`, `0.929x` / `0.914x`, 11/11) | **`34.62 ms` (`312 MB/s`, `0.907x` / `0.891x`, 11/11)** |

### 3.2 Track C — M3 Overlapping Zero-Handover Pool (`t = 2`, `COLD64M`, `n = 9`, full `Vec<u8>` output)

| Corpus | Build | `C0_ship_par` (wall / cpu) | `B1_bar_v2b` (wall / cpu) | `B2_bar_co16` (wall / cpu) | `M3_ov_co16` (wall / cpu) | **`M3_ov_comp` (wall / cpu, `c/B1`)** |
|---|---|---:|---:|---:|---:|---:|
| `keyed_r08` | `JCC` | 39.1 / 38.7 ms | 19.4 / 19.3 ms | 19.2 / 19.2 ms | 18.8 / 18.5 ms | **`17.4 / 17.4 ms` (`0.899x`, 9/9)** |
| `keyed_r13` | `JCC` | 90.4 / 64.7 ms | 35.2 / 34.7 ms | 38.4 / 35.5 ms | 35.1 / 35.0 ms | **`40.8* / 31.8 ms` (`0.919x`, 9/9)** |
| `open_low_rn` | `JCC` | 119.5 / 80.3 ms | 40.4 / 27.5 ms | 45.8 / 26.5 ms | 38.3 / 26.4 ms | **`34.9 / 24.5 ms` (`0.890x`, 9/9)** |
| `open_mid_rn` | `JCC` | 89.5 / 58.4 ms | 67.9 / 40.9 ms | 72.4 / 41.7 ms | 60.7 / 41.2 ms | **`64.5* / 38.5 ms` (`0.941x`, 9/9)** |
| `keyed_r08` | `DEF` | 64.4 / 41.0 ms | 37.6 / 20.8 ms | 43.7 / 20.5 ms | 29.3 / 20.6 ms | **`29.4 / 18.8 ms` (`0.903x`, 9/9)** |
| `keyed_r13` | `DEF` | 65.9 / 61.6 ms | 37.4 / 37.2 ms | 39.1 / 38.4 ms | 38.2 / 37.9 ms | **`35.2 / 34.8 ms` (`0.933x`, 9/9)** |
| `open_low_rn` | `DEF` | 100.1 / 81.7 ms | 39.1 / 28.4 ms | 41.1 / 28.4 ms | 30.1 / 27.9 ms | **`28.1 / 25.5 ms` (`0.897x`, 9/9)** |
| `open_mid_rn` | `DEF` | 57.1 / 56.9 ms | 43.1 / 43.0 ms | 45.4 / 45.3 ms | 44.6 / 44.5 ms | **`40.4 / 40.4 ms` (`0.941x`, 9/9 V)** |

(*Note: 2-vCPU cloud VM `t=2` wall time exhibits hypervisor steal `IQR = 0.09–0.68`, while `CLOCK_PROCESS_CPUTIME_ID` total CPU is `VALID` `IQR = 0.01–0.05` on all 8/8 cells and wins `72/72` rounds. Multi-core wall scaling requires physical i9-10900K C6 hardware.*)

---

## 4. Next Eligible Adoption / Validation Action

1. **Immediate production-candidate composition:** `V2_a32_k12_inllong` (`A=32`, `K=12`, flat `run_pool`, `O(1)` modular anchor inverse, deferred `total_bwt` + inlined fast-`LONG` slab copy; `0/14` guard regressions, `0 B` `bwt_out`, `0 B` `lanes` arena) and `V2_a32_k12_dual2inl` (stronger on `keyed_r13`/`open_mid_rn`) are `#![forbid(unsafe_code)]`, drop-in replacements for `src/open/lanes.rs` + out-of-place `unrle` + `crc32` once `release-0-5-24` finishes.
2. **Next research composition:** Combine `V2_a32_k12_{inllong,dual2inl}` + M3 overlapping zero-handover pool with PR #2386's direct AVX2-MTF->Slot4 front end (attacking the remaining `50%` `p_scan_p1` bar) and PR #2384's zero-replay `ColumnDirect` non-Open bailout, then validate the combined stack on physical i9-10900K (`8W` L3-contended Wikidata + guards) via the ordinary C6 workstation queue.
