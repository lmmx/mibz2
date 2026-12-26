/-
  Formal Cost, Pairing, Regression-Bias, Fallback-Break-Even, and Working-Set
  Semantics for `research/explorations/compressed-front-end/`.

  Pure core Lean 4 (no Mathlib). Zero `sorry`. Zero custom axioms.
  All real-valued coefficients are scaled to exact integers (typically x100)
  so every proof is machine-checked without floating-point rounding drift.
-/

namespace CfePriceAudit

/-! ## 1. Basic Pairing Cost Algebra (`waves/pairing/pairing.py`, `mean.py`) -/

def absDiff (x y : Nat) : Nat :=
  if x ≤ y then y - x else x - y

theorem absDiff_symm (x y : Nat) : absDiff x y = absDiff y x := by
  unfold absDiff
  split <;> split <;> omega

theorem absDiff_self (x : Nat) : absDiff x x = 0 := by
  unfold absDiff
  simp

theorem absDiff_of_le {x y : Nat} (h : x ≤ y) : absDiff x y = y - x := by
  unfold absDiff
  simp [h]

theorem absDiff_of_ge {x y : Nat} (h : y ≤ x) : absDiff x y = x - y := by
  unfold absDiff
  split <;> omega

theorem min_add_absDiff (x y : Nat) : Nat.min x y + absDiff x y = Nat.max x y := by
  unfold absDiff
  simp only [Nat.min_def, Nat.max_def]
  split <;> omega

theorem two_min_add_absDiff (x y : Nat) : 2 * Nat.min x y + absDiff x y = x + y := by
  unfold absDiff
  simp only [Nat.min_def]
  split <;> omega

theorem min_add_max (x y : Nat) : Nat.min x y + Nat.max x y = x + y := by
  simp only [Nat.min_def, Nat.max_def]
  split <;> omega

/-- Scaled two-lane Huffman loop cost for a pair of blocks of sizes `x`, `y`:
    `joint * min(x, y) + tail * |x - y|`. -/
def pairCost (joint tail x y : Nat) : Nat :=
  joint * Nat.min x y + tail * absDiff x y

theorem pairCost_symm (joint tail x y : Nat) :
    pairCost joint tail x y = pairCost joint tail y x := by
  unfold pairCost
  have hmin : Nat.min x y = Nat.min y x := by
    simp only [Nat.min_def]
    split <;> split <;> omega
  rw [hmin, absDiff_symm]

/-- Exact imbalance decomposition:
    When `joint ≤ 2 * tail` (both `pairing.py` [500, 401] and `mean.py` [468, 443]
    satisfy this), twice the pair cost equals the ideal refill-at-once cost
    `joint * (x + y)` plus an explicit imbalance penalty `(2 * tail - joint) * |x - y|`. -/
theorem pairCost_imbalance_decomp (joint tail x y : Nat) (h : joint ≤ 2 * tail) :
    2 * pairCost joint tail x y = joint * (x + y) + (2 * tail - joint) * absDiff x y := by
  unfold pairCost
  have hsum := two_min_add_absDiff x y
  rw [← hsum]
  rw [Nat.mul_add, Nat.mul_add, Nat.sub_mul]
  have h1 : 2 * (joint * Nat.min x y) = joint * (2 * Nat.min x y) := by
    rw [← Nat.mul_assoc, Nat.mul_comm 2 joint, Nat.mul_assoc]
  have h2 : 2 * (tail * absDiff x y) = 2 * tail * absDiff x y := by
    rw [Nat.mul_assoc]
  have h3 : joint * absDiff x y ≤ 2 * tail * absDiff x y :=
    Nat.mul_le_mul_right (absDiff x y) h
  rw [h1, h2]
  omega

/-- Every pairing is bounded below by the ideal refill-at-once cost `joint * (x + y) / 2`. -/
theorem pairCost_ge_ideal (joint tail x y : Nat) (h : joint ≤ 2 * tail) :
    joint * (x + y) ≤ 2 * pairCost joint tail x y := by
  rw [pairCost_imbalance_decomp joint tail x y h]
  omega

