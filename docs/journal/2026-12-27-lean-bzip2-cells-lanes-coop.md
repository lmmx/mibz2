# Lean 4 Formalisation of `Cells`/`LazyCells`, Open 4-Lane Slab Stitching, Cooperative Parallel Inversion, and Calling-Thread Dispatch

*27 December 2026. Disjoint Lean 4 (`v4.37.1`) formalisation tranche under `research/lean-bwt/LeanBwt/CellsLanes/`, built on top of `LeanBwt.BWT`, `LeanBwt.FirstReturn`, `LeanBwt.IET`, `LeanBwt.Elimination`, and `LeanBwt.Inversion` (base commit `b1ae85b5fc506e857441ca9871f6a59bf9b482ae`), auditing and formalising the shipped `Cells`/`LazyCells`/`CellsOwned`, Open 4-lane slab chase, `Cooperative` parallel counting-sort/walk, and calling-thread `SeqRouted` dispatch engines.*

## 1. Scope and Disjoint Partition

This tranche covers the mathematical description of four shipped BWT inversion engines and the calling-thread entry-point dispatcher that sit cleanly disjoint from the sibling formalisation tranches (`FrontEnd` bitstream/Huffman/MTF/RLE2, `BackEnd` RLE1/CRC/stream framing, `Parallel` speculative scan/placement/ordered output, `Routes` Open refusal/program tape/2-byte fallback, and `IntervalRle` interval-RLE dictionary edit/page settlement/spirals):

| Module | Audited Rust Sources | Key Theorems |
|---|---|---|
| `LeanBwt/CellsLanes/MultiLaneStitch.lean` | `src/bwt.rs` (`SegScratch::assemble`, `assemble_reversed_with`, `repeat_cycle`, `walk_back`), `src/open/lanes.rs` (tour core) | `repeatDoubling_eq_repeatTile`, `repeatDoubling_cycleSegWords_eq_walkWords`, `assembleForward_eq_walk`, `assembleForward_bwt`, `assembleReversed_eq_walk`, `assembleReversed_bwt`, `assembleTour_eq_tourReadout`, `assembleTour_bwt` |
| `LeanBwt/CellsLanes/OpenLanes.lean` | `src/open/lanes.rs` (`ANCHORS`, `SLAB`, `TAG`, `fits`, `anchor`, `Chase::flush`, `build_chunk_order`, `permute_in_place`, backward tail insertion, `repeat`), `src/open/mux.rs`, `src/open/checks.rs` | `openAnchor_injective`, `openAnchors_nodup`, `lanesFits_tag_roundtrip`, `flushBytes_spec`, `buildChunkOrder_perm`, `permuteInPlace_eq`, `backwardTailPass_spec`, `backwardTailPass_eq_assembleSegs`, `openLanesPipeline_eq_tourReadout`, `openLanesPipeline_bwt` |
| `LeanBwt/CellsLanes/CellsSlp.lean` | `src/cells.rs`, `src/cells_lazy.rs`, `src/cells_lazy_induce.rs`, `src/cells_w12.rs`, `src/cells_owned.rs` | `evalNode_rule`, `evalNode_append`, `findMarkPos_step`, `findMarkPos_append`, `cellsStart_eq_readout`, `cellsStep_commutes_wordIET`, `lazyPullTop_toCellsState`, `lazyPullBot_toCellsState`, `lazyStep_eq_eagerStep`, `copyWithin_matches`, `runCopyQueue_sound`, `runCopyQueue_eq_target`, `cellsCountsAdmit_implies_lazy`, `cellsWithFallback_eq_walk`, `cellsWithFallback_bwt` |
| `LeanBwt/CellsLanes/CoopAndDispatch.lean` | `src/coop.rs` (`edge`, `check_inputs`, `FusedBuild`, 16-byte SWAR, `RunsBuild`, `RoomWalk`), `src/bwt.rs::Cooperative`, `src/open.rs::SeqRouted`, `src/lib.rs` (`decode_block`, `decode_block_compact`, `decode_routed_block_compact`) | `coopEdge_mono`, `coopEdge_aligned`, `coopEdge_partition`, `fusedWindow_le_n`, `fusedWindow_disjoint`, `swar16_equal_iff`, `fusedBuild_allPassed_telescoping`, `lf_val_eq_bucketStart_add_rangeCount`, `fusedBuild_allPassed_eq_psi`, `pieceEdge_mono`, `runsBuild_allPassed_eq_lf`, `cooperative_eq_walk`, `cooperative_bwt`, `symOpenCompact_eq_symOpen`, `dispatchBlock_badOrigPtr_iff`, `dispatchBlock_eq_canonical`, `dispatchBlock_bwt` |
| `LeanBwt/CellsLanes.lean` | Umbrella re-export | Imports all four submodules cleanly without modifying any existing `LeanBwt` proof file. |

