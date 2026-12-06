# Investigation Protocol: `decoder-composition--forward-slot4-text-rescue-compose`

Frozen prospectively on **2026-12-04** before collecting any experimental measurements.

## 1. Motivation and Physical Evidence Anchor

Physical i9-10900K experiment `bench-forward-slot4-transfer` (pin `bfa9fd7b1281`, archive `73510938`, SHA-256 `a2e2cd6c…`, `research/composition-probes/forward-slot4-i9-transfer/READBACK.md`, **valid, 36/36 SHA-256 parity, 324/324 timed rows**) measured `#2380`'s `OpenFwdSotaCells` directly inside the shipped `BzReader::parallel_lazy_as` / `BzReader::parallel_workers_with` pipeline against shipped `OpenCells`:

| Corpus | Req T (Workers) | Base ms | Cand ms | Paired Wall Ratio [95% CI] | RSS % |
|---|---:|---:|---:|---|---:|
| `wikidata` x4 | 1 (1) | 1103.36 | 1005.14 | `0.9080 [0.9000, 0.9161]` (**-9.20%**) | `+0.00%` |
| `wikidata` x4 | 4 (4) | 301.09 | 274.75 | `0.9065 [0.8987, 0.9144]` (**-9.35%**) | `+0.00%` |
| `wikidata` x4 | 8 (8) | 166.79 | 157.70 | `0.9427 [0.9244, 0.9614]` (**-5.73%**, 5.32 GB/s) | `-0.56%` |
| `wikidata` x4 | 12 (8) | 166.42 | 158.14 | `0.9540 [0.9398, 0.9685]` (**-4.60%**) | `+0.33%` |
| `pattern` | 1 (1) / 8 (8) | 21.73 / 13.45 | 3.79 / 4.47 | `0.1775` (**-82.3%**) / `0.3392` (**-66.1%**) | `-0.04%` / `-22.3%` |
| **`text`** | **1 / 4 / 8 / 12** | **42.30 / 20.10 / 20.54 / 20.51** | **45.21 / 20.68 / 21.08 / 20.92** | **`1.0691` / `1.0244` / `1.0133` / `1.0224`** (**VETO**) | `-1.7%..+2.4%` |
| **`runs`** | **1 / 8** | **5.00 / 6.88** | **5.48 / 7.36** | **`1.0775` / `1.0808`** (`> 5%` repair) | `+4.4%` / `-11.1%` |
| **`records`** | **1 / 8** | **77.31 / 35.27** | **77.42 / 35.28** | `0.9985` / `0.9976` | **`+4.54%` / `+8.85%`** |

Code audit of `research/composition-probes/openlf-decoupled-overlaid/src/open_fwd.rs` against shipped `src/open.rs` (`OpenCells`) identifies three concrete adapter defects that explain the physical veto:
1. **Defect A (missing `invert_in_place`):** `OpenFwdSotaCells` did not override `InverseBwt::invert_in_place`, inheriting `false` instead of delegating to `self.fallback.invert_in_place`, forcing column-route blocks (`text`, `records`, `random`) onto out-of-place `invert()` with extra buffer allocation/copying.
2. **Defect B (missing `within_cap` pre-scan + premature `out.resize(n + 16, 0)`):** `OpenFwdSotaCells` skipped shipped `OpenCells`'s scalar `within_cap` pre-scan on `0.15 <= r/n < 0.21` and executed `out.resize(n + 16, 0)` (`memset(0)` up to 900 KiB) plus the entire `pass1_slot4` before checking `m > cap.m || ns > cap.strips` at the end of Pass 1.
3. **Defect C (missing `recs * 64 >= n` floor in `open_cap`):** `OpenFwdSotaCells` admitted `r/n < 1/64` blocks to `Open`, dragging `runs` blocks through `OpenFwdSotaKernel` (`+7.75% / +8.08%`) while incidentally accelerating `pattern` (`-82.3%`).

