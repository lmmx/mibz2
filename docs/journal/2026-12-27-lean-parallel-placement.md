# 2026-12-27: Lean 4 formalization of parallel block scanning, speculative recovery, deferred exact-length placement, and ordered output

- **Investigation:** `explore--lean-bzip2-parallel-placement`
- **Audited base:** `b1ae85b5fc506e857441ca9871f6a59bf9b482ae` (`master`)
- **Lean package:** `research/lean-bwt` (`LeanBwt.Parallel`, exported from `LeanBwt.lean`)
- **Record:** `research/explorations/lean-bzip2-parallel-placement/README.md` and `findings.tsv`

## Summary

We audited every parallel orchestration stage and public entry point of `mibz2` (`src/magic_avx2.rs`, `src/pooled.rs`, `src/pooled/par_fused.rs`, `src/placed.rs`, `src/placed/contiguous.rs`, `src/placed/contiguous/budget.rs`, `src/whole.rs`, `src/parallel.rs`, `src/read.rs`, `src/stream.rs`, `src/lib.rs`) and formalized the complete parallel execution layer in five Lean 4 modules (4,340 lines, 49 audited top-level theorems) with zero `sorry`, zero custom axioms, zero warnings, and zero changes to `src/` or existing `LeanBwt` proofs.

## Tranches Completed

1. **Tranche 1 — Bit-accurate 48-bit magic scanning & AVX2 bloom (`LeanBwt/Parallel/MagicScan.lean`, 1,120 lines):**
   - Formalized big-endian bit/word extraction (`readBitsNat`, `read48`, `packBE8`, `read48Word`), proving `read48Word_eq_read48`.
   - Proved the 16-pattern 3-byte AVX2 nibble bloom (`bloomAvx2`) has zero false negatives (`read48_matches_pat16`, `bloomAvx2_no_false_negatives`) and the scalar 24-bit bitset filter has zero false negatives (`read48_matches_pat24`).
   - Reused existing `LeanBwt.HillClimbCounts.i1b_q2_covers_and_q4_matches` and `i1b_stripe_filter_iff` to prove exact set and list equality across brute-force scanning (`referenceBitScan`), parallel stripe scanning (`blockMagicsParallel`), and stride-2 AVX2 confirmation (`findBlocksStride2_eq_scalar`, `blockMagicsParallel_eq_reference`).
   - Audited and formalized the `q2 = 2` boundary guard (`if bit_q < d { continue }` at `src/magic_avx2.rs:37`), proving it is necessary for `d ∈ 17..23` (`q2WindowBits`).
   - Proved `boundedCandidates_sound` (`MAX_BLOCKS` guard) and `guessLevels_length`, plus kernel-checked concrete witnesses (`sampleMagic_stride2_and_ref_eq`).

2. **Tranche 2 — Multi-stream reference, speculative chain walk & recovery (`LeanBwt/Parallel/SpeculativeRecovery.lean`, 593 lines):**
   - Formalized the full 24-variant `ErrorKind` and located `BzError { kind, block, bit }` (`src/lib.rs:333-417`), stream header parsing (`parseStreamHeader`, `headerLevel_eq_parseStreamHeader`), `alignByte`, `combineStep`/`combineCrcs`, and sequential multi-stream decoding (`seqDecodePrefix`, `seqDecode`) parametric over a clean `BlockOracle` contract.
   - Proved `walkChainAux_sound`, `walkChain_accepted_eq_seq`, and `walkChain_fellBack_prefix`: any speculative walk prefix delivered before fallback is an exact block and byte prefix of `seqDecodePrefix`, proving the short-fallback error branches at `src/read.rs:95` and `src/pooled/par_fused.rs:600` mathematically unreachable.
   - Proved `pooledRecover_eq_seqDecode` (exact bytes and exact `ErrorKind`/`block`/`bit` parity), `streamFallback_eq_seqDecodePrefix`, and zero-fallback completeness on valid single- or multi-stream inputs even with arbitrary false-positive magics inside payloads (`complete_pool_accepts_without_fallback`, `blockMagicsParallel_supplies_complete_cands`).

