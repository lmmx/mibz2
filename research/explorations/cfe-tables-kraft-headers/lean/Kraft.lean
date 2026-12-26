/-!
# Kraft completeness, canonical Huffman prefix-freeness, and `cut` soundness

Pure core Lean 4 formalization of canonical Huffman range construction in:
- `src/huff.rs` (`Huff::build_into`, `Huff::symbol`)
- `research/explorations/compressed-front-end/tables/src/slow.rs` (`Ranges::new`, `Ranges::first`)
- `research/explorations/compressed-front-end/tables/src/fast.rs` (`build`, `cut`)
- `research/explorations/compressed-front-end/lanes/src/tree.rs` (`Tree::canon`, `Tree::walk`)
-/

namespace CfeTables.Kraft

def MAX_LEN : Nat := 20
def ROOT_BITS : Nat := 10
def MAX_ALPHA : Nat := 258
def SPACE : Nat := 2 ^ MAX_LEN

/-- Canonical `(places, code)` state after processing lengths `1..=l`, matching
    `fast.rs` lines 409-416 (`at[l] = old_places`, `past[l+1] = new_code`). -/
def canonStep (counts : Nat → Nat) (st : Nat × Nat) (l : Nat) : Nat × Nat :=
  (st.1 + counts l, 2 * st.2 + counts l)

def canonAt (counts : Nat → Nat) : Nat → Nat × Nat
  | 0 => (0, 0)
  | l + 1 => canonStep counts (canonAt counts l) (l + 1)

/-- `past` value at index `l + 1`: the first canonical code slot past all codes of length `<= l`. -/
def pastNext (counts : Nat → Nat) (l : Nat) : Nat := (canonAt counts l).2

/-- `at` value at index `l`: the total count of codes strictly shorter than `l`. -/
def atLen (counts : Nat → Nat) (l : Nat) : Nat := (canonAt counts (l - 1)).1

/-- Exact scaled Kraft sum over lengths `1..=l`, multiplied by `2^L` (no rationals needed). -/
def kraftScaled (counts : Nat → Nat) (L : Nat) : Nat → Nat
  | 0 => 0
  | l + 1 => kraftScaled counts L l + counts (l + 1) * 2 ^ (L - (l + 1))

/-- Exact invariant: `pastNext counts l * 2^(L - l)` equals the scaled Kraft sum up to `l`. -/
theorem pastNext_mul_eq_kraftScaled (counts : Nat → Nat) (L l : Nat) (h : l ≤ L) :
    pastNext counts l * 2 ^ (L - l) = kraftScaled counts L l := by
  induction l with
  | zero =>
    simp [pastNext, canonAt, kraftScaled]
  | succ k ih =>
    have hk : k ≤ L := Nat.le_of_succ_le h
    have hpow : 2 * 2 ^ (L - (k + 1)) = 2 ^ (L - k) := by
      have : L - k = (L - (k + 1)) + 1 := by omega
      rw [this, Nat.pow_succ, Nat.mul_comm]
    calc
      pastNext counts (k + 1) * 2 ^ (L - (k + 1))
          = (2 * pastNext counts k + counts (k + 1)) * 2 ^ (L - (k + 1)) := by
              simp [pastNext, canonAt, canonStep]
      _ = pastNext counts k * (2 * 2 ^ (L - (k + 1))) + counts (k + 1) * 2 ^ (L - (k + 1)) := by
              rw [Nat.add_mul, Nat.mul_assoc, Nat.mul_left_comm]
      _ = pastNext counts k * 2 ^ (L - k) + counts (k + 1) * 2 ^ (L - (k + 1)) := by
              rw [hpow]
      _ = kraftScaled counts L k + counts (k + 1) * 2 ^ (L - (k + 1)) := by
              rw [ih hk]
      _ = kraftScaled counts L (k + 1) := by
              simp [kraftScaled]

/-- Non-oversubscription at length `l` is equivalent to the scaled Kraft inequality up to `l`. -/
theorem non_oversubscribed_iff_kraft (counts : Nat → Nat) (L l : Nat) (h : l ≤ L) :
    pastNext counts l ≤ 2 ^ l ↔ kraftScaled counts L l ≤ 2 ^ L := by
  rw [← pastNext_mul_eq_kraftScaled counts L l h]
  have hpos : 0 < 2 ^ (L - l) := Nat.pow_pos (by decide)
  have hpow : 2 ^ l * 2 ^ (L - l) = 2 ^ L := by
    rw [← Nat.pow_add]
    have : l + (L - l) = L := by omega
    rw [this]
  rw [← hpow]
  exact ⟨fun hle => Nat.mul_le_mul_right _ hle, fun hle => Nat.le_of_mul_le_mul_right hle hpos⟩

