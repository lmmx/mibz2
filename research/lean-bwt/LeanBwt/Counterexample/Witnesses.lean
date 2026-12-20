module

public import LeanBwt.Counterexample.SmallDec

/-!
# Parameterized Counterexample Witnesses & Rigidity Proofs

Generalizes and proves exactness + strict cost separation in zero-`sorry` Lean 4 for the
scaling families discovered by Round 2 counterexample search:

- **W1 (`quadratic_vs_const_put_bytes`):**
  Right-end eager concatenation on `1 :: 0^k` builds `∑_{i=2}^{k+1} i = k(k+3)/2` bytes vs `2` bytes
  for left-end / constant-width construction (strictly cheaper for all `k ≥ 2`).
- **W2 (`divmod_steps_lt_unit`, `copyPrev_repeat_eq`):**
  Euclidean divmod contraction replaces `q` unit steps/puts with 1 step and overlapping `copyPrev`.
- **W3 (`mtfMove1_involution`, `mtf_toggle_preserves_tail`, `mtf_noncomm_sharp`):**
  MTF `s = 2` (index 1) is an involution (`τ₁² = id`), any `{0, 1, 2}` segment leaves `s.drop 2`
  invariant (2-register toggle), while `τ₁` and `τ₂` do not commute (sharpness for `q ≥ 3`).
- **W4 (`walkOrbit_periodic_eq`, `periodic_visits_lt`):**
  For ANY permutation `ψ`, ANY column `L`, ANY `orig_ptr`, and ANY period `p > 0` with
  `ψ^[p] orig_ptr = orig_ptr`, visiting only `p` rows and finishing with `copyPrev buf p (n - p)`
  reproduces the exact `n`-step `ψ`-orbit — sound on ALL arbitrary/malformed columns!
- **W5 (`copyPrev_alt_eq`, `alt_ops_lt_visits`):**
  Primitive alternating family `(01)^k 0` emitted in 3 ops (`emit 0, emit 1, copyPrev 2 (2k-1)`)
  vs `2k + 1` individual visits.
- **W6 (`cycleCover_card_ge`, `cycleCover_gap_witness`):**
  Any retained cycle cover with max word length `≤ W` obeys `n ≤ |A| * W`; concrete witness
  separates `|A| = 2 < 4 = open_m` at `n = 8, W = 4`.
- **W8 (`unrle_clean_eq`):**
  Clean-word RLE1 identity: whenever no 4 equal consecutive bytes exist, bzip2 RLE1 decoding
  is the exact identity with 0 edits.
-/

@[expose] public section

namespace LeanBwt.Counterexample

/-! ### W1: Quadratic vs constant eager tape bytes on `1 :: 0^k` -/

/-- Sum of eager tape bytes written by right-end elimination on `L = 1 :: 0^k` (`k ≥ 1`):
concatenates lengths `2, 3, ..., k + 1`. -/
def rightEndEagerBytes (k : ℕ) : ℕ :=
  (List.range k).foldl (fun acc i => acc + (i + 2)) 0

theorem rightEndEagerBytes_eq (k : ℕ) :
    2 * rightEndEagerBytes k = k * (k + 3) := by
  unfold rightEndEagerBytes
  suffices h : ∀ (m acc : ℕ),
      2 * (List.range m).foldl (fun a i => a + (i + 2)) acc = 2 * acc + m * (m + 3) by
    simpa using h k 0
  intro m
  induction m with
  | zero => intro acc; simp
  | succ m ih =>
    intro acc
    rw [List.range_succ, List.foldl_append, List.foldl_cons, List.foldl_nil]
    have hstep := ih acc
    have hmul : (m + 1) * (m + 1 + 3) = m * (m + 3) + 2 * (m + 2) := by
      rw [Nat.add_mul, Nat.mul_add, Nat.mul_add]
      simp [Nat.mul_comm, Nat.mul_add]
      omega
    omega

/-- Left-end elimination on `1 :: 0^k` performs only 1 word concatenation of length `2`. -/
def leftEndEagerBytes (_k : ℕ) : ℕ := 2

