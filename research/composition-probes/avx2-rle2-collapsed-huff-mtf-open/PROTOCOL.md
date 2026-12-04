# Frozen Pre-Data Protocol: `decoder-composition--avx2-rle2-collapsed-huff-mtf-open`

- **Investigation ID:** `decoder-composition--avx2-rle2-collapsed-huff-mtf-open`
- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Mechanisms:** `bmi2-rle2-collapsed-huff-avx2-mtf`, `adaptive-lut-bijective-avx2-mtf-direct-outq`
- **Base `origin/master`:** `cf19d5d62a0558e5f946f142367d1971f27d6026`
- **Frozen date (UTC):** `2026-12-04` (committed before any benchmark or Callgrind data is collected; never relaxed under RULES C1a/C2)
- **Draws on (provenance only):**
  - Physical i9-10900K composition transfer (`#2422`, `docs/journal/2026-12-03-composition-transfer/results.md`, bundle `composition-transfer/run-20261203T010743Z.tar.gz`)
  - `#2391` dense-anchor `CO-L1RC` + overlapping pool (`research/composition-probes/denser-anchor-quadspell-cycle-pool`)
  - `rle2-collapsed-huff-mtf-compose` (`research/composition-probes/rle2-collapsed-huff-mtf-compose`)
  - `rle2-bitmap-huff-scanner` (`research/composition-probes/rle2-bitmap-huff-scanner`)
  - `zero-outq-forward-dense-anchor` (`research/composition-probes/zero-outq-forward-dense-anchor`)
  - `zero-handover-high-concurrency-pipeline` (`research/composition-probes/zero-handover-high-concurrency-pipeline`)

---

## 1. Research Question & Physical Motivation

Physical i9-10900K results in `#2422` established that `#2391`'s zero-handover dense-anchor decoder (`V2_a32_k12_dual2inl` + `CO-L1RC`) transfers to real hardware (`1,058.8 ms` vs `1,288.9 ms` shipped `BzReader` at 1T = `0.821×`; `290.4 ms` vs `311.0 ms` at 4T = `0.931×`) while removing production's `~140 ms` serial Huffman scanner wall (`5.99 GB/s` ceiling vs the `10 GB/s` / `83.9 ms` destination). Subsequent investigations fixed `#2391`'s 8–12T L3-collapse (`#2436`) and `1.55 GB` per-block `OutQ16` `memset(0)` (`zero-outq-forward-dense-anchor`).

With backend `CO-L1RC` spelling and write traffic sharply reduced, the front-end **`scan_p1` (Huffman + MTF + `OutQ16` Pass 1)** now accounts for **`41%–56%` of Open `Ir`** and **`50%–65%` of Non-Open `Ir`** inside `#2391`. Two prior probes exposed both an opportunity and a clean boundary:
1. `rle2-collapsed-huff-mtf-compose` showed that the exact bzip2 maximal-run RLE2 bijection (`(mtf_idx = s - 1, run_len)`, zero `RUNA`/`RUNB` in MTF, zero `Patches`, zero Pass-1 bitmap prescan) cut `text` `Bcm` by `-38.8%` (`1,300k -> 796k`) and `L3_2M DLmw` by `-10.0%`, while `objdump` of `#2391`'s `C1` control exposed **`22` `vzeroupper`s in `V2MaximalSink::flush_chunk_avx2`** and **`3,064 insns / 1,150 %rsp` spills in `decode_runs_bmi2`**. However, `rle2-collapsed-huff-mtf-compose` failed Rules 1–3 strictly because it used safe scalar MTF (`u128` / `[u64; 32]`) and non-BMI2 `10-bit` Huffman.
2. `rle2-bitmap-huff-scanner` independently showed that a zero-prescan bijective AVX2 MTF consumer (`front_avx2_dense`) cuts MTF `D1mr` by `-78.5%` and `DLm` by `-36.1%`, viable only when paired with a fast producer rather than a bitmap-computing scalar Huffman loop.

**Bounded question:** Under matched `#2391` `V2_a32_k12_dual2inl` + `CO-L1RC` backend and matched `C2_defoutq` (`0 B` deferred `OutQ16`) control, does:
- **M1 (`bmi2-rle2-collapsed-huff-avx2-mtf`):** `#[target_feature(enable = "bmi2")]` RLE2-collapsing multi-symbol Huffman (L1d-safe adaptive `B=10` `4 KiB` / `B=11–12` for `<= 2` tables, `!multi` 4-step BMI2 single-symbol fast loop, zero `Patches`, bijective `mtf_idx = s - 1`) composed with **zero-`vzeroupper` AVX2 `k < 32` bijective MTF (`vpshufb` `f0`/`f1` XMM + `#[cold]` `vpalignr` tail)** and direct L1d-batched `OutQ16` Pass 1, **and/or**
- **M2 (`adaptive-lut-bijective-avx2-mtf-direct-outq`):** compact BMI2 `B=10 K=3` branchless 3-symbol Huffman composed with a **zero-`vzeroupper` single-`target_feature(avx2,bmi2)` `V2MaximalSink` (`0` hot `vzeroupper`s)** draining an L1d `[u32; 512]` maximal batch directly into zero-`memset` `OutQ16` (both `0 B` recycled-slot and `+934 KiB` private-hot variants) + zero-replay `ColumnDirect` non-Open routing

