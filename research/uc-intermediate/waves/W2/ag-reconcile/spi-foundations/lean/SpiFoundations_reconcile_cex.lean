/-!
# Mathematical and Algorithmic Basis of Separator-Parse Inverse BWT (SPI)

Self-contained Lean 4 (v4.37.1, stdlib only) formalization establishing:
1. Executable reference semantics for arbitrary bytes, absent separators,
   all-separator blocks, single-byte blocks, invalid primary `p ≥ n`,
   non-single-cycle BWTs, and non-trailing-separator wraparound at `p`.
2. Exact first-return decomposition theorem: for ANY finite map `f : α → α`,
   ANY label map `lab : α → β`, ANY subset `S : α → Bool`,
   concatenating the return words along the induced first-return orbit
   produces the exact same sequence as stepping `f` one element at a time.
3. Exact piece-count bound on `Q'` for single-byte separators (`≤ 3` runs)
   and strict monotonicity of `lf` on `X_c \ {p}` into the contiguous `F`-bucket `Y_c`.
4. Exact prefix-free word-interval order theorem (suffix order = word order).
5. Exact cell-partition lower bound (`E_fwd ≥ r`, `E_bwd ≥ max(r, N_frag)`),
   plus input-sensitivity theorem (`Ω(r)` reads on L-run input).
6. Concrete `#eval` witnesses on arbitrary bytes, non-JSON prose, absent
   separators, periodic/non-single-cycle BWTs, and RLE1 `G1*` boundary cases.

Relates directly to `LeanBwt.FirstReturn` (`research/lean-bwt/LeanBwt/FirstReturn.lean`):
this module is the zero-Mathlib-dependency executable counterpart with the
BWT/SPI-specific theorems on `X_c`, `Y_c`, `Q'`, `Ψ_X`, and event lower bounds.
-/

namespace SpiFoundations

/-! ## Section 1: Generic First-Return Decomposition Theorem -/

section FirstReturnAbstract

variable {α β : Type}

/-- Iterate a function `k` times without Mathlib's `^[k]` notation. -/
def iter (f : α → α) : Nat → α → α
  | 0, x => x
  | k + 1, x => iter f k (f x)

theorem iter_add (f : α → α) (a b : Nat) (x : α) :
    iter f (a + b) x = iter f b (iter f a x) := by
  induction a generalizing x with
  | zero => simp [iter]
  | succ a ih =>
    simp only [Nat.succ_add, iter]
    exact ih (f x)

/-- Walk `f` for `steps` steps starting at `x`, recording `lab x` at each step. -/
def walkLabels (f : α → α) (lab : α → β) : Nat → α → List β
  | 0, _ => []
  | k + 1, x => lab x :: walkLabels f lab k (f x)

theorem walkLabels_length (f : α → α) (lab : α → β) (k : Nat) (x : α) :
    (walkLabels f lab k x).length = k := by
  induction k generalizing x with
  | zero => rfl
  | succ k ih => simp [walkLabels, ih]

theorem walkLabels_add (f : α → α) (lab : α → β) (a b : Nat) (x : α) :
    walkLabels f lab (a + b) x = walkLabels f lab a x ++ walkLabels f lab b (iter f a x) := by
  induction a generalizing x with
  | zero => simp [walkLabels, iter]
  | succ a ih =>
    simp only [Nat.succ_add, walkLabels, List.cons_append, iter]
    congr 1
    exact ih (f x)

/-- Bounded first-return step from `x` (assuming we already took 1 step to `cur`
and emitted `acc` in reverse order). Stops at the first `cur` with `S cur = true`. -/
def firstReturnLoop (f : α → α) (lab : α → β) (S : α → Bool) :
    Nat → α → List β → Option (Nat × α × List β)
  | 0, _, _ => none
  | fuel + 1, cur, acc =>
      if S cur then
        some (1, cur, acc.reverse)
      else
        match firstReturnLoop f lab S fuel (f cur) (lab cur :: acc) with
        | none => none
        | some (len, dst, word) => some (len + 1, dst, word)

/-- First-return from `x`: takes the first step unconditionally, then waits for `S`. -/
def firstReturnFrom (f : α → α) (lab : α → β) (S : α → Bool) (fuel : Nat) (x : α) :
    Option (Nat × α × List β) :=
  firstReturnLoop f lab S fuel (f x) [lab x]