3. **Tranche 3 — Deferred exact-length placement, budgeted growth, `whole::assemble`, and paged ring (`LeanBwt/Parallel/Placement.lean`, 854 lines):**
   - Proved pairwise-disjoint slice writes commute (`writeSlice_comm_of_disjoint`) and produce identical buffers under **any worker completion permutation** (`applyWrites_perm`, `deferred_placement_any_order_eq_concat`).
   - Modeled `placed::contiguous::valid` and proved `contiguousValid_sound` and `contiguousRecover_eq_seqDecode`, capturing the exact false-positive rejection asymmetry relative to `pooled::Walk`.
   - Proved `growToward_sound`, `growToward_complete_of_antitone` (halving retry fails iff `want` itself cannot be reserved), `reservePast` prefix preservation, and multi-epoch rebinding equivalence (`runEpochs_eq_concat`).
   - Proved `carveEpochAux_spec` (the gapless full-initialization invariant justifying `unsafe { out.set_len(len + n) }` at `src/whole.rs:153`) and `wholeAssemble_eq_concat`.
   - Proved paged ring frontier offset and page-bounded piece partition invariants (`frontierOffset_all_resolved`, `ringPieces_sum_eq_len`).

4. **Tranche 4 — Ordered reorder buffer (`Ready`), first-error-in-stream-order, chunked `BzReader`, and `scan`/`decode_blocks` (`LeanBwt/Parallel/OrderedOutput.lean`, 1,171 lines):**
   - Modeled `ReadyRing` (fixed ring + overflow map + `len`/`bytes` accounting) and proved exact finite-map refinement under arbitrary out-of-order insertions/removals (`ReadyRing.remove_spec`, `ReadyRing.insert_spec`), plus the window collision-freedom theorem (`ReadyRing.over_empty_within_window`: `over = []` whenever keys lie in `[taken, taken + ring.length)`).
   - Proved `drainReady_any_perm_eq_seq`: draining outcomes inserted in any worker completion permutation emits every valid block before the earliest failing index and surfaces the exact earliest error.
   - Modeled `ReaderState` / `readStep` / `runReadSchedule` and proved sticky error preservation (`sticky_error_after_failure`), byte conservation across arbitrary caller buffer schedules (`runReadSchedule_conservation`), and completion equivalence (`drainReader_to_completion_eq`).
   - Modeled `BlockSpan` / `decodeBlocksRange` and proved `decodeBlocksRange_single_span` and `combineCrcs_append_fold`.

5. **Tranche 5 — Composition with `LeanBwt.Inversion`, unified entry-point theorems & executable witnesses (`LeanBwt/Parallel/EndToEnd.lean`, 584 lines):**
   - Composed existing `LeanBwt.Inversion.elimToPrefix_spec` and `tourReadout_eq_walk` into `openInvertBWT_eq_fallbackInvertBWT`, `routedInvertBWT_eq_fallback`, `routedInvertBWT_bwt`, and `routedInvertBWT_bytes` (`α = Fin 256`), showing any per-block Open-vs-fallback routing decision preserves exact pre-RLE1 bytes.
   - Proved unified end-to-end equivalence theorems for every parallel entry point: `decode_parallel_direct_eq_sequential`, `decode_parallel_shaped_eq_sequential`, `decode_pooled_and_par_fused_eq_sequential`, and `bzreader_parallel_in_memory_eq_sequential`.
   - Built a concrete kernel-verified `toyOracle` and proved four executable differential witnesses (`witness_concat_false_positive`, `witness_malformed_parity`, `witness_out_of_order_first_error_and_chunks`, `witness_whole_and_growToward`).

## Verification

- `lake build LeanBwt` passes cleanly (`1903/1903` jobs), with zero errors and zero warnings across all `LeanBwt.Parallel` modules.
- `#print axioms` audited across all 49 exported theorems: only standard Lean axioms (`propext`, `Classical.choice`, `Quot.sound`). Zero `sorryAx`, zero `native_decide`, zero custom axioms.
- Full theorem-vs-assumption coverage matrix is recorded in `research/explorations/lean-bzip2-parallel-placement/README.md`.

## Integration Seam

Sibling Lean investigations (`explore--lean-bzip2-frontend`, `explore--lean-bzip2-inversion-routes`, `explore--lean-bzip2-cells-lanes-coop`, `explore--lean-bzip2-interval-rle-settlement`, `explore--lean-bzip2-backend`) can plug directly into `LeanBwt.Parallel.BlockOracle` to obtain an end-to-end bitstream-to-verified-output theorem across sequential and all parallel entry points without modifying any theorem in `LeanBwt.Parallel`.