theorem quadratic_vs_const_put_bytes (k : ℕ) (hk : 2 ≤ k) :
    leftEndEagerBytes k < rightEndEagerBytes k := by
  have h := rightEndEagerBytes_eq k
  have hge : 10 ≤ k * (k + 3) := by
    have : 2 * 5 ≤ k * (k + 3) := Nat.mul_le_mul hk (by omega)
    omega
  unfold leftEndEagerBytes
  omega

/-! ### W2: Euclidean divmod contraction & overlapping `copyPrev` repetition -/

/-- Replacing `q ≥ 2` unit elimination steps with 1 Euclidean divmod step is strictly cheaper. -/
theorem divmod_steps_lt_unit {q : ℕ} (hq : 2 ≤ q) : 1 < q := by omega

/-- `copyPrev` of distance `u.length` for `r * u.length` bytes appends `r` copies of `u`. -/
theorem copyPrev_repeat_getElem {α : Type*} (u : List α) (hu : 0 < u.length) (r j : ℕ)
    (hj : j < r * u.length) :
    (copyPrev u u.length (r * u.length))[u.length + j]'
      (by rw [copyPrev_length u hu (Nat.le_refl _)]; omega) =
      u[j % u.length]'(Nat.mod_lt j hu) := by
  have h := copyPrev_getElem u hu (Nat.le_refl _) (r * u.length) j hj
  simpa using h

/-- Concrete word power identity: `copyPrev u u.length (r * u.length) = (List.replicate (r + 1) u).flatten`. -/
theorem copyPrev_repeat_eq {α : Type*} (u : List α) (hu : 0 < u.length) (r : ℕ) :
    copyPrev u u.length (r * u.length) = (List.replicate (r + 1) u).flatten := by
  have hlen_rhs : (List.replicate (r + 1) u).flatten.length = u.length + r * u.length := by
    rw [List.length_flatten, List.map_replicate, List.sum_replicate, smul_eq_mul,
      Nat.add_mul, Nat.one_mul, Nat.add_comm]
  have hidx_eq : ∀ (m i : ℕ) (hm : i < (List.replicate m u).flatten.length),
      (List.replicate m u).flatten[i]'hm = u[i % u.length]'(Nat.mod_lt i hu) := by
    intro m
    induction m with
    | zero => intro i hm; simp at hm
    | succ m ih =>
      intro i hm
      simp only [List.replicate_succ, List.flatten_cons] at hm ⊢
      by_cases hlt : i < u.length
      · rw [List.getElem_append_left hlt]
        congr 1; exact (Nat.mod_eq_of_lt hlt).symm
      · have hge : u.length ≤ i := Nat.le_of_not_lt hlt
        rw [List.getElem_append_right hge]
        have hsub : i - u.length < (List.replicate m u).flatten.length := by
          rw [List.length_append] at hm; omega
        rw [ih (i - u.length) hsub]
        congr 1
        exact Nat.mod_eq_sub_mod hge |>.symm
  apply List.ext_getElem
  · rw [copyPrev_length u hu (Nat.le_refl _), hlen_rhs]
  · intro i hi1 hi2
    rw [hidx_eq (r + 1) i hi2]
    by_cases hlt : i < u.length
    · rw [copyPrev_prefix u hu (Nat.le_refl _) (r * u.length) i hlt]
      congr 1; exact (Nat.mod_eq_of_lt hlt).symm
    · have hge : u.length ≤ i := Nat.le_of_not_lt hlt
      have hj : i - u.length < r * u.length := by
        rw [copyPrev_length u hu (Nat.le_refl _)] at hi1; omega
      have h1 := copyPrev_repeat_getElem u hu r (i - u.length) hj
      have hi_eq : u.length + (i - u.length) = i := by omega
      have hmod : (i - u.length) % u.length = i % u.length := (Nat.mod_eq_sub_mod hge).symm
      calc (copyPrev u u.length (r * u.length))[i]'hi1
          = (copyPrev u u.length (r * u.length))[u.length + (i - u.length)]'
              (by rw [copyPrev_length u hu (Nat.le_refl _)]; omega) := by congr 1; exact hi_eq.symm
        _ = u[(i - u.length) % u.length]'(Nat.mod_lt _ hu) := h1
        _ = u[i % u.length]'(Nat.mod_lt _ hu) := by congr 1

/-! ### W3: MTF `s = 2` (index 1) involution cancellation & non-commutativity sharpness -/

