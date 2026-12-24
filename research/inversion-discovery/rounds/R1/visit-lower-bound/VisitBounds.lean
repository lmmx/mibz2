/-!
# R1 visit-lower-bound: counting lemmas behind the scoped bounds (core Lean 4.37.1, no Mathlib)

* `visits_mul_cap_ge`: return words partition the n output bytes (`ws.sum = n`); if every word has
  length at most `l` then `n ≤ |R| * l`. A tour decoder whose words are all inline (`l = 16`) makes at
  least `n / 16` visits, whatever its retained set.
* `class_containment`: if a retained set is a union of classes (`R = {y | keep (cls y)}`, e.g. one class
  per L-run, or per (byte, width) context of radius `a`) and contains every target row in `S`, then
  `|R|` is at least the number of rows whose class meets `S` (the containment bound `X`).
* `acquisitions_ge_resumes`: if time ↦ row is injective on `[0, n)` (psi is a single n-cycle, i.e. the
  block is primitive), the rows needed at `k` distinct resume times are `k` distinct rows, so any list of
  acquired rows that serves every resume has length at least `k`: no acquisition is shared.
* `greedy_le_any_parse` + `lz_valid_suffix_closed`: the greedy copy-or-fresh-letter (LZ77) parse has no
  more phrases than any parse into earlier-occurring factors and single letters, so
  copies + stepped bytes >= z (copy decoders) and (V - D) + Lambda >= z (tour decoders).
-/

theorem visits_mul_cap_ge (ws : List Nat) (l : Nat) (h : ∀ w ∈ ws, w ≤ l) :
    ws.sum ≤ ws.length * l := by
  induction ws with
  | nil => simp
  | cons a t ih =>
    have ha : a ≤ l := h a (List.mem_cons_self ..)
    have ht : t.sum ≤ t.length * l := ih (fun w hw => h w (List.mem_cons_of_mem _ hw))
    simp only [List.sum_cons, List.length_cons, Nat.add_mul, Nat.one_mul]
    omega

/-- the visit bound in the form used in the text: `n ≤ |R| * l` when the words sum to `n` -/
theorem visits_ge_of_cap (ws : List Nat) (n l : Nat) (hsum : ws.sum = n) (h : ∀ w ∈ ws, w ≤ l) :
    n ≤ ws.length * l := hsum ▸ visits_mul_cap_ge ws l h

theorem filter_length_mono {α : Type} (p q : α → Bool) (l : List α)
    (h : ∀ x ∈ l, p x = true → q x = true) :
    (l.filter p).length ≤ (l.filter q).length := by
  induction l with
  | nil => simp
  | cons a t ih =>
    have ih' := ih (fun x hx => h x (List.mem_cons_of_mem _ hx))
    have ha := h a (List.mem_cons_self ..)
    cases hp : p a <;> cases hq : q a <;> simp_all <;> omega