cut front-end `scan_p1` `Ir`/`Bcm` and paid 1T/2T CPU/wall on **real pinned `wikidata.bz2`** (`431` blocks, `209.7 MB`), `text`, and Open-regime corpora without regressing any of the 5 guards (`records`, `random`, `runs`, `pattern`, `onebyte`) or inflating per-worker L3/RSS?

---

## 2. Exact Arms & Causal Ablation Ladder

Every research arm shares the exact same `#2391` `V2_a32_k12_dual2inl` + `CO-L1RC` Open backend and `mibz2::bwt::Segmented` Non-Open backend (with `ColumnDirect` upfront bailout for dense non-Open blocks) so every observed difference is attributable strictly to the front-end and `OutQ16` coupling:

| Arm | Front-End (`S + M + OutQ16 Pass 1`) | Extra Worker Heap | Role |
|---|---|---:|---|
| `C0_ship` | Shipped `mibz2::BzReader` | — | Reference only |
| `C1_2391_base` | Verbatim `#2391` (`fused_huff` BMI2 + `V2MaximalSink` AVX2 + `StreamOpenSink` + eager `out.resize`) | `0 B` | Matched physical-i9 control (`#2422`) |
| `C2_defoutq_base` | `C1_2391_base` + deferred Open-only `OutQ16` init (`zero-outq-forward-dense-anchor` `C2`) | `0 B` | Isolates `OutQ16` `memset` fix from front-end |
| `M1_rle2_avx2_vec` | BMI2 RLE2-collapsing multi-symbol Huffman + zero-`vzeroupper` AVX2 `k<32` bijective MTF (`TokenChunk` -> `maximal` -> `C2_defoutq`) | `~0 B` | Isolates M1 Huffman+MTF vs `C2` |
| `M1_rle2_avx2_direct` | `M1_rle2_avx2_vec` + direct L1d `[u32; 512]` batch -> `OutQ16` (zero `maximal` heap on Open) + `V6_priv_hot_outq` / `0 B` mode | `0 B` / `+934 KiB` | Full M1 composition |
| `M2_k3_zvu_direct_0b` | Compact BMI2 `B=10 K=3` Huffman + zero-`vzeroupper` AVX2 `V2MaximalSink` + direct L1d `[u32; 512]` batch -> `V6c` zero-`memset` `OutQ16` | `0 B` | Orthogonal branchless-`K=3` zero-`vzeroupper` control/candidate (`0 B` heap) |
| `M2_k3_zvu_direct_hot` | Same as `M2_k3_zvu_direct_0b` with persistent worker-private zero-memset `outq_buf` (`V6_priv_hot_outq`) | `+934 KiB` (Open only) | Tests L2-hot private `OutQ16` vs `0 B` recycled slot |
| `M3_hybrid_l3pool` | Winning front-end composed with `#2436` L3-bounded zero-handover pool (`ready_bytes_cap = 8 MiB`, inline SWAR scan, LIFO buffers, small-stream bypass, `SegGate`) | L3-bounded (`<= 1.00× C1` parallel RSS) | Parallel `t = 2` diagnostic & `VmHWM(1..12T)` audit |

All paid work is charged end-to-end (header, selectors, Huffman tables, Huffman decode, MTF, `OutQ16`, `A6a`, `A6b`, `A7`, `A9` RLE1+CRC32, ordered delivery, and stream CRC).

---

## 3. Exactness, Safety (B5), Corpora & Measurement Contract

### 3.1 Rule 0 — Exactness & B5 Memory Safety
- `#![deny(unsafe_op_in_unsafe_fn)]` across every Rust source file in this crate.
- Minimal `unsafe` surface: runtime `std::is_x86_feature_detected!("avx2") && std::is_x86_feature_detected!("bmi2")` dispatch to `#[target_feature(enable = "avx2,bmi2")]` kernels, with every `unsafe` block accompanied by an explicit `// SAFETY:` proof and bounded array/slice invariants, paired with a 100% safe portable fallback verified bit-for-bit identical against the AVX2+BMI2 kernel.
- Unit & parity suite (`cargo test --release`):
  - Exact output & CRC parity on empty, 1-byte, `alpha == 258` (literal `256`), cross-chunk RLE2 runs, multi-stream concatenations, planted false block magic, Open + chimeric + RLE1 boundaries;
  - Exact `14/14` malformed-input `ErrorKind` parity (`BadStreamMagic`, `BadBlockLevel`, `BadBlockMagic`, `Randomised`, `BadOrigPtr`, `NoSymbols`, `BadGroups`, `BadSelectors`, `BadSelector`, `BadCodeLength`, `BadHuffmanCode`, `SelectorOverrun`, `RunTooLong`, `Truncated`, `BlockCrc`, `CombinedCrc`) on 1T & 2T;
  - Direct AVX2+BMI2 vs portable safe fallback differential equivalence test;
  - `cargo clippy --release --all-targets -- -D warnings` clean (`0` warnings) and `cargo fmt --check` clean;
  - `0` SHA-256 mismatches across ALL corpora × ALL arms × BOTH builds (`default` & `JCC-32B`).

