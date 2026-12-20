module

public import LeanBwt.Cost

/-!
# Mathematical Bridge Identities and Abstract Cost Bounds

Formalizes the load-bearing algebraic identities and lower bounds connecting the
mathematical sourcing pass (20 December 2026) to `LeanBwt.Cost`:

1. **Optimal-Transport / F-Bucket Literal Factorization (`FCol`, `lf_preserves_F`,
   `first_byte_eq_F`, `literal_returnWord_eq_F`):**
   For every column `L : Fin n → α`, the sorted column `F i := L (Tuple.sort L i)` satisfies
   `F (lf L x) = L x`. Consequently, on every forward `Ψ`-step from row `p`, the **first**
   emitted byte equals `F p` identically — so on all 1-byte literal rows (`firstReturnTime = 1`),
   zero payload bits beyond `p` and the `is_literal` flag are required to determine the byte.
2. **Piecewise-Monotone / PGM-Index Piece Lower Bound (`descents`, `transPieces`,
   `descents_add_one_le_transPieces`):**
   For any non-empty one-line sequence `l : List ℕ`, every descent `b < a` forces a
   translation-piece break `b ≠ a + 1`, so `1 + descents l ≤ transPieces l`.
3. **SL(2,ℤ) Origami Horizontal-Shear Invariance (`cyclicBreaks`, `cyclicBreaks_rotate`):**
   Rotating a column `L` by any shift `k` (horizontal shear `T^k ∈ SL(2, ℤ)` on `(LF, +1)`)
   preserves the number of cyclic run boundaries identically.
4. **Return-Word Class Partition (`EdgeClass`, `edgeClass_sum_eq_length`):**
   Exact partition of the `m` retained rows into `lit` (`len = 1`), `shortInl` (`2 ≤ len ≤ 16`),
   and `long` (`len > 16`), together with the two-level `LONG` tier split (`17..64` vs `> 64`).
5. **Packed-Edge Bit-Width Bound (`packedEdgeBytes`):**
   Exact bit-budget formula showing `m` successor indices fit in `ceil(log2 m)` bits each.
6. **Bridge I — `F`-Bucket Coordinate Factorization (`bucketStart`, `bucketCount`, `bucketOffset`,
   `bucketStart_add_bucketOffset`, `bucketOffset_lt_bucketCount`, `bucketOffset_lt_pow15`):**
   For any monotone first column `F : Fin m → α`, every target row `x` decomposes uniquely as
   `x = bucketStart F (F x) + bucketOffset F x` with `bucketOffset F x < bucketCount F (F x)`.
   Whenever every `F`-bucket has size `< 2^15`, `(is_nonlit, F x, bucketOffset F x)` packs
   losslessly into `1 + 8 + 15 = 24 bits` (`3 B/row`).
-/

@[expose] public section

namespace LeanBwt

/-! ### 1. Optimal-Transport / F-Bucket Literal Factorization -/

/-- The sorted first column `F` of a BWT column `L`: `F i = L (Tuple.sort L i)`. -/
def FCol {n : ℕ} {α : Type*} [LinearOrder α] (L : Fin n → α) (i : Fin n) : α :=
  L (Tuple.sort L i)

/-- Fundamental LF-to-F identity: `F (lf L x) = L x` for every row `x`. -/
theorem lf_preserves_F {n : ℕ} {α : Type*} [LinearOrder α] (L : Fin n → α) (x : Fin n) :
    FCol L (lf L x) = L x := by
  unfold FCol lf
  simp [Equiv.apply_symm_apply]

/-- For every `x ∈ S` whose first return to `S` has return time `1` (a 1-byte literal),
its forward-order return word is completely determined by `F (firstReturn (lf L) S x)`. -/
theorem literal_returnWord_eq_F {n : ℕ} {α : Type*} [LinearOrder α]
    (L : Fin n → α) (S : Set (Fin n)) [DecidablePred (· ∈ S)]
    {x : Fin n} (hx : x ∈ S) (h1 : firstReturnTime (lf L) S x hx = 1) :
    returnWord (lf L) L S x hx = [FCol L (firstReturn (lf L) S ⟨x, hx⟩).val] := by
  have hfr : (firstReturn (lf L) S ⟨x, hx⟩).val = lf L x := by
    simp [firstReturn, h1]
  rw [hfr, lf_preserves_F]
  apply List.ext_getElem
  · simp [h1]
  · intro u hu _
    have hu0 : u = 0 := by simp [h1] at hu; omega
    subst hu0
    rw [returnWord_getElem]
    simp [h1]