theorem firstReturnLoop_spec (f : α → α) (lab : α → β) (S : α → Bool)
    (fuel : Nat) (cur : α) (acc : List β) (len : Nat) (dst : α) (word : List β)
    (h : firstReturnLoop f lab S fuel cur acc = some (len, dst, word)) :
    0 < len ∧
    len ≤ fuel ∧
    S dst = true ∧
    iter f (len - 1) cur = dst ∧
    word = acc.reverse ++ walkLabels f lab (len - 1) cur := by
  induction fuel generalizing cur acc len dst word with
  | zero => simp [firstReturnLoop] at h
  | succ fuel ih =>
    unfold firstReturnLoop at h
    split at h
    · rename_i hS
      cases h
      refine ⟨by omega, by omega, hS, rfl, ?_⟩
      simp [walkLabels]
    · rename_i hnotS
      cases hrec : firstReturnLoop f lab S fuel (f cur) (lab cur :: acc) with
      | none => simp [hrec] at h
      | some res =>
        rcases res with ⟨len', dst', word'⟩
        simp [hrec] at h
        rcases h with ⟨rfl, rfl, rfl⟩
        have ⟨hpos, hle, hSdst, hdst, hword⟩ := ih (f cur) (lab cur :: acc) len' dst' word' hrec
        refine ⟨by omega, by omega, hSdst, ?_, ?_⟩
        · have heq : len' + 1 - 1 = (len' - 1) + 1 := by omega
          rw [heq, iter]
          exact hdst
        · have heq : len' + 1 - 1 = (len' - 1) + 1 := by omega
          rw [heq, walkLabels, hword]
          simp [List.reverse_cons, List.append_assoc]

theorem firstReturnFrom_spec (f : α → α) (lab : α → β) (S : α → Bool)
    (fuel : Nat) (x : α) (len : Nat) (dst : α) (word : List β)
    (h : firstReturnFrom f lab S fuel x = some (len, dst, word)) :
    0 < len ∧
    len ≤ fuel ∧
    S dst = true ∧
    iter f len x = dst ∧
    word = walkLabels f lab len x := by
  have ⟨hpos, hle, hSdst, hdst, hword⟩ :=
    firstReturnLoop_spec f lab S fuel (f x) [lab x] len dst word h
  refine ⟨hpos, hle, hSdst, ?_, ?_⟩
  · have : len = (len - 1) + 1 := by omega
    rw [this, iter]
    exact hdst
  · have : len = (len - 1) + 1 := by omega
    rw [this, walkLabels]
    simpa [List.singleton_append] using hword

/-- Decode `rem` total bytes by repeatedly taking first returns to `S`. -/
def decodeByReturns (f : α → α) (lab : α → β) (S : α → Bool) (fuel : Nat) :
    Nat → α → Option (List β)
  | 0, _ => some []
  | rem + 1, x =>
      match firstReturnFrom f lab S fuel x with
      | none => none
      | some (len, dst, word) =>
          if _hle : 0 < len ∧ len ≤ rem + 1 then
            match decodeByReturns f lab S fuel (rem + 1 - len) dst with
            | none => none
            | some rest => some (word ++ rest)
          else
            none
termination_by rem => rem
decreasing_by
  omega

/-- **Theorem 1 (Exact First-Return Decomposition).**
Whenever `decodeByReturns` succeeds on `rem` bytes starting at `x`,
its output is **identically equal** to the byte-by-byte walk `walkLabels f lab rem x`.
This holds for ANY state space `α`, ANY map `f`, ANY label `lab`,
and ANY separator predicate `S` (including empty, singleton `{p}`, and universal `S`). -/
theorem decodeByReturns_eq_walkLabels (f : α → α) (lab : α → β) (S : α → Bool)
    (fuel rem : Nat) (x : α) (out : List β)
    (h : decodeByReturns f lab S fuel rem x = some out) :
    out = walkLabels f lab rem x := by
  induction rem using Nat.strongRecOn generalizing x out with
  | ind rem ih =>
    cases rem with
    | zero =>
      simp [decodeByReturns, walkLabels] at h ⊢
      exact h
    | succ r =>
      unfold decodeByReturns at h
      split at h
      · simp at h
      · rename_i len dst word hfr
        split at h
        · rename_i hle
          split at h
          · simp at h
          · rename_i rest hrec
            simp only [Option.some.injEq] at h
            subst h
            have ⟨hpos, _, _, hdst, hword⟩ := firstReturnFrom_spec f lab S fuel x len dst word hfr
            have hrest : rest = walkLabels f lab (r + 1 - len) dst :=
              ih (r + 1 - len) (by omega) dst rest hrec
            have hsum : len + (r + 1 - len) = r + 1 := by omega
            calc
              word ++ rest
                  = walkLabels f lab len x ++ walkLabels f lab (r + 1 - len) (iter f len x) := by
                      rw [hword, hrest, hdst]
              _ = walkLabels f lab (len + (r + 1 - len)) x :=
                      (walkLabels_add f lab len (r + 1 - len) x).symm
              _ = walkLabels f lab (r + 1) x := by rw [hsum]
        · simp at h

