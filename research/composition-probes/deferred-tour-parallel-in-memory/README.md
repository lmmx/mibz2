# Deferred Interval Tour (#3612) in `BzReader::parallel_in_memory`: Component Decomposition & Transfer Verdict

- **Claim ID:** `decoder-composition--deferred-tour-parallel-in-memory`
- **Mechanism ID:** `lent-reader-deferred-interval-tour`
- **Branch:** `research/deferred-tour-parallel-in-memory`
- **Base commit (`origin/master`):** `f49c30fab1ecfbb9b30e69b96be99b070da2b29d`
- **Baseline anchor (`v0.5.32`):** `5d90372e61ac` (verified: `git diff v0.5.32..HEAD -- src/` contains only PR `#3612` `c85b6d2c5`; `src/read.rs`, `src/pooled.rs`, `src/lib.rs`, `src/bwt.rs`, and `OpenCells::invert_and_unrle_runs` are identical to `v0.5.32`)
- **Environment:** 4-vCPU x86-64 Xeon KVM VM (AVX2 + PCLMULQDQ + BMI2), Rust 1.99.1 (`lto = "fat"`, `codegen-units = 1`), all builds/tests/benchmarks serialized under `/tmp/mibz2-heavy.lock`
- **Total timed budget used:** `313 / 320` timed children (`120` Stage 1 + `193` Stage 2), `0` parity mismatches across all runs
- **Verdict:** **CLEAR NO (`STOP`)** — The `#3612` deferred interval tour does **not** transfer to `BzReader::parallel_in_memory`. Neither the full deferred tour nor any isolated sub-component beats `v0.5.32`'s fused RLE1/CRC lent reader (`try_walk_settle`, `#3491`) on Wikidata x4.

---

## Executive Summary: Why `#3612` Does Not Transfer

In `decode_parallel` (`src/placed/contiguous.rs`), `#3612` (`Qbase`) cut Wikidata x4 API time by ~9% over `v0.5.32` (`160.4 -> 145.6 ms`, `5.22 -> 5.76 GB/s` on i9) because knowing each block's exact post-RLE1 length early let workers spell directly into the final 838 MiB contiguous `Vec<u8>` destination, **eliminating a full 838 MB `buf.pre -> dst` memcpy** and avoiding materializing 900 KiB intermediate buffers.

In `BzReader::parallel_in_memory` (`src/read.rs` + `src/pooled.rs`), blocks are **lent directly** from recycled per-block `Vec<u8>` buffers via `BufRead::fill_buf`. There is **no 838 MB destination copy to eliminate**, and `v0.5.32` already runs `#3491`'s fused single-pass RLE1+CRC (`try_walk_settle`: 2x-unrolled hoisted `spell_codes_until_long` + inline `copy_long_slice` + 8 KiB `PageSettlement<true>` AVX2/PCLMULQDQ).

Decomposing `#3612` into every causal component (`A`, `B`, `B2`, `C`, `C2`, `D`) against `C0` and literal `v0.5.32` proves **why each component fails to transfer**:

1. **Consumer-side deferral (`A`, `DeferredConsumer`):** Worker runs `try_program` and hands a ~200 KiB page tape across the queue; `Lent::next` runs `Program::finish` into a single consumer-owned 900 KiB buffer.
   - At `w=1` (1 worker + 1 consumer), wall time drops `0.8483x` vs `v0.5.32` (`0.8107x` vs `C0`) **solely by borrowing a second CPU core**, while total CPU **rises `+8.5%`** vs `v0.5.32` (`+3.7%` vs `C0`).
   - At `w=3` (`4` total threads = VM core count), wall time **regresses `+9.7%`** on `lent` (`1.0971x` vs `v0.5.32`, `0/7` wins) and **`+10.8%`** on `read` (`1.1077x`, `0/5` wins).
   - At `w=4`, serial consumer spelling saturates catastrophically: **`1.2201x [1.1886, 1.2524]`** vs `v0.5.32` (`+22.0%` slower, `0/7` wins; `827.9` vs `665.0 ms`). On a 9-worker i9 pool, serializing ~21% of total core-ms onto 1 consumer thread is a ~2× bottleneck.
   - Only upside: slight queue RSS reduction (`0.996–0.998x` at `w=3..4`, `-4.2%` on `wikidata-x1`) because ~256 KiB tapes replace 900 KiB blocks in the window queue (partially offset by worker-private `s.rle`).