/-- Exact cost of pairing a full block `L` with a tiny block `s ≤ L`. -/
theorem pairCost_tiny_block (joint tail L s : Nat) (hs : s ≤ L) (ht : tail ≤ joint) :
    pairCost joint tail L s = tail * L + (joint - tail) * s := by
  unfold pairCost
  have hmin : Nat.min L s = s := by
    simp only [Nat.min_def]
    split <;> omega
  have habs : absDiff L s = L - s := absDiff_of_ge hs
  rw [hmin, habs, Nat.mul_sub, Nat.sub_mul]
  have h1 : tail * s ≤ tail * L := Nat.mul_le_mul_left tail hs
  have h2 : tail * s ≤ joint * s := Nat.mul_le_mul_right s ht
  omega

/-- Concrete consequence for `mean.py` (`results/huffman-mean.txt`):
    `joint = 468` (4.68 cyc/joint step), `tail = 443` (4.43 cyc/lone symbol),
    compared against `pairing.py`'s single-lane `one = 401` (4.01 cyc/symbol).
    Pairing a full block `L` with a tiny block `s ≤ L` is strictly MORE expensive
    than running one lane directly by `42 * L + 25 * s` (scaled x100). -/
theorem mean_fit_tiny_block_poison (L s : Nat) (hs : s ≤ L) :
    pairCost 468 443 L s = 401 * L + (42 * L + 25 * s) := by
  have h := pairCost_tiny_block 468 443 L s hs (by decide)
  rw [h]
  omega

/-- Exact break-even ratio for `mean.py` [468, 443] vs `pairing.py` one-lane [401]:
    For `s ≤ L`, pairing `(L, s)` beats two independent single-lane runs iff
    `188 * s > 21 * L` (i.e., `s / L > 21 / 188 ≈ 0.1117`). -/
theorem mean_fit_vs_one_lane_breakeven (L s : Nat) (hs : s ≤ L) :
    pairCost 468 443 L s < 401 * (L + s) ↔ 21 * L < 188 * s := by
  have h := pairCost_tiny_block 468 443 L s hs (by decide)
  rw [h, Nat.mul_add]
  omega

/-- Same break-even for `pairing.py` [500, 401]: since `tail = one = 401`,
    pairing NEVER loses to two independent single-lane runs whenever `s ≤ L`
    (and is strictly better for all `s > 0` because `500 < 2 * 401 = 802`). -/
theorem pairing_py_never_loses_to_one (L s : Nat) (hs : s ≤ L) :
    pairCost 500 401 L s ≤ 401 * (L + s) := by
  have h := pairCost_tiny_block 500 401 L s hs (by decide)
  rw [h, Nat.mul_add]
  omega

theorem pairing_py_strictly_better_if_pos (L s : Nat) (hs : s ≤ L) (hpos : 0 < s) :
    pairCost 500 401 L s < 401 * (L + s) := by
  have h := pairCost_tiny_block 500 401 L s hs (by decide)
  rw [h, Nat.mul_add]
  omega

/-- Discrepancy theorem: `mean.py` fits `[468, 443]` (plus `0.45 * lit`), whereas
    `pairing.py` hardcodes `[500, 401]`. On balanced pairs (`x = y`), `mean.py` is
    cheaper by `32 * x` (0.32 cyc/min-sym), while on imbalanced tails (`|x - y|`)
    `mean.py` is dearer by `42 * |x - y|` (0.42 cyc/tail-sym). -/
theorem mean_vs_pairing_py_diff (x y : Nat) :
    pairCost 468 443 x y + 32 * Nat.min x y = pairCost 500 401 x y + 42 * absDiff x y := by
  unfold pairCost
  omega

/-! ## 2. Sorted Pairing Optimality (4-Element Rearrangement Inequality) -/

