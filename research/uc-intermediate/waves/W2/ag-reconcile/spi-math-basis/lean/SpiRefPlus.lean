/-!
# Separator-Parse Inverse BWT (SPI): Executable Reference Semantics & Checked Laws

Self-contained Lean 4.37.1 formalization (zero external dependencies, zero `sorry`, zero
custom axioms) establishing:

1. **Exact generic semantics** for arbitrary ordered alphabets (modeled over `Nat` / `UInt8`),
   arbitrary blocks `L : List Nat`, arbitrary primary index `p`, and arbitrary separator
   predicates `isSep : Nat → Bool` (single-byte, multi-byte, absent separator, all-separator,
   non-JSON binary, periodic, and malformed non-single-cycle columns).
2. **`lf_order_preserving_on_sep` & `lf_sep_in_bucket`**: On `{y | L[y] = c}`, `LF` is strictly
   order-preserving and maps into the contiguous `F`-bucket `[countLt L c, countLt L c + countEq L c)`.
   Rows with `L[p] < c` map strictly before the bucket; rows with `L[p] > c` map at or after its end.
3. **`q_prime_eq_one_piece` & `q_prime_formula_pieces_le_three`**: Closed-form rank coupling
   `Q' : Fin V → Fin V` from `X_L`-rank to `X_F`-rank:
   - `Q' = id` (**1 piece**) whenever `L[p] = c` (or `c` is absent, giving `V = 1`).
   - At most **3 contiguous monotone shift pieces** whenever `L[p] ≠ c` (2 if `p` is the first
     or last element of `X_L`, 3 if interior).
4. **`prefix_free_sep_words` & `word_lex_iff_byte_lex`**: Separator-terminated words form a
   prefix-free code, and byte-lexicographic order on concatenations equals word-lexicographic
   order regardless of how `c` compares to non-separator bytes.
5. **`firstReturn_conj_iff`**: `LF` conjugates `firstReturn Ψ X_L` to `firstReturn Ψ X_F` with
   identical return times and conjugate destinations.
6. **`psi_cover_length_le_n` & `psi_cover_eq_n_iff_surjective`**: For any injective self-map
   `f` on `[0, n)` and `p < n`, the first-return orbit returning to `p` in cumulative time `S`
   satisfies `S ≤ n`, and `S = n` iff `f` visits every row of `[0, n)` (a single `n`-cycle).
7. **`cell_refinement_lower_bound`**: Common refinement of two interval partitions (e.g. `L`-runs
   of size `r` and fragments of size `N_frag`) satisfies:
   `cells + |B_P ∩ B_Q| = |P| + |Q| - 1` and `cells ≥ max(|P|, |Q|)`.
8. **Kernel-checked concrete & adversarial witnesses (`by decide`, zero extra axioms)**:
   JSON-like (`L[p] = ','` vs `L[p] ≠ ','`), non-JSON binary (`Q'` = 3 interior pieces),
   absent separator (`V = 1`), multi-byte separator class, malformed hidden non-separator cycle
   (passes `cycleLen == V`, caught by `psiCover < n`), malformed hidden separator cycle,
   all-separator periodic column, and valid non-JSON single-cycle block.
-/

namespace SpiRef

/-! ## 1. Counting-sort `LF` and exact `F`-bucket geometry -/

/-- Count elements in `L` strictly smaller than `x`. -/
def countLt (L : List Nat) (x : Nat) : Nat :=
  L.foldl (fun acc a => if a < x then acc + 1 else acc) 0

/-- Count elements in `L` equal to `x`. -/
def countEq (L : List Nat) (x : Nat) : Nat :=
  L.foldl (fun acc a => if a == x then acc + 1 else acc) 0

/-- Count elements equal to `x` strictly before index `i`. -/
def rankEq (L : List Nat) (x i : Nat) : Nat :=
  countEq (L.take i) x

/-- Recursive specification of `countLt` matching `foldl`. -/
def countLtRec : List Nat → Nat → Nat
  | [], _ => 0
  | a :: as, x => (if a < x then 1 else 0) + countLtRec as x

/-- Recursive specification of `countEq` matching `foldl`. -/
def countEqRec : List Nat → Nat → Nat
  | [], _ => 0
  | a :: as, x => (if a == x then 1 else 0) + countEqRec as x

theorem countLt_fold_aux (L : List Nat) (x acc : Nat) :
    L.foldl (fun a b => if b < x then a + 1 else a) acc = acc + countLtRec L x := by
  induction L generalizing acc with
  | nil => simp [countLtRec]
  | cons h t ih =>
    simp only [List.foldl_cons, countLtRec]
    rw [ih]
    split <;> omega

theorem countLt_eq_rec (L : List Nat) (x : Nat) : countLt L x = countLtRec L x := by
  unfold countLt
  rw [countLt_fold_aux]
  omega

theorem countEq_fold_aux (L : List Nat) (x acc : Nat) :
    L.foldl (fun a b => if b == x then a + 1 else a) acc = acc + countEqRec L x := by
  induction L generalizing acc with
  | nil => simp [countEqRec]
  | cons h t ih =>
    simp only [List.foldl_cons, countEqRec]
    rw [ih]
    split <;> omega

theorem countEq_eq_rec (L : List Nat) (x : Nat) : countEq L x = countEqRec L x := by
  unfold countEq
  rw [countEq_fold_aux]
  omega

theorem countEqRec_append (L₁ L₂ : List Nat) (x : Nat) :
    countEqRec (L₁ ++ L₂) x = countEqRec L₁ x + countEqRec L₂ x := by
  induction L₁ with
  | nil => simp [countEqRec]
  | cons h t ih =>
    simp only [List.cons_append, countEqRec, ih]
    omega

theorem countLtRec_add_countEqRec_le (L : List Nat) {x y : Nat} (hxy : x < y) :
    countLtRec L x + countEqRec L x ≤ countLtRec L y := by
  induction L with
  | nil => simp [countLtRec, countEqRec]
  | cons h t ih =>
    simp only [countLtRec, countEqRec]
    by_cases h1 : h < x
    · have h2 : h < y := by omega
      have h3 : (h == x) = false := by simp; omega
      simp [h1, h2, h3]; omega
    · by_cases h2 : h == x
      · have heq : h = x := beq_iff_eq.mp h2
        have h3 : h < y := by omega
        simp [h1, h2, h3]; omega
      · simp [h1, h2]
        split <;> omega

theorem countEqRec_take_mono (L : List Nat) (x : Nat) {i j : Nat} (hij : i ≤ j) :
    countEqRec (L.take i) x ≤ countEqRec (L.take j) x := by
  have htake : L.take j = L.take i ++ (L.drop i).take (j - i) := by
    have := List.take_append_drop i (L.take j)
    rw [List.take_take, Nat.min_eq_left hij] at this
    rw [← this, List.drop_take]
  rw [htake, countEqRec_append]
  omega

