/-
Check of R7 segment-stitch-delivery, exactness side: a closed psi-cycle through the root of length
c < n is SEEN by the stitch as a revisit (the walk of n rows holds the root at positions 0 and c), so the
acceptance test (no revisit, n rows) is a single-cycle certificate for psi-exact links.  Core Lean only.
Same `iter` / `walk` as the candidate's Stitch.lean (redefined here; independent file).
-/
namespace RevisitCheck

def iter {α : Type} (f : α → α) : Nat → α → α
  | 0, x => x
  | k + 1, x => iter f k (f x)

def walk {α : Type} (f : α → α) : α → Nat → List α
  | _, 0 => []
  | x, k + 1 => x :: walk f (f x) k

/-- position i of the walk is f^i x -/
theorem walk_get {α : Type} (f : α → α) :
    ∀ (k i : Nat) (x : α), i < k → (walk f x k)[i]? = some (iter f i x) := by
  intro k
  induction k with
  | zero => intro i x h; omega
  | succ k ih =>
    intro i x h
    cases i with
    | zero => simp [walk, iter]
    | succ i =>
      simp only [walk, List.getElem?_cons_succ, iter]
      exact ih i (f x) (by omega)

/-- a closed cycle of length c (0 < c < n) through the root shows up as the root at positions 0 and c -/
theorem revisit_of_short_cycle {α : Type} (f : α → α) (x : α) (c n : Nat)
    (hc : 0 < c) (hcn : c < n) (h : iter f c x = x) :
    (walk f x n)[0]? = some x ∧ (walk f x n)[c]? = some x ∧ 0 ≠ c := by
  refine ⟨?_, ?_, by omega⟩
  · have := walk_get f n 0 x (by omega); simpa [iter] using this
  · rw [walk_get f n c x hcn, h]

/-- conversely, if the root's first return is exactly n, rows 0..n-1 of the walk are pairwise distinct
    from the root (no early return), which is what "no revisit within n steps" checks at the root -/
theorem no_early_return {α : Type} (f : α → α) (x : α) (n : Nat)
    (hmin : ∀ c, 0 < c → c < n → iter f c x ≠ x) :
    ∀ c, 0 < c → c < n → (walk f x n)[c]? ≠ some x := by
  intro c hc hcn
  rw [walk_get f n c x hcn]
  intro e
  exact hmin c hc hcn (Option.some.inj e)

end RevisitCheck
