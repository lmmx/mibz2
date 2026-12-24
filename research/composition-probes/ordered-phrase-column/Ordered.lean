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

theorem Path.internal (p : Path L g x u z)
    (j : ℕ) (pos : 0 < j) (hj : j < u.length) : ¬Kept L g ((step L)^[j] x) := by
  induction p generalizing j with
  | stop =>
    simp only [List.length_singleton] at hj
    omega
  | more _ h _ ih =>
    simp only [List.length_cons] at hj
    cases j with
    | zero => omega
    | succ j =>
      rw [Function.iterate_succ_apply]
      rcases Nat.eq_zero_or_pos j with rfl | pos'
      · exact h
      · exact ih j pos' (by omega)

/-- Two walks starting at retained rows cannot meet before either
passes its first return. The inclusive endpoint case also proves
injectivity of the first-return map. -/
private theorem meet_le (p : Path L g y v t) (kx : Kept L g x)
    {i j : ℕ} (hi : 0 < i) (hj : j ≤ v.length) (ij : i ≤ j)
    (eq : (step L)^[i] x = (step L)^[j] y) : i = j ∧ x = y := by
  have inj : Function.Injective (step L) := (lf L).symm.injective
  have h : x = (step L)^[j-i] y := by
    apply inj.iterate i
    rw [← Function.iterate_add_apply, Nat.add_sub_of_le ij]
    exact eq
  have same : i = j := by
    by_contra ne
    exact (p.internal (j-i) (by omega) (by omega)) (h ▸ kx)
  subst j
  simpa using h

theorem Path.origin_unique (p : Path L g x u z) (q : Path L g y v z)
    (kx : Kept L g x) (ky : Kept L g y) : x = y := by
  have eq := p.arrival.trans q.arrival.symm
  have hu : 0 < u.length := by obtain ⟨_,_,rfl⟩ := p.nonempty; simp
  have hv : 0 < v.length := by obtain ⟨_,_,rfl⟩ := q.nonempty; simp
  rcases le_total u.length v.length with le | le
  · exact (meet_le q kx hu le_rfl le eq).2
  · exact (meet_le p ky hv le_rfl le eq.symm).2.symm

section Covered

variable {m : ℕ} {k : Fin m → Fin n} {w : Fin m → List α} {last : Fin m → Fin n}

