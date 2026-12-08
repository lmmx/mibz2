# Pre-Data Protocol: `decoder-composition--openlf-obstruction-dmtf-v2-compose`

- **Investigation ID:** `decoder-composition--openlf-obstruction-dmtf-v2-compose`
- **Entry Programme:** `decoder-composition` (`frontier/claims/decoder-composition.toml`)
- **Base `origin/master`:** `f1305143b45f7908dfe1228e57b6df4bf294ed36`
- **Provenance drawn on:**
  - Physical i9 transfer results: `docs/journal/2026-12-03-composition-transfer/results.md` (`#2422`, bundle `origin/evidence 1d0747fb`, SHA-256 `44439333...`)
  - `#2391` dense-anchor `InlLong`/`Dual2Inl` kernel: `research/composition-probes/denser-anchor-quadspell-cycle-pool`
  - `#2392` Direct AVX2-MTF + Reverse `OpenLF`: `research/composition-probes/direct-mtf-openlf-reverse-simd`
- **Mechanisms:**
  1. `openlf-wikidata-obstruction-inllong`: Real-Wikidata causal dissection of `#2392`'s physical i9 Reverse `OpenLF` 1T/4T regression (`V1` `+6.5%`, `V4` `+4.3%`) + mechanism-level rescue composing guard-clean `ColumnDirect` delegation, `#2391` V2 `InlLong`/`Dual2Inl` reverse-tape spelling, and Stage-1-informed wiring/gating repairs.
  2. `guard-clean-dmtf-forward-v2-compose`: Zero-new-`unsafe` guard-clean Direct AVX2 MTF into Forward `Slot4` (delegating `ColumnDirect` to `V2MaximalSink` with zero `OutQ16` memset, plus chunk-0 `DirectOpenLf` probe with zero-replay `O(pos)` `reconstruct_ll_prefix` bailout) composed with `#2391`'s V2 dense-anchor `InlLong`/`Dual2Inl` kernel (`A=32, K=12`).
- **Scope & Hardware Caveat:** Executed on a 2-vCPU Haswell Xeon VM (`rustc 1.100.0`, AVX2/BMI2, Valgrind Callgrind `D1=32K / L2=256K / L3=2M`). VM CPU/wall timings and Callgrind cache simulations are diagnostic and screening evidence, **not** physical i9-10900K adoption evidence. Zero edits to root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`. Any surviving candidate preserves an explicit §2c/#2397 physical i9 elapsed-wall transfer continuation (1/4/8/10/12T).

---

## 1. Questions & Motivation from `#2422` Physical i9 Evidence

Cross-reading the `#2422` physical i9-10900K table (`origin/evidence 1d0747fb`) exposes three concrete architectural questions on **real pinned Wikidata** (431 blocks × 4 = 1,724 blocks, 838.8 MB):

1. **Why did `#2392`'s Reverse `OpenLF` (`V1`/`V4`) regress on real Wikidata at 1T/4T (`V1` `1.065x` 1T / `1.086–1.225x` 4–12T; `V4` `1.043x` 1T / `1.042x` 4T) despite tying `C3` on synthetic `open_low_rn`/`open_mid_rn` (`1.008–1.013x`), winning on `keyed_r13` (`0.891x`), `text`, `runs`, `pattern`, and swinging `+7.5pp` to WIN `-3.2%` (`0.968x`) at 12T?**
   - On synthetic VM corpora, `V4` cut `L3_2M DLmr` by `-36%` and eliminated `OutQ16` + `bwt_out`, explaining its 10T–12T physical i9 crossover (`0.990x` at 10T, `0.968x` at 12T). Yet its 1T/4T Wikidata deficit (`+49.6 ms` at 1T) blocked adoption. Furthermore, `V4` used unoptimized `Orig` Phase-B spelling (no `#2391` `InlLong`/`Dual2Inl`).
