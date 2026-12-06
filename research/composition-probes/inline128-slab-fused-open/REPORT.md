# Empirical Dissection Report: `decoder-composition--inline128-slab-fused-open`

- **Programme:** `decoder-composition`
- **Investigation:** `inline128-slab-fused-open`
- **Mechanisms:** `edges-overlaid-inline128-endpoint`, `zero-permute-gather-rle1-crc`, `speculative-l1d-slab-rle1-crc`
- **Base `origin/master` pin:** `6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Frozen pre-data protocol pin:** `dda68a23fc9d9c24404646401c4b8bb1b195c73a` ([PROTOCOL.md](PROTOCOL.md))
- **Safety & scope contract:** `#![forbid(unsafe_code)]`, `cargo clippy --release --all-targets -- -D warnings` clean, `cargo test --release` 6/6 PASS; zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.
- **Host:** 2-vCPU Intel Xeon Haswell (`Model 63`, 2.30 GHz, AVX2/BMI1/BMI2/PCLMULQDQ, 32 KiB L1d, 256 KiB L2, 45 MiB L3), Valgrind 3.22, Rust 1.99.1.

---

## 1. Executive Summary & Frozen Decision-Rule Verdicts

| Frozen Rule | Target | Verdict | Exact Evidence Summary |
|---|---|---|---|
| **Rule 0** (Exactness & Safety) | 0 mismatches across exhaustive, adversarial, corpus checks; `#![forbid(unsafe_code)]`; `clippy -D warnings` clean | **PASS** | `6/6` unit/exhaustive/adversarial suites PASS (`28,688` binary $n \le 8$, `363` ternary $n \le 5$, `300+` seeded periodic/spirals, all 4-byte RLE1 chunk & segment straddles, `onebyte`, `RunUnfinished`); `610/610` corpus block × arm byte+CRC checks exact (`data/verify.tsv`). |
| **Rule 1** (M1 `Inline128Overlay`) | `induced` `Ir` `-25%` vs `C1` & `-10%` vs `V1_aos6` at `<=1.00x` heap; `JCC-32B COLD64M` `CI_hi < 0.96` | **FAIL (structural obstruction)** | At `0 B` extra node/rule heap (`0.999x` kernel heap), `Inline128` cuts allocated rules **`-69.2%`** (`open_low_rn`: `35,288 -> 10,872`) and **`-95.9%`** (`open_mid_rn`: `20,144 -> 826`), **yet LOSES to `V1_aos6` (`#2361`) by `+9.9%..+17.0%` `induced` `Ir`** (`14.88M`/`15.83M` vs `13.53M` on `open_low_rn`; `10.52M` vs `10.01M` on `open_mid_rn`) and adds `+38%..+63%` `%rsp` spills inside `eliminate`. `V1_aos6` (`24 B/node`) remains strictly superior to inline-`u128` (`32–36 B/node`). |
| **Rule 2** (M2 `Gather` & M3 `SpecSlab`) | `Walk+RLE+CRC` `Ir` `-10%` OR `2 MiB` L3 `DLmr+DLmw` `-20%`; `JCC-32B COLD64M` `CI_hi < 0.97` (M2) / `< 0.94` (M3); guards `<= 1.03x` | **PARTIAL / FAIL on CPU & guards** | **M3 (`V3b_spec_vec`) CRUSHES the L3 cache bar:** cuts 2 MiB L3 misses by **`-78.5%`** (`open_low_rn`: `514,851 -> 110,520`; `DLmw` **`-86.8%`**), **`-74.3%`** (`open_mid_rn`), **`-71.6%`** (`guard_runs`), cuts `D1mr` **`-15.0%..-21.8%`**, and eliminates the `900 KiB` `raw_buf` (`-52 KiB` kernel heap). **However**, it burns **`+20.07M Ir` (`+26.7%`)** in `walk+rle` (`+4.04M` from 4 KiB `unrle_avx2_2load` call amplification + `+16.0M` from `SpecWalk` slab-flush checks and segment repairs) and regresses `+15%..+33%` on `guard_rle_adv` (`29.5%` segment repairs). **M2 (`V3a_gather`)** cuts `DLmw` `-15.6%` (`open_low_rn`) and wins `11/11` rounds on `open_dense_rn` `JCC-32B COLD64M` (`0.9686x`, `CI [0.8964, 0.9880]`, `NOISY` cell), but adds `+4.06M Ir` (`+5.4%`) and `+23K..+56K DLmr` from non-sequential 4 KiB chunk reads. |
| **Rule 3** (Full Composition `V4`/`V5`) | Total `Ir` `-12%` vs `C1`; disjoint `JCC-32B COLD64M` `CI_hi <= 0.90` on low & mid; guards `<= 1.03x` | **FAIL** | Composing safe `Slot4` (`+3.05M..+4.42M Ir` Pass-1 tax) + `Inline128Unpack9` (`+1.35M Ir` vs `V1_aos6`) + M2/M3 yields `1.012x` (`V4`) and `1.112x` (`V5_vec`) total `Ir` on `open_low_rn`. Furthermore, `JCC-32B COLD64M` timing on this VM is mostly `NOISY` (`IQR/med > 0.08`) due to 4 ms Linux `schedstat` jiffy quantization on 12–40 ms single-pass corpora. |