2. **Interval-searched RLE1 + pure 32 KiB Tile-CRC vs `v0.5.32`'s 8 KiB `PageSettlement<true>` (`C2` vs `C0`):**
   - Keeping `v0.5.32`'s exact in-place `out` buffer (`+0 KiB` RSS), packed-`u16` evacuation, and fastest 2x-unrolled hoisted speller (`spell_codes_until_long` + `copy_long_slice`), replacing `PageSettlement<true>` with `RleMeta` + `interval_rle::edited_length` + pure 32 KiB `crc::update_with` saves **`-14.80 ms`** in the walk+CRC stage on Wikidata x1 (`171.95 -> 157.15 ms`, `-8.6%`).
   - **However**, `RleMeta` collection inside `construct_capped` costs **`+9.02 ms`** (`200.98 -> 210.00 ms`), and `interval_rle::edited_length` costs **`+7.86 ms`** — **`+16.88 ms`** total setup overhead.
   - Net Open-stage balance: **`+2.08 ms` (`+0.56%` slower)**! End-to-end on `wikidata-x4`: `C2 / C0` is a wash / slight loss across all regimes (`w=1`: `1.0113x`, `w=3 lent`: `0.9932x [0.9288, 1.0621]`, `w=4 lent`: `1.0156x`, `w=3 read`: `1.0084x`), and **`1.0180x–1.0601x` slower than literal `v0.5.32`**.
   - `C2` only wins on synthetic 100%-RLE1 guard corpora (`pattern-x32`: `0.9590x [0.9388, 0.9795]`, `onebyte-x32`: `0.9429x`), confirming the mechanism works as designed — `v0.5.32`'s fused 8 KiB RLE1/CRC simply leaves too little remaining RLE1 work on real Wikidata blocks (`14.8 ms`) to pay back `RleMeta` + interval search (`16.9 ms`).

3. **Disjoint worker-private `s.rle` work+tape (zero evacuation) vs in-place `out` tail + packed-`u16` evacuation (`B2` vs `C2`, `B` vs `C`):**
   - Eliminating `evacuate_to_edges_u16` saves only **`2.32 ms`** across all 233 Wikidata x1 Open blocks (`157.15 -> 154.83 ms`).
   - Meanwhile, keeping a separate 900 KiB `work` (`s.rle`) buffer instead of reusing the recycled `out` buffer adds **`+21.54 ms`** to `construct_capped` (doubling per-worker active scratch from ~900 KiB to ~1.8 MiB and hurting L2/L3 cache locality) AND increases peak RSS by **`+5.0% to +10.2%`** (`+3.1 to +4.3 MiB` on `w=3..4`).
   - Net balance: **`+19.2 ms` slower** and **`+5–10%` higher RSS**.

4. **`#3612`'s safe 16-code SIMD wide-bitmask speller (`Program::spell`) vs `v0.5.32`'s 2x-unrolled hoisted `spell_codes_until_long` + `copy_long_slice` (`D` vs `C0`, `C` vs `C2`, `B` vs `B2`):**
   - `Program::spell` (`spell_wide_slice`) is **`+7.7 to +23.6 ms` slower** than `spell_codes_until_long` + `copy_long_slice` in every pairing (`D` vs `C0`: `+7.67 ms`; `C` vs `C2`: `+8.98 ms`; `B` vs `B2`: `+23.65 ms`).
   - Verified via `objdump`: although `spell_wide_slice` auto-vectorizes (`pmovmskb`, `packuswb`), its safe `dst.get_mut(...)?.copy_from_slice(bytes)` emits 2 `call *memcpy@GLIBC_2.14` PLT calls on `LONG` words (~1.71M calls per Wikidata x1) plus 12 bounds-check branches, whereas `v0.5.32`'s `spell_codes_until_long` + inline `copy_long_slice` has zero PLT calls and hoisted bounds.

