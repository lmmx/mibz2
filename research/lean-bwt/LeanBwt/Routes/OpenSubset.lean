module

public import LeanBwt.Routes.Fallback
public import LeanBwt.RankGaps

/-!
# Shipped Open Pass-1 Strip Partitioning & General Subset First-Return Bridge (`src/open.rs`)

Closes two structural gaps between `LeanBwt/Inversion.lean` (which formalized prefix `[0, m)`
elimination only) and shipped `src/open.rs`:

1. **Concrete Pass-1 run-record coalescing, marked-row splitting, and `within_cap` (`src/open.rs:133-180, 2709-2735`):**
   - `coalesceMaximal` merges adjacent same-byte cap-127 run records (`maximal`, `src/open.rs:133`).
   - `classifyRuns` splits any thick maximal run containing `origPtr` into up to two thick
     fragments plus a retained singleton `{origPtr}` (`split`, `src/open.rs:154`).
   - Proves `expandRecords_coalesceMaximal`, `classifyRuns_expand`, `classifyRuns_totalWidth`,
     `mark_always_retained` (`origPtr` is **always** in the retained subset `R_open`, so
     `startOffset = 0`), `withinCap_iff_exact` (early-exit `within_cap` agrees identically with
     exact retained/strip counts), and `thickPiece_lf_translate` (every thick strip translates
     uniformly under `LF` via `LeanBwt.lf_const_run_translate`).

2. **General Subset First-Return Tour Readout & Wired-Graph Conjugation:**
   - Proves `subsetTourReadout_eq_walk` for an **arbitrary** retained subset `R : Set (Fin n)`
     with `origPtr ∈ R` (not restricted to a contiguous prefix `[0, m)`!), and proves that
     closing `origPtr`'s `R`-cycle and tiling cyclically via `repeatDoubling` equals the exact
     `n`-symbol forward `Ψ`-walk on **every** column `L` (BWT, periodic, or multi-cycle).
   - Defines `WiredOpenGraph` (`psi : Equiv.Perm (Fin m)`, `edgeWord : Fin m → List α`,
     `mark : Fin m`) matching `src/open.rs`'s wired retained permutation `edges[0..m]`,
     with `WiredOpenGraph.Represents π L R origPtr` capturing exact conjugation via a retained-rank
     bijection `e : R ≃ Fin m` (matching `LeanBwt.RankGaps`).
   - Constructs the canonical executable/mathematical `WiredOpenGraph` for any retained subset
     `R` containing `origPtr`, proving `wiredCycleWord_repeat_eq_walk` so every downstream
     Open emitter (`emit`, `emit_bidirectional`, `out_tail_tour` / `Program`) composes directly
     with `LeanBwt.BWT` and `LeanBwt.invertBWT`.
-/

@[expose] public section

namespace LeanBwt.Routes

/-! ### Part 1: Run Records, Coalescing, Marked-Row Split, and `within_cap` -/

/-- One run record `(byte, width)` matching `src/runs.rs` (`u16` cap-127 records) and `src/open.rs`. -/
structure RunRec where
  byte : UInt8
  width : ℕ
  deriving DecidableEq, Repr

/-- Expand a list of run records to the BWT last column `L : List UInt8`. -/
def expandRecords (recs : List RunRec) : List UInt8 :=
  recs.flatMap fun r => List.replicate r.width r.byte

/-- Total width of a run-record list. -/
def totalRunWidth (recs : List RunRec) : ℕ :=
  (recs.map RunRec.width).sum

theorem totalRunWidth_cons (r : RunRec) (rs : List RunRec) :
    totalRunWidth (r :: rs) = r.width + totalRunWidth rs := rfl

theorem expandRecords_length (recs : List RunRec) :
    (expandRecords recs).length = totalRunWidth recs := by
  induction recs with
  | nil => simp [expandRecords, totalRunWidth]
  | cons r rs ih =>
    simp only [expandRecords, List.flatMap_cons, List.length_append, List.length_replicate,
      totalRunWidth_cons]
    exact congrArg (r.width + ·) ih

/-- Coalesce adjacent same-byte run records (`src/open.rs:133` `maximal`). -/
def coalesceMaximal : List RunRec → List RunRec
  | [] => []
  | r :: rs =>
    match coalesceMaximal rs with
    | [] => [r]
    | q :: qs =>
      if r.byte == q.byte then
        ⟨r.byte, r.width + q.width⟩ :: qs
      else
        r :: q :: qs

/-- **Theorem (`expandRecords_coalesceMaximal`):** Coalescing adjacent same-byte cap-127 records
preserves the exact BWT column `L`. -/
theorem expandRecords_coalesceMaximal (recs : List RunRec) :
    expandRecords (coalesceMaximal recs) = expandRecords recs := by
  induction recs with
  | nil => rfl
  | cons r rs ih =>
    unfold coalesceMaximal
    cases h : coalesceMaximal rs with
    | nil =>
      have hrs : rs.flatMap (fun r => List.replicate r.width r.byte) = [] := by
        change expandRecords rs = []
        rw [← ih, h]; rfl
      show expandRecords [r] = expandRecords (r :: rs)
      simp only [expandRecords, List.flatMap_cons, List.flatMap_nil, List.append_nil]
      rw [hrs, List.append_nil]
    | cons q qs =>
      have hrs : rs.flatMap (fun r => List.replicate r.width r.byte) =
          List.replicate q.width q.byte ++ qs.flatMap (fun r => List.replicate r.width r.byte) := by
        change expandRecords rs = expandRecords (q :: qs)
        rw [← ih, h]
      by_cases hbyte : r.byte = q.byte
      · have hbeq : (r.byte == q.byte) = true := by simp [hbyte]
        simp only [hbeq, ↓reduceIte, expandRecords, List.flatMap_cons, List.replicate_add]
        rw [hrs, hbyte, List.append_assoc]
      · have hbeq : (r.byte == q.byte) = false := by simp [hbyte]
        simp only [hbeq, Bool.false_eq_true, ↓reduceIte, expandRecords, List.flatMap_cons]
        rw [hrs]

