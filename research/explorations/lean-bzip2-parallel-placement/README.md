# Parallel Block Scanning, Speculative Recovery, Deferred Exact-Length Placement, and Ordered Output in Lean 4

- **Investigation:** `explore--lean-bzip2-parallel-placement`
- **Base commit audited:** `b1ae85b5fc506e857441ca9871f6a59bf9b482ae` (`master`, 27 December 2026)
- **Mechanisms:** `lean-speculative-block-scan-recovery`, `lean-deferred-exact-length-placement`, `lean-parallel-ordered-output`
- **Lean 4 modules:** `research/lean-bwt/LeanBwt/Parallel.lean`, `LeanBwt/Parallel/{MagicScan,SpeculativeRecovery,Placement,OrderedOutput,EndToEnd}.lean` (re-exported from `LeanBwt.lean`)
- **Production `src/` changes:** none (pure Lean 4 formalization and audit)

## 1. Scope and Disjoint Decomposition

This investigation formalizes the parallel orchestration, speculative scanning and recovery, deferred exact-length output placement, ordered delivery, and Open-vs-fallback BWT route composition of `mibz2` in Lean 4 (4.37.1, Lake 5.0.0), retaining every existing theorem in `research/lean-bwt` untouched.

Single-block decoding is factored behind an explicit mathematical interface [`BlockOracle`](../../lean-bwt/LeanBwt/Parallel/SpeculativeRecovery.lean):
- `parseAndDecode : List UInt8 → ℕ → ℕ → Except ErrorKind StreamItem`
- `strict_advance`: every `.ok (.endStream _ endBit)` or `.ok (.block endBit _ _)` strictly advances the bit cursor (`bit < endBit ∧ endBit ≤ 8 * data.length`)
- `endStream_implies_magic`: every `.ok (.endStream ..)` implies `read48 data bit = some END_MAGIC`
- `block_implies_magic`: every `.ok (.block ..)` implies `read48 data bit = some BLOCK_MAGIC`

This keeps the parallel layer 100% disjoint from sibling Lean obligations (bitstream/Huffman/MTF/RLE2 front-end, BWT inversion/Cells/Lanes/Coop/interval-RLE/settlement, and RLE1/CRC32/stream-framing back-end), while providing an exact plug-in target: once those tranches discharge `BlockOracle`, every end-to-end parallel theorem in `LeanBwt.Parallel.EndToEnd` instantiates directly without modifying a single line of the parallel proofs.

## 2. Line-by-Line Audit of Shipped Parallel Entry Points and Stages

Every parallel stage and public entry point in `src/` at `b1ae85b5f` was audited before formalization:

