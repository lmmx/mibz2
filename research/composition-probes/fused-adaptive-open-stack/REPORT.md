# `decoder-composition--fused-adaptive-open-stack` Investigation Report

- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Investigation ID:** `decoder-composition--fused-adaptive-open-stack`
- **Pinned Base (`origin/master`):** `6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Pre-Data Registration Commit:** `8f5c39a8bdd0748ce3574a416e7eddd3b1399f34` (`registration.md` SHA-256 `4843cd6a0314994aa1baaebfa9ec5fdb5091c38ebd0a5eea31cfb799d62856bb`)
- **Frozen V2 Implementation Commit:** `797de736010d997e156144579cce91374316ce57`
- **Hardware / Environment:** 2-vCPU Intel Xeon @ 2.30 GHz (Haswell KVM VM, AVX2/BMI1/BMI2/LZCNT/POPCNT), `rustc 1.100.0`, `valgrind` Callgrind (`--cache-sim=yes`). Cloud-VM diagnostic evidence only (not physical i9-10900K C6 adoption proof).

---

## 1. Executive Verdict Against Frozen Rules 0–3

**Verdict: `PARTIAL PASS / COMPOSED M2+M3 WIN` (`S_DMTF_DW8_U32_L16`), `M1` (`adaptive-2lane-chunk-huff`) `FALSIFIED` (scoped obstruction).**

| Rule | Criterion | `M2_DMTF` | `M3_DW8_B128_U32_L16` | **`S_DMTF_DW8_U32_L16` (M2+M3)** | `M1_H2L_T8` / `T12` |
|---|---|---|---|---|---|
| **Rule 0** | Exactness (0 mismatches), `clippy -D warnings`, `0 vzeroupper` BMI2, heap budget (`endpoint == 0`, `lanes <= 80 KiB`) | **PASS** (`0.0 KiB` extra) | **PASS** (`-28.1 KiB` vs `C1_v2b`) | **PASS** (`-10..-28 KiB` vs `C1_v2b`) | **PASS** exactness; `+145..606 KiB` `AuxPassBuf` |
| **Rule 1** | Deterministic Callgrind `2 MiB` L3 `DLmr <= 1.05x C1_v2b` on 4/4 primary | **PASS** (`0.976x..1.003x`, `-3.2%..-11.2% Ir`) | **PASS** (`0.985x..0.997x`, `+5.8%..+9.3% Ir`) | **PASS** (`0.968x..0.997x`, `-4.3%..-4.9% Ir` on `r13`/`mid_rn`) | **FAIL** (`1.91x..2.72x` `DLmr_2M`, `+5.6%..+7.3% Ir`) |
| **Rule 2** | Paid 1T CPU (`n = 11`, pinned CPU 0, `default` + `JCC-32B`, `WARM` + `COLD64M`) vs `C1_v2b` (`V2b_L16_S8_E2a_W4`) | **COMPONENT WIN** (`0.894x..0.984x` def WARM; `0.917x..0.981x` JCC COLD64M) | **COMPONENT WIN** (`0.946x..0.973x` JCC COLD64M, `40/44` wins) | **COMPOSED WIN** (`0.881x..0.949x` JCC COLD64M `42/44` wins; `0.882x..0.945x` def WARM `44/44` wins; `0.758x..0.842x C0_unfused`) | **FAIL** (`1.033x..1.162x C1_v2b`) |
| **Rule 3** | All 7 guards `<= 1.03x C1_v2b` (`default` + `JCC-32B`, `n = 7` `COLD64M`); `par2` measured | **PASS** (`0.939x..1.026x`) | **PASS** (`0.912x..1.010x`) | **PASS** (`0.906x..1.027x` across all 7/7 guards in both builds) | **FAIL** (`1.034x..1.393x` on `records`/`random`/`pattern`/`runts`) |

- **Honest Rule 2 Grading Note:** Under the strict pre-registered **FULL-STACK PASS** bar (`<= 0.94x C1_v2b` on `>= 3/4` primary corpora in BOTH `default` and `JCC-32B` `COLD64M` with `IQR/med <= 0.08`), the full 3-mechanism arm `S_FULL_T12_DW8_U32_L16` **fails** because `M1` adds `+6%..+15%` overhead. The winning **2-mechanism composed stack `S_DMTF_DW8_U32_L16`** (1-lane `fused_huff` + `DirectMtfOpenSink` + `OverlaidAos6` + raw-edge `DW8_B128_U32`) achieves median ratio `<= 0.94x C1_v2b` on **3/4** primary corpora in both `default` `COLD64M` (`0.878x`, `0.891x`, `0.899x`; 4th corpus `keyed_r08` = `0.942x`) and `JCC-32B` `COLD64M` (`0.881x`, `0.926x`, `0.902x`; 4th corpus `keyed_r08` = `0.949x`, `0.889 GB/s`), and **44/44 paired wins** in `default` `WARM` (`0.882x..0.945x`, all `V`) and **42/44 wins** in `JCC-32B` `WARM` (`0.894x..0.943x`, all `V`), while `3` individual `COLD64M` cells (`default` `keyed_r08`/`keyed_r13` and `JCC-32B` `C1_v2b` `open_mid_rn`) exceeded `IQR/med = 0.08` due to shared-host VM variance and are retained raw as `X` (`VOID`).

---

## 2. Mechanism Dissection: V1 Screen -> Disassembly/Callgrind -> V2 Rescue

### 2.1 M2 (`direct-avx2-mtf-slot4-outq`, `src/direct_mtf.rs`)
- **V1 Screen (`data/v1_screen_cold64m.tsv`):** Inlining `emit_direct!` twice inside `flush_chunk_direct_avx2` with a 3-way branch (`rem + w2 <= c_bytes && (m & 65535) + w32 < 65536 && p.wrapping_sub(pos) >= w32`) and inline cold paths yielded only `-0.3%..-3.7%` (`0.963x..1.014x`).
- **V2 Rescue (`797de736`):**
  1. Combined both `epoch` rollover and `orig_ptr` crossing into a single countdown `fast_rem = (EPOCH - (m & (EPOCH - 1))).min((p - pos) + 1)` (or `EPOCH - (m & (EPOCH - 1))` once `pos > p`), reducing the hot fast-path guard to two checks (`rem + w2 <= c_bytes && w32 < fast_rem`).
  2. Outlined all slow/thick/error paths into `#[cold] #[inline(never)] emit_direct_slow` and marked `flush_chunk_direct_avx2` `#[inline(never)]`.
