# Pre-Data Registration: Direct AVX2-MTF->Slot4 + Zero-Copy Dense-Anchor Cycle-Front Rolling-Drain `CO-L1RC` + Overlapped Scanner-Worker Composition (`direct-mtf-rolling-slab-open`)

- **Investigation:** `decoder-composition--direct-mtf-rolling-slab-open` (programme `decoder-composition`)
- **Mechanisms:** `zerocopy-rolling-drain-cycle-tape`, `direct-avx2-mtf-slot4-rolling-composition`
- **Base (`origin/master`):** `bed8788dfcf4a598cba8d37fb10114876327a96e`
- **Draws on (pinned):** `cycle-ordered-slab-simd-open@bed8788d`, `wide-overlaid-pipelined-open@bed8788d`, `openlf-decoupled-overlaid@bed8788d`, `parallel-fused-open-pipeline@bed8788d`, `fused-scan-mtf@bed8788d`
- **Finite effort & compute budget:** <= 3.0 active work hours on this 2-vCPU Xeon VM; zero root `src/`, root `Cargo.*`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json` edits; zero external spend or workstation queue entries.

## 1. Question & Causal Hypotheses

`cycle-ordered-slab-simd-open` (`CO-L1RC`, `ecead3d3`) established that replacing `OpenCells`'s 4-lane slab stitch + `bwt_out` + cold-L3 `unrle`/`crc32` with a `K`-lane decoupled `u16` code tape (`ANCHORS=16`, `CHASE_BATCH=256`) + single-slab L1d-hot stateless-cut SIMD RLE1+CRC32 cuts 8W-slice L3 write misses `-64.5%..-91.0%` and full 1T end-to-end CPU `-5.1%..-13.5%` above `V2b_L16_S8_E2a_W4`. Yet four orthogonal costs remain unaddressed and uncomposed:

1. **M1 (`zerocopy-dense-co`):** `CO-L1RC` double-copies every code (`chase_buf -> tape.extend_from_slice`), starves `K = 8..12` lanes at `S = 16` (`eff_K ~ 4.3-5.5`), linearly scans `anchors` during cycle tracing, and updates `total_bwt += wl` on every Phase-B word. Eliminating `chase_buf` by chasing directly into zero-copy `512 B` (`256 x u16`) pooled tape chunks, raising anchors to `S in {32, 64}` (with exact `O(1)` arithmetic anchor lookup and `< 2 KiB` metadata since `CO-L1RC` has zero per-anchor output slabs), and folding `total_bwt` into `#[cold]` slab flushes removes tape-copy writes and lifts lane MLP (`eff_K`).
2. **M2 (`zerocopy-rolling-drain-cycle-tape`, `ZCP-CFRD`):** `CO-L1RC` chases all `S` anchors before spelling any byte, overflowing 256 KiB L2 on dense `open_mid_rn` (`300 KiB` tape -> `L3_2M DLmr = 1.198x`). Online **Cycle-Front Rolling Drain** prioritizes the cycle-front anchor `cur_head` (starting at `0`) whenever a lane finishes and, the instant `cur_head` completes, immediately spells `cur_head` (and any already-finished successor chain `seg_next[cur_head] -> ...`) into the single `8 KiB` L1d-hot stateless-cut SIMD slab while recycling its `512 B` tape chunks back onto `free_list`. This tests whether rolling drain shrinks peak live tape memory and cures `open_mid_rn`'s `L3_2M DLmr` regression while preserving or improving CPU.
3. **M3 (`direct-avx2-mtf-slot4` + `ColumnDirect` zero-replay `text` rescue):** `CO-L1RC` still runs two passes on Open blocks (`V2MaximalSink -> maximal: Vec<u32> -> StreamPass::push_batch`) and falls into `KeepMaxRuns -> expand_maxruns_to_ll` on `text`. Fusing AVX2 `STEPS[32]` MTF directly into `Slot4 OutQ16` (with a `#![forbid(unsafe_code)]` scalar twin + B5 safety argument/tests) eliminates `maximal: Vec<u32>` writes/reads on Open blocks; tightening the chunk-0 gate `0.28 -> 0.21` (`OPEN_BAND`) and routing `est_syms >= 0.32 * max_len` and chunk-0 bailouts straight into `ColumnDirect` removes the `text` bailout tax.
4. **M4 (`overlapped-chunked-safef4-pool`):** Replacing upfront whole-slice `find_all_safe(data)` with a seam-safe chunked `SafeF4` scanner (`CHUNK_0 = 256 KiB`, `CHUNK = 2 MiB`, 6-byte seam overlap) overlapped with dynamic worker decoding tests whether scanner-worker overlap improves `t = 2` parallel wall/latency without regressing `t = 1` CPU or `VmHWM` peak RSS.

