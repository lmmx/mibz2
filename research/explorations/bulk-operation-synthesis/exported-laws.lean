/-
  Draft Lean 4 law exports for the bulk-operation synthesis pilot (Pass 1 -> induction + wiring).

  Status:
  - No new synthesized candidate cleared the >= 3% plan.py promotion gate against #3812
    retained-ranks (98.552 ms D / 98.646 ms J), so formal promotion certification was not required.
  - Furthermore, `lean` / `lake` / `elan` are NOT installed on this VM (the repo pins
    `leanprover/lean4:v4.37.1` in `lean-toolchain`). This file is therefore a DRAFT
    ready to be dropped into `research/composition-probes/decoder-algebra/` and checked
    with `lake build` (using `grind` / `simp` / `induction`) on a Lean-equipped host.
  - All equational claims below were verified exhaustively on 4,476 small blocks (binary n <= 8,
    ternary n <= 6), 20 stratified real Open Wikidata blocks, and (for fusedDomCompact and
    fusedDomBuckets) 233/233 Open Wikidata blocks in Rust (default & jcc32).
-/

import LeanBwt.Observability.Pass1Induction
import LeanBwt.RankGaps

namespace BulkOpSynthesisLaws
open LeanBwt LeanBwt.Observability

/-- Abstract joint state maintained during a single traversal over maximal runs `(byte, width)`:
    both the induction-side domain gap profile (`scanDom`) and the wiring-side thin-run order
    (filtered thin runs in original domain order). -/
structure JointPass1State where
  curGap   : ℕ := 0
  strips   : List StripSpec := []
  domGaps  : List ℕ := []
  thinRuns : List Run := []
  deriving DecidableEq, Repr

/-- Single-step transition over one maximal run `(c, w)` for threshold `limit`.
    - Thick (`w > limit`): flush `curGap` (preserving 0-width gaps!), append strip `(c, w)`, reset `curGap := 0`.
    - Thin (`w <= limit`): accumulate `curGap += w` and append `(c, w)` in original domain order. -/
def stepJoint (limit : ℕ) (s : JointPass1State) (r : Run) : JointPass1State :=
  let (c, w) := r
  if w > limit then
    { curGap   := 0
      strips   := s.strips ++ [⟨c, w⟩]
      domGaps  := s.domGaps ++ [s.curGap]
      thinRuns := s.thinRuns }
  else
    { curGap   := s.curGap + w
      strips   := s.strips
      domGaps  := s.domGaps
      thinRuns := s.thinRuns ++ [(c, w)] }

/-- Close the traversal by flushing the trailing gap counter (preserving 0). -/
def closeJoint (s : JointPass1State) : List StripSpec × List ℕ × List Run :=
  (s.strips, s.domGaps ++ [s.curGap], s.thinRuns)

/-- Unfused specification: compute `scanDom` and filter thin runs in two separate passes. -/
def thinRunsOf (limit : ℕ) (rs : List Run) : List Run :=
  rs.filter fun r => decide (r.2 ≤ limit)

/-- Joint constructor law 1 (`jointStreamGapOutq` core equation):
    A single `foldl` over maximal runs computes both `scanDom` (for induction) and
    `thinRunsOf` (for wiring) identically to two separate traversals.
    Ready to check with `induction rs generalizing s <;> grind [stepJoint, closeJoint, scanDomAux, thinRunsOf]`. -/
theorem closeJoint_foldl_eq (limit : ℕ) (rs : List Run) (s : JointPass1State) :
    let (ss0, gs0) := scanDomAux limit rs s.curGap
    closeJoint (rs.foldl (stepJoint limit) s) =
      (s.strips ++ ss0, s.domGaps ++ gs0, s.thinRuns ++ thinRunsOf limit rs) := by
  induction rs generalizing s with
  | nil =>
    simp [closeJoint, scanDomAux, thinRunsOf]
  | cons r rs ih =>
    obtain ⟨c, w⟩ := r
    simp only [List.foldl_cons, stepJoint, scanDomAux, thinRunsOf]
    by_cases hw : w > limit
    · have hnot : ¬ (w ≤ limit) := by omega
      simp only [hw, ↓reduceIte, hnot, decide_false, List.filter_cons_of_neg,
        Bool.false_eq_true]
      simpa [List.append_assoc] using ih
        { curGap := 0
          strips := s.strips ++ [⟨c, w⟩]
          domGaps := s.domGaps ++ [s.curGap]
          thinRuns := s.thinRuns }
    · have hle : w ≤ limit := Nat.le_of_not_lt hw
      simp only [hw, ↓reduceIte, hle, decide_true, List.filter_cons_of_pos]
      simpa [List.append_assoc] using ih
        { curGap := s.curGap + w
          strips := s.strips
          domGaps := s.domGaps
          thinRuns := s.thinRuns ++ [(c, w)] }