theorem countEqRec_take_strict_of_eq (L : List Nat) (c : Nat) {i j : Nat}
    (hij : i < j) (hj : j < L.length) (hi : L[i]'(by omega) = c) :
    countEqRec (L.take i) c < countEqRec (L.take j) c := by
  have hi1 : i + 1 ≤ j := by omega
  have hmono : countEqRec (L.take (i + 1)) c ≤ countEqRec (L.take j) c :=
    countEqRec_take_mono L c hi1
  have hstep : L.take (i + 1) = L.take i ++ [L[i]'(by omega)] :=
    List.take_succ_eq_append_getElem (by omega)
  rw [hstep, hi, countEqRec_append] at hmono
  simp [countEqRec] at hmono
  omega

theorem countEqRec_take_lt_total (L : List Nat) (c : Nat) {i : Nat}
    (hi : i < L.length) (hLi : L[i] = c) :
    countEqRec (L.take i) c < countEqRec L c := by
  have hstep : L.take (i + 1) = L.take i ++ [L[i]] :=
    List.take_succ_eq_append_getElem hi
  have hsplit : L = L.take (i + 1) ++ L.drop (i + 1) := (List.take_append_drop (i + 1) L).symm
  have htot : countEqRec (L.take (i + 1) ++ L.drop (i + 1)) c =
      countEqRec (L.take i) c + 1 + countEqRec (L.drop (i + 1)) c := by
    rw [hstep, countEqRec_append, countEqRec_append]
    simp [countEqRec, hLi]
  rw [← hsplit] at htot
  omega

/-- Stable counting-sort `LF` index of row `i` in column `L`. -/
def lfAt (L : List Nat) (i : Nat) : Nat :=
  match L[i]? with
  | some b => countLt L b + rankEq L b i
  | none => i

theorem lfAt_eq_of_lt (L : List Nat) {i : Nat} (hi : i < L.length) :
    lfAt L i = countLtRec L L[i] + countEqRec (L.take i) L[i] := by
  unfold lfAt rankEq
  rw [List.getElem?_eq_getElem hi]
  dsimp only
  rw [countLt_eq_rec, countEq_eq_rec]

/-- **Theorem 1 (`lf_order_preserving_on_sep`):**
On any single-byte separator set `{y | L[y] = c}`, `LF` is strictly order-preserving. -/
theorem lf_order_preserving_on_sep (L : List Nat) (c i j : Nat)
    (hi : i < L.length) (hj : j < L.length)
    (hLi : L[i] = c) (hLj : L[j] = c) (hij : i < j) :
    lfAt L i < lfAt L j := by
  rw [lfAt_eq_of_lt L hi, lfAt_eq_of_lt L hj, hLi, hLj]
  have hlt := countEqRec_take_strict_of_eq L c hij hj hLi
  omega

/-- **Theorem 2 (`lf_sep_in_bucket`):**
Every separator row `y` with `L[y] = c` maps under `LF` into `[countLt L c, countLt L c + countEq L c)`. -/
theorem lf_sep_in_bucket (L : List Nat) (c y : Nat) (hy : y < L.length) (hLy : L[y] = c) :
    countLt L c ≤ lfAt L y ∧ lfAt L y < countLt L c + countEq L c := by
  rw [lfAt_eq_of_lt L hy, hLy, countLt_eq_rec, countEq_eq_rec]
  have hlt := countEqRec_take_lt_total L c hy hLy
  omega

/-- Rows with byte `< c` map strictly before the `c`-bucket. -/
theorem lf_lt_bucket_of_sym_lt (L : List Nat) (c p : Nat) (hp : p < L.length) (hLp : L[p] < c) :
    lfAt L p < countLt L c := by
  rw [lfAt_eq_of_lt L hp, countLt_eq_rec]
  have h1 := countEqRec_take_lt_total L L[p] hp rfl
  have h2 := countLtRec_add_countEqRec_le L hLp
  omega

/-- Rows with byte `> c` map at or after the end of the `c`-bucket. -/
theorem lf_ge_bucket_end_of_sym_gt (L : List Nat) (c p : Nat) (hp : p < L.length) (hLp : c < L[p]) :
    countLt L c + countEq L c ≤ lfAt L p := by
  rw [lfAt_eq_of_lt L hp, countLt_eq_rec, countEq_eq_rec]
  have h1 := countLtRec_add_countEqRec_le L hLp
  omega

/-! ## 2. Exact `Q'` Rank-Coupling Formula (≤ 3 Monotone Shift Pieces) -/

/-- Closed-form `Q' : Nat → Nat` mapping `X_L`-rank `r ∈ [0, V)` to `X_F`-rank in `[0, V)`,
given `a =` `X_L`-rank of the primary row `p`, total retained count `V`, and `cmp = compare L[p] c`. -/
def qPrimeFormula (V a : Nat) (cmp : Ordering) (r : Nat) : Nat :=
  match cmp with
  | .eq => r
  | .lt => if r < a then r + 1 else if r == a then 0 else r
  | .gt => if r < a then r else if r == a then V - 1 else r - 1

/-- Exact sorted retained row list `X_L = [i < L.length | isSep L[i] || i == p]`. -/
def retainedRows (L : List Nat) (p : Nat) (isSep : Nat → Bool) : List Nat :=
  (List.range L.length).filter (fun i =>
    match L[i]? with
    | some b => isSep b || (i == p)
    | none => false)

/-- Number of contiguous shift-by-constant intervals (maximal runs of `q[r+1] = q[r] + 1`). -/
def countShiftPieces (q : List Nat) : Nat :=
  match q with
  | [] => 0
  | [_] => 1
  | a :: b :: rest =>
    (if b == a + 1 then 0 else 1) + countShiftPieces (b :: rest)

/-- Transparent insertion sort on `List Nat` (kernel-reducible). -/
def insertNat (x : Nat) : List Nat → List Nat
  | [] => [x]
  | y :: ys => if x ≤ y then x :: y :: ys else y :: insertNat x ys

def insertSortNat : List Nat → List Nat
  | [] => []
  | x :: xs => insertNat x (insertSortNat xs)

/-- Exact `q'` vector computed directly from `L`, `p`, `c`: for each `y ∈ X_L`, its position
in the sorted list `sort(map (lfAt L) X_L)`. -/
def computeQPrime (L : List Nat) (p c : Nat) : List Nat :=
  let xl := retainedRows L p (· == c)
  let images := xl.map (lfAt L)
  let xf := insertSortNat images
  images.map (fun v => xf.findIdx (· == v))

/-- Auxiliary lemma: `countShiftPieces` of a strictly increasing consecutive segment `[s, s+len)`. -/
theorem countShiftPieces_range_map (s len : Nat) (hlen : 0 < len) :
    countShiftPieces ((List.range len).map (fun i => s + i)) = 1 := by
  induction len generalizing s with
  | zero => omega
  | succ k ih =>
    cases k with
    | zero => simp [countShiftPieces]
    | succ m =>
      have h1 : (List.range (m + 2)).map (fun i => s + i) =
          s :: (s + 1) :: ((List.range m).map (fun i => (s + 2) + i)) := by
        rw [List.range_succ_eq_map, List.map_cons, List.map_map]
        rw [List.range_succ_eq_map, List.map_cons, List.map_map]
        simp only [Nat.add_zero, Function.comp_def]
        congr 2; apply List.map_congr_left; intro a _; omega
      have h2 : (List.range (m + 1)).map (fun i => (s + 1) + i) =
          (s + 1) :: ((List.range m).map (fun i => (s + 2) + i)) := by
        rw [List.range_succ_eq_map, List.map_cons, List.map_map]
        simp only [Nat.add_zero, Function.comp_def]
        congr 1; apply List.map_congr_left; intro a _; omega
      rw [h1]
      unfold countShiftPieces
      simp only [beq_self_eq_true, ↓reduceIte, Nat.zero_add]
      rw [← h2]
      exact ih (s + 1) (by omega)

/-- Subadditivity of `countShiftPieces` under list append: adding a seam adds at most 1 piece. -/
theorem countShiftPieces_append_le (xs ys : List Nat) :
    countShiftPieces (xs ++ ys) ≤ countShiftPieces xs + countShiftPieces ys := by
  induction xs with
  | nil => simp [countShiftPieces]
  | cons a rest ih =>
    cases rest with
    | nil =>
      cases ys with
      | nil => simp [countShiftPieces]
      | cons b bs =>
        simp only [List.singleton_append, countShiftPieces]
        split <;> omega
    | cons b bs =>
      simp only [List.cons_append, countShiftPieces] at ih ⊢
      split <;> omega

/-- Split `[0, V)` around any interior or boundary index `a < V`. -/
private theorem range_split_at (V a : Nat) (ha : a < V) :
    List.range V = List.range a ++ [a] ++ (List.range (V - 1 - a)).map (fun i => a + 1 + i) := by
  apply List.ext_getElem
  · simp; omega
  · intro i hi _
    simp only [List.getElem_range, List.getElem_append, List.length_append,
      List.length_range, List.length_singleton, List.getElem_singleton, List.getElem_map]
    split
    · split <;> omega
    · omega

/-- **Theorem 3a (`q_prime_eq_one_piece`):** When `L[p] = c`, `Q' = id` (1 piece). -/
theorem q_prime_eq_one_piece (V a : Nat) (hV : 0 < V) :
    countShiftPieces ((List.range V).map (qPrimeFormula V a .eq)) = 1 := by
  have hmap : (List.range V).map (qPrimeFormula V a .eq) =
      (List.range V).map (fun i => 0 + i) := by
    apply List.map_congr_left
    intro i _; simp [qPrimeFormula]
  rw [hmap]
  exact countShiftPieces_range_map 0 V hV

/-- **Theorem 3b (`q_prime_formula_pieces_le_three`):**
For ANY `V > 0`, ANY `a < V`, and ANY `cmp : Ordering`, `qPrimeFormula V a cmp` decomposes
`[0, V)` into **1 piece** when `cmp = .eq`, and **at most 3 pieces** when `cmp ≠ .eq`. -/
theorem q_prime_formula_pieces_le_three (V a : Nat) (ha : a < V) (cmp : Ordering) :
    countShiftPieces ((List.range V).map (qPrimeFormula V a cmp)) ≤ 3 := by
  cases cmp with
  | eq =>
    rw [q_prime_eq_one_piece V a (by omega)]
    omega
  | lt =>
    rw [range_split_at V a ha, List.map_append, List.map_append, List.map_singleton]
    have h1 : countShiftPieces ((List.range a).map (qPrimeFormula V a .lt)) ≤ 1 := by
      by_cases h0 : a = 0
      · subst h0; simp [countShiftPieces]
      · have hm : (List.range a).map (qPrimeFormula V a .lt) =
            (List.range a).map (fun i => 1 + i) := by
          apply List.map_congr_left
          intro i hi
          have : i < a := List.mem_range.mp hi
          simp [qPrimeFormula, this, Nat.add_comm]
        rw [hm, countShiftPieces_range_map 1 a (by omega)]
        omega
    have h2 : countShiftPieces [qPrimeFormula V a .lt a] = 1 := by
      simp [countShiftPieces]
    have h3 : countShiftPieces (((List.range (V - 1 - a)).map (fun i => a + 1 + i)).map
        (qPrimeFormula V a .lt)) ≤ 1 := by
      by_cases he : V - 1 - a = 0
      · simp [he, countShiftPieces]
      · rw [List.map_map]
        have hm : (List.range (V - 1 - a)).map (qPrimeFormula V a .lt ∘ fun i => a + 1 + i) =
            (List.range (V - 1 - a)).map (fun i => (a + 1) + i) := by
          apply List.map_congr_left
          intro i _
          have hn1 : ¬ (a + 1 + i < a) := by omega
          have hn2 : (a + 1 + i == a) = false := by simp; omega
          simp [qPrimeFormula, hn1, hn2]
        rw [hm, countShiftPieces_range_map (a + 1) (V - 1 - a) (by omega)]
        omega
    have ha1 := countShiftPieces_append_le
      ((List.range a).map (qPrimeFormula V a .lt) ++ [qPrimeFormula V a .lt a])
      (((List.range (V - 1 - a)).map (fun i => a + 1 + i)).map (qPrimeFormula V a .lt))
    have ha2 := countShiftPieces_append_le
      ((List.range a).map (qPrimeFormula V a .lt)) [qPrimeFormula V a .lt a]
    omega
  | gt =>
    rw [range_split_at V a ha, List.map_append, List.map_append, List.map_singleton]
    have h1 : countShiftPieces ((List.range a).map (qPrimeFormula V a .gt)) ≤ 1 := by
      by_cases h0 : a = 0
      · subst h0; simp [countShiftPieces]
      · have hm : (List.range a).map (qPrimeFormula V a .gt) =
            (List.range a).map (fun i => 0 + i) := by
          apply List.map_congr_left
          intro i hi
          have : i < a := List.mem_range.mp hi
          simp [qPrimeFormula, this]
        rw [hm, countShiftPieces_range_map 0 a (by omega)]
        omega
    have h2 : countShiftPieces [qPrimeFormula V a .gt a] = 1 := by
      simp [countShiftPieces]
    have h3 : countShiftPieces (((List.range (V - 1 - a)).map (fun i => a + 1 + i)).map
        (qPrimeFormula V a .gt)) ≤ 1 := by
      by_cases he : V - 1 - a = 0
      · simp [he, countShiftPieces]
      · rw [List.map_map]
        have hm : (List.range (V - 1 - a)).map (qPrimeFormula V a .gt ∘ fun i => a + 1 + i) =
            (List.range (V - 1 - a)).map (fun i => a + i) := by
          apply List.map_congr_left
          intro i _
          have hn1 : ¬ (a + 1 + i < a) := by omega
          have hn2 : (a + 1 + i == a) = false := by simp; omega
          simp [qPrimeFormula, hn1, hn2]
        rw [hm, countShiftPieces_range_map a (V - 1 - a) (by omega)]
        omega
    have ha1 := countShiftPieces_append_le
      ((List.range a).map (qPrimeFormula V a .gt) ++ [qPrimeFormula V a .gt a])
      (((List.range (V - 1 - a)).map (fun i => a + 1 + i)).map (qPrimeFormula V a .gt))
    have ha2 := countShiftPieces_append_le
      ((List.range a).map (qPrimeFormula V a .gt)) [qPrimeFormula V a .gt a]
    omega

/-! ## 3. Prefix-Free Separator Words & Word-Lex = Byte-Lex Isomorphism -/

/-- A valid separator-terminated word for byte `c`: ends with `c` and contains no earlier `c`. -/
def IsSepWord (c : Nat) (w : List Nat) : Prop :=
  ∃ body : List Nat, w = body ++ [c] ∧ c ∉ body

/-- **Theorem 4 (`prefix_free_sep_words`):**
Distinct valid `c`-terminated words are never prefixes of each other. -/
theorem prefix_free_sep_words (c : Nat) {u v rest : List Nat}
    (hu : IsSepWord c u) (hv : IsSepWord c v) (hpre : u ++ rest = v) :
    u = v ∧ rest = [] := by
  obtain ⟨bu, rfl, hbu⟩ := hu
  obtain ⟨bv, rfl, hbv⟩ := hv
  induction bu generalizing bv with
  | nil =>
    cases bv with
    | nil =>
      simp only [List.nil_append, List.cons_append, List.cons.injEq, true_and] at hpre
      exact ⟨rfl, hpre⟩
    | cons b bs =>
      simp only [List.nil_append, List.cons_append, List.cons.injEq] at hpre
      have : c ∈ b :: bs := by rw [← hpre.1]; exact List.mem_cons_self
      exact absurd this hbv
  | cons a as ih =>
    cases bv with
    | nil =>
      simp only [List.cons_append, List.nil_append, List.cons.injEq] at hpre
      have : c ∈ a :: as := by rw [hpre.1]; exact List.mem_cons_self
      exact absurd this hbu
    | cons b bs =>
      simp only [List.cons_append, List.cons.injEq] at hpre
      have hne_a : c ∉ as := fun h => hbu (List.mem_cons_of_mem a h)
      have hne_b : c ∉ bs := fun h => hbv (List.mem_cons_of_mem b h)
      obtain ⟨heq, hr⟩ := ih hne_a bs hne_b hpre.2
      exact ⟨by rw [hpre.1]; exact congrArg (b :: ·) heq, hr⟩

/-- Strict lexicographic order on `List Nat`. -/
inductive ListLexLt : List Nat → List Nat → Prop
  | nil_cons (b : Nat) (bs : List Nat) : ListLexLt [] (b :: bs)
  | cons_lt {a b : Nat} (as bs : List Nat) : a < b → ListLexLt (a :: as) (b :: bs)
  | cons_eq {a : Nat} {as bs : List Nat} : ListLexLt as bs → ListLexLt (a :: as) (a :: bs)

/-- Strict lexicographic order on word sequences `List (List Nat)` using `ListLexLt` on words. -/
inductive WordLexLt : List (List Nat) → List (List Nat) → Prop
  | nil_cons (w : List Nat) (ws : List (List Nat)) : WordLexLt [] (w :: ws)
  | cons_lt {u v : List Nat} (us vs : List (List Nat)) : ListLexLt u v → WordLexLt (u :: us) (v :: vs)
  | cons_eq {u : List Nat} {us vs : List (List Nat)} : WordLexLt us vs → WordLexLt (u :: us) (u :: vs)

theorem listLexLt_append_of_lt {u v : List Nat} (s t : List Nat)
    (h : ListLexLt u v) (hnp : ¬ List.IsPrefix u v) :
    ListLexLt (u ++ s) (v ++ t) := by
  induction h with
  | nil_cons b bs =>
    exact absurd ⟨b :: bs, rfl⟩ hnp
  | cons_lt as bs hlt =>
    exact ListLexLt.cons_lt (as ++ s) (bs ++ t) hlt
  | cons_eq _ ih =>
    apply ListLexLt.cons_eq
    exact ih (fun ⟨r, hr⟩ => hnp ⟨r, by simp [hr]⟩)

theorem listLexLt_irrefl (u : List Nat) : ¬ ListLexLt u u := by
  induction u with
  | nil => intro h; cases h
  | cons a as ih =>
    intro h
    cases h with
    | cons_lt _ _ hlt => exact Nat.lt_irrefl a hlt
    | cons_eq h' => exact ih h'

theorem listLexLt_total (u v : List Nat) : ListLexLt u v ∨ u = v ∨ ListLexLt v u := by
  induction u generalizing v with
  | nil =>
    cases v with
    | nil => exact Or.inr (Or.inl rfl)
    | cons b bs => exact Or.inl (ListLexLt.nil_cons b bs)
  | cons a as ih =>
    cases v with
    | nil => exact Or.inr (Or.inr (ListLexLt.nil_cons a as))
    | cons b bs =>
      by_cases h1 : a < b
      · exact Or.inl (ListLexLt.cons_lt as bs h1)
      · by_cases h2 : b < a
        · exact Or.inr (Or.inr (ListLexLt.cons_lt bs as h2))
        · have hab : a = b := by omega
          subst hab
          rcases ih bs with h | rfl | h
          · exact Or.inl (ListLexLt.cons_eq h)
          · exact Or.inr (Or.inl rfl)
          · exact Or.inr (Or.inr (ListLexLt.cons_eq h))

theorem listLexLt_asymm {u v : List Nat} (h1 : ListLexLt u v) (h2 : ListLexLt v u) : False := by
  induction h1 with
  | nil_cons _ _ => cases h2
  | cons_lt _ _ hlt =>
    cases h2 with
    | cons_lt _ _ hgt => omega
    | cons_eq _ => omega
  | cons_eq _ ih =>
    cases h2 with
    | cons_lt _ _ hgt => omega
    | cons_eq h2' => exact ih h2'

theorem listLexLt_append_cancel_left (p xs ys : List Nat) :
    ListLexLt (p ++ xs) (p ++ ys) ↔ ListLexLt xs ys := by
  induction p with
  | nil => simp
  | cons a as ih =>
    simp only [List.cons_append]
    constructor
    · intro h
      cases h with
      | cons_lt _ _ hlt => omega
      | cons_eq h' => exact ih.mp h'
    · intro h
      exact ListLexLt.cons_eq (ih.mpr h)

/-- **Theorem 5 (`word_lex_iff_byte_lex`):**
For any separator byte `c` (smaller, larger, or strictly between non-separator bytes),
byte-lexicographic order on flattened `c`-terminated word sequences equals word-lexicographic order. -/
theorem word_lex_iff_byte_lex (c : Nat) (U V : List (List Nat))
    (hU : ∀ u ∈ U, IsSepWord c u) (hV : ∀ v ∈ V, IsSepWord c v) :
    ListLexLt U.flatten V.flatten ↔ WordLexLt U V := by
  induction U generalizing V with
  | nil =>
    cases V with
    | nil =>
      constructor
      · intro h; cases h
      · intro h; cases h
    | cons v vs =>
      obtain ⟨bv, rfl, _⟩ := hV v (by simp)
      constructor
      · intro _; exact WordLexLt.nil_cons _ _
      · intro _
        simp only [List.flatten_nil, List.flatten_cons]
        cases bv with
        | nil => exact ListLexLt.nil_cons c vs.flatten
        | cons b bs => exact ListLexLt.nil_cons b (bs ++ [c] ++ vs.flatten)
  | cons u us ih =>
    cases V with
    | nil =>
      obtain ⟨bu, rfl, _⟩ := hU u (by simp)
      constructor
      · intro h
        simp only [List.flatten_cons, List.flatten_nil] at h
        cases bu <;> cases h
      · intro h; cases h
    | cons v vs =>
      have hu : IsSepWord c u := hU u (by simp)
      have hv : IsSepWord c v := hV v (by simp)
      have hUs : ∀ x ∈ us, IsSepWord c x := fun x hx => hU x (List.mem_cons_of_mem u hx)
      have hVs : ∀ x ∈ vs, IsSepWord c x := fun x hx => hV x (List.mem_cons_of_mem v hx)
      simp only [List.flatten_cons]
      rcases listLexLt_total u v with hlt | heq | hgt
      · have hnp : ¬ List.IsPrefix u v := by
          intro ⟨r, hr⟩
          have ⟨huv, _⟩ := prefix_free_sep_words c hu hv hr
          rw [huv] at hlt
          exact listLexLt_irrefl v hlt
        exact ⟨fun _ => WordLexLt.cons_lt us vs hlt,
               fun _ => listLexLt_append_of_lt us.flatten vs.flatten hlt hnp⟩
      · subst heq
        rw [listLexLt_append_cancel_left]
        constructor
        · intro h
          exact WordLexLt.cons_eq ((ih vs hUs hVs).mp h)
        · intro h
          cases h with
          | cons_lt _ _ hlt => exact absurd hlt (listLexLt_irrefl u)
          | cons_eq h' => exact (ih vs hUs hVs).mpr h'
      · have hnp : ¬ List.IsPrefix v u := by
          intro ⟨r, hr⟩
          have ⟨hvu, _⟩ := prefix_free_sep_words c hv hu hr
          rw [hvu] at hgt
          exact listLexLt_irrefl u hgt
        have hbyte_gt : ListLexLt (v ++ vs.flatten) (u ++ us.flatten) :=
          listLexLt_append_of_lt vs.flatten us.flatten hgt hnp
        constructor
        · intro h; exact absurd h (fun h1 => listLexLt_asymm h1 hbyte_gt)
        · intro h
          cases h with
          | cons_lt _ _ hlt => exact absurd hlt (fun h1 => listLexLt_asymm h1 hgt)
          | cons_eq _ => exact absurd hgt (listLexLt_irrefl u)

/-! ## 4. First-Return Conjugacy (`X_L` vs `X_F`) and `psi_cover` Single-Cycle Certificate -/

/-- Iterate a function `k` times. -/
def iterN {α : Type} (f : α → α) : Nat → α → α
  | 0, x => x
  | k + 1, x => iterN f k (f x)

theorem iterN_succ_outer {α : Type} (f : α → α) (k : Nat) (x : α) :
    iterN f (k + 1) x = f (iterN f k x) := by
  induction k generalizing x with
  | zero => rfl
  | succ m ih => exact ih (f x)

theorem iterN_add {α : Type} (f : α → α) (a b : Nat) (x : α) :
    iterN f (a + b) x = iterN f b (iterN f a x) := by
  induction a generalizing x with
  | zero => simp [iterN]
  | succ m ih =>
    rw [show m + 1 + b = (m + b) + 1 by omega]
    simp only [iterN]
    exact ih (f x)

theorem iterN_conj {α β : Type} (f : α → α) (g : β → β) (π : α → β)
    (hconj : ∀ x, π (f x) = g (π x)) (k : Nat) (x : α) :
    π (iterN f k x) = iterN g k (π x) := by
  induction k generalizing x with
  | zero => rfl
  | succ m ih =>
    simp only [iterN]
    rw [ih (f x), hconj x]

/-- **Theorem 6 (`firstReturn_conj_iff`):**
`LF` conjugates `firstReturn Ψ X_L` to `firstReturn Ψ X_F` on `X_F = LF(X_L)`. -/
theorem firstReturn_conj_iff {α : Type} (f : α → α) (g : α → α) (π : α → α)
    (hconj : ∀ x, π (f x) = g (π x))
    (inX : α → Bool) (inY : α → Bool)
    (hmem : ∀ x, inY (π x) = inX x)
    (x : α) (k : Nat) :
    (inX (iterN f k x) = true ∧ ∀ j, 0 < j → j < k → inX (iterN f j x) = false) ↔
    (inY (iterN g k (π x)) = true ∧ ∀ j, 0 < j → j < k → inY (iterN g j (π x)) = false) := by
  have hk : inY (iterN g k (π x)) = inX (iterN f k x) := by
    rw [← iterN_conj f g π hconj k x, hmem]
  have hj : ∀ j, inY (iterN g j (π x)) = inX (iterN f j x) := fun j => by
    rw [← iterN_conj f g π hconj j x, hmem]
  constructor
  · rintro ⟨h1, h2⟩
    exact ⟨hk.trans h1, fun j hpos hlt => (hj j).trans (h2 j hpos hlt)⟩
  · rintro ⟨h1, h2⟩
    exact ⟨hk.symm.trans h1, fun j hpos hlt => (hj j).symm.trans (h2 j hpos hlt)⟩

/-- Orbit rows visited along the first `S` iterates of `f` from `p`. -/
def orbitList (f : Nat → Nat) (p S : Nat) : List Nat :=
  (List.range S).map (fun t => iterN f t p)

private theorem nodup_map_of_inj_on {α β : Type} (l : List α) (g : α → β)
    (hnd : l.Nodup) (hinj : ∀ x ∈ l, ∀ y ∈ l, g x = g y → x = y) :
    (l.map g).Nodup := by
  induction l with
  | nil => simp
  | cons a as ih =>
    have ⟨ha_not, hnd_as⟩ := List.nodup_cons.mp hnd
    rw [List.map_cons, List.nodup_cons]
    refine ⟨?_, ih hnd_as (fun x hx y hy h => hinj x (List.mem_cons_of_mem a hx) y (List.mem_cons_of_mem a hy) h)⟩
    intro hmem
    obtain ⟨b, hb, hgb⟩ := List.mem_map.mp hmem
    have hab : a = b := hinj a (by simp) b (List.mem_cons_of_mem a hb) hgb.symm
    exact ha_not (hab ▸ hb)

theorem iterN_lt_n (n : Nat) (f : Nat → Nat)
    (hclosed : ∀ a, a < n → f a < n) (t x : Nat) (hx : x < n) :
    iterN f t x < n := by
  induction t generalizing x with
  | zero => exact hx
  | succ k ih => exact ih (f x) (hclosed x hx)

theorem orbit_nodup_of_first_return_to_p (n : Nat) (f : Nat → Nat)
    (hinj : ∀ a b, a < n → b < n → f a = f b → a = b)
    (hclosed : ∀ a, a < n → f a < n)
    (p S : Nat) (hp : p < n)
    (hmin : ∀ t, 0 < t → t < S → iterN f t p ≠ p) :
    (orbitList f p S).Nodup := by
  have hcancel : ∀ d k, iterN f k (iterN f d p) = iterN f k p → iterN f d p = p := by
    intro d k hk
    induction k with
    | zero => exact hk
    | succ m ih =>
      apply ih
      rw [iterN_succ_outer, iterN_succ_outer] at hk
      have h1 := iterN_lt_n n f hclosed m (iterN f d p) (iterN_lt_n n f hclosed d p hp)
      have h2 := iterN_lt_n n f hclosed m p hp
      exact hinj _ _ h1 h2 hk
  have hpair : ∀ i j, i < S → j < S → iterN f i p = iterN f j p → i = j := by
    intro i j hi hj heq
    cases Nat.lt_trichotomy i j with
    | inl hlt =>
      have hsub : iterN f (j - i) p = p := by
        apply hcancel (j - i) i
        rw [← iterN_add, show j - i + i = j by omega]
        exact heq.symm
      exact absurd hsub (hmin (j - i) (by omega) (by omega))
    | inr hor =>
      cases hor with
      | inl hEq => exact hEq
      | inr hlt =>
        have hsub : iterN f (i - j) p = p := by
          apply hcancel (i - j) j
          rw [← iterN_add, show i - j + j = i by omega]
          exact heq
        exact absurd hsub (hmin (i - j) (by omega) (by omega))
  unfold orbitList
  exact nodup_map_of_inj_on (List.range S) (fun t => iterN f t p) List.nodup_range
    (fun i hi j hj heq => hpair i j (List.mem_range.mp hi) (List.mem_range.mp hj) heq)

theorem nodup_length_le_of_subset (xs ys : List Nat) (hnd : xs.Nodup)
    (hsub : ∀ x ∈ xs, x ∈ ys) : xs.length ≤ ys.length := by
  induction xs generalizing ys with
  | nil => simp
  | cons a as ih =>
    have ⟨ha_not, hnd_as⟩ := List.nodup_cons.mp hnd
    have ha_mem : a ∈ ys := hsub a (by simp)
    have hlen : (ys.erase a).length + 1 = ys.length := by
      have h1 := List.length_erase_of_mem ha_mem
      have h2 := List.length_pos_of_mem ha_mem
      omega
    have hsub' : ∀ x ∈ as, x ∈ ys.erase a := by
      intro x hx
      have hne : x ≠ a := fun h => ha_not (h ▸ hx)
      exact List.mem_erase_of_ne hne |>.mpr (hsub x (List.mem_cons_of_mem a hx))
    have := ih (ys.erase a) hnd_as hsub'
    simp only [List.length_cons]
    omega

/-- **Theorem 7a (`psi_cover_length_le_n`):**
Any first-return orbit to `p` of cumulative length `S` satisfies `S ≤ n`. -/
theorem psi_cover_length_le_n (n : Nat) (f : Nat → Nat)
    (hinj : ∀ a b, a < n → b < n → f a = f b → a = b)
    (hclosed : ∀ a, a < n → f a < n)
    (p S : Nat) (hp : p < n)
    (hmin : ∀ t, 0 < t → t < S → iterN f t p ≠ p) :
    S ≤ n := by
  have hnd := orbit_nodup_of_first_return_to_p n f hinj hclosed p S hp hmin
  have hsub : ∀ x ∈ orbitList f p S, x ∈ List.range n := by
    intro x hx
    unfold orbitList at hx
    obtain ⟨t, _, rfl⟩ := List.mem_map.mp hx
    exact List.mem_range.mpr (iterN_lt_n n f hclosed t p hp)
  have hle := nodup_length_le_of_subset (orbitList f p S) (List.range n) hnd hsub
  simpa [orbitList] using hle

/-- **Theorem 7b (`psi_cover_eq_n_iff_surjective`):**
`psi_cover = S = n` if and only if every row `y < n` lies in the single orbit of `p`. -/
theorem psi_cover_eq_n_iff_surjective (n : Nat) (f : Nat → Nat)
    (hinj : ∀ a b, a < n → b < n → f a = f b → a = b)
    (hclosed : ∀ a, a < n → f a < n)
    (p S : Nat) (hp : p < n)
    (hmin : ∀ t, 0 < t → t < S → iterN f t p ≠ p) :
    S = n ↔ ∀ y, y < n → ∃ t, t < S ∧ iterN f t p = y := by
  have hnd := orbit_nodup_of_first_return_to_p n f hinj hclosed p S hp hmin
  have hsub : ∀ x ∈ orbitList f p S, x ∈ List.range n := by
    intro x hx
    unfold orbitList at hx
    obtain ⟨t, _, rfl⟩ := List.mem_map.mp hx
    exact List.mem_range.mpr (iterN_lt_n n f hclosed t p hp)
  have hle := nodup_length_le_of_subset (orbitList f p S) (List.range n) hnd hsub
  have hlen_o : (orbitList f p S).length = S := by simp [orbitList]
  have hlen_r : (List.range n).length = n := by simp
  constructor
  · intro hEq y hy
    by_cases hmem : y ∈ orbitList f p S
    · unfold orbitList at hmem
      obtain ⟨t, ht, hft⟩ := List.mem_map.mp hmem
      exact ⟨t, List.mem_range.mp ht, hft⟩
    · have hsub_er : ∀ x ∈ orbitList f p S, x ∈ (List.range n).erase y := by
        intro x hx
        have hne : x ≠ y := fun h => hmem (h ▸ hx)
        exact List.mem_erase_of_ne hne |>.mpr (hsub x hx)
      have hle_er := nodup_length_le_of_subset (orbitList f p S) ((List.range n).erase y) hnd hsub_er
      have hy_mem : y ∈ List.range n := List.mem_range.mpr hy
      have hlen_er := List.length_erase_of_mem hy_mem
      have hpos_r : 0 < (List.range n).length := List.length_pos_of_mem hy_mem
      omega
  · intro hsurj
    have hsub_rev : ∀ y ∈ List.range n, y ∈ orbitList f p S := by
      intro y hy
      obtain ⟨t, ht, hft⟩ := hsurj y (List.mem_range.mp hy)
      unfold orbitList
      exact List.mem_map.mpr ⟨t, List.mem_range.mpr ht, hft⟩
    have hge := nodup_length_le_of_subset (List.range n) (orbitList f p S) List.nodup_range hsub_rev
    omega

/-! ## 5. Exact Interval-Partition Refinement Lower Bound -/

def unionSize (bp bq : List Nat) : Nat :=
  (bp ++ bq.filter (fun x => !bp.contains x)).length

def interSize (bp bq : List Nat) : Nat :=
  (bq.filter (fun x => bp.contains x)).length

theorem union_plus_inter_eq (bp bq : List Nat) :
    unionSize bp bq + interSize bp bq = bp.length + bq.length := by
  unfold unionSize interSize
  rw [List.length_append]
  have hpart : ∀ (l : List Nat) (f : Nat → Bool),
      (l.filter (fun x => !f x)).length + (l.filter f).length = l.length := by
    intro l f
    induction l with
    | nil => simp
    | cons a as ih =>
      simp only [List.filter_cons, List.length_cons]
      cases hf : f a <;> simp <;> omega
  have := hpart bq (fun x => bp.contains x)
  omega

/-- **Theorem 8 (`cell_refinement_lower_bound`):**
Common refinement of two interval partitions with interior boundary sets `bp` (size `r - 1`)
and `bq` (size `N_frag - 1`) satisfies:
`cells + |bp ∩ bq| = r + N_frag - 1` and `cells ≥ max(r, N_frag)`. -/
theorem cell_refinement_lower_bound (bp bq : List Nat) (hnd_q : bq.Nodup) :
    let cells := unionSize bp bq + 1
    let pSize := bp.length + 1
    let qSize := bq.length + 1
    cells + interSize bp bq = pSize + qSize - 1 ∧
    cells ≥ pSize ∧
    (bp.Nodup → cells ≥ qSize) := by
  intro cells pSize qSize
  have hsum := union_plus_inter_eq bp bq
  have h1 : cells + interSize bp bq = pSize + qSize - 1 := by omega
  have h2 : cells ≥ pSize := by
    unfold cells unionSize pSize
    rw [List.length_append]
    omega
  refine ⟨h1, h2, fun hnd_p => ?_⟩
  have hinter_le : interSize bp bq ≤ bp.length := by
    unfold interSize
    have hsub : ∀ x ∈ bq.filter (fun x => bp.contains x), x ∈ bp := by
      intro x hx
      have ⟨_, hc⟩ := List.mem_filter.mp hx
      exact List.contains_iff_mem.mp hc
    exact nodup_length_le_of_subset _ _ (hnd_q.filter _) hsub
  omega

/-! ## 6. Executable Generic SPI Reference Constructor & Consumer (Pure Transparent) -/

def listSet {α : Type} : List α → Nat → α → List α
  | [], _, _ => []
  | _ :: xs, 0, v => v :: xs
  | x :: xs, i + 1, v => x :: listSet xs i v

def listGet {α : Type} (l : List α) (i : Nat) (d : α) : α :=
  l[i]?.getD d

def computePsi (L : List Nat) : List Nat :=
  let n := L.length
  let lf := (List.range n).map (lfAt L)
  (List.range n).foldl (fun arr i =>
    match lf[i]? with
    | some j => if j < n then listSet arr j i else arr
    | none => arr) (List.replicate n 0)

def computeF (L : List Nat) : List Nat :=
  insertSortNat L

structure SpiPiece where
  domStart : Nat
  imgStart : Nat
  width    : Nat
  wordId   : Nat
deriving Repr, BEq

structure SpiMap where
  n         : Nat
  p         : Nat
  xfRows    : List Nat
  xlRows    : List Nat
  qPrime    : List Nat
  pieces    : List SpiPiece
  dict      : List (List Nat)
  psiCover  : Nat
  cycleLen  : Nat
  startRank : Nat
deriving Repr

def traceWordFromXF (psi : List Nat) (fCol : List Nat) (isXF : List Bool)
    (start : Nat) (fuel : Nat) : Option (Nat × List Nat) :=
  let rec go (cur : Nat) (acc : List Nat) (rem : Nat) : Option (Nat × List Nat) :=
    match rem with
    | 0 => none
    | r + 1 =>
      let sym := listGet fCol cur 0
      let nxt := listGet psi cur 0
      let acc' := acc ++ [sym]
      if listGet isXF nxt false then some (nxt, acc')
      else go nxt acc' r
  go start [] fuel

def compressPieces (entries : List (Nat × Nat)) : List SpiPiece :=
  match entries with
  | [] => []
  | (img0, wid0) :: rest =>
    let (acc, cur) := rest.foldl (fun (st : List SpiPiece × SpiPiece) (img, wid) =>
      let (done, p) := st
      if img == p.imgStart + p.width && wid == p.wordId then
        (done, { p with width := p.width + 1 })
      else
        (done ++ [p], { domStart := p.domStart + p.width, imgStart := img, width := 1, wordId := wid })
    ) ([], { domStart := 0, imgStart := img0, width := 1, wordId := wid0 })
    acc ++ [cur]

def internWord (dict : List (List Nat)) (w : List Nat) : Nat × List (List Nat) :=
  match dict.findIdx? (· == w) with
  | some idx => (idx, dict)
  | none => (dict.length, dict ++ [w])

def checkSingleCycle (rankToImg : List Nat) (wordLens : List Nat) (startRank V : Nat) : Nat × Nat :=
  let rec go (cur visited cover fuel : Nat) : Nat × Nat :=
    match fuel with
    | 0 => (visited, cover)
    | r + 1 =>
      let nxt := listGet rankToImg cur 0
      let c' := cover + listGet wordLens cur 0
      let v' := visited + 1
      if nxt == startRank then (v', c')
      else go nxt v' c' r
  go startRank 0 0 (V + 1)

def buildSPI (L : List Nat) (p : Nat) (isSep : Nat → Bool) : Option SpiMap :=
  let n := L.length
  if n == 0 || p ≥ n then none
  else
    let psi := computePsi L
    let fCol := computeF L
    let xlList := retainedRows L p isSep
    let lfXl := xlList.map (lfAt L)
    let xfList := insertSortNat lfXl
    let V := xfList.length
    let isXF := xfList.foldl (fun arr r => listSet arr r true) (List.replicate n false)
    let xfRank := (List.range V).foldl (fun arr i => listSet arr (listGet xfList i 0) i) (List.replicate n 0)
    let qPrime := lfXl.map (fun r => listGet xfRank r 0)
    let rec buildAll (rows : List Nat) (dict : List (List Nat)) (entries : List (Nat × Nat))
        (imgs : List Nat) (lens : List Nat) :
        Option (List (List Nat) × List (Nat × Nat) × List Nat × List Nat) :=
      match rows with
      | [] => some (dict, entries, imgs, lens)
      | row :: rest =>
        match traceWordFromXF psi fCol isXF row n with
        | none => none
        | some (nxtRow, w) =>
          let (wid, dict') := internWord dict w
          let nxtRank := listGet xfRank nxtRow 0
          buildAll rest dict' (entries ++ [(nxtRank, wid)]) (imgs ++ [nxtRank]) (lens ++ [w.length])
    match buildAll xfList [] [] [] [] with
    | none => none
    | some (dict, entries, imgs, lens) =>
      let startRank := listGet xfRank (lfAt L p) 0
      let (cycLen, cover) := checkSingleCycle imgs lens startRank V
      some {
        n := n, p := p,
        xfRows := xfList,
        xlRows := xlList,
        qPrime := qPrime,
        pieces := compressPieces entries,
        dict := dict,
        psiCover := cover,
        cycleLen := cycLen,
        startRank := startRank
      }

def lookupPiece (pieces : List SpiPiece) (r : Nat) : Option (Nat × Nat) :=
  match pieces with
  | [] => none
  | p :: ps =>
    if r ≥ p.domStart && r < p.domStart + p.width then
      some (p.imgStart + (r - p.domStart), p.wordId)
    else
      lookupPiece ps r

def reconstructFromSPI (m : SpiMap) : Option (List Nat) :=
  let V := m.xfRows.length
  if m.cycleLen != V || m.psiCover != m.n then none
  else
    let rec go (cur : Nat) (out : List Nat) (rem : Nat) : Option (List Nat) :=
      match rem with
      | 0 => if out.length == m.n then some out else none
      | r + 1 =>
        match lookupPiece m.pieces cur with
        | none => none
        | some (nxt, wid) =>
          match m.dict[wid]? with
          | none => none
          | some w => go nxt (out ++ w) r
    go m.startRank [] V

def directPsiWalk (L : List Nat) (p : Nat) : List Nat :=
  let n := L.length
  let psi := computePsi L
  let fCol := computeF L
  let rec go (cur : Nat) (out : List Nat) (rem : Nat) : List Nat :=
    match rem with
    | 0 => out
    | r + 1 => go (listGet psi cur 0) (out ++ [listGet fCol cur 0]) r
  go (lfAt L p) [] n

def checkQPrimeId (L : List Nat) (p c : Nat) : Bool :=
  let q := computeQPrime L p c
  q == List.range q.length

/-! ## 7. Kernel-Checked Concrete & Adversarial Witnesses (`by decide`, zero axioms) -/

-- Case 1: JSON-like block "a,b,a," (comma = 44, 'a' = 97, 'b' = 98)
def jsonL : List Nat := [98, 97, 97, 44, 44, 44]
def jsonP_eq : Nat := 4  -- L[4] = 44 (',') -> Q' = id (1 piece)
def jsonP_ne : Nat := 0  -- L[0] = 98 ('b' > ',') -> Q' != id (2 pieces, a = 0)

-- Note on orientation: `directPsiWalk` starts at `lf(p)`, whose `F`-byte is `L[p] = T[n-1]`,
-- so rotating the result left by 1 recovers `T` in canonical order `T[0..n-1]`.
theorem ex_json_eq_roundtrip :
    (buildSPI jsonL jsonP_eq (· == 44)).bind reconstructFromSPI =
    some [44, 97, 44, 98, 44, 97] ∧
    (buildSPI jsonL jsonP_eq (· == 44)).bind reconstructFromSPI =
    some (directPsiWalk jsonL jsonP_eq) := by decide

theorem ex_json_eq_qprime_id :
    checkQPrimeId jsonL jsonP_eq 44 = true := by decide

theorem ex_json_ne_qprime_not_id :
    checkQPrimeId jsonL jsonP_ne 44 = false := by decide

theorem ex_json_ne_roundtrip :
    (buildSPI jsonL jsonP_ne (· == 44)).bind reconstructFromSPI =
    some (directPsiWalk jsonL jsonP_ne) := by decide

-- Case 2: Non-JSON arbitrary binary bytes (T = [0, 255, 44, 0, 44, 1], rotated right = [1, 0, 255, 44, 0, 44])
def binL : List Nat := [44, 1, 44, 255, 0, 0]
def binP : Nat := 1  -- L[1] = 1 < 44 => interior Q' with 3 pieces: [1, 0, 2]

theorem ex_bin_qprime_three_pieces :
    computeQPrime binL binP 44 = [1, 0, 2] ∧
    countShiftPieces (computeQPrime binL binP 44) = 3 := by decide

theorem ex_bin_roundtrip :
    (buildSPI binL binP (· == 44)).bind reconstructFromSPI =
    some [1, 0, 255, 44, 0, 44] ∧
    (buildSPI binL binP (· == 44)).bind reconstructFromSPI =
    some (directPsiWalk binL binP) := by decide

-- Case 3: Absent separator (byte 123 never appears in binL)
theorem ex_absent_sep_roundtrip :
    let m := buildSPI binL binP (· == 123)
    m.map (fun s => (s.xfRows.length, s.qPrime, s.pieces.length, s.dict.length)) =
      some (1, [0], 1, 1) ∧
    m.bind reconstructFromSPI = some [1, 0, 255, 44, 0, 44] := by decide

-- Case 4: Multi-byte separator class (sep in {0, 44})
theorem ex_multibyte_sep_roundtrip :
    (buildSPI binL binP (fun b => b == 0 || b == 44)).bind reconstructFromSPI =
    some [1, 0, 255, 44, 0, 44] := by decide

-- Case 5: Malformed multi-cycle column with a hidden non-separator cycle!
-- L = [44, 97, 98, 97]: cycles (0), (1), (2,3).
-- `cycleLen == V` (1 == 1) passes, YET `psiCover = 1 < 4 = n` catches the hidden cycles!
def malHiddenNonSepL : List Nat := [44, 97, 98, 97]

theorem ex_malformed_hidden_nonsep_rejected :
    let m := buildSPI malHiddenNonSepL 0 (· == 44)
    m.map (fun s => (s.cycleLen, s.xfRows.length, s.psiCover, s.n)) = some (1, 1, 1, 4) ∧
    m.bind reconstructFromSPI = none := by decide

-- Case 6: Malformed multi-cycle column with a hidden separator cycle!
def malHiddenSepL : List Nat := [44, 44, 97]

theorem ex_malformed_hidden_sep_rejected :
    let m := buildSPI malHiddenSepL 0 (· == 44)
    m.map (fun s => (s.cycleLen, s.xfRows.length, s.psiCover, s.n)) = some (1, 2, 1, 3) ∧
    m.bind reconstructFromSPI = none := by decide

-- Case 7: All-separator periodic block L = [44, 44, 44] -> 3 fixed points, rejected!
def allSepL : List Nat := [44, 44, 44]

theorem ex_all_sep_periodic_rejected :
    let m := buildSPI allSepL 0 (· == 44)
    m.map (fun s => (s.cycleLen, s.xfRows.length, s.psiCover, s.n)) = some (1, 3, 1, 3) ∧
    m.bind reconstructFromSPI = none := by decide

-- Case 8: Valid all-distinct single-cycle non-JSON block (sep = 0xFF)
def validNonJsonL : List Nat := [255, 0, 1, 2]

theorem ex_valid_nonjson_roundtrip :
    (buildSPI validNonJsonL 0 (· == 255)).bind reconstructFromSPI =
    some (directPsiWalk validNonJsonL 0) := by decide

-- Axiom audit (only standard Lean axioms allowed: no sorryAx, no Lean.ofReduceBool)
#print axioms lf_order_preserving_on_sep
#print axioms lf_sep_in_bucket
#print axioms lf_lt_bucket_of_sym_lt
#print axioms lf_ge_bucket_end_of_sym_gt
#print axioms q_prime_eq_one_piece
#print axioms q_prime_formula_pieces_le_three
#print axioms prefix_free_sep_words
#print axioms word_lex_iff_byte_lex
#print axioms firstReturn_conj_iff
#print axioms psi_cover_length_le_n
#print axioms psi_cover_eq_n_iff_surjective
#print axioms cell_refinement_lower_bound
#print axioms ex_json_eq_roundtrip
#print axioms ex_json_ne_qprime_not_id
#print axioms ex_json_ne_roundtrip
#print axioms ex_bin_qprime_three_pieces
#print axioms ex_bin_roundtrip
#print axioms ex_absent_sep_roundtrip
#print axioms ex_multibyte_sep_roundtrip
#print axioms ex_malformed_hidden_nonsep_rejected
#print axioms ex_malformed_hidden_sep_rejected
#print axioms ex_all_sep_periodic_rejected
#print axioms ex_valid_nonjson_roundtrip


/-! ## R. Reconcile additions (W2 ag-reconcile; not part of the checkpoint) -/

#print axioms ex_json_eq_qprime_id

/-- W2-style psi-cover: the sum of return times (word lengths) over ALL rows of X_F, as the
W2 consumer sums `w x rawlen` over every piece, rather than along the chase from the start rank. -/
def w2CoverSum (L : List Nat) (p : Nat) (isSep : Nat → Bool) : Nat :=
  let n := L.length
  let psi := computePsi L
  let fCol := computeF L
  let xfList := insertSortNat ((retainedRows L p isSep).map (lfAt L))
  let isXF := xfList.foldl (fun arr r => listSet arr r true) (List.replicate n false)
  (xfList.map (fun row =>
    match traceWordFromXF psi fCol isXF row n with
    | some (_, w) => w.length
    | none => 0)).foldl (· + ·) 0

/-- R1: the all-separator periodic column [44,44,44] (three psi fixed points) PASSES the
sum-over-X cover (3 = n) while the chase returns after 1 of V = 3 steps: the W2 sum guard alone is
not a single-cycle certificate; the chase guard (taken == V) is what rejects it. -/
theorem r1_allsep_sum_passes_chase_fails :
    w2CoverSum allSepL 0 (· == 44) = 3 ∧
    (buildSPI allSepL 0 (· == 44)).map (fun s => (s.cycleLen, s.xfRows.length)) = some (1, 3) := by
  decide

/-- R2: the hidden non-separator cycle is rejected by the sum-over-X cover (1 < 4). -/
theorem r2_hidden_nonsep_sum_rejects : w2CoverSum malHiddenNonSepL 0 (· == 44) = 1 := by decide

/-- R3: the hidden separator cycle is rejected by both (sum 2 < 3; chase 1 < 2). -/
theorem r3_hidden_sep_sum_rejects : w2CoverSum malHiddenSepL 0 (· == 44) = 2 := by decide

/-- Q' for a separator CLASS (predicate), computed directly from L (same as computeQPrime but
with `isSep`). -/
def computeQPrimeClass (L : List Nat) (p : Nat) (isSep : Nat → Bool) : List Nat :=
  let xl := retainedRows L p isSep
  let images := xl.map (lfAt L)
  let xf := insertSortNat images
  images.map (fun v => xf.findIdx (· == v))

/-- R4: the <= 3-piece law is single-byte only. For the two-byte class {0, 44} on
L = [44,0,44,0,44,0], Q' = [3,0,4,1,5,2] has 6 = V pieces. -/
theorem r4_class_qprime_six_pieces :
    computeQPrimeClass [44, 0, 44, 0, 44, 0] 0 (fun b => b == 0 || b == 44) = [3, 0, 4, 1, 5, 2] ∧
    countShiftPieces (computeQPrimeClass [44, 0, 44, 0, 44, 0] 0 (fun b => b == 0 || b == 44)) = 6 := by
  decide

/-- Bridge check (bounded, not a proof for general n): the closed form `qPrimeFormula` equals the
Q' computed from L, for every column over the alphabet {0,1,2} of length 0..4, every primary p < n,
and separator c = 1. `a` is the X_L-rank of p. -/
def bridgeOk (L : List Nat) (p c : Nat) : Bool :=
  let xl := retainedRows L p (· == c)
  let V := xl.length
  let a := xl.findIdx (· == p)
  let cmp := compare (L.getD p 0) c
  computeQPrime L p c == (List.range V).map (qPrimeFormula V a cmp)

def allLists : Nat → List (List Nat)
  | 0 => [[]]
  | k + 1 => (allLists k).flatMap (fun l => [0 :: l, 1 :: l, 2 :: l])

def bridgeAll (maxLen : Nat) : Bool :=
  (List.range (maxLen + 1)).all (fun k =>
    (allLists k).all (fun L => (List.range L.length).all (fun p => bridgeOk L p 1)))

theorem r5_bridge_bounded : bridgeAll 4 = true := by decide

#print axioms r1_allsep_sum_passes_chase_fails
#print axioms r2_hidden_nonsep_sum_rejects
#print axioms r3_hidden_sep_sum_rejects
#print axioms r4_class_qprime_six_pieces
#print axioms r5_bridge_bounded

end SpiRef
