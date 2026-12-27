import Cut
import LeanBwt.Settlement.Spiral

/- Compare two stopping rules, including exchanges with empty words. -/
namespace Audit.Batch
open LeanBwt LeanBwt.Settlement
variable {I B : Type} [DecidableEq I] {m : ℕ}

/-- The smallest nontrivial jump can cross a one-sided target. -/
def small : WordIET ℕ ℕ := ⟨[0,1], [1,0], fun x => if x = 0 then 1 else 3, fun x => [x]⟩

theorem wf : small.WellFormed := by
  refine ⟨by decide, by decide, List.Perm.swap .., ?_⟩
  intro x _
  simp [small]
  split <;> decide

theorem skips :
    Boundary small.width small.bot 3 ∧
    (spiralStep small).2 = 2 ∧
    (elimToWidth 3 small wf).1.totalWidth = 3 ∧
    (spiralElimToWidth 3 small wf).totalWidth = 2 := by
  refine ⟨⟨[1],[0],rfl,rfl⟩,rfl,?_,?_⟩
  · rw [elimToWidth, dite_eq_right (by decide)]
    dsimp only
    rw [elimToWidth, dite_eq_left (by decide)]
    rfl
  · rw [spiralElimToWidth, dite_eq_right (by decide)]
    rw [spiralElimToWidth, dite_eq_left (by decide)]
    rfl

private theorem floor (s : WordIET B I) (h : s.WellFormed)
    (ht : Boundary s.width s.top m) (hb : Boundary s.width s.bot m) (lt : m < s.totalWidth) :
    m ≤ (spiralStep s).1.totalWidth := by
  have lt' : m < (s.bot.map s.width).sum := by
    rw [(h.2.2.1.symm.map s.width).sum_eq]
    exact lt
  have t : s.top ≠ [] := by intro e; simp [WordIET.totalWidth, e] at lt
  have b : s.bot ≠ [] := by intro e; simp [e] at lt'
  have top (v : ℕ) := (narrow (pop ht lt) h.1 t v).le
  have bot (v : ℕ) := (narrow (pop hb lt') h.2.1 b v).le.trans_eq
    ((h.2.2.1.symm.map _).sum_eq)
  have one := (keep _ h ht hb lt).1.le
  cases s with | mk xs ys w f =>
    cases xs with
    | nil => contradiction
    | cons =>
      cases ys with
      | nil => contradiction
      | cons =>
        unfold spiralStep
        dsimp only
        split_ifs
        · exact top _
        · exact bot _
        · exact one

private theorem shorter (s : WordIET B I) (h : s.WellFormed) (t : s.top ≠ []) :
    s.step.totalWidth < s.totalWidth :=
  (WordIET.step_totalWidth h t (fun e =>
    t (List.eq_nil_of_length_eq_zero (by rw [h.2.2.1.length_eq, e]; rfl)))).2

private theorem empty (s : WordIET B I) (e : s.top = []) : s.step = s := by
  cases s
  simp only at e
  subst e
  rfl

private theorem mono (k : ℕ) (s : WordIET B I) (h : s.WellFormed) :
    (WordIET.step^[k] s).totalWidth ≤ s.totalWidth := by
  induction k generalizing s with
  | zero => exact le_rfl
  | succ k ih =>
    rw [Function.iterate_succ_apply]
    apply (ih _ (WordIET.step_wellFormed h)).trans
    by_cases t : s.top = []
    · rw [empty _ t]
    · exact (shorter _ h t).le

private theorem batch (k : ℕ) (s : WordIET B I) (h : s.WellFormed)
    (ht : Boundary s.width s.top m) (hb : Boundary s.width s.bot m)
    (ge : m ≤ (WordIET.step^[k] s).totalWidth)
    (u : WordIET B I) (hu : u.WellFormed) (eq : u = WordIET.step^[k] s) :
    Boundary u.width u.top m ∧ Boundary u.width u.bot m ∧
    (elimToWidth m s h).1 = (elimToWidth m u hu).1 := by
  induction k generalizing s with
  | zero =>
    subst u
    exact ⟨ht,hb,rfl⟩
  | succ k ih =>
    rw [Function.iterate_succ_apply] at eq ge
    by_cases t : s.top = []
    · rw [empty _ t] at eq ge
      exact ih _ h ht hb ge eq
    have h' := WordIET.step_wellFormed h
    have lt := lt_of_le_of_lt (ge.trans (mono _ _ h')) (shorter _ h t)
    obtain ⟨a,b⟩ := keep _ h ht hb lt
    rw [elimToWidth, dite_eq_right (not_le_of_gt lt)]
    exact ih _ h' a b ge eq

theorem same (s : WordIET B I) (h : s.WellFormed)
    (ht : Boundary s.width s.top m) (hb : Boundary s.width s.bot m) :
    spiralElimToWidth m s h = (elimToWidth m s h).1 := by
  induction e : s.totalWidth using Nat.strong_induction_on generalizing s with
  | _ n ih =>
    subst e
    rw [spiralElimToWidth]
    split
    next le => rw [elimToWidth, dite_eq_left le]
    next gt =>
      have t : s.top ≠ [] := by intro a; simp [WordIET.totalWidth, a] at gt
      have eq := spiralStep_eq_iterate_step h
      have ge := floor s h ht hb (lt_of_not_ge gt)
      rw [eq] at ge
      obtain ⟨a,b,c⟩ := batch _ _ h ht hb ge _ (spiralStep_wellFormed h) eq
      rw [c]
      exact ih _ (spiralStep_totalWidth_lt h t) _ (spiralStep_wellFormed h) a b rfl

end Audit.Batch
#print axioms Audit.Batch.skips
#print axioms Audit.Batch.same