| Shipped Rust source | Mechanism audited | Lean model & theorem(s) |
|---|---|---|
| `src/pooled.rs:42-215` | `read48`, `PATTERNS` (24-bit), `BITSET`, `last_probe`, `find_blocks_scalar`, `block_magics`, `header_level` | `MagicScan.lean`: `read48`, `read48Word_eq_read48`, `findBlocksStripe_eq_reference`, `blockMagicsParallel_eq_reference`, `headerLevel_eq_parseStreamHeader` |
| `src/magic_avx2.rs:1-154` | Stride-2 16-pattern 3-byte nibble bloom (`PATTERNS_16`, `LO_MASKS`/`HI_MASKS`), `confirm16_stripe` with `if bit_q < d { continue }` guard, canonical `q4` ownership (`LeanBwt.HillClimbCounts.i1bQ4`) | `MagicScan.lean`: `read48_matches_pat16`, `bloomAvx2_no_false_negatives`, `q2WindowBits`, `findBlocksStride2_eq_scalar`, `sampleMagic_stride2_and_ref_eq` |
| `src/pooled/par_fused.rs:344-616` | `candidates` with `MAX_BLOCKS` cap, `Walk::try_next`, `stream_fallback` skipping `delivered` bytes | `MagicScan.lean`: `boundedCandidates_sound`; `SpeculativeRecovery.lean`: `walkChainAux_sound`, `walkChain_fellBack_prefix`, `streamFallback_eq_seqDecodePrefix` |
| `src/pooled.rs:478-900` | `Walk::next` (skipping embedded false-positive magics), `chain`, `pooled`, `decode_pooled`, `decode_pooled_into` | `SpeculativeRecovery.lean`: `walkChain_accepted_eq_seq`, `pooledRecover_eq_seqDecode`, `complete_pool_accepts_without_fallback`, `blockMagicsParallel_supplies_complete_cands` |
| `src/placed/contiguous.rs:89-653` | `Decoder::plan`, `Buffer::finish`, `valid` (strict chain gate rejecting any false-positive candidate), `attempt`, `recover` | `Placement.lean`: `writeSlice_comm_of_disjoint`, `applyWrites_perm`, `deferred_placement_any_order_eq_concat`, `contiguousValid_sound`, `contiguousRecover_eq_seqDecode` |
| `src/placed/contiguous/budget.rs:106-195` | `grow_toward` halving retry, `reserve_past`, multi-epoch rebinding | `Placement.lean`: `growToward_sound`, `growToward_complete_of_antitone`, `reservePast_length`, `reservePast_take`, `epoch_step_preserves_prefix`, `runEpochs_eq_concat` |
| `src/whole.rs:101-271` | `Shape`, `assemble`, `fill_epoch` piece carving, `unsafe { out.set_len(len + n) }` safety invariant | `Placement.lean`: `carveEpochAux_spec`, `wholeAssemble_eq_concat`, `wholeAssemble_blocks_eq_flatten` |
| `src/placed.rs:69-200` | `RingLen`, `State::advance`, `Ring::pieces` page-aligned slicing | `Placement.lean`: `frontierOffset_all_resolved`, `ringPieces_sum_eq_len` |
| `src/parallel.rs:90-260, 985-1240, 1584-1660` | `Ready` ring + overflow map (`over` stays empty within window), `StreamDecoder::advance`/`read`/`read_block`, scanner error placement at `st.issued` | `OrderedOutput.lean`: `ReadyRing.remove_spec`, `ReadyRing.insert_spec`, `ReadyRing.over_empty_within_window`, `drainReady_any_perm_eq_seq`, `sticky_error_after_failure`, `runReadSchedule_conservation` |
| `src/read.rs:86-106, 501-767` | `BzReader` (`Seq`/`Par`/`Pool`), `PoolRead::hand_over`, `Read::read`, `BufRead::fill_buf`/`consume`, `scan`/`BlockSpan` | `OrderedOutput.lean`: `drainReader_to_completion_eq`, `decodeBlocksRange_single_span`; `EndToEnd.lean`: `bzreader_parallel_in_memory_eq_sequential` |
| `src/stream.rs:1-353`, `src/lib.rs:333-417, 1509-1565` | 24-variant `ErrorKind`, `Error { kind, block, bit }`, `Scanner` multi-stream framing, `alignByte`, `combine` (`rotl32`), `decode_blocks`, `decode_parallel`, `decode_parallel_direct`, `decode_parallel_shaped` | `SpeculativeRecovery.lean`: `ErrorKind`, `BzError`, `seqDecodePrefix`, `seqDecode`; `OrderedOutput.lean`: `combineCrcs_append_fold`; `EndToEnd.lean`: `decode_parallel_direct_eq_sequential`, `decode_parallel_shaped_eq_sequential`, `decode_pooled_and_par_fused_eq_sequential` |
| `src/open.rs`, `src/bwt.rs`, `LeanBwt/Inversion.lean` | Open partial `WordIET` elimination (`elimToPrefix` + `tourReadout`) vs forward `Ψ`-walk fallback | `EndToEnd.lean`: `openInvertBWT_eq_fallbackInvertBWT`, `routedInvertBWT_eq_fallback`, `routedInvertBWT_bwt`, `routedInvertBWT_bytes` |

### Key Semantic Findings from the Audit

