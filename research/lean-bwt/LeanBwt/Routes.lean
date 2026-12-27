module

public import LeanBwt.Routes.Fallback
public import LeanBwt.Routes.Segmented
public import LeanBwt.Routes.OpenSubset
public import LeanBwt.Routes.OpenEmitters
public import LeanBwt.Routes.Dispatch

/-!
# Shipped `mibz2` BWT Inversion Routes (`LeanBwt.Routes`)

Umbrella module composing all shipped inverse-BWT routes in `mibz2` (`0.5.38`) with the preserved
core `WordIET` / `FirstReturn` / `Inversion` / `RankGaps` / `Observability.ChaseSpelling` library:

- `LeanBwt.Routes.Fallback`: `bwt::Plain`, `build_lf`, `build_two_pass`, `walk`, `walk_back`,
  `repeat_cycle` (`repeatDoubling`), and `InvertError.badOrigPtr`.
- `LeanBwt.Routes.Segmented`: `bwt::Segmented` & `bwt::Cooperative<K>` forward and backward
  multi-segment walks (`walk_segments`, `walk_back_room`, `SegScratch::assemble*`, `coop`).
- `LeanBwt.Routes.OpenSubset`: `open.rs` Pass-1 `maximal` coalescing, `split` marked-row
  retention (`mark_always_retained`), exact `within_cap`, thick-strip `LF` translation,
  general scattered-subset first-return tour readout (`subsetTourReadout_eq_walk`), and
  `WiredOpenGraph.Represents`.
- `LeanBwt.Routes.OpenEmitters`: `InlineLongDict` (`inline16` + `LONG`), `openEmitForward`,
  bidirectional XOR-neighbor wiring & meet-in-the-middle emitter (`openEmitBidirectional`),
  and `out_tail_tour` `N`-lane `traceCycle` + `Program` spelling via `Observability.spellTape`.
- `LeanBwt.Routes.Dispatch`: exact shipped admission/pre-route gates (`openCellsCap`,
  `lazyCountsAdmit`, `symOpenCompact`, `seqRoutedTakesOpen`), sound refusal-fallback composition
  (`withFallback_eq_refCheckedInvert`), master theorems `all_shipped_routes_eq_refCheckedInvert`
  and `all_shipped_routes_invert_bwt`, and pure-kernel `decide` verification tests.
-/
