# Integrated Lean 4 bzip2 formalisation, 27 December 2026

## Entry and scope

Acquired `explore--lean-bzip2-integrated` on `b1ae85b5fc506e857441ca9871f6a59bf9b482ae` (`origin/master`) to integrate the six verified Lean 4 bzip2 formalisation tranches from PRs #4132–#4137 into one durable branch (`research/lean-bzip2-integrated`, PR #4142 at `5d0420cc151a5edde7dfd551878a94b3434c3b42`), factor their shared foundations without breaking any prior signature, concretely instantiate the backend body parser and parallel block oracle, prove a single bitstream-to-verified-output theorem across every shipped entry point of `mibz2`, independently audit the glue for non-vacuity and axioms, and publish this integrated journal on `master`.

Hard scope constraints honoured throughout: zero production Rust edits (`git diff origin/master -- src/` is empty), all 28 pre-existing core `LeanBwt` proofs untouched (`WordIET`, first-return, BWT inversion), all six tranche branches preserved untouched as git ancestors, no cost modelling, no Rust MIR verification, no performance experiments, no heavy CI (`ready` label), and no i9 workstation dispatch.

## 1. Preserving the six tranches and repairing PR #4132

PR #4132 (`research/lean-bzip2-cells-lanes-coop`) was missing its leading `Claim:` header in the PR body, causing `frontier / check` to fail. Prepended `Claim: explore--lean-bzip2-cells-lanes-coop` and confirmed `check`, `pre-commit (all files)`, `no-ai-attribution`, and `request` all passed on PR #4132 without touching its git commit (`2799b783390d6c1f68a1dd2d522e93f289b82487`).

Merged all six tranche heads via `--no-ff` onto `research/lean-bzip2-integrated` from `origin/master` (`b1ae85b5f`):
- #4132 (`2799b783390d6c1f68a1dd2d522e93f289b82487`): `LeanBwt.CellsLanes` (5 files, 3,497 lines, 106 theorems/lemmas)
- #4133 (`e52952eb1e1797b7f48c4639b8db3431db8af052`): `LeanBwt.Parallel` (6 files, 4,321 lines, 112 theorems/lemmas)
- #4134 (`41cb75bd7d8f63d2d8b937ee30c6f0a884a27f7c`): `LeanBwt.BackEnd` (7 files, 4,393 lines, 213 theorems/lemmas)
- #4135 (`3b112f47b49053dbc5f8f5ce4bb8f034e5c7f2e0`): `LeanBwt.FrontEnd` (5 files, 4,690 lines, 157 theorems/lemmas)
- #4136 (`3b48363b95d29ebe8f919c649c2fbd8a594a7aff`): `LeanBwt.Routes` (6 files, 3,746 lines, 107 theorems/lemmas)
- #4137 (`bcfe776e036a87fcffa8ce3f4ff48ddb54fd36a9`): `LeanBwt.Settlement` (5 files, 3,548 lines, 108 theorems/lemmas)

The only merge conflicts were additive import lines in `research/lean-bwt/LeanBwt.lean`, resolved by import union. The baseline six-tranche `lake build` passed cleanly (6,811/6,811 jobs).

## 2. Shared `LinearOrder UInt8` and unified 24-variant `ErrorKind`

Commit `5ee136433` factored two cross-tranche duplications into `LeanBwt/Bzip2/` (2 files, 117 lines):

- **`LeanBwt/Bzip2/Order.lean`**: single diamond-free `LeanBwt.Bzip2.instLinearOrderUInt8` reusing Lean core's `LE`, `LT`, `Min`, `Max`, `Ord`, and `Decidable*` instances. Removed the three duplicate instances from `BackEnd/BlockCompose.lean`, `Routes/Fallback.lean`, and `Settlement/IntervalRle.lean`. Verified in Lean with `import LeanBwt` that `(inferInstance : LinearOrder UInt8) = LeanBwt.Bzip2.instLinearOrderUInt8` by `rfl`.
- **`LeanBwt/Bzip2/Error.lean`**: zero-dependency canonical 24-variant `LeanBwt.Bzip2.ErrorKind` (matching `src/lib.rs:333-370` in exact order, including `io (kind msg : String)`) and `LeanBwt.Bzip2.DecodeError`. Updated `FrontEnd/Errors.lean`, `BackEnd/Error.lean`, and `Parallel/SpeculativeRecovery.lean` to use `abbrev` plus `namespace ErrorKind; export LeanBwt.Bzip2.ErrorKind (...); end ErrorKind`, preserving every prior signature and qualified constructor name definitionally.

## 3. Concrete seam bridges, oracle instantiation, and master theorem

Added `LeanBwt/EndToEnd.lean` and three modules under `LeanBwt/EndToEnd/` (4 files, 3,265 lines, 118 theorems/lemmas):

