/-!
# Residency laws for chase decoders (R8 link-decoder-residency). Core Lean 4.37.1, no Mathlib.

A cache run over an access sequence `a : Nat → Nat` (line numbers) is any sequence of resident sets
`st i` (before access `i`) in which only the accessed line may enter: `st (i+1) ⊆ st i ∪ {a i}`.
Replacement is arbitrary (LRU, set-associative, Belady OPT, prefetch-free). Access `i` misses when
`a i ∉ st i`.

* `not_resident_before_first`: a line absent initially is absent until its first access.
* `compulsory_misses`: misses >= number of distinct lines first touched that were not initially
  resident. This is the only per-line residency law that holds for every replacement policy; it is
  attained (capacity misses 0) whenever the touched lines fit the cache, so no per-run law can follow
  from capacity alone. The per-run question is therefore a property of layout x schedule (measured).
-/

theorem not_resident_before_first (a : Nat → Nat) (st : Nat → List Nat)
    (hstep : ∀ i, ∀ y ∈ st (i+1), y ∈ st i ∨ y = a i)
    (y : Nat) (h0 : y ∉ st 0) :
    ∀ i, (∀ j, j < i → a j ≠ y) → y ∉ st i := by
  intro i
  induction i with
  | zero => intro _; exact h0
  | succ k ih =>
    intro hfirst hy
    rcases hstep k y hy with hk | hk
    · exact ih (fun j hj => hfirst j (Nat.lt_succ_of_lt hj)) hk
    · exact hfirst k (Nat.lt_succ_self k) hk.symm

theorem compulsory_misses (a : Nat → Nat) (st : Nat → List Nat) (N : Nat)
    (hstep : ∀ i, ∀ y ∈ st (i+1), y ∈ st i ∨ y = a i)
    (U : List Nat) (hnd : U.Nodup) (hnew : ∀ y ∈ U, y ∉ st 0)
    (f : Nat → Nat) (hf : ∀ y ∈ U, f y < N ∧ a (f y) = y ∧ ∀ j, j < f y → a j ≠ y) :
    U.length ≤ ((List.range N).filter (fun i => decide (a i ∉ st i))).length := by
  have h1 : (U.map f).Nodup := by
    unfold List.Nodup at *
    rw [List.pairwise_map]
    apply List.Pairwise.imp_of_mem _ hnd
    intro y y' hy hy' hne heq
    apply hne
    calc y = a (f y) := ((hf y hy).2.1).symm
      _ = a (f y') := by rw [heq]
      _ = y' := (hf y' hy').2.1
  have h2 : U.map f ⊆ (List.range N).filter (fun i => decide (a i ∉ st i)) := by
    intro i hi
    obtain ⟨y, hy, rfl⟩ := List.mem_map.mp hi
    obtain ⟨hlt, hay, hfirst⟩ := hf y hy
    rw [List.mem_filter]
    refine ⟨List.mem_range.mpr hlt, ?_⟩
    have hn := not_resident_before_first a st hstep y (hnew y hy) (f y) hfirst
    rw [hay]
    exact decide_eq_true hn
  have := List.Nodup.length_le_of_subset h1 h2
  simpa using this

/-- Each probe of a single-cycle chase reads a distinct row: rows probed at distinct times are
distinct, so a chase of a tour of `m` rows makes exactly `m` probes with no row re-read; all line
reuse is spatial (several rows per line). -/
theorem probes_distinct (x : Nat → Nat) (m : Nat)
    (hinj : ∀ s t, s < m → t < m → x s = x t → s = t) (s t : Nat) (hs : s < m) (ht : t < m)
    (hne : s ≠ t) : x s ≠ x t :=
  fun h => hne (hinj s t hs ht h)
