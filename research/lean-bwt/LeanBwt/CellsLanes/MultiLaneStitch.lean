module

public import LeanBwt.Inversion
public import Mathlib.Dynamics.PeriodicPts.Lemmas

/-!
# Unified First-Return Multi-Lane Segment Stitching

Both `src/coop.rs` / `src/bwt.rs` (`RoomWalk`, `walk_segments_room`, `walk_back_room`,
`SegScratch::assemble`, `SegScratch::assemble_reversed`) and `src/open/lanes.rs` (4-lane
16-anchor forward chase over retained rows) partition a permutation's orbit into segments
delimited by a finite anchor set `A`, walk those segments independently in arbitrary parallel
order, stitch the segments on the marked anchor's cycle, and periodically tile the closed cycle
word to length `n` via doubling (`repeat` / `repeat_cycle`).

This module establishes the general discrete Poincaré stitching theorems once, over any
finite permutation `π : Equiv.Perm α`, any word emission map `W : α → List β`, and any
decidable anchor subset `A : Set α`, then instantiates them directly for:
1. Forward 1-byte `Ψ = Tuple.sort L` walks (`bwt::walk_segments`, `coop::walk_room`);
2. Backward 1-byte `LF = lf L` walks with cycle reversal and `repeat_cycle` (`bwt::walk_back_room`,
   `coop::walk_room_back`, `SegScratch::assemble_reversed`);
3. Word-valued `Ψ_m = S.flip.eval` tours (`open/lanes.rs`), bridged directly to
   `LeanBwt.tourReadout_eq_walk` and `LeanBwt.tourReadout_bwt`.
-/

@[expose] public section

namespace LeanBwt.CellsLanes

section WalkWords

variable {α β : Type*}

/-- Concatenate `k` emitted words along forward iterates of a permutation `π` starting at `x`. -/
def walkWords (π : Equiv.Perm α) (W : α → List β) (x : α) : ℕ → List β
  | 0 => []
  | k + 1 => W x ++ walkWords π W (π x) k

@[simp]
theorem walkWords_zero (π : Equiv.Perm α) (W : α → List β) (x : α) :
    walkWords π W x 0 = [] := rfl

@[simp]
theorem walkWords_succ (π : Equiv.Perm α) (W : α → List β) (x : α) (k : ℕ) :
    walkWords π W x (k + 1) = W x ++ walkWords π W (π x) k := rfl

/-- Additive splitting of `walkWords`. -/
theorem walkWords_add (π : Equiv.Perm α) (W : α → List β) (x : α) (a b : ℕ) :
    walkWords π W x (a + b) = walkWords π W x a ++ walkWords π W (π^[a] x) b := by
  induction a generalizing x with
  | zero => simp
  | succ a ih =>
    rw [Nat.succ_add, walkWords_succ, walkWords_succ, ih (π x), List.append_assoc,
      ← Function.iterate_succ_apply]

/-- When every node emits a positive-length word, `k` steps emit at least `k` symbols. -/
theorem le_walkWords_length (π : Equiv.Perm α) (W : α → List β)
    (hW : ∀ a, 0 < (W a).length) (x : α) (k : ℕ) :
    k ≤ (walkWords π W x k).length := by
  induction k generalizing x with
  | zero => simp
  | succ k ih =>
    simp only [walkWords_succ, List.length_append]
    have h1 := hW x
    have h2 := ih (π x)
    omega

/-- Singleton-word walks reduce directly to `List.ofFn`. -/
theorem walkWords_singleton (π : Equiv.Perm α) (L : α → β) (x : α) (k : ℕ) :
    walkWords π (fun a => [L a]) x k = List.ofFn (fun j : Fin k => L (π^[j.val] x)) := by
  induction k generalizing x with
  | zero => simp
  | succ k ih =>
    rw [walkWords_succ, ih (π x), List.ofFn_succ]
    simp [Function.iterate_succ_apply]

/-- Walking `q` full periods of a periodic point `x` (`π^[p] x = x`) repeats `walkWords π W x p`
`q` times. -/
theorem walkWords_mul_periodic (π : Equiv.Perm α) (W : α → List β) {x : α} {p : ℕ}
    (hp : π^[p] x = x) (q : ℕ) :
    walkWords π W x (q * p) = (List.replicate q (walkWords π W x p)).flatten := by
  induction q with
  | zero => simp
  | succ q ih =>
    rw [Nat.succ_mul, Nat.add_comm, walkWords_add, hp, ih, List.replicate_succ, List.flatten_cons]