Furthermore, `OpenFwdSotaKernel` still uses `inline16` + `lens` + `libc::memcpy` on `LONG` (`>= 16 B`) words and calls `out.resize(n + 16, 0)` on every Open block. Two recent zero-unsafe research findings (`#2442` `V3A` inline 32B-chunk `LONG` / `V3B` `PackedWord32`, and `#2440` persistent worker-private `OutQ16` buffer) compose directly into `OpenFwdSotaKernel` inside the shipped `BzReader` pipeline.

## 2. Frozen Questions

1. **Q1 (Mechanism 1 — `forward-slot4-route-parity-rescue`):** Does restoring exact `OpenCells` adapter parity (`invert_in_place`, `within_cap` on `[0.15, 0.21)`, deferred `out.resize`, and `recs * 64 >= n`) completely eliminate the `text`, `runs`, and `records` RSS regressions of `OpenFwdSotaCells` inside the shipped `BzReader` pipeline while retaining 100% of its Open-route speedup? And can a cheap, exact structural guard safely preserve `pattern`'s `-82%` win without hurting `runs`?
2. **Q2 (Mechanism 2 — `forward-slot4-chunklong-packed32-compose`):** Built on top of exact `OpenCells` route parity inside the shipped `BzReader` pipeline (`#![forbid(unsafe_code)]`), how much additional Open-route speedup, instruction/branch-mispredict reduction, and memory/cache impact do:
   - `V1_chunklong` (`0 B` extra word-table heap, inline 32B-chunk `LONG` copy in `spell_batch`),
   - `V2_packed32_chunklong` (`PackedWord32` `[u8; 32]` covering `1..=31 B` + inline 32B-chunk `LONG`),
   - `V3_chunklong_privoutq` (`V1_chunklong` + lazy worker-private persistent `outq_buf`, `0 B` on non-Open corpora),
   - `V4_packed32_privoutq` (`V2_packed32_chunklong` + lazy worker-private persistent `outq_buf`)
   deliver across Open-route corpora, `text`, and all 5 secondary guards?

## 3. Exactness, Safety, and Scope Contracts

- **Zero unsafe:** `#![forbid(unsafe_code)]` across the entire probe crate.
- **No production / queue / catalogue edits:** Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`.
- **Byte-exactness & malformed-input parity:** Every variant must produce identical SHA-256 output to `OpenCells` (`C0_ship`) and `bzip2 -dc` across all pinned `ab gen` corpora (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`), all synthetic Open-route corpora (`open_low_rn`, `open_mid_rn`, `open_dense_rn`, `open_text_mix`, `rle_dense_open`), multi-stream concatenations, non-injective/adversarial BWTs, and `100%` `io::ErrorKind` parity on malformed bzip2 inputs (truncated, corrupt magic, bad CRC, bad `orig_ptr`, bad Huffman/MTF).
- **Full paid costs:** Every timing measurement runs end-to-end through the shipped `BzReader::parallel_workers_with` (1W) and `BzReader::parallel_lazy_as` (2T) pipeline, charging Huffman scan, MTF/RLE2, BWT routing/construction/emission, RLE1, CRC-32, and `Read` delivery, plus exact peak RSS (`VmHWM`) and per-worker `scratch_bytes()`.

## 4. Controlled Variant Ladder

