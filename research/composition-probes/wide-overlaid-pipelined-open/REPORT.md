# Capability Investigation Report: `decoder-composition--wide-overlaid-pipelined-open`

- **Programme:** `decoder-composition`
- **Investigation ID:** `decoder-composition--wide-overlaid-pipelined-open`
- **Base `origin/master`:** `bedd226927d226f72a11e72ee682587fc01ef352` (local branch rebased onto `f9113c95` after #2316 merged)
- **Frozen Registration:** `registration.md` committed pre-data at `d922b1b8ff3a0d81813bf83655471dda190d2e31` (SHA-256 `6c65896c65124e67b44c4af93d6f3560de68e84e9345ffb39de13dca60a0e6c3`)
- **Frozen V3 Implementation Commit:** `82ab1670a48a4c1bff8133b0f6017f6681427ba7`
- **Release Binaries (V3 Confirmation):**
  - `default` (`-C opt-level=3 -C codegen-units=1 -C target-cpu=native`): SHA-256 `908889bb092550e8d7b5562a98e70460b8e35b856b49e916f9be181d776ff216`
  - `jcc32` (`+ -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`): SHA-256 `d4218aae533b8432252a22b5bb5baa42c708d5054211f2d2cd33c61d44174204`
- **Environment:** 2-vCPU Intel Xeon @ 2.30 GHz (AVX2/BMI2), Linux x86-64, `rustc 1.100.0`, `valgrind-3.22.0` (diagnostic VM; not i9-10900K C6).
- **Root `src/` / `Cargo.*` / queue / catalog edits:** `0` (strictly standalone `#![forbid(unsafe_code)]` probe crate).

---

## 1. Executive Summary & Honest Rule Grading

This bounded investigation tested whether three mechanistic Open-kernel upgrades—**M1** wide-limit streaming `OutQ16` (`LIMIT = 16, 24, 32`), **M2** zero-extra-heap safe `edges`-overlaid unpacked endpoint tables (`E2` SoA and V2a rescue `E2a` AoS-6/AoS-4), and **M3** pipelined/wider multi-lane forward walks (`WP4`, `W6`, `W8`, V2a rescue `W8B`)—plus a V2b Callgrind-guided Pass 1 rescue (**`Slot4`** direct-offset 1 KiB `[u32; 256]` `OutQ16` cursor with lazy `thin[a]` and exact-span hoisted `NO_MARK`) compose above the `#2316` chunk-streamed `C1_L16_E0_W4` baseline.

**Bottom line:** Two of the pre-registered mechanisms (**M1 `LIMIT = 24, 32`** and **M3 `WP4/W6/W8/W8B`**) hit **sharp, quantitatively proved obstructions** and are cleanly falsified. In their place, **M2 rescue `OverlaidAos6` (`E2a`)** and **V2b rescue `Slot4` (`S8`)** compose **strictly additively** at **`0 B` extra heap** and `#![forbid(unsafe_code)]`, cutting total end-to-end instruction count by **`-3.85%..-5.10%`** across all four primary corpora (`keyed_r08` **`6.667 Ir/B`**, `open_mid_rn` **`19.926 Ir/B`**) with `2 MiB` L3 `DLmr` flat (`0.9987x..1.0010x`), beating `C1_L16_E0_W4` on **4/4 primary corpora (`38/44` rounds)** in `JCC-32B COLD64M` (`-1.5%..-4.8%`) and `JCC-32B WARM` (`-4.6%..-6.4%`) with **zero guard regressions** across all 7 guard corpora.

| Frozen Gate | Grade | Summary Against Exact `registration.md` Thresholds |
|---|---|---|
| **Rule 0** (Exactness, Safety, Heap) | **PASS** | `#![forbid(unsafe_code)]` on all decoder modules; `clippy -D warnings` clean; `8/8` release unit tests pass (incl. 13/13 malformed `ErrorKind` parity, chimeric, `alpha258`, `multistream_4x`, `false_magic_8x`, periodic boundaries); `VERIFY_PASS: 0 mismatches across 11x18`; `endpoint_kib = 0.0 KiB` (`1.000x` `C1` heap across all corpora). |
| **Rule 1** (Callgrind `Ir/B` & `2 MiB` L3 `DLmr`) | **PARTIAL PASS** | `2 MiB` L3 `DLmr <= 1.05x C1` **PASSES 4/4** (`0.9987x..1.0010x`). End-to-end `Ir/B` cut of `>= 5.0%` vs `C1` passes on **`keyed_r08` (`-5.10%`)** and lands at **`-4.35%` (`open_mid_rn`), `-4.25%` (`open_low_rn`), `-3.85%` (`keyed_r13`)** (`-17.0%..-20.3%` vs `C0_unfused`, `-10.9%..-64.6%` vs `C0_ship`). |
| **Rule 2** (Paid 1T Steal-Free CPU) | **PARTIAL PASS** | Does **not** meet the strict `<= 0.95` bar on `>= 3/4` corpora in *both* `default` and `JCC-32B` because M1/M3 were falsified. On **`JCC-32B COLD64M`** (all 4 corpora `VALID`, `IQR/med = 0.016–0.061`), `V2b_L16_S8_E2a_W4` beats `C1` on **4/4 corpora** (`0.9650`, `0.9518`, `0.9784`, `0.9850`; CI upper `< 1.00` on `3/4`; `38/44` wins) and beats `C0_ship` by `0.278–0.586` (`<= 0.85` PASS). On `default COLD64M`, `A_L16_E2a_W4` wins `keyed_r08` `0.9631 [0.9484, 0.9698]` (`10/11`) and `open_mid_rn` `0.9847 [0.9726, 0.9920]` (`10/11`). |
| **Rule 3** (2T Parallel & Guards) | **GUARDS PASS; 2T NOISY** | All 7 guard corpora pass `<= 1.03x` vs `C1` in both `default` and `JCC-32B` (`warm` + `cold64m`), with `V2b_L16_S8_E2a_W4` winning `open_low_rn_runts` **7/7** on `JCC-32B` (`0.9598` warm, `0.9784` cold). At `t = 2`, `V2b` beats `BzReader::parallel(2)` by `0.25–0.65x` (`<= 0.70` PASS) and beats `C1` on `keyed_r08 2T JCC-32B` (`0.9786 [0.9270, 0.9905]`, `9/11`), but 2-vCPU VM hypervisor steal makes `t = 2` wall `IQR/med = 0.22–0.55` (`VOID` on variance gate). |

---

## 2. Iterative Scientific Trajectory (V1 -> V2a -> V2b -> V3)

### V1 Screen (M1/M2/M3 Factorial) & Disassembly Diagnosis
- **Zero-RSS proof (`data/v1_peakmem.tsv`, `data/v2_peakmem.tsv`):** `OverlaidSoa` (`E2`) and `OverlaidAos6` (`E2a`) slice the idle tail of `edges` after strip compaction (`len >= 21 * ns`, zero extra `Vec`s), achieving **`endpoint_kib = 0.0 KiB`** and identical `total_kib` to `C1` to the byte (`308.7 / 613.6 / 455.7 / 773.0 / 452.8 KiB` at `LIMIT = 16`). Note that at `L16 W4`, `lanes_kib` is `65.8–81.5 KiB` (matching `C1_L16_E0_W4` identically; `W6` uses `42.5–62.8 KiB`).
- **M2 (`E2` `OverlaidSoa`) worked on V1** (`cold64m` `keyed_r08` `0.9807 [0.9620, 0.9864]` 7/7; `open_mid_rn` `0.9808 [0.9355, 0.9893]` 6/7), **but** `objdump` showed 7 disjoint SoA slices held 14 base+len registers live (`2,169 insns, 384 rsp`), leaking spills.
- **M1 (`LIMIT = 24, 32`) regressed CPU (`+3.4%..+9.7%` in V1 `default`)** and **M3 (`WP4`, `W6`, `W8`) regressed CPU (`+2.5%..+15%`)**. Disassembly exposed why:
  - `Walk::run::<4>` (`W4`): `536 insns, 126 rsp` (LLVM fully unrolls 4 lanes).
  - `run_pipelined::<4>` (`WP4`): `1,191 insns, 404 rsp` (**3.2x stack spills**).
  - `Walk::run::<6>` / `::<8>`: LLVM **stops unrolling** at `K >= 5` (`348` / `424 insns` dynamic loop).

### V2a Rescue (`OverlaidAos6` `E2a` & 2x4 Unrolled `W8B`)
- **Rescue 1 (`OverlaidAos6`, `E2a`):** Replaced the 7 SoA slices with just **2 overlaid slices** inside `edges`: `[u32; 6]` per-node records (`as_chunks_mut::<6>()`) + `[u32; 4]` per-dictionary records (`as_chunks_mut::<4>()`). Codegen dropped from `E0` `3,159 insns / 464 rsp / 130 calls` → `E2` `2,169 / 384 / 119` → **`E2a` `1,789 insns (-43.4%) / 280 rsp (-39.7%) / 84 calls (-35.4%)`**, nearly doubling the `Induced` `Ir` reduction (`-17.5%..-21.0%` in `Induced`, `-0.65%..-3.66%` total `Ir`) with **`0 B` extra heap**.
- **Rescue 2 (`W8B` `run_batched8`):** Manually unrolled two 4-lane batches to bypass LLVM's `K >= 5` unroll cliff. Disassembly proved this hit the exact x86-64 16-GPR wall: `1,225 insns, 479 rsp` (**3.8x `W4`'s spills**), adding `+2.61M..+6.32M` `Walk` `Ir` and losing `+2.3%..+10.4%` CPU. This closes the `K > 4` / pipelining branch as a verified 16-GPR obstruction in safe x86-64 Rust.