/-- Reversing one full period of a backward `π`-walk equals one full period of the forward
`π.symm`-walk starting at `π.symm x`. This is the exact identity underlying `assemble_reversed`
and `walk_back` (`src/bwt.rs`) for arbitrary (possibly non-BWT) columns. -/
theorem walkWords_singleton_reverse_of_periodic (π : Equiv.Perm α) (L : α → β) {x : α} {p : ℕ}
    (hp : π^[p] x = x) :
    (walkWords π (fun a => [L a]) x p).reverse =
      walkWords π.symm (fun a => [L a]) (π.symm x) p := by
  rw [walkWords_singleton, walkWords_singleton]
  apply List.ext_getElem
  · simp
  · intro u hu1 hu2
    have hu : u < p := by simpa using hu2
    simp only [List.getElem_reverse, List.length_ofFn, List.getElem_ofFn]
    congr 1
    have h1 : π.symm^[u] (π.symm x) = π.symm^[u + 1] x := by
      rw [Function.iterate_succ_apply]
    rw [h1, ← hp, symm_iterate_iterate_eq π (by omega : u + 1 ≤ p) x]
    congr 1
    omega

end WalkWords

section RepeatTile

variable {β : Type*}

/-- Canonical periodic tiling of a word `w` to length `n`: position `i < n` holds
`w[i % w.length]` (and `[]` when `w = []`). -/
def repeatTile (n : ℕ) (w : List β) : List β :=
  if h : 0 < w.length then
    List.ofFn fun i : Fin n => w[i.val % w.length]'(Nat.mod_lt _ h)
  else
    []

theorem repeatTile_length (n : ℕ) {w : List β} (hw : 0 < w.length) :
    (repeatTile n w).length = n := by
  simp [repeatTile, hw]

theorem repeatTile_getElem (n : ℕ) {w : List β} (hw : 0 < w.length)
    (i : ℕ) (hi : i < (repeatTile n w).length) :
    (repeatTile n w)[i] = w[i % w.length]'(Nat.mod_lt _ hw) := by
  have hin : i < n := by rwa [repeatTile_length n hw] at hi
  simp [repeatTile, hw]