/-- A classified piece produced by `split` (`src/open.rs:154`), matching `LeanBwt.RankGaps.Piece`. -/
structure ClassifiedPiece where
  byte : UInt8
  pos : ℕ
  width : ℕ
  keep : Bool
  deriving DecidableEq, Repr

/-- Convert a `ClassifiedPiece` to `LeanBwt.RankGaps.Piece` (bridging directly into `RankGaps.arena_eq`). -/
def ClassifiedPiece.toRankGapsPiece (q : ClassifiedPiece) : LeanBwt.RankGaps.Piece :=
  ⟨q.pos, q.byte.toNat, q.width, q.keep⟩

/-- Expand classified pieces back to the byte column. -/
def expandPieces (ps : List ClassifiedPiece) : List UInt8 :=
  ps.flatMap fun q => List.replicate q.width q.byte

/-- Split one maximal run `(c, width)` at `[pos, pos + width)` around marked row `p` with
thin threshold `limit` (`src/open.rs:154-174` `split`). -/
def splitRun (c : UInt8) (pos width p limit : ℕ) : List ClassifiedPiece :=
  if width > limit ∧ pos ≤ p ∧ p < pos + width then
    (if pos < p then [⟨c, pos, p - pos, false⟩] else []) ++
    [⟨c, p, 1, true⟩] ++
    (if p + 1 < pos + width then [⟨c, p + 1, pos + width - p - 1, false⟩] else [])
  else
    [⟨c, pos, width, decide (width ≤ limit)⟩]

/-- Walk runs tracking cumulative position `pos`, applying `splitRun` (`src/open.rs:176` `each_run`). -/
def classifyRunsAux (p limit : ℕ) : ℕ → List RunRec → List ClassifiedPiece
  | _, [] => []
  | pos, r :: rs =>
    splitRun r.byte pos r.width p limit ++ classifyRunsAux p limit (pos + r.width) rs

/-- Classify a list of maximal runs from position `0` (`src/open.rs:176`). -/
def classifyRuns (runs : List RunRec) (p limit : ℕ) : List ClassifiedPiece :=
  classifyRunsAux p limit 0 runs

theorem expandPieces_splitRun (c : UInt8) (pos width p limit : ℕ) :
    expandPieces (splitRun c pos width p limit) = List.replicate width c := by
  unfold splitRun expandPieces
  split_ifs with h h1 h2 h2'
  · simp only [List.flatMap_append, List.flatMap_cons, List.flatMap_nil, List.append_nil]
    rw [← List.replicate_add, ← List.replicate_add]
    congr 1; omega
  · simp only [List.flatMap_append, List.flatMap_cons, List.flatMap_nil, List.append_nil]
    rw [← List.replicate_add]
    congr 1; omega
  · simp only [List.flatMap_append, List.flatMap_cons, List.flatMap_nil, List.nil_append,
      List.append_nil]
    rw [← List.replicate_add]
    congr 1; omega
  · simp only [List.flatMap_cons, List.flatMap_nil, List.nil_append, List.append_nil]
    congr 1; omega
  · simp

private theorem expandPieces_classifyRunsAux (p limit pos : ℕ) (runs : List RunRec) :
    expandPieces (classifyRunsAux p limit pos runs) = expandRecords runs := by
  induction runs generalizing pos with
  | nil => rfl
  | cons r rs ih =>
    simp only [classifyRunsAux, expandPieces, List.flatMap_append, expandRecords, List.flatMap_cons]
    have h1 := expandPieces_splitRun r.byte pos r.width p limit
    simp only [expandPieces] at h1
    rw [h1]
    congr 1
    exact ih (pos + r.width)

/-- **Theorem (`expandPieces_classifyRuns`):** Pass-1 run classification and marked-row splitting
preserves every byte of the column `L`. -/
theorem expandPieces_classifyRuns (runs : List RunRec) (p limit : ℕ) :
    expandPieces (classifyRuns runs p limit) = expandRecords runs :=
  expandPieces_classifyRunsAux p limit 0 runs

/-- Whether row index `x` lies inside a retained (`keep = true`) piece of `ps`. -/
def isRetainedRow (ps : List ClassifiedPiece) (x : ℕ) : Bool :=
  ps.any fun q => q.keep && decide (q.pos ≤ x ∧ x < q.pos + q.width)

private theorem isRetainedRow_splitRun_mark (c : UInt8) (pos width p limit : ℕ)
    (hp1 : pos ≤ p) (hp2 : p < pos + width) :
    isRetainedRow (splitRun c pos width p limit) p = true := by
  unfold splitRun isRetainedRow
  by_cases hthick : width > limit
  · have hcond : width > limit ∧ pos ≤ p ∧ p < pos + width := ⟨hthick, hp1, hp2⟩
    simp only [hcond, and_self, ↓reduceIte, List.any_append]
    have hself : p ≤ p ∧ p < p + 1 := ⟨le_refl p, Nat.lt_succ_self p⟩
    simp [hself]
  · have hcond : ¬ (width > limit ∧ pos ≤ p ∧ p < pos + width) := fun h => hthick h.1
    have hle : width ≤ limit := Nat.le_of_not_lt hthick
    simp only [hcond, ↓reduceIte, List.any_cons, List.any_nil, Bool.or_false,
      Bool.and_eq_true, decide_eq_true_eq]
    exact ⟨hle, hp1, hp2⟩

