/-
R9 f2-lite-in-frame: exactness of chain-end registration (CER) copies, core Lean 4 (no Mathlib).

f : Nat -> Nat is ANY link map (D-rank -> D-rank of the successor retained row; for a crafted or multi-cycle L
it is whatever Open's construction produced), c : Nat -> Nat the code (word identity) of a row.
twin f c a  :=  f (a+1) = f a + 1  /\  c (a+1) = c a      (the decoder test links[a+1] = links[a] + 1).
A walker observes twin bits only along its own orbit. Theorems:
  * chain_copy_upper / chain_copy_lower: if the walker saw h consecutive twin pairs with its upper (lower)
    neighbour, the partner emits exactly the walker's h codes and lands on walker's row +- 1 (translation resume);
  * cer_delivers: a lane that copies h codes from such a record and then walks k more steps from the recorded
    resume row emits exactly walk (h + k) from its own row: delivery stays chained, for every f.
-/

def iter (f : Nat → Nat) : Nat → Nat → Nat
  | 0, x => x
  | n + 1, x => iter f n (f x)

def walk (f : Nat → Nat) (c : Nat → Nat) : Nat → Nat → List Nat
  | 0, _ => []
  | n + 1, x => c x :: walk f c n (f x)

def twin (f : Nat → Nat) (c : Nat → Nat) (a : Nat) : Prop :=
  f (a + 1) = f a + 1 ∧ c (a + 1) = c a

theorem iter_succ (f : Nat → Nat) (n x : Nat) : iter f (n + 1) x = iter f n (f x) := rfl

theorem walk_add (f c : Nat → Nat) (h k x : Nat) :
    walk f c (h + k) x = walk f c h x ++ walk f c k (iter f h x) := by
  induction h generalizing x with
  | zero => simp [walk, iter]
  | succ h ih =>
    rw [Nat.succ_add]
    simp only [walk, iter]
    rw [ih (f x)]
    rfl

/-- walker at row a, partner a+1 (upper side) -/
theorem chain_copy_upper (f c : Nat → Nat) (h a : Nat)
    (H : ∀ j, j < h → twin f c (iter f j a)) :
    walk f c h (a + 1) = walk f c h a ∧ iter f h (a + 1) = iter f h a + 1 := by
  induction h generalizing a with
  | zero => exact ⟨rfl, rfl⟩
  | succ h ih =>
    have h0 := H 0 (Nat.succ_pos h)
    simp only [iter] at h0
    obtain ⟨hf, hc⟩ := h0
    have H' : ∀ j, j < h → twin f c (iter f j (f a)) := by
      intro j hj
      have := H (j + 1) (Nat.succ_lt_succ hj)
      simpa [iter] using this
    obtain ⟨ih1, ih2⟩ := ih (f a) H'
    refine ⟨?_, ?_⟩
    · simp only [walk]
      rw [hf, hc, ih1]
    · simp only [iter]
      rw [hf, ih2]

/-- walker at row a+1, partner a (lower side); the walker sees the pair index as (its row) - 1 -/
theorem chain_copy_lower (f c : Nat → Nat) (h a : Nat)
    (H : ∀ j, j < h → twin f c (iter f j (a + 1) - 1)) :
    walk f c h a = walk f c h (a + 1) ∧ iter f h (a + 1) = iter f h a + 1 := by
  induction h generalizing a with
  | zero => exact ⟨rfl, rfl⟩
  | succ h ih =>
    have h0 := H 0 (Nat.succ_pos h)
    simp only [iter, Nat.add_sub_cancel] at h0
    obtain ⟨hf, hc⟩ := h0
    have H' : ∀ j, j < h → twin f c (iter f j (f a + 1) - 1) := by
      intro j hj
      have := H (j + 1) (Nat.succ_lt_succ hj)
      simp only [iter] at this
      rw [hf] at this
      exact this
    obtain ⟨ih1, ih2⟩ := ih (f a) H'
    refine ⟨?_, ?_⟩
    · simp only [walk]
      rw [hf, hc, ih1]
    · simp only [iter]
      rw [hf, ih2]

/-- a target lane at the partner row p copies the walker's h codes, then walks k steps from the recorded
    resume row r = (walker's row after h steps) + 1; its output is its own walk of h + k steps. -/
theorem cer_delivers (f c : Nat → Nat) (h k a : Nat)
    (H : ∀ j, j < h → twin f c (iter f j a)) :
    walk f c h a ++ walk f c k (iter f h a + 1) = walk f c (h + k) (a + 1) := by
  obtain ⟨h1, h2⟩ := chain_copy_upper f c h a H
  rw [walk_add, h1, h2]

theorem cer_delivers_lower (f c : Nat → Nat) (h k a : Nat)
    (H : ∀ j, j < h → twin f c (iter f j (a + 1) - 1)) :
    walk f c h (a + 1) ++ walk f c k (iter f h a) = walk f c (h + k) a := by
  obtain ⟨h1, h2⟩ := chain_copy_lower f c h a H
  rw [walk_add, h1]

/-- one step of a stack of d consecutive twin pairs: row a+d moves with a (bundle rigidity of the whole stack). -/
theorem stack_step (f c : Nat → Nat) (a : Nat) :
    ∀ d, (∀ k, k < d → twin f c (a + k)) → f (a + d) = f a + d ∧ c (a + d) = c a := by
  intro d
  induction d with
  | zero => intro _; exact ⟨rfl, rfl⟩
  | succ d ih =>
    intro H
    obtain ⟨i1, i2⟩ := ih (fun k hk => H k (Nat.lt_succ_of_lt hk))
    obtain ⟨t1, t2⟩ := H d (Nat.lt_succ_self d)
    refine ⟨?_, ?_⟩
    · rw [← Nat.add_assoc, t1, i1]; rfl
    · rw [← Nat.add_assoc, t2, i2]

/-- cable at offset d: a walker that saw the stack (a, a+1, ..., a+d) stay twin for h steps delivers row a+d's
    h codes exactly, and a+d's resume row is the walker's row + d, for every f (multi-cycle L included). -/
theorem cable_copy (f c : Nat → Nat) (d : Nat) :
    ∀ h a, (∀ j, j < h → ∀ k, k < d → twin f c (iter f j a + k)) →
      walk f c h (a + d) = walk f c h a ∧ iter f h (a + d) = iter f h a + d := by
  intro h
  induction h with
  | zero => intro a _; exact ⟨rfl, rfl⟩
  | succ h ih =>
    intro a H
    obtain ⟨s1, s2⟩ := stack_step f c a d (fun k hk => by simpa [iter] using H 0 (Nat.succ_pos h) k hk)
    have H' : ∀ j, j < h → ∀ k, k < d → twin f c (iter f j (f a) + k) := by
      intro j hj k hk
      simpa [iter] using H (j + 1) (Nat.succ_lt_succ hj) k hk
    obtain ⟨r1, r2⟩ := ih (f a) H'
    refine ⟨?_, ?_⟩
    · simp only [walk]
      rw [s1, s2, r1]
    · simp only [iter]
      rw [s1, r2]

theorem cable_delivers (f c : Nat → Nat) (d h k a : Nat)
    (H : ∀ j, j < h → ∀ i, i < d → twin f c (iter f j a + i)) :
    walk f c h a ++ walk f c k (iter f h a + d) = walk f c (h + k) (a + d) := by
  obtain ⟨h1, h2⟩ := cable_copy f c d h a H
  rw [walk_add, h1, h2]

#print axioms cer_delivers
#print axioms cer_delivers_lower
#print axioms cable_delivers
