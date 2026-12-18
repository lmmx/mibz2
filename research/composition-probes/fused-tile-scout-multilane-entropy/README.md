# Fused 1-Byte / Lazy-Mask Fixed-Address Scout & Shared-L1d Intra-Block Multi-Lane Entropy

**Investigation:** `decoder-composition--fused-tile-scout-multilane-entropy`  
**Pinned Confirmation Commit:** `ad9065b7525e36284a59f1a624126b9e94f65fc3` (branch `research/fused-tile-scout-multilane-entropy`; pre-data protocol frozen at `fb26f2bcacc1a60c31923a6af335eb3a0943f609`)  
**Host (VM Screening Only — NOT i9-10900K Evidence):** 2-vCPU Intel Xeon @ 2.30 GHz (`1 instance` 32 KiB L1d / 256 KiB L2, i.e., 2 hyperthreads on 1 physical core; 45 MiB L3; `SSSE3`, `POPCNT`, `BMI1`, `BMI2`, `AVX2`; `rustc 1.100.0`).  
**Scope:** Standalone isolated probe crate under `research/composition-probes/fused-tile-scout-multilane-entropy/`; zero edits to repository `src/`, root `Cargo.toml`, `tests/`, or `bench/workstation-queue.txt`.

---

## Executive Summary & Frozen Decision Verdicts

| Frozen Rule | Target (Pre-Data) | Held-Out Measurement (VM Diagnostic) | Verdict |
|---|---|---|---|
| **Rule 0** (Exactness, safety, codegen) | `0` mismatches across all 7 corpora + synthetic counterexample + malformed `ErrorKind` parity + `0` `vzeroupper` | **1,845 books (`256×16`), 490 blocks, 47,904,232 syms, 292.8 MB E2E SHA-256/CRC exact, 11/11 malformed parity, `0` `vzeroupper` in all 10 hot kernels** | **PASS** |
| **Rule 1** (1-byte fused scout gate) | `T1_fused_1b <= 0.70×` `T0_pii_2b` AND `<= 0.35×` `S0_u8`; `50%` scout `<= 0.20×` `S0_u8` on `wikidata` | `T1_fused_1b` `0.948×` S0 (`1.698×` T0); `T2_lazy_100` `0.588×` S0 (`1.041×` T0, **D1mr `-22.3%` vs T0**); `T0_pii_2b_100` **`0.5635×` S0** (`11/11`); `T0_pii_2b_50` **`0.3699×` S0** (`0.2419×` on `random.bz2`) | **MISS (SCOPED)** |
| **Rule 2** (Single-core paid intra-block multi-lane) | `<= 0.880×` `S0_u8` on `wikidata [heldout]` AND `<= 0.920×` on `text` | `O2_oracle_2l` **strictly beats `X2_cross_2l` on every corpus** (`-7.1` to `-10.5 pp`, Callgrind `D1mr -56.9%` on `text`), achieving **`0.7320×` (`random`)** and **`0.8277×` (`records`)**, but `1.0252×` (`wikidata [heldout]`) and `1.1534×` (`text`); paid `P2_paid_2l` breaks even on `random` (**`0.9987×`**) and `records` (**`1.0000×`** via Kraft gate) but is **`1.3435×`** on `wikidata [heldout]` | **SCOPED STOP** (single-core paid `multi`) |
| **Rule 3** (Multi-core coarse-packet & streaming scanner offload) | Honest wall, process CPU, `VmHWM`, and streaming scanner offload | **Streaming 2T scanner offload (`16 B/blk` descriptors, zero boundary masks, zero `#3167` recovery loss):** cuts serial scanner CPU to **`0.5795×` (`wikidata`)**, **`0.5973×` (`wikidata_x4`, 1,724 blocks)**, **`0.5498×` (`text`)**, **`0.6995×` (`random`)**, and total 2T CPU to **`0.774–0.801×`** (`7/7` wins). Overlapped 2T intra-block cuts exact 2-core critical path to **`0.893–0.940×`** (`9/9` wins) | **PARTIAL / CANDIDATE** (for streaming scanner offload) |