---

## 2. Deterministic Valgrind Callgrind Dissection (`I1=32K, D1=32K, LL=2M`)

Measured via `valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=2097152,16,64 --collect-atstart=no --toggle-collect=*run_arm_over_blocks*` (`data/callgrind_l3_2m.tsv`).

### 2.1 `open_low_rn` (14/14 Open blocks, `12,582,912` B)

| Arm | Total `Ir` | vs `C1` | `D1mr` | `DLmr` | `DLmw` | `DL` (`mr+mw`) | vs `C1` `DL` | `Bcm` | `Pass1 Ir` | `Induced Ir` | `Walk+RLE+CRC Ir` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `C0_ship` | 166,316,507 | 0.973x | 2,139,691 | 44,960 | 469,825 | 514,785 | 1.000x | 839,990 | — | 17,320,735 | — |
| `C1_matched` | 170,868,702 | 1.000x | 2,142,712 | 45,029 | 469,822 | 514,851 | 1.000x | 815,869 | 66,863,927 | 16,691,579 | 75,246,596 |
| **`V1_aos6`** | **170,596,566** | 0.998x | 2,136,669 | 45,019 | 469,277 | 514,296 | 0.999x | **752,788** | 69,913,656 | **13,529,769 (-18.9%)** | 75,262,292 |
| `V2a_i128p8` | 172,898,188 | 1.012x | 2,178,049 | 45,018 | 469,240 | 514,258 | 0.999x | 751,321 | 69,913,656 | 15,831,363 (-5.2%) | 75,262,292 |
| `V2b_i128u9` | 171,942,572 | 1.006x | 2,156,257 | 45,017 | 469,195 | 514,212 | 0.999x | 751,431 | 69,913,656 | 14,875,747 (-10.9%) | 75,262,292 |
| `V3a_gather` | 171,894,476 | 1.006x | 1,785,550 | 68,351 | 396,686 | 465,037 | 0.903x | 824,675 | 66,863,927 | 16,691,579 | 79,305,631 (+5.4%) |
| **`V3b_spec_vec`** | 188,908,618 | 1.106x | **1,676,547** | 48,406 | **62,114** | **110,520** | **0.215x (-78.5%)** | 1,270,155 | 66,863,927 | 16,691,481 | 95,314,067 (+26.7%) |
| `V4_comp_contig` | 172,968,179 | 1.012x | 1,797,474 | 68,489 | 397,158 | 465,647 | 0.904x | 760,317 | 69,913,656 | 14,875,649 | 79,321,358 |
| `V5_comp_vec` | 189,966,602 | 1.112x | 1,688,326 | 48,466 | 62,282 | 110,748 | **0.215x (-78.5%)** | 1,205,735 | 69,913,656 | 14,875,649 | 95,314,342 |
| `V5_comp_stitch` | 192,640,186 | 1.127x | 1,885,448 | 89,685 | 410,997 | 500,682 | 0.972x | 1,208,846 | 69,913,656 | 14,875,649 | 95,314,342 |

