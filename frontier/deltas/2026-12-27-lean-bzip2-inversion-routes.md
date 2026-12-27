claim: explore--lean-bzip2-inversion-routes
by: antigravity
outcome: done
evidence: branch `research/lean-bzip2-inversion-routes`; `research/lean-bwt/LeanBwt/Routes.lean` + `LeanBwt/Routes/{Fallback,Segmented,OpenSubset,OpenEmitters,Dispatch}.lean` (3,755 lines); `research/explorations/lean-bzip2-inversion-routes/README.md`; `docs/journal/2026-12-27-lean-bzip2-inversion-routes.md`; `lake build` 1947/1947 jobs clean (Lean v4.37.1); `#print axioms` `[propext, Classical.choice, Quot.sound]` only on all 28 audited theorems

# Formalized all shipped mibz2 BWT inversion routes, Open emitters, and refusal-fallback dispatch in Lean 4

Audited every shipped `InverseBwt` implementation and block-inversion dispatch entry point against `origin/master` (`b1ae85b5fc`, `mibz2` 0.5.38) and added a disjoint, zero-`sorry`, standard-axioms-only Lean 4 library (`LeanBwt.Routes`, exported by `LeanBwt.lean`) preserving all existing `WordIET`, `FirstReturn`, `Elimination`, `Inversion`, `RankGaps`, and `Observability` proofs untouched.

- **Fallback & segmented routes (`Fallback.lean`, `Segmented.lean`):** executable `build_lf`, `build_two_pass`, `walk`, `walk_back`, `repeat_cycle` (`repeatDoubling`), and arbitrary-start-set forward/backward segmented and cooperative walks (`walkSegmentedFwd`, `walkSegmentedBack`) proved unconditionally equivalent to `refCheckedInvert` and `LeanBwt.invertBWT` on all columns (valid BWT, periodic BWT, empty/`origPtr ≥ n` → `InvertError.badOrigPtr`, and non-BWT multi-cycle columns).
- **Scattered retained-subset & Pass-1 bridge (`OpenSubset.lean`):** generalizes `Inversion.lean` from prefixes `[0, m)` to Open's scattered retained subset `R_open`; proves Pass-1 `coalesceMaximal`, `classifyRuns`, `mark_always_retained` (`startOffset = 0`), exact `withinCap_iff_exact`, `thickPiece_lf_translate`, `subsetTourReadout_eq_walk`, and `WiredOpenGraph.Represents.markCycleWord_repeat_eq_walk`.
- **All three Open emitters & `Program` spelling (`OpenEmitters.lean`):** proves lossless `InlineLongDict` (`INLINE = 16` + `LONG`), forward `openEmitForward_eq_walk`, bidirectional XOR meet-in-the-middle `openEmitBidirectional_cycle_eq` / `openEmitBidirectional_eq_walk` (all cycle parities including `c = 1`), and `out_tail_tour` `N`-lane `traceCycle_sound` + `programChaseSpell_sound` composed with `LeanBwt.Observability.spellTape`.
- **Total refusal-fallback dispatch & coverage matrix (`Dispatch.lean`, exploration README):** exact transcriptions of `OpenCells::cap`, `lazy_counts_admit`, `sym_open_compact`, `SeqRouted`, and `decode_block` fallback; proves `all_shipped_routes_eq_refCheckedInvert` and `all_shipped_routes_invert_bwt`, plus pure-kernel concrete tests (`rfl`/`decide`, zero `native_decide`). Explicit interface contracts remain cleanly separated for sibling tranches (`FrontEnd`, `Cells/Lanes/Coop`, `Interval-RLE/Settlement`, `BackEnd`, `Parallel`).

**Next:** Ready for review and integration with sibling Lean 4 decoder tranches (no heavy CI triggered; zero `src/` edits).

incidents: none