2. **Why did `#2392`'s `DirectMtfScratch` Forward control (`C3_fwd_dmtf_col1rc`) trail `#2391`'s unfused-MTF `C2_co16_k12` on real Wikidata (`1150.1` vs `1141.1 ms` at 1T; `275.3` vs `272.2 ms` at 8T) and regress on `records` (`1.10–1.11x`), `random` (`1.14–1.16x`), `runs` (`1.10x`), and `pattern` (`1.07–1.26x`)?**
   - Code audit identified four concrete defects: (a) `DirectMtfScratch::flush_chunk_column_avx2` checks `ll_len >= max_len` per literal on `ColumnDirect` blocks (~46% of Wikidata, 100% of `records`/`random`); (b) `FwdDirect` eagerly invokes `FwdStreamPass::new` (memsetting 256–512 KiB of `OutQ16` in `out`) BEFORE `begin_block` knows the route, zeroing `out` on every `ColumnDirect` block; (c) lack of chunk-0 `ProbePrefix` causes full Huffman replays on `runs` and chimeric Wikidata blocks; (d) `pattern` pays full `OutQ16` zeroing on tiny-`m` thick-run blocks.
3. **What is the true paid gain of composing guard-clean Direct AVX2 MTF + `#2391` V2 dense-anchor `InlLong`/`Dual2Inl` (`M1`) vs repaired Reverse `OpenLF` + `InlLong`/`Dual2Inl` (`M2`) on real pinned Wikidata and all 6 guards?**

---

## 2. Exact Inputs & Parity Oracle

- **Real Pinned Wikidata (1×):** `bench/wikidata.json` built from `origin/bench-data` (`windows/wikidata-20261019/w00..w11.bin`), 431 real blocks, 11,854,933 compressed bytes, 209,700,196 decoded bytes, bz2 SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
- **Callgrind Slice (`wikidata_w00`):** First real Wikidata window (`w00`, 37 real blocks, 19,800,013 decoded bytes) for deterministic Valgrind Callgrind (`--cache-sim=yes --branch-sim=yes --D1=32768,8,64 --LL=2097152,16,64` modelling 1/10th Comet Lake 20 MiB L3, plus `--LL=262144,8,64` for L2).
- **Guard Panel (`ab gen <dir> 4`):** Exact pinned `text` (15.88 MB, v0.5.22 failure corpus), `records` (9.60 MB), `random` (8.00 MB), `runs` (10.00 MB), `pattern` (19.60 MB), `onebyte` (20.00 MB).
- **Parity Oracle:** Full decoded output SHA-256 and byte length checked against `mibz2::BzReader` (cross-checked against `libbzip2` / `lbzip2` during corpus build) plus `13/13` malformed-input `ErrorKind` parity unit tests.

---

## 3. Experimental Plan (Two Stages, Bounded Budget)

### Stage 1: Real-Wikidata Causal Dissection (Exploratory, No Tuning Claims)
Instrument `#2391` (`C2_co16`, `C2_v2_inllong`, `C2_v2_dual2inl`) and `#2392` (`C1_v2b`, `C3_orig_dmtf`, `V1_orig_backra`, `V4_orig_openlf`) on the 431 real Wikidata blocks to record:
- Exact route counts (`open_direct`, `open_maxruns`, `col_initial`, `col_chimeric_merge`, `col_replay`),
- Per-block `m/n`, `r/n`, `ns`, thin run-width histogram (`w=1`, `2..=4`, `5..=16`, `wire_cross_rv`), `LONG` word share, `dual_fast%`, `eff_K`, `wide`/fallback block count,
- Stage-by-stage timing breakdown (`scan_mtf`, `endpoint+wire`, `chase`, `spell+rle+crc`, `seg_fallback`),
- Deterministic Callgrind (`L2=256K`, `L3=2M`, `--branch-sim=yes`) on real Wikidata `w00` (37 blocks).

### Stage 2: Repaired Compositions & Frozen Paired Confirmation
Build a `#![forbid(unsafe_code)]` library crate (`research/composition-probes/openlf-obstruction-dmtf-v2-compose`, zero new `unsafe`, `unsafe` limited strictly to `clock_gettime` in `src/main.rs`) comparing:
- **Controls:** `C0_ship`, `C1_v2b`, `C2_co16`, `C2_v2_inllong`, `C2_v2_dual2inl`, `C3_orig_dmtf`, `V4_orig_openlf`.
- **M1 Challengers (Guard-Clean Direct AVX2 MTF → Forward):**
  - `M1a_clean_dmtf_orig` (guard-clean Direct-MTF + Forward `CO-L1RC A=16, K=12, Orig` — pure Direct-MTF ablation vs `C2_co16` & `C3_orig_dmtf`),
  - `M1b_clean_dmtf_inllong` (guard-clean Direct-MTF + `#2391` V2 `A=32, K=12, InlLong`),
  - `M1c_clean_dmtf_dual2inl` (guard-clean Direct-MTF + `#2391` V2 `A=32, K=12, Dual2Inl`).