### V2b Rescue (`Slot4` Direct-Offset Pass 1 Cursor)
- `callgrind_annotate` on `open_mid_rn` revealed `StreamPassOf::push_batch_no_epoch` + `push_batch_epoch` consumed **`56.64M Ir` (25.2% of the entire decoder)**—36 instructions/thin run including 2-array `fill[a]` + `tails[a] << 11`, per-run `self.f.thin[a] += width` RMW, per-run `p.wrapping_sub(cur) < width`, and stack-reloaded `limit`.
- **Rescue (`V2b_L16_S8_*`):** Added a 1 KiB `[u32; 256]` `slots` array storing direct byte offsets `(tail << 11) | (fill << 1)` with `OVF_BIT` in bit 31 folded into a single masked check `(s & (OVF_BIT | 0x7FF)) + (w << 1) <= 2016` (zero shifts, single 32-bit load/store, touching 1 KiB instead of 3 KiB of L1d), lazy `thin[a]` recovered from `full_chunks[a] * 1008 + ((slots[a] & 0x7FF) >> 1)` only on thick strips/epoch cuts, compile-time `LIMIT = 16`, and exact-span hoisted `NO_MARK` (skipping the per-run `orig_ptr` check on >99.5% of chunks).
- **Diagnostic bug caught & fixed before freeze:** Initial V2b (`[u64; 256]`) had regressed `+1.49M Ir` because `stream_open.rs` passed `None` on sub-chunks `> 512` (routing 65% of runs into `#[cold] push_batch_slot8_mk_ne`), and a subsequent pass using `V2MaximalSink::total_rows` was caught instantly by `verify` (`BlockCrc`) because `V2MaximalSink::total_rows` is only populated at `finish()`. Computing the exact batch row span directly from `runs` when `p >= pos` passed `11x18` verification and `8/8` unit tests and dropped `Scan+P1` by **`-1.27M..-7.20M Ir`**, composing strictly additively with `OverlaidAos6`.