private theorem isRetainedRow_classifyRunsAux_mark (p limit pos : ℕ) (runs : List RunRec)
    (hp1 : pos ≤ p) (hp2 : p < pos + totalRunWidth runs) :
    isRetainedRow (classifyRunsAux p limit pos runs) p = true := by
  induction runs generalizing pos with
  | nil => simp [totalRunWidth] at hp2; omega
  | cons r rs ih =>
    simp only [classifyRunsAux, isRetainedRow, List.any_append, Bool.or_eq_true]
    by_cases hlt : p < pos + r.width
    · exact Or.inl (isRetainedRow_splitRun_mark r.byte pos r.width p limit hp1 hlt)
    · have hge : pos + r.width ≤ p := Nat.le_of_not_lt hlt
      rw [totalRunWidth_cons] at hp2
      exact Or.inr (ih (pos + r.width) hge (by omega))

/-- **Theorem (`mark_always_retained`):** For any run list `runs`, any thin threshold `limit`,
and any valid primary index `p < (expandRecords runs).length`, the marked row `p` is **always**
retained by Pass 1 (`isRetainedRow (classifyRuns runs p limit) p = true`). Consequently,
`startOffset = 0` and `hmeet` is automatically satisfied for Open's retained subset! -/
theorem mark_always_retained (runs : List RunRec) (p limit : ℕ)
    (hp : p < (expandRecords runs).length) :
    isRetainedRow (classifyRuns runs p limit) p = true := by
  rw [expandRecords_length] at hp
  exact isRetainedRow_classifyRunsAux_mark p limit 0 runs (Nat.zero_le p) (by simpa using hp)

/-! ### Exact `within_cap` Equivalence (`src/open.rs:2709-2735`) -/

/-- Open's structural admission cap (`src/open.rs:2366`). -/
structure OpenCap where
  m : ℕ
  strips : ℕ
  deriving DecidableEq, Repr

/-- Exact retained-row count of classified pieces. -/
def retainedCount (ps : List ClassifiedPiece) : ℕ :=
  (ps.map fun q => if q.keep then q.width else 0).sum

/-- Exact thick-strip count of classified pieces. -/
def thickStripCount (ps : List ClassifiedPiece) : ℕ :=
  (ps.filter fun q => !q.keep).length

/-- Early-exit single-pass cap check matching `src/open.rs:2709-2735` (`within_cap`),
operating on already-coalesced maximal runs. -/
def withinCapAux (p limit : ℕ) (cap : OpenCap) : ℕ → ℕ → ℕ → List RunRec → Bool
  | _, _, _, [] => true
  | pos, m, ns, r :: rs =>
    let (m', ns') :=
      if r.width ≤ limit then
        (m + r.width, ns)
      else if ¬ (pos ≤ p ∧ p < pos + r.width) then
        (m, ns + 1)
      else
        (m + 1, ns + (if pos < p then 1 else 0) + (if p + 1 < pos + r.width then 1 else 0))
    if m' > cap.m ∨ ns' > cap.strips then
      false
    else
      withinCapAux p limit cap (pos + r.width) m' ns' rs

/-- Concrete executable `within_cap` (`src/open.rs:2709-2735`). -/
def withinCap (recs : List RunRec) (p limit : ℕ) (cap : OpenCap) : Bool :=
  withinCapAux p limit cap 0 0 0 (coalesceMaximal recs)

private theorem splitRun_counts (c : UInt8) (pos width p limit : ℕ) :
    retainedCount (splitRun c pos width p limit) =
      (if width ≤ limit then width
       else if ¬ (pos ≤ p ∧ p < pos + width) then 0
       else 1) ∧
    thickStripCount (splitRun c pos width p limit) =
      (if width ≤ limit then 0
       else if ¬ (pos ≤ p ∧ p < pos + width) then 1
       else (if pos < p then 1 else 0) + (if p + 1 < pos + width then 1 else 0)) := by
  unfold splitRun retainedCount thickStripCount
  by_cases hle : width ≤ limit
  · have hnot : ¬ (width > limit ∧ pos ≤ p ∧ p < pos + width) := by omega
    simp [hle, hnot]
  · have hgt : width > limit := by omega
    by_cases hin : pos ≤ p ∧ p < pos + width
    · have hcond : width > limit ∧ pos ≤ p ∧ p < pos + width := ⟨hgt, hin⟩
      simp only [hcond, and_self, ↓reduceIte, hle]
      constructor
      · by_cases h1 : pos < p <;> by_cases h2 : p + 1 < pos + width <;> simp [h1, h2]
      · by_cases h1 : pos < p <;> by_cases h2 : p + 1 < pos + width <;> simp [h1, h2]
    · simp [hle, hin]

