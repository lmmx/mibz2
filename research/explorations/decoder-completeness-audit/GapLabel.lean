import Scatter
import LeanBwt.Observability.ChaseSpelling

/- Equal widths on the same side require an occurrence identity. -/
open LeanBwt RankGaps BigLeaps Observability
namespace Audit.Gaps

def column := List.replicate 17 66 ++ [65]
def parts := split 16 0 0 (runs column)

/-- Image terminal 0, domain terminals 1 and 2, nonretained strip 3. -/
def forget : ℕ → Node
  | 0 => .gap true 2
  | 3 => .strip ⟨1,66,16,false⟩
  | _ => .gap false 1

def state (swap : Bool) : WordIET ℕ ℕ :=
  ⟨[0,1,3,2],if swap then [2,1,0,3] else [1,2,0,3],
    fun i => width (forget i),
    fun i => match forget i with | .gap .. => [] | .strip p => [p.byte]⟩

theorem wf (swap : Bool) : (state swap).WellFormed := by
  refine ⟨by cases swap <;> decide,by cases swap <;> decide,by cases swap <;> decide,?_⟩
  intro i hi
  change i ∈ [0,1,3,2] at hi
  simp only [List.mem_cons,List.not_mem_nil,or_false] at hi
  rcases hi with rfl|rfl|rfl|rfl <;> exact Nat.succ_pos _

theorem cuts (swap : Bool) :
    Boundary (state swap).width (state swap).top 2 ∧
    Boundary (state swap).width (state swap).bot 2 := by
  refine ⟨⟨[0],[1,3,2],rfl,rfl⟩,?_⟩
  cases swap
  · exact ⟨[1,2],[0,3],rfl,rfl⟩
  · exact ⟨[2,1],[0,3],rfl,rfl⟩

/-- The terminal for original row zero must exit to retained rank zero.
    Interchanging these exits does not affect a single strip. -/
theorem exit :
    (state false).eval 2 = 0 ∧ (state true).eval 2 = 1 ∧
    (state false).eval 19 = 1 ∧ (state true).eval 19 = 0 ∧
    ∀ (b : Bool) (i : Fin 16), (state b).eval (3 + i.val) = 4 + i.val ∧
      (state b).wordAt (3 + i.val) = [66] := by decide +kernel

def erase (s : WordIET ℕ ℕ) := (s.top.map forget,s.bot.map forget)

theorem view :
    rows parts = [0,17] ∧ erase (state false) = arena true parts ∧
    erase (state true) = arena true parts := by
  have sorted : image parts = [⟨17,65,1,true⟩,⟨0,66,1,true⟩,⟨1,66,16,false⟩] := by
    unfold image
    rw [show parts = [⟨0,66,1,true⟩,⟨1,66,16,false⟩] ++ [⟨17,65,1,true⟩] by rfl,
      List.mergeSort_append _ _ (by decide) (by decide)]
    simp
  unfold arena
  rw [sorted]
  decide +kernel

/-- A finite, directly evaluable sequence of the library's steps. -/
private theorem stopped {I B : Type} [DecidableEq I] (k : ℕ) (s : WordIET B I)
    (h : s.WellFormed) :
    let u := WordIET.step^[k] s
    u.totalWidth ≤ s.totalWidth ∧ (elimToWidth u.totalWidth s h).1 = u := by
  induction k generalizing s with
  | zero =>
    change s.totalWidth ≤ _ ∧ (elimToWidth s.totalWidth s h).1 = s
    rw [elimToWidth,dite_eq_left le_rfl]
    exact ⟨le_rfl,rfl⟩
  | succ k ih =>
    rw [Function.iterate_succ_apply]
    by_cases empty : s.top = []
    · have same : s.step = s := by
        cases s
        simp only at empty
        subst empty
        rfl
      rw [same]
      exact ih _ h
    have bot : s.bot ≠ [] := fun e => empty (List.eq_nil_of_length_eq_zero
      (by rw [h.2.2.1.length_eq,e]; rfl))
    obtain ⟨a,b⟩ := ih _ (WordIET.step_wellFormed h)
    have lt := a.trans_lt (WordIET.step_totalWidth h empty bot).2
    exact ⟨lt.le,by rw [elimToWidth,dite_eq_right (not_le.mpr lt)]; exact b⟩

def last (swap : Bool) := WordIET.step^[18] (state swap)

theorem halt (swap : Bool) :
    (elimToWidth 2 (state swap) (wf swap)).1 = last swap := by
  have h := (stopped 18 _ (wf swap)).2
  change (elimToWidth (last swap).totalWidth _ _).1 = last swap at h
  rwa [show (last swap).totalWidth = 2 by cases swap <;> decide +kernel] at h

def wire (t : WordIET ℕ ℕ) : List (ℕ × ℕ × List ℕ) :=
  [65,66].flatMap fun c =>
    let atSlot := fun b i => Slots.start column 16 0 b + i
    (queueWireByte (retainedRuns parts) c (fun b i => t.eval (atSlot b i))).zipIdx.map
      fun ((y,r),j) => (y,r,t.wordAt (atSlot c j) ++ [c])

def result (edges : List (ℕ × ℕ × List ℕ)) :=
  let f := fun r => ((edges.find? (fun e => e.1 == r)).getD (0,0,[])).2
  (spell (fun r => (f r).1) (fun r => (f r).2) 0 18).take 18

theorem links :
    wire (last false) = [(0,1,[65]),(1,0,List.replicate 17 66)] ∧
    wire (last true) = [(1,1,[65]),(0,0,List.replicate 17 66)] := by decide +kernel

theorem distinct :
    let out := fun b => unrleList (result (wire (elimToWidth 2 (state b) (wf b)).1))
    out false = some (65 :: List.replicate 212 66) ∧
    out true = some (List.replicate 213 66) := by
  dsimp only
  rw [halt,halt,links.1,links.2]
  decide +kernel

end Audit.Gaps
#print axioms Audit.Gaps.cuts
#print axioms Audit.Gaps.exit
#print axioms Audit.Gaps.view
#print axioms Audit.Gaps.halt
#print axioms Audit.Gaps.links
#print axioms Audit.Gaps.distinct
