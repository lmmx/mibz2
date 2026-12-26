/-!
# Header parser semantics, `STEPS` borrow cancellation, selector window invariants,
  and the `lengths` tail `r.live` underflow counterexample

Pure core Lean 4 formalization (zero Mathlib, zero `sorry`, zero native/custom axioms) of:
- `research/explorations/compressed-front-end/lanes/src/head.rs`
- `src/block.rs` (`read_block_header`, `read_selectors`, `read_lengths`)
-/

namespace CfeTables.Headers

/-- Packed 25-bit `orig_ptr` check (`head.rs` lines 113-117):
    bit 24 is `randomised`, bits 0..23 are `orig_ptr`.
    Checking `v > 10 + 100_000 * level` for `level ∈ 1..=9` rejects BOTH
    `randomised = true` AND `orig_ptr > 10 + 100_000 * level`. -/
theorem orig_ptr_rand_check_iff (rand : Bool) (origPtr level : Nat)
    (horig : origPtr < 2 ^ 24) (hlev : 1 ≤ level ∧ level ≤ 9) :
    let packed := (if rand then 2 ^ 24 else 0) + origPtr
    packed ≤ 10 + 100000 * level ↔ rand = false ∧ origPtr ≤ 10 + 100000 * level := by
  cases rand <;> simp <;> omega

/-- `head.rs` line 372: `met & !0x1f_fffe != 0` rejects any value outside `1..=20` mod 64. -/
def VALID_LEN_MASK : Nat := 0x1f_fffe

theorem valid_len_mask_iff (v : Nat) (hv : v < 64) :
    ((1 <<< v) &&& VALID_LEN_MASK ≠ 0) ↔ (1 ≤ v ∧ v ≤ 20) := by
  have h : ∀ k : Fin 64, ((1 <<< k.val) &&& VALID_LEN_MASK ≠ 0) ↔ (1 ≤ k.val ∧ k.val ≤ 20) := by
    decide
  exact h ⟨v, hv⟩

/-- `STEPS` (`head.rs` lines 292, 325, 349-350): when steps go both up and down within an
    8-bit prefix, `kept = -100` (signed byte `0x9c`, i.e., `156` mod 256).
    For EVERY `now ∈ 1..=20`, `(now + 156) &&& 63` lies strictly outside `1..=20`,
    so `met` unconditionally triggers `one_by_one`! -/
theorem steps_both_neg100_always_rejected (now : Nat) (hn : 1 ≤ now ∧ now ≤ 20) :
    ((1 <<< ((now + 156) &&& 63)) &&& VALID_LEN_MASK) = 0 := by
  have h : ∀ k : Fin 21, 1 ≤ k.val → ((1 <<< ((k.val + 156) &&& 63)) &&& VALID_LEN_MASK) = 0 := by
    decide
  exact h ⟨now, by omega⟩ hn.1

/-- `lengths` tail (`head.rs` lines 363-368): when `now ∈ 1..=20` and a single delta run
    has `steps ≤ 27` all in the same direction (`+1` or `-1`), any out-of-range final
    value `(now ± steps) &&& 63` lies strictly outside `1..=20` (no mod-64 aliasing!). -/
theorem tail_no_mod64_alias_up (now steps : Nat)
    (hn : 1 ≤ now ∧ now ≤ 20) (hs : steps ≤ 27) :
    (((1 <<< ((now + steps) &&& 63)) &&& VALID_LEN_MASK) ≠ 0) ↔ now + steps ≤ 20 := by
  have h : ∀ (k : Fin 21) (s : Fin 28), 1 ≤ k.val →
      ((((1 <<< ((k.val + s.val) &&& 63)) &&& VALID_LEN_MASK) ≠ 0) ↔ k.val + s.val ≤ 20) := by
    decide
  exact h ⟨now, by omega⟩ ⟨steps, by omega⟩ hn.1