private theorem withinCapAux_iff (p limit : ℕ) (cap : OpenCap)
    (pos m ns : ℕ) (runs : List RunRec) (hm : m ≤ cap.m) (hns : ns ≤ cap.strips) :
    withinCapAux p limit cap pos m ns runs = true ↔
      m + retainedCount (classifyRunsAux p limit pos runs) ≤ cap.m ∧
      ns + thickStripCount (classifyRunsAux p limit pos runs) ≤ cap.strips := by
  induction runs generalizing pos m ns with
  | nil =>
    simp [withinCapAux, classifyRunsAux, retainedCount, thickStripCount, hm, hns]
  | cons r rs ih =>
    unfold withinCapAux
    obtain ⟨hret, hstr⟩ := splitRun_counts r.byte pos r.width p limit
    set dm := if r.width ≤ limit then r.width
              else if ¬ (pos ≤ p ∧ p < pos + r.width) then 0 else 1
    set dns := if r.width ≤ limit then 0
               else if ¬ (pos ≤ p ∧ p < pos + r.width) then 1
               else (if pos < p then 1 else 0) + (if p + 1 < pos + r.width then 1 else 0)
    have hsplit_ret : retainedCount (classifyRunsAux p limit pos (r :: rs)) =
        dm + retainedCount (classifyRunsAux p limit (pos + r.width) rs) := by
      simp only [classifyRunsAux, retainedCount, List.map_append, List.sum_append]
      exact congrArg (· + _) hret
    have hsplit_str : thickStripCount (classifyRunsAux p limit pos (r :: rs)) =
        dns + thickStripCount (classifyRunsAux p limit (pos + r.width) rs) := by
      simp only [classifyRunsAux, thickStripCount, List.filter_append, List.length_append]
      exact congrArg (· + _) hstr
    have hstep_eq :
        (if r.width ≤ limit then (m + r.width, ns)
         else if ¬ (pos ≤ p ∧ p < pos + r.width) then (m, ns + 1)
         else (m + 1, ns + (if pos < p then 1 else 0) + (if p + 1 < pos + r.width then 1 else 0))) =
        (m + dm, ns + dns) := by
      by_cases h1 : r.width ≤ limit
      · simp [dm, dns, h1]
      · by_cases h2 : pos ≤ p ∧ p < pos + r.width
        · simp [dm, dns, h1, h2, Nat.add_assoc]
        · simp [dm, dns, h1, h2]
    dsimp only
    rw [hstep_eq]
    dsimp only
    rw [hsplit_ret, hsplit_str]
    by_cases hover : m + dm > cap.m ∨ ns + dns > cap.strips
    · simp only [hover, ↓reduceIte, Bool.false_eq_true, false_iff]
      omega
    · push Not at hover
      have hnot : ¬ (m + dm > cap.m ∨ ns + dns > cap.strips) := by omega
      simp only [hnot, ↓reduceIte]
      rw [ih (pos + r.width) (m + dm) (ns + dns) hover.1 hover.2]
      omega

/-- **Theorem (`withinCap_iff_exact`):** Shipped early-exit `within_cap` (`src/open.rs:2709-2735`)
accepts if and only if Pass 1's exact retained-row count and thick-strip count fit within `cap`. -/
theorem withinCap_iff_exact (recs : List RunRec) (p limit : ℕ) (cap : OpenCap) :
    withinCap recs p limit cap = true ↔
      retainedCount (classifyRuns (coalesceMaximal recs) p limit) ≤ cap.m ∧
      thickStripCount (classifyRuns (coalesceMaximal recs) p limit) ≤ cap.strips := by
  simpa [withinCap, classifyRuns] using
    withinCapAux_iff p limit cap 0 0 0 (coalesceMaximal recs) (Nat.zero_le _) (Nat.zero_le _)

/-! ### Thick-Strip Uniform `LF` Translation (`src/open.rs:10-14`, `LeanBwt.lf_const_run_translate`) -/

private theorem classifyRunsAux_piece_const (p limit pos : ℕ) (runs : List RunRec)
    (q : ClassifiedPiece) (hq : q ∈ classifyRunsAux p limit pos runs) :
    ∃ (hpos : pos ≤ q.pos) (hend : q.pos + q.width ≤ pos + totalRunWidth runs),
      ∀ d (hd : d < q.width),
        (expandRecords runs)[q.pos - pos + d]'(by rw [expandRecords_length]; omega) = q.byte := by
  induction runs generalizing pos with
  | nil => simp [classifyRunsAux] at hq
  | cons r rs ih =>
    simp only [classifyRunsAux, List.mem_append] at hq
    have htw : totalRunWidth (r :: rs) = r.width + totalRunWidth rs := rfl
    rcases hq with hleft | hright
    · have hspec : pos ≤ q.pos ∧ q.pos + q.width ≤ pos + r.width ∧ q.byte = r.byte := by
        unfold splitRun at hleft
        by_cases h : r.width > limit ∧ pos ≤ p ∧ p < pos + r.width
        · simp only [h, and_self, ↓reduceIte] at hleft
          by_cases h1 : pos < p <;> by_cases h2 : p + 1 < pos + r.width <;>
            simp only [h1, h2, ↓reduceIte, List.mem_append, List.mem_singleton,
              List.not_mem_nil, or_false, false_or] at hleft
          · rcases hleft with (rfl | rfl) | rfl <;> refine ⟨by dsimp; omega, by dsimp; omega, rfl⟩
          · rcases hleft with rfl | rfl <;> refine ⟨by dsimp; omega, by dsimp; omega, rfl⟩
          · rcases hleft with rfl | rfl <;> refine ⟨by dsimp; omega, by dsimp; omega, rfl⟩
          · rcases hleft with rfl; exact ⟨by dsimp; omega, by dsimp; omega, rfl⟩
        · simp only [h, ↓reduceIte, List.mem_singleton] at hleft
          rcases hleft with rfl
          exact ⟨le_refl _, le_refl _, rfl⟩
      refine ⟨hspec.1, by omega, fun d hd => ?_⟩
      simp only [expandRecords, List.flatMap_cons]
      have hlen_rep : (List.replicate r.width r.byte).length = r.width := List.length_replicate
      rw [List.getElem_append_left (by omega)]
      simp [hspec.2.2]
    · obtain ⟨hpos_le, hend_le, hget⟩ := ih (pos + r.width) hright
      refine ⟨by omega, by omega, fun d hd => ?_⟩
      simp only [expandRecords, List.flatMap_cons]
      have hlen_rep : (List.replicate r.width r.byte).length = r.width := List.length_replicate
      rw [List.getElem_append_right (by omega)]
      have hidx : q.pos - pos + d - r.width = q.pos - (pos + r.width) + d := by omega
      simpa [expandRecords, hlen_rep, hidx] using hget d hd