### 3.2 Pinned Corpora
1. **Primary real corpus:** `wikidata.bz2` (`431` blocks: `233` full Open + `198` `<64 KiB`, compressed `11,854,933 B`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`; decoded `209,700,196 B`, SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`).
2. **Primary guard panel (`examples/ab gen <name> <out> 4`):** `text` (decoded SHA-256 `d28ec6335b295c0d30ce119b3a12d5979c6f14f61e2ee1cdb8fedf399b20d21a`), `records`, `random`, `runs`, `pattern`, `onebyte`.
3. **Deterministic Open-regime panel (`fused-scan-mtf` / `#2392` generator):** `keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn`.

### 3.3 Measurement & Statistical Discipline
- **Host caveat:** 2-vCPU Haswell Xeon VM (`rustc 1.99.1`, Ubuntu 24.04). All VM timings report steal-free CPU (`CLOCK_THREAD_CPUTIME_ID` at 1T pinned to CPU 0; `CLOCK_PROCESS_CPUTIME_ID` at 2T) and elapsed wall (`CLOCK_MONOTONIC`) separately, with paired bootstrap 95% CIs (`2,000` resamples), rotated-and-reversed round order, `IQR / median` noise flag (`<= 0.05` VALID), and both `default` and `JCC-32B` (`-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`) builds in `WARM` and `COLD64M` (`64 MiB` cache-eviction sweep before each decode). **No VM timing is claimed as physical i9-10900K wall proof.**
- **Deterministic dissection:** Valgrind Callgrind simulating i9-10900K `D1 = 32 KiB 8-way`, `L2 = 256 KiB 4-way`, and 8W-slice `L3 = 2 MiB 16-way` with `--branch-sim=yes`, attributing `Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`, and per-stage (`huff`, `mtf`, `outq`, `backend`) counts; `objdump -d` auditing instruction count, `%rsp` spills, and `vzeroupper` count; isolated-process `VmHWM` (`--mode rss`) at `t ∈ {1, 4, 8, 10, 12}`.

---

## 4. Frozen Decision Rules (C1a / C2)

- **Rule 0 (Exactness & B5 Safety):** PASS requires 100% SHA-256 & `ErrorKind` parity across all corpora/arms/builds, AVX2 == portable scalar parity, clippy/fmt clean, explicit B5 `SAFETY:` documentation, and `0` hot-loop `vzeroupper`s in `objdump`.
- **Rule 1 (Deterministic Mechanistic Gain):** PASS requires cutting front-end `scan_p1` `Ir >= 5%` OR total `Ir >= 3%` (or `Bcm >= 10%` at `Ir <= 1.01×`) on Open (`open_mid_rn` / `wikidata`) and `text`, with `L3_2M` `DLmr + DLmw <= 1.02× C2` and worker heap `<= 1.02×` (`0 B` arm) or explicitly accounted (`+934 KiB` Open-only for `priv_hot_outq`).
- **Rule 2 (Paired Dual-Build CPU Win on Real `wikidata.bz2` & Open):** PASS requires beating `C1_2391_base` disjointly (`CI_hi < 0.970`) AND `C2_defoutq_base` disjointly (`CI_hi < 0.990`) on real pinned `wikidata.bz2` 1T `COLD64M` CPU in BOTH `default` and `JCC-32B`, beating `C1_2391_base` on `>= 3/4` Open-regime corpora (`CI_hi < 0.985`), and achieving `t = 2` parallel CPU `<= 0.980× C1` with isolated-process parallel `VmHWM <= 1.00× C1`.
- **Rule 3 (Guard Safety):** PASS requires `0` `VALID` guard cells (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`) with `CI_lo > 1.030` vs `C1_2391_base` in either `default` or `JCC-32B` (`1T COLD64M`), and `text` 1T CPU `<= 0.970× C1_2391_base`.
- **Rule 4 (Finite Budget & Physical Transfer Boundary):** At most 3 implementation iterations (Stage 1 prototype -> Stage 2 Callgrind/`objdump`-guided rescue -> Stage 3 confirmation), `<= 2.5` hours elapsed, `<= 60` min cumulative CPU. Zero edits to root `src/`, `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`. If a candidate passes Rules 0–3, document the exact §2c cooperative physical i9-10900K transfer experiment; if obstructed, record an honest SCOPED OBSTRUCTION with full causal attribution and do not request an i9 run.
