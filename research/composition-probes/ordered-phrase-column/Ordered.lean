import LeanBwt.Cost

/-!
# A last column of monotone phrases

A local extension of `LeanBwt.Cost`. The ordered symbols can themselves
be words. This file derives the stable order of the new symbols from
`lf_lt_lf_iff`, documents the return path used by the oracle and proves
a cut balance for a run-based producer. It does not certify Rust code,
wall time, or the existence of cheap data structures.
-/

namespace Ordered
open LeanBwt

variable {n : ℕ} {α : Type*} [LinearOrder α]

noncomputable def step (L : Fin n → α) (x : Fin n) : Fin n := (lf L).symm x
noncomputable def first (L : Fin n → α) (x : Fin n) : α := L (step L x)
def Kept (L : Fin n → α) (g : α → ℕ) (x : Fin n) : Prop :=
  g (first L x) ≤ g (L x)

theorem ordered_step {L : Fin n → α} {x y : Fin n} (h : x < y) :
    first L x < first L y ∨ first L x = first L y ∧ step L x < step L y := by
  apply (lf_lt_lf_iff L (step L x) (step L y)).mp
  simpa [step] using h

theorem first_mono (L : Fin n → α) : Monotone (first L) := by
  intro x y h
  rcases h.lt_or_eq with h | rfl
  · rcases ordered_step (L := L) h with h | ⟨h, _⟩
    · exact h.le
    · exact h.le
  · exact le_rfl

/-- Start at x, emit a nonempty word and stop on reaching the first kept row. -/
inductive Path (L : Fin n → α) (g : α → ℕ) : Fin n → List α → Fin n → Prop where
  | stop (x) (h : Kept L g (step L x)) : Path L g x [first L x] (step L x)
  | more (x) {w z} (h : ¬Kept L g (step L x)) (tail : Path L g (step L x) w z) :
      Path L g x (first L x :: w) z

variable {L : Fin n → α} {g : α → ℕ}
variable {x y z t : Fin n} {u v : List α}

/-- A bounded increasing tier number excludes an entirely deleted orbit. -/
theorem path_exists (g : α → ℕ) (L : Fin n → α) (bound : ℕ) (hb : ∀ a, g a ≤ bound)
    (x : Fin n) : ∃ w z, Path L g x w z ∧ 0 < w.length ∧
      w.length + g (first L x) ≤ bound + 1 := by
  suffices ∀ d : ℕ, ∀ x, bound - g (first L x) ≤ d →
      ∃ w z, Path L g x w z ∧ 0 < w.length ∧ w.length + g (first L x) ≤ bound + 1 from
    this bound x (Nat.sub_le _ _)
  intro d
  induction d with
  | zero =>
    intro x hx
    have h := hb (first L (step L x))
    have hb' := hb (first L x)
    refine ⟨_, _, .stop x ?_, by simp, ?_⟩
    · change g (first L (step L x)) ≤ g (first L x)
      omega
    · simp only [List.length_singleton]
      omega
  | succ d ih =>
    intro x hx
    by_cases k : Kept L g (step L x)
    · refine ⟨_, _, .stop x k, by simp, ?_⟩
      have := hb (first L x)
      simp only [List.length_singleton]
      omega
    · have h : g (first L x) < g (first L (step L x)) := lt_of_not_ge k
      obtain ⟨w,z,tail,_,hw⟩ := ih (step L x) (by omega)
      refine ⟨_, _, .more x k tail, by simp, ?_⟩
      simp only [List.length_cons]
      omega

theorem Path.end_kept (p : Path L g x u z) : Kept L g z := by
  induction p with
  | stop _ k => exact k
  | more _ _ _ ih => exact ih

theorem Path.arrival (p : Path L g x u z) : (step L)^[u.length] x = z := by
  induction p with
  | stop => rfl
  | more _ _ _ ih => simpa only [List.length_cons, Function.iterate_succ_apply] using ih

/-- Exactly the first emitted bytes of the ordinary walk. -/
theorem Path.labels (p : Path L g x u z) (j : ℕ) (hj : j < u.length) :
    u[j] = first L ((step L)^[j] x) := by
  induction p generalizing j with
  | stop =>
    have : j = 0 := by simpa using hj
    subst j
    rfl
  | more x _ _ ih =>
    cases j with
    | zero => rfl
    | succ j =>
      rw [List.getElem_cons_succ, Function.iterate_succ_apply]
      exact ih j _

private theorem Path.nonempty (p : Path L g x u z) : ∃ a l, u = a :: l := by
  cases p <;> exact ⟨_,_,rfl⟩

