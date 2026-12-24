import Std

/-!
Integer placement from translation pieces. This is independent of the
choice of LF versus the inverse forward first return. The forward word
into i has length w i. The only order assumption used for cutting into
pieces is encoded by 'tr' and 'flat' (LF translation and constant lengths on
each piece). The cut row is never in a piece.
-/
namespace Gap

def diff {α : Type} (x : α → Int) (i j : α) := x j - x i

def EqAt {α : Type} (T : α → α) (w x : α → Int) (i : α) :=
  x i - x (T i) = w i

/-- One representative equation and equality of adjacent differences
are equivalent to all the equations on a constant-weight translation. -/
theorem interval (T : Nat → Nat) (w x : Nat → Int) (a n : Nat)
    (tr : ∀ i, a ≤ i → i < a+n → T (i+1) = T i + 1)
    (flat : ∀ i, a ≤ i → i < a+n → w (i+1) = w i) :
    (∀ i, a ≤ i → i ≤ a+n → EqAt T w x i) ↔
    EqAt T w x a ∧
      ∀ i, a ≤ i → i < a+n → diff x i (i+1) = diff x (T i) (T i + 1) := by
  constructor
  · intro h
    refine ⟨h a (by omega) (by omega), ?_⟩
    intro i lo hi
    have u := h i lo (by omega)
    have v := h (i+1) (by omega) (by omega)
    unfold EqAt at u v
    rw [tr i lo hi, flat i lo hi] at v
    unfold diff
    omega
  · rintro ⟨base, step⟩ i lo hi
    induction i with
    | zero => rwa [show 0 = a by omega]
    | succ i ih =>
      by_cases h : i + 1 = a
      · rwa [h]
      have lo : a ≤ i := by omega
      have u := ih lo (by omega)
      have v := step i lo (by omega)
      unfold EqAt at u ⊢
      unfold diff at v
      rw [tr i lo (by omega), flat i lo (by omega)]
      omega

variable {α : Type} (T : α → α) (w : α → Int)

/-- Forward path from the marked row. Its index counts edges, not bytes. -/
theorem placed (p : α) (x : α → Int) (zero : x p = 0)
    (ok : ∀ i, i ≠ p → EqAt T w x i)
    (path : Nat → α) (bytes : Nat → Int) (n : Nat)
    (start : path 0 = p) (empty : bytes 0 = 0)
    (back : ∀ j, j < n → T (path (j+1)) = path j)
    (nocut : ∀ j, j < n → path (j+1) ≠ p)
    (advance : ∀ j, j < n → bytes (j+1) = bytes j + w (path (j+1))) :
    x (path n) = bytes n := by
  induction n with
  | zero => rw [start, zero, empty]
  | succ n ih =>
    have h := ih (fun j hj => back j (by omega))
      (fun j hj => nocut j (by omega)) (fun j hj => advance j (by omega))
    have e := ok _ (nocut n (by omega))
    unfold EqAt at e
    rw [back n (by omega), h] at e
    rw [advance n (by omega)]
    omega

/-- The original system has no solution when a nonempty closed walk
misses the cut and all its weights are positive. -/
theorem missed (p : α) (x : α → Int) (ok : ∀ i, i ≠ p → EqAt T w x i)
    (pos : ∀ i, 0 < w i) (path : Nat → α) (n : Nat)
    (back : ∀ j, j ≤ n → T (path (j+1)) = path j)
    (nocut : ∀ j, j ≤ n → path (j+1) ≠ p)
    (closed : path (n+1) = path 0) : False := by
  have inc : ∀ j, j ≤ n → x (path j) < x (path (j+1)) := by
    intro j hj
    have e := ok _ (nocut j hj)
    unfold EqAt at e
    rw [back j hj] at e
    have := pos (path (j+1))
    omega
  have h : ∀ j, j ≤ n → x (path 0) < x (path (j+1)) := by
    intro j
    induction j with
    | zero => exact inc 0
    | succ j ih =>
      intro h
      exact Int.lt_trans (ih (by omega)) (inc (j+1) h)
  have endLt := h n (by omega)
  rw [closed] at endLt
  omega

/-- An integer right inverse for every RHS on the uncut rows. A depth
certificate exists exactly when each row reaches the cut. This recursive
definition proves existence, it is not the proposed fast constructor. -/
def integrate [DecidableEq α] (p : α) (depth : α → Nat)
    (dec : ∀ i, i ≠ p → depth (T i) < depth i) (i : α) : Int :=
  if _h : i = p then 0 else w i + integrate p depth dec (T i)
termination_by depth i
decreasing_by exact dec i _h

theorem integralInverse [DecidableEq α] (p : α) (depth : α → Nat)
    (dec : ∀ i, i ≠ p → depth (T i) < depth i) :
    ∃ x : α → Int, (x p = 0 ∧ ∀ i, i ≠ p → EqAt T w x i) ∧
      ∀ y : α → Int, y p = 0 → (∀ i, i ≠ p → EqAt T w y i) → y = x := by
  let x := integrate T w p depth dec
  have zp : x p = 0 := by simp [x, integrate]
  have valid : ∀ i, i ≠ p → EqAt T w x i := by
    intro i hi
    unfold EqAt x
    rw [integrate, dite_eq_right hi]
    omega
  refine ⟨x, ⟨zp, valid⟩, ?_⟩
  intro y yz yh
  funext i
  suffices h : ∀ n, ∀ j, depth j ≤ n → y j = x j from h (depth i) i (by omega)
  intro n
  induction n with
  | zero =>
    intro j hj
    by_cases eq : j = p
    · rw [eq, yz, zp]
    · have := dec j eq
      omega
  | succ n ih =>
    intro j hj
    by_cases eq : j = p
    · rw [eq, yz, zp]
    · have := dec j eq
      have prev := ih (T j) (by omega)
      have a := valid j eq
      have b := yh j eq
      unfold EqAt at a b
      omega

end Gap
