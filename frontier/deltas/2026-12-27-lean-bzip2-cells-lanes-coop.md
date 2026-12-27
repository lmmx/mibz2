claim: explore--lean-bzip2-cells-lanes-coop
by: antigravity
outcome: done
evidence: branch research/lean-bzip2-cells-lanes-coop; docs/journal/2026-12-27-lean-bzip2-cells-lanes-coop.md; research/explorations/lean-bzip2-cells-lanes-coop/{README.md,verify_cells_lanes_coop.py}; research/lean-bwt/LeanBwt/CellsLanes.lean; research/lean-bwt/LeanBwt/CellsLanes/{MultiLaneStitch,OpenLanes,CellsSlp,CoopAndDispatch}.lean

# Lean 4 formalisation of Cells/LazyCells, Open 4-lane slab stitching, Cooperative parallel sort/walk, and calling-thread dispatch

Disjoint mathematical formalisation tranche within the full-decoder Lean 4 effort (base `origin/master` `b1ae85b5fc506e857441ca9871f6a59bf9b482ae`), preserving all existing `research/lean-bwt` proofs untouched with zero `src/` changes, zero heavy CI dispatch, and zero i9 workstation dispatch.

## What was proved (3,497 lines, 106 theorems, 0 errors, 0 warnings, 0 sorry, 55/55 standard Lean axioms verified)

- **Multi-lane first-return stitching (`MultiLaneStitch.lean`, 30 theorems):** exponential doubling equivalence (`repeatDoubling_eq_repeatTile`), forward `Ψ`-segment assembly (`assembleForward_eq_walk` / `assembleForward_bwt`), backward `LF`-segment assembly + `repeat_cycle` exact equality with forward `Ψ`-walk on arbitrary non-BWT columns (`assembleReversed_eq_walk` / `assembleReversed_bwt`), and retained-prefix word tour stitching (`assembleTour_eq_tourReadout` / `assembleTour_bwt`).
- **Open 4-lane slab-permuted chase (`OpenLanes.lean`, 21 theorems, auditing `src/open/lanes.rs`, `src/open/mux.rs`, `src/open/checks.rs`):** 16-anchor pairwise distinctness (`openAnchor_injective`), bit-31 `TAG` non-interference (`lanesFits_tag_roundtrip`), interleaved `4 KiB` slab flushing (`flushBytes_spec`), `build_chunk_order` bijection (`buildChunkOrder_perm`), cycle-following in-place chunk permutation (`permuteInPlace_eq`), backward right-shift + tail insertion with `dst >= src` no-clobber (`backwardTailPass_spec`), and end-to-end `openLanesPipeline_eq_tourReadout` / `openLanesPipeline_bwt`.
- **SLP-backed `Cells`, `LazyCells`, `LazyCellsW12`, `CellsOwned` (`CellsSlp.lean`, 25 theorems, auditing `src/cells*.rs`):** acyclic append-only SLP grammar (`evalNode_rule`, `evalNode_append`), Pass-1 marked-spine offset (`findMarkPos_step`, `findMarkPos_append`), `SHIFT = 1` phase identity (`cellsStart_eq_readout`), step-for-step `CellsState.step` ↔ `WordIET.step` bisimulation (`cellsStep_commutes_wordIET`), lazy stream frontier equivalence (`lazyStep_eq_eagerStep`), copy-queue writer soundness (`runCopyQueue_sound`, `runCopyQueue_eq_target`), admission monotonicity (`cellsCountsAdmit_implies_lazy`), and refusal-safe fallback cascade (`cellsWithFallback_bwt`).
- **Cooperative parallel inversion and calling-thread dispatch (`CoopAndDispatch.lean`, 30 theorems, auditing `src/coop.rs`, `src/bwt.rs::Cooperative`, `src/open.rs::SeqRouted`, `src/lib.rs`):** checkpoint-aligned share partition (`coopEdge_partition`), pairwise write-window disjointness (`fusedWindow_disjoint`), exact 16-equal-byte `BitVec 64` SWAR equivalence (`swar16_equal_iff`), self-certifying `ftab == lim` telescoping correctness to `Ψ = Tuple.sort L` (`fusedBuild_allPassed_telescoping`, `fusedBuild_allPassed_eq_psi`), parallel `RunsBuild` LF correctness (`runsBuild_allPassed_eq_lf`), `Cooperative<K>` composition (`cooperative_bwt`), uniform malformed-input `BadOrigPtr` semantics (`dispatchBlock_badOrigPtr_iff`), and total calling-thread dispatch soundness (`dispatchBlock_eq_canonical`, `dispatchBlock_bwt`).

## Coverage matrix, verification & remaining seams

`lake build` (full `LeanBwt`: 2,049 jobs) passed with 0 errors/warnings on new modules; `verify_cells_lanes_coop.py` verified 55/55 headline theorems (standard axioms `propext`/`Classical.choice`/`Quot.sound` only) plus 7 runtime `#eval` checks; `test_build_lean_docs.py` passed 5/5; `frontier.py check` reported 0 errors. Full stage audit and theorem-vs-assumption matrix are in `research/explorations/lean-bzip2-cells-lanes-coop/README.md`. Remaining seams: Rust-to-Lean operational refinement (out of scope: no Rust MIR) and cross-tranche composition with `FrontEnd`, `BackEnd`, `Parallel`, `Routes`, and `IntervalRle` at `canonicalBwtInverse`.

## What changed & next action

Added `LeanBwt/CellsLanes.lean`, four submodules under `LeanBwt/CellsLanes/`, one export line in `LeanBwt.lean`, audit/coverage matrix and verifier under `research/explorations/lean-bzip2-cells-lanes-coop/`, dated journal `docs/journal/2026-12-27-lean-bzip2-cells-lanes-coop.md`, and this delta. PR opened without heavy CI (`ready` unlabelled per owner instruction); ready for cross-tranche end-to-end integration once sibling tranches land.

incidents: none