---

## 2. Mathematical Highlights

### 2.1 Unified Multi-Lane Stitching and Corrupt-Column Parity (`MultiLaneStitch.lean`)

Every multi-lane engine in `mibz2` (`Segmented`, `Cooperative` forward/backward, and `open/lanes.rs`) decomposes a permutation orbit into first-return excursions between anchor rows and tiles the closed cycle word via exponential doubling (`take = min(have, n - have)`).

- **`repeatDoubling_eq_repeatTile`** proves that exponential doubling produces the exact periodic tiling `i ↦ w[i % w.length]` for any non-empty `w`.
- **`assembleReversed_eq_walk`** resolves a subtle corrupt-input property in `src/bwt.rs:930-949, 1017-1066`: walking `LF` backward from `origPtr` and stopping when the first-return anchor cycle closes at length `m` produces the reversed cycle word of `origPtr` (even on arbitrary non-BWT columns where `m ∤ n`). Reversing that cycle word and applying `repeat_cycle` (`repeatDoubling n`) equals the forward `Ψ`-walk byte-for-byte on **every** arbitrary column `(L, origPtr)`, ensuring corrupt blocks behave identically across forward and backward engines.

### 2.2 Open 4-Lane Slab-Permuted Chase (`OpenLanes.lean`)

`src/open/lanes.rs` executes four interleaved retained-prefix chases into a single pre-sized output buffer without per-lane heap buffers:

1. **Anchors and tagging**: `openAnchor_injective` proves that `(mark + k * m / 16) % m` produces 16 pairwise distinct rows for all `m ≥ 16` (including all `m ≥ MIN_ROWS = 256`). `lanesFits_tag_roundtrip` proves bit-31 `TAG` never collides with narrow edges `code * 2^bits + next` when `words * 2^bits < 2^31`.
2. **Interleaved slab flushing and in-place permutation**: `flushBytes_spec` tracks exact `SLAB`-byte flushes into `out` and trailing `< SLAB` tails; `buildChunkOrder_perm` proves the flattened cycle chunk order is a bijection `Equiv.Perm (Fin totalChunks)`; `permuteInPlace_eq` proves the cycle-following permutation loop with one scratch slab writes `buf'[i] = buf[σ i]` for every chunk `i`.
3. **Backward no-clobber tail insertion**: `backwardTailPass_spec` proves by structural induction that walking segments in reverse cycle order maintains `src ≤ dst` at every step (the slack `dst - src` equals the sum of remaining prefix tail lengths), so unread prefix chunks are never clobbered while shifting chunks right and inserting tails.
4. **End-to-end composition**: `openLanesPipeline_eq_tourReadout` and `openLanesPipeline_bwt` compose the entire pipeline (including the `bad`-flag fallback to `tourReadout`) with `LeanBwt.Inversion.tourReadout_eq_walk` and `LeanBwt.bwtLast_iterate_psi_origPtr`.

### 2.3 SLP-Backed `Cells`, `LazyCells`, `LazyCellsW12`, and `CellsOwned` (`CellsSlp.lean`)