theorem absDiff_sorted_le_cross1 {a b c d : Nat}
    (h1 : a ≤ b) (h2 : b ≤ c) (h3 : c ≤ d) :
    absDiff a b + absDiff c d ≤ absDiff a c + absDiff b d := by
  rw [absDiff_of_le h1, absDiff_of_le h3,
      absDiff_of_le (Nat.le_trans h1 h2), absDiff_of_le (Nat.le_trans h2 h3)]
  omega

theorem absDiff_cross1_eq_cross2 {a b c d : Nat}
    (h1 : a ≤ b) (h2 : b ≤ c) (h3 : c ≤ d) :
    absDiff a c + absDiff b d = absDiff a d + absDiff b c := by
  rw [absDiff_of_le (Nat.le_trans h1 h2), absDiff_of_le (Nat.le_trans h2 h3),
      absDiff_of_le (Nat.le_trans (Nat.le_trans h1 h2) h3), absDiff_of_le h2]
  omega

theorem absDiff_sorted_strict_lt_cross1 {a b c d : Nat}
    (h1 : a ≤ b) (h2 : b < c) (h3 : c ≤ d) :
    absDiff a b + absDiff c d < absDiff a c + absDiff b d := by
  have h2' : b ≤ c := Nat.le_of_lt h2
  rw [absDiff_of_le h1, absDiff_of_le h3,
      absDiff_of_le (Nat.le_trans h1 h2'), absDiff_of_le (Nat.le_trans h2' h3)]
  omega

theorem pairCost_pair_decomp (joint tail x y u v : Nat) (h : joint ≤ 2 * tail) :
    2 * (pairCost joint tail x y + pairCost joint tail u v) =
      joint * (x + y + u + v) + (2 * tail - joint) * (absDiff x y + absDiff u v) := by
  have d1 := pairCost_imbalance_decomp joint tail x y h
  have d2 := pairCost_imbalance_decomp joint tail u v h
  rw [Nat.mul_add, d1, d2]
  have hs : joint * (x + y) + joint * (u + v) = joint * (x + y + u + v) := by
    have : (x + y) + (u + v) = x + y + u + v := by omega
    rw [← Nat.mul_add, this]
  have ht : (2 * tail - joint) * absDiff x y + (2 * tail - joint) * absDiff u v =
      (2 * tail - joint) * (absDiff x y + absDiff u v) := by
    rw [← Nat.mul_add]
  omega

theorem pairCost_sorted_le_cross1 (joint tail : Nat) (h : joint ≤ 2 * tail)
    {a b c d : Nat} (h1 : a ≤ b) (h2 : b ≤ c) (h3 : c ≤ d) :
    pairCost joint tail a b + pairCost joint tail c d ≤
      pairCost joint tail a c + pairCost joint tail b d := by
  have dl := pairCost_pair_decomp joint tail a b c d h
  have dr := pairCost_pair_decomp joint tail a c b d h
  have hsum : a + b + c + d = a + c + b + d := by omega
  have hab := absDiff_sorted_le_cross1 h1 h2 h3
  have hm := Nat.mul_le_mul_left (2 * tail - joint) hab
  rw [hsum] at dl
  omega

theorem pairCost_sorted_le_cross2 (joint tail : Nat) (h : joint ≤ 2 * tail)
    {a b c d : Nat} (h1 : a ≤ b) (h2 : b ≤ c) (h3 : c ≤ d) :
    pairCost joint tail a b + pairCost joint tail c d ≤
      pairCost joint tail a d + pairCost joint tail b c := by
  have dl := pairCost_pair_decomp joint tail a b c d h
  have dr := pairCost_pair_decomp joint tail a d b c h
  have hsum : a + b + c + d = a + d + b + c := by omega
  have hab1 := absDiff_sorted_le_cross1 h1 h2 h3
  have hab2 := absDiff_cross1_eq_cross2 h1 h2 h3
  have hab : absDiff a b + absDiff c d ≤ absDiff a d + absDiff b c := by omega
  have hm := Nat.mul_le_mul_left (2 * tail - joint) hab
  rw [hsum] at dl
  omega