| Arm | Description | Extra heap on non-Open | Extra heap on Open |
|---|---|---:|---:|
| `C0_ship` | Shipped `mibz2::bwt::OpenCells` | `0 B` | `0 B` |
| `C1_fwd_orig` | Exact `#2380` `OpenFwdSotaCells` (baseline from i9 `73510938`) | `0 B` (+no in-place!) | `0 B` |
| `A1_inplace` | `C1_fwd_orig` + `invert_in_place` delegation only | `0 B` | `0 B` |
| `A2_inplace_cap` | `A1_inplace` + `within_cap` on `[0.15, 0.21)` | `0 B` | `0 B` |
| `R1_parity` | Full exact `OpenCells` route parity (`invert_in_place` + `within_cap` + `recs*64 >= n`) | `0 B` | `0 B` |
| `R2_parity_pat` | `R1_parity` + structural low-density `pattern` separator (frozen after Stage 1 census, before Stage 2 bench) | `0 B` | `0 B` |
| `V1_chunklong` | `R1_parity` + `+32 B` `spelling`/`SLAB` pad + inline 32B-chunk `LONG` leaf | `0 B` | `~+288 B` |
| `V2_packed32` | `R1_parity` + `PackedWord32` (`[u8; 32]`, `1..=31 B` inline, no `lens`) + inline 32B-chunk `LONG` | `0 B` | `~+15 B/word` |
| `V3_cl_privoutq` | `V1_chunklong` + lazy persistent worker-private `outq_buf` (avoids `900 KiB` `memset(0)` per Open block) | `0 B` | `~+900 KiB/w` |
| `V4_p32_privoutq` | `V2_packed32` + lazy persistent worker-private `outq_buf` | `0 B` | `~+900 KiB + 15 B/word` |

## 5. Measurement Plan, Decision Rules, and Finite Budget

- **Hardware:** 2-vCPU Xeon Haswell VM (`avx2`, `bmi2`); VM timings are **diagnostic only** and never substitute for physical i9-10900K transfer validation.
- **Stage 1 (Census + Deterministic Callgrind Attribution):**
  - Per-block route census on all 6 pinned `ab gen` corpora (`scale=8` matching physical i9 guard scale where feasible, or `scale=4` documented explicitly with SHA-256) and 5 Open-route corpora (`open_low_rn`, `open_mid_rn`, `open_dense_rn`, `open_text_mix`, `rle_dense_open`).
  - Hardware-independent `valgrind --tool=callgrind --cache-sim=yes --branch-sim=yes --LL=2097152,16,64` on `text`, `runs`, `open_low_rn`, and `open_mid_rn` comparing `C0_ship`, `C1_fwd_orig`, `A1_inplace`, `A2_inplace_cap`, `R1_parity`, `V1_chunklong`, `V2_packed32`, `V3_cl_privoutq`, `V4_p32_privoutq`.
- **Stage 2 (Paired End-to-End CPU/Wall/RSS Confirmation in Both `default` and `JCC-32B` Builds):**
  - Pinned 1W (`taskset -c 0`, `COLD64M` L3-cold and `WARM`) and 2T (`BzReader::parallel_lazy_as`, `COLD64M`), alternating round order, `n = 11` paired rounds per cell, reporting median, paired geometric-mean ratio, Student-t 95% CI, win/loss count, and `VmHWM` peak RSS ratio.
  - Both `default` (`opt-level=3, lto=fat, codegen-units=1`) and `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`) builds to control Haswell JCC-erratum alignment noise.
- **Decision Rules:**
  - **Q1 PASS:** `R1_parity` removes the Callgrind `Ir`/`Dw`/`DLmw` and paired CPU/wall regression of `C1_fwd_orig` vs `C0_ship` on `text` (ratio within `[0.97, 1.01]` or faster, matching `C0_ship` block-for-block on fallback), `runs` (ratio `<= 1.01`), and `records` RSS (`<= 1.005x`), while keeping `>= 95%` of `C1_fwd_orig`'s Open-route speedup over `C0_ship`.
  - **Q2 PROMISING FOR PHYSICAL i9 SCREEN:** Any `V1..V4` arm beats `R1_parity` disjointly (`CI_hi < 0.995` in BOTH `default` and `JCC-32B` on `open_low_rn` and `open_mid_rn`, corroborated by Callgrind `Ir`/`Bcm`/`Bi` reductions) with zero `text` or guard regressions (`CI_lo <= 1.01`) and documented exact RSS/L3 trade-off (`0 B` extra heap arms separated from `+900 KiB/w` `privoutq` arms for physical 8W i9 L3 evaluation).
- **Finite Budget:** At most 90 minutes total wall time, <= 20 Callgrind runs, <= 2 paired benchmark sweeps (`default` + `JCC-32B`), zero workstation spend under this investigation.
