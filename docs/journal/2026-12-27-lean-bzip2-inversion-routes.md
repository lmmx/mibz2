# Formalizing Shipped `mibz2` BWT Inversion Routes, Open Emitters, and Refusal Dispatch in Lean 4

*27 December 2026. Investigation `explore--lean-bzip2-inversion-routes` (`lean-fallback-bwt-psi-two-byte`, `lean-open-route-refusal-dispatch`, `lean-open-program-tape-spelling`). Audited against `origin/master` at `b1ae85b5fc506e857441ca9871f6a59bf9b482ae` (`mibz2` 0.5.38). Zero `src/` changes, zero cost modelling, zero Rust MIR verification, zero performance experiments, zero heavy CI or workstation dispatch.*

## Summary

We audited every shipped `InverseBwt` implementation and block-inversion entry point on `master` (`src/bwt.rs`, `src/coop.rs`, `src/cells.rs`, `src/cells_lazy.rs`, `src/open.rs`, `src/open/endpoint*.rs`, `src/open/out_tail_tour*.rs`, `src/open/interval_rle.rs`, `src/runs/ranks.rs`, `src/lib.rs`) and built a self-contained, zero-`sorry`, standard-axioms-only Lean 4 library (`research/lean-bwt/LeanBwt/Routes.lean` + 5 submodules, 3,755 lines total) composing all shipped inverse-BWT routes with the preserved `LeanBwt.BWT`, `FirstReturn`, `IET`, `Elimination`, `Inversion`, `RankGaps`, and `Observability.ChaseSpelling` proofs.

Full `lake build` (`research/lean-bwt`, Lean `v4.37.1`) passes cleanly across all 1,947 jobs with zero errors, zero warnings in all 6 new modules, zero `sorry`, and zero `native_decide`. Every audited main theorem and concrete test depends exclusively on `[propext, Classical.choice, Quot.sound]`.

## What Was Proved

1. **`LeanBwt/Routes/Fallback.lean` (995 lines) — `bwt::Plain`, `build_lf`, `build_two_pass`, `walk`, `walk_back`, `repeat_cycle`, and `InvertError.badOrigPtr`:**
   - Diamond-free `LinearOrder UInt8` instance (`instLinearOrderUInt8`) connecting `UInt8` columns directly into `LeanBwt.BWT` (`Tuple.sort`, `lf`, `invertBWT`).
   - Exact executable counting sort (`countsOf`, `buildFtab`, `buildLfTable`, `buildPsiTable`) matching `src/bwt.rs:507,525,814`, with proved size, element, and `TVector` bounds safety (`buildLfTable_links_lt`, `buildPsiTable_links_lt`).
   - Exact geometric doubling `repeatDoubling` (`src/bwt.rs:937`, `src/open.rs:3449`) proved equal to cyclic tiling `cyclicTile` for every non-empty cycle (`repeatDoubling_eq_cyclic`).
   - Unconditional equivalence `walkBack_eq_walkPlain`: backward `LF`-cycle traversal followed by `repeatDoubling` (`src/bwt.rs:1072`) produces **identical** output to the forward `Ψ`-walk (`src/bwt.rs:866`) on **every** column `L : List UInt8` and **every** `origPtr : ℕ` — including valid BWTs, periodic BWTs, empty blocks, `origPtr ≥ n` (`InvertError.badOrigPtr`), and arbitrary non-BWT multi-cycle columns.
   - BWT round-trip theorems `walkPlain_bwt` and `walkBack_bwt`.

2. **`LeanBwt/Routes/Segmented.lean` (462 lines) — `bwt::Segmented` & `bwt::Cooperative<K>`:**
   - Concrete executable forward (`walkSegmentedFwd`, `src/bwt.rs:917,1177,1503`, `src/coop.rs`) and backward (`walkSegmentedBack`, `src/bwt.rs:1024,1095`, `src/coop.rs`) multi-segment walks parameterized over an **arbitrary** start-row predicate `isStart : ℕ → Bool`.
   - Proved `walkSegmentedFwd_eq_walkPlain`, `walkSegmentedBack_eq_walkPlain`, `walkSegmentedFwd_bwt`, and `walkSegmentedBack_bwt` via exact first-return decomposition on `{r0} ∪ {x | isStart x}` / `{origPtr} ∪ {x | isStart x}`.

3. **`LeanBwt/Routes/OpenSubset.lean` (681 lines) — Open Pass-1 Partitioning & Scattered Retained-Subset First-Return Bridge:**
   - Closes the structural gap between `LeanBwt/Inversion.lean` (prefix `[0, m)` elimination only) and shipped `src/open.rs` (which retains the **scattered** subset `R_open` of all thin runs plus `{origPtr}`).
   - Executable Pass-1 `coalesceMaximal` (`src/open.rs:133`), `splitRun` / `classifyRuns` (`src/open.rs:154`), and early-exit `withinCap` (`src/open.rs:2709-2735`), with proved `expandRecords_coalesceMaximal`, `expandPieces_classifyRuns`, `mark_always_retained` (guaranteeing `origPtr ∈ R_open` so `startOffset = 0`), `withinCap_iff_exact`, and `thickPiece_lf_translate` (via `LeanBwt.lf_const_run_translate`).
   - General scattered-subset tour readout (`subsetTourReadout_eq_walk`, `subsetTourReadout_bwt`) and `WiredOpenGraph.Represents` conjugation (`WiredOpenGraph.Represents.markCycleWord_repeat_eq_walk`, `canonicalWiredGraph_represents`).

