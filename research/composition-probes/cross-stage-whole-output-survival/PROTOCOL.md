# Frozen Protocol: Cross-Stage Safe Composition & Whole-Output Survival (`decoder-composition--cross-stage-whole-output-survival`)

**Status:** Frozen pre-data (2026-12-15)  
**Investigation:** `decoder-composition--cross-stage-whole-output-survival`  
**Mechanisms:**
- `cross-stage-huff-regword-movups-composition`
- `whole-output-worker-placement-survival`

## 1. Research Question

Which demonstrated 100%-safe-Rust worker improvements spanning three disjoint pipeline stages —
- **Stage S (`#3475` `D11g`)**: per-group selector-usage-gated Huffman table build + fixed-size `[u8; 4112]` direct-window 1-lane `!multi` `Fixed7x4`/`Fixed8x4` quad & 5-step single BMI2 leaves (`src/huff.rs`, `src/block.rs`);
- **Stage C (`#3487` `ord_regw_pre`)**: single-pass `ordered_lists_narrow` + register-cached `(word_x, word_y)` `ordered_reduce_regword` + uniform branchless `put_short` + `long_hash_plus` pre-copy `LONG` dedup (`src/open/endpoint/out_scratch_flat.rs`);
- **Stage E (`#3492` `B3_movups`)**: by-reference `[u8; 16]` `SelfDesc16` slots with byte-15 length + zero-bounds-check `[u8; 4112]` window + packed `2×u16`-in-`u32` evacuation + inline `<=64 B` `movups` LONG copy (`src/open/ws_b3movups.rs`, `src/open/out_tail_tour.rs`, `src/open.rs`) —

survive independently and composed (`S`, `C`, `E`, `CE = C+E`, `SCE = S+C+E`) across all four complete public/whole-output contracts on **Wikidata ×4 (`838,800,784 B`)** and six guard corpora (`text`, `text-x8`, `runs`, `pattern`, `random`, `records`), accounting for the production `#3468` 4–7T `OpenCells` change and the `#3486` bounded direct-placement design:

1. **Borrowed in-memory pool (`pool_reader`)** at 2W and 4W (`BzReader::parallel_in_memory_as`, full `fill_buf`/`consume` + byte-fold consumption).
2. **Public streaming `Read` (`BzReader` / `StreamDecoder`)** at 2T and 4T (explicitly exercising `#3468` 4–7T full-count lazy `OpenCells`).
3. **Complete contiguous whole-output (`decode_parallel`)** at 2T and 4T (API return elapsed time + full consumed wall + process CPU + peak RSS + minor page faults).
4. **Bounded direct placement (`#3486` `direct_place`)** at 2T and 4T (exact 2×2 interaction between Worker Stack `{Stock, CE, SCE}` × Whole-Output Delivery `{decode_parallel, direct_place}`).

## 2. Exact Pinned Inputs

- **Production baseline (`master`):** `49ab56d03bc584233663eae57c5d2811f9652cc7` (includes `#3468` at `932299414300129270dc412b9320aa1b31fc213a`).
- **Stage S source (`#3475`):** `3ad476d6154e599949e57eb6d2db51d6202daafa` (`D11g_adaptive_1lane_g`).
- **Stage C source (`#3487`):** `a57dc557e7f237eb828cb1261f2a09286703e6e8` (merged `ee2c52e59be4ee6a3f4a4a74ed3873d66c13659c`, `ord_regw_pre`).
- **Stage E source (`#3492`):** `bbb98457b462526e7a7ec92019b3924f59a87e11` (merged `49ab56d03bc584233663eae57c5d2811f9652cc7`, `B3_movups`).
- **Stage D reference (`#3486`):** `efc1abc5cc8e1ccfac9cface62e8a66d3ee22d96` (`prefix-budget-placement`, drawing on `39bc105bb927e1b77f5f3afe54dcfa71df0b08bb`).
- **Wikidata corpus:** pinned by `bench/wikidata.json` (`209,700,196 B` decoded ×1; `838,800,784 B` decoded ×4).

## 3. Gate 0: Correctness, Safety & Parity (Mandatory Before Any Timing Verdict)