/-- Kraft completeness at `MAX_LEN` is equivalent to `pastNext counts MAX_LEN = 2^MAX_LEN`. -/
theorem kraft_complete_iff_past_eq (counts : Nat → Nat) :
    pastNext counts MAX_LEN = 2 ^ MAX_LEN ↔ kraftScaled counts MAX_LEN MAX_LEN = 2 ^ MAX_LEN := by
  have h := pastNext_mul_eq_kraftScaled counts MAX_LEN MAX_LEN (Nat.le_refl _)
  simp at h
  rw [← h]

/-- Exact monotonicity of the scaled root interval: a prefix of `k` bits cannot exceed
    any longer `l`-bit code assigned after it. -/
theorem pastNext_monotone_shifted (counts : Nat → Nat) (k l : Nat) (hkl : k ≤ l) :
    pastNext counts k * 2 ^ (l - k) ≤ pastNext counts l := by
  induction l with
  | zero =>
    have : k = 0 := by omega
    subst this
    simp
  | succ m ih =>
    by_cases hkm : k = m + 1
    · subst hkm
      simp
    · have hk_le_m : k ≤ m := by omega
      have hpow : 2 ^ (m + 1 - k) = 2 ^ (m - k) * 2 := by
        have : m + 1 - k = (m - k) + 1 := by omega
        rw [this, Nat.pow_succ]
      calc
        pastNext counts k * 2 ^ (m + 1 - k)
            = (pastNext counts k * 2 ^ (m - k)) * 2 := by
                rw [hpow, Nat.mul_assoc]
        _ ≤ pastNext counts m * 2 := Nat.mul_le_mul_right 2 (ih hk_le_m)
        _ ≤ 2 * pastNext counts m + counts (m + 1) := by omega
        _ = pastNext counts (m + 1) := by simp [pastNext, canonAt, canonStep]

/-- Canonical range `[firstCode, lastCode)` of length `l` (for `l ≥ 1`). -/
def firstCode (counts : Nat → Nat) (l : Nat) : Nat := 2 * pastNext counts (l - 1)
def endCode (counts : Nat → Nat) (l : Nat) : Nat := pastNext counts l

/-- Prefix-freeness: if `c1` is a canonical code of length `l1` and `c2` is a canonical code
    of length `l2` with `l1 < l2`, then `c1` is never a prefix of `c2`. -/
theorem canonical_prefix_free (counts : Nat → Nat) (l1 l2 c1 c2 : Nat)
    (hlt : l1 < l2)
    (h1 : c1 < endCode counts l1)
    (h2 : firstCode counts l2 ≤ c2) :
    c1 < c2 / 2 ^ (l2 - l1) := by
  have hle : l1 ≤ l2 - 1 := by omega
  have hmono := pastNext_monotone_shifted counts l1 (l2 - 1) hle
  have hstep : (c1 + 1) * 2 ^ (l2 - l1) ≤ firstCode counts l2 := by
    have hpow : 2 ^ (l2 - l1) = 2 ^ (l2 - 1 - l1) * 2 := by
      have : l2 - l1 = (l2 - 1 - l1) + 1 := by omega
      rw [this, Nat.pow_succ]
    calc
      (c1 + 1) * 2 ^ (l2 - l1)
          ≤ endCode counts l1 * 2 ^ (l2 - l1) := Nat.mul_le_mul_right _ (by omega)
      _ = (pastNext counts l1 * 2 ^ (l2 - 1 - l1)) * 2 := by
            simp only [endCode]; rw [hpow, Nat.mul_assoc]
      _ ≤ pastNext counts (l2 - 1) * 2 := Nat.mul_le_mul_right 2 hmono
      _ = firstCode counts l2 := by simp [firstCode]; omega
  have hmul : (c1 + 1) * 2 ^ (l2 - l1) ≤ c2 := Nat.le_trans hstep h2
  have hpos : 0 < 2 ^ (l2 - l1) := Nat.pow_pos (by decide)
  have : c1 + 1 ≤ c2 / 2 ^ (l2 - l1) := (Nat.le_div_iff_mul_le hpos).mpr hmul
  omega