### 2.2 `open_mid_rn` (14/14 Open, `12,582,912` B) & `guard_runs` (8/8 Open, `8,388,608` B)

| Corpus | Arm | Total `Ir` | `D1mr` | `DLmr` | `DLmw` | `DL` (`mr+mw`) | vs `C1` `DL` | `Pass1 Ir` | `Induced Ir` | `Walk+RLE+CRC Ir` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `open_mid_rn` | `C1_matched` | 212,140,363 | 3,317,119 | 63,924 | 488,833 | 552,757 | 1.000x | 100,010,215 | 11,934,893 | 88,254,525 |
| `open_mid_rn` | `V1_aos6` | 214,416,457 | 3,317,806 | 63,960 | 487,516 | 551,476 | 0.998x | 104,431,906 | **10,012,195 (-16.1%)** | 88,254,525 |
| `open_mid_rn` | `V2b_i128u9` | 214,925,501 | 3,330,688 | 63,911 | 487,545 | 551,456 | 0.998x | 104,431,906 | 10,521,211 (-11.8%) | 88,254,525 |
| `open_mid_rn` | `V3a_gather` | 213,330,561 | 2,956,980 | 120,257 | 446,541 | 566,798 | 1.025x | 100,010,215 | 11,935,244 | 92,322,127 |
| `open_mid_rn` | **`V3b_spec_vec`** | 231,011,922 | **2,819,578** | 70,495 | **71,728** | **142,223** | **0.257x (-74.3%)** | 100,010,215 | 11,935,075 | 108,952,971 |
| `open_mid_rn` | `V4_comp_contig` | 216,115,475 | 2,969,255 | 120,358 | 446,196 | 566,554 | 1.025x | 104,431,906 | 10,521,464 | 92,322,127 |
| `guard_runs` | `C1_matched` | 76,989,746 | 1,066,096 | 24,135 | 268,807 | 292,942 | 1.000x | 31,616,139 | 2,120,517 | 38,299,111 |
| `guard_runs` | `V1_aos6` | 78,261,688 | 1,066,545 | 24,122 | 268,772 | 292,894 | 1.000x | 33,234,944 | **1,829,795 (-13.7%)** | 38,299,111 |
| `guard_runs` | `V3a_gather` | 77,381,462 | 886,073 | 39,744 | 227,672 | 267,416 | 0.913x | 31,616,139 | 2,120,517 | 40,283,239 |
| `guard_runs` | **`V3b_spec_vec`** | 88,539,709 | **834,026** | 23,668 | **59,417** | **83,085** | **0.284x (-71.6%)** | 31,616,139 | 2,120,265 | 50,391,150 |

---

## 3. Root-Cause Dissection of Every Mechanism

### 3.1 Why M1 (`Inline128`) Loses to `OverlaidAos6` (`#2361`) Despite -69%..-96% Rule Allocations
- **Rule allocation drop (`data/verify.tsv`):** `Inline128` eliminates `69.2%` of rules on `open_low_rn` (`35,288 -> 10,872`), `95.9%` on `open_mid_rn` (`20,144 -> 826`), `76.9%` on `open_dense_rn` (`12,957 -> 2,992`), and `64.2%` on `guard_records` (`7,759 -> 2,775`), at `endpoint_extra_B = 16–32 B` (`0 B` extra node/rule heap).
- **Why it still loses `+9.9%..+17.0%` `induced` `Ir`:**
  1. `OverlaidAos6` nodes are `24 B` (`6 × u32`) and write 8 bytes (`(u32, u32)`) into a sequential L1d-hot `rules[]` region overlaid in `edges`.
  2. `Inline128Pack8` (`32 B/node`, `+33%`) and `Inline128Unpack9` (`36 B/node`, `+50%`) pay a 16-byte `u128` load/store on **every node** (including the ~50% empty `len=0` and singleton joins) AND execute software 128-bit variable shift-and-OR (`rw << (8 * lt)`, which compiles on x86-64 to `shld` + conditional `>= 64` branch).
  3. **`objdump` confirmation (`data/objdump_audit.tsv`):** `aos6_elim_plain` has `408` insns, `88 B` frame, `48` `%rsp` refs; `i128p8_elim_plain` has `379` insns, `120 B` frame, `66` `%rsp` refs (`+37.5%`); `i128u9_elim_plain` has `365` insns, `136 B` frame, `78` `%rsp` refs (`+62.5%`). Zero `vzeroupper` in all kernels.