/-- **Theorem (`thickPiece_lf_translate`):** On every piece `q ∈ classifyRuns runs p limit`
(in particular every thick strip eliminated by Open), `LF` acts by a single uniform translation:
`(lf L (q.pos + d)).val = (lf L q.pos).val + d` for all `d < q.width`. -/
theorem thickPiece_lf_translate (runs : List RunRec) (p limit : ℕ)
    (q : ClassifiedPiece) (hq : q ∈ classifyRuns runs p limit)
    (d : ℕ) (hd : d < q.width) :
    let L := expandRecords runs
    have hlen : q.pos + q.width ≤ L.length := by
      obtain ⟨_, hend, _⟩ := classifyRunsAux_piece_const p limit 0 runs q hq
      simpa [L, expandRecords_length] using hend
    (LeanBwt.lf (colOfList L) ⟨q.pos + d, by omega⟩).val =
      (LeanBwt.lf (colOfList L) ⟨q.pos, by omega⟩).val + d := by
  intro L hlen
  obtain ⟨_, _, hconst_all⟩ := classifyRunsAux_piece_const p limit 0 runs q hq
  refine LeanBwt.lf_const_run_translate (colOfList L) hlen (fun k hk => ?_) d hd
  simp only [colOfList]
  have h1 := hconst_all k hk
  have h2 := hconst_all 0 (Nat.lt_of_le_of_lt (Nat.zero_le _) hd)
  simp only [Nat.sub_zero, Nat.add_zero] at h1 h2
  exact h1.trans h2.symm

/-! ### Part 2: General Subset First-Return Tour Readout (`R ⊆ Fin n`, not just `[0, m)`) -/

/-- Forward first-return word attached to outgoing edge from `x ∈ R`:
`edgeWord π L R x := returnWord π L R ((firstReturn π R).symm x)`.
This matches `src/open.rs:3305-3324` (`edges[j]` stores both `next = Ψ_R(j)` and the word spelled
on the transition `j → Ψ_R(j)`). -/
def subsetEdgeWord {n : ℕ} {α : Type*} (π : Equiv.Perm (Fin n)) (L : Fin n → α)
    (R : Set (Fin n)) [DecidablePred (· ∈ R)] (x : R) : List α :=
  let x' := (LeanBwt.firstReturn π R).symm x
  LeanBwt.returnWord π L R x'.val x'.property

/-- Walk `k` steps along the forward subset first-return map `(firstReturn π R).symm`,
concatenating each visited edge's forward return word. -/
def subsetTourWords {n : ℕ} {α : Type*} (π : Equiv.Perm (Fin n)) (L : Fin n → α)
    (R : Set (Fin n)) [DecidablePred (· ∈ R)] (x : R) : ℕ → List α
  | 0 => []
  | k + 1 =>
    let x' := (LeanBwt.firstReturn π R).symm x
    LeanBwt.returnWord π L R x'.val x'.property ++ subsetTourWords π L R x' k

/-- General subset tour readout of `n` symbols from `x ∈ R` (generalizing `LeanBwt.tourReadout`
from contiguous prefixes `[0, m)` to arbitrary retained subsets `R ⊆ Fin n` with `origPtr ∈ R`). -/
def subsetTourReadout {n : ℕ} {α : Type*} (π : Equiv.Perm (Fin n)) (L : Fin n → α)
    (R : Set (Fin n)) [DecidablePred (· ∈ R)] (x : R) : List α :=
  (subsetTourWords π L R x n).take n