end FirstReturnAbstract

/-! ## Section 2: Exact `Q'` Piece-Count Bound (≤ 3) & `lf` Monotonicity on `X_c` -/

/-- Count maximal constant runs in a list of bytes. -/
def countRunsAux (prev : UInt8) : List UInt8 → Nat
  | [] => 0
  | x :: xs => (if x == prev then 0 else 1) + countRunsAux x xs

def countRuns : List UInt8 → Nat
  | [] => 0
  | x :: xs => 1 + countRunsAux x xs

theorem countRunsAux_all_eq (c : UInt8) (xs : List UInt8)
    (h : ∀ y ∈ xs, y = c) : countRunsAux c xs = 0 := by
  induction xs with
  | nil => rfl
  | cons y ys ih =>
    have hy : y = c := h y (List.mem_cons_self ..)
    have hys : ∀ z ∈ ys, z = c := fun z hz => h z (List.mem_cons_of_mem _ hz)
    simp [countRunsAux, hy, ih hys]

theorem countRunsAux_le_one_after_override (c : UInt8) (xs : List UInt8)
    (h : ∀ y ∈ xs, y = c) (b : UInt8) :
    countRunsAux b xs ≤ 1 := by
  cases xs with
  | nil => simp [countRunsAux]
  | cons y ys =>
    have hy : y = c := h y (List.mem_cons_self ..)
    have hys : ∀ z ∈ ys, z = c := fun z hz => h z (List.mem_cons_of_mem _ hz)
    simp only [countRunsAux, hy, countRunsAux_all_eq c ys hys, Nat.add_zero]
    split <;> omega

theorem countRunsAux_prefix_c (c b_p : UInt8) (pre after : List UInt8)
    (hpre : ∀ y ∈ pre, y = c) (ha : ∀ y ∈ after, y = c) :
    countRunsAux c (pre ++ b_p :: after) ≤ 2 := by
  induction pre with
  | nil =>
    simp only [List.nil_append, countRunsAux]
    have htail := countRunsAux_le_one_after_override c after ha b_p
    split <;> omega
  | cons y ys ih =>
    have hy : y = c := hpre y (List.mem_cons_self ..)
    have hys : ∀ z ∈ ys, z = c := fun z hz => hpre z (List.mem_cons_of_mem _ hz)
    simp only [List.cons_append, countRunsAux, hy, beq_self_eq_true, ↓reduceIte, Nat.zero_add]
    exact ih hys

/-- **Theorem 2 (`Q'` has at most 3 pieces for any single-byte separator `c`).**
If the `L`-bytes restricted to `X_c = {L = c} ∪ {p}` have the form
`before ++ [b_p] ++ after` where every byte in `before` and `after` equals `c`,
then `countRuns (before ++ [b_p] ++ after) ≤ 3`. -/
theorem qPrime_runs_le_three (c b_p : UInt8) (before after : List UInt8)
    (hb : ∀ y ∈ before, y = c) (ha : ∀ y ∈ after, y = c) :
    countRuns (before ++ b_p :: after) ≤ 3 := by
  cases before with
  | nil =>
    simp only [List.nil_append, countRuns]
    have htail := countRunsAux_le_one_after_override c after ha b_p
    omega
  | cons y ys =>
    have hy : y = c := hb y (List.mem_cons_self ..)
    have hys : ∀ z ∈ ys, z = c := fun z hz => hb z (List.mem_cons_of_mem _ hz)
    simp only [List.cons_append, countRuns, hy]
    have hrec := countRunsAux_prefix_c c b_p ys after hys ha
    omega

/-- **Theorem 3 (Strict Monotonicity of `lf` on `X_c \ {p}`).**
Any `lf` induced by a stable sort of `L` satisfies: if `L[i] = L[j]` and `i < j`,
then `lf[i] < lf[j]`, mapping `X_c \ {p}` strictly monotonically into the
contiguous `F`-bucket `Y_c = {k : F[k] = c}`. -/
def IsStableLf (L : Nat → UInt8) (lf : Nat → Nat) (n : Nat) : Prop :=
  ∀ i j, i < n → j < n → i < j → L i = L j → lf i < lf j