- **Acyclic SLP semantics and bisimulation**: `evalNode_rule`, `evalNode_append`, and `cellsStep_commutes_wordIET` prove that `CellsState.step` (inline `small` words up to 16 unmarked bytes; binary `rule` appends otherwise) preserves grammar acyclicity and commutes step-for-step with `LeanBwt.WordIET.step`.
- **Lazy stream equivalence**: `lazyPullTop_toCellsState`, `lazyPullBot_toCellsState`, and `lazyStep_eq_eagerStep` prove that `LazyCells` / `LazyCellsW12`'s on-demand front materialisation (`topStream ++ liveTop`, `botStream ++ liveBot`) is observationally identical to eager `CellsState.step`.
- **`SHIFT = 1` rotation and copy-queue writers**: `findMarkPos_step` / `findMarkPos_append` formalise Pass 1's marked-spine descent; `cellsStart_eq_readout` proves that rotating the closed orbit word `w` of length `p` to `start = (j + 1) % p` matches `LeanBwt.Inversion.readout`'s `(p - r) % p` via `r = p - 1 - j`; `runCopyQueue_sound` and `runCopyQueue_eq_target` verify topologically scheduled leaf-and-copy queues (`write_cells` and `write_owned` / `owned_copies`).
- **Admission and refusal cascade**: `cellsCountsAdmit_implies_lazy` proves `r/n < 0.10 ⇒ r/n < 0.15`; `cellsWithFallback_eq_walk` / `cellsWithFallback_bwt` prove refusal-safe cascade into `Segmented`.

### 2.4 Self-Certifying Cooperative Parallel Sort and Entry-Point Dispatch (`CoopAndDispatch.lean`)

- **Parallel write non-aliasing**: `coopEdge_partition` proves `edge(n, k, stride, j)` uniquely partitions `[0, n)` at checkpoint multiples; `fusedWindow_le_n` and `fusedWindow_disjoint` prove that all `(share, byte)` write windows lie inside `[0, n)` and are pairwise disjoint — directly formalising the data-race freedom invariant at `src/coop.rs:639-642`.
- **16-byte SWAR equivalence**: `swar16_equal_iff` proves on `BitVec 64` that `a == b ∧ a == a.rotateLeft 8` holds iff all 16 bytes are identical.
- **Self-certifying end-check**: `fusedBuild_allPassed_telescoping` and `fusedBuild_allPassed_eq_psi` prove the core safety argument of `src/coop.rs:481-486, 680-704` without assuming caller-supplied checkpoints or counts are honest: if `check_inputs` accepts and all `k` shares finish with `ftab == lim`, telescoping forces every checkpoint and global count to equal the true prefix histogram of `L`, and the schedule-independent union of writes equals `Ψ = Tuple.sort L` at every slot `s : Fin n`.
- **Parallel LF fill and `Cooperative<K>`**: `runsBuild_allPassed_eq_lf` proves the dual telescoping theorem for `RunsBuild`; `cooperative_eq_walk` / `cooperative_bwt` compose forward, backward (`repeat_cycle`), and `Segmented` fallback paths.
- **Calling-thread dispatch and malformed-input semantics**: `symOpenCompact_eq_symOpen` verifies implicit-EOB parity; `dispatchBlock_badOrigPtr_iff` proves uniform `BadOrigPtr` iff `L.length ≤ origPtr` (including `n = 0`); `dispatchBlock_eq_canonical` and `dispatchBlock_bwt` prove all calling-thread routes (`SeqRouted`, `OpenCells`, `Cells`, `LazyCells`, `Cooperative`, `Segmented`) match `canonicalBwtInverse` on arbitrary columns and recover `.ok (List.ofFn t)` on BWT blocks.

---

## 3. Verification and Coverage Summary

See `research/explorations/lean-bzip2-cells-lanes-coop/README.md` for the full stage-by-stage audit and theorem-vs-assumption coverage matrix.

- **Lean build:** `lake build` in `research/lean-bwt/` (Lean `v4.37.1`) completed cleanly in 2,049 jobs (`LeanBwt.CellsLanes` and all 4 submodules: 3,497 lines, 106 theorems, 0 errors, 0 warnings, 0 `sorry`).
- **Standard axioms & runtime checks:** `python3 research/explorations/lean-bzip2-cells-lanes-coop/verify_cells_lanes_coop.py` passed (`OK: 55/55 theorems verified (standard Lean axioms only) + runtime checks passed.`), confirming only `propext`, `Classical.choice`, and `Quot.sound`.
- **Lean docs discovery & Python lint:** `python3 docs/scripts/test_build_lean_docs.py` passed (5/5 tests); `ruff check` and `ruff format --check` passed cleanly.
- **Preservation & scope invariants:** all existing `research/lean-bwt` proofs preserved untouched (only 1 export line appended to `LeanBwt.lean`); zero `src/` modifications; zero heavy CI or i9 workstation dispatch.