/-- `repeatTile n w` is the `n`-element prefix of `(List.replicate q w).flatten` whenever
`n ≤ q * w.length`. -/
theorem take_flatten_replicate_eq_repeatTile (n q : ℕ) {w : List β} (hw : 0 < w.length)
    (hle : n ≤ q * w.length) :
    ((List.replicate q w).flatten).take n = repeatTile n w := by
  have hlen_rep : (List.replicate q w).flatten.length = q * w.length := by
    induction q with
    | zero => simp
    | succ q ih => simp [List.replicate_succ, Nat.succ_mul, Nat.add_comm]
  have hget_rep : ∀ (k : ℕ) (m : ℕ) (hm : m < (List.replicate k w).flatten.length),
      (List.replicate k w).flatten[m] = w[m % w.length]'(Nat.mod_lt _ hw) := by
    intro k
    induction k with
    | zero => intro m hm; simp at hm
    | succ k ih =>
      intro m hm
      simp only [List.replicate_succ, List.flatten_cons] at hm ⊢
      rw [List.getElem_append]
      split_ifs with hlt
      · congr 1; exact (Nat.mod_eq_of_lt hlt).symm
      · have hge : w.length ≤ m := not_lt.mp hlt
        rw [ih (m - w.length) (by rw [List.length_append] at hm; omega)]
        congr 1
        rw [← Nat.add_mod_left w.length (m - w.length), Nat.add_sub_cancel' hge]
  apply List.ext_getElem
  · rw [List.length_take, hlen_rep, repeatTile_length n hw]; omega
  · intro i hi1 hi2
    rw [List.getElem_take, hget_rep q i (by rw [hlen_rep]; rw [repeatTile_length n hw] at hi2; omega),
      repeatTile_getElem n hw i hi2]

/-- Executable doubling loop matching `repeat` (`src/open/lanes.rs`), `repeat_cycle`
(`src/bwt.rs`), and the tail repetition loop in `write_cells` (`src/cells.rs`). -/
def repeatDoublingLoop (n : ℕ) (acc : List β) : List β :=
  if acc.length = 0 ∨ n ≤ acc.length then
    acc.take n
  else
    repeatDoublingLoop n (acc ++ acc.take (n - acc.length))
termination_by n - acc.length
decreasing_by
  simp only [List.length_append, List.length_take]
  omega

/-- Executable periodic doubling from a non-empty period word `w` to length `n`. -/
def repeatDoubling (n : ℕ) (w : List β) : List β :=
  repeatDoublingLoop n (w.take n)

/-- Invariant of `repeatDoublingLoop`: if `acc` is a non-empty prefix of `repeatTile n w`
whose length is either `n` or a positive multiple of `w.length`, then `repeatDoublingLoop n acc`
equals `repeatTile n w`. -/
private theorem repeatDoublingLoop_eq_repeatTile (n : ℕ) {w : List β} (hw : 0 < w.length)
    (acc : List β) (hne : 0 < acc.length) (hle : acc.length ≤ n)
    (hpref : ∀ i (hi : i < acc.length), acc[i] = w[i % w.length]'(Nat.mod_lt _ hw))
    (hmul : acc.length = n ∨ w.length ∣ acc.length) :
    repeatDoublingLoop n acc = repeatTile n w := by
  induction hk : n - acc.length using Nat.strong_induction_on generalizing acc with
  | _ d ih =>
    unfold repeatDoublingLoop
    by_cases hstop : acc.length = 0 ∨ n ≤ acc.length
    · simp only [hstop, ↓reduceIte]
      have heq : acc.length = n := by omega
      apply List.ext_getElem
      · rw [List.length_take, repeatTile_length n hw]; omega
      · intro i hi1 hi2
        have hin : i < n := by rwa [repeatTile_length n hw] at hi2
        rw [List.getElem_take, hpref i (by omega), repeatTile_getElem n hw i hi2]
    · simp only [hstop, ↓reduceIte]
      have hlt : acc.length < n := by omega
      have hdvd : w.length ∣ acc.length := hmul.resolve_left (by omega)
      let acc' := acc ++ acc.take (n - acc.length)
      have hlen' : acc'.length = acc.length + min acc.length (n - acc.length) := by
        simp [acc', Nat.min_comm]
      have hdec : n - acc'.length < d := by omega
      have hne' : 0 < acc'.length := by omega
      have hle' : acc'.length ≤ n := by omega
      have hmul' : acc'.length = n ∨ w.length ∣ acc'.length := by
        by_cases hcap : acc.length ≤ n - acc.length
        · right
          have : acc'.length = acc.length + acc.length := by omega
          rw [this]
          exact Nat.dvd_add hdvd hdvd
        · left; omega
      have hpref' : ∀ i (hi : i < acc'.length), acc'[i] = w[i % w.length]'(Nat.mod_lt _ hw) := by
        intro i hi
        simp only [acc']
        rw [List.getElem_append]
        split_ifs with h1
        · exact hpref i h1
        · rw [List.getElem_take]
          have hsub : i - acc.length < acc.length := by
            simp only [acc', List.length_append, List.length_take] at hi; omega
          rw [hpref (i - acc.length) hsub]
          congr 1
          obtain ⟨q, hq⟩ := hdvd
          have hge : acc.length ≤ i := not_lt.mp h1
          have hsplit : i = (i - acc.length) + w.length * q := by omega
          conv_rhs => rw [hsplit, Nat.add_mul_mod_self_left]
      exact ih (n - acc'.length) hdec acc' hne' hle' hpref' hmul' rfl

/-- The executable doubling loop `repeatDoubling n w` equals the canonical periodic tiling
`repeatTile n w` for every non-empty period word `w` and target length `n`. -/
theorem repeatDoubling_eq_repeatTile (n : ℕ) {w : List β} (hw : 0 < w.length) :
    repeatDoubling n w = repeatTile n w := by
  unfold repeatDoubling
  by_cases hn : n = 0
  · subst hn
    unfold repeatDoublingLoop
    simp [repeatTile, hw]
  · have hpos : 0 < (w.take n).length := by rw [List.length_take]; omega
    have hle : (w.take n).length ≤ n := by rw [List.length_take]; omega
    have hpref : ∀ i (hi : i < (w.take n).length),
        (w.take n)[i] = w[i % w.length]'(Nat.mod_lt _ hw) := by
      intro i hi
      rw [List.length_take] at hi
      rw [List.getElem_take]
      congr 1
      exact (Nat.mod_eq_of_lt (by omega)).symm
    have hmul : (w.take n).length = n ∨ w.length ∣ (w.take n).length := by
      rw [List.length_take]
      by_cases h : w.length ≤ n
      · right; rw [Nat.min_eq_right h]
      · left; rw [Nat.min_eq_left (by omega)]
    exact repeatDoublingLoop_eq_repeatTile n hw (w.take n) hpos hle hpref hmul

/-- Taking `n` symbols from a positive-word walk along a periodic orbit of period `p` equals
`repeatTile n` of the single full-period word `walkWords π W x p`. -/
theorem walkWords_take_eq_repeatTile_period {α : Type*} (π : Equiv.Perm α) (W : α → List β)
    (hW : ∀ a, 0 < (W a).length) {x : α} {p : ℕ} (hp0 : 0 < p) (hp : π^[p] x = x) (n : ℕ) :
    (walkWords π W x n).take n = repeatTile n (walkWords π W x p) := by
  have hwp : 0 < (walkWords π W x p).length :=
    lt_of_lt_of_le hp0 (le_walkWords_length π W hW x p)
  have hmul : n ≤ n * p := Nat.le_mul_of_pos_right n hp0
  have hprefix : (walkWords π W x n).take n = (walkWords π W x (n * p)).take n := by
    have hsplit : n * p = n + (n * p - n) := (Nat.add_sub_of_le hmul).symm
    rw [hsplit, walkWords_add, List.take_append_of_le_length (le_walkWords_length π W hW x n)]
  rw [hprefix, walkWords_mul_periodic π W hp n]
  exact take_flatten_replicate_eq_repeatTile n n hwp (Nat.le_mul_of_pos_right n hwp)

/-- Specialization of `walkWords_take_eq_repeatTile_period` to 1-byte walks (no `.take n` needed). -/
theorem walkWords_singleton_eq_repeatTile_period {α : Type*} (π : Equiv.Perm α) (L : α → β)
    {x : α} {p : ℕ} (hp0 : 0 < p) (hp : π^[p] x = x) (n : ℕ) :
    walkWords π (fun a => [L a]) x n = repeatTile n (walkWords π (fun a => [L a]) x p) := by
  have hlen : (walkWords π (fun a => [L a]) x n).length = n := by
    rw [walkWords_singleton, List.length_ofFn]
  have htake := walkWords_take_eq_repeatTile_period π (fun a => [L a]) (fun _ => Nat.zero_lt_one)
    hp0 hp n
  rwa [List.take_of_length_le hlen.le] at htake

end RepeatTile

section FirstReturnStitch

variable {α β : Type*} [Fintype α]

/-- The segment word emitted by walking forward from anchor `x ∈ A` under `π` until the first
return to `A`. -/
def segWord (π : Equiv.Perm α) (W : α → List β) (A : Set α) [DecidablePred (· ∈ A)]
    (x : α) (hx : x ∈ A) : List β :=
  walkWords π W x (firstReturnTime π A x hx)

/-- Total permutation steps traversed across `k` stitched anchor segments starting at `x ∈ A`. -/
def cycleSegSteps (π : Equiv.Perm α) (A : Set α) [DecidablePred (· ∈ A)]
    (x : α) (hx : x ∈ A) : ℕ → ℕ
  | 0 => 0
  | k + 1 =>
    let y := firstReturn π A ⟨x, hx⟩
    firstReturnTime π A x hx + cycleSegSteps π A y.1 y.2 k

/-- Concatenated words across `k` stitched anchor segments starting at `x ∈ A`. -/
def cycleSegWords (π : Equiv.Perm α) (W : α → List β) (A : Set α) [DecidablePred (· ∈ A)]
    (x : α) (hx : x ∈ A) : ℕ → List β
  | 0 => []
  | k + 1 =>
    let y := firstReturn π A ⟨x, hx⟩
    segWord π W A x hx ++ cycleSegWords π W A y.1 y.2 k

/-- Taking `cycleSegSteps` steps of `π` from `x` lands at `(firstReturn π A)^[k] ⟨x, hx⟩`. -/
theorem iterate_cycleSegSteps (π : Equiv.Perm α) (A : Set α) [DecidablePred (· ∈ A)]
    (x : α) (hx : x ∈ A) (k : ℕ) :
    π^[cycleSegSteps π A x hx k] x = ((firstReturn π A)^[k] ⟨x, hx⟩).val := by
  induction k generalizing x hx with
  | zero => rfl
  | succ k ih =>
    simp only [cycleSegSteps]
    rw [Nat.add_comm, Function.iterate_add_apply]
    change π^[cycleSegSteps π A (firstReturn π A ⟨x, hx⟩).1 (firstReturn π A ⟨x, hx⟩).2 k]
      (firstReturn π A ⟨x, hx⟩).1 = _
    rw [ih (firstReturn π A ⟨x, hx⟩).1 (firstReturn π A ⟨x, hx⟩).2, ← Function.iterate_succ_apply]

/-- Concatenating `k` anchor segments equals a single uninterrupted `walkWords` of
`cycleSegSteps` steps. -/
theorem cycleSegWords_eq_walkWords (π : Equiv.Perm α) (W : α → List β) (A : Set α)
    [DecidablePred (· ∈ A)] (x : α) (hx : x ∈ A) (k : ℕ) :
    cycleSegWords π W A x hx k = walkWords π W x (cycleSegSteps π A x hx k) := by
  induction k generalizing x hx with
  | zero => rfl
  | succ k ih =>
    simp only [cycleSegWords, cycleSegSteps, segWord]
    rw [walkWords_add]
    congr 1
    exact ih (firstReturn π A ⟨x, hx⟩).1 (firstReturn π A ⟨x, hx⟩).2

/-- Strict monotonicity of `cycleSegSteps` in `k`. -/
theorem cycleSegSteps_strictMono (π : Equiv.Perm α) (A : Set α) [DecidablePred (· ∈ A)]
    (x : α) (hx : x ∈ A) : StrictMono (cycleSegSteps π A x hx) := by
  refine strictMono_nat_of_lt_succ fun k => ?_
  induction k generalizing x hx with
  | zero =>
    simp only [cycleSegSteps, Nat.add_zero]
    exact firstReturnTime_pos π A x hx
  | succ k ih =>
    simp only [cycleSegSteps]
    exact Nat.add_lt_add_left (ih (firstReturn π A ⟨x, hx⟩).1 (firstReturn π A ⟨x, hx⟩).2) _

/-- Any `0 < r < cycleSegSteps k` with `π^[r] x ∈ A` must equal `cycleSegSteps j` for some
`0 < j < k`. -/
private theorem exists_lt_cycleSegSteps_of_mem (π : Equiv.Perm α) (A : Set α)
    [DecidablePred (· ∈ A)] (x : α) (hx : x ∈ A) {k r : ℕ}
    (hr0 : 0 < r) (hrk : r < cycleSegSteps π A x hx k) (hmem : π^[r] x ∈ A) :
    ∃ j, 0 < j ∧ j < k ∧ r = cycleSegSteps π A x hx j := by
  induction k generalizing x hx r with
  | zero => simp [cycleSegSteps] at hrk
  | succ k ih =>
    simp only [cycleSegSteps] at hrk
    set t := firstReturnTime π A x hx
    set y := firstReturn π A ⟨x, hx⟩
    rcases lt_trichotomy r t with hlt | rfl | hgt
    · exact absurd hmem (iterate_notMem_of_lt_firstReturnTime π A hx hr0 hlt)
    · refine ⟨1, Nat.zero_lt_one, ?_, by simp [cycleSegSteps, t]⟩
      by_contra hge
      have hk0 : k = 0 := by omega
      subst hk0
      simp [cycleSegSteps] at hrk
    · have hy_mem : π^[r - t] y.1 ∈ A := by
        change π^[r - t] (π^[t] x) ∈ A
        rwa [← Function.iterate_add_apply, Nat.sub_add_cancel hgt.le]
      have hr_sub_lt : r - t < cycleSegSteps π A y.1 y.2 k := by
        change r - t < cycleSegSteps π A (firstReturn π A ⟨x, hx⟩).1 (firstReturn π A ⟨x, hx⟩).2 k
        omega
      obtain ⟨j, hj0, hjk, hrj⟩ := ih y.1 y.2 (Nat.sub_pos_of_lt hgt) hr_sub_lt hy_mem
      refine ⟨j + 1, Nat.succ_pos j, Nat.succ_lt_succ hjk, ?_⟩
      simp only [cycleSegSteps]
      change r = t + cycleSegSteps π A y.1 y.2 j
      omega

/-- Every point of a finite permutation is periodic. -/
private theorem perm_minimalPeriod_pos (π : Equiv.Perm α) (x : α) :
    0 < Function.minimalPeriod π x := by
  obtain ⟨k, hk0, hkx⟩ := exists_return π (S := {x}) rfl
  have hper : Function.IsPeriodicPt π k x := hkx
  exact hper.minimalPeriod_pos hk0

/-- **Full-Cycle Step Sum Theorem**: summing `firstReturnTime π A` around the entire
first-return cycle of `x ∈ A` (of length `q = minimalPeriod (firstReturn π A) ⟨x, hx⟩`) yields
the exact orbit period `Function.minimalPeriod π x`. -/
theorem cycleSegSteps_fullCycle_eq_minimalPeriod (π : Equiv.Perm α) (A : Set α)
    [DecidablePred (· ∈ A)] (x : α) (hx : x ∈ A) :
    let q := Function.minimalPeriod (firstReturn π A) ⟨x, hx⟩
    cycleSegSteps π A x hx q = Function.minimalPeriod π x := by
  intro q
  have hq0 : 0 < q := perm_minimalPeriod_pos (firstReturn π A) ⟨x, hx⟩
  have hper : Function.IsPeriodicPt π (cycleSegSteps π A x hx q) x := by
    change π^[cycleSegSteps π A x hx q] x = x
    rw [iterate_cycleSegSteps]
    exact congrArg Subtype.val (Function.iterate_minimalPeriod (f := firstReturn π A) (x := ⟨x, hx⟩))
  have hsteps_pos : 0 < cycleSegSteps π A x hx q :=
    cycleSegSteps_strictMono π A x hx hq0
  apply le_antisymm
  · by_contra hgt
    have hlt : Function.minimalPeriod π x < cycleSegSteps π A x hx q := not_le.mp hgt
    have hp0 : 0 < Function.minimalPeriod π x := perm_minimalPeriod_pos π x
    have hpmem : π^[Function.minimalPeriod π x] x ∈ A := by
      rw [Function.iterate_minimalPeriod]; exact hx
    obtain ⟨j, hj0, hjq, hpj⟩ :=
      exists_lt_cycleSegSteps_of_mem π A x hx hp0 hlt hpmem
    have hj_per : Function.IsPeriodicPt (firstReturn π A) j ⟨x, hx⟩ := by
      apply Subtype.ext
      rw [← iterate_cycleSegSteps, ← hpj]
      exact Function.iterate_minimalPeriod
    have hq_le_j : q ≤ j := hj_per.minimalPeriod_le hj0
    omega
  · exact hper.minimalPeriod_le hsteps_pos

/-- **Orbit Step-Budget Bound**: the summed steps across all anchor segments on `x`'s cycle
never exceed `Fintype.card α`. Directly justifies the `steps ≤ m` budget in `src/open/lanes.rs`. -/
theorem cycleSegSteps_fullCycle_le_card (π : Equiv.Perm α) (A : Set α)
    [DecidablePred (· ∈ A)] (x : α) (hx : x ∈ A) :
    let q := Function.minimalPeriod (firstReturn π A) ⟨x, hx⟩
    cycleSegSteps π A x hx q ≤ Fintype.card α := by
  intro q
  rw [cycleSegSteps_fullCycle_eq_minimalPeriod π A x hx]
  have hinj : Function.Injective (fun j : Fin (Function.minimalPeriod π x) => π^[j.val] x) := by
    intro a b hab
    apply Fin.ext
    rcases lt_trichotomy a.val b.val with hlt | heq | hgt
    · have hper : Function.IsPeriodicPt π (b.val - a.val) x := by
        change π^[b.val - a.val] x = x
        apply (π.injective.iterate a.val)
        rw [← Function.iterate_add_apply, Nat.add_sub_of_le hlt.le]
        exact hab.symm
      have hle := hper.minimalPeriod_le (Nat.sub_pos_of_lt hlt)
      omega
    · exact heq
    · have hper : Function.IsPeriodicPt π (a.val - b.val) x := by
        change π^[a.val - b.val] x = x
        apply (π.injective.iterate b.val)
        rw [← Function.iterate_add_apply, Nat.add_sub_of_le hgt.le]
        exact hab
      have hle := hper.minimalPeriod_le (Nat.sub_pos_of_lt hgt)
      omega
  simpa using Fintype.card_le_of_injective _ hinj

/-- **Unified First-Return Multi-Lane Stitching Theorem**: stitching `segWord` around the
entire first-return cycle of `x ∈ A` equals one full period of `walkWords`, and periodically
tiling the result with `repeatDoubling` (or `repeatTile`) to length `n` reproduces
`(walkWords π W x n).take n`. -/
theorem repeatDoubling_cycleSegWords_eq_walkWords (π : Equiv.Perm α) (W : α → List β)
    (hW : ∀ a, 0 < (W a).length) (A : Set α) [DecidablePred (· ∈ A)]
    (x : α) (hx : x ∈ A) (n : ℕ) :
    let q := Function.minimalPeriod (firstReturn π A) ⟨x, hx⟩
    repeatDoubling n (cycleSegWords π W A x hx q) = (walkWords π W x n).take n := by
  intro q
  have hsteps := cycleSegSteps_fullCycle_eq_minimalPeriod π A x hx
  have hwords : cycleSegWords π W A x hx q = walkWords π W x (Function.minimalPeriod π x) := by
    rw [cycleSegWords_eq_walkWords, hsteps]
  have hp0 : 0 < Function.minimalPeriod π x := perm_minimalPeriod_pos π x
  have hwp : 0 < (walkWords π W x (Function.minimalPeriod π x)).length :=
    lt_of_lt_of_le hp0 (le_walkWords_length π W hW x (Function.minimalPeriod π x))
  rw [hwords, repeatDoubling_eq_repeatTile n hwp]
  exact (walkWords_take_eq_repeatTile_period π W hW hp0 Function.iterate_minimalPeriod n).symm

end FirstReturnStitch

section BwtInstantiations

/-- **Forward Multi-Lane BWT Assembly (`bwt::walk_segments`, `coop::walk_room`)**:
for any column `L : Fin n → α`, origin `origPtr`, and anchor set `A` containing
`r₀ = Tuple.sort L origPtr`, stitching forward `Ψ = Tuple.sort L` anchor segments and tiling to
length `n` reproduces the exact reference `Ψ`-walk. -/
theorem assembleForward_eq_walk {n : ℕ} {α : Type*} [LinearOrder α]
    (L : Fin n → α) (origPtr : Fin n) (A : Set (Fin n)) [DecidablePred (· ∈ A)]
    (hA : Tuple.sort L origPtr ∈ A) :
    let ψ := Tuple.sort L
    let r0 := ψ origPtr
    let q := Function.minimalPeriod (firstReturn ψ A) ⟨r0, hA⟩
    repeatDoubling n (cycleSegWords ψ (fun r => [L r]) A r0 hA q) =
      List.ofFn (fun j : Fin n => L (ψ^[j.val + 1] origPtr)) := by
  intro ψ r0 q
  have h := repeatDoubling_cycleSegWords_eq_walkWords ψ (fun r => [L r])
    (fun _ => Nat.zero_lt_one) A r0 hA n
  rw [h, walkWords_singleton, List.take_of_length_le (by simp)]
  rfl

/-- Forward multi-lane BWT assembly recovers `List.ofFn t` on any non-empty BWT block. -/
theorem assembleForward_bwt {n : ℕ} [NeZero n] {α : Type*} [LinearOrder α]
    (t : Fin n → α) (A : Set (Fin n)) [DecidablePred (· ∈ A)]
    (hA : Tuple.sort (bwtLast t) (bwtOrigPtr t) ∈ A) :
    let ψ := Tuple.sort (bwtLast t)
    let r0 := ψ (bwtOrigPtr t)
    let q := Function.minimalPeriod (firstReturn ψ A) ⟨r0, hA⟩
    repeatDoubling n (cycleSegWords ψ (fun r => [bwtLast t r]) A r0 hA q) = List.ofFn t := by
  intro ψ r0 q
  rw [assembleForward_eq_walk (bwtLast t) (bwtOrigPtr t) A hA]
  simp only [bwtLast_iterate_psi_origPtr]

/-- **Backward Multi-Lane BWT Assembly (`bwt::walk_back_room`, `coop::walk_room_back`,
`SegScratch::assemble_reversed`)**:
for EVERY column `L : Fin n → α` (even non-BWT / multi-cycle corrupt columns), stitching
backward `lf L` segments around `origPtr`'s cycle, reversing the closed cycle word, and
applying `repeatDoubling` (`repeat_cycle`) produces the exact forward `Ψ`-walk. -/
theorem assembleReversed_eq_walk {n : ℕ} {α : Type*} [LinearOrder α]
    (L : Fin n → α) (origPtr : Fin n) (A : Set (Fin n)) [DecidablePred (· ∈ A)]
    (hA : origPtr ∈ A) :
    let π := lf L
    let q := Function.minimalPeriod (firstReturn π A) ⟨origPtr, hA⟩
    repeatDoubling n (cycleSegWords π (fun r => [L r]) A origPtr hA q).reverse =
      List.ofFn (fun j : Fin n => L ((Tuple.sort L)^[j.val + 1] origPtr)) := by
  intro π q
  set p := Function.minimalPeriod π origPtr
  have hp0 : 0 < p := perm_minimalPeriod_pos π origPtr
  have hsteps : cycleSegSteps π A origPtr hA q = p :=
    cycleSegSteps_fullCycle_eq_minimalPeriod π A origPtr hA
  have hwords : cycleSegWords π (fun r => [L r]) A origPtr hA q =
      walkWords π (fun r => [L r]) origPtr p := by
    rw [cycleSegWords_eq_walkWords, hsteps]
  have hper : π^[p] origPtr = origPtr := Function.iterate_minimalPeriod
  have hrev := walkWords_singleton_reverse_of_periodic π L hper
  have hsymm_per : π.symm^[p] (π.symm origPtr) = π.symm origPtr := by
    have h1 : π.symm^[p] origPtr = origPtr := by
      have := symm_iterate_iterate_eq π (le_refl p) origPtr
      rw [hper, Nat.sub_self] at this
      exact this
    rw [← Function.iterate_succ_apply, Function.iterate_succ_apply', h1]
  have hlen : 0 < (walkWords π.symm (fun r => [L r]) (π.symm origPtr) p).length := by
    rw [walkWords_singleton, List.length_ofFn]; exact hp0
  rw [hwords, hrev, repeatDoubling_eq_repeatTile n hlen,
    ← walkWords_singleton_eq_repeatTile_period π.symm L hp0 hsymm_per n,
    walkWords_singleton]
  rfl

/-- Backward multi-lane BWT assembly recovers `List.ofFn t` on any non-empty BWT block. -/
theorem assembleReversed_bwt {n : ℕ} [NeZero n] {α : Type*} [LinearOrder α]
    (t : Fin n → α) (A : Set (Fin n)) [DecidablePred (· ∈ A)]
    (hA : bwtOrigPtr t ∈ A) :
    let π := lf (bwtLast t)
    let q := Function.minimalPeriod (firstReturn π A) ⟨bwtOrigPtr t, hA⟩
    repeatDoubling n (cycleSegWords π (fun r => [bwtLast t r]) A (bwtOrigPtr t) hA q).reverse =
      List.ofFn t := by
  intro π q
  rw [assembleReversed_eq_walk (bwtLast t) (bwtOrigPtr t) A hA]
  simp only [bwtLast_iterate_psi_origPtr]

/-- Connecting `walkWords` on `ψ_m = (S.toPerm hS).symm` with word emission
`W r = S.wordAt (ψ_m r).val` to `LeanBwt.tourWords`. -/
theorem walkWords_eq_tourWords {α ι : Type*} [DecidableEq ι]
    {S : WordIET α ι} (hS : S.WellFormed) (x : Fin S.totalWidth) (k : ℕ) :
    let ψm := (S.toPerm hS).symm
    walkWords ψm (fun r => S.wordAt (ψm r).val) x k = tourWords S x.val k := by
  intro ψm
  induction k generalizing x with
  | zero => rfl
  | succ k ih =>
    simp only [walkWords_succ, tourWords]
    have hval : (ψm x).val = S.flip.eval x.val := rfl
    rw [ih (ψm x), hval]

private theorem wordAt_length_pos_of_lt {α ι : Type*} [DecidableEq ι]
    {S : WordIET α ι} (hS : S.WellFormed) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    {k : ℕ} (hk : k < S.totalWidth) : 0 < (S.wordAt k).length := by
  have hne : locate S.width S.top k ≠ none := by
    rw [ne_eq, locate_eq_none_iff]
    exact not_le.mpr hk
  cases hloc : locate S.width S.top k with
  | none => exact absurd hloc hne
  | some p =>
    have hmem : p.1 ∈ S.top := (locate_eq_some_iff S.width hS.1 k p.1 p.2).mp hloc |>.1
    simpa [WordIET.wordAt, hloc] using hw p.1 hmem

/-- **Word-Valued Retained-Prefix Multi-Lane Tour Stitching (`src/open/lanes.rs` core)**:
for any `WordIET` state `S` representing `(lf L, L)` on `[0, m)` with non-empty piece words,
any marked retained row `mark < m`, and any anchor set `A ⊆ Fin m` containing `mark`,
stitching the forward `Ψ_m` anchor segments around `mark`'s cycle and periodically tiling via
`repeatDoubling` to length `n` equals `tourReadout S mark.val 0 n`, and hence the full
reference `Ψ`-walk from `mark`. -/
theorem assembleTour_eq_tourReadout {n : ℕ} {α ι : Type*} [LinearOrder α] [DecidableEq ι]
    {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents (lf L) L) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (mark : Fin S.totalWidth) (A : Set (Fin S.totalWidth)) [DecidablePred (· ∈ A)]
    (hA : mark ∈ A) :
    let ψm := (S.toPerm h.wf).symm
    let W := fun r : Fin S.totalWidth => S.wordAt (ψm r).val
    let q := Function.minimalPeriod (firstReturn ψm A) ⟨mark, hA⟩
    repeatDoubling n (cycleSegWords ψm W A mark hA q) = tourReadout S mark.val 0 n := by
  intro ψm W q
  have hW_pos : ∀ r : Fin S.totalWidth, 0 < (W r).length :=
    fun r => wordAt_length_pos_of_lt h.wf hw (ψm r).isLt
  rw [repeatDoubling_cycleSegWords_eq_walkWords ψm W hW_pos A mark hA n,
    walkWords_eq_tourWords h.wf mark n]
  simp [tourReadout]

/-- Composing `assembleTour_eq_tourReadout` directly with `LeanBwt.tourReadout_eq_walk` and
`LeanBwt.bwtLast_iterate_psi_origPtr`: multi-lane retained-prefix stitching recovers
`List.ofFn t` on any non-empty BWT block whose `origPtr` is retained (`origPtr < S.totalWidth`). -/
theorem assembleTour_bwt {n : ℕ} [NeZero n] {α ι : Type*} [LinearOrder α] [DecidableEq ι]
    {t : Fin n → α} {S : WordIET α ι}
    (h : S.Represents (lf (bwtLast t)) (bwtLast t))
    (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (hmark : (bwtOrigPtr t).val < S.totalWidth)
    (A : Set (Fin S.totalWidth)) [DecidablePred (· ∈ A)]
    (hA : ⟨(bwtOrigPtr t).val, hmark⟩ ∈ A) :
    let ψm := (S.toPerm h.wf).symm
    let W := fun r : Fin S.totalWidth => S.wordAt (ψm r).val
    let mark : Fin S.totalWidth := ⟨(bwtOrigPtr t).val, hmark⟩
    let q := Function.minimalPeriod (firstReturn ψm A) ⟨mark, hA⟩
    repeatDoubling n (cycleSegWords ψm W A mark hA q) = List.ofFn t := by
  intro ψm W mark q
  rw [assembleTour_eq_tourReadout h hw mark A hA]
  have hwd_pos : 0 < (S.wordAt (bwtOrigPtr t).val).length :=
    wordAt_length_pos_of_lt h.wf hw hmark
  have heq := tourReadout_eq_walk h hw hmark hwd_pos
    (rfl : (lf (bwtLast t))^[0] (bwtOrigPtr t) = bwtOrigPtr t)
  rw [heq]
  congr 1
  funext j
  exact bwtLast_iterate_psi_origPtr t j

end BwtInstantiations

end LeanBwt.CellsLanes