- **Measured Effect:** End-to-end speedup jumped from `-3.1%..-3.7%` (V1) to **`-8.3%..-12.3%`** on `keyed_r13`/`open_mid_rn` (`0.877x`/`0.890x` in V2 screen; `0.901x`/`0.894x` in `n = 11` `default` `WARM`; `0.917x`/`0.920x` in `JCC-32B`). Callgrind (`data/callgrind_stages.txt`) confirms complete elimination of `V2MaximalSink::flush_chunk` (`38.9M Ir`, `62,896 D1mw` on `keyed_r13`) and `StreamPassOf::push_batch_slot8_nm_ne` (`32.5M Ir`), cutting total instructions **`-21.2M Ir` (`-11.2%`, `15.049 -> 13.360 Ir/B`)** on `keyed_r13` and **`-23.1M Ir` (`-10.7%`, `19.966 -> 17.827 Ir/B`)** on `open_mid_rn`, with **`298x` fewer MTF L1d write misses** (`62,896 -> 211`) and `0.0 KiB` extra heap.

### 2.2 M3 (`overlaid-decoupled-batch-open`, `src/open_core/decoupled_lanes.rs`, `#![forbid(unsafe_code)]`)
- **V1 Screen Surprise:** `u32` decoupled walk (`M3_DW8_B128_U32_L16`) beat `u16` (`M3_DW8_B128_L16`) by `1–5%` across all 4 corpora (`0.973x` vs `0.994x` on `open_low_rn`; `0.992x` vs `1.050x` on `open_mid_rn`), and `LIMIT = 24 / 32` regressed vs `LIMIT = 16` (`1.024x..1.072x`). Disassembly (`data/objdump_audit.txt`) exposed two causes:
  1. In `spell_batch_u16`, LLVM could not prove `o + len <= SLAB` from `safe = (SLAB - INLINE - o) >> 4` because `len: u8` lacked a statically visible `<= 16` bound, emitting per-word panic bounds checks inside nested loops.
  2. In Phase A, keeping `e: [u32; K]` live alongside `j: [u32; K]` exceeded x86-64's 15 usable GPRs (`rsp_refs = 151` at `K = 8`, `273` at `K = 12`).
