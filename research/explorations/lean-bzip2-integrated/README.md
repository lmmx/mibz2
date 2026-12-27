# Integrated Lean 4 End-to-End Formalisation of `mibz2` (`research/lean-bzip2-integrated`)

**Claim:** `explore--lean-bzip2-integrated`
**Base:** `origin/master` (`b1ae85b5fc506e857441ca9871f6a59bf9b482ae`)
**Scope:** End-to-end mathematical formalisation of `mibz2` as a complete bzip2 decoder in Lean 4 (`v4.37.1`), unifying all six verified tranches (PRs #4132–#4137) into one coherent branch with a single bitstream-to-verified-output theorem across every shipped entry point. No production Rust (`src/`), cost modelling, Rust MIR verification, heavy CI, or workstation dispatch.

---

## 1. Integrated Tranches (Preserved as Ancestors)

All six PR branches and their tip commits remain preserved untouched as direct `--no-ff` merge ancestors on `research/lean-bzip2-integrated`. PR #4132's missing `Claim:` header was repaired (`Claim: explore--lean-bzip2-cells-lanes-coop`) and verified green (`frontier / check`, `pre-commit (all files)`, `no-ai-attribution`).

| PR | Branch | Tip SHA | Namespace | Files | Lines | Theorems/Lemmas | Role |
|---|---|---|---|---:|---:|---:|---|
| #4135 | `research/lean-bzip2-frontend` | `3b112f47b49053dbc5f8f5ce4bb8f034e5c7f2e0` | `LeanBwt.FrontEnd` | 5 | 4,690 | 157 | Bitstream/BitReg, header, in-use bitmap, selectors, canonical Huffman + LUTs, MTF/RLE2, `SymBuf` |
| #4136 | `research/lean-bzip2-inversion-routes` | `3b48363b95d29ebe8f919c649c2fbd8a594a7aff` | `LeanBwt.Routes` | 6 | 3,746 | 107 | Open/fallback/segmented BWT inversion routes, `walkPlain`, `ShippedRoute` dispatch |
| #4132 | `research/lean-bzip2-cells-lanes-coop` | `2799b783390d6c1f68a1dd2d522e93f289b82487` | `LeanBwt.CellsLanes` | 5 | 3,497 | 106 | Cells/OpenCells/LazyCells/Cooperative lanes, `ShippedEngine`, `EngineFastPaths` |
| #4137 | `research/lean-bzip2-interval-rle-settlement` | `bcfe776e036a87fcffa8ce3f4ff48ddb54fd36a9` | `LeanBwt.Settlement` | 5 | 3,548 | 108 | Interval RLE, spiral elimination, page-chunked `PageSettlement` (`settleChunks`) |
| #4134 | `research/lean-bzip2-backend` | `41cb75bd7d8f63d2d8b937ee30c6f0a884a27f7c` | `LeanBwt.BackEnd` | 7 | 4,393 | 213 | RLE1, CRC-32/BZIP2 (bitwise, sliced, CLMUL, tiled, fast-path), concatenated streams, `decodeBlockRange` |
| #4133 | `research/lean-bzip2-parallel-placement` | `e52952eb1e1797b7f48c4639b8db3431db8af052` | `LeanBwt.Parallel` | 6 | 4,321 | 112 | Speculative magic scan (`blockMagicsParallel`), chain walk/recovery, deferred placement, `ReadyRing`, `BzReader`, `scan`/`decode_blocks` |
| Integration | `research/lean-bzip2-integrated` | *(shared foundation)* | `LeanBwt.Bzip2` | 2 | 117 | 0 | Single diamond-free `LinearOrder UInt8`, canonical 24-variant `ErrorKind` & `DecodeError` |
| Integration | `research/lean-bzip2-integrated` | *(glue + master + witnesses)* | `LeanBwt.EndToEnd` | 4 | 3,265 | 118 | Seam bridges, concrete `BodyParseOutcome` & `BlockOracle`, master theorem, kernel witnesses |
| **Total (new)** | | | **8 namespaces** | **40** | **27,577** | **921** | Built atop 28 untouched core `LeanBwt` modules (`WordIET`, first-return, inversion) |

---

## 2. Shared Refactoring (`LeanBwt.Bzip2`)

1. **Single diamond-free `LinearOrder UInt8` (`LeanBwt/Bzip2/Order.lean`):**
   Factored out the three duplicate `LinearOrder UInt8` instances previously defined separately in `BackEnd/BlockCompose.lean`, `Routes/Fallback.lean`, and `Settlement/IntervalRle.lean` into a single canonical instance `LeanBwt.Bzip2.instLinearOrderUInt8` that reuses Lean core's `LE`, `LT`, `Min`, `Max`, `Ord`, and `Decidable*` instances. Verified in Lean with `import LeanBwt` that `(inferInstance : LinearOrder UInt8) = LeanBwt.Bzip2.instLinearOrderUInt8` holds definitionally (`rfl`).
2. **Unified 24-variant `ErrorKind` & `DecodeError` (`LeanBwt/Bzip2/Error.lean`):**
   Unified the three isomorphic 24-variant error enums from `FrontEnd/Errors.lean`, `BackEnd/Error.lean`, and `Parallel/SpeculativeRecovery.lean` into `LeanBwt.Bzip2.ErrorKind` (matching `src/lib.rs:333-370` in exact constructor order, with `io (kind msg : String)`) and `LeanBwt.Bzip2.DecodeError`. All three tranche namespaces define `abbrev ErrorKind := LeanBwt.Bzip2.ErrorKind`, `abbrev DecodeError/BzError := LeanBwt.Bzip2.DecodeError`, and `namespace ErrorKind; export LeanBwt.Bzip2.ErrorKind (...); end ErrorKind`, preserving 100% of prior signatures and qualified constructor names definitionally.

---

## 3. End-to-End Integration Architecture (`LeanBwt.EndToEnd`)

### `LeanBwt/EndToEnd/Bridge.lean`
- **Bit-reader & framing unification (`FrontEnd` ↔ `BackEnd` ↔ `Parallel`):**
  `parallel_readBitsNat_eq_frontEnd_readBits`, `backEnd_readBitAt_eq_frontEnd_bitAt`, `backEnd_readBitsAt_eq_frontEnd_readBits`, `parallel_read48_eq_backEnd_readMagic48`, `backEnd_readU32BeBits_eq_frontEnd`, `backEnd_readU24BeBits_eq_frontEnd`, `backEnd_alignToByte_eq_parallel_alignByte` (`rfl`), `backEnd_combineStep_eq_parallel_combineStep` (`rfl`), `backEnd_combineCrcs_eq_parallel_combineCrcs` (`rfl`), `backEnd_parseHeaderLevel_eq_parallel_parseStreamHeader`.
- **Settlement ↔ BackEnd unification:**
  `settlement_crc32_eq_backEnd_crc32Bitwise` (elementary `BitVec` proof, zero `bv_decide`), `settlement_unrleRef_eq_backEnd_unrle`, and `finishViaSettlement_eq_finishBlock`.
- **Concrete `BackEnd.BodyParseOutcome` instantiation (`parseFrontEndBody`):**
  Genuinely executes `FrontEnd.decodeInUseBitmap`, `FrontEnd.readBits`, `FrontEnd.decodeSelectorsRef`, `FrontEnd.readAllTables`, `FrontEnd.decodeGroupsRef`, and `FrontEnd.decodeMtfRle2`. Proves strict positive bit consumption (`parseFrontEndBody_bounds`: `34 ≤ bodyBits ∧ pos4 + bodyBits ≤ 8 * data.length`) and exact forward agreement with `FrontEnd.decodeBlockToBwtInput` on both blocks and EOS (`parseBitstreamItem_of_decodeBlockToBwtInput_block`, `parseBitstreamItem_of_decodeBlockToBwtInput_eos`).
- **Single-block all-routes unification (`decodeBlock_all_routes_eq`):**
  Defines computable `decodeBlockExecutable` (`Routes.walkPlain` + `BackEnd.finishBlock`), proves `decodeBlockExecutable_eq_decodeBlockFull`, constructs a concrete sound `concreteEngineFastPaths` (`concreteEngineFastPaths_sound`), and unifies `decodeBlockExecutable`, `BackEnd.decodeBlockFull`, every `Routes.ShippedRoute` × every `BackEnd.finishBlock*` (`finishBlock`, `Sliced`, `Clmul`, `InPlaceTiled`, `CleanFastPath`), every `CellsLanes.ShippedEngine`, `Parallel.openInvertBWT`/`fallbackInvertBWT`, and `Settlement.PageSettlement` (`finishViaSettlement`).

### `LeanBwt/EndToEnd/Theorem.lean`
- **Concrete `Parallel.BlockOracle` instantiation (`concreteBlockOracle`):**
  Instantiates `Parallel.BlockOracle` from `BackEnd.parseBitstreamItem parseFrontEndBody` and `decodeBlockExecutable`, proving `strict_advance`, `endStream_implies_magic`, and `block_implies_magic`.
- **Sequential & executable stream unification:**
  `decodeStreamsExecutable_eq_decodeBzip2Streams` and `backEnd_decodeStreams_eq_parallel_seqDecode`:
  for all `data : List UInt8`, `BackEnd.decodeBzip2Streams parseFrontEndBody data = Parallel.seqDecode concreteBlockOracle data = decodeStreamsExecutable data`.
- **Exact bit consumption (`ValidBzip2Trace`):**
  `decodeBzip2Streams_ok_iff_exact_consumption`:
  `mibz2Spec data = .ok out ↔ ValidBzip2Trace data 0 true none (8 * data.length) out`.
- **Non-vacuous trace-specific speculative completeness (`PoolCoversValidTrace`):**
  Replaces the over-quantified `Parallel.SpecPool.IsCompleteFor` (identified by our independent audit — see §4) with `PoolCoversValidTrace` and `walkChain_accepted_of_poolCoversValidTrace`, proving zero-fallback speculative acceptance whenever a pool matches the actual `(bit, level)` block entries along a valid trace (regardless of injected false-positive magic candidates).
- **Master Theorem (`mibz2_end_to_end_spec`):**
  Single theorem unifying all 7 shipped entry-point contracts for every `data : List UInt8`:
  1. Sequential `decode` (`decodeStreamsExecutable` and `Parallel.seqDecode concreteBlockOracle`)
  2. Exact bit consumption (`0 .. 8 * data.length`, zero trailing bytes)
  3. `decode_parallel` / `decode_parallel_direct` (`contiguousRecover` with deferred exact-length placement)
  4. `decode_parallel_shaped` (`ReadyRing` out-of-order completions + `wholeAssemble`, coupled directly to `mibz2Spec data`)
  5. `decode_pooled` / `par_fused` (`pooledRecover`, `streamFallback`, and non-vacuous zero-fallback acceptance via `PoolCoversValidTrace`)
  6. `BzReader::parallel_in_memory` / `BzReader::seq` (arbitrary chunked `read(cap)` schedules)
  7. `decode_blocks` / `scan` (`Parallel.decodeBlocksRange_single_span concreteBlockOracle` and associative `combineCrcs`)
- **Malformed-input & roundtrip specifications:**
  `mibz2_malformed_input_spec` (`empty`, `notBz2`, valid empty stream, `truncated` overrun-first, `streamCrc`, `trailingData`, `decodeBlockRange_append`, `rangeOvershoot`) and `mibz2_single_block_roundtrip_spec` (RLE1 + BWT + CRC roundtrip).

### `LeanBwt/EndToEnd/Witnesses.lean`
Pure kernel-checked witnesses (zero `native_decide`, zero `sorry`, standard axioms only) on real Python `bz2.compress(..., compresslevel=1)` archives:
- Single streams: `bz2Hello` (`"hello"`), `bz2Banana` (`"banana"`), `bz2Runs` (`"aaaaaaabbbbbbb"`), `bz2Abracadabra` (`"abracadabra"`), `bz2Empty` (`""`).
- Concatenated multi-stream archives: `bz2HelloBanana` (`"hellobanana"`, 80 bytes / 640 bits) and `bz2Empty ++ bz2Hello` (`"hello"`).
- Malformed inputs: `empty`, `notBz2`, `truncated` (`bz2Hello.take 20`), `badBlockMagic`, `randomised`, `streamCrc`, `trailingData` (`bz2Hello ++ [0xFF]`), `blockCrc` (`bz2Hello.set 10 26`), and post-MTF `badOrigPtr` (`bz2Hello.set 16 2`).
- Speculative parallel witnesses: `witness_magicScan_helloBanana` (`Parallel.blockMagicsParallel bz2HelloBanana 2 = [32, 360]` by `rfl`), `witness_pooled_accept_no_fallback` (with injected adversarial false-positive candidate bit `100`), `witness_pooled_partial_fallback_recovery` (prefix delivery + fallback recovery), `witness_bzreader_chunked_schedule` (`caps = [3, 4, 4]`), `witness_shaped_out_of_order` (reversed worker schedule `[(1, banana), (0, hello)]`), `witness_settlement_runs_eq_backEnd` (`Settlement.settleChunks` on `"aaaa\x03bbbb\x03"` split across chunk boundary).
- Full master theorem discharge: `witness_master_theorem_nonvacuous` instantiates `mibz2_end_to_end_spec` directly on `bz2HelloBanana`, discharging every hypothesis (including `PoolCoversValidTrace`, `houtcomes`, `hattempt`, `hperm`, `hdone`) and projecting all 7 entry-point clauses.

---

## 4. Independent Read-Only Non-Vacuity & Axiom Audit

### Build & Exhaustive Axiom Audit
- **`lake build`**: `6,823 / 6,823` jobs succeeded with **0 errors** and **0 new warnings** (only the pre-existing `LeanBwt/Primitives/Catalogue.lean:61` unused simp arg).
- **Exhaustive `Lean.collectAxioms` audit**: checked **all 3,072 theorems** across every `LeanBwt.*` module (28 untouched core modules + 40 new bzip2 modules); **0 non-standard axiom hits** — every theorem depends strictly on `{propext, Classical.choice, Quot.sound}`.
- **Hygiene audit**: zero `sorry`, `admit`, `axiom`, `native_decide`, `bv_decide`, `unsafe`, `opaque`, `partial`, `implemented_by`, or `@[extern` in code across all 40 new/modified Lean files.
- **Preservation audit**: `git diff origin/master -- src/` is empty (0 lines); all 28 pre-existing core `LeanBwt` modules untouched; all 6 PR tips (#4132–#4137) verified as direct git ancestors; `python3 docs/scripts/test_build_lean_docs.py` passed 5/5.

### Independent Read-Only Non-Vacuity Audit & Dispositions
An independent read-only audit inspected `LeanBwt/Bzip2/*`, `LeanBwt/EndToEnd/*`, and the refactored tranche files:
1. **Caught & Fixed — Vacuous clause `(5c)` via `SpecPool.IsCompleteFor`:**
   The auditor proved in Lean that `Parallel.SpecPool.IsCompleteFor` is uninhabited for `concreteBlockOracle` on any archive with ≥ 1 block because `IsCompleteFor` quantifies over all `level : Nat` simultaneously while `concreteBlockOracle` accepts a valid block at both `level` and `level + 1` (since `level` only bounds `maxBlockLen level = 100_000 * level`) whereas `pool.results : Nat → Option SpecDone` stores a single `level`.
   **Resolution:** Introduced `PoolCoversValidTrace` and `walkChain_accepted_of_poolCoversValidTrace` in `Theorem.lean`, replaced `(5c)` in `mibz2_end_to_end_spec`, and concretely discharged `PoolCoversValidTrace` on `bz2HelloBanana` inside `witness_master_theorem_nonvacuous` (without breaking any existing signature in `Parallel/SpeculativeRecovery.lean`).
2. **Caught & Fixed — Decoupled clause `(4)` & missing clause `(7)`:**
   Coupled clause `(4)` (`decode_parallel_shaped`) directly to `mibz2Spec data` via `houtcomes : Parallel.seqOutcomes outcomes = Parallel.seqDecodePrefix concreteBlockOracle data`, added clause `(7)` (`decode_blocks` / `scan`) directly to `mibz2_end_to_end_spec`, and discharged all 7 clauses in `witness_master_theorem_nonvacuous`.
3. **Caught & Fixed — Docstring precision:**
   Aligned `Bridge.lean` and `Theorem.lean` module docstrings to cite `Settlement.PageSettlement` (`settleChunks`/`resolveSettleOutcome`/`finishViaSettlement`) accurately rather than claiming `Settlement.spiralElimToWidth` is directly invoked inside `EndToEnd/Bridge.lean`.
4. **Documented transparently in Coverage Matrix (§5):**
   - Two verified overrun-precedence edge cases where `BackEnd.parseBitstreamItem` / `parseFrontEndBody` differ from `src/block.rs` + `src/stream.rs`.
   - `concreteEngineFastPaths` in `Bridge.lean` instantiates `CellsLanes.EngineFastPaths` via `Routes.walkPlain` rather than executing the `OpenCells`/`Cells` data structures (the `OpenCells`/`Cells` equivalence theorems live in `LeanBwt.CellsLanes`).

---

## 5. Honest End-to-End Coverage Matrix

| Layer / Mechanism | Proved Mathematical Theorem(s) in `LeanBwt` | Remaining Abstract Boundaries / Assumptions |
|---|---|---|
| **Bitstream & Header** (`bits.rs`, `stream.rs`) | `BitReg` refill & `live ≤ 63`, MSB-first reader equality across `FrontEnd`/`BackEnd`/`Parallel`, `BZh[1-9]` header parsing, exact byte alignment | Rust `unsafe` pointer/word loads, `MAX_ITEM = 64 MiB` lookahead cap (`blockTooLarge`) |
| **Front-End Block Decode** (`block.rs`, `huff.rs`, `mtf.rs`, `runs.rs`) | `in_use` bitmap, selectors MTF, canonical Huffman Kraft/prefix/roundtrip, unconditional Root LUT (`K=1/2/3`) + `SubLut`, `DELTA_LUT`, `SymBuf`, CAP-127 `Runs` vs scalar MTF, `parseFrontEndBody_bounds`, forward item equality on valid blocks/EOS | `parseFrontEndBody` calls reference `FrontEnd` decoders directly (fast-path equivalences proved in `FrontEnd/*` rather than re-wired inside `mibz2Spec`); two verified overrun-precedence edge cases on truncated `randomised` (15-byte) and truncated `in_use`/table-length inputs where `BackEnd/Stream.lean` or pre-read checks can report `truncated`/`noSymbols`/`badCodeLength` differently from `src/block.rs`'s `br.overran()` |
| **Core BWT & Inversion Routes** (`open/`, `fallback/`, `cells/`, `coop/`) | Core `WordIET` / first-return / `invertBWT` (28 untouched modules); `Routes.ShippedRoute`, `CellsLanes.ShippedEngine`, `Parallel.openInvertBWT`/`fallbackInvertBWT`, `decodeBlock_all_routes_eq` | `concreteEngineFastPaths` inhabits `EngineFastPaths.Sound` via `walkPlain` (concrete `OpenCells`/`Cells` algebra proved in `CellsLanes/*`); Rust arena layout, `unsafe` slice indexing, SIMD lane intrinsics |
| **RLE1, Settlement & CRC-32/BZIP2** (`rle.rs`, `crc.rs`, `out_tail_tour.rs`) | `unrle` + `runUnfinished`, `crc32Bitwise` = sliced-by-8 = CLMUL = tiled = `Settlement.crc32`, `PageSettlement` (`settleChunks`/`complete_sound`) = `BackEnd.finishBlock`, `IntervalRle` & `spiralElimToWidth` (in `Settlement/*`) | Hardware `PCLMULQDQ`/`PMULL`/AVX2 SIMD instruction semantics; Rust buffer mutability/aliasing |
| **Concatenated Streams & Exact Consumption** (`stream.rs`, `lib.rs::decode`) | `backEnd_decodeStreams_eq_parallel_seqDecode`, `decodeStreamsExecutable_eq_decodeBzip2Streams`, `decodeBzip2Streams_ok_iff_exact_consumption` (`0 .. 8 * data.length`), `mibz2_malformed_input_spec` | Full encoder roundtrip is proved at the RLE1+BWT+CRC level (`mibz2_single_block_roundtrip_spec`); bitstream roundtrip is kernel-witnessed on real `bz2.compress` vectors |
| **Parallel Placement, Speculation & Ordered Output** (`parallel.rs`, `placed/`, `pooled.rs`, `read.rs`, `decode_blocks`) | `mibz2_end_to_end_spec` clauses (3)–(7): `contiguousRecover`, `ReadyRing` + `wholeAssemble` under any permutation `sched`, `pooledRecover` + `streamFallback` + non-vacuous `PoolCoversValidTrace` zero-fallback acceptance, `BzReader` under arbitrary chunked `caps`, `decodeBlocksRange_single_span` + associative `combineCrcs` | OS thread scheduling, lock-free atomics/channels, `PoolRead::hand_over` concurrency, runtime `cancelled`/`io`/`internal` error triggers, `growToward`/`runEpochs` multi-epoch growth (proved in `Parallel/Placement.lean`, not threaded into `mibz2_end_to_end_spec`) |
| **Rust / LLVM Lowering** (`src/**/*.rs`) | Functional algorithmic specification verified in Lean 4 kernel | No Rust MIR / LLVM translation validation or unsafe memory-safety proof in Lean (B5/Miri/sanitizer invariants remain separate) |