theorem tail_no_mod64_alias_down (now steps : Nat)
    (hn : 1 ≤ now ∧ now ≤ 20) (hs : steps ≤ 27) :
    (((1 <<< ((now + 64 - steps) &&& 63)) &&& VALID_LEN_MASK) ≠ 0) ↔ steps < now := by
  have h : ∀ (k : Fin 21) (s : Fin 28), 1 ≤ k.val →
      ((((1 <<< ((k.val + 64 - s.val) &&& 63)) &&& VALID_LEN_MASK) ≠ 0) ↔ s.val < k.val) := by
    decide
  exact h ⟨now, by omega⟩ ⟨steps, by omega⟩ hn.1

/-- `STEPS` packed signed-byte borrow cancellation (`head.rs` lines 319, 348):
    Modeled in exact modular `Nat` (`mod 2^32`) using signed byte offsets `d0, d1, d2, d3 : Int`
    with `d_k ∈ [-4, 4]` and `now + d_k ∈ [1, 20]`.
    Notice each byte sum `now + d_k` is strictly in `[1, 20] < 256`, so EVERY negative-offset
    borrow from byte `k+1` is cancelled identically by the `+now` carry from byte `k`! -/
def byteOffMod (d : Int) : Nat := ((d % (2 ^ 32 : Int)).toNat)