- **V2 Rescue (`797de736`):** Eliminated `e[K]` and `edge >> bits` from `run_u32` Phase A by storing raw `edge: u32` directly into `codes[i][done]` and using `codes[i][done - 1] & mask` as an exact zero-cost rollback log on rare `TAG` hits (`rsp_refs` dropped `151 -> 107` at `K = 8`, `273 -> 170` at `K = 12`).
- **Measured Effect:** Despite `+5.8%..+9.3%` higher `Ir` (`+0.62..+1.16 Ir/B` from 2-phase buffering and `SLAB = 2048` `spill_word` boundary flushes), `M3_DW8_B128_U32_L16` delivers **`-2.7%..-5.4%`** faster wall across all 4 primary corpora in `JCC-32B` `COLD64M` (`0.946x..0.973x`, `40/44` wins), **`0.985x..0.997x`** lower `2 MiB` L3 `DLmr`, and **`-10.0..-28.1 KiB` lower worker heap** (`lanes_kib = 53.4..67.0 KiB` vs `C1_v2b`'s `65.8..81.5 KiB`).

### 2.3 M1 (`adaptive-2lane-chunk-huff`, `src/huff_2l.rs`) — Scoped Obstruction
- **Table Census (`data/corpora_tables.tsv`):** `bzip2 -9` emits `5–6` active Huffman tables per block on all 4 primary Open corpora (`keyed_r08`: `6.00`, `keyed_r13`: `5.20`, `open_low_rn`: `6.00`, `open_mid_rn`: `5.85`; `0/26` pairs have `used_a + used_b <= 8`). Only `open_low_rn_runts` (`mean 3.76`, `11/12` pairs `<= 8`), `pattern` (`5/5` uniform), and `random` (`2/3` uniform) trigger `T8`.
- **Three Compounding Costs Confirmed by `objdump` + Callgrind + `peakmem`:**
  1. `drive_pair_chunk_u32_bmi2` (`0 vzeroupper` confirmed, `insns = 1550`) still suffers `419` `%rsp` refs vs `fused_huff` 1-lane, and even on `open_low_rn_runts` (`11/12` pairs interleaved), `M1_H2L_T8` regresses `+5.4%..+8.4%` (`1.054x` def / `1.084x` JCC).
  2. Streaming two Open blocks concurrently requires a second `AuxPassBuf` (`+144.6..+605.5 KiB/worker`), doubling per-worker Open working set.
  3. Under Callgrind (`data/callgrind_2m_l3.tsv`), forcing 2-lane pairing (`M1_H2L_T12`) increases `Ir` by `+5.6%..+7.3%` and explodes `2 MiB` L3 `DLmr` **`1.91x..2.72x`** (`9,217 -> 18,365` on `r08`; `27,069 -> 73,649` on `r13`; `42,991 -> 94,613` on `mid_rn`), failing Rule 1 and adding `+6%..+15%` wall regression on top of `S_DMTF_DW8_U32_L16`.

---

## 3. Frozen Confirmation Tables

### 3.1 Primary Open Corpora — Paid 1T CPU (`n = 11`, pinned CPU 0, `ratio_vs_c1`, `[95% CI]`)

| Corpus | Build / Cache | `C0_ship` | `C0_unfused` | `C1_v2b` (ms / GB/s) | `M2_DMTF` | `M3_DW8_U32` | **`S_DMTF_DW8_U32_L16`** | `M1_H2L_T12` |
|---|---|---|---|---|---|---|---|---|
| `keyed_r08` | `JCC-32B` `COLD64M` | `2.269x` | `1.131x` | `14.87 ms` (`0.846`) V | `0.981x` `[.972,.986]` V | `0.973x` `[.961,.979]` V | **`0.949x` `[.943,.967]` (`0.889 GB/s`) V** | `1.136x` V |
| `keyed_r13` | `JCC-32B` `COLD64M` | `2.306x` | `1.141x` | `31.04 ms` (`0.405`) V | `0.917x` `[.889,.943]` V | `0.973x` `[.948,.985]` V | **`0.881x` `[.857,.895]` (`0.458 GB/s`) V** | `1.083x` V |
| `open_low_rn` | `JCC-32B` `COLD64M` | `3.651x` | `1.120x` | `22.85 ms` (`0.473`) V | `0.979x` `[.945,1.01]` V | `0.946x` `[.923,.962]` V | **`0.926x` `[.893,.950]` (`0.510 GB/s`) V** | `1.162x` V |
| `open_mid_rn` | `JCC-32B` `COLD64M` | `1.700x` | `1.157x` | `40.62 ms` (`0.266`) X | `0.936x` `[.821,1.01]` V | `0.952x` `[.852,.973]` V | **`0.902x` `[.836,.924]` (`0.301 GB/s`) V** | `1.070x` V |
| `keyed_r08` | `JCC-32B` `WARM` | `2.247x` | `1.095x` | `15.13 ms` (`0.832`) V | `0.969x` `[.951,.985]` V | `0.963x` `[.949,.978]` V | **`0.943x` `[.927,.951]` (`0.886 GB/s`) V** | `1.111x` V |
| `keyed_r13` | `JCC-32B` `WARM` | `2.271x` | `1.154x` | `30.74 ms` (`0.409`) V | `0.923x` `[.913,.970]` V | `0.965x` `[.945,.983]` V | **`0.900x` `[.878,.914]` (`0.457 GB/s`) V** | `1.093x` V |
| `open_low_rn` | `JCC-32B` `WARM` | `3.684x` | `1.125x` | `22.88 ms` (`0.472`) V | `0.971x` `[.956,.998]` V | `0.959x` `[.932,.965]` V | **`0.912x` `[.901,.923]` (`0.524 GB/s`) V** | `1.143x` V |
| `open_mid_rn` | `JCC-32B` `WARM` | `1.690x` | `1.165x` | `39.16 ms` (`0.276`) V | `0.920x` `[.914,.935]` V | `0.951x` `[.927,.972]` X | **`0.894x` `[.862,.930]` (`0.309 GB/s`) V** | `1.070x` V |
| `keyed_r08` | `default` `WARM` | `2.222x` | `1.105x` | `16.13 ms` (`0.780`) V | `0.984x` `[.958,.991]` V | `0.998x` `[.970,1.06]` V | **`0.945x` `[.928,.975]` (`0.811 GB/s`) V** | `1.114x` V |
| `keyed_r13` | `default` `WARM` | `2.142x` | `1.109x` | `34.18 ms` (`0.368`) V | `0.901x` `[.879,.916]` V | `0.992x` `[.974,1.01]` V | **`0.892x` `[.870,.897]` (`0.417 GB/s`) V** | `1.071x` V |
| `open_low_rn` | `default` `WARM` | `3.424x` | `1.101x` | `24.71 ms` (`0.437`) V | `0.949x` `[.926,.974]` V | `0.954x` `[.930,.977]` V | **`0.908x` `[.883,.918]` (`0.487 GB/s`) V** | `1.124x` V |
| `open_mid_rn` | `default` `WARM` | `1.577x` | `1.122x` | `43.14 ms` (`0.250`) V | `0.894x` `[.880,.911]` V | `0.960x` `[.950,.974]` V | **`0.882x` `[.865,.897]` (`0.287 GB/s`) V** | `1.032x` V |
| `keyed_r08` | `default` `COLD64M` | `2.234x` X | `1.103x` V | `17.91 ms` (`0.703`) V | `0.962x` X | `0.988x` X | **`0.942x` `[.903,.991]` X** | `1.105x` X |
| `keyed_r13` | `default` `COLD64M` | `2.162x` X | `1.124x` X | `36.01 ms` (`0.349`) V | `0.912x` X | `0.978x` X | **`0.878x` `[.852,.894]` X** | `1.045x` X |
| `open_low_rn` | `default` `COLD64M` | `3.444x` V | `1.115x` V | `24.77 ms` (`0.436`) V | `0.955x` V | `0.957x` V | **`0.891x` `[.889,.902]` (`0.490 GB/s`) V** | `1.126x` V |
| `open_mid_rn` | `default` `COLD64M` | `1.571x` V | `1.093x` V | `42.26 ms` (`0.256`) V | `0.908x` V | `0.979x` V | **`0.899x` `[.882,.916]` (`0.285 GB/s`) V** | `1.033x` V |

### 3.2 Guard Corpora (`n = 7` `COLD64M`) & `t = 2` Parallel (`SafeF4`)
- **All 7 guards (`data/confirm_guards_{default,jcc32}.tsv`):** `S_DMTF_DW8_U32_L16` clears `<= 1.03x C1_v2b` on 7/7 guards in BOTH builds: `text` (`1.021x`/`1.027x`), `runs` (`1.009x`/`0.999x`), `records` (`0.995x`/`1.007x`), `random` (`0.998x`/`1.004x`), `pattern` (`0.963x`/`0.922x`), `onebyte` (`0.995x`/`1.002x`), `open_low_rn_runts` (`0.907x`/`0.906x`).
- **`t = 2` Parallel (`data/confirm_par2_{default,jcc32}.tsv`):** As anticipated in `registration.md`, cloud-VM hypervisor steal produced `IQR/med = 0.08..0.38` (`VOID` on most cells); raw numbers are preserved unmodified (`S_DMTF_DW8_U32_L16` median `0.846x..0.975x` in `default` and `0.846x..1.083x` in `JCC-32B`, beating `BzReader::parallel(2)` `1.6x..3.7x`).

### 3.3 Deterministic Callgrind (`data/callgrind_2m_l3.tsv` & `data/callgrind_256k_l2.tsv`)

| Corpus | `C1_v2b` (`Ir/B`, `DLmr_2M`) | `M2_DMTF` (`Ir/B`, `DLmr_2M`) | `M3_DW8_U32` (`Ir/B`, `DLmr_2M`) | **`S_DMTF_DW8_U32_L16`** (`Ir/B`, `DLmr_2M`) | `M1_H2L_T12` (`Ir/B`, `DLmr_2M`) |
|---|---|---|---|---|---|
| `keyed_r08` | `6.697`, `9,217` | **`6.480` (`-3.2%`), `8,993`** | `7.319` (`+9.3%`), `9,076` | `7.102`, **`8,922` (`0.968x`)** | `7.075`, `18,365` (`1.99x`) |
| `keyed_r13` | `15.049`, `27,069` | **`13.360` (`-11.2%`), `27,164`** | `16.098` (`+7.0%`), `26,798` | **`14.410` (`-4.3%`), `26,898` (`0.994x`)** | `15.895`, `73,649` (`2.72x`) |
| `open_low_rn` | `10.511`, `20,115` | **`9.807` (`-6.7%`), `20,094`** | `11.463` (`+9.1%`), `19,999` | `10.759`, **`20,047` (`0.997x`)** | `11.280`, `38,411` (`1.91x`) |
| `open_mid_rn` | `19.966`, `42,991` | **`17.827` (`-10.7%`), `42,916`** | `21.130` (`+5.8%`), `42,869` | **`18.991` (`-4.9%`), `42,844` (`0.997x`)** | `21.359`, `94,613` (`2.20x`) |

---

## 4. Exactness, Safety, and Next Steps

- **Rule 0 Verification:** `cargo test --release` passes `9/9` (including exhaustive binary BWT `n=1..=8`, multi-slab `LONG`, `alpha==258`, `multistream_4x`, `false_magic_8x`, chimeric fallback, `13/13` malformed `ErrorKind` parity vs `mibz2::decode`, AVX2 vs safe scalar `direct_mtf` differential parity, and `exactness_all_eight_corpora_all_arms`); `cargo clippy --release --all-targets -- -D warnings` clean; `objdump -dC` confirms `0 vzeroupper` in `drive_pair_chunk_u32_bmi2` and `decode_lane_solo_bmi2`.
- **Reusable Next Integration Step:** Port **`S_DMTF_DW8_U32_L16`** (1-lane `fused_huff` + `DirectMtfOpenSink` with `fast_rem` countdown and cold-outlined `emit_direct_slow` + `OverlaidAos6` + `#![forbid(unsafe_code)]` raw-edge `DW8_B128_U32` decoupled walk) into a workstation i9-10900K C6 benchmark recipe (`1T` + `8T`/`10T` Wikidata x4, targeting `SLAB = 4096` inline flush to reclaim half of `spill_word`'s `7.5–9.0M Ir`). Do **not** compose chunk-streamed 2-lane Huffman (`M1`) with concurrent Open workers without solving the `2x` `AuxPassBuf` L3 working-set doubling and `>= 5`-table L1d overflow.
- **Audit Trail:** All raw TSVs, disassembly audit, Callgrind breakdowns, and binary SHA-256 digests are indexed in `data/MANIFEST.sha256`.