- **M2 Challengers (Repaired Reverse `OpenLF` + V2 Spelling):**
  - `M2a_openlf_clean_inllong` (guard-clean `ColumnDirect` delegation + Stage-1-repaired Reverse `OpenLF` + `A=32, K=12, InlLong`),
  - `M2b_openlf_clean_dual2inl` (same with `A=32, K=12, Dual2Inl`),
  - plus at most one targeted Stage-2 V2 refinement if Stage 1 uncovers a distinct wiring/gating/endpoint lever in `OpenLF`.

---

## 4. Frozen Decision Rules (Rules 0–3)

All paired timings run in both **default** (`RUSTFLAGS=""`) and **JCC-32B** (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`) release builds, rotating arm order per round, pinning 1T to CPU 0 (`taskset -c 0`), and recording **both** elapsed wall time (`Instant`) and CPU time (`CLOCK_THREAD_CPUTIME_ID` at 1T; `CLOCK_PROCESS_CPUTIME_ID` + elapsed wall at 2T).

- **Rule 0 (Exactness & Safety):** `#![forbid(unsafe_code)]` on 100% of library modules (zero new `unsafe` anywhere); `cargo clippy --release --all-targets -- -D warnings` clean; release unit tests pass (including synthetic edge cases, RLE1 stateless cut, `13/13` malformed `ErrorKind` parity); `100%` SHA-256 parity across `wikidata` + all 6 guards in both builds.
- **Rule 1 (Deterministic Cache & `Ir`, Callgrind on real Wikidata `w00`):**
  - Report `Ir`, `Bcm`, `D1mr`, `L2_256K DLmr/DLmw`, `L3_2M DLmr/DLmw`, and peak worker Open heap.
  - **M1 PASS:** `Ir <= 1.00x C2_v2` and `L3_2M DLmr/DLmw <= 1.02x C2_v2`.
  - **M2 CACHE PASS:** `L3_2M DLmr <= 0.90x C2_v2_dual2inl` and `L3_2M DLmw <= 0.95x C2_v2_dual2inl`.
- **Rule 2 (Paid End-to-End 1T Confirmation on Real Wikidata, `n = 7` paired rounds, `COLD64M` L3 flush before each decode, `default` + `JCC-32B`):**
  - Cell validity: `IQR/med <= 0.05` on thread CPU (elapsed wall and its IQR reported alongside, never conflated with CPU-derived throughput).
  - **M1 PASS:** strictly faster than `C3_orig_dmtf` (`CI_hi < 1.00`) AND faster than or neutral vs `C2_v2_dual2inl` (`CI_hi < 1.00` for WIN; `CI_lo <= 1.01` for NEUTRAL).
  - **M2 RESCUE PASS:** strictly faster than `V4_orig_openlf` (`CI_hi < 1.00`) AND closes `#2392`'s Wikidata 1T deficit to `med <= 1.01, CI_hi <= 1.02` vs `C2_v2_inllong` on both builds; otherwise **SCOPED OBSTRUCTION** with the exact irreducible per-stage gap recorded.
- **Rule 3 (Guard Panel & 2T Parallel Scaling, `n = 7` paired rounds on `text`, `records`, `random`, `runs`, `pattern`, `onebyte` + 2T `wikidata`):**
  - **GUARD CLEAN:** zero `VALID` regressions with `CI_lo > 1.02` vs `C2_v2_inllong` across `text`, `records`, `random`, `runs`, `pattern` (eliminating all four `#2392` guard regressions).
  - **2T Parallel:** report paired elapsed wall AND total process CPU (separately, noting VM hypervisor steal).

---

## 5. Finite Effort & Compute Budget

- **Total budget:** `<= 2.5 hours` wall time inside this session; at most `2` implementation iterations (Stage 1 dissection + Stage 2 V1 build + optional single targeted V2 repair).
- **Stop condition:** Stop once Rules 0–3 settle both M1 and M2 with pinned raw evidence, or on a decisive irreducible obstruction / exhausted budget. Preserve an actionable §2c/#2397 physical i9 continuation for any surviving candidate.