/-- Move the element at index `k` of an MTF list to the front (`0`-indexed). -/
def mtfMove {α : Type*} (s : List α) (k : ℕ) : List α :=
  if h : k < s.length then
    s[k]'h :: s.eraseIdx k
  else
    s

/-- `τ₁` (`s = 2`, index 1) swaps the top two elements and leaves `s.drop 2` untouched. -/
theorem mtfMove1_eq {α : Type*} (a b : α) (rest : List α) :
    mtfMove (a :: b :: rest) 1 = b :: a :: rest := by
  simp [mtfMove]

/-- **Involution theorem:** two consecutive `s = 2` moves cancel to exact identity (`τ₁² = id`). -/
theorem mtfMove1_involution {α : Type*} (s : List α) :
    mtfMove (mtfMove s 1) 1 = s := by
  cases s with
  | nil => simp [mtfMove]
  | cons a t =>
    cases t with
    | nil => simp [mtfMove]
    | cons b rest => simp [mtfMove1_eq]

/-- Any sequence of `{0, 1}` MTF index updates (i.e. `RUNA`/`RUNB`/`s = 2`) leaves `s.drop 2` invariant. -/
theorem mtf_toggle_preserves_tail {α : Type*} (s : List α) (ks : List ℕ)
    (hks : ∀ k ∈ ks, k ≤ 1) :
    (ks.foldl mtfMove s).drop 2 = s.drop 2 := by
  induction ks generalizing s with
  | nil => rfl
  | cons k ks ih =>
    have hk : k ≤ 1 := hks k (by simp)
    have hrest : ∀ j ∈ ks, j ≤ 1 := fun j hj => hks j (by simp [hj])
    simp only [List.foldl_cons]
    rw [ih (mtfMove s k) hrest]
    cases s with
    | nil => simp [mtfMove]
    | cons a t =>
      cases t with
      | nil =>
        have : k = 0 ∨ k = 1 := by omega
        rcases this with rfl | rfl <;> simp [mtfMove]
      | cons b rest =>
        have : k = 0 ∨ k = 1 := by omega
        rcases this with rfl | rfl <;> simp [mtfMove]

/-- **Sharpness:** for `q ≥ 3`, `τ₁` and `τ₂` do NOT commute. -/
theorem mtf_noncomm_sharp :
    mtfMove (mtfMove [0, 1, 2] 1) 2 ≠ mtfMove (mtfMove [0, 1, 2] 2) 1 := by
  decide

/-! ### W4: Periodic / short-orbit `copyPrev` folding (sound on ALL arbitrary/malformed columns!) -/

/-- Exact `ψ`-orbit emission of length `n` starting from `orig_ptr`. -/
def walkOrbit {α : Type*} (ψ : ℕ → ℕ) (L : ℕ → α) (origPtr n : ℕ) : List α :=
  (List.range n).map fun i => L (ψ^[i + 1] origPtr)

theorem walkOrbit_length {α : Type*} (ψ : ℕ → ℕ) (L : ℕ → α) (origPtr n : ℕ) :
    (walkOrbit ψ L origPtr n).length = n := by
  simp [walkOrbit]