theorem pairCost_sorted_strict_if_gap (joint tail : Nat) (h : joint < 2 * tail)
    {a b c d : Nat} (h1 : a ≤ b) (h2 : b < c) (h3 : c ≤ d) :
    pairCost joint tail a b + pairCost joint tail c d <
      pairCost joint tail a c + pairCost joint tail b d := by
  have dl := pairCost_pair_decomp joint tail a b c d (by omega)
  have dr := pairCost_pair_decomp joint tail a c b d (by omega)
  have hsum : a + b + c + d = a + c + b + d := by omega
  have hab := absDiff_sorted_strict_lt_cross1 h1 h2 h3
  have hpos : 0 < 2 * tail - joint := by omega
  have hm : (2 * tail - joint) * (absDiff a b + absDiff c d) <
      (2 * tail - joint) * (absDiff a c + absDiff b d) :=
    Nat.mul_lt_mul_of_pos_left hab hpos
  rw [hsum] at dl
  omega

/-! ## 3. List-Level Pairing Evaluators & Ideal Lower Bound -/

def listSum : List Nat → Nat
  | [] => 0
  | x :: xs => x + listSum xs

def evalPairList (joint tail one : Nat) : List Nat → Nat
  | [] => 0
  | [x] => one * x
  | x :: y :: rest => pairCost joint tail x y + evalPairList joint tail one rest

theorem evalPairList_ge_ideal (joint tail one : Nat)
    (hj : joint ≤ 2 * tail) (ho : joint ≤ 2 * one) :
    ∀ xs : List Nat, joint * listSum xs ≤ 2 * evalPairList joint tail one xs
  | [] => by simp [listSum, evalPairList]
  | [x] => by
      simp only [listSum, evalPairList, Nat.add_zero]
      have hm := Nat.mul_le_mul_right x ho
      rw [Nat.mul_assoc] at hm
      exact hm
  | x :: y :: rest => by
      simp only [listSum, evalPairList]
      have hpair := pairCost_ge_ideal joint tail x y hj
      have hrest := evalPairList_ge_ideal joint tail one hj ho rest
      have hsplit : joint * (x + (y + listSum rest)) = joint * (x + y) + joint * listSum rest := by
        have : x + (y + listSum rest) = (x + y) + listSum rest := by omega
        rw [this, Nat.mul_add]
      rw [hsplit, Nat.mul_add 2 (pairCost joint tail x y) (evalPairList joint tail one rest)]
      exact Nat.add_le_add hpair hrest

/-! ## 4. Fallback & Double-Work Break-Even Bounds -/

/-- Expected cost scaled by 10,000 basis points (`pBps ∈ [0, 10000]`).
    On the fallback branch, a late refusal pays `penalty` BEFORE falling back
    to `base`, so total fallback cost is `penalty + base`. -/
def expectedCostBps (fast base penalty pBps : Nat) : Nat :=
  (10000 - pBps) * fast + pBps * (penalty + base)

theorem fallback_breakeven {fast base penalty pBps : Nat}
    (hf : fast ≤ base) (hp : pBps ≤ 10000) :
    expectedCostBps fast base penalty pBps < 10000 * base ↔
      pBps * (penalty + base - fast) < 10000 * (base - fast) := by
  unfold expectedCostBps
  have h1 : (10000 - pBps) * fast + pBps * fast = 10000 * fast := by
    rw [← Nat.add_mul, Nat.sub_add_cancel hp]
  have h2 : pBps * (penalty + base) = pBps * (penalty + base - fast) + pBps * fast := by
    rw [← Nat.mul_add]
    congr 1
    omega
  have h3 : 10000 * base = 10000 * (base - fast) + 10000 * fast := by
    rw [← Nat.mul_add]
    congr 1
    omega
  omega

/-- Paying a positive late-refusal penalty strictly lowers the maximum tolerable
    fallback rate compared to early rejection (`penalty = 0`). -/