1. **Necessity of the `q2 = 2` guard (`src/magic_avx2.rs:37`)**: In `confirm16_stripe`, the 16-pattern shifted window spans `d ∈ [8, 23]` bits before `8 * q2`. At `q2 = 2` (`bit_q = 16`), `bit_q < d` holds for `d ∈ 17..23`, so the explicit `if bit_q < d { continue }` guard is mathematically required to prevent subtraction underflow and spurious candidate hits. Formalized in `q2WindowBits` and proved exact in `findBlocksStride2_eq_scalar`.
2. **False-positive handling asymmetry (`pooled::Walk` vs `placed::contiguous::valid`)**: `src/pooled.rs` and `src/pooled/par_fused.rs` walk by cursor `bit`, skipping any false-positive `BLOCK_MAGIC` embedded inside a block's payload (`complete_pool_accepts_without_fallback` proves zero fallback even with arbitrary false positives; witnessed concretely by `witness_concat_false_positive` with literal `"1AY&SY"` inside block 0). In contrast, `src/placed/contiguous.rs:414-458` (`valid`) requires `bits[next] = bit` and `next = bits.len()`, rejecting any candidate list containing a false positive and falling back via `contiguousRecover`. Both routes preserve exact `seqDecode` semantics (`pooledRecover_eq_seqDecode`, `contiguousRecover_eq_seqDecode`).
3. **Unreachability of short-fallback errors (`src/read.rs:95`, `src/pooled/par_fused.rs:600`)**: Both streaming fallback paths emit `delivered` bytes from the speculative walk and skip `delivered` bytes from the sequential fallback, returning an internal error if the fallback stream ends early. `walkChain_fellBack_prefix` proves that `pfx.flatten` is always an exact byte prefix of `(seqDecodePrefix O data).1.flatten`, making those error guards mathematically unreachable for any sound pool.
4. **Gapless initialization invariant for `unsafe { out.set_len(len + n) }` (`src/whole.rs:153`)**: `carveEpochAux_spec` proves that each epoch of `fill_epoch` carves pairwise-disjoint pieces forming a contiguous `prefixWritesAux 0` covering `[0, endPos)` with `endPos ≤ cap` and zero unwritten gaps, and `wholeAssemble_eq_concat` proves multi-epoch reassembly produces `blocks.flatten` verbatim regardless of piece size, initial capacity, or empty blocks.
5. **Overflow-free window invariant for `Ready` (`src/parallel.rs:98-100`)**: `ReadyRing.remove_spec` and `ReadyRing.insert_spec` prove `ReadyRing` refines an exact finite map `ℕ → Option BlockRes` under arbitrary out-of-order schedules, while `ReadyRing.over_empty_within_window` proves `over` stays empty whenever all active keys lie in `[taken, taken + ring.length)`.

## 3. Coverage Matrix: Kernel-Checked Theorems vs Abstract / Runtime Assumptions