1. **`LeanBwt/EndToEnd/Bridge.lean`**:
   - Proves exact equality of all three MSB-first bit readers (`FrontEnd`, `BackEnd`, `Parallel`), stream-header parsers, byte alignment (`rfl`), and combined-CRC folding (`rfl`).
   - Proves `settlement_crc32_eq_backEnd_crc32Bitwise` (elementary `BitVec` proof, zero `bv_decide`), `settlement_unrleRef_eq_backEnd_unrle`, and `finishViaSettlement_eq_finishBlock`.
   - Instantiates `BackEnd.BodyParseOutcome` concretely via `parseFrontEndBody`, genuinely executing `FrontEnd.decodeInUseBitmap`, `readBits`, `decodeSelectorsRef`, `readAllTables`, `decodeGroupsRef`, and `decodeMtfRle2`. Proves `parseFrontEndBody_bounds` (`34 ≤ bodyBits ∧ pos4 + bodyBits ≤ 8 * data.length`) and exact forward agreement with `FrontEnd.decodeBlockToBwtInput` on blocks and EOS.
   - Defines computable `decodeBlockExecutable` (`Routes.walkPlain` + `BackEnd.finishBlock`), proves `decodeBlockExecutable_eq_decodeBlockFull`, constructs `concreteEngineFastPaths` (`concreteEngineFastPaths_sound`), and proves `decodeBlock_all_routes_eq` unifying `BackEnd.decodeBlockFull`, `decodeBlockExecutable`, every `Routes.ShippedRoute`, every `CellsLanes.ShippedEngine`, `Parallel.openInvertBWT`/`fallbackInvertBWT`, every `BackEnd.finishBlock*` finisher (`Sliced`, `Clmul`, `InPlaceTiled`, `CleanFastPath`), and `Settlement.PageSettlement` (`finishViaSettlement`).

2. **`LeanBwt/EndToEnd/Theorem.lean`**:
   - Concretely instantiates `Parallel.BlockOracle` as `concreteBlockOracle` (`BackEnd.parseBitstreamItem parseFrontEndBody` + `decodeBlockExecutable`), proving `strict_advance`, `endStream_implies_magic`, and `block_implies_magic`.
   - Proves `backEnd_decodeStreams_eq_parallel_seqDecode`: for all `data : List UInt8`, `BackEnd.decodeBzip2Streams parseFrontEndBody data = Parallel.seqDecode concreteBlockOracle data = decodeStreamsExecutable data`.
   - Defines `ValidBzip2Trace` and proves the exact bit-consumption equivalence `decodeBzip2Streams_ok_iff_exact_consumption` (`0 .. 8 * data.length`, zero trailing bytes).
   - Proves `mibz2_end_to_end_spec`, a single master theorem unifying all seven shipped entry-point contracts: (1) sequential `decode`, (2) exact bit consumption, (3) `decode_parallel` / `decode_parallel_direct`, (4) `decode_parallel_shaped` (`ReadyRing` + `wholeAssemble`, coupled directly to `mibz2Spec data`), (5) `decode_pooled` / `par_fused` (`pooledRecover`, `streamFallback`, and non-vacuous zero-fallback speculative acceptance via `PoolCoversValidTrace`), (6) `BzReader::parallel_in_memory` / `BzReader::seq` under arbitrary chunked `read(cap)` schedules, and (7) `decode_blocks` / `scan` (`decodeBlocksRange_single_span` + associative `combineCrcs`).
   - Proves `mibz2_malformed_input_spec` (`empty`, `notBz2`, valid empty stream, `truncated` overrun-first, `streamCrc`, `trailingData`, `decodeBlockRange_append`, `rangeOvershoot`) and `mibz2_single_block_roundtrip_spec`.

3. **`LeanBwt/EndToEnd/Witnesses.lean`**:
   - Pure kernel-checked witnesses (zero `native_decide`, zero `sorry`) on real `bz2.compress(..., compresslevel=1)` bytes: five single-stream archives (`"hello"`, `"banana"`, `"aaaaaaabbbbbbb"`, `"abracadabra"`, `""`), two concatenated archives (`bz2Hello ++ bz2Banana` and `bz2Empty ++ bz2Hello`), and nine malformed-input vectors (`empty`, `notBz2`, `truncated`, `badBlockMagic`, `randomised`, `streamCrc`, `trailingData`, `blockCrc`, post-MTF `badOrigPtr`).
   - Concrete speculative parallel witnesses on `bz2HelloBanana` (80 bytes / 640 bits): `Parallel.blockMagicsParallel bz2HelloBanana 2 = [32, 360]` by `rfl`, zero-fallback acceptance even with an injected adversarial false-positive candidate bit (`100`), partial-pool mid-stream fallback recovery, reversed out-of-order `ReadyRing` completions `[(1, banana), (0, hello)]`, chunked `BzReader` schedule `[3, 4, 4]`, and chunk-split `Settlement.settleChunks` on `"aaaa\x03bbbb\x03"` (`0xac066dd0`).
   - `witness_master_theorem_nonvacuous` discharges every hypothesis of `mibz2_end_to_end_spec` simultaneously on `bz2HelloBanana` and projects all seven clauses `(1)–(7)`.

## 4. Independent non-vacuity audit and fixes