theorem steps_borrow_cancel (now : Nat) (d0 d1 d2 d3 : Int)
    (hnow : 1 ≤ now ∧ now ≤ 20)
    (hd0 : -4 ≤ d0 ∧ d0 ≤ 4) (hd1 : -4 ≤ d1 ∧ d1 ≤ 4)
    (hd2 : -4 ≤ d2 ∧ d2 ≤ 4) (hd3 : -4 ≤ d3 ∧ d3 ≤ 4)
    (hr0 : 1 ≤ (now : Int) + d0 ∧ (now : Int) + d0 ≤ 20)
    (hr1 : 1 ≤ (now : Int) + d1 ∧ (now : Int) + d1 ≤ 20)
    (hr2 : 1 ≤ (now : Int) + d2 ∧ (now : Int) + d2 ≤ 20)
    (hr3 : 1 ≤ (now : Int) + d3 ∧ (now : Int) + d3 ≤ 20) :
    let packed := (byteOffMod d0 + byteOffMod d1 * 2 ^ 8 +
                   byteOffMod d2 * 2 ^ 16 + byteOffMod d3 * 2 ^ 24) % 2 ^ 32
    let res := (packed + now * 0x0101_0101) % 2 ^ 32
    let b0 := ((now : Int) + d0).toNat
    let b1 := ((now : Int) + d1).toNat
    let b2 := ((now : Int) + d2).toNat
    let b3 := ((now : Int) + d3).toNat
    res % 256 = b0 ∧ (res / 2 ^ 8) % 256 = b1 ∧
    (res / 2 ^ 16) % 256 = b2 ∧ (res / 2 ^ 24) % 256 = b3 := by
  intro packed res b0 b1 b2 b3
  -- Pure Int congruence mod 2^32: no 16-way split needed!
  have hInt : ((byteOffMod d0 + byteOffMod d1 * 256 + byteOffMod d2 * 65536 +
      byteOffMod d3 * 16777216 + now * 16843009 : Nat) : Int) % 4294967296 =
      ((b0 + b1 * 256 + b2 * 65536 + b3 * 16777216 : Nat) : Int) % 4294967296 := by
    have hbo : ∀ (d : Int), -4 ≤ d → d ≤ 4 → (byteOffMod d : Int) % 4294967296 = d % 4294967296 := by
      intro d _ _; simp [byteOffMod]; omega
    have h0 := hbo d0 hd0.1 hd0.2
    have h1 := hbo d1 hd1.1 hd1.2
    have h2 := hbo d2 hd2.1 hd2.2
    have h3 := hbo d3 hd3.1 hd3.2
    have e0 : (b0 : Int) = (now : Int) + d0 := by simp [b0]; omega
    have e1 : (b1 : Int) = (now : Int) + d1 := by simp [b1]; omega
    have e2 : (b2 : Int) = (now : Int) + d2 := by simp [b2]; omega
    have e3 : (b3 : Int) = (now : Int) + d3 := by simp [b3]; omega
    have hd_mod : ∀ (x y k : Int), x % 4294967296 = y % 4294967296 →
        (x * k) % 4294967296 = (y * k) % 4294967296 := by
      intro x y k hxy; rw [Int.mul_emod, hxy, ← Int.mul_emod]
    have h_add : ((byteOffMod d0 : Int) + (byteOffMod d1 : Int) * 256 +
        (byteOffMod d2 : Int) * 65536 + (byteOffMod d3 : Int) * 16777216) % 4294967296 =
        (d0 + d1 * 256 + d2 * 65536 + d3 * 16777216) % 4294967296 := by
      rw [Int.add_emod, Int.add_emod ((byteOffMod d0 : Int) + _), Int.add_emod (byteOffMod d0 : Int)]
      rw [h0, hd_mod _ _ 256 h1, hd_mod _ _ 65536 h2, hd_mod _ _ 16777216 h3]
      rw [← Int.add_emod d0 (d1 * 256), ← Int.add_emod (d0 + d1 * 256) (d2 * 65536), ← Int.add_emod]
    have hsum_cast : ((byteOffMod d0 + byteOffMod d1 * 256 + byteOffMod d2 * 65536 +
        byteOffMod d3 * 16777216 + now * 16843009 : Nat) : Int) =
        ((byteOffMod d0 : Int) + (byteOffMod d1 : Int) * 256 +
         (byteOffMod d2 : Int) * 65536 + (byteOffMod d3 : Int) * 16777216) +
        (now : Int) * 16843009 := by
      simp only [Int.natCast_add, Int.natCast_mul]; rfl
    have htar_cast : ((b0 + b1 * 256 + b2 * 65536 + b3 * 16777216 : Nat) : Int) =
        (d0 + d1 * 256 + d2 * 65536 + d3 * 16777216) + (now : Int) * 16843009 := by
      simp only [Int.natCast_add, Int.natCast_mul, e0, e1, e2, e3]; omega
    rw [hsum_cast, htar_cast, Int.add_emod, h_add, ← Int.add_emod]
  have hM : res = b0 + b1 * 256 + b2 * 65536 + b3 * 16777216 := by
    have hlt : b0 + b1 * 256 + b2 * 65536 + b3 * 16777216 < 4294967296 := by
      have : b0 ≤ 20 := by omega
      have : b1 ≤ 20 := by omega
      have : b2 ≤ 20 := by omega
      have : b3 ≤ 20 := by omega
      omega
    have hres_eq : res = (byteOffMod d0 + byteOffMod d1 * 256 + byteOffMod d2 * 65536 +
        byteOffMod d3 * 16777216 + now * 16843009) % 4294967296 := by
      simp only [res, packed]
      rw [show (2 ^ 8 : Nat) = 256 by decide, show (2 ^ 16 : Nat) = 65536 by decide,
          show (2 ^ 24 : Nat) = 16777216 by decide, show (2 ^ 32 : Nat) = 4294967296 by decide,
          show (0x0101_0101 : Nat) = 16843009 by decide,
          Nat.add_mod, Nat.mod_mod, ← Nat.add_mod]
    rw [hres_eq]
    have hnat : (byteOffMod d0 + byteOffMod d1 * 256 + byteOffMod d2 * 65536 +
        byteOffMod d3 * 16777216 + now * 16843009) % 4294967296 =
        (b0 + b1 * 256 + b2 * 65536 + b3 * 16777216) % 4294967296 := by
      have hcast : ∀ a b : Nat, (a : Int) % 4294967296 = (b : Int) % 4294967296 →
          a % 4294967296 = b % 4294967296 := by
        intro a b hab
        exact Int.ofNat.inj (by
          show ((a % 4294967296 : Nat) : Int) = ((b % 4294967296 : Nat) : Int)
          rw [Int.natCast_emod, Int.natCast_emod]
          exact hab)
      exact hcast _ _ hInt
    rw [hnat, Nat.mod_eq_of_lt hlt]
  have hb0lt : b0 < 256 := by omega
  have hb1lt : b1 < 256 := by omega
  have hb2lt : b2 < 256 := by omega
  have hb3lt : b3 < 256 := by omega
  have hbyte_extract : ∀ x0 x1 x2 x3 : Nat, x0 < 256 → x1 < 256 → x2 < 256 → x3 < 256 →
      let m := x0 + x1 * 256 + x2 * 65536 + x3 * 16777216
      m % 256 = x0 ∧ (m / 256) % 256 = x1 ∧ (m / 65536) % 256 = x2 ∧ (m / 16777216) % 256 = x3 := by
    intro x0 x1 x2 x3 hx0 hx1 hx2 hx3
    dsimp only
    exact ⟨by omega, by omega, by omega, by omega⟩
  rw [hM, show (2 ^ 8 : Nat) = 256 by decide, show (2 ^ 16 : Nat) = 65536 by decide,
      show (2 ^ 24 : Nat) = 16777216 by decide]
  exact hbyte_extract b0 b1 b2 b3 hb0lt hb1lt hb2lt hb3lt