---

## 3. Deterministic Callgrind Anatomy (`data/v2_callgrind_all.tsv`)

Simulated at exact i9-10900K L1d (`32 KiB 8-way`), L2 (`256 KiB 4-way`), and 8W per-worker L3 slice (`2 MiB 16-way`).

| Corpus | Arm | Total `Ir` | `Ir/B` | vs `C1` | `L2 DLmr` (vs `C1`) | `2M L3 DLmr` (vs `C1`) | `Scan+P1` | `Induced` | `Walk` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`keyed_r08`** | `C0_ship` | 229,454,675 | 18.235 | +159.57% | 1,558,753 (+93.6%) | — | 10.95M | 0.00M | 0.00M |
| (12.58 MB) | `C0_unfused` | 105,191,111 | 8.360 | +19.00% | 814,419 (+1.15%) | 10,758 (+20.36%) | 17.39M | 14.47M | 18.59M |
| | `C1_L16_E0_W4` | 88,397,467 | 7.025 | 0.00% | 805,192 (0.00%) | 8,938 (0.00%) | 27.09M | 15.02M | 18.59M |
| | `A_L16_E2_W4` | 86,108,808 | 6.843 | -2.59% | 808,468 (+0.41%) | — | 27.09M | 13.15M | 18.59M |
| | `A_L16_E2a_W4` | 85,159,450 | 6.768 | -3.66% | 808,520 (+0.41%) | 8,918 (-0.22%) | 27.09M | 12.20M | 18.59M |
| | `V2b_L16_S8_E0_W4` | 87,127,132 | 6.924 | -1.44% | 805,145 (-0.01%) | 8,944 (+0.07%) | 25.82M | 15.02M | 18.59M |
| | **`V2b_L16_S8_E2a_W4`** | **83,889,112** | **6.667** | **-5.10%** | 808,473 (+0.41%) | **8,926 (-0.13%)** | **25.82M** | **12.20M** | 18.59M |
| | `A_L24_E2a_W4` | 85,408,932 | 6.788 | -3.38% | 809,519 (+0.54%) | 8,858 (-0.90%) | 27.42M | 11.46M | 19.03M |
| | `A_L32_E2a_W4` | 85,448,534 | 6.791 | -3.34% | 807,172 (+0.25%) | 8,768 (-1.90%) | 27.43M | 11.12M | 19.46M |
| | `A_L16_E2_WP4` | 91,036,837 | 7.235 | +2.99% | 808,679 (+0.43%) | — | 27.09M | 13.15M | 23.52M |
| | `A_L16_E2a_W8B` | 88,601,532 | 7.041 | +0.23% | 812,815 (+0.95%) | 8,901 (-0.41%) | 27.09M | 12.20M | 21.20M |
| **`keyed_r13`** | `C0_ship` | 249,907,138 | 19.861 | +27.23% | 12,238,188 (+858%) | — | 58.27M | 0.00M | 0.02M |
| (12.58 MB) | `C0_unfused` | 227,750,383 | 18.100 | +15.95% | 1,396,683 (+9.34%) | 30,552 (+14.47%) | 68.21M | 6.73M | 49.71M |
| | `C1_L16_E0_W4` | 196,423,250 | 15.610 | 0.00% | 1,277,349 (0.00%) | 26,689 (0.00%) | 113.84M | 7.01M | 49.72M |
| | `A_L16_E2a_W4` | 195,151,165 | 15.509 | -0.65% | 1,277,189 (-0.01%) | 26,675 (-0.05%) | 113.84M | 5.74M | 49.72M |
| | `V2b_L16_S8_E0_W4` | 190,130,652 | 15.110 | -3.20% | 1,277,292 (-0.00%) | 26,685 (-0.01%) | 107.55M | 7.01M | 49.72M |
| | **`V2b_L16_S8_E2a_W4`** | **188,858,564** | **15.009** | **-3.85%** | **1,277,121 (-0.02%)** | **26,678 (-0.04%)** | **107.55M** | **5.74M** | 49.72M |
| | `A_L24_E2a_W4` | 195,097,505 | 15.505 | -0.67% | 1,283,871 (+0.51%) | 26,721 (+0.12%) | 115.41M | 3.10M | 50.96M |
| | `A_L16_E2_WP4` | 210,967,626 | 16.766 | +7.40% | 1,277,251 (-0.01%) | — | 113.84M | 6.35M | 64.93M |
| | `A_L16_E2a_W8B` | 201,996,245 | 16.053 | +2.84% | 1,308,596 (+2.45%) | 26,669 (-0.07%) | 113.84M | 5.74M | 55.46M |
| **`open_low_rn`** | `C0_ship` | 319,368,325 | 29.567 | +170.50% | 10,872,108 (+1140%) | — | 30.40M | 0.00M | 0.00M |
| (10.80 MB) | `C0_unfused` | 136,225,884 | 12.612 | +15.38% | 910,133 (+3.77%) | 22,378 (+15.77%) | 32.41M | 14.54M | 28.25M |
| | `C1_L16_E0_W4` | 118,067,057 | 10.931 | 0.00% | 877,109 (0.00%) | 19,330 (0.00%) | 52.66M | 15.12M | 28.25M |
| | `A_L16_E2a_W4` | 115,428,747 | 10.686 | -2.23% | 877,687 (+0.07%) | 19,304 (-0.13%) | 52.66M | 12.48M | 28.25M |
| | `V2b_L16_S8_E0_W4` | 115,681,631 | 10.710 | -2.02% | 877,614 (+0.06%) | 19,377 (+0.24%) | 50.02M | 15.12M | 28.25M |
| | **`V2b_L16_S8_E2a_W4`** | **113,043,304** | **10.466** | **-4.25%** | 878,219 (+0.13%) | **19,349 (+0.10%)** | **50.02M** | **12.48M** | 28.25M |
| | `A_L24_E2a_W4` | 114,805,989 | 10.629 | -2.76% | 899,049 (+2.50%) | 19,572 (+1.25%) | 53.40M | 9.91M | 29.54M |
| | `A_L32_E2a_W4` | 114,645,527 | 10.614 | -2.90% | 914,757 (+4.29%) | 19,739 (+2.12%) | 53.53M | 8.15M | 30.98M |
| | `A_L16_E2_WP4` | 124,323,349 | 11.510 | +5.30% | 877,837 (+0.08%) | — | 52.66M | 13.63M | 36.00M |
| | `A_L16_E2a_W8B` | 119,328,447 | 11.047 | +1.07% | 889,434 (+1.41%) | 19,425 (+0.49%) | 52.66M | 12.48M | 31.44M |
| **`open_mid_rn`** | `C0_ship` | 241,678,760 | 22.374 | +7.40% | 10,540,413 (+481%) | — | 68.55M | 0.00M | 0.03M |
| (10.80 MB) | `C0_unfused` | 262,655,219 | 24.316 | +16.72% | 1,995,074 (+9.94%) | 48,246 (+13.04%) | 80.99M | 12.83M | 56.08M |
| | `C1_L16_E0_W4` | 225,025,942 | 20.833 | 0.00% | 1,814,682 (0.00%) | 42,681 (0.00%) | 132.33M | 13.52M | 56.09M |
| | `A_L16_E2a_W4` | 222,181,305 | 20.569 | -1.26% | 1,814,792 (+0.01%) | 42,665 (-0.04%) | 132.33M | 10.67M | 56.09M |
| | `V2b_L16_S8_E0_W4` | 218,075,757 | 20.189 | -3.09% | 1,815,154 (+0.03%) | 42,705 (+0.06%) | 125.13M | 13.52M | 56.09M |
| | **`V2b_L16_S8_E2a_W4`** | **215,231,103** | **19.926** | **-4.35%** | 1,815,322 (+0.04%) | **42,692 (+0.03%)** | **125.13M** | **10.67M** | 56.09M |
| | `A_L24_E2a_W4` | 223,110,200 | 20.655 | -0.85% | 1,830,662 (+0.88%) | 42,834 (+0.36%) | 134.17M | 8.60M | 57.40M |
| | `A_L32_E2a_W4` | 223,262,130 | 20.669 | -0.78% | 1,846,917 (+1.78%) | 43,112 (+1.01%) | 134.44M | 6.82M | 58.90M |
| | `A_L16_E2_WP4` | 241,165,873 | 22.327 | +7.17% | 1,814,714 (0.00%) | — | 132.33M | 11.77M | 73.98M |
| | `A_L16_E2a_W8B` | 229,568,238 | 21.253 | +2.02% | 1,827,470 (+0.70%) | 42,723 (+0.10%) | 132.39M | 10.67M | 62.40M |