5. **Secondary Observation (`v0.5.32` vs `C0`):**
   - Literal `v0.5.32` beat `C0` (`HEAD` + `TourMode::Stock`) by **`4.4%–6.1%`** on `wikidata-x4` at `w=1` (`0.9557x [0.9162, 0.9968]` wall, `0.9562x` CPU) and `w=3` (`0.9388x [0.8980, 0.9814]` wall, `0.9490x` CPU), while tying at `w=4` (`0.9977x`).
   - Even with `rle_meta.enabled == false`, `#3612` added runtime `if collect_meta` / `if collect_aa` checks inside `induced_out_scratch_flat_with` and `wire_bands` plus `RleMeta` fields in `Kernel` (and this probe added `TourMode` dispatch in `pooled.rs`). Non-deferred readers (`BzReader::parallel_in_memory`, `BzReader::parallel`) should not pay runtime `rle_meta` branch or code-layout overhead on `master` (a worthwhile follow-up to verify once `v0.5.33` is tagged, e.g., const-generic `COLLECT_META: bool`).

---

## Stage 0: Per-Stage Micro-Attribution (1T Warm Recycled Buffers, Wikidata x1)

Measured directly on all `431` blocks (`233` Open-admitted, `233/233` accepted by `interval_rle`, `12,026` RLE1 count-byte hits, `209,697,662 -> 209,691,304` decoded bytes) across two back-to-back runs ([`results/stage0_stage_attrib.txt`](results/stage0_stage_attrib.txt)):

| Stage / Arm (233 Open blocks, Wikidata x1) | Run 1 (ms) | Run 2 (ms) | Mean (ms) | Delta vs `C0` |
|---|---:|---:|---:|---:|
| `construct_capped` (no `RleMeta`, in `out`) | 200.00 | 201.95 | **200.98** | ref |
| `construct_capped` (`RleMeta`, in `out`) | 209.08 | 210.91 | **210.00** | **+9.02 ms** |
| `construct_capped` (`RleMeta`, in separate `work`) | 233.02 | 230.06 | **231.54** | **+30.56 ms** |
| `interval_rle::edited_length` | 7.57 | 8.14 | **7.86** | **+7.86 ms** |
| **`C0` walk+settle** (`Hoisted2x` + 8 KiB `PageSettlement<true>`) | 170.58 | 173.31 | **171.95** | total **372.92 ms** (ref) |
| **`D` walk+settle** (`WideSpell` + 8 KiB `PageSettlement<true>`) | 176.12 | 183.11 | **179.62** | total **380.59 ms** (**+7.67 ms**) |
| **`C2` walk+crc32K** (`Hoisted2x` + 32 KiB CRC, in-place) | 157.25 | 157.05 | **157.15** | total **375.00 ms** (**+2.08 ms**) |
| **`C` walk+crc32K** (`WideSpell` + 32 KiB CRC, in-place) | 166.42 | 165.83 | **166.13** | total **383.98 ms** (**+11.05 ms**) |
| **`B2` walk+crc32K** (`Hoisted2x` + 32 KiB CRC, disjoint `work`) | 155.79 | 153.86 | **154.83** | total **394.22 ms** (**+21.29 ms**) |
| **`B` walk+crc32K** (`WideSpell` + 32 KiB CRC, disjoint `work`) | 178.94 | 178.01 | **178.48** | total **417.87 ms** (**+44.94 ms**) |

---

## Stage 1 Screening: All 6 Arms on Wikidata x1 (`209,700,196` B, 5 Paired Rounds)

Raw data: [`results/stage1_screen.tsv`](results/stage1_screen.tsv) (`120` children, `hash=4e7db8b02346fa4a`, 100% parity):