/-- Distinct canonical codes of the same length `l` are trivially distinct prefixes. -/
theorem canonical_same_len_disjoint (c1 c2 : Nat) (hne : c1 ≠ c2) :
    c1 / 2 ^ 0 ≠ c2 / 2 ^ 0 := by
  simpa using hne

/-- `cut` state matching `fast.rs::cut` lines 182-189: caps each length's count so
    `2 * code + n ≤ 2^l`. -/
def cutStep (counts : Nat → Nat) (st : Nat × Nat) (l : Nat) : Nat × Nat :=
  let n := Nat.min (counts l) (2 ^ l - 2 * st.2)
  (st.1 + n, 2 * st.2 + n)

def cutAt (counts : Nat → Nat) : Nat → Nat × Nat
  | 0 => (0, 0)
  | l + 1 => cutStep counts (cutAt counts l) (l + 1)

def cutCount (counts : Nat → Nat) (l : Nat) : Nat :=
  if l = 0 then 0 else Nat.min (counts l) (2 ^ l - 2 * (cutAt counts (l - 1)).2)

def cutPast (counts : Nat → Nat) (l : Nat) : Nat := (cutAt counts l).2

/-- `cutAt` matches `canonAt` run on `cutCount`. -/
theorem cutAt_eq_canonAt_cutCount (counts : Nat → Nat) (l : Nat) :
    cutAt counts l = canonAt (cutCount counts) l := by
  induction l with
  | zero => rfl
  | succ k ih =>
    simp [cutAt, canonAt, cutStep, canonStep, cutCount, ih]

/-- `cut` ALWAYS produces a non-oversubscribed code table: `cutPast counts l ≤ 2^l` for every `l`. -/
theorem cut_never_oversubscribed (counts : Nat → Nat) (l : Nat) :
    cutPast counts l ≤ 2 ^ l := by
  induction l with
  | zero =>
    simp [cutPast, cutAt]
  | succ k ih =>
    simp only [cutPast, cutAt, cutStep]
    have hmul : 2 * (cutAt counts k).2 ≤ 2 ^ (k + 1) := by
      rw [Nat.pow_succ]
      simp only [cutPast] at ih
      omega
    have hmin : Nat.min (counts (k + 1)) (2 ^ (k + 1) - 2 * (cutAt counts k).2)
        ≤ 2 ^ (k + 1) - 2 * (cutAt counts k).2 := Nat.min_le_right _ _
    omega

/-- Once `cut` saturates a length `k` (`cutPast counts k = 2^k`), every subsequent
    length `l > k` is completely saturated (`cutPast counts l = 2^l`) and gets `cutCount = 0`. -/
theorem cut_saturates_suffix (counts : Nat → Nat) (k l : Nat)
    (hsat : cutPast counts k = 2 ^ k) (hlt : k < l) :
    cutPast counts l = 2 ^ l ∧ cutCount counts l = 0 := by
  induction l with
  | zero => omega
  | succ m ih =>
    by_cases hkm : k = m
    · subst hkm
      have hm : 2 * (cutAt counts k).2 = 2 ^ (k + 1) := by
        simp only [cutPast] at hsat
        rw [hsat, Nat.pow_succ]; omega
      constructor
      · simp [cutPast, cutAt, cutStep, hm]
      · simp [cutCount, hm]
    · have hk_lt_m : k < m := by omega
      have hsat_m := (ih hk_lt_m).1
      have hm : 2 * (cutAt counts m).2 = 2 ^ (m + 1) := by
        simp only [cutPast] at hsat_m
        rw [hsat_m, Nat.pow_succ]; omega
      constructor
      · simp [cutPast, cutAt, cutStep, hm]
      · simp [cutCount, hm]

/-- Shipped `(rawCode, clampedNextStart)` state after processing lengths `1..=l`,
    matching `slow.rs::Ranges::new` lines 23-38 and `src/huff.rs` lines 533-541 & 634-652:
    `rawCode = 2 * prevRaw + counts l`,
    `hi + 1 = min rawCode (2^l)`,
    `clampedNextStart = 2 * max prevStart (min rawCode (2^l))`.
    Note `clampedNextStart` is the `a` value for length `l + 1`. -/