1. **Memory safety:** All new/modified worker code (`S`, `C`, `E`, `CE`, `SCE`) stays `#![forbid(unsafe_code)]` (except standard `is_x86_feature_detected!("bmi2")` leaf dispatch in `src/block.rs` matching existing production `decode_runs_bmi2`). No new `unsafe` in `src/open/` or `src/huff.rs`. (`#3486`'s `demand_zero.rs` is used unmodified solely in the `#3486` direct-placement comparison arm.)
2. **Full unit test suite:** `cargo test --release --locked --lib` passes 100% on the staged `SCE` tree.
3. **Exact byte & checksum parity:** 100% identical decoded length and FNV-1a/SHA-256 hash against unmodified stock `mibz2::decode` across all 7 corpora (`wikidata`, `text`, `text-x8`, `runs`, `pattern`, `random`, `records`) × all routes (`seq`, `pool_reader`, `BzReader`, `decode_parallel`, `direct_place`).
4. **Malformed-input parity:** Exact `ErrorKind` parity with unmodified stock `mibz2::decode` across all 6 crafted fixtures in `research/composition-probes/fused-adaptive-open-stack/data/malformed/` plus synthetic truncations, bad-CRC bit flips, and bad block-magic fixtures.
5. **Codegen hygiene:** `objdump` verifies zero `vzeroupper` instructions in modified Huffman/Open hot loops.

## 4. Measurement Protocol & Frozen Decision Rules

### Build & Timing Discipline
- **Separate zero-dispatch binaries** per arm (`stock`, `s`, `c`, `e`, `ce`, `sce`, plus `stock_d`, `ce_d`, `sce_d`), compiled from identical staged copies of `49ab56d03` with `lto = "fat"`, `codegen-units = 1`, `opt-level = 3`.
- **Dual codegen check:**
  - `BASE`: default release flags (`RUSTFLAGS=""`).
  - `JCC-32B`: `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=jcc+jmp`.
- **External child measurement (`os.wait4`):** Each timed trial runs a fresh child process that loads compressed bytes into memory, executes the full public contract (allocation, decode, CRC verification, and complete byte-touching FNV-1a/chunk fold over every output byte), and reports API elapsed ns, total consumed wall ns, process CPU (`ru_utime + ru_stime`), peak RSS (`ru_maxrss`), and minor page faults (`ru_minflt`).
- **Paired round ordering:** Alternating forward/reverse arm order per round, untrimmed geometric mean of per-round ratios with 95% Student-$t$ confidence intervals and exact win/loss counts.
  - Stage 1 Constituent & Composition Screen (Wikidata ×1 & ×4): `N = 6` balanced rounds on `BASE`.
  - Stage 2 Confirmation Matrix (Wikidata ×4 across `pool_reader` 2W/4W, `BzReader` 2T/4T, `decode_parallel` 2T/4T, and `direct_place` 2T/4T): `N = 8` balanced rounds on BOTH `BASE` and `JCC-32B`.
  - Stage 3 Guard Corpora (`text`, `text-x8`, `runs`, `pattern`, `random`, `records`): `N = 6` balanced rounds on `BASE` and `JCC-32B` across `pool_reader` and `decode_parallel` (and `direct_place` for `text`, `text-x8`, `random`).

### Frozen Decision Rules
- **R1 (Constituent Inclusion):** Keep a constituent (`S`, `C`, `E`) in the final production candidate only if adding it improves or matches geometric mean CPU/wall on Wikidata ×4 without regressing any guard corpus (`CI_lo <= 1.02` on both `BASE` and `JCC-32B`) and without increasing peak RSS (`<= 1.015x`). Any neutral or losing constituent is documented explicitly and excluded from the physical i9 candidate.
- **R2 (Whole-Output & Pooled Survival):** For the winning worker composition `W*`, measure survival across `pool_reader`, `BzReader` (2T & 4T `#3468`), `decode_parallel`, and `#3486 direct_place`, computing:
  - Main effect of `W*` under each delivery contract (`W* / Stock`).
  - Main effect of `#3486` direct placement (`Stock+D / Stock`).
  - 2×2 interaction `(W*+D / Stock+D) / (W* / Stock)` on API time, full wall, and CPU.
- **R3 (Physical i9 Qualification Readiness):** If `W*` clears `CI_hi < 1.000` on Wikidata ×4 (`pool_reader` and `decode_parallel`) on BOTH `BASE` and `JCC-32B`, passes Gate 0 (100% unit tests + exact/malformed/guard parity), and shows no guard regression, prepare a self-contained cooperative i9-10900K comparison recipe (`bench/cooperative/bench-cross-stage-whole-output-i9.json`) with exact `stage.py`, `child.sh`, `score.py`, and `test_score.py` passing `bench/test_cooperative.py`. Zero edits to root `src/` or `bench/workstation-queue.txt` in this research PR.

## 5. Evidence Boundary & Budget
- All local timings are 2-vCPU Xeon VM diagnostics (no physical i9 throughput claim).
- Finite local compute budget: <= 45 minutes total build + test + benchmark wall time; zero workstation queue spend.