| Cell | Arm | Med Wall (ms) | MB/s | Wall / `C0` [95% CI] | Wins | Med CPU (ms) | CPU / `C0` [95% CI] | RSS (MiB) | RSS / `C0` |
|---|---|---:|---:|---|---:|---:|---|---:|---:|
| `w=1` lent | `C0` | 542.95 | 386.2 | `1.0000` (ref) | — | 609.05 | `1.0000` (ref) | 18.55 | 1.0000 |
| `w=1` lent | `A` | 449.14 | 466.9 | `0.8125 [0.7398,0.8924]` | 5/5 | 641.60 | `1.0414 [0.9840,1.1021]` | 18.53 | 0.9950 |
| `w=1` lent | `B` | 577.99 | 362.8 | `1.0522 [0.9913,1.1168]` | 1/5 | 646.32 | `1.0512 [1.0025,1.1022]` | 19.55 | 1.0480 |
| `w=1` lent | `B2` | 564.88 | 371.2 | `1.0455 [0.9713,1.1254]` | 1/5 | 638.89 | `1.0469 [0.9839,1.1139]` | 19.52 | 1.0532 |
| `w=1` lent | `C` | 544.78 | 384.9 | `1.0345 [0.9601,1.1147]` | 1/5 | 620.61 | `1.0404 [0.9850,1.0988]` | 18.79 | 1.0071 |
| `w=1` lent | `D` | 544.57 | 385.1 | `1.0526 [0.9348,1.1852]` | 2/5 | 613.00 | `1.0509 [0.9535,1.1583]` | 18.66 | 1.0018 |
| `w=3` lent | `C0` | 190.17 | 1102.7 | `1.0000` (ref) | — | 631.02 | `1.0000` (ref) | 28.88 | 1.0000 |
| `w=3` lent | `A` | 195.49 | 1072.7 | `1.0255 [0.8911,1.1802]` | 2/5 | 646.29 | `1.0283 [0.9835,1.0752]` | 27.40 | 0.9584 |
| `w=3` lent | `B` | 199.13 | 1053.1 | `1.0549 [0.9635,1.1551]` | 1/5 | 652.56 | `1.0498 [0.9904,1.1128]` | 31.76 | 1.1020 |
| `w=3` lent | `B2` | 189.32 | 1107.6 | `1.0057 [0.9127,1.1081]` | 2/5 | 624.52 | `1.0073 [0.9418,1.0774]` | 31.79 | 1.1012 |
| `w=3` lent | `C` | 200.64 | 1045.1 | `1.0280 [0.9317,1.1343]` | 1/5 | 657.43 | `1.0305 [0.9700,1.0947]` | 29.14 | 1.0119 |
| `w=3` lent | `D` | 189.49 | 1106.7 | `0.9941 [0.9093,1.0869]` | 3/5 | 628.12 | `0.9986 [0.9478,1.0522]` | 28.91 | 1.0021 |
| `w=3` read | `C0` | 187.54 | 1118.2 | `1.0000` (ref) | — | 634.38 | `1.0000` (ref) | 28.93 | 1.0000 |
| `w=3` read | `A` | 203.92 | 1028.3 | `1.0737 [0.9847,1.1708]` | 1/5 | 654.85 | `1.0492 [0.9657,1.1399]` | 27.18 | 0.9448 |
| `w=3` read | `B` | 195.96 | 1070.1 | `1.0744 [0.9719,1.1876]` | 1/5 | 665.78 | `1.0819 [1.0078,1.1615]` | 31.90 | 1.1006 |
| `w=3` read | `B2` | 194.73 | 1076.9 | `1.0229 [0.9705,1.0782]` | 1/5 | 660.59 | `1.0360 [0.9952,1.0786]` | 31.76 | 1.0916 |
| `w=3` read | `C` | 190.17 | 1102.7 | `0.9966 [0.9501,1.0455]` | 2/5 | 650.11 | `1.0151 [0.9889,1.0421]` | 29.29 | 1.0108 |
| `w=3` read | `D` | 190.64 | 1100.0 | `1.0217 [0.9441,1.1056]` | 1/5 | 649.08 | `1.0178 [0.9774,1.0600]` | 28.79 | 0.9952 |