def shippedStep (counts : Nat → Nat) (st : Nat × Nat) (l : Nat) : Nat × Nat :=
  let raw := 2 * st.1 + counts l
  let nextA := 2 * Nat.max st.2 (Nat.min raw (2 ^ l))
  (raw, nextA)

def shippedAt (counts : Nat → Nat) : Nat → Nat × Nat
  | 0 => (0, 0)
  | l + 1 => shippedStep counts (shippedAt counts l) (l + 1)

/-- Exact invariant relating shipped `(raw, nextA)` to `cutPast`:
    1. `nextA = 2 * cutPast l`
    2. `raw = pastNext counts l`
    3. `min raw (2^l) = cutPast l` (so the shipped clamped upper bound `hi + 1` ALWAYS equals
       `cutPast l`, even for over-subscribed sets!). -/
theorem shipped_eq_cut (counts : Nat → Nat) (l : Nat) :
    (shippedAt counts l).1 = pastNext counts l ∧
    Nat.min (shippedAt counts l).1 (2 ^ l) = cutPast counts l ∧
    (shippedAt counts l).2 = 2 * cutPast counts l := by
  induction l with
  | zero =>
    simp [shippedAt, pastNext, canonAt, cutPast, cutAt]
  | succ k ih =>
    rcases ih with ⟨hraw, hmin, ha⟩
    have hraw_succ : (shippedAt counts (k + 1)).1 = pastNext counts (k + 1) := by
      simp [shippedAt, shippedStep, canonAt, canonStep, pastNext, hraw]
    have hcut_le : cutPast counts k ≤ 2 ^ k := cut_never_oversubscribed counts k
    have hstep_min :
        Nat.min (2 * pastNext counts k + counts (k + 1)) (2 ^ (k + 1)) =
        cutPast counts (k + 1) := by
      simp only [cutPast, cutAt, cutStep]
      have hpow : 2 ^ (k + 1) = 2 * 2 ^ k := by rw [Nat.pow_succ, Nat.mul_comm]
      by_cases hfull : pastNext counts k ≤ 2 ^ k
      · have hcp : (cutAt counts k).2 = pastNext counts k := by
          have hm : Nat.min (pastNext counts k) (2 ^ k) = (cutAt counts k).2 := by
            simpa [cutPast, hraw] using hmin
          simp only [Nat.min_def, hfull, ↓reduceIte] at hm
          exact hm.symm
        rw [hcp]
        simp only [Nat.min_def]
        split <;> split <;> omega
      · have hcp : (cutAt counts k).2 = 2 ^ k := by
          have hm : Nat.min (pastNext counts k) (2 ^ k) = (cutAt counts k).2 := by
            simpa [cutPast, hraw] using hmin
          simp only [Nat.min_def, hfull, ↓reduceIte] at hm
          exact hm.symm
        rw [hcp]
        simp only [Nat.min_def]
        split <;> split <;> omega
    have hmin_succ :
        Nat.min (shippedAt counts (k + 1)).1 (2 ^ (k + 1)) = cutPast counts (k + 1) := by
      rw [hraw_succ]
      simpa [pastNext, canonAt, canonStep] using hstep_min
    have hcut_mono : 2 * cutPast counts k ≤ cutPast counts (k + 1) := by
      simp only [cutPast, cutAt, cutStep]
      omega
    have ha_succ : (shippedAt counts (k + 1)).2 = 2 * cutPast counts (k + 1) := by
      have hmin' : Nat.min (2 * (shippedAt counts k).1 + counts (k + 1)) (2 ^ (k + 1)) =
          cutPast counts (k + 1) := by
        simpa [shippedAt, shippedStep] using hmin_succ
      simp only [shippedAt, shippedStep, ha, hmin', Nat.max_def]
      split <;> omega
    exact ⟨hraw_succ, hmin_succ, ha_succ⟩

/-- Exact range equivalence: for every length `l ≥ 1`, the shipped clamped code interval
    `[a_l, min(raw_l, 2^l))` (used by `src/huff.rs`, `slow.rs::Ranges::first`, and
    `lanes/src/tree.rs::under`) equals the canonical interval `[firstCode (cutCount) l, endCode (cutCount) l)`
    built by `fast.rs::cut`! -/
theorem cut_exact_interval_agreement (counts : Nat → Nat) (l : Nat) (_hl : 1 ≤ l) :
    (shippedAt counts (l - 1)).2 = firstCode (cutCount counts) l ∧
    Nat.min (shippedAt counts l).1 (2 ^ l) = endCode (cutCount counts) l := by
  have hprev := (shipped_eq_cut counts (l - 1)).2.2
  have hcur := (shipped_eq_cut counts l).2.1
  constructor
  · rw [hprev]
    simp [firstCode, cutPast, cutAt_eq_canonAt_cutCount, pastNext]
  · rw [hcur]
    simp [endCode, cutPast, cutAt_eq_canonAt_cutCount, pastNext]

/-- `cut` drops only a contiguous suffix of canonical symbol positions: if a symbol at
    canonical index `p` has length `l` and `p ≥ cutPlaces`, then it is dropped (and every
    position `≥ cutPlaces` is dropped, justifying `fast.rs` lines 191-192). -/
theorem cut_preserves_prefix_places (counts : Nat → Nat) (l : Nat) (hzero : counts 0 = 0) :
    (cutAt counts l).1 = (canonAt (cutCount counts) l).1 ∧
    (∀ k ≤ l, cutCount counts k ≤ counts k) ∧
    (∀ k < l, cutCount counts k < counts k → ∀ m, k < m → m ≤ l → cutCount counts m = 0) := by
  refine ⟨by rw [cutAt_eq_canonAt_cutCount], ?_, ?_⟩
  · intro k _
    cases k with
    | zero => simp [cutCount]
    | succ j => simp [cutCount, Nat.min_le_left]
  · intro k _ hlt m hkm _
    cases k with
    | zero =>
      simp [cutCount, hzero] at hlt
    | succ j =>
      have hsat : cutPast counts (j + 1) = 2 ^ (j + 1) := by
        simp only [cutCount, Nat.succ_ne_zero, ↓reduceIte, Nat.add_sub_cancel] at hlt
        have hle : 2 * (cutAt counts j).2 ≤ 2 ^ (j + 1) := by
          have ih := cut_never_oversubscribed counts j
          simp only [cutPast] at ih
          rw [Nat.pow_succ, Nat.mul_comm]; omega
        simp only [cutPast, cutAt, cutStep]
        simp only [Nat.min_def] at hlt ⊢
        split at hlt <;> split <;> omega
      exact (cut_saturates_suffix counts (j + 1) m hsat hkm).2

/-- On every non-oversubscribed set (`pastNext counts l ≤ 2^l` for all `l ≤ L`),
    `cutCount` is the exact identity function! -/
theorem cut_identity_when_valid (counts : Nat → Nat) (L : Nat)
    (hzero : counts 0 = 0)
    (hvalid : ∀ l ≤ L, pastNext counts l ≤ 2 ^ l) :
    ∀ l ≤ L, cutPast counts l = pastNext counts l ∧ cutCount counts l = counts l := by
  intro l hl
  have h1 := (shipped_eq_cut counts l).1
  have h2 := (shipped_eq_cut counts l).2.1
  have hv := hvalid l hl
  have hcp : cutPast counts l = pastNext counts l := by
    rw [h1] at h2
    simp only [Nat.min_def, hv, ↓reduceIte] at h2
    exact h2.symm
  refine ⟨hcp, ?_⟩
  cases l with
  | zero =>
    simp [cutCount, hzero]
  | succ j =>
    have hj : j ≤ L := by omega
    have hvj := hvalid j hj
    have hcp_j := (shipped_eq_cut counts j).2.1
    rw [(shipped_eq_cut counts j).1] at hcp_j
    simp only [Nat.min_def, hvj, ↓reduceIte] at hcp_j
    have hstep : 2 * pastNext counts j + counts (j + 1) ≤ 2 ^ (j + 1) := by
      simpa [pastNext, canonAt, canonStep] using hv
    simp only [cutCount, Nat.succ_ne_zero, ↓reduceIte, Nat.add_sub_cancel]
    have hcut_eq : (cutAt counts j).2 = pastNext counts j := by
      simpa [cutPast] using hcp_j.symm
    rw [hcut_eq]
    simp only [Nat.min_def]
    split <;> omega

end CfeTables.Kraft