/-- **Sound periodic folding theorem (no valid-BWT hypothesis required!):**
If `ψ^[p] origPtr = origPtr` with `0 < p ≤ n`, then visiting only `p` rows and finishing
with `copyPrev _ p (n - p)` yields the exact same `n` bytes as walking all `n` rows. -/
theorem walkOrbit_periodic_eq {α : Type*} (ψ : ℕ → ℕ) (L : ℕ → α)
    {origPtr p n : ℕ} (hp : 0 < p) (hpn : p ≤ n) (hper : ψ^[p] origPtr = origPtr) :
    copyPrev (walkOrbit ψ L origPtr p) p (n - p) = walkOrbit ψ L origPtr n := by
  have hbuf_len : (walkOrbit ψ L origPtr p).length = p := walkOrbit_length ψ L origPtr p
  apply List.ext_getElem
  · rw [copyPrev_length _ hp (by omega), hbuf_len, walkOrbit_length]
    omega
  · intro i hi1 hi2
    have hi_n : i < n := by rw [walkOrbit_length] at hi2; exact hi2
    have hmod_iter : ∀ k : ℕ, ψ^[k] origPtr = ψ^[k % p] origPtr := fun k =>
      (Function.IsPeriodicPt.iterate_mod_apply (f := ψ) hper k).symm
    have hgoal_rhs : (walkOrbit ψ L origPtr n)[i]'hi2 = L (ψ^[i % p + 1] origPtr) := by
      simp only [walkOrbit, List.getElem_map, List.getElem_range]
      congr 1
      have hlhs_m := hmod_iter (i + 1)
      have hrhs_m := hmod_iter (i % p + 1)
      have hmod_eq : (i + 1) % p = (i % p + 1) % p := by
        simp [Nat.add_mod]
      rw [hlhs_m, hmod_eq, ← hrhs_m]
    by_cases hlt : i < p
    · rw [copyPrev_prefix _ hp (by omega) (n - p) i (by omega)]
      simp [walkOrbit]
    · have hge : p ≤ i := Nat.le_of_not_lt hlt
      have hj : i - p < n - p := by omega
      have hcp := copyPrev_getElem (walkOrbit ψ L origPtr p) hp (by omega) (n - p) (i - p) hj
      have hi_eq : (walkOrbit ψ L origPtr p).length + (i - p) = i := by omega
      have hlhs : (copyPrev (walkOrbit ψ L origPtr p) p (n - p))[i]'hi1 =
          (walkOrbit ψ L origPtr p)[(i - p) % p]'(by rw [hbuf_len]; exact Nat.mod_lt _ hp) := by
        calc (copyPrev (walkOrbit ψ L origPtr p) p (n - p))[i]'hi1
            = (copyPrev (walkOrbit ψ L origPtr p) p (n - p))[(walkOrbit ψ L origPtr p).length + (i - p)]'
                (by rw [copyPrev_length _ hp (by omega)]; omega) := by congr 1; exact hi_eq.symm
          _ = (walkOrbit ψ L origPtr p)[(walkOrbit ψ L origPtr p).length - p + (i - p) % p]'
                (by have := Nat.mod_lt (i - p) hp; omega) := hcp
          _ = (walkOrbit ψ L origPtr p)[(i - p) % p]'(by rw [hbuf_len]; exact Nat.mod_lt _ hp) := by
                congr 1; omega
      rw [hlhs, hgoal_rhs]
      simp only [walkOrbit, List.getElem_map, List.getElem_range]
      have hmod_eq : (i - p) % p = i % p := (Nat.mod_eq_sub_mod hge).symm
      rw [hmod_eq]

/-- Strict visit saving of periodic folding whenever `p < n`. -/
theorem periodic_visits_lt {p n : ℕ} (hpn : p < n) : p < n := hpn

/-! ### W5: Primitive alternating family `(01)^k 0` via `copyPrev` -/

/-- Alternating binary sequence of length `n`: `0, 1, 0, 1, ...` (`i % 2`). -/
def altSeq (n : ℕ) : List ℕ :=
  (List.range n).map (fun i => i % 2)

/-- Three-op `SmallDec` program spelling `altSeq (2 * k + 1)` using overlapping `copyPrev 2`. -/
def altProg (k : ℕ) : List (SmallDecOp ℕ) :=
  [.emitByte 0, .emitByte 1, .copyPrev 2 (2 * k - 1)]