/-- Find the unique *starting* position of a mark even for a column
with many cycles. Each backward step from a suppressed row strictly
decreases the tier. This also bounds the initial skip. -/
theorem anchor_exists (cover : ∀ x, Kept L g x → ∃ i, k i = x)
    (paths : ∀ i, Path L g (k i) (w i) (last i)) (mark : Fin n) :
    ∃ i d, d < (w i).length ∧ d ≤ g (first L mark) ∧ (step L)^[d] (k i) = mark := by
  suffices ∀ a : ℕ, ∀ x, g (first L x) ≤ a →
      ∃ i d, d < (w i).length ∧ d ≤ g (first L x) ∧ (step L)^[d] (k i) = x from
    this _ mark le_rfl
  intro a
  induction a with
  | zero =>
    intro x h
    obtain ⟨i,e⟩ := cover x (le_trans h (Nat.zero_le _))
    refine ⟨i,0,?_,Nat.zero_le _,e⟩
    obtain ⟨_,_,eq⟩ := (paths i).nonempty
    simp [eq]
  | succ a ih =>
    intro x h
    by_cases kx : Kept L g x
    · obtain ⟨i,e⟩ := cover x kx
      refine ⟨i,0,?_,Nat.zero_le _,e⟩
      obtain ⟨_,_,eq⟩ := (paths i).nonempty
      simp [eq]
    · have prev : step L (lf L x) = x := by simp [step]
      have lt : g (first L (lf L x)) < g (first L x) := by
        rw [first, prev]
        exact lt_of_not_ge kx
      obtain ⟨i,d,hd,lo,eq⟩ := ih (lf L x) (by omega)
      have arr : (step L)^[d+1] (k i) = x := by
        rw [Function.iterate_succ_apply', eq, prev]
      refine ⟨i,d+1,?_,by omega,arr⟩
      by_contra bad
      have he : d+1 = (w i).length := by omega
      rw [he,(paths i).arrival] at arr
      exact kx (arr ▸ (paths i).end_kept)

theorem mass (hk : Function.Injective k) (ret : ∀ i, Kept L g (k i))
    (cover : ∀ x, Kept L g x → ∃ i, k i = x)
    (paths : ∀ i, Path L g (k i) (w i) (last i)) :
    ∑ i, (w i).length = n := by
  let pos : (Σ i, Fin (w i).length) → Fin n :=
    fun a => (step L)^[a.2.val] (k a.1)
  have surj : Function.Surjective pos := by
    intro x
    obtain ⟨i,d,hd,_,eq⟩ := anchor_exists cover paths x
    exact ⟨⟨i,d,hd⟩,eq⟩
  have order : ∀ (i j : Fin m) (a : Fin (w i).length) (b : Fin (w j).length),
      a.val ≤ b.val → pos ⟨i,a⟩ = pos ⟨j,b⟩ →
      (⟨i,a⟩ : Σ i, Fin (w i).length) = ⟨j,b⟩ := by
    intro i j a b le eq
    have eq' : (step L)^[a.val] (k i) = (step L)^[b.val] (k j) := eq
    have ha : a.val = b.val ∧ k i = k j := by
      rcases Nat.eq_zero_or_pos a.val with zero | h
      · rw [zero,Function.iterate_zero_apply] at eq'
        have hb : b.val = 0 := by
          by_contra bad
          exact ((paths j).internal b.val (by omega) b.isLt) (eq' ▸ ret i)
        rw [hb,Function.iterate_zero_apply] at eq'
        exact ⟨zero.trans hb.symm,eq'⟩
      · exact meet_le (paths j) (ret i) h b.isLt.le le eq'
    have := hk ha.2
    subst j
    exact congrArg (fun a => Sigma.mk i a) (Fin.ext ha.1)
  have inj : Function.Injective pos := by
    rintro ⟨i,a⟩ ⟨j,b⟩ eq
    rcases le_total a.val b.val with le | le
    · exact order i j a b le eq
    · exact (order j i b a le eq.symm).symm
  simpa only [Fintype.card_sigma, Fintype.card_fin] using
    Fintype.card_congr (Equiv.ofBijective pos ⟨inj,surj⟩)

end Covered

/-- Existence, stable-order inversion, full mass and arbitrary mark,
for every column, without a single-cycle hypothesis. -/
theorem ordered_column (L : Fin n → α) (g : α → ℕ) (hg : Monotone g)
    (bound : ℕ) (hb : ∀ a, g a ≤ bound) :
    ∃ (m : ℕ) (k : Fin m → Fin n) (U : Fin m → List α),
      StrictMono k ∧ (∀ x, Kept L g x ↔ ∃ i, k i = x) ∧
      (∀ i, Path L g (k i) (U (step U i)) (k (step U i))) ∧
      (∑ i, (U i).length) = n ∧
      (∀ p, ∃ i d, d < (U (step U i)).length ∧ d ≤ g (first L p) ∧
        (step L)^[d] (k i) = p) := by
  classical
  let K := Finset.univ.filter (Kept L g)
  let k := K.orderEmbOfFin rfl
  have all : ∀ x, Kept L g x ↔ ∃ i, k i = x := by
    intro x
    change Kept L g x ↔ x ∈ Set.range k
    rw [Finset.range_orderEmbOfFin K rfl]
    simp [K]
  have ret : ∀ i, Kept L g (k i) := fun i => (all _).mpr ⟨i,rfl⟩
  have cover : ∀ x, Kept L g x → ∃ i, k i = x := fun x => (all x).mp
  choose w z h using fun i => path_exists g L bound hb (k i)
  have paths : ∀ i, Path L g (k i) (w i) (z i) := fun i => (h i).1
  choose dst eq using fun i => cover (z i) (paths i).end_kept
  have inj : Function.Injective dst := by
    intro i j hij
    have hij' : z j = z i := by rw [← eq,← eq,hij]
    exact k.injective ((paths i).origin_unique (hij' ▸ paths j) (ret i) (ret j))
  let τ := Equiv.ofBijective dst (Finite.injective_iff_bijective.mp inj)
  let U := fun i => w (τ.symm i)
  have ph : ∀ i, Path L g (k i) (U (τ i)) (k (τ i)) := by
    intro i
    have e : k (τ i) = z i := eq i
    simpa only [U,Equiv.symm_apply_apply,e] using paths i
  have st : (step U) = τ := congrArg Equiv.toFun (phrase_sort hg k k.strictMono U τ ph)
  refine ⟨K.card,k,U,k.strictMono,all,?_,?_,?_⟩
  · rw [st]
    exact ph
  · rw [show (∑ i, (U i).length) = ∑ i, (w i).length from
      τ.symm.sum_comp (fun i => (w i).length)]
    exact mass k.injective ret cover paths
  · intro p
    rw [st]
    exact anchor_exists cover ph p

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
