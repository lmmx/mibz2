import LeanBwt.AnnealBridge
import LeanBwt.RankGaps

/- Sufficient condition for exact-width termination, including zero-letter terminals. -/
open LeanBwt
namespace Audit
variable {I B : Type} {w : I → ℕ} {l : List I} {m : ℕ}

def Boundary (w : I → ℕ) (l : List I) (m : ℕ) :=
  ∃ p s, l = p ++ s ∧ (p.map w).sum = m

theorem Boundary.le (h : Boundary w l m) : m ≤ (l.map w).sum := by
  obtain ⟨p,s,rfl,rfl⟩ := h
  simp

private theorem pop (h : Boundary w l m) (lt : m < (l.map w).sum) :
    Boundary w l.dropLast m := by
  obtain ⟨p,s,rfl,rfl⟩ := h
  have ne : s ≠ [] := by intro e; simp [e] at lt
  exact ⟨p,s.dropLast,List.dropLast_append_of_ne_nil ne,rfl⟩

private theorem refineOrder (h : Boundary w l m) (f : I → List I) (v : I → ℕ)
    (ok : ∀ z ∈ l, ((f z).map v).sum = w z) : Boundary v (l.flatMap f) m := by
  obtain ⟨p,s,rfl,rfl⟩ := h
  refine ⟨_,_,List.flatMap_append,?_⟩
  induction p with
  | nil => rfl
  | cons a p ih =>
    rw [List.flatMap_cons, List.map_append, List.sum_append, ok _ (by simp),
      ih (fun z hz => ok z (by simp [hz]))]
    rfl

variable [DecidableEq I]
omit [DecidableEq I] in
private theorem popped (nd : l.Nodup) (ne : l ≠ []) :
    l.dropLast.Nodup ∧ l.getLast ne ∉ l.dropLast := by
  have eq := List.dropLast_append_getLast ne
  have h : (l.dropLast ++ [l.getLast ne]).Nodup := by rw [eq]; exact nd
  obtain ⟨a,_,d⟩ := List.nodup_append.mp h
  exact ⟨a, fun e => d _ e _ (by simp) rfl⟩

private theorem narrow (h : Boundary w l.dropLast m) (nd : l.Nodup)
    (ne : l ≠ []) (v : ℕ) : Boundary (Function.update w (l.getLast ne) v) l m := by
  obtain ⟨p,s,hp,rfl⟩ := h
  have absent := (popped nd ne).2
  rw [hp] at absent
  refine ⟨p,s++[l.getLast ne],?_,?_⟩
  · rw [← List.append_assoc, ← hp, List.dropLast_append_getLast ne]
  · congr 1
    exact List.map_congr_left fun z hz => Function.update_of_ne
      (by intro e; subst z; exact absent (List.mem_append_left s hz)) _ _

private theorem splitWinner (h : Boundary w l m) (nd : l.Nodup)
    (x y : I) (ne : x ≠ y) (lt : w x < w y) :
    Boundary (Function.update w y (w y - w x)) (insertAfter l y x) m := by
  let f := fun z => if z = y then [z,x] else [z]
  have eq : insertAfter l y x = l.flatMap f := by
    clear h
    induction l with
    | nil => rfl
    | cons z zs ih =>
      obtain ⟨hn,hd⟩ := List.nodup_cons.mp nd
      by_cases e : z = y
      · subst z
        have same : zs.flatMap f = zs := by
          calc
            _ = zs.flatMap (fun z => [z]) := List.flatMap_congr (fun z hz => by
              simp [f, show z ≠ y from fun e => hn (e ▸ hz)])
            _ = _ := by simp
        simp [insertAfter, f, show zs.flatMap (fun z => if z = y then [z,x] else [z]) = zs from same]
      · simp [insertAfter, e, ih hd, f]
  rw [eq]
  apply refineOrder h
  intro z _
  by_cases e : z = y
  · subst z
    simp [f, ne, Nat.sub_add_cancel lt.le]
  · simp [f, e]

private theorem tie (h : Boundary w l m) (x y : I) (eq : w x = w y) :
    Boundary w (l.replace y x) m := by
  obtain ⟨p,s,rfl,rfl⟩ := h
  by_cases a : y ∈ p
  · refine ⟨p.replace y x,s,?_,?_⟩
    · simp [List.replace_append, a]
    · clear a
      induction p with
      | nil => rfl
      | cons z zs ih =>
        by_cases e : y = z
        · subst z; simp [List.replace, eq]
        · simp [List.replace, beq_eq_false_iff_ne.mpr e, ih]
  · refine ⟨p,s.replace y x,?_,rfl⟩
    simp [List.replace_append, a]