---

## Stage 2 Confirmation: Wikidata x4 (`838,800,784` B) Directly Anchored Against Literal `v0.5.32`

Raw data: [`results/stage2_confirm_x4_lent.tsv`](results/stage2_confirm_x4_lent.tsv) (`105` children, 7 rounds) and [`results/stage2_confirm_x4_read.tsv`](results/stage2_confirm_x4_read.tsv) (`25` children, 5 rounds), `hash=9df865a5c8b2927d`, 100% parity:

### Versus Literal `v0.5.32` (`5d90372e61ac`)

| Cell | Arm | Med Wall (ms) | MB/s | Wall / `v0.5.32` [95% CI] | Wins | Med CPU (ms) | CPU / `v0.5.32` [95% CI] | RSS (MiB) | RSS / `v0.5.32` |
|---|---|---:|---:|---|---:|---:|---|---:|---:|
| `w=1` lent (7r) | **`v0.5.32`** | **2162.29** | **387.9** | `1.0000` (ref) | — | **2417.24** | `1.0000` (ref) | 52.45 | 1.0000 |
| `w=1` lent (7r) | `C0` | 2236.67 | 375.0 | `1.0464 [1.0032,1.0915]` | 1/7 | 2515.76 | `1.0458 [1.0241,1.0680]` | 52.57 | 1.0018 |
| `w=1` lent (7r) | `A` | 1819.67 | 461.0 | `0.8483 [0.8117,0.8865]` | 7/7 | 2590.06 | `1.0849 [1.0563,1.1143]` | 53.02 | 1.0092 |
| `w=1` lent (7r) | `B` | 2316.27 | 362.1 | `1.0667 [1.0421,1.0919]` | 0/7 | 2571.98 | `1.0633 [1.0525,1.0742]` | 53.55 | 1.0212 |
| `w=1` lent (7r) | `C2` | 2283.81 | 367.3 | `1.0582 [1.0057,1.1135]` | 1/7 | 2559.04 | `1.0581 [1.0295,1.0875]` | 52.66 | 1.0039 |
| `w=3` lent (7r) | **`v0.5.32`** | **719.25** | **1166.2** | `1.0000` (ref) | — | **2409.66** | `1.0000` (ref) | 63.16 | 1.0000 |
| `w=3` lent (7r) | `C0` | 771.46 | 1087.3 | `1.0652 [1.0190,1.1136]` | 1/7 | 2526.22 | `1.0537 [1.0179,1.0908]` | 63.18 | 1.0024 |
| `w=3` lent (7r) | `A` | 768.12 | 1092.0 | `1.0971 [1.0465,1.1502]` | 0/7 | 2643.94 | `1.0990 [1.0799,1.1183]` | 62.90 | 0.9983 |
| `w=3` lent (7r) | `B` | 764.44 | 1097.3 | `1.0832 [1.0240,1.1458]` | 1/7 | 2539.54 | `1.0718 [1.0356,1.1093]` | 66.27 | 1.0499 |
| `w=3` lent (7r) | `C2` | 756.05 | 1109.5 | `1.0580 [1.0076,1.1110]` | 1/7 | 2500.07 | `1.0414 [1.0184,1.0649]` | 63.71 | 1.0102 |
| `w=4` lent (7r) | **`v0.5.32`** | **665.03** | **1261.3** | `1.0000` (ref) | — | **2519.66** | `1.0000` (ref) | 68.34 | 1.0000 |
| `w=4` lent (7r) | `C0` | 679.85 | 1233.8 | `1.0023 [0.9550,1.0519]` | 3/7 | 2555.15 | `1.0026 [0.9647,1.0419]` | 68.50 | 1.0024 |
| `w=4` lent (7r) | `A` | 827.92 | 1013.1 | `1.2201 [1.1886,1.2524]` | 0/7 | 2662.25 | `1.0692 [1.0538,1.0849]` | 68.18 | 0.9958 |
| `w=4` lent (7r) | `B` | 719.91 | 1165.1 | `1.0652 [1.0185,1.1141]` | 1/7 | 2659.20 | `1.0696 [1.0344,1.1060]` | 72.61 | 1.0622 |
| `w=4` lent (7r) | `C2` | 709.31 | 1182.6 | `1.0180 [0.9873,1.0496]` | 3/7 | 2612.36 | `1.0196 [1.0019,1.0376]` | 69.16 | 1.0115 |
| `w=3` read (5r) | **`v0.5.32`** | **733.75** | **1143.2** | `1.0000` (ref) | — | **2516.06** | `1.0000` (ref) | 63.14 | 1.0000 |
| `w=3` read (5r) | `C0` | 760.13 | 1103.5 | `1.0513 [0.9844,1.1229]` | 1/5 | 2568.73 | `1.0261 [0.9873,1.0663]` | 63.29 | 1.0021 |
| `w=3` read (5r) | `A` | 805.44 | 1041.4 | `1.1077 [1.0721,1.1446]` | 0/5 | 2700.49 | `1.0834 [1.0656,1.1015]` | 62.98 | 0.9941 |
| `w=3` read (5r) | `B` | 803.11 | 1044.4 | `1.0852 [1.0292,1.1443]` | 0/5 | 2617.92 | `1.0629 [1.0140,1.1141]` | 66.34 | 1.0507 |
| `w=3` read (5r) | `C2` | 785.40 | 1068.0 | `1.0601 [1.0254,1.0960]` | 0/5 | 2612.25 | `1.0310 [1.0069,1.0558]` | 63.87 | 1.0099 |