## 2. Exact Semantics, Safety & Controls

- **Exactness contract:** Byte-for-byte identical output + identical `ErrorKind` on all malformed streams vs `mibz2::decode` and `mibz2::BzReader`.
- **Safety & B5 contract:** All decoder modules except the isolated AVX2 fast path (`src/direct_mtf.rs`, `#![deny(unsafe_op_in_unsafe_fn)]`) enforce `#![forbid(unsafe_code)]`. `src/direct_mtf.rs` ships with a full `#![forbid(unsafe_code)]` scalar twin (`flush_chunk_direct_scalar`), written B5 safety proof (`B5_SAFETY.md`), differential tests across every corpus/adversarial fixture, seeded fuzz tests, and mutation checks. Because new `unsafe` is introduced, this investigation opens a PR for independent B5 review rather than self-merging.
- **Corpora:**
  - Primary 4 Open corpora (identical deterministic `fused_scan_mtf::corpora::build_corpora()` generators as `cycle-ordered-slab-simd-open`): `keyed_r08`, `keyed_r13`, `open_low_rn`, `open_mid_rn`.
  - Secondary 7 guard corpora: `text`, `runs`, `records`, `random`, `pattern`, `onebyte`, `open_low_rn_runts`.
  - Optional held-out real-world confirmation if fetched cleanly to a gitignored/tmp path: `wikidata.bz2` (`origin/bench-data` `a0692452`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`).
  - Adversarial exactness suite: `alpha258`, `cross_chunk_run`, `multistream_4x`, `false_magic_8x`, chimeric (`open_to_random`, `open_to_text`), non-injective `seq_to_unseq` MTF merge, periodic/multi-cycle blocks, homogeneous `c == count` RLE1 slabs, and 13/13 malformed `ErrorKind` parity tests.
- **Controls (matched inside the same binary):**
  - `C0_ship`: shipped `mibz2::BzReader` (1T and `parallel(2)`).
  - `C1_co16`: exact `cycle-ordered-slab-simd-open` SOTA (`V2MaximalSink -> Slot4 -> OverlaidAos6 -> CO-L1RC K=8, S=16, SLAB=8 KiB`, upfront `SafeF4`).
  - `C1_co16_k12`: exact `cycle-ordered-slab-simd-open` `K=12, S=16, SLAB=8 KiB`.
- **Treatment Ablation Ladder:**
  - `T1_zcp_s32_k8` / `T1_zcp_s64_k8` / `T1_zcp_s64_k12`: M1 only (zero-copy pooled chunks, dense `S=32/64`, `O(1)` anchor lookup, zero-`total_bwt` inner loop; still `V2MaximalSink`).
  - `T2_rd_s32_k8` / `T2_rd_s64_k8` / `T2_rd_s64_k12`: M1 + M2 (online Cycle-Front Rolling Drain with priority `cur_head` dispatch & chunk recycling).
  - `T3_dmtf_co16_k8`: M3 only (`Direct AVX2-MTF -> Slot4` + `ColumnDirect` `text` rescue over `C1_co16`, isolating direct-MTF causality).
  - `T4_full_zcp_s64_k8` / `T4_full_zcp_s64_k12`: M1 + M3 composed (`Direct AVX2-MTF -> Slot4` + `OverlaidAos6` + Zero-Copy Dense-Anchor `CO-L1RC` + `ColumnDirect`).
  - `T5_full_rd_s64_k8` / `T5_full_rd_s64_k12`: M1 + M2 + M3 composed (full rolling-drain stack).
  - `T6_pipe_t2`: M4 overlapped chunked `SafeF4` scanner-worker pool driving best composed backend vs upfront `C1_co16` parallel and `C0_ship` `BzReader::parallel(2)`.

## 3. Measurement Protocol & Frozen Decision Rules

- **Builds:** Both `default` (`cargo build --release`) and `JCC-32B` (`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`). Binaries SHA-256 pinned.
- **Timing:** Pinned CPU 0 (`taskset -c 0`), `n = 11` interleaved rotating rounds per cell, nanosecond `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` for 1T steal-free CPU (`WARM` and `COLD64M` L3-flush), plus `t = 2` parallel wall + whole-process CPU + `VmHWM` peak RSS. A cell is `VALID` when both arms have `IQR/median <= 0.08`; ratio 95% bootstrap/order-statistic CI reported.
- **Deterministic microarchitecture:** Valgrind Callgrind (`--cache-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,4,64` for 256 KiB L2 and `--LL=2097152,16,64` for 2 MiB 8W i9-slice L3, pure decoder region via `--toggle-collect`), plus `objdump` instruction/spill/`vzeroupper` audit and exact census (`eff_K`, peak tape KiB, `flush_slab` calls, `bailouts`).

### Frozen Pass / Fail / Scoped Obstruction Criteria

- **Rule 0 (Exactness, Safety & Zero Regression on Guards): MANDATORY PASS.**
  - `0` byte/CRC/error mismatches across all corpora, adversarial fixtures, and scalar-vs-AVX2 differential checks; `clippy --release --all-targets -- -D warnings` clean; all unit/B5/mutation tests pass.
- **Rule 1 (Cache Traffic, Peak Tape & Lane Utilization — M1 + M2):**
  - M1 (`S=32/64`) must raise measured `eff_K` by `>= +20%` over `C1_co16` (`S=16`) on all 4 primary corpora AND cut Phase-A/B total `Ir` (removing `chase_buf` double-copy).
  - M2 (`ZCP-CFRD`) passes its L2/L3 hypothesis if it cuts peak live tape bytes by `>= 25%` on `open_mid_rn` AND cuts `2 MiB` L3 `DLmr` on `open_mid_rn` below `C1_co16`'s `1.198x` (ideally `<= 1.05x` vs `P1_v2b_w4`) without regressing `2 MiB` L3 `DLmw` by `> 1.05x` vs `C1_co16`.
- **Rule 2 (Paid End-to-End 1T CPU — Full Composed Stack vs `C1_co16`):**
  - **PASS:** The best composed arm (`T4` or `T5`) achieves disjointly faster `CLOCK_THREAD_CPUTIME_ID` median `<= 0.94x` vs `C1_co16` on `>= 3/4` primary Open corpora in BOTH `default COLD64M` and `JCC-32B COLD64M` (`VALID` cells), with `0` primary regressions (`CI_lo > 1.00`) and `0` guard regressions (`CI_lo > 1.03`), while cutting `text` by `>= 5%` (`<= 0.95x` vs `C1_co16`).
  - **PARTIAL PASS:** Disjoint wins on `>= 3/4` primary corpora in at least one build or `0.94x–0.98x` range with confirmed Callgrind `Ir`/`DLmr`/`DLmw` mechanism wins and clean guards.
  - **SCOPED OBSTRUCTION:** If rolling drain (M2) or dense anchors (M1) or direct MTF (M3) fail to beat `C1_co16`, preserve raw evidence and exact Callgrind/`objdump` root cause.
- **Rule 3 (Scanner-Worker Coupling — M4):**
  - `t = 1` overhead of chunked `SafeF4` vs upfront `SafeF4` must stay `<= 1.015x` CPU.
  - At `t = 2`, overlapped chunked pool must preserve exact parity across all multi-stream/seam/false-magic cases and achieve `<= 1.00x` wall & `<= 1.02x` `VmHWM` vs upfront parallel `C1_co16` while beating `C0_ship` `BzReader::parallel(2)` across primary Open corpora.
- **Rule 4 (Honest Local Scope):** All timings are 2-vCPU Xeon VM diagnostics, not i9-10900K C6 adoption claims; any production promotion requires ordinary root-`src/` integration + B5 review + i9-10900K C6 validation.