theorem class_containment {α β : Type} [DecidableEq β] (rows S : List α) (cls : α → β)
    (keep : β → Bool) (hS : ∀ s ∈ S, keep (cls s) = true) :
    (rows.filter (fun y => S.any (fun s => decide (cls s = cls y)))).length ≤
      (rows.filter (fun y => keep (cls y))).length := by
  apply filter_length_mono
  intro y _ hy
  rw [List.any_eq_true] at hy
  obtain ⟨s, hs, he⟩ := hy
  have hk := hS s hs
  have he' : cls s = cls y := of_decide_eq_true he
  rw [← he']
  exact hk

theorem acquisitions_ge_resumes (x : Nat → Nat) (n : Nat)
    (hinj : ∀ a b, a < n → b < n → x a = x b → a = b)
    (rs : List Nat) (hnd : rs.Nodup) (hlt : ∀ t ∈ rs, t < n)
    (acq : List Nat) (hserve : ∀ t ∈ rs, x t ∈ acq) :
    rs.length ≤ acq.length := by
  have h1 : (rs.map x).Nodup := by
    unfold List.Nodup at *
    rw [List.pairwise_map]
    apply List.Pairwise.imp_of_mem _ hnd
    intro a b ha hb hab hx
    exact hab (hinj a b (hlt a ha) (hlt b hb) hx)
  have h2 : rs.map x ⊆ acq := by
    intro y hy
    obtain ⟨t, ht, rfl⟩ := List.mem_map.mp hy
    exact hserve t ht
  have := List.Nodup.length_le_of_subset h1 h2
  simpa using this

/-! ## Greedy (LZ77) parsing is optimal for suffix-closed phrase validity

`valid i j` says the phrase `[i, j)` is allowed. For the copy-or-fresh-letter parse, `[i, j)` is valid when
it is one letter or occurs starting at an earlier position (overlap allowed); that validity is
suffix-closed (`lz_valid_suffix_closed`). `g i` is the end of the longest valid phrase from `i`. Then the
greedy boundaries stay ahead of the boundaries of any valid parse, so greedy needs no more phrases.
Every copy decoder's schedule (copies + stepped bytes) and every tour decoder's dictionary parse
(repeated words as copies, first occurrences letter by letter) is such a parse. -/

def gpos (g : Nat → Nat) : Nat → Nat
  | 0 => 0
  | k + 1 => g (gpos g k)

theorem greedy_stays_ahead (valid : Nat → Nat → Prop) (g : Nat → Nat)
    (hmax : ∀ i j, valid i j → j ≤ g i) (hprog : ∀ i, i < g i)
    (hsuf : ∀ i i' j, valid i j → i ≤ i' → i' < j → valid i' j)
    (b : Nat → Nat) (K : Nat) (hb0 : b 0 = 0) (hv : ∀ k, k < K → valid (b k) (b (k + 1))) :
    ∀ k, k ≤ K → b k ≤ gpos g k := by
  intro k
  induction k with
  | zero => intro _; simp [hb0, gpos]
  | succ k ih =>
    intro hk
    have h1 := ih (by omega)
    have hvk := hv k (by omega)
    show b (k + 1) ≤ g (gpos g k)
    by_cases hc : b (k + 1) ≤ gpos g k
    · have := hprog (gpos g k); omega
    · have hlt : gpos g k < b (k + 1) := by omega
      exact hmax _ _ (hsuf _ _ _ hvk h1 hlt)

/-- greedy reaches the end `n` of any valid `K`-phrase parse within `K` phrases -/
theorem greedy_le_any_parse (valid : Nat → Nat → Prop) (g : Nat → Nat)
    (hmax : ∀ i j, valid i j → j ≤ g i) (hprog : ∀ i, i < g i)
    (hsuf : ∀ i i' j, valid i j → i ≤ i' → i' < j → valid i' j)
    (b : Nat → Nat) (K n : Nat) (hb0 : b 0 = 0) (hbK : b K = n)
    (hv : ∀ k, k < K → valid (b k) (b (k + 1))) :
    n ≤ gpos g K := hbK ▸ greedy_stays_ahead valid g hmax hprog hsuf b K hb0 hv K (Nat.le_refl K)

/-- copy-or-fresh-letter validity over a text `T` (positions as naturals; overlap allowed) -/
def lzValid {α : Type} (T : Nat → α) (i j : Nat) : Prop :=
  j = i + 1 ∨ ∃ s, s < i ∧ ∀ q, q < j - i → T (s + q) = T (i + q)

theorem lz_valid_suffix_closed {α : Type} (T : Nat → α) :
    ∀ i i' j, lzValid T i j → i ≤ i' → i' < j → lzValid T i' j := by
  intro i i' j h hii' hij
  rcases h with h | ⟨s, hs, hT⟩
  · left; omega
  · right
    refine ⟨s + (i' - i), by omega, ?_⟩
    intro q hq
    have := hT (i' - i + q) (by omega)
    have e1 : s + (i' - i + q) = s + (i' - i) + q := by omega
    have e2 : i + (i' - i + q) = i' + q := by omega
    rw [e1, e2] at this
    exact this