### Same-Binary Contrasts vs `C0` on Wikidata x4

| Cell | `A / C0` Wall (CPU) | `B / C0` Wall (CPU) | `C2 / C0` Wall (CPU) |
|---|---|---|---|
| `w=1` lent | `0.8107` (`1.0374`) | `1.0194` (`1.0167`) | `1.0113` (`1.0117`) |
| `w=3` lent | `1.0299` (`1.0429`) | `1.0168` (`1.0172`) | `0.9932` (`0.9883`) |
| `w=4` lent | **`1.2173`** (`1.0665`) | `1.0628` (`1.0669`) | `1.0156` (`1.0170`) |
| `w=3` read | `1.0536` (`1.0559`) | `1.0322` (`1.0359`) | `1.0084` (`1.0048`) |

---

## Stage 2 Guard Corpora (`w=3` lent, 3 Paired Rounds Each)

Raw data: [`results/stage2_guards.tsv`](results/stage2_guards.tsv) (`63` children, 100% hash parity):

| Corpus | Output Bytes | `C0` Wall (ms) | `B / C0` Wall (CPU) | `C2 / C0` Wall (CPU) | `C2` RSS / `C0` |
|---|---:|---:|---|---|---:|
| `text-x8` | 63,501,400 | 186.24 | `1.0230` (`1.0234`) | `0.9881` (`0.9918`) | 1.0149 |
| `text-x4` | 31,750,700 | 103.92 | `1.0701` (`1.0348`) | `0.9886` (`0.9888`) | 0.9966 |
| `records-x4` | 9,600,000 | 91.20 | `1.0008` (`0.9947`) | `0.9954` (`0.9956`) | 0.9989 |
| `random-x4` | 8,000,000 | 81.37 | `0.9855` (`0.9620`) | `1.0739` (`1.0196`) | 1.0197 |
| `runs-x32` | 80,014,208 | 37.48 | `1.0136` (`1.0232`) | `1.0275` (`1.0189`) | 1.0169 |
| `pattern-x32` | 156,800,000 | 180.92 | `0.9985` (`1.0106`) | **`0.9590 [0.9388,0.9795]`** (`0.9795`) | 1.0172 |
| `onebyte-x32` | 160,000,000 | 67.97 | `0.9680` (`0.9862`) | `0.9429` (`0.9642`) | 0.9272 |

