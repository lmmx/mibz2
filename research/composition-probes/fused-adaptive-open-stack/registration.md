# Pre-Data Frozen Registration: `decoder-composition--fused-adaptive-open-stack`

- **Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Investigation ID:** `decoder-composition--fused-adaptive-open-stack`
- **Session:** `b84305c688f2`
- **Pinned Base (`origin/master`):** `6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Mechanisms:** `adaptive-2lane-chunk-huff`, `direct-avx2-mtf-slot4-outq`, `overlaid-decoupled-batch-open`
- **Draws on (provenance only):**
  - `research/composition-probes/wide-overlaid-pipelined-open/REPORT.md@6a73ae9697d801135c444e661de3f4f6cc1530ec`
  - `research/composition-probes/parallel-fused-open-pipeline/INVESTIGATION.md@6a73ae9697d801135c444e661de3f4f6cc1530ec`
  - `docs/notebook/2026-12-02-scanner-u16-two-lane/README.md@6a73ae9697d801135c444e661de3f4f6cc1530ec`
  - `research/fused-scan-mtf/src/fused_mtf.rs@6a73ae9697d801135c444e661de3f4f6cc1530ec`
- **Scope & Safety Boundary:** Standalone probe crate under `research/composition-probes/fused-adaptive-open-stack/`. Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`. All Open/Walk/Endpoint/OutQ/Pipeline modules carry `#![forbid(unsafe_code)]`; SIMD/BMI2 kernel modules (`direct_mtf.rs`, `huff_2l.rs`) carry `#![deny(unsafe_op_in_unsafe_fn)]`, explicit `// SAFETY:` invariants, `objdump` `0 vzeroupper` verification on BMI2 hot loops, and 100% differential parity against safe scalar fallbacks.

---

## 1. Question & Mechanistic Hypotheses