/-- The high-impact order property. Among equal first bytes the successor
order is stable. If the left word continues, monotonicity forces the
right word to continue too. A prefix must sort first. -/
theorem Path.order (hg : Monotone g) (p : Path L g x u z)
    (q : Path L g y v t) (h : x < y) :
    List.Lex (· < ·) u v ∨ (u = v ∧ z < t) := by
  induction p generalizing y v t with
  | stop x k =>
    rcases ordered_step (L:=L) h with lt | ⟨eq,ord⟩
    · cases q <;> exact .inl (.rel lt)
    · cases q with
      | stop =>
        rw [eq]
        exact .inr ⟨rfl,ord⟩
      | more _ _ tail =>
        obtain ⟨_,_,rfl⟩ := tail.nonempty
        rw [eq]
        exact .inl (.cons .nil)
  | more x rise _ ih =>
    rcases ordered_step (L:=L) h with lt | ⟨eq,ord⟩
    · cases q <;> exact .inl (.rel lt)
    · cases q with
      | stop y last =>
        exfalso
        apply rise
        change g (first L (step L x)) ≤ g (first L x)
        rw [eq]
        exact le_trans (hg (first_mono L ord.le)) last
      | more _ _ tail =>
        rw [eq]
        rcases ih tail ord with lex | ⟨rfl,hz⟩
        · exact .inl (.cons lex)
        · exact .inr ⟨rfl,hz⟩

/-- A column certificate consists of the increasing embedding of retained
rows and the nonempty labeled paths ending at those rows. It determines
the result of ordinary stable BWT inversion on the new alphabet. -/
theorem phrase_sort {m : ℕ} (hg : Monotone g)
    (k : Fin m → Fin n) (hk : StrictMono k) (U : Fin m → List α)
    (τ : Equiv.Perm (Fin m))
    (paths : ∀ i, Path L g (k i) (U (τ i)) (k (τ i))) :
    (lf U).symm = τ := by
  let e := τ.trans (lf U)
  have inc : StrictMono e := by
    intro i j ij
    apply (lf_lt_lf_iff U (τ i) (τ j)).mpr
    rcases (paths i).order hg (paths j) (hk ij) with lt | ⟨eq,lt⟩
    · exact .inl ((List.lt_iff_lex_lt _ _).mpr lt)
    · exact .inr ⟨eq,hk.lt_iff_lt.mp lt⟩
  have inv : StrictMono e.symm := fun i j h => inc.lt_iff_lt.mp (by simpa)
  apply Equiv.ext
  intro i
  apply (lf U).injective
  rw [Equiv.apply_symm_apply]
  change i = e i
  exact le_antisymm (inc.id_le i) (by simpa using inv.id_le (e i))

/-!
## Fragment balance

Use nonempty slices. Include position zero of each slice in both
cut sets. Their intersection counts those starts plus the accidental
alignments. Consider two adjacent deleted cells in a slice. If they
have different final bytes their prefixes differ. If they have the
same final byte, they were split at a change of incoming prefix.
Hence every deleted join contributes exactly one prefix span. Only
adjacent kept rows can merge into one empty span. This is the input
hypothesis `supply` below, checked from both sides by `oracle.rs`.
-/

section Balance
variable {β : Type*} [DecidableEq β]

theorem cut_balance (Q P : Finset β) (deleted : β → Prop) [DecidablePred deleted]
    (holes runs merges : ℕ)
    (supply : P.card = ((Q ∪ P).filter deleted).card + holes)
    (coalesce : ((Q ∪ P).filter (fun b => ¬ deleted b)).card = runs + merges) :
    runs + merges + (Q ∩ P).card = Q.card + holes := by
  have h := Finset.card_union_add_card_inter Q P
  have hd := Finset.card_filter_add_card_filter_not (s := Q ∪ P) deleted
  omega

/-- Strict run savings need *more* alignments and coalescences than
additional F cuts and holes, irrespective of deleted byte count. -/
theorem contraction_iff {input added slices aligned holes runs merges : ℕ}
    (balance : runs + merges + (slices + aligned) = input + added + holes) :
    runs < input ↔ added + holes < merges + slices + aligned := by
  omega

/-- At most one join per row, even with an adversarial parse. -/
theorem span_budget (Q P domain : Finset β) (q : Q ⊆ domain) (p : P ⊆ domain) :
    (Q ∪ P).card ≤ domain.card := Finset.card_le_card (Finset.union_subset q p)

end Balance

end Ordered