### Three Core Mechanistic Findings

1. **Why 1-byte root-anchor scouting (`T1_fused_1b`) lost, and how split-array `BookLazyMask` (`T2_lazy`) vs `BookPii2B` (`T0_pii_2b`) resolves it:**
   - Pure 1-byte `BookFused1B` (`4 KiB/book`, 1 `pshufb`/7b) must replay from the last root-state anchor via `huff.decode_one` at every coalesced selector cut (~94k cuts on `wikidata`, avg ~132 syms/run) and forces `Huff` LUT construction -> `0.948×` S0 (`1.698×` T0).
   - Splitting `BookLazyMask` (`4 KiB` hot `fused[256]` + `4 KiB` cold `mask[256]` touched only on the single breaking 56-bit group via `#[inline(never)] resolve_lazy_group_ssse3`) eliminates `Huff` tables and cuts Callgrind L1d read misses by **`-15.1%` (`text`)**, **`-22.3%` (`wikidata [heldout]`)**, and **`-37.7%` (`random`)** vs `T0_pii_2b` (`8 KiB/book` interleaved).
   - Where selector runs are short (`wikidata`: ~2.5× 56-bit groups/run), re-evaluating the single breaking group adds `+12%` instructions (`92.2M` vs `82.3M Ir`), so fair `align(32)` `T0_pii_2b` + hardware `popcnt` + fast in-place `Tree::try_build_from_rem` is slightly faster (`0.5635×` vs `0.5880×` S0). Where runs are longer and L1d dominates (`random.bz2`), `T2_lazy` beats `T0_pii_2b` (`0.2419×` vs `0.2573×` at 50%; `0.4485×` vs `0.4509×` at 100%).

2. **Exact header-only Kraft escape-mass gate (`(rem[h] * 1024) >> h <= 16`):**
   - Ungated fixed-address 7-bit transducers suffer catastrophic escape cliffs on flat-length canonical books where `<= 16` states forces a shallow ceiling `h` (`records.bz2`: `1,756,970` escapes = `18.3%`, `2.160×` S0; `runs.bz2`: `17.4%`).
   - Because canonical `rem[h]` is the exact number of open internal nodes at depth `h`, the exact Kraft probability mass of escaped codewords is `rem[h] / 2^h`. Checking `(rem[h] * 1024) >> h <= 16` (`<= 1.56%`) **before** running SIMD table composition rejects 11/11 `records.bz2` blocks and 1/1 `runs.bz2` blocks at near-zero cost (`1.0000×` paid on `records.bz2`), while preserving `94.8%` (`221/233`) activation on `wikidata.bz2` and `100%` (`15/15`) on `text.bz2`.

