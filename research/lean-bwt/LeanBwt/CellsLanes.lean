module

public import LeanBwt.CellsLanes.MultiLaneStitch
public import LeanBwt.CellsLanes.OpenLanes
public import LeanBwt.CellsLanes.CellsSlp
public import LeanBwt.CellsLanes.CoopAndDispatch

/-!
# Umbrella Module: `Cells`, `LazyCells`, Open 4-Lane Slab Stitching, Cooperative Parallel Inversion, and Calling-Thread Dispatch

Re-exports the four verified submodules in `LeanBwt.CellsLanes`:
- `LeanBwt.CellsLanes.MultiLaneStitch`: unified first-return multi-lane stitching (`assembleForward_bwt`,
  `assembleReversed_eq_walk` / `assembleReversed_bwt` with `repeat_cycle`, `assembleTour_eq_tourReadout` / `assembleTour_bwt`).
- `LeanBwt.CellsLanes.OpenLanes`: `src/open/lanes.rs` 16-anchor distinctness, bit-31 `TAG` non-interference,
  4-lane interleaved `4 KiB` slab flushing, `build_chunk_order` bijection, in-place cycle-following
  chunk permutation, single backward right-shift + tail insertion pass (`dst ≥ src`), and end-to-end
  `openLanesPipeline_eq_tourReadout` / `openLanesPipeline_bwt`.
- `LeanBwt.CellsLanes.CellsSlp`: `src/cells.rs`, `src/cells_lazy.rs`, `src/cells_lazy_induce.rs`,
  `src/cells_w12.rs`, `src/cells_owned.rs` — acyclic append-only SLP grammar, `findMarkPos`, `SHIFT = 1`
  phase identity (`cellsStart_eq_readout`), `CellsState.step` ↔ `WordIET.step` bisimulation, lazy
  stream frontier equivalence (`lazyStep_eq_eagerStep`), copy-queue writer soundness (`runCopyQueue_eq_target`),
  admission monotonicity, and refusal-safe cascade (`cellsWithFallback_bwt`).
- `LeanBwt.CellsLanes.CoopAndDispatch`: `src/coop.rs` (`FusedBuild` pairwise window disjointness,
  16-equal-byte SWAR exact equivalence, self-certifying `ftab == lim` telescoping correctness to `Ψ`;
  `RunsBuild` monotonic `cuts_tile` LF-table correctness; `Cooperative<K>` forward/backward/fallback
  composition) and calling-thread entry-point dispatch (`src/open.rs::SeqRouted`, `src/lib.rs`) with
  uniform `BadOrigPtr` semantics (`dispatchBlock_badOrigPtr_iff`, `dispatchBlock_eq_canonical`,
  `dispatchBlock_bwt`).
-/