---

## Correctness & Malformed-Input Verification

- All affected test suites pass (`cargo test --lib read::`, `pooled::`, `open::out_tail_tour::`, `open::direct_spell_tests::`, `parallel::plan_tests::deferred_interval_tour_matches_the_bypass_on_damaged_streams`), including `read::in_memory_tests::all_tour_modes_match_stock_on_valid_rle_and_malformed_streams` verifying all 7 `TourMode` arms (`C0, A, B, B2, C, C2, D`) on heavy-RLE1 synthetic blocks, `runs-185k.bz2`, concatenated streams, mid-stream drops, truncations, bit flips (header/symbols/block-CRC/combined-CRC), and trailing garbage across `w=1, 3` and both `BufRead`/`Read`.
- `cargo check --no-default-features` compiles with 0 warnings.
- Every timed child in Stages 1 and 2 (`313/313`) matched `v0.5.32`'s exact byte length and 64-bit output fold hash.

## Scoped Dead-End Row (Recommended for `frontier/dead-ends.tsv`)

```tsv
decoder-composition--deferred-tour-parallel-in-memory (lent-reader-deferred-interval-tour: #3612 deferred interval tour and isolated components in BzReader::parallel_in_memory)	STOP	4-vCPU Xeon VM paired study (313 timed children, 100% byte/hash/malformed parity across all 7 TourMode arms, anchored directly against literal v0.5.32 5d90372e): #3612's deferred interval tour does not transfer to BzReader::parallel_in_memory where blocks are lent from recycled per-block buffers (no 838 MB contiguous buf.pre->dst copy) and v0.5.32 already runs #3491's fused 8 KiB RLE1/CRC (try_walk_settle). Consumer-side deferral (A) borrows a 2nd core at w=1 (0.8483x wall, 1.0849x CPU) then saturates serially at w=3 (1.0971x lent, 1.1077x read) and w=4 (1.2201x [1.1886,1.2524] wall, 0/7 wins). Worker-side #3612 (B) regresses every Wikidata x4 regime vs v0.5.32 (1.065-1.085x wall, 1.063-1.072x CPU, +5.0-6.2% RSS). Stage micro-attribution on 233 Wikidata x1 Open blocks explains all 4 components: (1) interval_rle + 32 KiB Tile-CRC saves 14.80 ms in walk+CRC but costs +9.02 ms RleMeta construction + 7.86 ms edited_length = +2.08 ms net (C2 vs C0: 0.993-1.016x x4 wall, 1.018-1.060x vs v0.5.32; wins only synthetic 100%-RLE1 pattern/onebyte); (2) disjoint s.rle tape saves only 2.32 ms evacuation while adding +21.54 ms construct cache penalty and +5-10% RSS; (3) safe Program::spell costs +7.7..+23.6 ms over v0.5.32's hoisted spell_codes_until_long + copy_long_slice due to LONG memcpy PLT calls. No production port or i9 spend.	research/composition-probes/deferred-tour-parallel-in-memory/README.md; research/composition-probes/deferred-tour-parallel-in-memory/findings.tsv; frontier/deltas/2026-12-17-deferred-tour-parallel-in-memory.md
```

## Reproduction

```sh
# 1. Run parity and malformed-input tests across all 7 modes
cargo test --lib in_memory_tests::all_tour_modes_match_stock_on_valid_rle_and_malformed_streams

# 2. Build harness & Wikidata corpus
cargo build --release --manifest-path research/composition-probes/deferred-tour-parallel-in-memory/harness/Cargo.toml
research/composition-probes/deferred-tour-parallel-in-memory/harness/target/release/deferred-tour-inmem-harness \
  build-wikidata /tmp/mibz2-bench-data/windows/wikidata-20261019 /tmp/wikidata-x1.bz2 /tmp/wikidata-x4.bz2

# 3. Re-score saved raw TSVs
python3 research/composition-probes/deferred-tour-parallel-in-memory/score_results.py
```
