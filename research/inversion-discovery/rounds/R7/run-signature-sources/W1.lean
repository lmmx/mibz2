/-
R7 run-signature-sources, Theorem W1 (core Lean 4, no Mathlib).
f : Nat -> Nat is the L column (byte of row x), C the bucket starts, occ f c k = #{ j < k | f j = c }.
LF(x) = C(f x) + occ f (f x) x.
(1) occ_shift: two equal windows f(a+i) = f(b+i), i < w, shift every per-byte count by the same amount.
(2) lf_offset: hence LF(b+i) - LF(a+i) = occ_c(b) - occ_c(a) for c = L[a+i]: one offset per byte,
    every byte-c member of the window moves by the same amount (the child pair LF(A_c), LF(B_c)).
(3) agree_succ: depth-(k+1) left-context agreement of rows x, y is the byte equality at level 0 AND
    depth-k agreement of LF x, LF y: each level is its own comparison (the window certifies level 0 only).
-/
def occ (f : Nat → Nat) (c : Nat) : Nat → Nat
  | 0 => 0
  | k + 1 => occ f c k + (if f k = c then 1 else 0)

theorem occ_shift (f : Nat → Nat) (c a b w : Nat)
    (h : ∀ i, i < w → f (a + i) = f (b + i)) :
    ∀ i, i ≤ w → occ f c (b + i) + occ f c a = occ f c (a + i) + occ f c b := by
  intro i
  induction i with
  | zero => intro _; simp [Nat.add_comm]
  | succ k ih =>
    intro hk
    have ih' := ih (by omega)
    have hf := h k (by omega)
    show occ f c (b + k + 1) + occ f c a = occ f c (a + k + 1) + occ f c b
    simp only [occ]
    rw [hf]
    generalize (if f (b + k) = c then 1 else 0) = t
    omega

def LF (f C : Nat → Nat) (x : Nat) : Nat := C (f x) + occ f (f x) x

theorem lf_offset (f C : Nat → Nat) (a b w i : Nat)
    (h : ∀ j, j < w → f (a + j) = f (b + j)) (hi : i < w) :
    LF f C (b + i) + occ f (f (a + i)) a = LF f C (a + i) + occ f (f (a + i)) b := by
  have hs := occ_shift f (f (a + i)) a b w h i (by omega)
  have hb : f (b + i) = f (a + i) := (h i hi).symm
  simp only [LF, hb]
  omega

def iter (g : Nat → Nat) : Nat → Nat → Nat
  | 0, x => x
  | n + 1, x => iter g n (g x)

def agree (f g : Nat → Nat) (k x y : Nat) : Prop := ∀ j, j < k → f (iter g j x) = f (iter g j y)

theorem agree_succ (f g : Nat → Nat) (k x y : Nat) :
    agree f g (k + 1) x y ↔ (f x = f y ∧ agree f g k (g x) (g y)) := by
  constructor
  · intro h
    refine ⟨h 0 (by omega), ?_⟩
    intro j hj
    exact h (j + 1) (by omega)
  · intro hh j hj
    cases j with
    | zero => exact hh.1
    | succ j => exact hh.2 j (by omega)

#print axioms lf_offset
#print axioms agree_succ