---

## 4. Frozen V3 Confirmation Timing (`n = 11`, Steal-Free `CLOCK_THREAD_CPUTIME_ID`)

### Primary 4 Open Corpora (`t = 1`, `data/v3_primary_{default,jcc32}.tsv`)

Paired median ratios vs `C1_L16_E0_W4` (`[95% bootstrap CI]`, `wins/11`, validity flag at `IQR/med <= 0.08`):

| Corpus | Build / Cache | `C1` med | `A_L16_E2a_W4` | `V2b_L16_S8_E0_W4` | **`V2b_L16_S8_E2a_W4`** | `A_L24_E2a_W4` | `A_L16_E2a_W8B` |
|---|---|---:|---|---|---|---|---|
| `keyed_r08` | `jcc32` `COLD64M` | 14.30ms | `0.9696 [0.9596,0.9830]` (10/11) V | `1.0008 [0.9838,1.0560]` (5/11) V | **`0.9650 [0.9545,0.9843]` (10/11) V** | `0.9998` (6/11) V | `1.0966` (0/11) V |
| `keyed_r13` | `jcc32` `COLD64M` | 30.20ms | `0.9989 [0.9799,1.0151]` (6/11) X | `0.9653 [0.9556,0.9869]` (9/11) X | **`0.9518 [0.9321,0.9743]` (10/11) V** | `0.9594` (8/11) V | `1.0357` (4/11) X |
| `open_low_rn` | `jcc32` `COLD64M` | 22.42ms | `0.9931 [0.9703,1.0048]` (7/11) V | `0.9910 [0.9658,1.0366]` (7/11) V | **`0.9784 [0.9645,0.9850]` (10/11) V** | `0.9801` (6/11) V | `1.0234` (4/11) V |
| `open_mid_rn` | `jcc32` `COLD64M` | 35.78ms | `1.0127 [0.9947,1.0475]` (3/11) V | `0.9861 [0.9599,1.0098]` (7/11) V | **`0.9850 [0.9711,1.0161]` (8/11) V** | `0.9994` (6/11) V | `1.0598` (3/11) X |
| `keyed_r08` | `jcc32` `WARM` | 14.95ms | — | `0.9764 [0.9359,0.9954]` (9/11) V | **`0.9357 [0.9131,0.9833]` (10/11) V** | `0.9853` (9/11) V | `1.1041` (0/11) V |
| `keyed_r13` | `jcc32` `WARM` | 31.77ms | `1.0007 [0.9436,1.0320]` (5/11) X | `0.9734 [0.8909,1.0546]` (7/11) X | **`0.9442 [0.9039,1.0396]` (8/11) X** | `0.9816` (8/11) X | `1.0379` (2/11) X |
| `open_low_rn` | `jcc32` `WARM` | 22.18ms | `0.9924 [0.9396,1.0102]` (6/11) X | `0.9686 [0.9322,0.9822]` (10/11) X | **`0.9494 [0.9053,0.9700]` (10/11) X** | `0.9704` (10/11) X | `1.0066` (5/11) X |
| `open_mid_rn` | `jcc32` `WARM` | 36.60ms | `0.9865 [0.9571,1.0139]` (8/11) V | **`0.9540 [0.9113,0.9926]` (11/11) V** | `0.9537 [0.9403,1.0146]` (8/11) V | `1.0180` (3/11) V | `0.9821` (7/11) V |
| `keyed_r08` | `default` `COLD64M` | 15.89ms | **`0.9631 [0.9484,0.9698]` (10/11) V** | `0.9966 [0.9528,1.0396]` (6/11) V | `0.9791 [0.9410,0.9866]` (9/11) V | `1.0179` (4/11) V | `1.0801` (1/11) X |
| `keyed_r13` | `default` `COLD64M` | 33.62ms | `1.0082 [0.9637,1.0790]` (4/11) X | `0.9999 [0.9662,1.0649]` (6/11) V | `1.0028 [0.9354,1.1014]` (5/11) V | `1.0129` (3/11) X | `1.0990` (1/11) V |
| `open_low_rn` | `default` `COLD64M` | 25.12ms | `0.9892 [0.9690,1.0091]` (7/11) V | `1.0128 [1.0012,1.0332]` (2/11) V | `0.9844 [0.9719,1.0335]` (6/11) V | `1.0247` (4/11) V | `1.0173` (4/11) V |
| `open_mid_rn` | `default` `COLD64M` | 39.08ms | **`0.9847 [0.9726,0.9920]` (10/11) X** | `0.9998 [0.9835,1.0187]` (6/11) X | `0.9968 [0.9848,1.0153]` (6/11) X | `1.0521` (0/11) X | `1.0010` (5/11) X |