private theorem keep (s : WordIET B I) (wf : s.WellFormed)
    (ht : Boundary s.width s.top m) (hb : Boundary s.width s.bot m)
    (lt : m < s.totalWidth) :
    Boundary s.step.width s.step.top m ∧ Boundary s.step.width s.step.bot m := by
  have lt' : m < (s.bot.map s.width).sum := by
    rw [(wf.2.2.1.symm.map s.width).sum_eq]
    exact lt
  have a := pop ht lt
  have b := pop hb lt'
  have t : s.top ≠ [] := fun e => by simp [WordIET.totalWidth, e] at lt
  have u : s.bot ≠ [] := fun e => by simp [e] at lt'
  have casesStep : s.step =
      let x := s.top.getLast t
      let y := s.bot.getLast u
      let v := s.word x ++ s.word y
      if x = y then {s with top := s.top.dropLast, bot := s.bot.dropLast}
      else if s.width x < s.width y then
        {s with top := insertAfter s.top.dropLast y x
                width := Function.update s.width y (s.width y - s.width x)
                word := Function.update s.word x v}
      else if s.width y < s.width x then
        {s with bot := insertAfter s.bot.dropLast x y
                width := Function.update s.width x (s.width x - s.width y)
                word := Function.update s.word y v}
      else {s with top := s.top.dropLast.replace y x, bot := s.bot.dropLast
                   word := Function.update s.word x v} := by
    cases s with
    | mk top bot _ _ =>
      cases top <;> cases bot <;> first | rfl | contradiction
  rw [casesStep]
  dsimp only
  split
  · exact ⟨a,b⟩
  next ne =>
    split
    next h => exact ⟨splitWinner a (popped wf.1 t).1 _ _ ne h, narrow b wf.2.1 u _⟩
    next h =>
      split
      next g => exact ⟨narrow a wf.1 t _, splitWinner b (popped wf.2.1 u).1 _ _ (Ne.symm ne) g⟩
      next g => exact ⟨tie a _ _ (le_antisymm (le_of_not_gt g) (le_of_not_gt h)), b⟩

theorem exactCut (s : WordIET B I) (wf : s.WellFormed)
    (ht : Boundary s.width s.top m) (hb : Boundary s.width s.bot m) :
    (elimToWidth m s wf).1.totalWidth = m := by
  induction e : s.totalWidth using Nat.strong_induction_on generalizing s with
  | _ n ih =>
    subst e
    unfold elimToWidth
    by_cases h : s.totalWidth ≤ m
    · simp only [h, ↓reduceDIte]
      exact le_antisymm h ht.le
    simp only [h, ↓reduceDIte]
    have t : s.top ≠ [] := fun a => by simp [WordIET.totalWidth, a] at h
    have u : s.bot ≠ [] := fun a =>
      t (List.eq_nil_of_length_eq_zero (by rw [wf.2.2.1.length_eq, a]; rfl))
    obtain ⟨ht',hb'⟩ := keep s wf ht hb (lt_of_not_ge h)
    exact ih _ (WordIET.step_totalWidth wf t u).2 _ (WordIET.step_wellFormed wf) ht' hb' rfl
end Audit
#print axioms Audit.exactCut

namespace Audit
open LeanBwt.RankGaps

def width : Node → ℕ
  | .strip p => p.width
  | .gap _ w => w

private theorem gap_mass (s : Bool) (n : ℕ) :
    (((gap s n).filter terminal).map width).sum = n := by
  by_cases h : n = 0
  · simp [gap, h]
  · rw [gap, ite_eq_right h]; exact Nat.add_zero n

private theorem terminal_mass (s : Bool) (ps : List Piece) (a b : ℕ) (h : a ≤ b) :
    (((order true s a b ps).filter terminal).map width).sum = b - a + thin ps := by
  induction ps generalizing a b with
  | nil => simp [order, gap_mass, thin]
  | cons p ps ih =>
    cases keep : p.keep
    · simp only [order, keep, Bool.false_eq_true, ↓reduceIte, List.filter_append,
        List.map_append, List.sum_append, gap_mass]
      simp [terminal, ih b b le_rfl, show thin (p :: ps) = thin ps by simp [thin, keep]]
    · rw [show thin (p :: ps) = p.width + thin ps by simp [thin, keep]]
      simp only [order, keep, ↓reduceIte, ih a (b+p.width) (by omega)]
      omega

theorem boundaries (ps : List Piece) (r : Bool) :
    Boundary width (arena r ps).1 (thin ps) ∧ Boundary width (arena r ps).2 (thin ps) := by
  have same : arena r ps = arena true ps := by cases r; exact arena_eq ps; rfl
  have mass : thin (image ps) = thin ps :=
    List.Perm.sum_eq ((List.mergeSort_perm ps _).map _)
  rw [same]
  exact ⟨⟨_,_,rfl,by simpa [mass] using terminal_mass true (image ps) 0 0 le_rfl⟩,
         ⟨_,_,rfl,by simpa using terminal_mass false ps 0 0 le_rfl⟩⟩

/-- Gaps of equal width need occurrence identities before building a WordIET.
    At threshold 16 take A B^17 A, primary zero. -/
theorem repeated_gap :
    ¬ (arena true (RankGaps.split 16 0 0 [(65,1),(66,17),(65,1)])).1.Nodup := by
  intro nd
  have bad : ¬ (order true false 0 0 (RankGaps.split 16 0 0 [(65,1),(66,17),(65,1)])).Nodup := by decide +kernel
  exact bad (List.nodup_append.mp nd).2.1
end Audit
#print axioms Audit.boundaries
#print axioms Audit.repeated_gap