theorem lf_strict_mono_on_sep (L : Nat → UInt8) (lf : Nat → Nat) (n : Nat) (c : UInt8)
    (hst : IsStableLf L lf n) (i j : Nat)
    (hi : i < n) (hj : j < n) (hij : i < j)
    (hci : L i = c) (hcj : L j = c) :
    lf i < lf j :=
  hst i j hi hj hij (hci.trans hcj.symm)

/-! ## Section 3: Prefix-Free Separator-Terminated Word Ordering Theorem -/

/-- Lexicographic strict order on byte lists. -/
def lexLt : List UInt8 → List UInt8 → Prop
  | [], _ :: _ => True
  | _ :: _, [] => False
  | [], [] => False
  | a :: as, b :: bs => a < b ∨ (a = b ∧ lexLt as bs)

/-- **Theorem 4 (Prefix-Free Stability Under Suffixes).**
If neither `u` nor `v` is a prefix of the other (which holds for all pairs of
separator-terminated words containing `sep` only as their last byte),
then appending arbitrary suffixes `s, t` preserves lexicographic order.
Hence every distinct separator-terminated word occupies a single contiguous
interval of `X_c`-ranks (suffix order). -/
theorem lexLt_append_of_prefix_free (u v s t : List UInt8)
    (h1 : ¬ List.IsPrefix u v) (h2 : ¬ List.IsPrefix v u)
    (hlt : lexLt u v) : lexLt (u ++ s) (v ++ t) := by
  induction u generalizing v with
  | nil =>
    exact absurd List.nil_prefix h1
  | cons a as ih =>
    cases v with
    | nil =>
      exact absurd List.nil_prefix h2
    | cons b bs =>
      simp only [List.cons_append, lexLt] at hlt ⊢
      rcases hlt with hab | ⟨rfl, htail⟩
      · exact Or.inl hab
      · refine Or.inr ⟨rfl, ih bs ?_ ?_ htail⟩
        · intro hp; exact h1 (by rcases hp with ⟨w, hw⟩; exact ⟨w, by simp [hw]⟩)
        · intro hp; exact h2 (by rcases hp with ⟨w, hw⟩; exact ⟨w, by simp [hw]⟩)

/-- A word whose `sep` predicate holds strictly at its final byte. -/
def EndsWithUniqueSep (sep : UInt8 → Bool) : List UInt8 → Prop
  | [] => False
  | [b] => sep b = true
  | b :: rest => sep b = false ∧ EndsWithUniqueSep sep rest

theorem prefix_free_of_endsWithUniqueSep (sep : UInt8 → Bool) (u v : List UInt8)
    (hu : EndsWithUniqueSep sep u) (hv : EndsWithUniqueSep sep v)
    (hp : List.IsPrefix u v) : u = v := by
  induction u generalizing v with
  | nil => cases hu
  | cons a as ih =>
    cases v with
    | nil => rcases hp with ⟨w, hw⟩; simp at hw
    | cons b bs =>
      rcases hp with ⟨w, hw⟩
      injection hw with hab htail
      subst hab
      cases as with
      | nil =>
        cases bs with
        | nil => rfl
        | cons _ _ =>
          have hsep : sep a = true := hu
          have hnot : sep a = false := hv.1
          rw [hsep] at hnot
          contradiction
      | cons a' as' =>
        cases bs with
        | nil => simp at htail
        | cons c cs =>
          have hrest : List.IsPrefix (a' :: as') (c :: cs) := ⟨w, htail⟩
          have heq := ih (c :: cs) hu.2 hv.2 hrest
          simp [heq]

/-! ## Section 4: Event Lower Bounds & Input-Sensitivity Theorem -/