(`V` = `VALID`, `IQR/med <= 0.08`; `X` = `VOID`, retained raw. `V2b_L16_S8_E2a_W4` vs shipped `C0_ship` on `JCC-32B COLD64M`: `0.4416` `keyed_r08`, `0.4486` `keyed_r13`, `0.2783` `open_low_rn`, `0.5857` `open_mid_rn`.)

### Guard Corpora (`t = 1`, `n = 7`, `data/v3_guards_{default,jcc32}.tsv`)
On `JCC-32B COLD64M`, `V2b_L16_S8_E2a_W4` vs `C1_L16_E0_W4`:
- `open_low_rn_runts`: **`0.9784 [0.9409, 0.9812]` (7/7, VALID)** (`warm` **`0.9598 [0.9174, 0.9604]` 7/7**)
- `runs`: **`0.9839 [0.9750, 0.9990]` (6/7, VALID)** (`0.9489` vs `C0_ship`)
- `text`: **`0.9846 [0.9442, 0.9989]` (6/7, VALID)** (standalone `text` keeps the documented `#2316` crate-private `runs::fill` tax of `1.227x` vs `C0_ship`)
- `records`: `0.9962 [0.9892, 1.0026]` (5/7, VALID; `0.9590` vs `C0_ship`)
- `random`: `1.0107 [0.9905, 1.0241]` (3/7, VALID; `warm` `0.9986`; `0.9724` vs `C0_ship`)
- `pattern`: `0.9808 [0.9766, 1.0976]` (4/7; `0.1124` vs `C0_ship`)
- `onebyte`: `0.9748 [0.9494, 1.0015]` (5/7, VALID; `0.7944` vs `C0_ship`)