theorem late_penalty_strictly_harder {fast base penalty pBps : Nat}
    (hpen : 0 < penalty) (hp : 0 < pBps) :
    expectedCostBps fast base 0 pBps < expectedCostBps fast base penalty pBps := by
  unfold expectedCostBps
  have hlt : 0 + base < penalty + base := by omega
  have hm : pBps * (0 + base) < pBps * (penalty + base) :=
    Nat.mul_lt_mul_of_pos_left hlt hp
  omega

/-- Concrete break-even for `J-join.md` whole front end (`base = 1494`, `fast = 756`,
    full double-work penalty `penalty = 756`): breaks even iff `pBps < 4940` (49.40%). -/
theorem join_full_double_work_breakeven (pBps : Nat) (hp : pBps ≤ 10000) :
    expectedCostBps 756 1494 756 pBps < 10000 * 1494 ↔ pBps < 4940 := by
  rw [fallback_breakeven (by decide) hp]
  omega

/-- Concrete `J-join.md` stop rule: saving at least 600 k cycles/block (out of
    `base = 1494`, `fast = 756`, `penalty = 756`) requires `pBps ≤ 923` (≤ 9.23%!). -/
theorem join_stop_rule_fallback_cap (pBps : Nat) (hp : pBps ≤ 10000) :
    expectedCostBps 756 1494 756 pBps ≤ 10000 * (1494 - 600) ↔ pBps ≤ 923 := by
  unfold expectedCostBps
  omega

/-- Concrete `J-join.md` Huffman stage (`base = 699`, `fast = 314`, `penalty = 314`):
    breaks even iff `pBps < 5508` (55.08%). -/
theorem huff_full_double_work_breakeven (pBps : Nat) (hp : pBps ≤ 10000) :
    expectedCostBps 314 699 314 pBps < 10000 * 699 ↔ pBps < 5508 := by
  rw [fallback_breakeven (by decide) hp]
  omega

/-- Concrete `J-join.md` dense front (`base = 795`, `fast = 438`, `penalty = 438`):
    breaks even iff `pBps < 4491` (44.91%). -/
theorem front_full_double_work_breakeven (pBps : Nat) (hp : pBps ≤ 10000) :
    expectedCostBps 438 795 438 pBps < 10000 * 795 ↔ pBps < 4491 := by
  rw [fallback_breakeven (by decide) hp]
  omega

/-- Concrete `T` table builder (Wikidata 73: `base = 56677`, `fast = 9227`,
    `penalty = 9227`): breaks even iff `pBps < 8373` (83.73%). -/
theorem tables_full_double_work_breakeven (pBps : Nat) (hp : pBps ≤ 10000) :
    expectedCostBps 9227 56677 9227 pBps < 10000 * 56677 ↔ pBps < 8373 := by
  rw [fallback_breakeven (by decide) hp]
  change pBps * 56677 < 474500000 ↔ pBps < 8373
  constructor
  · intro h
    by_cases hge : 8373 ≤ pBps
    · have hm : 8373 * 56677 ≤ pBps * 56677 := Nat.mul_le_mul_right 56677 hge
      have hbad : 474500000 ≤ 8373 * 56677 := by
        exact Nat.le_of_lt (show 474500000 < 474556521 by decide)
      exact False.elim (Nat.not_lt_of_ge (Nat.le_trans hbad hm) h)
    · exact Nat.lt_of_not_ge hge
  · intro h
    have hm : pBps * 56677 ≤ 8372 * 56677 := Nat.mul_le_mul_right 56677 (Nat.le_of_lt_succ h)
    have hok : 8372 * 56677 < 474500000 := by
      exact show 474499844 < 474500000 by decide
    exact Nat.lt_of_le_of_lt hm hok

/-! ## 5. Zero-Intercept OLS Bias Theorem (`waves/pairing/mean.py`) -/

def sumX (xs : List Nat) : Nat := listSum xs

def sumX2 : List Nat → Nat
  | [] => 0
  | x :: xs => x * x + sumX2 xs

