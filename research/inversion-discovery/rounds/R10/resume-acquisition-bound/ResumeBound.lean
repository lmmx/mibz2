/-
R10 resume-acquisition-bound (core Lean 4.37.1, no Mathlib).

Part S (swap law, the engine of Lemma F). f : Nat -> Nat is the L column, occ f c k = #{ j < k | f j = c },
LF(x) = C(f x) + occ f (f x) x. Swapping two adjacent rows i, i+1 of L composes LF with the transposition (i i+1):
  lf_swap_i   : LF' i     = LF (i+1)
  lf_swap_i1  : LF' (i+1) = LF i
  lf_swap_other: LF' j    = LF j   for j <> i, i+1
(C is unchanged: a swap keeps the byte counts.) Every other occurrence count is unchanged (occ_swap_le, occ_swap_ge).

Part D (decision trees: the probe-counting step of Theorem R). A deterministic adaptive probe algorithm is a tree
that reads cell i and branches on its value. On input x it reads the cells qpath t x.
  agree_eval : inputs that agree on every cell read on x's path give the same output;
  hit        : so if the outputs differ, x's path reads a cell where they differ;
  disjoint_hits_le : if pairwise disjoint (Bool) blocks each contain a cell of a list, the list is at least as long
                     as the number of blocks (pigeonhole);
  bs_le_probes : if y_1..y_k each differ from x only inside block B_j, the blocks are pairwise disjoint, and each
                 output differs from x's, then x's path reads at least k cells.
-/

def occ (f : Nat → Nat) (c : Nat) : Nat → Nat
  | 0 => 0
  | k + 1 => occ f c k + (if f k = c then 1 else 0)

def LF (f C : Nat → Nat) (x : Nat) : Nat := C (f x) + occ f (f x) x

def swp (f : Nat → Nat) (i : Nat) (j : Nat) : Nat :=
  if j = i then f (i + 1) else if j = i + 1 then f i else f j

theorem occ_swap_le (f : Nat → Nat) (i c : Nat) : ∀ k, k ≤ i → occ (swp f i) c k = occ f c k := by
  intro k
  induction k with
  | zero => intro _; rfl
  | succ k ih =>
    intro hk
    have e : swp f i k = f k := by
      unfold swp
      have h1 : k ≠ i := by omega
      have h2 : k ≠ i + 1 := by omega
      simp [h1, h2]
    simp only [occ, e, ih (by omega)]

theorem occ_swap_two (f : Nat → Nat) (i c : Nat) : occ (swp f i) c (i + 2) = occ f c (i + 2) := by
  have h0 := occ_swap_le f i c i (Nat.le_refl i)
  have ea : swp f i i = f (i + 1) := by unfold swp; simp
  have eb : swp f i (i + 1) = f i := by
    unfold swp
    have : i + 1 ≠ i := by omega
    simp [this]
  show occ (swp f i) c i + (if swp f i i = c then 1 else 0) + (if swp f i (i + 1) = c then 1 else 0)
     = occ f c i + (if f i = c then 1 else 0) + (if f (i + 1) = c then 1 else 0)
  rw [h0, ea, eb]
  generalize (if f i = c then 1 else 0) = u
  generalize (if f (i + 1) = c then 1 else 0) = v
  omega

theorem occ_swap_ge (f : Nat → Nat) (i c : Nat) : ∀ m, occ (swp f i) c (i + 2 + m) = occ f c (i + 2 + m) := by
  intro m
  induction m with
  | zero => exact occ_swap_two f i c
  | succ m ih =>
    have e : swp f i (i + 2 + m) = f (i + 2 + m) := by
      unfold swp
      have h1 : i + 2 + m ≠ i := by omega
      have h2 : i + 2 + m ≠ i + 1 := by omega
      simp [h1, h2]
    show occ (swp f i) c (i + 2 + m) + (if swp f i (i + 2 + m) = c then 1 else 0)
       = occ f c (i + 2 + m) + (if f (i + 2 + m) = c then 1 else 0)
    rw [ih, e]