/-- Formal counterexample witness for `lanes/src/head.rs` lines 60, 65, 363, 370:
    1. `Rd::fill` sets `self.live |= 56`, so `live = 56` is reachable immediately after `fill()`.
    2. When all 28 pairs in the top 56 bits start with `1` (e.g. `buf = 0xAAAA_AAAA_AAAA_AA00`),
       `two = (!buf & 0xAAAA_AAAA_AAAA_AA00 | 0x80).leading_zeros() = 56`.
    3. `Rd::skip((two + 1) & 63)` executes `self.live -= 57` with `self.live = 56`! -/
def headTailBuf : BitVec 64 := 0xAAAA_AAAA_AAAA_AA00#64
def headTailTwo : Nat := (~~~headTailBuf &&& 0xAAAA_AAAA_AAAA_AA00#64 ||| 0x80#64).clz.toNat
def headTailSkip : Nat := (headTailTwo + 1) &&& 63
def rdFillMinLive : Nat := 0 ||| 56

theorem lengths_tail_live_underflow_witness :
    rdFillMinLive = 56 ∧
    headTailTwo = 56 ∧
    headTailSkip = 57 ∧
    rdFillMinLive < headTailSkip := by
  decide

/-- `selectors` (`head.rs` line 222):
    `far = (1..tables).fold x (fun t => t &&& (t <<< 1))`.
    Bit `i` of `far` is `1` iff bits `i, i-1, ..., i-(tables-1)` of `x` are all `1`! -/
def farIter (x : BitVec 57) : Nat → BitVec 57
  | 0 => x
  | k + 1 => farIter x k &&& (farIter x k <<< 1)

theorem farIter_spec (x : BitVec 57) (k i : Nat) (hi : i < 57) :
    (farIter x k).getLsbD i = true ↔
      ∀ j, j ≤ k → j ≤ i ∧ x.getLsbD (i - j) = true := by
  induction k generalizing i with
  | zero =>
    simp only [farIter]
    constructor
    · intro h j hj
      have : j = 0 := by omega
      subst this
      exact ⟨Nat.zero_le i, by simpa using h⟩
    · intro h; simpa using (h 0 (Nat.le_refl 0)).2
  | succ m ih =>
    simp only [farIter, BitVec.getLsbD_and, Bool.and_eq_true]
    rw [ih i hi]
    cases i with
    | zero =>
      constructor
      · intro h
        have hfalse : (farIter x m <<< 1).getLsbD 0 = false := by simp
        rw [hfalse] at h
        cases h.2
      · intro h
        have h1 := (h 1 (by omega)).1
        omega
    | succ i' =>
      have hsh : (farIter x m <<< 1).getLsbD (i' + 1) = (farIter x m).getLsbD i' := by
        simp [BitVec.getLsbD_shiftLeft]
        omega
      rw [hsh, ih i' (by omega)]
      constructor
      · rintro ⟨h1, h2⟩ j hj
        by_cases hjm : j ≤ m
        · exact h1 j hjm
        · have hj_eq : j = m + 1 := by omega
          subst hj_eq
          have ⟨hle, hx⟩ := h2 m (Nat.le_refl m)
          exact ⟨by omega, by simpa [show i' + 1 - (m + 1) = i' - m by omega] using hx⟩
      · intro h
        refine ⟨fun j hj => h j (by omega), fun j hj => ?_⟩
        have ⟨hle, hx⟩ := h (j + 1) (by omega)
        exact ⟨by omega, by simpa [show i' + 1 - (j + 1) = i' - j by omega] using hx⟩

/-- Corollary: if `farIter x (tables - 1) = 0` for `tables ∈ 2..=6`, then EVERY block of
    `tables` consecutive bit positions inside `[0, 57)` contains at least one `0`-bit! -/
theorem selectors_far_guarantees_zero (x : BitVec 57) (tables start : Nat)
    (ht : 2 ≤ tables ∧ tables ≤ 6)
    (hs : start + tables ≤ 57)
    (hfar : farIter x (tables - 1) = 0#57) :
    ∃ j, j < tables ∧ x.getLsbD (start + j) = false := by
  apply Classical.byContradiction
  intro hnone
  have hall : ∀ j, j ≤ tables - 1 → j ≤ start + tables - 1 ∧ x.getLsbD (start + tables - 1 - j) = true := by
    intro j hj
    have hidx : start + tables - 1 - j = start + (tables - 1 - j) := by omega
    refine ⟨by omega, ?_⟩
    rw [hidx]
    have hne : x.getLsbD (start + (tables - 1 - j)) ≠ false := fun hf =>
      hnone ⟨tables - 1 - j, by omega, hf⟩
    cases hx : x.getLsbD (start + (tables - 1 - j))
    · exact absurd hx hne
    · rfl
  have hbit := (farIter_spec x (tables - 1) (start + tables - 1) (by omega)).mpr hall
  rw [hfar] at hbit
  simp at hbit

/-- `selectors` window boundary markers (`head.rs` lines 226-227):
    `starts = x &&& ~~~(x <<< 1)` detects `0 -> 1` transitions (first `1` of each run). -/
theorem selectors_starts_spec (x : BitVec 57) (i : Nat) (hi : i < 57) :
    (x &&& ~~~(x <<< 1)).getLsbD i = true ↔
      x.getLsbD i = true ∧ (i = 0 ∨ x.getLsbD (i - 1) = false) := by
  cases i with
  | zero => simp
  | succ j =>
    simp [hi, BitVec.getLsbD_eq_getElem]
    intro _
    exact (BitVec.getLsbD_eq_getElem (by omega)).symm

/-- `ends = ~~~x &&& (x <<< 1)` detects `1 -> 0` transitions (`0` ending each run). -/
theorem selectors_ends_spec (x : BitVec 57) (i : Nat) (hi : i < 57) :
    (~~~x &&& (x <<< 1)).getLsbD i = true ↔
      x.getLsbD i = false ∧ (0 < i ∧ x.getLsbD (i - 1) = true) := by
  cases i with
  | zero => simp
  | succ j =>
    simp [hi, BitVec.getLsbD_eq_getElem]
    intro _
    exact (BitVec.getLsbD_eq_getElem (by omega)).symm

end CfeTables.Headers