### 3.2 Exact Breakdown of M3 (`SpeculativeL1dSlabRleCrc`)'s `-78.5%` L3 Win vs `+20.07M Ir` Cost
From `data/callgrind_top_open_low_rn_{C1_matched,V3a_gather,V3b_spec_vec}.tsv`:
- **Where the `-78.5%` L3 miss drop comes from:**
  - `mibz2::rle::unrle_avx2_2load` `DLmw` drops **`-92.0%`** (`196,611 -> 15,712`), and total `walk+rle` `DLmw` drops **`-95.2%`** (`332,045 -> 15,929`), because RLE1+CRC runs directly on the L1d-hot 4 KiB slab before it ever hits a `900 KiB` `raw_buf`!
  - Kernel heap drops `-52.4 KiB` (`1,123.8 -> 1,071.4 KiB` on `open_low_rn`) and the `900 KiB` `raw_buf` is eliminated completely.
  - Note: stitching vectored segments back into a contiguous `Vec<u8>` (`V5_comp_stitch`) immediately puts back `348.7K DLmw` + `41.2K DLmr` (`0.972x C1`) and `+2.67M Ir`.
- **Where the `+20.07M Ir` and `+454K Bcm` cost comes from:**
  1. **4 KiB RLE1 call amplification (`+4.04M Ir`, `15x Bcm`):** `mibz2::rle::unrle_avx2_2load` takes `5.76M Ir` / `999 Bcm` when called once per 900 KiB block (`C1_matched`), vs `9.41M Ir` / `14,394 Bcm` in `V3a_gather` and **`9.80M Ir` / `15,012 Bcm`** in `V3b_spec_vec` (~220 calls/block). Calling `unrle` at 4 KiB granularity pays the AVX2 prologue/tail/reserve setup ~220× per block.
  2. **`SpecWalk` inner-loop + flush + repair overhead (`+16.0M Ir`, `+380K Bcm`):** Per-step slab-limit / `first_set` checks inside `SpecWalk::run::<4/3/2/1>` plus `flush_slab_l1d` (`15.89M Ir` inclusive) + segment boundary re-walks (`10/210 = 4.8%` on `open_low_rn`, `5/210 = 2.4%` on `open_mid_rn`, `3/165 = 1.8%` on `open_dense_rn`, `14/120 = 11.7%` on `guard_runs`, `31/105 = 29.5%` on `guard_rle_adv`, `17/105 = 16.2%` on `guard_records`).

### 3.3 Why Safe `#![forbid(unsafe_code)]` `Slot4` Pass 1 Regressed `+4.4%..+5.1% Ir`
- `pass1_shipped` vs `pass1_slot4`: `66.86M` vs `69.91M` (`+4.56%`, `open_low_rn`), `100.01M` vs `104.43M` (`+4.42%`, `open_mid_rn`), `31.62M` vs `33.23M` (`+5.12%`, `guard_runs`).
- In safe Rust, `Slot4Queues::push_thin` retains slice bounds checks on `out[at..at+32]` while adding bit-masking `(s & (OVF_BIT | 2047)) + 2*w <= 2016` and `thin_of(a)` on thick strips. This `+3.05M..+4.42M Ir` Pass-1 tax completely masked `V1_aos6`'s `-3.16M Ir` `induced` savings in `V1_aos6`/`V4`/`V5`.