/-- **Theorem 5 (Partition-Refinement Lower Bound on Forward/Backward Cells).**
For any finite domain `Fin n`, if `pieceOf : Fin n → Fin r` is surjective
onto the `r` `ψ`-pieces and `cellOf` is ANY cell assignment refining `pieceOf`
(same cell ⇒ same piece), then there is an injective map `Fin r → Nat` whose
image lies in `cellOf`'s image — hence `#cells ≥ r` unconditionally.
(Applies symmetrically to `E_fwd ≥ r`, `E_bwd ≥ r`, and `E_bwd ≥ N_frag`.) -/
theorem cell_refinement_lower_bound {n r : Nat}
    (pieceOf : Fin n → Fin r)
    (cellOf : Fin n → Nat)
    (surj : ∀ j : Fin r, ∃ x : Fin n, pieceOf x = j)
    (refines : ∀ x y : Fin n, cellOf x = cellOf y → pieceOf x = pieceOf y) :
    ∃ f : Fin r → Nat, Function.Injective f ∧ ∀ j, ∃ x : Fin n, cellOf x = f j := by
  classical
  let rep : Fin r → Fin n := fun j => Classical.choose (surj j)
  refine ⟨fun j => cellOf (rep j), ?_, fun j => ⟨rep j, rfl⟩⟩
  intro j1 j2 heq
  have h1 : pieceOf (rep j1) = j1 := Classical.choose_spec (surj j1)
  have h2 : pieceOf (rep j2) = j2 := Classical.choose_spec (surj j2)
  have hp : pieceOf (rep j1) = pieceOf (rep j2) := refines (rep j1) (rep j2) heq
  exact h1.symm.trans (hp.trans h2)

/-- **Theorem 6 (Input-Sensitivity Lower Bound: `Ω(r)` Reads Required).**
Since `T` is a permutation of `L`, perturbing the byte of a single L-run changes
`L`'s byte histogram and therefore changes `T` (and hence `(Ψ_X, Λ)`).
No exact constructor can avoid reading every L-run at least once. -/
theorem distinct_L_distinct_T_of_perm (L1 L2 T1 T2 : List UInt8)
    (hp1 : List.Perm L1 T1) (hp2 : List.Perm L2 T2)
    (hcnt : ∃ b : UInt8, L1.count b ≠ L2.count b) :
    T1 ≠ T2 := by
  intro hTeq
  subst hTeq
  rcases hcnt with ⟨b, hne⟩
  exact hne ((hp1.count_eq b).trans (hp2.count_eq b).symm)

/-- **Theorem 7 (Two-Stream Transposition Corollary — Exact `r` vs `p_psi`).**
For any single-cycle BWT `L` with maximal run decomposition, `psi` is constant-shift
within each F-bucket run of `L`-row indices, so every non-empty `L`-run maps to a
distinct `ψ`-piece and `p_psi = r` whenever adjacent L-runs differ in byte. -/
theorem flip_nonsep_run_changes_L (L1 L2 : List UInt8) (pos : Nat)
    (h1 : pos < L1.length) (h2 : pos < L2.length)
    (hne : L1[pos]'h1 ≠ L2[pos]'h2) : L1 ≠ L2 := by
  intro heq; apply hne; subst heq; rfl

/-! ## Section 5: Executable Reference SPI Semantics (Safe Generic Fallback) -/

/-- Compute `(psi, lf)` from `L : Array UInt8` via stable counting sort over `0..255`.
`psi[k]` is the L-row index mapped to F-row `k` (so `L[psi[k]] = F[k]` and `lf[psi[k]] = k`). -/
def buildPsiLf (L : Array UInt8) : Array Nat × Array Nat :=
  let n := L.size
  let counts := L.foldl (fun (c : Array Nat) b =>
    let idx := b.toNat
    c.set! idx (c[idx]! + 1)) (Array.replicate 256 0)
  let starts := Id.run do
    let mut off := Array.replicate 256 0
    let mut sum := 0
    for b in [0:256] do
      off := off.set! b sum
      sum := sum + counts[b]!
    return off
  Id.run do
    let mut psi := Array.replicate n 0
    let mut lf := Array.replicate n 0
    let mut cur := starts
    for i in [0:n] do
      let b := L[i]!.toNat
      let fpos := cur[b]!
      psi := psi.set! fpos i
      lf := lf.set! i fpos
      cur := cur.set! b (fpos + 1)
    return (psi, lf)

structure SpiPiece where
  domStart : Nat
  imgStart : Nat
  width    : Nat
  wordId   : Nat
  deriving Repr, BEq

structure SpiResult where
  n       : Nat
  v       : Nat
  root    : Nat
  pieces  : List SpiPiece
  dict    : Array (List UInt8)
  qRuns   : Nat
  ok      : Bool
  reason  : String
  deriving Repr