| Layer / Obligation | Kernel-Checked Mathematical Theorem(s) | Abstract / Runtime Assumptions Outside This Module |
|---|---|---|
| **48-bit magic extraction & SIMD/parallel scan** | `read48Word_eq_read48`, `read48_matches_pat16`, `bloomAvx2_no_false_negatives`, `read48_matches_pat24`, `findBlocksStripe_eq_reference`, `blockMagicsParallel_eq_reference`, `findBlocksStride2_eq_scalar`, `boundedCandidates_sound`, `headerLevel_eq_parseStreamHeader`, `sampleMagic_stride2_and_ref_eq` | Rust x86-64 AVX2 intrinsic lowering (`_mm256_shuffle_epi8`, `_mm256_movemask_epi8`, `u64::from_be_bytes`) and SIMD alignment/bounds checks match `bloomAvx2` / `packBE8` / `confirm16At`. |
| **Multi-stream framing, speculative walk & recovery** | `parseStreamHeader_some_bounds`, `walkChainAux_sound`, `walkChain_accepted_eq_seq`, `walkChain_fellBack_prefix`, `pooledRecover_eq_seqDecode`, `streamFallback_eq_seqDecodePrefix`, `complete_pool_accepts_without_fallback`, `blockMagicsParallel_supplies_complete_cands` | Single-item decoder satisfies `BlockOracle` (discharged by sibling FrontEnd + Inversion + BackEnd modules). Rust worker panic catching (`std::panic::catch_unwind`) and cancellation map failed candidates to `pool.results bit = none`. |
| **Deferred exact-length & budgeted contiguous placement** | `writeSlice_comm_of_disjoint`, `applyWrites_perm`, `deferred_placement_any_order_eq_concat`, `contiguousValid_sound`, `contiguousRecover_eq_seqDecode`, `growToward_sound`, `growToward_complete_of_antitone`, `reservePast_length`, `reservePast_take`, `epoch_step_preserves_prefix`, `runEpochs_eq_concat` | OS virtual memory (`demand_zero` `mmap`/`mremap`), Rust `unsafe` disjoint raw-pointer writes across threads, and `rayon`/thread join happens-before visibility realize functional `applyWrites` + `reservePast`. |
| **Whole-output piece carving & paged ring** | `carveEpochAux_spec`, `wholeAssemble_eq_concat`, `wholeAssemble_blocks_eq_flatten`, `frontierOffset_all_resolved`, `ringPieces_sum_eq_len` | Copier threads join before `unsafe { out.set_len(len + n) }` executes; ring page recycling respects consumer watermark (`src/placed.rs`). |
| **Ordered reorder buffer, first-error & chunked reader** | `ReadyRing.remove_spec`, `ReadyRing.insert_spec`, `ReadyRing.over_empty_within_window`, `insertAll_spec`, `drainReady_any_perm_eq_seq`, `sticky_error_after_failure`, `readStep_invariant`, `runReadSchedule_conservation`, `drainReader_to_completion_eq`, `decodeBlocksRange_single_span`, `combineCrcs_append_fold` | Mutex/condvar synchronization in `StreamDecoder` serializes `Ready` operations and places scanner errors at `st.issued`; underlying `std::io::Read` delivers deterministic bytes without mid-stream mutation. |
| **Open vs fallback BWT inversion routing** | `openInvertBWT_eq_fallbackInvertBWT`, `routedInvertBWT_eq_fallback`, `routedInvertBWT_bwt`, `routedInvertBWT_bytes` (composed directly on existing `LeanBwt.Inversion.elimToPrefix_spec` & `tourReadout_eq_walk`) | Lower-level Rust Open implementations (Cells/Lanes/Coop/interval-RLE/settlement) refine `elimToPrefix` + `tourReadout` (addressed by sibling Lean investigations `explore--lean-bzip2-inversion-routes`, `explore--lean-bzip2-cells-lanes-coop`, `explore--lean-bzip2-interval-rle-settlement`). |
| **Unified public entry points & concrete witnesses** | `decode_parallel_direct_eq_sequential`, `decode_parallel_shaped_eq_sequential`, `decode_pooled_and_par_fused_eq_sequential`, `bzreader_parallel_in_memory_eq_sequential`, `witness_concat_false_positive`, `witness_malformed_parity`, `witness_out_of_order_first_error_and_chunks`, `witness_whole_and_growToward` | Composition with real bzip2 bitstream/Huffman/MTF/RLE2/RLE1/CRC32 `BlockOracle` instance (`explore--lean-bzip2-frontend` + `explore--lean-bzip2-backend`); Rust compiler / LLVM / hardware faithfulness (explicitly out of scope; no Rust MIR verification). |

## 4. Verification & Axiom Audit

All commands run in `research/lean-bwt`:

1. **Full library build** (`lake build LeanBwt`):
   - `Build completed successfully (1903 jobs).`
   - Zero errors and zero warnings across all 6 new files (`4,340` lines total).
   - All existing `LeanBwt` modules preserved unchanged and passing.
2. **Forbidden construct check**:
   - `grep -rnE '\b(sorry|admit|axiom|native_decide|unsafe|implemented_by)\b' LeanBwt/Parallel/ LeanBwt/Parallel.lean` returns zero proof/code hits (only two doc comments quoting `src/whole.rs:153`).
3. **Standard Lean axioms only (`#print axioms`)**:
   - All 49 exported theorems audited via `lake env lean --stdin`; every theorem depends exclusively on `[propext, Classical.choice, Quot.sound]` (or `[propext, Quot.sound]` for `sticky_error_after_failure`). Zero `sorryAx`, zero `Lean.ofReduceBool`, zero custom axioms.