def sumXY (a b : Nat) : List Nat → Nat
  | [] => 0
  | x :: xs => x * (a * x + b) + sumXY a b xs

/-- Exact numerator identity for zero-intercept OLS on affine data `y_i = a * x_i + b`:
    `∑ x_i * y_i = a * (∑ x_i^2) + b * (∑ x_i)`. -/
theorem ols_no_intercept_numerator (a b : Nat) :
    ∀ xs : List Nat, sumXY a b xs = a * sumX2 xs + b * sumX xs
  | [] => by simp [sumXY, sumX2, sumX, listSum]
  | x :: xs => by
      simp only [sumXY, sumX2, sumX, listSum]
      have ih := ols_no_intercept_numerator a b xs
      simp only [sumX] at ih
      have hterm : x * (a * x + b) = a * (x * x) + b * x := by
        rw [Nat.mul_add]
        have h1 : x * (a * x) = a * (x * x) := by
          rw [← Nat.mul_assoc, Nat.mul_comm x a, Nat.mul_assoc]
        have h2 : x * b = b * x := Nat.mul_comm x b
        rw [h1, h2]
      rw [hterm, ih, Nat.mul_add, Nat.mul_add]
      omega

/-- Exact bias direction (cross-multiplied to avoid rounding):
    Fitting `y = a_hat * x` (no intercept) to `y = a * x + b` with `b > 0`
    strictly UNDER-predicts any block `x_pop` below the energy-weighted mean
    `∑ x_i^2 / ∑ x_i`, and OVER-predicts any block above it. -/
theorem ols_no_intercept_underpredicts_small {a b xPop : Nat} {xs : List Nat}
    (hb : 0 < b) (hsmall : xPop * sumX xs < sumX2 xs) :
    xPop * sumXY a b xs < (a * xPop + b) * sumX2 xs := by
  rw [ols_no_intercept_numerator]
  have h1 : xPop * (a * sumX2 xs + b * sumX xs) =
      a * xPop * sumX2 xs + b * (xPop * sumX xs) := by
    rw [Nat.mul_add]
    have ha : xPop * (a * sumX2 xs) = a * xPop * sumX2 xs := by
      rw [← Nat.mul_assoc, Nat.mul_comm xPop a]
    have hbb : xPop * (b * sumX xs) = b * (xPop * sumX xs) := by
      rw [← Nat.mul_assoc, Nat.mul_comm xPop b, Nat.mul_assoc]
    rw [ha, hbb]
  have h2 : (a * xPop + b) * sumX2 xs = a * xPop * sumX2 xs + b * sumX2 xs :=
    Nat.add_mul (a * xPop) b (sumX2 xs)
  rw [h1, h2]
  have hm : b * (xPop * sumX xs) < b * sumX2 xs :=
    Nat.mul_lt_mul_of_pos_left hsmall hb
  omega

theorem ols_no_intercept_overpredicts_large {a b xPop : Nat} {xs : List Nat}
    (hb : 0 < b) (hlarge : sumX2 xs < xPop * sumX xs) :
    (a * xPop + b) * sumX2 xs < xPop * sumXY a b xs := by
  rw [ols_no_intercept_numerator]
  have h1 : xPop * (a * sumX2 xs + b * sumX xs) =
      a * xPop * sumX2 xs + b * (xPop * sumX xs) := by
    rw [Nat.mul_add]
    have ha : xPop * (a * sumX2 xs) = a * xPop * sumX2 xs := by
      rw [← Nat.mul_assoc, Nat.mul_comm xPop a]
    have hbb : xPop * (b * sumX xs) = b * (xPop * sumX xs) := by
      rw [← Nat.mul_assoc, Nat.mul_comm xPop b, Nat.mul_assoc]
    rw [ha, hbb]
  have h2 : (a * xPop + b) * sumX2 xs = a * xPop * sumX2 xs + b * sumX2 xs :=
    Nat.add_mul (a * xPop) b (sumX2 xs)
  rw [h1, h2]
  have hm : b * sumX2 xs < b * (xPop * sumX xs) :=
    Nat.mul_lt_mul_of_pos_left hlarge hb
  omega

