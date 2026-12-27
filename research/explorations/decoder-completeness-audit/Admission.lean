import LeanBwt.RankGaps
import LeanBwt.BigLeaps

/- The actual count.mark formula is an index into the retained rows. -/
namespace Audit
open LeanBwt.RankGaps

def rows (ps : List Piece) :=
  ps.flatMap fun p => if p.keep then List.range' p.pos p.width else []

private theorem total (xs : List ℕ) : ((runs xs).map Prod.snd).sum = xs.length := by
  induction xs with
  | nil => rfl
  | cons c xs ih =>
    unfold runs at *
    rw [List.foldr_cons]
    generalize List.foldr _ _ xs = rs at *
    cases rs with
    | nil => simp_all [Nat.add_comm]
    | cons p ps =>
      obtain ⟨d,w⟩ := p
      simp only [List.map_cons, List.sum_cons, List.length_cons] at *
      split <;> simp <;> omega

private theorem mem (x w o : ℕ) : o ∈ List.range' x w ↔ x ≤ o ∧ o < x+w := by
  simp only [List.mem_range', one_mul]
  exact ⟨by rintro ⟨i,h,rfl⟩; omega, fun h => ⟨o-x, by omega, by omega⟩⟩

private theorem coverage (k o x : ℕ) (rs : List (ℕ × ℕ)) :
    let r := rows (split k o x rs)
    let n := (rs.map Prod.snd).sum
    r.Sublist (List.range' x n) ∧ (x ≤ o → o < x+n → o ∈ r) := by
  induction rs generalizing x with
  | nil => simp [split, rows]
  | cons a rs ih =>
    obtain ⟨c,w⟩ := a
    let left := if w ≤ k then List.range' x w else if x ≤ o ∧ o < x+w then [o] else []
    have eq : rows (split k o x ((c,w)::rs)) = left ++ rows (split k o (x+w) rs) := by
      unfold left
      simp only [split]
      split
      · simp [rows]
      split
      · split <;> split <;> simp [rows, List.range'_succ]
      · simp [rows]
    have sub : left.Sublist (List.range' x w) := by
      unfold left
      split
      · exact List.Sublist.refl _
      split
      next h => exact List.singleton_sublist.mpr ((mem _ _ _).mpr h)
      · simp
    have inside (a : x ≤ o) (b : o < x+w) : o ∈ left := by
      unfold left
      split
      · exact (mem _ _ _).mpr ⟨a,b⟩
      · simp [a,b]
    obtain ⟨rest,hit⟩ := ih (x+w)
    simp only [eq, List.map_cons, List.sum_cons]
    constructor
    · rw [← List.range'_append, one_mul]
      exact sub.append rest
    · intro a b
      by_cases h : o < x+w
      · exact List.mem_append_left _ (inside a h)
      exact List.mem_append_right _ (hit (by omega) (by omega))

private theorem before (x w o : ℕ) :
    ((List.range' x w).filter fun i => decide (i < o)).length = min w (o-x) := by
  induction w with
  | zero => simp
  | succ w ih =>
    rw [List.range'_concat, List.filter_append, List.length_append, ih, one_mul]
    by_cases h : x + w < o <;> simp [h] <;> omega

private theorem locate (r : List ℕ) (o : ℕ) (ord : r.Pairwise (· < ·)) (hit : o ∈ r) :
    r[(r.filter fun i => decide (i < o)).length]? = some o := by
  obtain ⟨l,t,rfl⟩ := List.mem_iff_append.mp hit
  obtain ⟨_,right,cross⟩ := List.pairwise_append.mp ord
  have a : (l.filter fun i => decide (i < o)) = l :=
    List.filter_eq_self.mpr fun i h => decide_eq_true (cross i h o (by simp))
  have b : ((o::t).filter fun i => decide (i < o)) = [] := by
    apply List.filter_eq_nil_iff.mpr
    simp only [decide_eq_true_eq, List.mem_cons]
    rintro i (rfl|h)
    · exact lt_irrefl _
    exact not_lt.mpr ((List.pairwise_cons.mp right).1 _ h).le
  rw [List.filter_append, a,b,List.append_nil,List.getElem?_append_right le_rfl]
  simp

theorem admission (xs : List ℕ) (k o : ℕ) :
    let r := rows (split k o 0 (runs xs))
    let c := count k o xs
    r.Pairwise (· < ·) ∧ r.length = c.m ∧
    (c.mark < c.m ↔ o < xs.length) ∧ (o < xs.length → r[c.mark]? = some o) := by
  let ps := split k o 0 (runs xs)
  let r := rows ps
  let c := count k o xs
  have len : r.length = c.m := by
    change (rows ps).length = thin ps
    simp only [rows, thin, List.length_flatMap]
    congr 2
    funext p
    split <;> simp
  have mark : c.mark = (r.filter fun i => decide (i < o)).length := by
    change (ps.map _).sum = ((rows ps).filter _).length
    rw [rows, List.filter_flatMap, List.length_flatMap]
    congr 2
    funext p
    split <;> simp [before]
  obtain ⟨sub,hit⟩ := coverage k o 0 (runs xs)
  simp only [total, zero_add] at sub hit
  have ord : r.Pairwise (· < ·) := List.Pairwise.sublist sub (List.pairwise_lt_range' 1)
  have good (h : o < xs.length) : r[c.mark]? = some o := by
    rw [mark]
    exact locate r o ord (hit (Nat.zero_le _) h)
  refine ⟨ord, len, ⟨?_,?_⟩,good⟩
  · intro lt
    by_contra! h
    have all : (r.filter fun i => decide (i < o)) = r := by
      apply List.filter_eq_self.mpr
      intro i hi
      have b := (mem _ _ _).mp (sub.subset hi)
      exact decide_eq_true (by omega)
    rw [all,len] at mark
    exact (ne_of_lt lt) mark
  · intro h
    rw [← len]
    exact (List.getElem?_eq_some_iff.mp (good h)).choose
end Audit
#print axioms Audit.admission

namespace Audit
open LeanBwt.RankGaps LeanBwt.BigLeaps

def retainedRuns (ps : List Piece) :=
  (ps.filter Piece.keep).map fun p => (p.byte, p.width)

private def expand (rs : List (ℕ × ℕ)) :=
  rs.flatMap fun r => List.replicate r.2 r.1

private theorem runs_ok (xs : List ℕ) : expand (runs xs) = xs := by
  induction xs with
  | nil => rfl
  | cons c xs ih =>
    unfold runs at *
    rw [List.foldr_cons]
    generalize List.foldr _ _ xs = rs at *
    cases rs with
    | nil => rw [←ih]; rfl
    | cons p ps =>
      obtain ⟨d,w⟩ := p
      rw [←ih]
      by_cases h : c = d <;> simp [expand, h, List.replicate_succ]

private theorem queue (k o x r : ℕ) (rs : List (ℕ × ℕ)) (L : ℕ → ℕ)
    (valid : ∀ i, i < (expand rs).length → (expand rs)[i]? = some (L (x+i))) :
    buildFlatQ (retainedRuns (split k o x rs)) r =
      ((rows (split k o x rs)).map L).zipIdx r := by
  induction rs generalizing x r with
  | nil => rfl
  | cons p rs ih =>
    obtain ⟨c,w⟩ := p
    simp only [expand, List.flatMap_cons] at valid
    have tail (i : ℕ) (h : i < (expand rs).length) :
        (expand rs)[i]? = some (L (x+w+i)) := by
      have a := valid (w+i) (by simp [expand] at *; omega)
      rw [List.getElem?_append_right (by simp), List.length_replicate,
        Nat.add_sub_cancel_left, ←Nat.add_assoc] at a
      exact a
    have head (i : ℕ) (h : i < w) : L (x+i) = c := by
      have a := valid i (by simp; omega)
      rw [List.getElem?_append_left (by simpa using h), List.getElem?_replicate,
        ite_eq_left h] at a
      exact (Option.some.inj a).symm
    have part : (List.range w).map (fun d => (c, r+d)) =
        ((List.range' x w).map L).zipIdx r := by
      apply List.ext_getElem
      · simp
      · intro i a b
        simp [List.getElem_zipIdx, head i (by simpa using a)]
    specialize ih (x+w)
    simp only [split]
    split
    · simp only [retainedRuns, List.filter_cons, ↓reduceIte, List.map_cons, buildFlatQ,
        rows, List.flatMap_cons, List.map_append, List.zipIdx_append, List.length_map,
        List.length_range', part]
      exact congrArg (_ ++ ·) (ih (r+w) tail)
    split
    next h =>
      have ho : L o = c := by
        simpa [Nat.add_sub_of_le h.1] using head (o-x) (by omega)
      specialize ih (r+1) tail
      split <;> split <;>
        simp [retainedRuns, rows, List.range'_succ, List.range_succ, buildFlatQ, ho] at ih ⊢ <;>
        exact ih
    · simpa [retainedRuns, rows] using ih r tail

/-- The existing flat queue constructor enumerates exactly the retained
    bytes paired with domain ranks. Stable filtering gives each byte FIFO. -/
theorem fifo (xs : List ℕ) (k o : ℕ) :
    let ps := split k o 0 (runs xs)
    buildFlatQ (retainedRuns ps) 0 =
      ((rows ps).map (fun i => xs[i]?.getD 0)).zipIdx := by
  apply queue
  intro i hi
  rw [runs_ok] at hi ⊢
  simp [List.getElem?_eq_getElem hi]
end Audit
#print axioms Audit.fifo