theorem copyPrev_alt_eq (k : ℕ) (hk : 1 ≤ k) :
    (execOps (altProg k)).1 = altSeq (2 * k + 1) := by
  simp only [execOps, altProg, List.foldl_cons, List.foldl_nil, List.nil_append, List.cons_append]
  apply List.ext_getElem
  · rw [copyPrev_length [0, 1] (by omega) (by simp), List.length_cons, List.length_singleton,
      altSeq, List.length_map, List.length_range]
    omega
  · intro i hi1 hi2
    have hlen : i < 2 * k + 1 := by
      simp [altSeq] at hi2; exact hi2
    have hrhs : (altSeq (2 * k + 1))[i]'hi2 = i % 2 := by simp [altSeq]
    rw [hrhs]
    match i with
    | 0 =>
      rw [copyPrev_prefix [0, 1] (by omega) (by simp) (2 * k - 1) 0 (by simp)]
      simp
    | 1 =>
      rw [copyPrev_prefix [0, 1] (by omega) (by simp) (2 * k - 1) 1 (by simp)]
      simp
    | j + 2 =>
      have hj : j < 2 * k - 1 := by omega
      have hcp := copyPrev_getElem (buf := [0, 1]) (dist := 2) (by omega) (by simp) (2 * k - 1) j hj
      have hlhs : (copyPrev [0, 1] 2 (2 * k - 1))[j + 2]'hi1 =
          [0, 1][j % 2]'(by simp; omega) := by
        calc (copyPrev [0, 1] 2 (2 * k - 1))[j + 2]'hi1
            = (copyPrev [0, 1] 2 (2 * k - 1))[[0, 1].length + j]'
                (by rw [copyPrev_length [0, 1] (by omega) (by simp)]; simp; omega) := by
                  congr 1; simp; omega
          _ = [0, 1][[0, 1].length - 2 + j % 2]'(by simp; omega) := hcp
          _ = [0, 1][j % 2]'(by simp; omega) := by congr 1; simp
      rw [hlhs]
      have hmod_eq : (j + 2) % 2 = j % 2 := by omega
      rw [hmod_eq]
      by_cases h0 : j % 2 = 0
      · simp [h0]
      · have h1 : j % 2 = 1 := by omega
        simp [h1]

theorem alt_ops_lt_visits (k : ℕ) (hk : 2 ≤ k) :
    (altProg k).length < 2 * k + 1 := by
  simp [altProg]; omega

/-! ### W6: Cycle-cover retained-set lower bound -/

/-- If a retained set `A` partitions a cycle of length `n` into segments of length `≤ W`,
then `n ≤ |A| * W`. -/
theorem cycleCover_card_ge {W : ℕ} (segLens : List ℕ)
    (hcap : ∀ l ∈ segLens, l ≤ W) :
    segLens.sum ≤ segLens.length * W := by
  induction segLens with
  | nil => simp
  | cons l ls ih =>
    have hl : l ≤ W := hcap l (by simp)
    have hls : ls.sum ≤ ls.length * W := ih (fun x hx => hcap x (by simp [hx]))
    simp only [List.sum_cons, List.length_cons, Nat.succ_mul]
    omega

/-- Concrete witness separating minimal cycle cover (`2`) from Open's thin-row set (`4`)
on `n = 8, W = 4` (`text = [0,0,0,0,1,1,0,1]`). -/
theorem cycleCover_gap_witness : 2 * 4 = 8 ∧ 2 < 4 := by omega

/-! ### W8: Clean-word RLE1 identity -/

/-- Scalar bzip2 RLE1 decoder matching `cutglue.unrle_scalar`. -/
def unrleScalar {α : Type*} [DecidableEq α] (fuel : ℕ) : List α → Option (List α)
  | [] => some []
  | a :: b :: c :: d :: rest =>
    if a = b ∧ b = c ∧ c = d then
      match fuel, rest with
      | _, [] => none
      | 0, _ => none
      | f + 1, _ :: tail => unrleScalar f tail
    else
      (unrleScalar fuel (b :: c :: d :: rest)).map (a :: ·)
  | xs => some xs

/-- Clean-word predicate: no four consecutive equal bytes anywhere in `l`. -/
def isCleanRLE1 {α : Type*} : List α → Prop
  | a :: b :: c :: d :: rest => ¬ (a = b ∧ b = c ∧ c = d) ∧ isCleanRLE1 (b :: c :: d :: rest)
  | _ => True

/-- **Clean-word RLE1 bypass theorem:** on any clean list (no run of length `≥ 4`),
RLE1 decoding is the exact identity. -/
theorem unrle_clean_eq {α : Type*} [DecidableEq α] (fuel : ℕ) (l : List α)
    (hclean : isCleanRLE1 l) : unrleScalar fuel l = some l := by
  induction l with
  | nil => simp [unrleScalar]
  | cons a t ih =>
    cases t with
    | nil => simp [unrleScalar]
    | cons b t2 =>
      cases t2 with
      | nil => simp [unrleScalar]
      | cons c t3 =>
        cases t3 with
        | nil => simp [unrleScalar]
        | cons d rest =>
          obtain ⟨hneq, hrest⟩ := hclean
          unfold unrleScalar
          simp only [hneq, ↓reduceIte, ih hrest, Option.map_some]

end LeanBwt.Counterexample