4. **`LeanBwt/Routes/OpenEmitters.lean` (861 lines) — All Three Shipped Open Emitters & `Program` Spelling:**
   - `InlineLongDict` (`INLINE = 16` inline slots vs `LONG` offset pairs into `spelling`, `src/open.rs:3222-3277`), proved exact (`lookupInlineLong_buildInlineLongDict`).
   - Forward Open emitter `openEmitForward` (`src/open.rs:3286-3330`), proved exact (`openEmitForward_eq_walk`).
   - Bidirectional XOR-neighbor wiring & meet-in-the-middle emitter (`xorLink`, `xorLink_fwd`, `xorLink_bwd`, `openEmitBidirectional`, `src/open.rs:1955,3336-3403`), proved bit-for-bit identical to `G.markCycleWord` across all cycle lengths (`c = 1`, odd `c`, even `c`) in `openEmitBidirectional_cycle_eq` and `openEmitBidirectional_eq_walk`.
   - `out_tail_tour` `N`-lane `traceCycle` (`src/open/out_tail_tour.rs:1958`, `N = 96` in production) and `Program` tape spelling (`programChaseSpell`) composed directly with `LeanBwt.Observability.spellTape`, proved sound in `traceCycle_sound` and `programChaseSpell_sound` (including when an `N`-lane tour traverses multiple copies of a short cycle).

5. **`LeanBwt/Routes/Dispatch.lean` (726 lines) — Total Shipped Admission, Refusal-Fallback Composition & Concrete Kernel Tests:**
   - Exact executable transcriptions of `lazy_counts_admit` (`src/cells_lazy.rs:28`), `Cap::dense` & `OpenCellsOf<FORCED>::cap` (`src/open.rs:2381,2421`), `sym_open_compact` & `SeqRouted::takes_open` (`src/open.rs:3016,3054`), and `CellsRefusal` (`src/cells.rs:123`).
   - Generic refusal-fallback theorem `withFallback_eq_refCheckedInvert` and unified `ShippedRoute` covering `Plain`, `Segmented` (forward/backward), `Cooperative<K>`, `Cells`/`LazyCells`, `OpenCells`/`ForcedOpenCells`, `SeqRouted`, and `decode_block`/`decode_block_compact` (`settled-ranks` → `invert_runs` → column-route `mtf`).
   - Master theorems `all_shipped_routes_eq_refCheckedInvert` and `all_shipped_routes_invert_bwt`.
   - Pure kernel-checked concrete tests (`rfl` / `decide`, zero `native_decide`) over `"banana$"`, periodic `"ababab"`, constant `"aaaa"`, single-byte `"x"`, empty block `[]`, out-of-range `origPtr ≥ n`, corrupt multi-cycle `[1, 0, 3, 2]`, Pass-1 `withinCap` / `InlineLongDict`, and all three Open emitters (`openEmitForward`, `openEmitBidirectional` on 3-cycle & 4-cycle, `programChaseSpell`).

## Coverage Boundary (Theorems vs Explicit Assumptions)

The full stage-by-stage audit and theorem-vs-assumption matrix is recorded in [`research/explorations/lean-bzip2-inversion-routes/README.md`](../../research/explorations/lean-bzip2-inversion-routes/README.md). In brief:
- **Proved here:** all concrete fallback tables/walkers, segmented/cooperative first-return decompositions, Open Pass-1 coalescing/splitting/`within_cap`/thick-strip `LF` translation, scattered-subset tour readout, `WiredOpenGraph` conjugation, `InlineLongDict`, forward/bidirectional-XOR/`Program` emitters composed with `Observability.spellTape`, and total refusal-fallback dispatch.
- **Explicit interface contracts for sibling slices:** upstream run-front equality `expandRecords recs = L` (`explore--lean-bzip2-frontend`); `Cells`/`LazyCells` SLP grammar induction & `coop` slab stitching (`explore--lean-bzip2-cells-lanes-coop`); concrete bit-packed `endpoint.rs` / `out_scratch_flat.rs` arena & `interval_rle.rs` dictionary-edit RLE1 / v6 page settlement (`explore--lean-bzip2-interval-rle-settlement`); downstream RLE1/CRC/stream framing (`explore--lean-bzip2-backend`) and speculative parallel placement (`explore--lean-bzip2-parallel-placement`).
- **Explicitly excluded:** Rust source / MIR / unsafe pointer verification.

## Verification Receipts

- `lake build` in `research/lean-bwt` (Lean `v4.37.1`): `Build completed successfully (1947 jobs)` (0 errors; 0 warnings across all 6 new modules; pre-existing warning in untouched `LeanBwt/Primitives/Catalogue.lean`).
- Zero occurrences of `sorry`, custom `axiom`, or `native_decide` in `LeanBwt/Routes.lean` and `LeanBwt/Routes/*.lean`.
- `#print axioms` via `lake env lean --stdin` on all 28 main theorems and concrete test theorems returned `[propext, Classical.choice, Quot.sound]` exclusively.