theorem lf_swap_i (f C : Nat → Nat) (i : Nat) (hne : f i ≠ f (i + 1)) :
    LF (swp f i) C i = LF f C (i + 1) := by
  have ea : swp f i i = f (i + 1) := by unfold swp; simp
  have h0 := occ_swap_le f i (f (i + 1)) i (Nat.le_refl i)
  have hneq : (f i = f (i + 1)) = False := by simp [hne]
  unfold LF
  rw [ea, h0]
  show C (f (i + 1)) + occ f (f (i + 1)) i
     = C (f (i + 1)) + (occ f (f (i + 1)) i + (if f i = f (i + 1) then 1 else 0))
  simp [hne]

theorem lf_swap_i1 (f C : Nat → Nat) (i : Nat) (hne : f i ≠ f (i + 1)) :
    LF (swp f i) C (i + 1) = LF f C i := by
  have ea : swp f i i = f (i + 1) := by unfold swp; simp
  have eb : swp f i (i + 1) = f i := by
    unfold swp
    have : i + 1 ≠ i := by omega
    simp [this]
  have h0 := occ_swap_le f i (f i) i (Nat.le_refl i)
  unfold LF
  rw [eb]
  show C (f i) + (occ (swp f i) (f i) i + (if swp f i i = f i then 1 else 0)) = C (f i) + occ f (f i) i
  rw [h0, ea]
  have : (f (i + 1) = f i) ↔ False := ⟨fun h => hne h.symm, False.elim⟩
  simp [this]

theorem lf_swap_other (f C : Nat → Nat) (i j : Nat) (h1 : j ≠ i) (h2 : j ≠ i + 1) :
    LF (swp f i) C j = LF f C j := by
  have e : swp f i j = f j := by unfold swp; simp [h1, h2]
  unfold LF
  rw [e]
  by_cases hj : j ≤ i
  · rw [occ_swap_le f i (f j) j hj]
  · have : j = i + 2 + (j - (i + 2)) := by omega
    rw [this, occ_swap_ge f i (f (i + 2 + (j - (i + 2)))) (j - (i + 2))]

/-! Part D: decision trees over cells `Nat → Nat`. -/

inductive DT where
  | leaf (v : Nat) : DT
  | node (i : Nat) (k : Nat → DT) : DT

def DT.eval : DT → (Nat → Nat) → Nat
  | .leaf v, _ => v
  | .node i k, x => (k (x i)).eval x

def DT.qpath : DT → (Nat → Nat) → List Nat
  | .leaf _, _ => []
  | .node i k, x => i :: (k (x i)).qpath x

theorem agree_eval : ∀ (t : DT) (x y : Nat → Nat), (∀ i, i ∈ t.qpath x → x i = y i) → t.eval x = t.eval y := by
  intro t
  induction t with
  | leaf v => intro x y _; rfl
  | node i k ih =>
    intro x y h
    have hi : x i = y i := h i (by simp [DT.qpath])
    have rest : ∀ j, j ∈ (k (x i)).qpath x → x j = y j := by
      intro j hj
      exact h j (by simp [DT.qpath, hj])
    have := ih (x i) x y rest
    simp only [DT.eval]
    rw [this, hi]

theorem hit (t : DT) (x y : Nat → Nat) (h : t.eval x ≠ t.eval y) : ∃ i, i ∈ t.qpath x ∧ x i ≠ y i := by
  apply Classical.byContradiction
  intro hn
  apply h
  apply agree_eval
  intro i hi
  apply Classical.byContradiction
  intro hxy
  exact hn ⟨i, hi, hxy⟩

