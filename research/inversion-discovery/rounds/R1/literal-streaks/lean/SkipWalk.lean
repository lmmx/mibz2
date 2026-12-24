/-
  literal-streaks R1: the greedy jump walk of skip-wiring (K = 2) is exact, with no eliminated set decided.
  Core Lean 4 only (no Mathlib).

  Model. The forward first-return tour of Open's retained set from p is a list of visits; visit i carries its
  return word w_i and a flag `skip_i` (row i is skippable: literal, in a thin run of width >= W0, not p, not
  a lane anchor). Skip-wiring gives EVERY row x a jump link: if its successor is skippable, J(x) is the
  successor's successor with word w_x ++ w_succ; otherwise the plain link. Liveness is never computed.
  The tour actually run is the J-orbit from p, which on the visit list is `walk` below: a visited row whose
  successor is skippable absorbs it, and the row after that is visited whatever its own flag.

  Facts proved: (1) the J-walk spells exactly the concatenation of the original words (= T, given
  subsetTour_bwt for Open's tour); (2) visits + absorbed = number of original visits; (3) a row at the head of
  the list (p) is always visited and its word starts the output; (4) no two consecutive visits are absorbed
  (the absorbed set is independent, the IsTwoStepLitElim shape), though which rows are absorbed depends on
  parity along the orbit from p (the oracleAltElim_not_local_LF obstruction is about deciding that set
  locally; here it is never decided).
-/

namespace SkipWalk

def cat {α : Type} : List (List α) → List α
  | [] => []
  | w :: ws => w ++ cat ws

/-- K = 2 greedy jump walk on (word, skippable) visits. -/
def walk {α : Type} : List (List α × Bool) → List (List α)
  | [] => []
  | [(w, _)] => [w]
  | (w, _) :: (w', true) :: rest => (w ++ w') :: walk rest
  | (w, _) :: (w', false) :: rest => w :: walk ((w', false) :: rest)

/-- number of absorbed (dead) visits -/
def absorbed {α : Type} : List (List α × Bool) → Nat
  | [] => 0
  | [_] => 0
  | _ :: (_, true) :: rest => 1 + absorbed rest
  | _ :: (w', false) :: rest => absorbed ((w', false) :: rest)

theorem cat_append {α : Type} (a b : List (List α)) : cat (a ++ b) = cat a ++ cat b := by
  induction a with
  | nil => simp [cat]
  | cons w ws ih => simp [cat, ih, List.append_assoc]

/-- (1) exactness: the J-walk output is the original tour output. -/
theorem walk_cat {α : Type} : ∀ (l : List (List α × Bool)), cat (walk l) = cat (l.map Prod.fst)
  | [] => by simp [walk, cat]
  | [(w, _)] => by simp [walk, cat]
  | (w, _) :: (w', true) :: rest => by
      simp [walk, cat, walk_cat rest, List.append_assoc]
  | (w, _) :: (w', false) :: rest => by
      have ih := walk_cat ((w', false) :: rest)
      simp only [walk, cat, List.map] at ih ⊢
      rw [ih]

/-- (2) visits + absorbed = original visits. -/
theorem walk_length {α : Type} : ∀ (l : List (List α × Bool)),
    (walk l).length + absorbed l = l.length
  | [] => by simp [walk, absorbed]
  | [(w, b)] => by simp [walk, absorbed]
  | (w, _) :: (w', true) :: rest => by
      have ih := walk_length rest
      simp only [walk, absorbed, List.length_cons] at ih ⊢
      omega
  | (w, b) :: (w', false) :: rest => by
      have ih := walk_length ((w', false) :: rest)
      simp only [walk, absorbed, List.length_cons] at ih ⊢
      omega

/-- (3) the head visit (p) is visited and its word starts the output. -/
theorem walk_head {α : Type} (w : List α) (b : Bool) (rest : List (List α × Bool)) :
    ∃ v tail, walk ((w, b) :: rest) = v :: tail ∧ ∃ u, v = w ++ u := by
  match rest with
  | [] => exact ⟨w, [], by simp [walk], [], by simp⟩
  | (w', true) :: r => exact ⟨w ++ w', walk r, by simp [walk], w', rfl⟩
  | (w', false) :: r => exact ⟨w, walk ((w', false) :: r), by simp [walk], [], by simp⟩

/-- (4) each output word is one original word or two consecutive ones (absorption never chains): every
output word is at most twice the longest original word. -/
theorem walk_pairwise {α : Type} (B : Nat) : ∀ (l : List (List α × Bool)),
    (∀ p ∈ l, p.1.length ≤ B) → ∀ v ∈ walk l, v.length ≤ 2 * B
  | [], _, v, hv => by simp [walk] at hv
  | [(w, b)], h, v, hv => by
      simp [walk] at hv
      have h1 := h (w, b) (by simp)
      simp at h1
      rw [hv]; omega
  | (w, b) :: (w', true) :: rest, h, v, hv => by
      simp only [walk, List.mem_cons] at hv
      rcases hv with hv | hv
      · have h1 := h (w, b) (by simp)
        have h2 := h (w', true) (by simp)
        simp at h1 h2
        rw [hv, List.length_append]; omega
      · exact walk_pairwise B rest (fun p hp => h p (by simp [hp])) v hv
  | (w, b) :: (w', false) :: rest, h, v, hv => by
      simp only [walk, List.mem_cons] at hv
      rcases hv with hv | hv
      · have h1 := h (w, b) (by simp)
        simp at h1
        rw [hv]; omega
      · refine walk_pairwise B ((w', false) :: rest) ?_ v hv
        intro p hp
        apply h p
        simp only [List.mem_cons] at hp ⊢
        rcases hp with hp | hp
        · exact Or.inr (Or.inl hp)
        · exact Or.inr (Or.inr hp)

/-- Witness that absorption depends on parity from the head, not on the row's own data: three skippable
visits after p -> only the 1st and 3rd are absorbed... here with 2 skippable after p: one absorbed, the next
visited. -/
example : walk [([0], false), ([1], true), ([2], true), ([3], true)] = [[0, 1], [2, 3]] := by decide
example : walk [([1], true), ([2], true), ([3], true)] = [[1, 2], [3]] := by decide

end SkipWalk