### 3.4 Exact `0.21` MTF Early-Bail Diagnostic (`data/mtf_bail_diag.tsv`)
Production `src/open.rs:962` lowered `OPEN_BAND` to `0.21`, but `src/runs/fold.rs:151` retained `refused = (7 * max_len).div_ceil(25)` (`0.28`). Because `records >= lits` and `n <= max_len`, `lits >= (21 * max_len).div_ceil(100)` is a zero-false-negative refusal: on `real_repo_open`, switching `0.28 -> 0.21` raises caught non-Open blocks from `8/10` to **`10/10`** (eliminating `2/2` wasted Pass 2s) with **`0` false negatives** across all 8 tested corpora.

---

## 4. Paired Timing Matrix (`default` & `JCC-32B`, `WARM` & `COLD64M`)

All 4 matrices (`n = 11` rotating Latin-square rounds, `taskset -c 0`, `data/bench_{default,jcc32}_{warm,cold64}.summary.tsv`) were collected with both `/proc/thread-self/schedstat` thread CPU time and `Instant::now()` wall time (`.wall_summary.tsv`).

- **Instrumentation note (honest validity):** On this shared cloud Haswell VM, `/proc/thread-self/schedstat` quantizes to 4 ms (250 Hz) kernel jiffies (visible as `med_ms` clustering at `12, 16, 24, 28, 32, 36, 40 ms`) and host CPU-quota throttling inflates wall time ~4–5× (`~160–190 ms` vs `~32–40 ms` CPU). Under the frozen `IQR/med <= 0.08` validity bar, most `COLD64M` cells are honestly marked **`NOISY`** and never promoted to `PASS`.
- **Consistent directional signals across `JCC-32B` (`default` showed a ~+9% layout penalty on `V1/V2` that vanished under `JCC-32B`):**
  - `open_dense_rn` `JCC-32B COLD64M`: `V3a_gather` **`0.9686x C1`** (`11/11` wins, `CI [0.8964, 0.9880]`, `0.9265x V1`, `NOISY`); `V4_comp_contig` `0.9765x C1` (`8/11` wins, `NOISY`); `JCC-32B WARM`: `V4_comp_contig` `0.9460x C1` (`8/11` wins, `NOISY`).
  - `open_mid_rn` `JCC-32B COLD64M`: `V2a_i128p8` `0.9962x C1` (`8/11` wins, `NOISY`); `V4_comp_contig` `0.9792x C1` (`6/11` wins, `NOISY`).
  - `guard_rle_adv` `JCC-32B COLD64M`: `V3a_gather` `0.9997x` (guard-safe), whereas `V3b_spec_vec` (`1.1477x`), `V5_comp_vec` (`1.2294x`, `VALID`), and `V5_comp_stitch` (`1.3316x`) confirm the segment-repair guard penalty (`29.5%` repairs).

---

## 5. Limits & Concrete Next Action

- **Limits:** 2-vCPU Haswell cloud VM receipt only (unpriced; not i9-10900K C6). Single-pass timing quantized at 4 ms jiffies; Callgrind `LL=256K` sweep was omitted within the 90-minute wall budget (2 MiB L3 + 32 KiB L1d captured across 20 runs + 3 top-symbol profiles).
- **Concrete Next Actions:**
  1. **Do not adopt `Inline128` (`32–36 B/node`) or safe `Slot4` Pass 1** — keep `ShippedQueues` Pass 1 + `OverlaidAos6` (`#2361`, `-18.9%` `induced` `Ir`, `24 B/node`, `0 B` extra heap).
  2. **To unlock M3's `-78.5%` L3 miss reduction (`-86.8% DLmw`) at neutral/negative `Ir`:** design an inlined slab RLE1+CRC fuse inside `Walk::run::<4>` at `16–32 KiB` slab size (4–8× fewer `unrle` prologues) with a per-block RLE1-density gate (skip speculative repair on high-run blocks like `guard_rle_adv`), paired with vectored downstream consumers (`DecodeBuf` / `writev`).
  3. **Production quick win (`src/runs/fold.rs:151`):** tighten `refused` from `(7 * max_len).div_ceil(25)` (`0.28`) to `(21 * max_len).div_ceil(100)` (`0.21`) in a dedicated root-`src/` PR to match `OPEN_BAND` with zero false negatives.