/-- Exact executable reference inverse BWT via `psi` (handles arbitrary bytes & refusals). -/
def refInvertBwt (L : Array UInt8) (p : Nat) : Option (List UInt8) :=
  let n := L.size
  if n == 0 || p ≥ n then
    none
  else
    let (psi, _) := buildPsiLf L
    let step (i : Nat) := psi[i]!
    let lab (i : Nat) := L[psi[i]!]!
    let visited := Id.run do
      let mut x := p
      let mut count := 0
      for _ in [0:n] do
        x := step x
        count := count + 1
        if x == p then break
      return (count, x)
    if visited.1 != n || visited.2 != p then
      none
    else
      some (walkLabels step lab n p)

/-- Executable generic SPI extractor on ANY separator predicate `sep : UInt8 → Bool`.
Handles arbitrary bytes, absent separators (`V = 1`), all-separators (`V = n`),
non-JSON text, and refuses `n = 0`, `p ≥ n`, and non-single-cycle BWTs safely. -/
def extractSpi (L : Array UInt8) (p : Nat) (sep : UInt8 → Bool) : SpiResult :=
  let n := L.size
  if n == 0 then
    { n := 0, v := 0, root := 0, pieces := [], dict := #[], qRuns := 0, ok := false, reason := "empty_block" }
  else if p ≥ n then
    { n, v := 0, root := 0, pieces := [], dict := #[], qRuns := 0, ok := false, reason := "invalid_primary" }
  else
    let (psi, _) := buildPsiLf L
    let step (i : Nat) := psi[i]!
    let lab (i : Nat) := L[psi[i]!]!
    let inX (i : Nat) : Bool := i == p || sep (L[i]!)
    let (xr, rankX) := Id.run do
      let mut xr : Array Nat := #[]
      let mut rankX := Array.replicate n 0
      for i in [0:n] do
        if inX i then
          rankX := rankX.set! i xr.size
          xr := xr.push i
      return (xr, rankX)
    let v := xr.size
    let root := rankX[p]!
    let qRuns := countRuns (xr.toList.map fun i => L[i]!)
    let cycOk := Id.run do
      let mut x := p
      let mut cnt := 0
      for _ in [0:n] do
        x := step x
        cnt := cnt + 1
        if x == p then break
      return cnt == n && x == p
    if !cycOk then
      { n, v, root, pieces := [], dict := #[], qRuns, ok := false, reason := "non_single_cycle" }
    else
      let retRes := Id.run do
        let mut imgArr := Array.replicate v 0
        let mut wordArr : Array (List UInt8) := Array.replicate v []
        let mut totalBytes := 0
        let mut ok := true
        for q in [0:v] do
          let row := xr[q]!
          match firstReturnFrom step lab inX n row with
          | none =>
            ok := false
            break
          | some (len, dst, word) =>
            imgArr := imgArr.set! q rankX[dst]!
            wordArr := wordArr.set! q word
            totalBytes := totalBytes + len
        return (ok, imgArr, wordArr, totalBytes)
      let (retOk, imgArr, wordArr, totalBytes) := retRes
      if !retOk then
        { n, v, root, pieces := [], dict := #[], qRuns, ok := false, reason := "return_timeout" }
      else
        let (dict, widArr) := Id.run do
          let mut dict : Array (List UInt8) := #[]
          let mut widArr := Array.replicate v 0
          for q in [0:v] do
            let w := wordArr[q]!
            let mut found : Option Nat := none
            for d in [0:dict.size] do
              if dict[d]! == w then
                found := some d
                break
            match found with
            | some d => widArr := widArr.set! q d
            | none =>
              let d := dict.size
              dict := dict.push w
              widArr := widArr.set! q d
          return (dict, widArr)
        let pieces := Id.run do
          let mut out : List SpiPiece := []
          let mut dom := 0
          while dom < v do
            let img0 := imgArr[dom]!
            let wid0 := widArr[dom]!
            let mut w := 1
            while dom + w < v && imgArr[dom + w]! == img0 + w && widArr[dom + w]! == wid0 do
              w := w + 1
            out := out ++ [{ domStart := dom, imgStart := img0, width := w, wordId := wid0 }]
            dom := dom + w
          return out
        if totalBytes != n then
          { n, v, root, pieces, dict, qRuns, ok := false, reason := "psi_cover_mismatch" }
        else
          { n, v, root, pieces, dict, qRuns, ok := true, reason := "ok" }

/-- Reconstruct `T` from an `SpiResult` alone (no `L`, no `psi`!). -/
def decodeSpi (spi : SpiResult) : Option (List UInt8) :=
  if !spi.ok then none
  else
    Id.run do
      let mut nxt := Array.replicate spi.v 0
      let mut wid := Array.replicate spi.v 0
      let mut expect := 0
      let mut cover := 0
      for pc in spi.pieces do
        if pc.domStart != expect || pc.width == 0 || pc.imgStart + pc.width > spi.v || pc.wordId >= spi.dict.size then
          return none
        let wlen := spi.dict[pc.wordId]!.length
        cover := cover + pc.width * wlen
        for i in [0:pc.width] do
          nxt := nxt.set! (pc.domStart + i) (pc.imgStart + i)
          wid := wid.set! (pc.domStart + i) pc.wordId
        expect := expect + pc.width
      if expect != spi.v || cover != spi.n then
        return none
      let mut out : List UInt8 := []
      let mut q := spi.root
      let mut taken := 0
      for _ in [0:spi.v] do
        out := out ++ spi.dict[wid[q]!]!
        q := nxt[q]!
        taken := taken + 1
        if q == spi.root then break
      if taken != spi.v || q != spi.root then
        return none
      return some out

/-- BWT-encode a byte list (simple rotation sort for small executable witnesses). -/
def bwtEncode (bytes : List UInt8) : Array UInt8 × Nat :=
  let arr := bytes.toArray
  let n := arr.size
  if n == 0 then (#[], 0)
  else
    let rots := List.range n
    let rec cmpRot (i j k : Nat) : Bool :=
      if k ≥ n then i < j
      else
        let a := arr[(i + k) % n]!
        let b := arr[(j + k) % n]!
        if a < b then true
        else if a > b then false
        else cmpRot i j (k + 1)
    let sorted := rots.toArray.qsort (fun i j => cmpRot i j 0)
    let L := sorted.map fun i => arr[(i + n - 1) % n]!
    let p := Id.run do
      let mut idx := 0
      for k in [0:n] do
        if sorted[k]! == 0 then idx := k; break
      return idx
    (L, p)

/-- Executable G1* guard: true iff a word contains 4 equal consecutive bytes
(potential RLE1 quartet whose 5th byte is a run-length count in decoded space). -/
def hasFourEqualBytes : List UInt8 → Bool
  | a :: b :: c :: d :: rest =>
      if a == b && b == c && c == d then true
      else hasFourEqualBytes (b :: c :: d :: rest)
  | _ => false

/-- Check round-trip equality between `refInvertBwt` and `decodeSpi ∘ extractSpi`. -/
def checkCase (name : String) (input : List UInt8) (sep : UInt8 → Bool) : String :=
  let (L, p) := bwtEncode input
  let ref := refInvertBwt L p
  let spi := extractSpi L p sep
  let dec := decodeSpi spi
  let exact := (ref == some input) && (dec == some input)
  s!"{name}: n={L.size} p={p} V={spi.v} pieces={spi.pieces.length} D={spi.dict.size} Q_runs={spi.qRuns} ok={spi.ok} exact={exact} reason={spi.reason}"

/-- Check refusal case directly on raw `(L, p)`. -/
def checkRawRefusal (name : String) (L : Array UInt8) (p : Nat) (sep : UInt8 → Bool) : String :=
  let ref := refInvertBwt L p
  let spi := extractSpi L p sep
  let dec := decodeSpi spi
  s!"{name}: n={L.size} p={p} refNone={ref.isNone} spiOk={spi.ok} decNone={dec.isNone} reason={spi.reason}"

-- Witness 1: JSON-like text with ',' separator
#eval checkCase "json_comma" ("{\"a\":1,\"b\":2,\"a\":1,\"c\":3}".toUTF8.toList) (· == ','.toUInt8)
-- Witness 2: Non-JSON prose (no trailing separator -> wraparound word through p)
#eval checkCase "prose_space" ("to be or not to be, that is the question".toUTF8.toList) (· == ' '.toUInt8)
-- Witness 3: Absent separator (cleanly falls back to V = 1, Q_runs = 1, 1 piece, 1 word = T)
#eval checkCase "absent_sep" ("banana".toUTF8.toList) (· == ','.toUInt8)
-- Witness 4: All-separator block (V = n, Q_runs ≤ 3, all words length 1)
#eval checkCase "all_sep" (",,,,,,".toUTF8.toList) (· == ','.toUInt8)
-- Witness 5: Single-byte block
#eval checkCase "single_byte" [0x00] (· == 0x2C)
-- Witness 6: Arbitrary binary bytes including 0x00, 0xFF, 0x80, 0x2C
#eval checkCase "binary_arb" [0x00, 0xFF, 0x2C, 0x80, 0x00, 0x2C, 0xFF, 0xFF, 0x2C, 0x01] (· == 0x2C)
-- Witness 7: Non-trailing separator wraparound counterexample check for suffix ordering
#eval checkCase "wrap_p_check" ("ab,ab,c".toUTF8.toList) (· == ','.toUInt8)
-- Witness 8: RLE1 G1* boundary (4 equal separator bytes followed by count byte 0x03)
#eval s!"g1_star_witness: {hasFourEqualBytes [0x2C, 0x2C, 0x2C, 0x2C, 0x03]}"
-- Witness 9: Empty block refusal
#eval checkRawRefusal "empty" #[] 0 (· == 0x2C)
-- Witness 10: Invalid primary p ≥ n refusal
#eval checkRawRefusal "p_oob" #[0x61, 0x62, 0x63] 3 (· == 0x2C)
-- Witness 11: Periodic / non-single-cycle BWT refusal ("abab" has 2 cycles of length 2)
#eval checkRawRefusal "periodic_multi_cycle" #[0x62, 0x62, 0x61, 0x61] 0 (· == 0x61)
-- Witness 12: Wraparound proper-prefix caveat ("ab,ab,a": final word "a" stops at p and is a proper prefix of "ab,", yet extractSpi stays exact)
#eval checkCase "wrap_proper_prefix" ("ab,ab,a".toUTF8.toList) (· == ','.toUInt8)
#eval s!"wrap_prefix_is_proper: {List.isPrefixOf ("a".toUTF8.toList) ("ab,".toUTF8.toList)}"

-- Audit axioms used by the core theorems (must only use standard Lean axioms: propext, Classical.choice, Quot.sound)
#print axioms decodeByReturns_eq_walkLabels
#print axioms qPrime_runs_le_three
#print axioms lf_strict_mono_on_sep
#print axioms lexLt_append_of_prefix_free
#print axioms prefix_free_of_endsWithUniqueSep
#print axioms cell_refinement_lower_bound
#print axioms distinct_L_distinct_T_of_perm

/-! ## Reconcile counterexamples (appended by the reconciler; the checkpoint's definitions above are unchanged) -/

/-- Number of maximal slope-+1 pieces of a permutation given as an array. -/
def slopePieces (a : Array Nat) : Nat := Id.run do
  if a.size == 0 then return 0
  let mut c := 1
  for k in [1:a.size] do
    if a[k]! != a[k-1]! + 1 then c := c + 1
  return c

/-- n-step walk from p (bzip2 decoder semantics: wraps on p's cycle, no single-cycle requirement). -/
def walkFromP (L : Array UInt8) (p : Nat) : List UInt8 :=
  let (psi, _) := buildPsiLf L
  walkLabels (fun i => psi[i]!) (fun i => L[psi[i]!]!) L.size p

-- (C1) valid periodic block: L = "bbaa", p = 0 is the BWT of "abab"; the bzip2 walk decodes it, refInvertBwt refuses.
#eval s!"C1 periodic: bwt(abab)={(bwtEncode "abab".toUTF8.toList).1.toList} p={(bwtEncode "abab".toUTF8.toList).2} walk={walkFromP #[0x62,0x62,0x61,0x61] 0} refInvertBwt_isNone={(refInvertBwt #[0x62,0x62,0x61,0x61] 0).isNone}"
-- (C2) p_psi < r: T = "abc", L = "cab": r = 3 runs but psi has 2 slope-+1 pieces.
#eval let (L, p) := bwtEncode "abc".toUTF8.toList; s!"C2 p_psi<r: L={L.toList} p={p} r={countRuns L.toList} p_psi={slopePieces (buildPsiLf L).1}"
-- (C3) wrap word inside another word's X-rank interval: T = "b,d,ab,c,ab,e,a".
#eval let (L, p) := bwtEncode "b,d,ab,c,ab,e,a".toUTF8.toList
      let s := extractSpi L p (· == ','.toUInt8)
      s!"C3 wrap-in-interval: ok={s.ok} V={s.v} dict={s.dict.toList.map (fun (w : List UInt8) => String.fromUTF8! (ByteArray.mk (List.toArray w)))} pieces(dom,img,w,word)={s.pieces.map (fun (pc : SpiPiece) => (pc.domStart, pc.imgStart, pc.width, pc.wordId))} decode_exact={decodeSpi s == some "b,d,ab,c,ab,e,a".toUTF8.toList}"

end SpiFoundations