/-! ## 6. Exact Working-Set & L2 Eviction Bounds (`lanes/`, `sim/src/model.rs`) -/

def L1D_BYTES : Nat := 64 * 8 * 64       -- 32 KiB
def L2_BYTES  : Nat := 1024 * 4 * 64     -- 256 KiB
def L3_BYTES  : Nat := 20480 * 16 * 64   -- 20 MiB

theorem sim_cache_sizes :
    L1D_BYTES = 32768 ∧ L2_BYTES = 262144 ∧ L3_BYTES = 20971520 := by
  decide

/-- Exact `Tree` size (`lanes/src/tree.rs`): aligned up to 256 bytes. -/
def TREE_RAW_BYTES : Nat :=
  1024 * 4 + 256 + 4356 * 2 + 24 * 4 + 24 * 4 + 258 * 2 + 4 + 4 + 1

def alignUp256 (n : Nat) : Nat := ((n + 255) / 256) * 256

def TREE_BYTES : Nat := alignUp256 TREE_RAW_BYTES
def ROOM_BYTES : Nat := 7 * TREE_BYTES + 18003 * 8

theorem tree_and_room_bytes :
    TREE_RAW_BYTES = 13781 ∧ TREE_BYTES = 13824 ∧ ROOM_BYTES = 240792 := by
  decide

/-- Active working set of a two-block pair during `lanes::two`:
    both symbol arrays + 12 active 4 KiB root tables + both active run lists. -/
def pairActiveBytes (symsA symsB runsA runsB : Nat) : Nat :=
  symsA + symsB + 12 * 4096 + (runsA + runsB) * 8

/-- Even for two typical full Wikidata blocks (107,000 symbols, 806 selector runs),
    the active working set during `lanes::two` exceeds the 256 KiB L2 cache! -/
theorem wikidata_pair_exceeds_l2 :
    L2_BYTES < pairActiveBytes 107000 107000 806 806 := by
  decide

/-- Two allocated `Room` structs alone (481,584 B) are 1.84x L2. -/
theorem two_rooms_exceed_l2 :
    L2_BYTES < 2 * ROOM_BYTES := by
  decide

/-- When running `F` on Block A evicts Block B's symbol array out of L2,
    reading Block B back forces at least `symsB` bytes of extra L3-to-L2 traffic
    beyond a single-block write+read pipeline. -/
def doubleTouchBytes (symsA symsB : Nat) (evictsB : Bool) : Nat :=
  if evictsB then symsA + 2 * symsB else symsA + symsB

theorem eviction_adds_exact_symsB (symsA symsB : Nat) :
    doubleTouchBytes symsA symsB true = doubleTouchBytes symsA symsB false + symsB := by
  simp [doubleTouchBytes]
  omega

/-- L2 residency threshold for holding both symbol arrays plus active root tables:
    requires `symsA + symsB + 49152 + 8 * (runsA + runsB) ≤ 262144`. -/
theorem pair_fits_l2_iff (symsA symsB runsA runsB : Nat) :
    pairActiveBytes symsA symsB runsA runsB ≤ L2_BYTES ↔
      symsA + symsB + 8 * (runsA + runsB) ≤ 212992 := by
  unfold pairActiveBytes L2_BYTES
  omega

/-- For secondary corpora (`text`: ~355k symbols, `cargo`: ~511k symbols),
    even a SINGLE block's symbol array exceeds the 256 KiB L2 cache! -/
theorem secondary_single_block_exceeds_l2 :
    L2_BYTES < 355000 ∧ L2_BYTES < 511000 := by
  decide

/-- `sim/src/model.rs` store-buffer ring invariant:
    `stores.len() = 64 ≥ c.stores = 56`, so the store ring cannot overwrite an
    uncommitted store while `sbuf` caps in-flight stores at 56. -/