/-- pairwise disjoint Bool blocks -/
def Disj : List (Nat → Bool) → Prop
  | [] => True
  | B :: Bs => (∀ B', B' ∈ Bs → ∀ i, ¬ (B i = true ∧ B' i = true)) ∧ Disj Bs

theorem count_true_le_one : ∀ (Bs : List (Nat → Bool)) (a : Nat), Disj Bs →
    (Bs.filter (fun B => B a)).length ≤ 1 := by
  intro Bs
  induction Bs with
  | nil => intro a _; simp
  | cons B Bs ih =>
    intro a hd
    have hrest := ih a hd.2
    by_cases hb : B a = true
    · have none : Bs.filter (fun B => B a) = [] := by
        apply List.filter_eq_nil_iff.mpr
        intro B' hB' hB'a
        exact hd.1 B' hB' a ⟨hb, by simpa using hB'a⟩
      simp [List.filter_cons, hb, none]
    · have hf : B a = false := by simpa using hb
      simp [List.filter_cons, hf]
      exact hrest

theorem disj_filter : ∀ (Bs : List (Nat → Bool)) (p : (Nat → Bool) → Bool), Disj Bs → Disj (Bs.filter p) := by
  intro Bs p
  induction Bs with
  | nil => intro _; simp [Disj]
  | cons B Bs ih =>
    intro hd
    by_cases hp : p B = true
    · simp only [List.filter_cons, hp, ite_true]
      refine ⟨?_, ih hd.2⟩
      intro B' hB' i
      exact hd.1 B' ((List.mem_filter.mp hB').1) i
    · have hf : p B = false := by simpa using hp
      simp only [List.filter_cons, hf]
      exact ih hd.2

theorem length_filter_split (Bs : List (Nat → Bool)) (a : Nat) :
    Bs.length = (Bs.filter (fun B => B a)).length + (Bs.filter (fun B => !(B a))).length := by
  induction Bs with
  | nil => simp
  | cons B Bs ih =>
    cases h : B a <;> simp [List.filter_cons, h, ih] <;> omega

/-- pigeonhole: disjoint blocks, each holding an element of l, number at most l.length -/
theorem disjoint_hits_le : ∀ (l : List Nat) (Bs : List (Nat → Bool)), Disj Bs →
    (∀ B, B ∈ Bs → ∃ i, i ∈ l ∧ B i = true) → Bs.length ≤ l.length := by
  intro l
  induction l with
  | nil =>
    intro Bs _ hw
    cases Bs with
    | nil => simp
    | cons B Bs =>
      obtain ⟨i, hi, _⟩ := hw B (by simp)
      simp at hi
  | cons a l ih =>
    intro Bs hd hw
    have hrest : (Bs.filter (fun B => !(B a))).length ≤ l.length := by
      apply ih (Bs.filter (fun B => !(B a))) (disj_filter Bs _ hd)
      intro B hB
      have hBm : B ∈ Bs := (List.mem_filter.mp hB).1
      have hBa : B a = false := by
        have := (List.mem_filter.mp hB).2
        simpa using this
      obtain ⟨i, hi, hBi⟩ := hw B hBm
      cases List.mem_cons.mp hi with
      | inl he => subst he; rw [hBa] at hBi; exact absurd hBi (by simp)
      | inr hl => exact ⟨i, hl, hBi⟩
    have hone := count_true_le_one Bs a hd
    have hsplit := length_filter_split Bs a
    simp only [List.length_cons]
    omega

/-- Theorem R's counting step: k pairwise disjoint flipping blocks force k probes on x's path. -/
theorem bs_le_probes (t : DT) (x : Nat → Nat) (Bs : List (Nat → Bool)) (hd : Disj Bs)
    (flip : ∀ B, B ∈ Bs → ∃ y : Nat → Nat, (∀ i, B i = false → y i = x i) ∧ t.eval y ≠ t.eval x) :
    Bs.length ≤ (t.qpath x).length := by
  apply disjoint_hits_le (t.qpath x) Bs hd
  intro B hB
  obtain ⟨y, hout, hne⟩ := flip B hB
  obtain ⟨i, hi, hxy⟩ := hit t x y (fun h => hne h.symm)
  refine ⟨i, hi, ?_⟩
  cases hBi : B i with
  | true => rfl
  | false => exact absurd (hout i hBi).symm hxy

#print axioms lf_swap_i
#print axioms lf_swap_i1
#print axioms lf_swap_other
#print axioms bs_le_probes