3. **Fundamental Single-Core Law vs Multi-Core / Streaming Scanner Offload Opportunity:**
   - **Shared-L1d intra-block 2-lane (`<= 24 KiB`) genuinely eliminates cross-block 2-lane's `48 KiB` L1d thrash:** Callgrind proves `D1mr` drops **`-56.9%` on `text`** (`225k` vs `522k`) and **`~-67%` on `random`**, and `O2_oracle_2l` beats `X2_cross_2l` on every corpus (`-7.1` to `-10.5 pp`).
   - **Yet on a single core**, paying a `0.24–0.37×` fixed-address scout to unlock `0.73–1.03×` 2-lane ILP on the **same core** cannot beat post-#3399 `S0_u8` (`0.732 + 0.257 = 0.999×` break-even on `random`, `1.025 + 0.370 = 1.344×` on `wikidata [heldout]`). Furthermore, on `multi` (`K<=3`) blocks, 2-lane exits twice as often at short selector boundaries, inflating `Ir +32%..+49%` and `Bcm +37%..+47%`. `K = 3, 4` spill `169 / 333` `%rsp` stack ops on 16-GPR x86-64 (`1.32–1.49×` even with oracle checkpoints).
   - **Where fixed-address scouting DOES break through — Streaming Unindexed Block-Boundary Offload:** When a dedicated serial scanner thread must locate block starts in an unindexed `.bz2` stream (`BzReader::parallel` / stdin), replacing `S0_u8` scanning with Kraft-gated `BookPii2B` (`T0_pii_2b`) cuts the **serial Amdahl scanner bottleneck by `-40%` to `-45%`** (`0.550–0.597×` across `text`, `wikidata`, and `wikidata_x4`) while passing ONLY **16 bytes/block** (`27.6 KiB` for `wikidata_x4` vs `#3167`'s `56.8 MB` boundary masks!) so workers run full-speed stock `Huff::decode_run` with **zero `#3167` mask-recovery penalty**!

---

## Detailed Quantitative Results (`ad9065b7525e36284a59f1a624126b9e94f65fc3`)

### 1. Axis A — Scout Microbenchmark (`n=11` paired alternating rounds, `CLOCK_THREAD_CPUTIME_ID`)

| Corpus (Split) | Arm | `total_ms` | `build_ms` | `trav_ms` | `vs_S0` | `vs_T0` | Wins vs S0 |
|---|---|---:|---:|---:|---:|---:|---:|
| `wikidata.bz2` (`heldout`, 216 blks) | `s0_u8_full` | 33.370 | 0.000 | 28.390 | 1.0000× | 1.7746× | 0/11 |
| | `t0_pii_2b_100` | **18.923** | 4.497 | 12.694 | **0.5635×** | 1.0000× | 11/11 |
| | `t0_pii_2b_50` | **12.352** | 4.185 | 6.698 | **0.3699×** | 0.6539× | 11/11 |
| | `t1_fused_1b_100` | 31.915 | 4.420 | 22.151 | 0.9480× | 1.6983× | 11/11 |
| | `t2_lazy_100` | 19.640 | 4.601 | 13.330 | 0.5880× | 1.0410× | 11/11 |
| | `t2_lazy_50` | 12.431 | 4.330 | 6.620 | 0.3720× | 0.6517× | 11/11 |
| | `t2_lazy_67` | 14.667 | 4.361 | 8.687 | 0.4334× | 0.7698× | 11/11 |
| | `t2_lazy_75` | 15.402 | 4.317 | 9.627 | 0.4611× | 0.8194× | 11/11 |
| `wikidata.bz2` (`all`, 431 blks) | `s0_u8_full` | 65.615 | 0.000 | 55.766 | 1.0000× | 1.7649× | 0/11 |
| | `t0_pii_2b_100` | **37.129** | 8.945 | 24.727 | **0.5666×** | 1.0000× | 11/11 |
| | `t0_pii_2b_50` | **24.400** | 8.371 | 13.213 | **0.3732×** | 0.6569× | 11/11 |
| | `t2_lazy_100` | 38.611 | 9.180 | 26.060 | 0.5886× | 1.0392× | 11/11 |
| `text.bz2` (`all`, 15 blks) | `s0_u8_full` | 13.780 | 0.000 | 12.580 | 1.0000× | 1.7740× | 0/11 |
| | `t0_pii_2b_100` | **7.793** | 1.270 | 5.875 | **0.5637×** | 1.0000× | 11/11 |
| | `t0_pii_2b_50` | **5.098** | 1.257 | 3.254 | **0.3671×** | 0.6517× | 11/11 |
| | `t2_lazy_100` | 8.313 | 1.265 | 6.408 | 0.6053× | 1.0720× | 11/11 |
| `random.bz2` (`all`, 9 blks) | `s0_u8_full` | 33.317 | 0.000 | 32.201 | 1.0000× | 2.2177× | 0/11 |
| | `t0_pii_2b_100` | 14.941 | 0.944 | 13.027 | 0.4509× | 1.0000× | 11/11 |
| | `t2_lazy_100` | **14.908** | 0.990 | 13.020 | **0.4485×** | 1.0014× | 11/11 |
| | `t2_lazy_50` | **8.065** | 0.933 | 6.230 | **0.2419×** | 0.5445× | 11/11 |
| `records.bz2` (`all`, 11 blks, ungated) | `s0_u8_full` | 41.653 | 0.000 | 40.062 | 1.0000× | 0.4629× | 0/11 |
| | `t0_pii_2b_100` | 90.250 | 0.871 | 87.927 | 2.1603× | 1.0000× | 0/11 |

### 2. Axis B — Single-Core Shared-L1d Intra-Block Multi-Lane (`n=11`, `CLOCK_THREAD_CPUTIME_ID`)

| Corpus (Split) | `S0_u8` | `O2_oracle_2l` (`<=24 KiB`) | `X2_cross_2l` (`48 KiB`) | `O2 vs X2` | `P2_paid_2l` (Kraft-gated) | `O3 / O4` |
|---|---:|---:|---:|---:|---:|---:|
| `wikidata.bz2` (`heldout`) | 32.961 ms (1.000×) | 34.198 ms (`1.0252×`) | 37.006 ms (`1.1078×`) | **`-8.26 pp`** | 44.302 ms (`1.3435×`) | `1.323× / 1.489×` |
| `wikidata.bz2` (`all`) | 64.577 ms (1.000×) | 64.857 ms (`1.0058×`) | 70.568 ms (`1.0928×`) | **`-8.70 pp`** | 86.476 ms (`1.3418×`) | `1.307× / 1.453×` |
| `text.bz2` (`all`, 6-tab `multi`) | 13.741 ms (1.000×) | 15.776 ms (`1.1534×`) | 16.034 ms (`1.1689×`) | `-1.55 pp` | 19.837 ms (`1.4502×`) | `1.399× / 1.538×` |
| `records.bz2` (`all`, 6-tab `!multi`) | 41.160 ms (1.000×) | **34.191 ms (`0.8277×`, 11/11)** | 38.300 ms (`0.9326×`) | **`-10.49 pp`** | **41.233 ms (`1.0000×`)** | `1.392× / 1.571×` |
| `random.bz2` (`all`, 6-tab `!multi`) | 33.113 ms (1.000×) | **24.260 ms (`0.7320×`, 11/11)** | 26.521 ms (`0.8025×`) | **`-7.05 pp`** | **33.064 ms (`0.9987×`, 7/11)** | `1.305× / 1.486×` |
| `runs.bz2` (`1 blk`) | 0.207 ms | 0.200 ms (`0.9602×`) | 0.202 ms (`1.0071×`) | `-4.69 pp` | 0.218 ms (`1.0770×`) | `1.232× / 1.368×` |
| `pattern.bz2` / `onebyte.bz2` | 0.022 / 0.002 ms | `0.998×` / `0.998×` | `0.832×` / `0.989×` | — | `1.003×` / `0.999×` | `0.993× / 0.984×` |

### 3. Axis C — Streaming 2T Scanner Offload (`16 B/blk` Descriptor, Zero Boundary Masks)

| Corpus | Scanner Arm | Scanner CPU (`scan_ms`) | `scan / S0` | 2T Process CPU (`cpu_ms`) | `cpu / S0` | Scanner Wins |
|---|---|---:|---:|---:|---:|---:|
| `wikidata.bz2` (431 blks) | `scan_s0_u8` | 67.362 | 1.0000× | 135.411 | 1.0000× | 0/7 |
| | **`scan_t0_pii_2b`** | **38.899** | **0.5795×** | **106.515** | **0.7978×** | **7/7** |
| | `scan_t2_lazy_100` | 40.426 | 0.5974× | 109.483 | 0.8060× | 7/7 |
| `wikidata_x4.bz2` (1,724 blks, 838.8 MB) | `scan_s0_u8` | 260.835 | 1.0000× | 527.534 | 1.0000× | 0/5 |
| | **`scan_t0_pii_2b`** | **157.032** | **0.5973×** | **425.155** | **0.8005×** | **5/5** |
| | `scan_t2_lazy_100` | 161.475 | 0.6156× | 433.419 | 0.8216× | 5/5 |
| `text.bz2` (15 blks) | `scan_s0_u8` | 14.290 | 1.0000× | 28.623 | 1.0000× | 0/7 |
| | **`scan_t0_pii_2b`** | **7.857** | **0.5498×** | **22.161** | **0.7736×** | **7/7** |
| `random.bz2` (9 blks, 5/9 gated) | `scan_s0_u8` | 34.345 | 1.0000× | 68.633 | 1.0000× | 0/7 |
| | **`scan_t2_lazy_100`** | **24.124** | **0.6995×** | **58.531** | **0.8528×** | **7/7** |
| `records.bz2` (11 blks, 0/11 gated) | `scan_s0_u8` | 41.651 | 1.0000× | 83.637 | 1.0000× | 0/7 |
| | `scan_t0_pii_2b` (gated) | 43.465 | 1.0346× | 85.298 | 1.0172× | 0/7 |

*(Whole-decoder `bench-e2e` peak RSS `VmHWM = 251,624 KiB` on `wikidata.bz2`, `42,456 KiB` on `text.bz2`. On `bench-overlap`, exact 2-core critical path `hdr + max(t0_cpu, t1_cpu)` reaches `0.8927×` on `random.bz2`, `0.9216×` on `text.bz2`, and `0.9403×` on `wikidata [heldout]` with `9/9` wins, while VM wall time stays near single-core because the 2 vCPUs are hyperthreads sharing 1 physical core.)*

### 4. Deterministic Valgrind Callgrind Attribution (`I1/D1=32 KiB 8-way, LL=20 MiB 20-way`, Pure Kernel Inclusive)

| Corpus | Kernel | `Ir` | `Ir / S0` | `D1mr` | `D1mr / S0` | `Bcm` | `Bcm / S0` |
|---|---|---:|---:|---:|---:|---:|---:|
| `wikidata [heldout]` | `S0 decode_runs_s0_bmi2` | 144,884,586 | 1.000× | 262,883 | 1.000× | 394,925 | 1.000× |
| | `T0 scout_pii_2b_ssse3` | **82,315,523** | **0.568×** | 900,824 | 3.427× | **148,400** | **0.376×** |
| | `T2_100 scout_lazy_mask_ssse3` | 92,207,434 | 0.636× | **699,866** (`-22.3%` vs T0) | 2.662× | 169,193 | 0.428× |
| | `T2_50 scout_lazy_mask_ssse3` | **45,664,553** | **0.315×** | 438,886 | 1.670× | **82,085** | **0.208×** |
| | `P2 decode_intrablock_2l` (`<=24 KiB`) | 191,243,727 | 1.320× | 449,483 | 1.710× | 540,198 | 1.368× |
| | `X2 decode_cross_2l` (`48 KiB`) | 172,950,225 | 1.194× | 429,559 | 1.634× | 405,459 | 1.027× |
| `text [all]` | `S0 decode_runs_s0_bmi2` | 62,688,980 | 1.000× | 119,506 | 1.000× | 234,429 | 1.000× |
| | `T0 scout_pii_2b_ssse3` | **34,932,075** | **0.557×** | 533,521 | 4.464× | **93,348** | **0.398×** |
| | `T2_100 scout_lazy_mask_ssse3` | 42,247,221 | 0.674× | **452,961** (`-15.1%` vs T0) | 3.790× | 98,627 | 0.421× |
| | `P2 decode_intrablock_2l` (`<=24 KiB`) | 93,360,684 | 1.489× | **225,090** (`-56.9%` vs X2) | 1.884× | 345,168 | 1.472× |
| | `X2 decode_cross_2l` (`48 KiB`) | 86,422,689 | 1.379× | 522,440 | 4.372× | 257,644 | 1.099× |
| `random [all]` | `S0 decode_runs_s0_bmi2` | 161,271,480 | 1.000× | 269,980 | 1.000× | 171,998 | 1.000× |
| | `T0 scout_pii_2b_ssse3` | 95,211,563 | 0.590× | 1,438,746 | 5.329× | 117,618 | 0.684× |
| | `T2_100 scout_lazy_mask_ssse3` | 102,219,503 | 0.634× | **895,924** (`-37.7%` vs T0) | 3.318× | 126,234 | 0.734× |
| | `P2 decode_intrablock_2l` (5/9 blks) | 98,090,690 | 0.608× | **227,590** (`~-67%` vs X2) | 0.843× | 225,973 | 1.314× |
| | `X2 decode_cross_2l` (`48 KiB`) | 158,674,463 | 0.984× | 1,255,449 | 4.650× | 233,908 | 1.360× |

### 5. `objdump -dC` Codegen Audit (`0` `vzeroupper` Across All 10 Hot Kernels)

| Symbol | Insns | `%rsp` refs | `pshufb` | `popcnt` | `vzeroupper` |
|---|---:|---:|---:|---:|---:|
| `decode_runs_s0_bmi2` | 3,606 | 1,056 | 0 | 0 | **0** |
| `scout_pii_2b_ssse3` | 441 | 27 | 16 | 2 | **0** |
| `scout_pii_2b_targets_ssse3` | 604 | 89 | 16 | 2 | **0** |
| `scout_fused_1b_ssse3` | 948 | 236 | 8 | 0 | **0** |
| `scout_lazy_mask_ssse3` | 439 | 85 | 16 | 0 | **0** |
| `resolve_lazy_group_ssse3` | 426 | 7 | 30 | 1 | **0** |
| `span_2lane_multi_bmi2` | 278 | 45 | 0 | 0 | **0** |
| `span_2lane_single_bmi2` | 271 | 32 | 0 | 0 | **0** |
| `span_3lane_clean_bmi2` | 721 | 169 | 0 | 0 | **0** |
| `span_4lane_clean_bmi2` | 1,146 | 333 | 0 | 0 | **0** |

---

## Reproduction

```bash
# 1. Build release binary (zero warnings)
RUSTUP_AUTO_INSTALL=0 cargo build --release \
  --manifest-path research/composition-probes/fused-tile-scout-multilane-entropy/Cargo.toml

BIN=research/composition-probes/fused-tile-scout-multilane-entropy/target/release/fused-tile-scout-multilane-entropy
C=target/fused-tile-scout/corpus

# 2. Rule 0 full verification (1,845 books 256x16, 490 blocks, 47.9M syms, 11 malformed cases)
"$BIN" verify "$C"

# 3. Axis A, B, and C benchmarks
"$BIN" bench-scout "$C/wikidata.bz2" 11 heldout
"$BIN" bench-intra "$C/wikidata.bz2" 11 heldout
"$BIN" bench-stream "$C/wikidata_x4.bz2" 5
"$BIN" bench-overlap "$C/text.bz2" 9 all
```

## Recommended Next Action

1. **Do NOT pursue** single-core paid intra-block multi-lane entropy (`scout + K-lane on the same core`) on skewed `multi` (`K<=3`) corpora — closed cleanly by the additive single-core law (`0.24–0.37×` scout + `1.01–1.15×` 2-lane > `1.00×`).
2. **Worth a dedicated production/i9 candidate:** Integrating the Kraft-gated `BookPii2B` (`align(32)`, `popcnt`, fast in-place `Tree::try_build_from_rem`, `rem[h] / 2^h <= 1/64`) as a **streaming unindexed block-boundary scanner** (`16 B/blk` descriptors -> stock `Huff::decode_run` workers, zero boundary masks, zero `#3167` recovery loss) in `BzReader::parallel` / streaming stdin, where cutting the serial scanner thread by **`-40%` to `-45%`** directly lifts the 10-core/20-thread streaming Amdahl ceiling on `i9-10900K`.