An independent read-only audit inspected `LeanBwt/Bzip2/*`, `LeanBwt/EndToEnd/*`, and the refactored tranche files against `src/lib.rs`, `src/block.rs`, and `src/stream.rs`.

The audit confirmed zero `sorry`/non-standard axioms, unique `LinearOrder UInt8`, exact 24-variant `ErrorKind` coherence, and genuine `bz2.compress` execution, and caught three concrete defects that were fixed before final build:

1. **Vacuous zero-fallback clause `(5c)`**: `Parallel.SpecPool.IsCompleteFor` quantifies universally over all `level : Nat` simultaneously. Because `concreteBlockOracle` accepts any valid block at both `level` and `level + 1` (as `level` only bounds `maxBlockLen level = 100_000 * level`) while `pool.results : Nat → Option SpecDone` returns a single `level`, the auditor proved in Lean that `¬ pool.IsCompleteFor` for every pool on any archive containing a valid block. Replaced `(5c)` with trace-indexed `PoolCoversValidTrace` and `walkChain_accepted_of_poolCoversValidTrace` (leaving `Parallel/SpeculativeRecovery.lean` signatures intact), and discharged `PoolCoversValidTrace` concretely on `bz2HelloBanana` in `witness_master_theorem_nonvacuous`.
2. **Coupling of clause `(4)` and inclusion of clause `(7)`**: Coupled `decode_parallel_shaped` directly to `mibz2Spec data` via `houtcomes : Parallel.seqOutcomes outcomes = Parallel.seqDecodePrefix concreteBlockOracle data`, added `decode_blocks` / `scan` (`Parallel.decodeBlocksRange_single_span` + `combineCrcs_append_fold`) as clause `(7)` of `mibz2_end_to_end_spec`, and projected all seven clauses in `witness_master_theorem_nonvacuous`.
3. **Docstring accuracy**: Removed stale citations of `Settlement.spiralElimToWidth` from `Bridge.lean` and `Theorem.lean` module headers where only `Settlement.PageSettlement` (`settleChunks`/`resolveSettleOutcome`/`finishViaSettlement`) is directly bridged.

## 5. Verification summary

- **Full build**: `lake build` succeeded with **6,823/6,823 jobs**, **0 errors**, **0 new warnings** (only pre-existing `LeanBwt/Primitives/Catalogue.lean:61`).
- **Exhaustive axiom audit**: ran `Lean.collectAxioms` over every `thmInfo` constant in `LeanBwt.*` — **3,072 theorems checked, 0 non-standard axiom hits** (`propext`, `Classical.choice`, `Quot.sound` only). Zero `sorry`, `admit`, `axiom`, `native_decide`, `bv_decide`, `unsafe`, `opaque`, `partial`, `implemented_by`, or `@[extern` in code across all 40 new/modified files (27,577 lines, 921 new theorems/lemmas).
- **Lean documentation tests**: `python3 docs/scripts/test_build_lean_docs.py` passed 5/5.
- **Preservation**: `src/` diff empty; all 28 pre-existing core `LeanBwt` files untouched; all six PR heads (#4132–#4137) verified as git ancestors.

## 6. Explicit remaining boundaries

The full coverage matrix lives in `research/explorations/lean-bzip2-integrated/README.md`. The principal boundaries between the Lean specification and the shipped Rust crate are:
- **No Rust/LLVM translation validation**: Lean verifies the functional algorithm on `List UInt8`/`Nat`, not `unsafe` memory layout, SIMD intrinsics (`AVX2`/`NEON`/`PCLMULQDQ`/`PMULL`), or OS thread/atomic synchronization.
- **Two verified overrun-precedence edge cases**: (a) on a 15-byte truncated `randomised` block, `BackEnd/Stream.lean:249-262` eagerly reads `origPtr` before checking `rand` and yields `truncated` where `src/block.rs:571-575` (and `FrontEnd.decodeBlockToBwtInput`) reports `randomised`; (b) when EOF falls inside `in_use` group masks or initial Huffman code lengths, `parseFrontEndBody`'s pre-read cursor checks can surface `noSymbols`/`badCodeLength`/`badHuffmanCode` where `src/block.rs` + `src/stream.rs` reports `truncated`.
- **Fast-path wiring**: `parseFrontEndBody` calls reference `FrontEnd` routines (their fast-path LUT/`SymBuf`/`Runs` equivalences are proved separately in `LeanBwt.FrontEnd`), and `concreteEngineFastPaths` inhabits `CellsLanes.EngineFastPaths` via `walkPlain` (the `OpenCells`/`Cells` algebra is proved in `LeanBwt.CellsLanes`).
- **Runtime-only error variants and multi-epoch growth**: `blockTooLarge` (`MAX_ITEM = 64 MiB`), `cancelled`, `io`, and `internal` remain taxonomy-level variants not emitted by in-memory `mibz2Spec`; multi-epoch growth (`growToward`/`runEpochs`) is proved in `Parallel/Placement.lean` rather than threaded into `mibz2_end_to_end_spec`.