theorem sim_store_ring_safe : 56 ≤ 64 := by decide

/-! ## 7. `J-join.md` Additive Accounting & Conversion Rate Audit -/

theorem j_join_sums :
    699 + 795 = 1494 ∧
    314 + 438 + 4 = 756 ∧
    1494 - 756 = 738 ∧
    738 * 185 = 136530 := by
  decide

/-- Effective core frequency implied by `J-join.md`'s `0.0185 ms / 1,000 cycles`
    for x4 Wikidata (4 * 233 = 932 full blocks) across 10 workers:
    `932 / (10 * 0.0185) = 5,037.8 MHz` (> `BUDGET.md`'s measured `4.88–4.90 GHz`!).
    At `4.90 GHz`, `932 / (10 * 4.90) = 19.02 us` (`0.0190 ms / 1,000 cycles`).
    Using `10.3` effective workers (`BUDGET.md` line 6) gives `932 / (10.3 * 4.90) = 18.47 us`
    (`0.0185 ms / 1,000 cycles`), reconciling the two documents! -/
theorem conversion_rate_reconciliation :
    932 * 1000 / (10 * 490) = 190 ∧
    932 * 10000 / (103 * 490) = 184 ∧
    10 * 490 * 185 < 932 * 1000 ∧
    932 * 10000 < 103 * 490 * 185 := by
  decide

/-! ## 8. Executable Reference Checks (`#eval` + `decide`) -/

def samplePair : Nat := pairCost 468 443 104353 109120
def sampleOne  : Nat := 401 * (104353 + 109120)
def sampleIdeal : Nat := (468 * (104353 + 109120)) / 2

#eval (samplePair, sampleOne, sampleIdeal)
#eval pairActiveBytes 104353 109120 806 806
#eval evalPairList 468 443 401 [100000, 3200, 100000, 3200]
#eval evalPairList 468 443 401 [3200, 3200, 100000, 100000]

/-- Concrete witness that sorted pairing strictly beats alternating pairing
    on a Wikidata-like full+tiny block sequence: 88,760,000 vs 48,297,600 (scaled x100)! -/
theorem sorted_beats_alternating_witness :
    evalPairList 468 443 401 [3200, 3200, 100000, 100000] <
      evalPairList 468 443 401 [100000, 3200, 100000, 3200] := by
  decide

/-! ## 9. Axiom Verification (`#print axioms`) -/

#print axioms absDiff_symm
#print axioms pairCost_symm
#print axioms pairCost_imbalance_decomp
#print axioms pairCost_ge_ideal
#print axioms pairCost_tiny_block
#print axioms mean_fit_tiny_block_poison
#print axioms mean_fit_vs_one_lane_breakeven
#print axioms pairing_py_never_loses_to_one
#print axioms pairing_py_strictly_better_if_pos
#print axioms mean_vs_pairing_py_diff
#print axioms pairCost_sorted_le_cross1
#print axioms pairCost_sorted_le_cross2
#print axioms pairCost_sorted_strict_if_gap
#print axioms evalPairList_ge_ideal
#print axioms fallback_breakeven
#print axioms late_penalty_strictly_harder
#print axioms join_full_double_work_breakeven
#print axioms join_stop_rule_fallback_cap
#print axioms huff_full_double_work_breakeven
#print axioms front_full_double_work_breakeven
#print axioms tables_full_double_work_breakeven
#print axioms ols_no_intercept_numerator
#print axioms ols_no_intercept_underpredicts_small
#print axioms ols_no_intercept_overpredicts_large
#print axioms tree_and_room_bytes
#print axioms wikidata_pair_exceeds_l2
#print axioms two_rooms_exceed_l2
#print axioms eviction_adds_exact_symsB
#print axioms pair_fits_l2_iff
#print axioms secondary_single_block_exceeds_l2
#print axioms conversion_rate_reconciliation
#print axioms sorted_beats_alternating_witness

end CfePriceAudit