/-- Corollary at initial state `{}`: exact joint constructor law for `Pass 1 -> induction + wiring`. -/
theorem jointStreamGapOutq_sound (limit : ℕ) (rs : List Run) :
    closeJoint (rs.foldl (stepJoint limit) {}) =
      ((scanDom limit rs).1, (scanDom limit rs).2, thinRunsOf limit rs) := by
  simpa [scanDom] using closeJoint_foldl_eq limit rs {}

/-- Joint constructor law 2 (`fusedDomCompact` — domain-side `DomNodes` + 8B `CompactStrips`):
    Retaining `(sym, rank_in_sym, width)` per thick strip during the single Pass 1 traversal
    and keeping `domGaps` implicit in the emitted `DomNodes` carries identical information to
    `closeJoint` followed by a second domain pass over `strips_raw`. -/
structure CompactStrip where
  sym   : ℕ
  width : ℕ
  rank  : ℕ
  deriving DecidableEq, Repr

/-- Per-symbol thick counter tracked inline during Pass 1. -/
def tagRanksAux : List StripSpec → (ℕ → ℕ) → List CompactStrip
  | [], _ => []
  | ⟨c, w⟩ :: ss, seen =>
    let r := seen c
    ⟨c, w, r⟩ :: tagRanksAux ss (fun x => if x = c then r + 1 else seen x)

/-- Recovering the bare strip sequence from `CompactStrip`s is an exact left inverse. -/
theorem map_forget_tagRanksAux (ss : List StripSpec) (seen : ℕ → ℕ) :
    (tagRanksAux ss seen).map (fun s => ⟨s.sym, s.width⟩) = ss := by
  induction ss generalizing seen with
  | nil => rfl
  | cons s ss ih =>
    cases s
    simp [tagRanksAux, ih]

/-- Joint constructor law 3 (`fusedDomBuckets` — per-byte FIFO strip buckets):
    Appending each thick strip `(sym, width)` into its byte's FIFO bucket preserves
    the exact relative order within every byte bucket that a stable counting sort by `sym`
    produces (since `List.filter (·.sym = c)` commutes with FIFO append). -/
def bucketOf (c : ℕ) (ss : List StripSpec) : List StripSpec :=
  ss.filter fun s => decide (s.sym = c)

theorem bucketOf_append_one (c : ℕ) (ss : List StripSpec) (s : StripSpec) :
    bucketOf c (ss ++ [s]) =
      if s.sym = c then bucketOf c ss ++ [s] else bucketOf c ss := by
  by_cases h : s.sym = c <;> simp [bucketOf, h]

/-- Retained-coordinates parity (connects to `Decoder.Laws.retained` / `LeanBwt.RankGaps.arena_eq`):
    For any `Pass1State`, dropping thin runs leaves `GapProfile` (and thus `elimTraceOfProfile`)
    invariant, while keeping `thinRuns` preserves wiring's input order.
    Note: `witnessL1` vs `witnessL2` in `Pass1Induction.lean` shows that dropping 0-width slots
    from `domGaps` / `imgGaps` is unsound. -/
theorem joint_preserves_gapProfile_and_thinOrder (limit : ℕ) (rs : List Run) :
    let (ss, gs, tr) := closeJoint (rs.foldl (stepJoint limit) {})
    ss = (scanDom limit rs).1 ∧
    gs = (scanDom limit rs).2 ∧
    tr = thinRunsOf limit rs := by
  have h := jointStreamGapOutq_sound limit rs
  simp [h]

end BulkOpSynthesisLaws