The state-of-the-art chunk-streamed OpenCells challenger (`wide-overlaid-pipelined-open`'s `V2b_L16_S8_E2a_W4`: `fused_huff` 1-lane + `V2MaximalSink` + `Slot4 OutQ16` + `OverlaidAos6` + coupled `W4`) reaches `6.67–19.93 Ir/B` (`-17%..-20%` vs unfused `OpenCells`), yet leaves three major cross-stage costs untapped:

1. **M1 (`adaptive-2lane-chunk-huff`) — Per-block adaptive two-lane `u32` BMI2 Huffman streaming into paired 4 KiB L1d `u8` chunks:**
   - `scanner-two-lane-interleave` showed interleaved two-lane `u32` Huffman (`C2L_u32_hlp`) cuts scan CPU by `-8.4%..-11.4%` (`0.886x` JCC-32B on `u8` SymBuf) on Wikidata (`mean 3.73` used tables/block = `29.8 KiB < 32 KiB L1d`) and `-22%` on `random`, while stalling on `text` (`6.00` used tables = `48 KiB > 32 KiB L1d`).
   - **Hypothesis:** Gating interleaved two-lane `u32` decoding to block pairs whose combined active table footprint fits 32 KiB L1d (`used_tables_a + used_tables_b <= T_max`, screening `T_max ∈ {6, 8}`, falling back to 1-lane on dense 6-table `text` blocks and odd tails) AND streaming paired 4 KiB L1d `u8` chunks directly into `ChunkSink` (zero `Vec<u16>`/`Vec<u8>` whole-block buffer) captures the 2-lane latency-hiding gain on Open/uniform blocks with zero `text` L1d regression.
2. **M2 (`direct-avx2-mtf-slot4-outq`) — Direct AVX2-MTF → `Slot4` `OutQ16` fusion (zero `maximal: Vec<u32>` intermediate):**
   - Previous MTF→Open fusion attempts (`open-lf-seq-wire` `A4`, `decoupled-open-pipeline` `p5_fused`) failed only because they replaced AVX2 MTF with scalar `u128` MTF (`6.6x` slower). Meanwhile `V2b` still materializes `v2.maximal: Vec<u32>` inside `V2MaximalSink` and re-reads it in `StreamOpenSink::push_batch` (`~44–58%` of total `Ir` sits in `Scan+MTF+P1`).
   - **Hypothesis:** Fusing `Slot4` direct-offset `OutQ16` emission (1 KiB `[u32; 256]` cursor, lazy `thin[a]`, exact-span hoisted `NO_MARK`/`NO_EPOCH`) directly inside the AVX2 `STEPS[32]` 4 KiB chunk MTF loop eliminates `v2.maximal` write/read + `u32` pack/unpack + per-thin-run `counts[c]` RMW on streamed Open blocks while preserving 1-chunk early bailout for `text`/`Column`.
3. **M3 (`overlaid-decoupled-batch-open`) — Zero-extra-heap `OverlaidAos6` + `#![forbid(unsafe_code)]` Decoupled `K`-lane pure-chase / `u16`-fastbatch-spell walk (`<= 80 KiB` arena) across `LIMIT ∈ {16, 24, 32}`:**
   - Coupled `W4` hit x86-64 16-GPR saturation (`WP4`/`W6`/`W8`/`W8B` all lost) and regressed at `LIMIT > 16`. Decoupling pure `K`-lane pointer chasing (`K ∈ {8, 12}`, zero `memcpy`, pure LFB MLP) into a compact L1d-hot `codes[K][B]` buffer (`u16` when `words < 65536` with per-batch `has_long` flag unlocking a branchless zero-`memcpy` short-word spelling loop, vs `u32` baseline) from single-lane slab spelling keeps total walk arena `<= 80 KiB/worker` and endpoint scratch `0 B` (`OverlaidAos6`).
   - **Hypothesis:** Composing `OverlaidAos6` (`0 B` extra heap) with decoupled `K = 8..12` `u16`-fastbatch walk cuts Walk wall substantially via MLP, and may shift the joint `LIMIT ∈ {16, 24, 32}` optimum upward relative to coupled `W4`.

---

## 2. Controls & Factorial Arms (All End-to-End `.bz2` → Verified CRC32 Output)

### Controls
- **`C0_ship`:** Production `mibz2::decode` (`t = 1`) and `BzReader::parallel(t)` (`t = 2`).
- **`C0_unfused`:** Shipped `Scanner` + `runs::front` + `OpenCells` (`OutQ16` + `Narrow` + `W4`) + `RLE1+CRC`.
- **`C1_v2b` (Primary SOTA Control):** `wide-overlaid-pipelined-open`'s `V2b_L16_S8_E2a_W4` (`fused_huff` 1-lane + `V2MaximalSink` + `Slot4 OutQ16` + `OverlaidAos6` + coupled `W4` + `RLE1+CRC`).

### Ablation & Composed Arms
- **`M1_H2L_T8` / `M1_H2L_T6`:** Adaptive 2-lane `u32` chunk Huffman (`T_max = 8` or `6`, plus `!multi` uniform pairing) + `C1_v2b` worker.
- **`M2_DMTF`:** 1-lane `fused_huff` + Direct AVX2-MTF→`Slot4` `OutQ16` + `OverlaidAos6` + `W4`.
- **`M3_DW` sweep (`K ∈ {8, 12}`, `B ∈ {64, 128}`, `u16_fb` vs `u32`, `LIMIT ∈ {16, 24, 32}`):** `C1_v2b` front-end + `OverlaidAos6` + decoupled `K`-lane chase / fastbatch spell (`<= 80 KiB` arena).
- **`S_DMTF_DW`:** 1-lane `fused_huff` + `M2_DMTF` + `OverlaidAos6` + best `M3_DW` (and best `LIMIT`).
- **`S_FULL`:** `M1_H2L` + `M2_DMTF` + `OverlaidAos6` + best `M3_DW` (both `t = 1` and `t = 2` parallel via `SafeF4`).

---

## 3. Corpora & Exactness Contract (Rule 0 — Mandatory)

- **Primary Open Corpora (4, deterministic `bzip2 -9`):** `keyed_r08` (~12.6 MB), `keyed_r13` (~12.6 MB), `open_low_rn` (~10.8 MB), `open_mid_rn` (~10.8 MB).
- **Guard Corpora (7):** `open_low_rn_runts`, `text`, `runs`, `records`, `random`, `pattern`, `onebyte`.
- **Rule 0 Gate:**
  1. `0` byte or CRC32 mismatches vs `mibz2::decode` across all 11 corpora × all arms.
  2. Unit & adversarial suite: exhaustive finite BWT columns (`n = 1..=8` binary), multi-slab `LONG` (`> 4096 B`) words, `alpha == 258`, `multistream_4x`, `false_magic_8x`, chimeric fallback blocks, `13/13` malformed `ErrorKind` parity vs `mibz2::decode`, and safe-scalar vs SIMD differential checks for `huff_2l` and `direct_mtf`.
  3. `cargo clippy --release --all-targets -- -D warnings` clean; `objdump -dC` confirms `0 vzeroupper` in BMI2 Huffman hot loops.
  4. Peak memory ledger: `endpoint_kib == 0.0`, `lanes_kib <= 80.0 KiB/worker`; total peak scratch reported explicitly for every arm (`M2_DMTF` and `M3_DW` `<= 1.00x C1_v2b`; `M1_H2L` second-lane table scratch bounded and reported explicitly).

---

## 4. Frozen Decision Rules (Rules 1–3)

- **Rule 1 (Deterministic Callgrind `Ir/B` & `2 MiB` L3 `DLmr`):**
  - Valgrind Callgrind (`--cache-sim=yes`, `I1=32768,8,64`, `D1=32768,8,64`, `LL=262144,4,64` for L2 and `LL=2097152,16,64` for 8W-slice L3) across all 4 primary corpora, reporting exact per-stage `Ir` (`Scan`, `MTF+P1`, `Induced`, `Wire`, `Walk`, `RLE1+CRC`).
  - L3 bar: `2 MiB` L3 `DLmr <= 1.05x C1_v2b` on all 4 primary corpora.
- **Rule 2 (Paid 1T Steal-Free CPU Confirmation):**
  - `n = 11` interleaved rotated rounds, pinned CPU 0, `CLOCK_THREAD_CPUTIME_ID`, on BOTH `default` (`-C opt-level=3 -C codegen-units=1 -C target-cpu=native`) and `JCC-32B` (`+ -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`), in BOTH `WARM` and `COLD64M` (64 MiB L3 thrash).
  - Validity gate: `IQR/med <= 0.08` (all raw rows retained regardless).
  - **FULL-STACK PASS:** Full composed candidate achieves median ratio `<= 0.94x C1_v2b` (`CI_hi < 1.00`) on `>= 3/4` primary Open corpora in BOTH `default` and `JCC-32B` `COLD64M` (and `<= 0.80x C0_unfused`) while clearing Rules 0, 1, and 3.
  - **PARTIAL PASS / COMPONENT WIN:** Any subset of M1/M2/M3 clears `CI_hi < 0.98` on `>= 3/4` primary corpora in `COLD64M` at `<= 1.00x` extra worker heap while any failing component is mechanistically diagnosed (Callgrind + `objdump`) and recorded honestly as a scoped obstruction.
- **Rule 3 (Guards & `t = 2` Parallel):**
  - All 7 guard corpora (`n = 7` interleaved) `<= 1.03x C1_v2b` in both `default` and `JCC-32B`.
  - `t = 2` parallel wall via `SafeF4` measured vs `BzReader::parallel(2)` and `C1_v2b` (`IQR/med` reported honestly; cloud-VM hypervisor steal at `t = 2` is expected and marked `VOID` if `> 0.08`).

---

## 5. Finite Effort & Iteration Budget

- Hard completion deadline: `<= 85` wall minutes from lease start (all runs, docs, PR/integration/handoff, and clean departure finished before `2026-12-02T21:15Z`).
- At most 3 implementation cycles (`V1` factorial screen -> Callgrind/`objdump` diagnosis -> `V2` targeted rescue -> frozen confirmation).
- Every raw data file and binary hash recorded in `data/MANIFEST.sha256`.