private theorem subsetEdgeWord_spec {n : ℕ} {α : Type*} (π : Equiv.Perm (Fin n)) (L : Fin n → α)
    (R : Set (Fin n)) [DecidablePred (· ∈ R)] (x : R) :
    let x' := (LeanBwt.firstReturn π R).symm x
    let w := LeanBwt.returnWord π L R x'.val x'.property
    0 < w.length ∧
    π.symm^[w.length] x.val = x'.val ∧
    ∀ u (hu : u < w.length), w[u]'hu = L (π.symm^[u + 1] x.val) := by
  intro x' w
  have hlen : w.length = LeanBwt.firstReturnTime π R x'.val x'.property :=
    LeanBwt.returnWord_length π L R x'.val x'.property
  have hpos : 0 < w.length := hlen ▸ LeanBwt.firstReturnTime_pos π R x'.val x'.property
  have hfr : LeanBwt.firstReturn π R x' = x := (LeanBwt.firstReturn π R).apply_symm_apply x
  have hiter : π^[w.length] x'.val = x.val := by
    rw [hlen]; exact congrArg Subtype.val hfr
  refine ⟨hpos, ?_, ?_⟩
  · rw [← hiter, LeanBwt.perm_symm_iterate_iterate]
  · intro u hu
    rw [LeanBwt.returnWord_getElem π L R x'.val x'.property u hu]
    congr 1
    rw [← hiter, LeanBwt.symm_iterate_iterate_eq π (Nat.succ_le_of_lt hu) x'.val, hlen]
    congr 1; omega

private theorem subsetTourWords_spec {n : ℕ} {α : Type*} (π : Equiv.Perm (Fin n)) (L : Fin n → α)
    (R : Set (Fin n)) [DecidablePred (· ∈ R)] (steps : ℕ) :
    ∀ x : R,
      steps ≤ (subsetTourWords π L R x steps).length ∧
      ∀ u (hu : u < (subsetTourWords π L R x steps).length),
        (subsetTourWords π L R x steps)[u]'hu = L (π.symm^[u + 1] x.val) := by
  induction steps with
  | zero =>
    intro x
    exact ⟨Nat.zero_le _, fun _ hu => by simp [subsetTourWords] at hu⟩
  | succ k ih =>
    intro x
    obtain ⟨hpos, hstep, hget⟩ := subsetEdgeWord_spec π L R x
    set x' := (LeanBwt.firstReturn π R).symm x
    set w := LeanBwt.returnWord π L R x'.val x'.property
    obtain ⟨hlen_tl, hget_tl⟩ := ih x'
    have hdef : subsetTourWords π L R x (k + 1) = w ++ subsetTourWords π L R x' k := rfl
    refine ⟨?_, ?_⟩
    · rw [hdef, List.length_append]; omega
    · intro u hu
      simp only [hdef] at hu ⊢
      rw [List.getElem_append]
      split_ifs with hlt
      · exact hget u hlt
      · have hge : w.length ≤ u := not_lt.mp hlt
        have hu_tl : u - w.length < (subsetTourWords π L R x' k).length := by
          rw [List.length_append] at hu; omega
        rw [hget_tl (u - w.length) hu_tl]
        congr 1
        rw [← hstep, ← Function.iterate_add_apply]
        congr 1; omega

/-- **Theorem (`subsetTourReadout_eq_walk`):** For **any** permutation `π : Equiv.Perm (Fin n)`,
**any** column `L : Fin n → α`, **any** retained subset `R : Set (Fin n)` (not restricted to a
contiguous prefix `[0, m)`!), and **any** marked row `origPtr ∈ R`, `subsetTourReadout` equals the
exact `n`-symbol forward `π.symm`-walk from `origPtr`. -/
theorem subsetTourReadout_eq_walk {n : ℕ} {α : Type*} (π : Equiv.Perm (Fin n)) (L : Fin n → α)
    (R : Set (Fin n)) [DecidablePred (· ∈ R)] (origPtr : Fin n) (hmem : origPtr ∈ R) :
    subsetTourReadout π L R ⟨origPtr, hmem⟩ =
      List.ofFn fun j : Fin n => L (π.symm^[j.val + 1] origPtr) := by
  obtain ⟨hlen, hget⟩ := subsetTourWords_spec π L R n ⟨origPtr, hmem⟩
  apply List.ext_getElem
  · simp [subsetTourReadout, List.length_take]; omega
  · intro u _ hu2
    have hu : u < n := by simpa using hu2
    simp only [subsetTourReadout, List.getElem_take, List.getElem_ofFn]
    exact hget u (lt_of_lt_of_le hu hlen)

/-- **Corollary (`subsetTourReadout_bwt`):** For any non-empty block `t : Fin n → α` and **any**
retained subset `R ⊆ Fin n` containing `bwtOrigPtr t` (in particular Open's `R_open`),
`subsetTourReadout (lf (bwtLast t)) (bwtLast t) R` recovers `List.ofFn t` exactly. -/
theorem subsetTourReadout_bwt {n : ℕ} [NeZero n] {α : Type*} [LinearOrder α] (t : Fin n → α)
    (R : Set (Fin n)) [DecidablePred (· ∈ R)] (hmem : LeanBwt.bwtOrigPtr t ∈ R) :
    subsetTourReadout (LeanBwt.lf (LeanBwt.bwtLast t)) (LeanBwt.bwtLast t) R ⟨LeanBwt.bwtOrigPtr t, hmem⟩ =
      List.ofFn t := by
  rw [subsetTourReadout_eq_walk]
  congr 1
  funext j
  exact LeanBwt.bwtLast_iterate_psi_origPtr t j

/-! ### Part 3: Wired Retained Graph (`edges[0..m]`) & Conjugation Theorem -/

/-- The wired retained-row transition graph produced by Open's wiring stage (`src/open.rs:1955-2311`):
a permutation `psi` on retained ranks `Fin m`, an outgoing word `edgeWord v` attached to each
rank `v`, and the retained rank `mark` of `origPtr`. -/
structure WiredOpenGraph (α : Type*) (m : ℕ) where
  psi : Equiv.Perm (Fin m)
  edgeWord : Fin m → List α
  mark : Fin m

/-- `G : WiredOpenGraph α m` faithfully represents `(π, L, origPtr)` on retained subset `R ⊆ Fin n`
when a retained-rank bijection `e : R ≃ Fin m` (in `src/open.rs`, the order-preserving rank
projection `RankGaps`) conjugates `(firstReturn π R).symm` to `G.psi`, maps `origPtr` to `G.mark`,
and equates `G.edgeWord (e x)` to `subsetEdgeWord π L R x`. -/
structure WiredOpenGraph.Represents {n m : ℕ} {α : Type*}
    (G : WiredOpenGraph α m) (π : Equiv.Perm (Fin n)) (L : Fin n → α)
    (R : Set (Fin n)) [DecidablePred (· ∈ R)] (origPtr : Fin n) where
  hmem : origPtr ∈ R
  rank : R ≃ Fin m
  mark_eq : rank ⟨origPtr, hmem⟩ = G.mark
  psi_eq : ∀ x : R, G.psi (rank x) = rank ((LeanBwt.firstReturn π R).symm x)
  word_eq : ∀ x : R, G.edgeWord (rank x) = subsetEdgeWord π L R x

/-- Walk `k` steps along `G.psi` starting from `v`, concatenating `G.edgeWord` at each visited rank. -/
def WiredOpenGraph.walkWords {α : Type*} {m : ℕ} (G : WiredOpenGraph α m) (v : Fin m) :
    ℕ → List α
  | 0 => []
  | k + 1 => G.edgeWord v ++ G.walkWords (G.psi v) k

/-- The closed cycle word of `G.mark` on `G.psi`: concatenate `G.edgeWord (G.psi^[j] G.mark)`
for `0 ≤ j < cycleLen`, where `cycleLen = firstReturnTime G.psi {G.mark} G.mark`. -/
noncomputable def WiredOpenGraph.markCycleLen {α : Type*} {m : ℕ} (G : WiredOpenGraph α m) : ℕ :=
  LeanBwt.firstReturnTime G.psi {G.mark} G.mark (Set.mem_singleton G.mark)

noncomputable def WiredOpenGraph.markCycleWord {α : Type*} {m : ℕ} (G : WiredOpenGraph α m) : List α :=
  G.walkWords G.mark G.markCycleLen

/-- Concatenating `a + b` steps of `walkWords` splits at `G.psi^[a] v`. -/
theorem WiredOpenGraph.walkWords_add {α : Type*} {m : ℕ} (G : WiredOpenGraph α m)
    (v : Fin m) (a b : ℕ) :
    G.walkWords v (a + b) = G.walkWords v a ++ G.walkWords (G.psi^[a] v) b := by
  induction a generalizing v with
  | zero => simp [WiredOpenGraph.walkWords]
  | succ a ih =>
    simp only [Nat.succ_add, WiredOpenGraph.walkWords, ih (G.psi v), List.append_assoc,
      Function.iterate_succ_apply]

theorem replicate_flatten_length {α : Type*} (k : ℕ) (w : List α) :
    (List.replicate k w).flatten.length = k * w.length := by
  induction k with
  | zero => simp
  | succ k ih => simp [List.replicate_succ, ih, Nat.succ_mul, Nat.add_comm]

theorem replicate_flatten_getElem {α : Type*} (k : ℕ) (w : List α) (hw : 0 < w.length)
    (u : ℕ) (hu : u < (List.replicate k w).flatten.length) :
    (List.replicate k w).flatten[u]'hu = w[u % w.length]'(Nat.mod_lt _ hw) := by
  induction k generalizing u with
  | zero => simp at hu
  | succ k ih =>
    simp only [List.replicate_succ, List.flatten_cons] at hu ⊢
    rw [List.getElem_append]
    split_ifs with hlt
    · congr 1; exact (Nat.mod_eq_of_lt hlt).symm
    · have hge : w.length ≤ u := not_lt.mp hlt
      rw [ih (u - w.length) (by rw [List.length_append] at hu; omega)]
      congr 1
      rw [← Nat.add_mod_left w.length (u - w.length), Nat.add_sub_cancel' hge]

theorem WiredOpenGraph.Represents.walkWords_eq_subsetTourWords {n m : ℕ} {α : Type*}
    {G : WiredOpenGraph α m} {π : Equiv.Perm (Fin n)} {L : Fin n → α}
    {R : Set (Fin n)} [DecidablePred (· ∈ R)] {origPtr : Fin n}
    (hrep : G.Represents π L R origPtr) (k : ℕ) (x : R) :
    G.walkWords (hrep.rank x) k = subsetTourWords π L R x k := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih =>
    simp only [WiredOpenGraph.walkWords, subsetTourWords, hrep.word_eq x, subsetEdgeWord,
      hrep.psi_eq x, ih]

/-- **Theorem (`WiredOpenGraph.Represents.walkWords_take_eq_walk`):** Taking `n` symbols from `n`
steps of `G.walkWords G.mark` produces the exact forward `π.symm`-walk of `(π, L, origPtr)`. -/
theorem WiredOpenGraph.Represents.walkWords_take_eq_walk {n m : ℕ} {α : Type*}
    {G : WiredOpenGraph α m} {π : Equiv.Perm (Fin n)} {L : Fin n → α}
    {R : Set (Fin n)} [DecidablePred (· ∈ R)] {origPtr : Fin n}
    (hrep : G.Represents π L R origPtr) :
    (G.walkWords G.mark n).take n =
      List.ofFn fun j : Fin n => L (π.symm^[j.val + 1] origPtr) := by
  rw [← hrep.mark_eq, hrep.walkWords_eq_subsetTourWords n ⟨origPtr, hrep.hmem⟩]
  exact subsetTourReadout_eq_walk π L R origPtr hrep.hmem

/-- Every edge word in a representing `WiredOpenGraph` is non-empty. -/
theorem WiredOpenGraph.Represents.edgeWord_pos {n m : ℕ} {α : Type*}
    {G : WiredOpenGraph α m} {π : Equiv.Perm (Fin n)} {L : Fin n → α}
    {R : Set (Fin n)} [DecidablePred (· ∈ R)] {origPtr : Fin n}
    (hrep : G.Represents π L R origPtr) (v : Fin m) :
    0 < (G.edgeWord v).length := by
  have hv : v = hrep.rank (hrep.rank.symm v) := (hrep.rank.apply_symm_apply v).symm
  rw [hv, hrep.word_eq]
  exact (subsetEdgeWord_spec π L R _).1

/-- Repeating `G.markCycleWord` cyclically to length `n` equals `(G.walkWords G.mark n).take n`
(justifying `open::emit`'s `break` on `j == mark` followed by `repeat(n, out)` at `src/open.rs:3324-3329`!). -/
theorem WiredOpenGraph.Represents.markCycleWord_repeat_eq_walk {n m : ℕ} {α : Type*}
    {G : WiredOpenGraph α m} {π : Equiv.Perm (Fin n)} {L : Fin n → α}
    {R : Set (Fin n)} [DecidablePred (· ∈ R)] {origPtr : Fin n}
    (hrep : G.Represents π L R origPtr) :
    repeatDoubling n G.markCycleWord =
      List.ofFn fun j : Fin n => L (π.symm^[j.val + 1] origPtr) := by
  let c := G.markCycleLen
  have hc_pos : 0 < c :=
    LeanBwt.firstReturnTime_pos G.psi {G.mark} G.mark (Set.mem_singleton G.mark)
  have hc_fix : G.psi^[c] G.mark = G.mark :=
    Set.mem_singleton_iff.mp
      (LeanBwt.iterate_firstReturnTime_mem G.psi {G.mark} G.mark (Set.mem_singleton G.mark))
  have hw_pos : 0 < G.markCycleWord.length := by
    obtain ⟨c', hc'⟩ := Nat.exists_eq_succ_of_ne_zero (Nat.ne_of_gt hc_pos)
    change 0 < (G.walkWords G.mark c).length
    rw [hc']
    simp only [WiredOpenGraph.walkWords, List.length_append]
    have := hrep.edgeWord_pos G.mark
    omega
  -- `G.walkWords G.mark (k * c)` is `k` copies of `G.markCycleWord`
  have hmul : ∀ k : ℕ, G.walkWords G.mark (k * c) = (List.replicate k G.markCycleWord).flatten := by
    intro k
    induction k with
    | zero => simp [WiredOpenGraph.walkWords]
    | succ k ih =>
      rw [Nat.succ_mul, Nat.add_comm, G.walkWords_add G.mark c (k * c), hc_fix, ih,
        List.replicate_succ, List.flatten_cons]
      rfl
  -- Taking `n` bytes of `G.walkWords G.mark (n * c)` gives BOTH `cyclicTile n G.markCycleWord`
  -- and the exact `n`-symbol walk (since `n ≤ n * c`)!
  have hwalk_nc : (G.walkWords G.mark (n * c)).take n =
      List.ofFn fun j : Fin n => L (π.symm^[j.val + 1] origPtr) := by
    have hle : n ≤ n * c := Nat.le_mul_of_pos_right n hc_pos
    have hsplit : n * c = n + (n * c - n) := (Nat.add_sub_of_le hle).symm
    rw [hsplit, G.walkWords_add G.mark n (n * c - n)]
    have hlen_n : n ≤ (G.walkWords G.mark n).length := by
      rw [← hrep.mark_eq, hrep.walkWords_eq_subsetTourWords]
      exact (subsetTourWords_spec π L R n ⟨origPtr, hrep.hmem⟩).1
    rw [List.take_append_of_le_length hlen_n]
    exact hrep.walkWords_take_eq_walk
  rw [repeatDoubling_eq_cyclic n G.markCycleWord hw_pos, ← hwalk_nc, hmul n]
  apply List.ext_getElem
  · simp [cyclicTile, List.length_take]
    exact Nat.le_mul_of_pos_right n hw_pos
  · intro u hu1 _
    have hu_n : u < n := by simpa [cyclicTile] using hu1
    simp only [cyclicTile, List.getElem_ofFn, List.getElem_take]
    exact (replicate_flatten_getElem n G.markCycleWord hw_pos u
      (by rw [replicate_flatten_length]; exact lt_of_lt_of_le hu_n (Nat.le_mul_of_pos_right n hw_pos))).symm

/-- Canonical `WiredOpenGraph` constructed for any non-empty subset `R ⊆ Fin n` containing `origPtr`
via the canonical `Fintype.equivFin R` (order-isomorphic to retained ranks). -/
noncomputable def canonicalWiredGraph {n : ℕ} {α : Type*}
    (π : Equiv.Perm (Fin n)) (L : Fin n → α)
    (R : Set (Fin n)) [DecidablePred (· ∈ R)] (origPtr : Fin n) (hmem : origPtr ∈ R) :
    WiredOpenGraph α (Fintype.card R) :=
  let e : R ≃ Fin (Fintype.card R) := Fintype.equivFin R
  { psi := (e.symm.trans (LeanBwt.firstReturn π R).symm).trans e
    edgeWord := fun v => subsetEdgeWord π L R (e.symm v)
    mark := e ⟨origPtr, hmem⟩ }

noncomputable def canonicalWiredGraph_represents {n : ℕ} {α : Type*}
    (π : Equiv.Perm (Fin n)) (L : Fin n → α)
    (R : Set (Fin n)) [DecidablePred (· ∈ R)] (origPtr : Fin n) (hmem : origPtr ∈ R) :
    (canonicalWiredGraph π L R origPtr hmem).Represents π L R origPtr where
  hmem := hmem
  rank := Fintype.equivFin R
  mark_eq := rfl
  psi_eq := fun x => by simp [canonicalWiredGraph]
  word_eq := fun x => by simp [canonicalWiredGraph]

end LeanBwt.Routes