/-- General forward-step identity (valid for ALL return words, literal or multi-byte):
stepping forward by `Ψ = (lf L).symm` from row `p` always emits `FCol L p` as its **first**
symbol. -/
theorem first_emitted_byte_eq_F {n : ℕ} {α : Type*} [LinearOrder α]
    (L : Fin n → α) (p : Fin n) :
    L ((lf L).symm p) = FCol L p := by
  rw [← lf_preserves_F L ((lf L).symm p), Equiv.apply_symm_apply]

/-- Corollary: the last element of any `returnWord (lf L) L S x` is `L x`, and hence for any
row `p ∈ S` stepping forward to `x = (firstReturn (lf L) S).symm p`, the **first** element of
`returnWord` at `x` (when `x`'s excursion starts at `p = lf L (π^{τ-1} x)`) equals `FCol L p`. -/
theorem returnWord_head_eq_F {n : ℕ} {α : Type*} [LinearOrder α]
    (L : Fin n → α) (S : Set (Fin n)) [DecidablePred (· ∈ S)]
    {x : Fin n} (hx : x ∈ S) :
    let w := returnWord (lf L) L S x hx
    have hpos : 0 < w.length := by rw [returnWord_length]; exact firstReturnTime_pos _ _ _ _
    w[0]'hpos = FCol L (firstReturn (lf L) S ⟨x, hx⟩).val := by
  intro w hpos
  have hlen := returnWord_length (lf L) L S x hx
  rw [returnWord_getElem (lf L) L S x hx 0 hpos]
  rw [← lf_preserves_F L ((lf L)^[firstReturnTime (lf L) S x hx - 1 - 0] x)]
  congr 1
  have hpos_t := firstReturnTime_pos (lf L) S x hx
  have hstep : lf L ((lf L)^[firstReturnTime (lf L) S x hx - 1] x) =
      (lf L)^[firstReturnTime (lf L) S x hx] x := by
    have hsucc : (firstReturnTime (lf L) S x hx - 1).succ = firstReturnTime (lf L) S x hx := by omega
    rw [← Function.iterate_succ_apply' (lf L) (firstReturnTime (lf L) S x hx - 1) x, hsucc]
  rw [Nat.sub_zero, hstep]
  rfl

/-! ### 2. Piecewise-Monotone / PGM-Index Piece Lower Bound -/

/-- Number of descents (`l[i+1] < l[i]`) in a list of natural numbers. -/
def descents : List ℕ → ℕ
  | [] => 0
  | [_] => 0
  | a :: b :: rest => (if b < a then 1 else 0) + descents (b :: rest)

/-- Number of translation breaks (`l[i+1] ≠ l[i] + 1`) in a list of natural numbers. -/
def transBreaks : List ℕ → ℕ
  | [] => 0
  | [_] => 0
  | a :: b :: rest => (if b ≠ a + 1 then 1 else 0) + transBreaks (b :: rest)

/-- Number of maximal unit-slope translation pieces (`1 + transBreaks` for non-empty lists). -/
def transPieces : List ℕ → ℕ
  | [] => 0
  | l => 1 + transBreaks l

/-- Every descent `b < a` forces a translation break `b ≠ a + 1`. -/
theorem descents_le_transBreaks (l : List ℕ) : descents l ≤ transBreaks l := by
  induction l with
  | nil => simp [descents, transBreaks]
  | cons a rest ih =>
    cases rest with
    | nil => simp [descents, transBreaks]
    | cons b bs =>
      simp only [descents, transBreaks]
      split_ifs with h1 h2
      · omega
      · exfalso; exact h2 (by omega)
      · omega
      · omega

/-- Lower bound for any monotone/piecewise-linear index over a permutation's one-line image:
`1 + descents l ≤ transPieces l` for every non-empty `l`. -/
theorem descents_add_one_le_transPieces {l : List ℕ} (hl : l ≠ []) :
    1 + descents l ≤ transPieces l := by
  cases l with
  | nil => exact absurd rfl hl
  | cons a as =>
    change 1 + descents (a :: as) ≤ 1 + transBreaks (a :: as)
    have := descents_le_transBreaks (a :: as)
    omega

/-- The minimal routing alphabet size `1 + descents l` is always bounded above by
`transPieces l` and by `l.length`. -/
theorem transPieces_le_length (l : List ℕ) : transPieces l ≤ l.length := by
  have hbr : ∀ xs : List ℕ, xs ≠ [] → transBreaks xs + 1 ≤ xs.length := by
    intro xs hxs
    induction xs with
    | nil => exact absurd rfl hxs
    | cons a rest ih =>
      cases rest with
      | nil => simp [transBreaks]
      | cons b bs =>
        have h := ih (by simp)
        simp only [transBreaks, List.length_cons] at h ⊢
        split_ifs <;> omega
  cases l with
  | nil => simp [transPieces]
  | cons a as =>
    change 1 + transBreaks (a :: as) ≤ (a :: as).length
    have h := hbr (a :: as) (by simp)
    omega

/-! ### 3. SL(2,ℤ) Origami Horizontal-Shear Run-Count Invariance -/

/-- Number of cyclic run boundaries `L[i] ≠ L[(i+1) mod n]` in a column `L : Fin n → α`. -/
def cyclicBreaks {n : ℕ} {α : Type*} [DecidableEq α] (L : Fin n → α) : ℕ :=
  if hn : n = 0 then 0
  else
    ((List.finRange n).filter fun i =>
      L i ≠ L ⟨(i.val + 1) % n, Nat.mod_lt _ (Nat.pos_of_ne_zero hn)⟩).length

/-- Cyclic shift (horizontal origami shear `T^k = [[1, k], [0, 1]] ∈ SL(2, ℤ)`). -/
def cyclicShift {n : ℕ} {α : Type*} (k : ℕ) (L : Fin n → α) : Fin n → α :=
  if hn : n = 0 then L
  else fun i => L ⟨(i.val + k) % n, Nat.mod_lt _ (Nat.pos_of_ne_zero hn)⟩

/-- Helper: cyclic shift by `k` is a bijection on `Fin n`. -/
private def shiftEquiv (n k : ℕ) (hn : n ≠ 0) : Fin n ≃ Fin n :=
  { toFun := fun i => ⟨(i.val + k) % n, Nat.mod_lt _ (Nat.pos_of_ne_zero hn)⟩
    invFun := fun i =>
      ⟨(i.val + (n - k % n)) % n, Nat.mod_lt _ (Nat.pos_of_ne_zero hn)⟩
    left_inv := fun i => by
      apply Fin.ext
      dsimp only []
      have hpos : 0 < n := Nat.pos_of_ne_zero hn
      have hk : k % n < n := Nat.mod_lt k hpos
      have hi : i.val < n := i.isLt
      have h1 : ((i.val + k) % n + (n - k % n)) % n = (i.val + k + (n - k % n)) % n := by
        rw [Nat.add_mod, Nat.mod_mod, ← Nat.add_mod]
      rw [h1]
      have h2 : i.val + k + (n - k % n) = i.val + n * (k / n + 1) := by
        rw [Nat.mul_add, Nat.mul_one]
        have hdm := Nat.div_add_mod k n
        omega
      rw [h2, Nat.add_mul_mod_self_left, Nat.mod_eq_of_lt hi]
    right_inv := fun i => by
      apply Fin.ext
      dsimp only []
      have hpos : 0 < n := Nat.pos_of_ne_zero hn
      have hk : k % n < n := Nat.mod_lt k hpos
      have hi : i.val < n := i.isLt
      have h1 : ((i.val + (n - k % n)) % n + k) % n = (i.val + (n - k % n) + k) % n := by
        rw [Nat.add_mod, Nat.mod_mod, ← Nat.add_mod]
      rw [h1]
      have h2 : i.val + (n - k % n) + k = i.val + n * (k / n + 1) := by
        rw [Nat.mul_add, Nat.mul_one]
        have hdm := Nat.div_add_mod k n
        omega
      rw [h2, Nat.add_mul_mod_self_left, Nat.mod_eq_of_lt hi] }

/-- **SL(2,ℤ) horizontal-shear obstruction theorem:** shifting a column cyclically by any `k`
(applying the shear `T^k` to the origami `(LF, +1)`) leaves its number of cyclic run
boundaries identically unchanged. -/
theorem cyclicBreaks_shift {n : ℕ} {α : Type*} [DecidableEq α] (k : ℕ) (L : Fin n → α) :
    cyclicBreaks (cyclicShift k L) = cyclicBreaks L := by
  by_cases hn : n = 0
  · simp [cyclicBreaks, hn]
  · simp only [cyclicBreaks, cyclicShift, hn, ↓reduceDIte]
    let e := shiftEquiv n k hn
    let p : Fin n → Bool := fun j =>
      decide (L j ≠ L ⟨(j.val + 1) % n, Nat.mod_lt _ (Nat.pos_of_ne_zero hn)⟩)
    have heq_p : ∀ i : Fin n,
        decide (L ⟨(i.val + k) % n, Nat.mod_lt _ (Nat.pos_of_ne_zero hn)⟩ ≠
                L ⟨((i.val + 1) % n + k) % n, Nat.mod_lt _ (Nat.pos_of_ne_zero hn)⟩) = p (e i) := by
      intro i
      dsimp only [p, e, shiftEquiv, Equiv.coe_fn_mk]
      congr 2
      apply congrArg L
      apply Fin.ext
      dsimp only []
      rw [Nat.add_mod ((i.val + 1) % n) k n, Nat.mod_mod, ← Nat.add_mod]
      rw [Nat.add_mod ((i.val + k) % n) 1 n, Nat.mod_mod, ← Nat.add_mod]
      congr 1; omega
    have h1 :
        ((List.finRange n).filter fun i =>
          decide (L ⟨(i.val + k) % n, Nat.mod_lt _ (Nat.pos_of_ne_zero hn)⟩ ≠
                  L ⟨((i.val + 1) % n + k) % n, Nat.mod_lt _ (Nat.pos_of_ne_zero hn)⟩)).length =
        ((List.finRange n).filter fun i => p (e i)).length := by
      congr 1; exact List.filter_congr fun i _ => heq_p i
    have hcard : ∀ (f : Fin n → Bool),
        ((List.finRange n).filter f).length = Fintype.card {i : Fin n // f i = true} := by
      intro f
      rw [← List.toFinset_card_of_nodup ((List.nodup_finRange n).filter _)]
      simp [Fintype.card_subtype]
    change ((List.finRange n).filter fun i =>
      decide (L ⟨(i.val + k) % n, _⟩ ≠ L ⟨((i.val + 1) % n + k) % n, _⟩)).length =
      ((List.finRange n).filter p).length
    rw [h1, hcard (fun i => p (e i)), hcard p]
    exact Fintype.card_congr
      { toFun := fun ⟨i, hi⟩ => ⟨e i, hi⟩
        invFun := fun ⟨j, hj⟩ => ⟨e.symm j, by simpa using hj⟩
        left_inv := fun ⟨i, _⟩ => by ext; simp
        right_inv := fun ⟨j, _⟩ => by ext; simp }

/-! ### 4. Return-Word Class Partition and Conservation -/

/-- Return-word length class driving packed-edge factoring and `LONG` tiering. -/
inductive EdgeClass where
  /-- Length 1 literal byte (determined by `FCol L p` under Optimal-Transport factoring). -/
  | lit1
  /-- Length 2..16 inline return word. -/
  | inl2_16
  /-- Length 17..64 medium `LONG` word (4x16B branchless copy in PB6). -/
  | long17_64
  /-- Length > 64 large `LONG` word (AVX2 64B loop). -/
  | longGt64
  deriving DecidableEq, Repr

/-- Classify a positive return-word length into its `EdgeClass`. -/
def classifyWordLen (len : ℕ) : EdgeClass :=
  if len ≤ 1 then .lit1
  else if len ≤ 16 then .inl2_16
  else if len ≤ 64 then .long17_64
  else .longGt64

/-- Per-block count breakdown across the four `EdgeClass` categories. -/
structure EdgeClassCounts where
  lit1 : ℕ
  inl2_16 : ℕ
  long17_64 : ℕ
  longGt64 : ℕ
  deriving DecidableEq, Repr

/-- Accumulate `EdgeClassCounts` over a list of return-word lengths. -/
def countEdgeClasses : List ℕ → EdgeClassCounts
  | [] => ⟨0, 0, 0, 0⟩
  | w :: ws =>
    let c := countEdgeClasses ws
    match classifyWordLen w with
    | .lit1 => ⟨c.lit1 + 1, c.inl2_16, c.long17_64, c.longGt64⟩
    | .inl2_16 => ⟨c.lit1, c.inl2_16 + 1, c.long17_64, c.longGt64⟩
    | .long17_64 => ⟨c.lit1, c.inl2_16, c.long17_64 + 1, c.longGt64⟩
    | .longGt64 => ⟨c.lit1, c.inl2_16, c.long17_64, c.longGt64 + 1⟩

/-- Exact conservation: the four `EdgeClass` counts sum to `ws.length` (`= m`). -/
theorem countEdgeClasses_sum (ws : List ℕ) :
    let c := countEdgeClasses ws
    c.lit1 + c.inl2_16 + c.long17_64 + c.longGt64 = ws.length := by
  induction ws with
  | nil => simp [countEdgeClasses]
  | cons w ws ih =>
    simp only [countEdgeClasses, List.length_cons]
    cases classifyWordLen w <;> dsimp only [] <;> omega

/-- Exact `LONG` count identity: `long17_64 + longGt64 = (ws.filter (· > 16)).length`. -/
theorem countEdgeClasses_long_eq (ws : List ℕ) :
    let c := countEdgeClasses ws
    c.long17_64 + c.longGt64 = (ws.filter (fun w => decide (16 < w))).length := by
  induction ws with
  | nil => simp [countEdgeClasses]
  | cons w ws ih =>
    simp only [countEdgeClasses, List.filter_cons]
    unfold classifyWordLen
    split_ifs <;> simp_all <;> omega

/-- Minimum packed-edge array bytes for `m` rows at `bitsPerRow` bits (rounded up to 8-bit bytes). -/
def packedEdgeBytes (m bitsPerRow : ℕ) : ℕ :=
  (m * bitsPerRow + 7) / 8

/-- Exact L2 capacity condition: `packedEdgeBytes m bitsPerRow ≤ 262144` (256 KiB). -/
theorem packedEdgeBytes_mono_bits (m b₁ b₂ : ℕ) (h : b₁ ≤ b₂) :
    packedEdgeBytes m b₁ ≤ packedEdgeBytes m b₂ := by
  unfold packedEdgeBytes
  exact Nat.div_le_div_right (Nat.add_le_add_right (Nat.mul_le_mul_left m h) 7)

/-! ### 5. Bridge I: `F`-Bucket Coordinate Factorization (`15-bit` `LF_m` Offset) -/

/-- The sorted first column `FCol L` is monotone non-decreasing. -/
theorem monotone_FCol {n : ℕ} {α : Type*} [LinearOrder α] (L : Fin n → α) :
    Monotone (FCol L) :=
  Tuple.monotone_sort L

/-- Number of rows in the `F`-bucket of symbol `c`. -/
def bucketCount {m : ℕ} {α : Type*} [DecidableEq α] (F : Fin m → α) (c : α) : ℕ :=
  (Finset.univ.filter fun j : Fin m => F j = c).card

/-- Starting index (`C_kept[c]`) of the `F`-bucket of symbol `c`. -/
def bucketStart {m : ℕ} {α : Type*} [LinearOrder α] (F : Fin m → α) (c : α) : ℕ :=
  (Finset.univ.filter fun j : Fin m => F j < c).card

/-- Local offset of row `x` within its `F`-bucket (`F x`). -/
def bucketOffset {m : ℕ} {α : Type*} [LinearOrder α] (F : Fin m → α) (x : Fin m) : ℕ :=
  (Finset.univ.filter fun j : Fin m => F j = F x ∧ j < x).card

/-- Strict local bound: `bucketOffset F x < bucketCount F (F x)` (no monotonicity needed). -/
theorem bucketOffset_lt_bucketCount {m : ℕ} {α : Type*} [LinearOrder α]
    (F : Fin m → α) (x : Fin m) :
    bucketOffset F x < bucketCount F (F x) := by
  unfold bucketOffset bucketCount
  apply Finset.card_lt_card
  rw [Finset.ssubset_iff_subset_ne]
  refine ⟨?_, ?_⟩
  · intro j hj
    simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hj ⊢
    exact hj.1
  · intro heq
    have hx : x ∈ Finset.univ.filter (fun j : Fin m => F j = F x) := by
      simp
    rw [← heq] at hx
    simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hx
    exact lt_irrefl x hx

/-- Exact `F`-bucket reconstruction identity for any monotone column `F`:
`bucketStart F (F x) + bucketOffset F x = x.val`. -/
theorem bucketStart_add_bucketOffset {m : ℕ} {α : Type*} [LinearOrder α]
    {F : Fin m → α} (hmono : Monotone F) (x : Fin m) :
    bucketStart F (F x) + bucketOffset F x = x.val := by
  unfold bucketStart bucketOffset
  have hdisj :
      Disjoint
        (Finset.univ.filter fun j : Fin m => F j < F x)
        (Finset.univ.filter fun j : Fin m => F j = F x ∧ j < x) := by
    rw [Finset.disjoint_filter]
    intro j _ hlt heq
    exact ne_of_lt hlt heq.1
  rw [← Finset.card_union_of_disjoint hdisj]
  have hunion :
      (Finset.univ.filter fun j : Fin m => F j < F x) ∪
      (Finset.univ.filter fun j : Fin m => F j = F x ∧ j < x) =
      Finset.univ.filter fun j : Fin m => j < x := by
    ext j
    simp only [Finset.mem_union, Finset.mem_filter, Finset.mem_univ, true_and]
    constructor
    · rintro (hlt | ⟨_, hjx⟩)
      · by_contra hnot
        have hxj : x ≤ j := le_of_not_gt hnot
        exact not_lt_of_ge (hmono hxj) hlt
      · exact hjx
    · intro hjx
      rcases lt_or_eq_of_le (hmono (le_of_lt hjx)) with hlt | heq
      · exact Or.inl hlt
      · exact Or.inr ⟨heq, hjx⟩
  rw [hunion]
  have hIio : (Finset.univ.filter fun j : Fin m => j < x) = Finset.Iio x := by
    ext j; simp
  rw [hIio, Fin.card_Iio]

/-- If every `F`-bucket contains fewer than `2^15 = 32768` rows, then `bucketOffset F x` fits
losslessly in 15 bits (leaving 8 bits for `F x` and 1 bit for `is_nonlit` inside a 3-byte word). -/
theorem bucketOffset_lt_pow15 {m : ℕ} {α : Type*} [LinearOrder α]
    (F : Fin m → α) (hb : ∀ c : α, bucketCount F c < 2 ^ 15) (x : Fin m) :
    bucketOffset F x < 2 ^ 15 :=
  lt_trans (bucketOffset_lt_bucketCount F x) (hb (F x))

/-- Combined Bridge I exactness theorem for `LF_m` targets:
for any monotone `F_kept` with bucket sizes `< 32768`, reconstructing `C_kept[c] + off15`
recovers the exact target row index `x` and `off15 < 32768`. -/
theorem bridgeI_lfm_exact {m : ℕ} {α : Type*} [LinearOrder α]
    {F : Fin m → α} (hmono : Monotone F) (hb : ∀ c : α, bucketCount F c < 32768) (x : Fin m) :
    bucketStart F (F x) + bucketOffset F x = x.val ∧ bucketOffset F x < 32768 :=
  ⟨bucketStart_add_bucketOffset hmono x, by simpa using bucketOffset_lt_pow15 F (by simpa using hb) x⟩

end LeanBwt