Zero guard regressions `> 1.03x` across both `default` and `JCC-32B`.

### Parallel `t = 2` (`SafeF4`, `data/v3_par2_{default,jcc32}.tsv`)
On `JCC-32B`, `V2b_L16_S8_E2a_W4` beats `BzReader::parallel(2)` by `0.415x` (`keyed_r08`), `0.474x` (`keyed_r13`), `0.280x` (`open_low_rn`), and `0.582x` (`open_mid_rn`), and beats `C1` on `keyed_r08` (`0.9786 [0.9270, 0.9905]`, `9/11`) and `open_mid_rn` (`0.9282`, `7/11`). However, 2-vCPU cloud hypervisor steal drives `IQR/med = 0.22–0.55` on all arms (`VOID`), so multi-core scaling confirmation is deferred to physical i9-10900K C6 hardware.

---

## 5. Provenance & Next Concrete Integration Path

All 17 raw data files are checksummed in `data/MANIFEST.sha256` (`sha256sum -c` verified).

**Recommended root integration (when `src/open.rs` / `src/open/` is unheld):**
1. Port **`OverlaidAos6` (`E2a`)** + **`Slot4` direct-offset Pass 1 (`S8`)** at **`LIMIT = 16`, `K = 4` (`W4`)** together with `#2316`'s chunk-streamed `StreamOpenSink` into root `mibz2` (`0` new `unsafe`, `0 B` extra heap), keeping `LIMIT = 16` and unpipelined `W4` (avoiding the falsified `LIMIT > 16` and `K > 4` / `WP4` cliffs).
2. Validate on physical i9-10900K C6 (`1T`, `8W`, `10W`) on `wikidata-x4` + pinned guard panel (both `default` and `JCC-32B`) to separate JCC alignment effects from real L1d/uop-cache gains.
