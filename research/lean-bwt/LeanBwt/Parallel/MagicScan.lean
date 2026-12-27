module

public import LeanBwt.HillClimbCounts

/-!
# Bit-Level 48-Bit Magic Scanning, Stride-4 / Stride-2 Completeness, and Parallel Stripes

Formalizes the concrete executable magic-scanning layer matching:
- `src/pooled.rs`: `read48`, `PATTERNS`, `BITSET`, `hit`, `confirm`, `last_probe`,
  `find_blocks_scalar`, `block_magics`, `header_level`
- `src/magic_avx2.rs`: `PAT16`, `confirm16_stripe`, nibble-bloom prefilter, `find_blocks_stride2`
- `src/placed/contiguous.rs` / `src/pooled/par_fused.rs`: `candidates` (`MAX_BLOCKS` cap)

Composes directly with `LeanBwt.HillClimbCounts.i1bQ2`, `i1bQ4`,
`i1b_q2_covers_and_q4_matches`, and `i1b_stripe_filter_iff`.

## Main Theorems

1. `read48Word_eq_read48`: the 8-byte shifted big-endian `u64` load in `src/pooled.rs:95-104`
   equals exact MSB-first 48-bit extraction for every byte buffer and bit offset.
2. `read48_matches_pat16` & `read48_matches_pat24`: every true 48-bit magic at bit `b` matches
   its unique canonical stride-4 16-bit pattern at `q4 = i1bQ4 b` (`1 ≤ 8*q4 - b ≤ 32`) and its
   unique canonical stride-2 24-bit pattern at `q2 = i1bQ2 b` (`8 ≤ 8*q2 - b ≤ 23`).
3. `bloomAvx2_no_false_negatives`: the 5-table nibble-shuffle bloom filter in
   `src/magic_avx2.rs:89-101` accepts every one of the 16 stride-2 patterns (`d ∈ 8..=23`).
4. `findBlocksStripe_eq_reference`: the stride-4 scanner on any aligned stripe `(from_, to]`
   emits the exact strictly ascending list of `BLOCK_MAGIC` bit offsets whose canonical `q4`
   lies in `(from_, to]` (zero false negatives, zero duplicates).
5. `blockMagicsParallel_eq_reference`: parallel disjoint-stripe scanning across any `threads`
   produces the exact same ascending list as exhaustive bit-by-bit scanning `referenceBitScan`.
6. `findBlocksStride2_eq_scalar`: the stride-2 AVX2 bloom + canonical `q4` filter emits the
   exact same list as `findBlocksStripe` on every aligned stripe `(from_, to]`.
7. `boundedCandidates_sound`: dense-magic bounding either refuses (`none`) or returns the
   exact complete `referenceBitScan` list with length `≤ maxBlocks`.
-/

@[expose] public section

namespace LeanBwt.Parallel

open LeanBwt.HillClimbCounts

/-! ## 1. Bzip2 Magic Constants and MSB-First Bit Extraction -/

/-- 48-bit bzip2 block header magic (`"1AY&SY"`, `0x314159265359`). -/
def BLOCK_MAGIC : UInt64 := 0x314159265359

/-- 48-bit bzip2 end-of-stream magic (`0x177245385090`). -/
def END_MAGIC : UInt64 := 0x177245385090

/-- MSB-first bit at global bit index `pos` in `data` (0 past EOF). -/
def getBit (data : List UInt8) (pos : ℕ) : ℕ :=
  ((data.getD (pos / 8) 0).toNat >>> (7 - pos % 8)) &&& 1

theorem getBit_lt_two (data : List UInt8) (pos : ℕ) : getBit data pos < 2 := by
  unfold getBit
  have : (((data.getD (pos / 8) 0).toNat >>> (7 - pos % 8)) &&& 1) =
      (((data.getD (pos / 8) 0).toNat >>> (7 - pos % 8)) % 2) := by
    simp
  rw [this]
  exact Nat.mod_lt _ (by decide)

/-- Read `k` MSB-first bits starting at global bit offset `bit` as a natural number `< 2^k`. -/
def readBitsNat (data : List UInt8) (bit : ℕ) : ℕ → ℕ
  | 0 => 0
  | k + 1 => 2 * readBitsNat data bit k + getBit data (bit + k)

theorem readBitsNat_lt (data : List UInt8) (bit k : ℕ) :
    readBitsNat data bit k < 2 ^ k := by
  induction k with
  | zero => simp [readBitsNat]
  | succ k ih =>
    simp only [readBitsNat, pow_succ']
    have hb := getBit_lt_two data (bit + k)
    omega

/-- Splitting a `readBitsNat` window into a high prefix of `a` bits and a low suffix of `b` bits. -/
theorem readBitsNat_add (data : List UInt8) (bit a b : ℕ) :
    readBitsNat data bit (a + b) =
      readBitsNat data bit a * 2 ^ b + readBitsNat data (bit + a) b := by
  induction b with
  | zero => simp [readBitsNat]
  | succ b ih =>
    rw [← Nat.add_assoc]
    simp only [readBitsNat, pow_succ']
    rw [ih, Nat.add_assoc bit a b]
    rw [Nat.mul_add, ← Nat.mul_assoc, Nat.mul_comm 2 (readBitsNat data bit a),
        Nat.mul_assoc, Nat.add_assoc]

/-- Extracting any contiguous `w`-bit subwindow at offset `d` inside a `k`-bit window. -/
theorem readBitsNat_subwindow (data : List UInt8) (bit k d w : ℕ) (h : d + w ≤ k) :
    (readBitsNat data bit k / 2 ^ (k - (d + w))) % 2 ^ w = readBitsNat data (bit + d) w := by
  have hk : k = (d + w) + (k - (d + w)) := by omega
  have hsub : (d + w) + (k - (d + w)) - (d + w) = k - (d + w) := by omega
  conv_lhs => rw [hk, hsub, readBitsNat_add]
  have hlow := readBitsNat_lt data (bit + (d + w)) (k - (d + w))
  have hpos : 0 < 2 ^ (k - (d + w)) := Nat.two_pow_pos _
  rw [Nat.add_comm, Nat.add_mul_div_right _ _ hpos, Nat.div_eq_of_lt hlow, Nat.zero_add]
  rw [readBitsNat_add]
  have hmid := readBitsNat_lt data (bit + d) w
  rw [Nat.mul_add_mod_self_right, Nat.mod_eq_of_lt hmid]

private theorem byte_bits_recon (x : ℕ) (hx : x < 256) :
    2 * (2 * (2 * (2 * (2 * (2 * (2 * (2 * 0 + ((x >>> 7) &&& 1)) +
      ((x >>> 6) &&& 1)) + ((x >>> 5) &&& 1)) + ((x >>> 4) &&& 1)) +
      ((x >>> 3) &&& 1)) + ((x >>> 2) &&& 1)) + ((x >>> 1) &&& 1)) +
      ((x >>> 0) &&& 1) = x := by
  have hstep : ∀ y : ℕ, (y &&& 1) = y % 2 := fun y => by simp
  simp only [Nat.shiftRight_eq_div_pow, hstep]
  omega

/-- Reading 8 MSB-first bits at a byte-aligned bit offset `8 * p` recovers `data[p]`. -/
theorem readBitsNat_byte (data : List UInt8) (p : ℕ) :
    readBitsNat data (8 * p) 8 = (data.getD p 0).toNat := by
  have hget : ∀ j < 8, getBit data (8 * p + j) = ((data.getD p 0).toNat >>> (7 - j)) &&& 1 := by
    intro j hj
    unfold getBit
    have hdiv : (8 * p + j) / 8 = p := by omega
    have hmod : (8 * p + j) % 8 = j := by omega
    rw [hdiv, hmod]
  simp only [readBitsNat]
  rw [hget 7 (by omega), hget 6 (by omega), hget 5 (by omega), hget 4 (by omega),
      hget 3 (by omega), hget 2 (by omega), hget 1 (by omega),
      show 8 * p + 0 = 8 * p by omega]
  have h0 : getBit data (8 * p) = ((data.getD p 0).toNat >>> 7) &&& 1 := by
    simpa using hget 0 (by omega)
  rw [h0]
  have hx : (data.getD p 0).toNat < 256 := (data.getD p 0).toNat_lt
  simpa using byte_bits_recon (data.getD p 0).toNat hx

/-- Reference 48-bit MSB-first reader (`none` when `bit + 48 > 8 * data.length`). -/
def read48 (data : List UInt8) (bit : ℕ) : Option UInt64 :=
  if bit + 48 ≤ 8 * data.length then
    some (UInt64.ofNat (readBitsNat data bit 48))
  else
    none

/-- Exact 8-byte shifted big-endian `u64` implementation from `src/pooled.rs:95-104`. -/
def read48Word (data : List UInt8) (bit : ℕ) : Option UInt64 :=
  if bit + 48 ≤ 8 * data.length then
    let p := bit / 8
    let b (i : ℕ) : UInt64 := (data.getD (p + i) 0).toUInt64
    let w : UInt64 :=
      (b 0 <<< 56) ||| (b 1 <<< 48) ||| (b 2 <<< 40) ||| (b 3 <<< 32) |||
      (b 4 <<< 24) ||| (b 5 <<< 16) ||| (b 6 <<< 8) ||| b 7
    some ((w <<< UInt64.ofNat (bit % 8)) >>> 16)
  else
    none

/-- Big-endian 16-bit integer at byte offset `q`. -/
def readU16BE (data : List UInt8) (q : ℕ) : UInt16 :=
  UInt16.ofNat ((data.getD q 0).toNat * 256 + (data.getD (q + 1) 0).toNat)

/-- Big-endian 24-bit natural number at byte offset `q` (for `src/magic_avx2.rs` 3-byte patterns). -/
def readU24BE (data : List UInt8) (q : ℕ) : ℕ :=
  (data.getD q 0).toNat * 65536 + (data.getD (q + 1) 0).toNat * 256 + (data.getD (q + 2) 0).toNat

theorem readBitsNat_16 (data : List UInt8) (q : ℕ) :
    readBitsNat data (8 * q) 16 = (data.getD q 0).toNat * 256 + (data.getD (q + 1) 0).toNat := by
  have h := readBitsNat_add data (8 * q) 8 8
  rw [show (8 : ℕ) + 8 = 16 from rfl, show 8 * q + 8 = 8 * (q + 1) by omega,
      readBitsNat_byte, readBitsNat_byte] at h
  exact h

theorem readBitsNat_24 (data : List UInt8) (q : ℕ) :
    readBitsNat data (8 * q) 24 = readU24BE data q := by
  have h := readBitsNat_add data (8 * q) 16 8
  rw [show (16 : ℕ) + 8 = 24 from rfl, show 8 * q + 16 = 8 * (q + 2) by omega,
      readBitsNat_16, readBitsNat_byte] at h
  unfold readU24BE
  rw [h, Nat.add_mul, Nat.mul_assoc]
  rfl

/-- Horner form of an 8-byte big-endian word. -/
def horner8 (b0 b1 b2 b3 b4 b5 b6 b7 : ℕ) : ℕ :=
  (((((((b0 * 256 + b1) * 256 + b2) * 256 + b3) * 256 + b4) * 256 + b5) * 256 + b6) * 256 + b7)

theorem readBitsNat_64 (data : List UInt8) (p : ℕ) :
    readBitsNat data (8 * p) 64 =
      horner8
        (data.getD p 0).toNat (data.getD (p + 1) 0).toNat
        (data.getD (p + 2) 0).toNat (data.getD (p + 3) 0).toNat
        (data.getD (p + 4) 0).toNat (data.getD (p + 5) 0).toNat
        (data.getD (p + 6) 0).toNat (data.getD (p + 7) 0).toNat := by
  have hstep : ∀ k : ℕ, readBitsNat data (8 * p) (8 * (k + 1)) =
      readBitsNat data (8 * p) (8 * k) * 256 + (data.getD (p + k) 0).toNat := by
    intro k
    have h := readBitsNat_add data (8 * p) (8 * k) 8
    rw [show 8 * k + 8 = 8 * (k + 1) by omega, show 8 * p + 8 * k = 8 * (p + k) by omega,
        readBitsNat_byte] at h
    exact h
  unfold horner8
  change readBitsNat data (8 * p) (8 * 8) = _
  rw [hstep 7, hstep 6, hstep 5, hstep 4, hstep 3, hstep 2, hstep 1,
      show 8 * 1 = 8 from rfl, readBitsNat_byte]

private theorem testBit_eq_false_of_lt_pow (b i : ℕ) (h : b < 2 ^ i) : b.testBit i = false := by
  rw [Nat.testBit, Nat.shiftRight_eq_div_pow, Nat.div_eq_of_lt h]
  rfl

private theorem nat_or_disjoint_shift (a b k : ℕ) (hb : b < 2 ^ k) :
    (a * 2 ^ k) ||| b = a * 2 ^ k + b := by
  apply Nat.eq_of_testBit_eq
  intro i
  rw [Nat.testBit_or]
  by_cases hi : i < k
  · have ha : (a * 2 ^ k).testBit i = false := by
      rw [Nat.testBit, Nat.shiftRight_eq_div_pow]
      have hk : 2 ^ k = 2 ^ i * 2 ^ (k - i) := by rw [← pow_add, Nat.add_sub_of_le (le_of_lt hi)]
      rw [hk, ← Nat.mul_assoc, Nat.mul_right_comm, Nat.mul_div_cancel _ (Nat.two_pow_pos i)]
      have h2 : 2 ∣ 2 ^ (k - i) := dvd_pow_self 2 (by omega)
      have hmul : 2 ∣ a * 2 ^ (k - i) := dvd_mul_of_dvd_right h2 a
      simp [Nat.mod_eq_zero_of_dvd hmul]
    have hadd : (a * 2 ^ k + b).testBit i = b.testBit i := by
      rw [Nat.testBit, Nat.testBit, Nat.shiftRight_eq_div_pow, Nat.shiftRight_eq_div_pow]
      have hk : 2 ^ k = 2 ^ i * 2 ^ (k - i) := by rw [← pow_add, Nat.add_sub_of_le (le_of_lt hi)]
      rw [hk, ← Nat.mul_assoc, Nat.mul_right_comm,
          Nat.add_comm, Nat.add_mul_div_right _ _ (Nat.two_pow_pos i), Nat.add_comm]
      have h2 : 2 ∣ a * 2 ^ (k - i) := dvd_mul_of_dvd_right (dvd_pow_self 2 (by omega)) a
      have h1 : ∀ n : ℕ, (1 &&& n) = n % 2 := fun n => by
        rw [Nat.and_comm]
        simp
      rw [h1, h1, Nat.add_mod, Nat.mod_eq_zero_of_dvd h2, Nat.zero_add, Nat.mod_mod]
    rw [ha, Bool.false_or, hadd]
  · have hge : k ≤ i := Nat.le_of_not_lt hi
    have hb0 : b.testBit i = false :=
      testBit_eq_false_of_lt_pow b i (lt_of_lt_of_le hb (Nat.pow_le_pow_right (by decide) hge))
    have hadd : (a * 2 ^ k + b).testBit i = (a * 2 ^ k).testBit i := by
      rw [Nat.testBit, Nat.testBit, Nat.shiftRight_eq_div_pow, Nat.shiftRight_eq_div_pow]
      have hi_eq : 2 ^ i = 2 ^ k * 2 ^ (i - k) := by rw [← pow_add, Nat.add_sub_of_le hge]
      rw [hi_eq, ← Nat.div_div_eq_div_mul, ← Nat.div_div_eq_div_mul,
          Nat.add_comm (a * 2 ^ k) b, Nat.add_mul_div_right _ _ (Nat.two_pow_pos k),
          Nat.div_eq_of_lt hb, Nat.zero_add, Nat.mul_div_cancel _ (Nat.two_pow_pos k)]
    rw [hb0, Bool.or_false, hadd]

private theorem shift_or_byte (a b k : ℕ) (hb : b < 256) :
    (a * 2 ^ (k + 8)) ||| (b * 2 ^ k) = (a * 256 + b) * 2 ^ k := by
  have hlt : b * 2 ^ k < 2 ^ (k + 8) := by
    rw [pow_add, show (2 : ℕ) ^ 8 = 256 from rfl, Nat.mul_comm (2 ^ k) 256]
    exact Nat.mul_lt_mul_of_pos_right hb (Nat.two_pow_pos k)
  rw [nat_or_disjoint_shift a (b * 2 ^ k) (k + 8) hlt, pow_add, show (2 : ℕ) ^ 8 = 256 from rfl,
      Nat.mul_comm (2 ^ k) 256, ← Nat.mul_assoc, ← Nat.add_mul]

private theorem packBE8_toNat (b0 b1 b2 b3 b4 b5 b6 b7 : UInt8) :
    ((b0.toUInt64 <<< 56) ||| (b1.toUInt64 <<< 48) ||| (b2.toUInt64 <<< 40) |||
      (b3.toUInt64 <<< 32) ||| (b4.toUInt64 <<< 24) ||| (b5.toUInt64 <<< 16) |||
      (b6.toUInt64 <<< 8) ||| b7.toUInt64).toNat =
    horner8 b0.toNat b1.toNat b2.toNat b3.toNat b4.toNat b5.toNat b6.toNat b7.toNat := by
  have hto64 : ∀ x : UInt8, x.toUInt64.toNat = x.toNat := fun _ => rfl
  have hsh : ∀ (x : UInt8) (s : UInt64), s.toNat ≤ 56 →
      (x.toUInt64 <<< s).toNat = x.toNat * 2 ^ s.toNat := by
    intro x s hs
    have hx := x.toNat_lt
    have hs64 : s.toNat % 64 = s.toNat := Nat.mod_eq_of_lt (by omega)
    rw [UInt64.toNat_shiftLeft, hto64 x, hs64, Nat.shiftLeft_eq]
    have hlt : x.toNat * 2 ^ s.toNat < 2 ^ 64 := by
      calc x.toNat * 2 ^ s.toNat < 2 ^ 8 * 2 ^ s.toNat :=
            Nat.mul_lt_mul_of_pos_right hx (Nat.two_pow_pos _)
        _ = 2 ^ (8 + s.toNat) := by rw [← pow_add]
        _ ≤ 2 ^ 64 := Nat.pow_le_pow_right (by decide) (by omega)
    exact Nat.mod_eq_of_lt hlt
  simp only [UInt64.toNat_or]
  rw [hsh b0 56 (by decide), hsh b1 48 (by decide), hsh b2 40 (by decide), hsh b3 32 (by decide),
      hsh b4 24 (by decide), hsh b5 16 (by decide), hsh b6 8 (by decide), hto64 b7]
  simp only [show (56 : UInt64).toNat = 56 from rfl, show (48 : UInt64).toNat = 48 from rfl,
             show (40 : UInt64).toNat = 40 from rfl, show (32 : UInt64).toNat = 32 from rfl,
             show (24 : UInt64).toNat = 24 from rfl, show (16 : UInt64).toNat = 16 from rfl,
             show (8 : UInt64).toNat = 8 from rfl]
  rw [shift_or_byte _ b1.toNat 48 b1.toNat_lt,
      shift_or_byte _ b2.toNat 40 b2.toNat_lt,
      shift_or_byte _ b3.toNat 32 b3.toNat_lt,
      shift_or_byte _ b4.toNat 24 b4.toNat_lt,
      shift_or_byte _ b5.toNat 16 b5.toNat_lt,
      shift_or_byte _ b6.toNat 8 b6.toNat_lt]
  have r7 := nat_or_disjoint_shift
    ((((((b0.toNat * 256 + b1.toNat) * 256 + b2.toNat) * 256 + b3.toNat) * 256 + b4.toNat) * 256 + b5.toNat) * 256 + b6.toNat)
    b7.toNat 8 b7.toNat_lt
  rw [r7]
  rfl

/-- **Theorem (`read48Word_eq_read48`)**: the 8-byte shifted big-endian word implementation
in `src/pooled.rs:95-104` agrees identically with MSB-first 48-bit extraction for every
byte buffer and bit offset. -/
theorem read48Word_eq_read48 (data : List UInt8) (bit : ℕ) :
    read48Word data bit = read48 data bit := by
  unfold read48Word read48
  split_ifs with h
  · dsimp only
    congr 1
    apply UInt64.eq_of_toBitVec_eq
    apply BitVec.eq_of_toNat_eq
    change (((_ <<< UInt64.ofNat (bit % 8)) >>> 16) : UInt64).toNat =
      (UInt64.ofNat (readBitsNat data bit 48)).toNat
    have hs : bit % 8 < 8 := Nat.mod_lt bit (by decide)
    have hsub := readBitsNat_subwindow data (8 * (bit / 8)) 64 (bit % 8) 48 (by omega)
    rw [show 8 * (bit / 8) + bit % 8 = bit by omega] at hsub
    have h64 := readBitsNat_64 data (bit / 8)
    have hpack := packBE8_toNat
      (data.getD (bit / 8 + 0) 0) (data.getD (bit / 8 + 1) 0)
      (data.getD (bit / 8 + 2) 0) (data.getD (bit / 8 + 3) 0)
      (data.getD (bit / 8 + 4) 0) (data.getD (bit / 8 + 5) 0)
      (data.getD (bit / 8 + 6) 0) (data.getD (bit / 8 + 7) 0)
    rw [Nat.add_zero] at hpack
    have hlt48 : readBitsNat data bit 48 < 2 ^ 48 := readBitsNat_lt data bit 48
    rw [UInt64.toNat_ofNat', Nat.mod_eq_of_lt (by omega : readBitsNat data bit 48 < 2 ^ 64)]
    rw [UInt64.toNat_shiftRight, UInt64.toNat_shiftLeft, Nat.add_zero, hpack, ← h64]
    have hs_nat : (UInt64.ofNat (bit % 8)).toNat = bit % 8 := by
      rw [UInt64.toNat_ofNat', Nat.mod_eq_of_lt (by omega)]
    rw [hs_nat, show (bit % 8) % 64 = bit % 8 from Nat.mod_eq_of_lt (by omega),
        show (16 : UInt64).toNat % 64 = 16 from rfl]
    rw [Nat.shiftRight_eq_div_pow, Nat.shiftLeft_eq]
    have hpow : (2 ^ 64 : ℕ) = 2 ^ (64 - bit % 8) * 2 ^ (bit % 8) := by
      rw [← pow_add, Nat.sub_add_cancel (by omega)]
    rw [hpow, Nat.mul_mod_mul_right]
    have hpow2 : (2 ^ 16 : ℕ) = 2 ^ (16 - bit % 8) * 2 ^ (bit % 8) := by
      rw [← pow_add, Nat.sub_add_cancel (by omega)]
    rw [hpow2, Nat.mul_div_mul_right _ _ (Nat.two_pow_pos (bit % 8))]
    have hpow3 : (2 ^ (64 - bit % 8) : ℕ) = 2 ^ (16 - bit % 8) * 2 ^ 48 := by
      rw [← pow_add]; congr 1; omega
    rw [hpow3, Nat.mod_mul_right_div_self]
    rw [show 64 - (bit % 8 + 48) = 16 - bit % 8 by omega] at hsub
    exact hsub
  · rfl

/-! ## 2. Stride-4 16-Bit Pattern Extraction & Bitset Prefilter (`src/pooled.rs`) -/

/-- Helper: strictly increasing lists with identical membership are equal. -/
private theorem eq_of_pairwise_lt_mem_iff {l₁ l₂ : List ℕ}
    (h₁ : l₁.Pairwise (· < ·)) (h₂ : l₂.Pairwise (· < ·))
    (hmem : ∀ x, x ∈ l₁ ↔ x ∈ l₂) : l₁ = l₂ := by
  induction l₁ generalizing l₂ with
  | nil =>
    cases l₂ with
    | nil => rfl
    | cons y ys => exact False.elim ((List.not_mem_nil) ((hmem y).mpr List.mem_cons_self))
  | cons x xs ih =>
    cases l₂ with
    | nil => exact False.elim ((List.not_mem_nil) ((hmem x).mp List.mem_cons_self))
    | cons y ys =>
      rw [List.pairwise_cons] at h₁ h₂
      have hx_in : x ∈ y :: ys := (hmem x).mp List.mem_cons_self
      have hy_in : y ∈ x :: xs := (hmem y).mpr List.mem_cons_self
      have hxy : x = y := by
        rcases List.mem_cons.mp hx_in with rfl | hx_ys
        · rfl
        · rcases List.mem_cons.mp hy_in with rfl | hy_xs
          · rfl
          · have h1 := h₁.1 y hy_xs
            have h2 := h₂.1 x hx_ys
            omega
      subst hxy
      congr 1
      apply ih h₁.2 h₂.2
      intro z
      constructor
      · intro hz
        have hmem_z := (hmem z).mp (List.mem_cons_of_mem x hz)
        rcases List.mem_cons.mp hmem_z with rfl | h_ys
        · exact absurd (h₁.1 z hz) (Nat.lt_irrefl z)
        · exact h_ys
      · intro hz
        have hmem_z := (hmem z).mpr (List.mem_cons_of_mem x hz)
        rcases List.mem_cons.mp hmem_z with rfl | h_xs
        · exact absurd (h₂.1 z hz) (Nat.lt_irrefl z)
        · exact h_xs

/-- The 16-bit big-endian subwindow of a 48-bit magic at offset `d ∈ 1..=32` (`src/pooled.rs:55`). -/
def pat16 (magic : UInt64) (d : ℕ) : UInt16 :=
  UInt16.ofNat ((magic.toNat / 2 ^ (32 - d)) % 2 ^ 16)

/-- Exhaustive bit-by-bit reference scan returning all `b` with `read48 data b = some BLOCK_MAGIC`
in strictly ascending order (`src/pooled.rs:971`). -/
def referenceBitScan (data : List UInt8) : List ℕ :=
  if 48 ≤ 8 * data.length then
    (List.range (8 * data.length - 47)).filter (fun b => read48 data b == some BLOCK_MAGIC)
  else
    []

theorem mem_referenceBitScan_iff (data : List UInt8) (b : ℕ) :
    b ∈ referenceBitScan data ↔ read48 data b = some BLOCK_MAGIC := by
  unfold referenceBitScan
  split_ifs with h
  · simp only [List.mem_filter, List.mem_range, beq_iff_eq]
    constructor
    · exact fun ⟨_, hr⟩ => hr
    · intro hr
      refine ⟨?_, hr⟩
      unfold read48 at hr
      split_ifs at hr with hle
      · omega
  · simp only [List.not_mem_nil, false_iff]
    intro hr
    unfold read48 at hr
    split_ifs at hr with hle
    · omega

theorem referenceBitScan_pairwise_lt (data : List UInt8) :
    (referenceBitScan data).Pairwise (· < ·) := by
  unfold referenceBitScan
  split_ifs
  · exact (List.pairwise_lt_range).filter _
  · exact List.Pairwise.nil

/-- The last stride-4 probe offset (`src/pooled.rs:126-132`). -/
def lastProbe (len : ℕ) : ℕ :=
  if len < 6 then 0 else ((len - 2) / 4) * 4

theorem lastProbe_dvd4 (len : ℕ) : lastProbe len % 4 = 0 := by
  unfold lastProbe
  split_ifs <;> omega

/-- Every valid 48-bit magic position `b` (`b + 48 ≤ 8 * len`) has its canonical stride-4 probe
`q4 = i1bQ4 b` strictly positive, aligned to 4, at most `lastProbe len`, and in-bounds for a
2-byte load (`q4 + 2 ≤ len`). -/
theorem q4_bounds_of_valid (len b : ℕ) (hb : b + 48 ≤ 8 * len) :
    0 < i1bQ4 b ∧ i1bQ4 b ≤ lastProbe len ∧ i1bQ4 b + 2 ≤ len := by
  unfold i1bQ4 lastProbe
  have hlen : ¬ (len < 6) := by omega
  simp only [hlen, ite_false]
  omega

/-- Unique ownership: `b` lies in the 32-bit window `[8*q - 32, 8*q)` of an aligned `q > 0`
iff `i1bQ4 b = q`. -/
theorem mem_q4_window_iff (b q : ℕ) (hq4 : q % 4 = 0) (hq0 : 0 < q) :
    (8 * q - 32 ≤ b ∧ b < 8 * q) ↔ i1bQ4 b = q := by
  unfold i1bQ4
  omega

/-- **Pattern completeness for stride-4**: whenever `read48 data b = some m`, the 2-byte big-endian
load at canonical probe `q = i1bQ4 b` equals `pat16 m (8 * q - b)`. -/
theorem read48_matches_pat16 (data : List UInt8) (b : ℕ) (m : UInt64)
    (hr : read48 data b = some m) :
    readU16BE data (i1bQ4 b) = pat16 m (8 * i1bQ4 b - b) := by
  unfold read48 at hr
  split_ifs at hr with hle
  · have hm : m = UInt64.ofNat (readBitsNat data b 48) := (Option.some.inj hr).symm
    have hq := i1b_q2_covers_and_q4_matches b
    dsimp only at hq
    set q := i1bQ4 b
    set d := 8 * q - b
    have hd1 : 1 ≤ d := by omega
    have hd32 : d ≤ 32 := by omega
    have hsub := readBitsNat_subwindow data b 48 d 16 (by omega)
    rw [show b + d = 8 * q by omega, show 48 - (d + 16) = 32 - d by omega, readBitsNat_16] at hsub
    have hlt48 : readBitsNat data b 48 < 2 ^ 48 := readBitsNat_lt data b 48
    have hm_nat : m.toNat = readBitsNat data b 48 := by
      rw [hm, UInt64.toNat_ofNat', Nat.mod_eq_of_lt (by omega)]
    unfold readU16BE pat16
    rw [hm_nat, hsub]

/-- Executable 16-bit pattern-hit predicate matching `src/pooled.rs:89` (`BITSET` over `PATTERNS`
for block magics). -/
def hitBlock16 (u : UInt16) : Bool :=
  (List.range 32).any (fun idx => pat16 BLOCK_MAGIC (idx + 1) == u)

theorem hitBlock16_of_pat16 (d : ℕ) (hd1 : 1 ≤ d) (hd32 : d ≤ 32) :
    hitBlock16 (pat16 BLOCK_MAGIC d) = true := by
  unfold hitBlock16
  rw [List.any_eq_true]
  refine ⟨d - 1, List.mem_range.mpr (by omega), ?_⟩
  simp [show d - 1 + 1 = d by omega]

/-- Confirming all block magics owned by aligned probe `q` (`d = 32` down to `1`, so bit offsets
`8*q - d` are emitted strictly ascending, matching `src/pooled.rs:109-123`). -/
def confirmAt (data : List UInt8) (q : ℕ) : List ℕ :=
  let u := readU16BE data q
  if !hitBlock16 u then []
  else
    ((List.range 32).map (fun j => 8 * q - (32 - j))).filter fun b =>
      let d := 8 * q - b
      pat16 BLOCK_MAGIC d == u && read48 data b == some BLOCK_MAGIC

theorem confirmAt_eq_window (data : List UInt8) (q : ℕ) (hq4 : q % 4 = 0) (hq0 : 0 < q) :
    confirmAt data q =
      ((List.range 32).map (fun j => 8 * q - 32 + j)).filter
        (fun b => read48 data b == some BLOCK_MAGIC) := by
  have hmap : (List.range 32).map (fun j => 8 * q - (32 - j)) =
      (List.range 32).map (fun j => 8 * q - 32 + j) := by
    apply List.map_congr_left
    intro j hj
    rw [List.mem_range] at hj
    omega
  unfold confirmAt
  by_cases hhit : hitBlock16 (readU16BE data q) = true
  · simp only [hhit, Bool.not_true, Bool.false_eq_true, ite_false, hmap]
    apply List.filter_congr
    intro b hb
    rw [List.mem_map] at hb
    obtain ⟨j, hj, rfl⟩ := hb
    rw [List.mem_range] at hj
    by_cases hr : read48 data (8 * q - 32 + j) = some BLOCK_MAGIC
    · have hqeq : i1bQ4 (8 * q - 32 + j) = q :=
        (mem_q4_window_iff (8 * q - 32 + j) q hq4 hq0).mp (by omega)
      have hpat := read48_matches_pat16 data (8 * q - 32 + j) BLOCK_MAGIC hr
      rw [hqeq] at hpat
      simp [hr, hpat]
    · simp [hr]
  · simp only [hhit, Bool.not_false, ite_true]
    symm
    rw [List.filter_eq_nil_iff]
    intro b hb
    rw [List.mem_map] at hb
    obtain ⟨j, hj, rfl⟩ := hb
    rw [List.mem_range] at hj
    simp only [beq_iff_eq]
    intro hr
    have hqeq : i1bQ4 (8 * q - 32 + j) = q :=
      (mem_q4_window_iff (8 * q - 32 + j) q hq4 hq0).mp (by omega)
    have hpat := read48_matches_pat16 data (8 * q - 32 + j) BLOCK_MAGIC hr
    rw [hqeq] at hpat
    have htrue := hitBlock16_of_pat16 (8 * q - (8 * q - 32 + j)) (by omega) (by omega)
    rw [← hpat] at htrue
    exact hhit htrue

/-- Stride-4 aligned probes `q` in `(from_, to]` (both multiples of 4), clamped to `lastProbe`. -/
def stripeProbes (len from_ to_ : ℕ) : List ℕ :=
  let to' := min to_ (lastProbe len)
  if from_ < to' then
    (List.range ((to' - from_) / 4)).map (fun k => from_ + 4 * (k + 1))
  else
    []

/-- Stride-4 scanner over stripe `(from_, to]` matching `src/pooled.rs:146-180`. -/
def findBlocksStripe (data : List UInt8) (from_ to_ : ℕ) : List ℕ :=
  (stripeProbes data.length from_ to_).flatMap (confirmAt data)

private theorem range_map_flatMap_stride (a m : ℕ) :
    ((List.range m).map (fun k => a + 4 * (k + 1))).flatMap
      (fun q => (List.range 32).map (fun j => 8 * q - 32 + j)) =
    (List.range (32 * m)).map (fun t => 8 * a + t) := by
  induction m with
  | zero => simp
  | succ m ih =>
    rw [List.range_succ (n := m), List.map_append, List.flatMap_append, ih]
    simp only [List.map_singleton, List.flatMap_singleton]
    have hlast : (List.range 32).map (fun j => 8 * (a + 4 * (m + 1)) - 32 + j) =
        (List.range 32).map (fun j => 8 * a + (32 * m + j)) := by
      apply List.map_congr_left
      intro j _
      omega
    rw [hlast]
    rw [show 32 * (m + 1) = 32 * m + 32 by omega, List.range_add, List.map_append, List.map_map]
    congr 1

/-- **Theorem (`findBlocksStripe_eq_reference`)**: for any aligned stripe `(from_, to]`
(`4 ∣ from_`, `4 ∣ to_`), `findBlocksStripe` emits the exact ascending sublist of
`referenceBitScan data` whose canonical `q4` lies in `(from_, to]`. -/
theorem findBlocksStripe_eq_reference (data : List UInt8) (from_ to_ : ℕ)
    (hfrom : from_ % 4 = 0) (hto : to_ % 4 = 0) :
    findBlocksStripe data from_ to_ =
      (referenceBitScan data).filter (fun b => decide (from_ < i1bQ4 b ∧ i1bQ4 b ≤ to_)) := by
  set to' := min to_ (lastProbe data.length)
  have hto'4 : to' % 4 = 0 := by
    have hl := lastProbe_dvd4 data.length
    simp only [to', Nat.min_def]
    split_ifs <;> omega
  unfold findBlocksStripe stripeProbes
  dsimp only
  have hmem_iff : ∀ b, b ∈ (referenceBitScan data).filter
      (fun b => decide (from_ < i1bQ4 b ∧ i1bQ4 b ≤ to_)) ↔
      (read48 data b = some BLOCK_MAGIC ∧ from_ < i1bQ4 b ∧ i1bQ4 b ≤ to') := by
    intro b
    simp only [List.mem_filter, mem_referenceBitScan_iff, decide_eq_true_eq]
    constructor
    · intro ⟨hr, hf, ht⟩
      have hbd : b + 48 ≤ 8 * data.length := by
        unfold read48 at hr; split_ifs at hr with hle; exact hle
      have hql := (q4_bounds_of_valid data.length b hbd).2.1
      exact ⟨hr, hf, Nat.le_min.mpr ⟨ht, hql⟩⟩
    · intro ⟨hr, hf, ht⟩
      exact ⟨hr, hf, le_trans ht (Nat.min_le_left _ _)⟩
  by_cases hlt : from_ < to'
  · simp only [show min to_ (lastProbe data.length) = to' from rfl, hlt, ite_true]
    have hcongr : ((List.range ((to' - from_) / 4)).map (fun k => from_ + 4 * (k + 1))).flatMap
        (confirmAt data) =
        (((List.range ((to' - from_) / 4)).map (fun k => from_ + 4 * (k + 1))).flatMap
          (fun q => (List.range 32).map (fun j => 8 * q - 32 + j))).filter
          (fun b => read48 data b == some BLOCK_MAGIC) := by
      rw [List.filter_flatMap]
      apply List.flatMap_congr
      intro q hq
      rw [List.mem_map] at hq
      obtain ⟨k, _, rfl⟩ := hq
      exact confirmAt_eq_window data (from_ + 4 * (k + 1)) (by omega) (by omega)
    rw [hcongr, range_map_flatMap_stride]
    apply eq_of_pairwise_lt_mem_iff
    · exact ((List.pairwise_lt_range.map (f := fun t => 8 * from_ + t)
        (fun _ _ hxy => by omega)).filter _)
    · exact (referenceBitScan_pairwise_lt data).filter _
    · intro b
      rw [hmem_iff, List.mem_filter, List.mem_map]
      simp only [List.mem_range, beq_iff_eq]
      constructor
      · intro ⟨⟨t, ht, hbt⟩, hr⟩
        refine ⟨hr, ?_, ?_⟩
        · unfold i1bQ4; omega
        · unfold i1bQ4; omega
      · intro ⟨hr, hf, ht⟩
        refine ⟨⟨b - 8 * from_, ?_, ?_⟩, hr⟩
        · unfold i1bQ4 at hf ht; omega
        · unfold i1bQ4 at hf; omega
  · simp only [show min to_ (lastProbe data.length) = to' from rfl, hlt, ite_false, List.flatMap_nil]
    symm
    rw [List.filter_eq_nil_iff]
    intro b hb
    rw [mem_referenceBitScan_iff] at hb
    have hbd : b + 48 ≤ 8 * data.length := by
      unfold read48 at hb; split_ifs at hb with hle; exact hle
    have hql := (q4_bounds_of_valid data.length b hbd).2.1
    simp only [decide_eq_true_eq]
    intro ⟨hf, ht⟩
    have : i1bQ4 b ≤ to' := Nat.le_min.mpr ⟨ht, hql⟩
    omega

/-- Parallel disjoint-stripe block magic scan (`src/pooled.rs:184-205`). -/
def blockMagicsParallel (data : List UInt8) (threads : ℕ) : List ℕ :=
  let last := lastProbe data.length
  let t := max threads 1
  let stripe := max (((last + t - 1) / t + 3) / 4) 1 * 4
  ((List.range t).map fun i =>
    findBlocksStripe data (min (i * stripe) last) (min ((i + 1) * stripe) last)).flatten

/-- **Theorem (`blockMagicsParallel_eq_reference`)**: parallel stripe scanning across any
thread count `threads` produces the exact same strictly ascending candidate list as exhaustive
bit-by-bit scanning `referenceBitScan data` (zero false negatives, zero duplicates). -/
theorem blockMagicsParallel_eq_reference (data : List UInt8) (threads : ℕ) :
    blockMagicsParallel data threads = referenceBitScan data := by
  unfold blockMagicsParallel
  set last := lastProbe data.length
  set t := max threads 1
  set stripe := max (((last + t - 1) / t + 3) / 4) 1 * 4
  have hlast4 : last % 4 = 0 := lastProbe_dvd4 data.length
  have hstripe4 : stripe % 4 = 0 := by simp [stripe]
  have ht_pos : 1 ≤ t := Nat.le_max_right threads 1
  have hcover : last ≤ t * stripe := by
    have h1 : (last + t - 1) / t ≤ ((last + t - 1) / t + 3) / 4 * 4 := by omega
    have h2 : ((last + t - 1) / t + 3) / 4 * 4 ≤ stripe := by
      simp only [stripe]
      exact Nat.mul_le_mul_right 4 (Nat.le_max_left _ _)
    have h3 : (last + t - 1) / t ≤ stripe := le_trans h1 h2
    have h4 : last ≤ t * ((last + t - 1) / t) := by
      have hmod := Nat.div_add_mod (last + t - 1) t
      have hlt := Nat.mod_lt (last + t - 1) (by omega : 0 < t)
      omega
    exact le_trans h4 (Nat.mul_le_mul_left t h3)
  have hpart : ∀ k ≤ t,
      ((List.range k).map fun i =>
        findBlocksStripe data (min (i * stripe) last) (min ((i + 1) * stripe) last)).flatten =
      (referenceBitScan data).filter
        (fun b => decide (0 < i1bQ4 b ∧ i1bQ4 b ≤ min (k * stripe) last)) := by
    intro k hk
    induction k with
    | zero =>
      simp only [List.range_zero, List.map_nil, List.flatten_nil, Nat.zero_mul, Nat.zero_min]
      symm
      rw [List.filter_eq_nil_iff]
      intro b _
      simp
      omega
    | succ k ih =>
      rw [List.range_succ (n := k), List.map_append, List.flatten_append, ih (by omega)]
      simp only [List.map_singleton, List.flatten_singleton]
      have hks4 : (k * stripe) % 4 = 0 := by
        rw [Nat.mul_mod, hstripe4]; simp
      have hk1s4 : ((k + 1) * stripe) % 4 = 0 := by
        rw [Nat.mul_mod, hstripe4]; simp
      have ha4 : min (k * stripe) last % 4 = 0 := by
        simp only [Nat.min_def]; split_ifs <;> omega
      have hb4 : min ((k + 1) * stripe) last % 4 = 0 := by
        simp only [Nat.min_def]; split_ifs <;> omega
      rw [findBlocksStripe_eq_reference data _ _ ha4 hb4]
      apply eq_of_pairwise_lt_mem_iff
      · apply List.pairwise_append.mpr
        refine ⟨(referenceBitScan_pairwise_lt data).filter _,
                (referenceBitScan_pairwise_lt data).filter _, ?_⟩
        intro x hx y hy
        rw [List.mem_filter] at hx hy
        have hqx : i1bQ4 x ≤ min (k * stripe) last := (decide_eq_true_iff.mp hx.2).2
        have hqy : min (k * stripe) last < i1bQ4 y := (decide_eq_true_iff.mp hy.2).1
        have hltq : i1bQ4 x < i1bQ4 y := lt_of_le_of_lt hqx hqy
        unfold i1bQ4 at hltq
        omega
      · exact (referenceBitScan_pairwise_lt data).filter _
      · intro b
        simp only [List.mem_append, List.mem_filter, decide_eq_true_eq]
        have hmono : min (k * stripe) last ≤ min ((k + 1) * stripe) last := by
          have : k * stripe ≤ (k + 1) * stripe := Nat.mul_le_mul_right stripe (by omega)
          omega
        constructor
        · rintro (⟨hm, h0, h1⟩ | ⟨hm, h1, h2⟩)
          · exact ⟨hm, h0, le_trans h1 hmono⟩
          · exact ⟨hm, by omega, h2⟩
        · intro ⟨hm, h0, h2⟩
          by_cases hle : i1bQ4 b ≤ min (k * stripe) last
          · exact Or.inl ⟨hm, h0, hle⟩
          · exact Or.inr ⟨hm, Nat.lt_of_not_ge hle, h2⟩
  rw [hpart t (le_refl t), Nat.min_eq_right hcover]
  rw [List.filter_eq_self]
  intro b hb
  rw [mem_referenceBitScan_iff] at hb
  have hbd : b + 48 ≤ 8 * data.length := by
    unfold read48 at hb; split_ifs at hb with hle; exact hle
  have ⟨hpos, hle, _⟩ := q4_bounds_of_valid data.length b hbd
  have hle' : i1bQ4 b ≤ last := hle
  simp [hpos, hle']

/-! ## 3. Stride-2 AVX2 16-Pattern 3-Byte Bloom Scanner (`src/magic_avx2.rs`) -/

/-- The 24-bit big-endian subwindow of a 48-bit magic at offset `d ∈ 8..=23`
(`src/magic_avx2.rs:14`). -/
def pat24 (magic : UInt64) (d : ℕ) : ℕ :=
  (magic.toNat / 2 ^ (24 - d)) % 2 ^ 24

/-- Pattern table `PAT16` from `src/magic_avx2.rs:8-26` (indexed `i = 0..15`, `d = i + 8`). -/
def pat16Bytes (i : ℕ) : UInt8 × UInt8 × UInt8 :=
  let v := pat24 BLOCK_MAGIC (i + 8)
  (UInt8.ofNat ((v / 65536) % 256), UInt8.ofNat ((v / 256) % 256), UInt8.ofNat (v % 256))

/-- The 5 nibble-shuffle bloom lookup tables built in `src/magic_avx2.rs:89-101`. -/
def bloomMask (f : UInt8 × UInt8 × UInt8 → ℕ) (nib : ℕ) : UInt8 :=
  (List.range 16).foldl
    (fun acc i => if f (pat16Bytes i) == nib then acc ||| (1 <<< UInt8.ofNat (i % 8)) else acc)
    0

/-- Exact software model of the AVX2 nibble-shuffle bloom test (`src/magic_avx2.rs:118-127`). -/
def bloomAvx2Hit (b0 b1 b2 : UInt8) : Bool :=
  let m0 := bloomMask (fun p => p.1.toNat % 16) (b0.toNat % 16) &&&
            bloomMask (fun p => p.1.toNat / 16) (b0.toNat / 16)
  let m1 := bloomMask (fun p => p.2.1.toNat % 16) (b1.toNat % 16) &&&
            bloomMask (fun p => p.2.1.toNat / 16) (b1.toNat / 16)
  let m2 := bloomMask (fun p => p.2.2.toNat % 16) (b2.toNat % 16)
  (m0 &&& m1 &&& m2) != 0

/-- **Theorem (`bloomAvx2_no_false_negatives`)**: every one of the 16 stride-2 3-byte patterns
passes the exact nibble-shuffle bloom filter from `src/magic_avx2.rs:89-128`. -/
theorem bloomAvx2_no_false_negatives :
    ∀ i : Fin 16,
      let p := pat16Bytes i.val
      bloomAvx2Hit p.1 p.2.1 p.2.2 = true := by
  decide

/-- **Pattern completeness for stride-2**: whenever `read48 data b = some BLOCK_MAGIC`,
the 3-byte window `data[q2..q2+3]` at canonical even offset `q2 = i1bQ2 b` equals
`pat16Bytes (8 * q2 - b - 8)` and passes `bloomAvx2Hit`. -/
theorem read48_matches_pat24 (data : List UInt8) (b : ℕ)
    (hr : read48 data b = some BLOCK_MAGIC) :
    let q2 := i1bQ2 b
    let d := 8 * q2 - b
    8 ≤ d ∧ d ≤ 23 ∧
    readU24BE data q2 = pat24 BLOCK_MAGIC d ∧
    bloomAvx2Hit (data.getD q2 0) (data.getD (q2 + 1) 0) (data.getD (q2 + 2) 0) = true := by
  unfold read48 at hr
  split_ifs at hr with hle
  · have hm : BLOCK_MAGIC = UInt64.ofNat (readBitsNat data b 48) := (Option.some.inj hr).symm
    have hq := i1b_q2_covers_and_q4_matches b
    dsimp only at hq
    set q2 := i1bQ2 b
    set d := 8 * q2 - b
    have hd8 : 8 ≤ d := by omega
    have hd23 : d ≤ 23 := by omega
    have hsub := readBitsNat_subwindow data b 48 d 24 (by omega)
    rw [show b + d = 8 * q2 by omega, show 48 - (d + 24) = 24 - d by omega, readBitsNat_24] at hsub
    have hlt48 : readBitsNat data b 48 < 2 ^ 48 := readBitsNat_lt data b 48
    have hm_nat : BLOCK_MAGIC.toNat = readBitsNat data b 48 := by
      rw [hm, UInt64.toNat_ofNat', Nat.mod_eq_of_lt (by omega)]
    have h24 : readU24BE data q2 = pat24 BLOCK_MAGIC d := by
      unfold pat24; rw [hm_nat, hsub]
    refine ⟨hd8, hd23, h24, ?_⟩
    have hi : d - 8 < 16 := by omega
    have hbloom := bloomAvx2_no_false_negatives ⟨d - 8, hi⟩
    have hb0 := (data.getD q2 0).toNat_lt
    have hb1 := (data.getD (q2 + 1) 0).toNat_lt
    have hb2 := (data.getD (q2 + 2) 0).toNat_lt
    have heq0 : data.getD q2 0 = (pat16Bytes (d - 8)).1 := by
      apply UInt8.eq_of_toBitVec_eq; apply BitVec.eq_of_toNat_eq
      change (data.getD q2 0).toNat = (pat16Bytes (d - 8)).1.toNat
      simp only [pat16Bytes, show d - 8 + 8 = d by omega, ← h24, readU24BE, UInt8.toNat_ofNat']
      omega
    have heq1 : data.getD (q2 + 1) 0 = (pat16Bytes (d - 8)).2.1 := by
      apply UInt8.eq_of_toBitVec_eq; apply BitVec.eq_of_toNat_eq
      change (data.getD (q2 + 1) 0).toNat = (pat16Bytes (d - 8)).2.1.toNat
      simp only [pat16Bytes, show d - 8 + 8 = d by omega, ← h24, readU24BE, UInt8.toNat_ofNat']
      omega
    have heq2 : data.getD (q2 + 2) 0 = (pat16Bytes (d - 8)).2.2 := by
      apply UInt8.eq_of_toBitVec_eq; apply BitVec.eq_of_toNat_eq
      change (data.getD (q2 + 2) 0).toNat = (pat16Bytes (d - 8)).2.2.toNat
      simp only [pat16Bytes, show d - 8 + 8 = d by omega, ← h24, readU24BE, UInt8.toNat_ofNat']
      omega
    rw [heq0, heq1, heq2]
    exact hbloom

/-- Unique ownership for stride-2: `b` lies in the valid subwindow owned by even `q2 ≥ 2`
(`b + 8 ≤ 8 * q2 ∧ 8 * q2 ≤ b + 23`) iff `i1bQ2 b = q2`. -/
theorem mem_q2_window_iff (b q2 : ℕ) (hq2 : q2 % 2 = 0) :
    (b + 8 ≤ 8 * q2 ∧ 8 * q2 ≤ b + 23) ↔ i1bQ2 b = q2 := by
  unfold i1bQ2
  omega

/-- Ascending candidate bit offsets owned by even `q2` (`d = 23` down to `8`, skipping `d > 8 * q2`,
matching `if bit_q < d as u64 { continue; }` at `src/magic_avx2.rs:36-40`). -/
def q2WindowBits (q2 : ℕ) : List ℕ :=
  ((List.range 16).filter (fun j => decide (23 - j ≤ 8 * q2))).map (fun j => 8 * q2 - (23 - j))

/-- Confirming block magics at even offset `q2` belonging to stripe `(from_, to]`
(`src/magic_avx2.rs:30-47`). -/
def confirm16At (data : List UInt8) (q2 from_ to_ : ℕ) : List ℕ :=
  let b0 := data.getD q2 0
  let b1 := data.getD (q2 + 1) 0
  let b2 := data.getD (q2 + 2) 0
  if !bloomAvx2Hit b0 b1 b2 then []
  else
    let u24 := readU24BE data q2
    (q2WindowBits q2).filter fun b =>
      let d := 8 * q2 - b
      let q4 := i1bQ4 b
      pat24 BLOCK_MAGIC d == u24 &&
      decide (from_ < q4 ∧ q4 ≤ to_) &&
      read48 data b == some BLOCK_MAGIC

/-- Exact software model of `src/magic_avx2.rs::find_blocks_avx2_stride2` on stripe `(from_, to]`. -/
def findBlocksStride2 (data : List UInt8) (from_ to_ : ℕ) : List ℕ :=
  let len := data.length
  if len < 6 then []
  else
    let toClamped := min to_ (lastProbe len)
    if from_ + 4 > toClamped then []
    else
      let to2 := ((len - 3) / 2) * 2
      let scanEnd := min (toClamped + 2) to2
      let qStart := max from_ 2
      if qStart > scanEnd then []
      else
        let count := (scanEnd - qStart) / 2 + 1
        ((List.range count).map (fun k => qStart + 2 * k)).flatMap
          (fun q2 => confirm16At data q2 from_ toClamped)

private theorem mem_q2WindowBits_iff (q2 b : ℕ) (hq2 : q2 % 2 = 0) :
    b ∈ q2WindowBits q2 ↔ i1bQ2 b = q2 := by
  unfold q2WindowBits
  rw [List.mem_map]
  simp only [List.mem_filter, List.mem_range, decide_eq_true_eq]
  rw [← mem_q2_window_iff b q2 hq2]
  constructor
  · rintro ⟨j, ⟨hj16, hle⟩, rfl⟩
    omega
  · intro ⟨h1, h2⟩
    have hd1 : 8 ≤ 8 * q2 - b := by omega
    have hd2 : 8 * q2 - b ≤ 23 := by omega
    refine ⟨23 - (8 * q2 - b), ⟨by omega, by omega⟩, by omega⟩

private theorem q2WindowBits_pairwise_lt (q2 : ℕ) :
    (q2WindowBits q2).Pairwise (· < ·) := by
  unfold q2WindowBits
  have hfilt : ((List.range 16).filter (fun j => decide (23 - j ≤ 8 * q2))).Pairwise
      (fun a b => a < b ∧ a < 16 ∧ b < 16 ∧ 23 - a ≤ 8 * q2 ∧ 23 - b ≤ 8 * q2) := by
    have hr := (List.pairwise_lt_range (n := 16)).filter (fun j => decide (23 - j ≤ 8 * q2))
    rw [List.pairwise_iff_getElem] at hr ⊢
    intro i j hi hj hij
    have hlt := hr i j hi hj hij
    have hi_mem := List.getElem_mem hi
    have hj_mem := List.getElem_mem hj
    rw [List.mem_filter, List.mem_range, decide_eq_true_eq] at hi_mem hj_mem
    exact ⟨hlt, hi_mem.1, hj_mem.1, hi_mem.2, hj_mem.2⟩
  rw [List.pairwise_map]
  exact hfilt.imp fun {a b} ⟨hab, ha16, hb16, ha, hb⟩ => by omega

private theorem confirm16At_eq_window (data : List UInt8) (q2 from_ to_ : ℕ)
    (hq2 : q2 % 2 = 0) :
    confirm16At data q2 from_ to_ =
      (q2WindowBits q2).filter
        (fun b => decide (from_ < i1bQ4 b ∧ i1bQ4 b ≤ to_) && read48 data b == some BLOCK_MAGIC) := by
  unfold confirm16At
  by_cases hhit : bloomAvx2Hit (data.getD q2 0) (data.getD (q2 + 1) 0) (data.getD (q2 + 2) 0) = true
  · simp only [hhit, Bool.not_true, Bool.false_eq_true, ite_false]
    apply List.filter_congr
    intro b hb
    have hqeq : i1bQ2 b = q2 := (mem_q2WindowBits_iff q2 b hq2).mp hb
    by_cases hr : read48 data b = some BLOCK_MAGIC
    · have ⟨_, _, h24, _⟩ := read48_matches_pat24 data b hr
      rw [hqeq] at h24
      simp [hr, h24]
    · simp [beq_eq_false_iff_ne.mpr hr]
  · simp only [hhit, Bool.not_false, ite_true]
    symm
    rw [List.filter_eq_nil_iff]
    intro b hb
    have hqeq : i1bQ2 b = q2 := (mem_q2WindowBits_iff q2 b hq2).mp hb
    simp only [Bool.and_eq_true, beq_iff_eq]
    intro ⟨_, hr⟩
    have ⟨_, _, _, hbl⟩ := read48_matches_pat24 data b hr
    rw [hqeq] at hbl
    exact hhit hbl

private theorem flatMap_q2WindowBits_pairwise_lt (qStart m : ℕ) (hq2 : qStart % 2 = 0) :
    (((List.range m).map (fun k => qStart + 2 * k)).flatMap q2WindowBits).Pairwise (· < ·) := by
  induction m with
  | zero => simp
  | succ m ih =>
    rw [List.range_succ (n := m), List.map_append, List.flatMap_append]
    simp only [List.map_singleton, List.flatMap_singleton]
    apply List.pairwise_append.mpr
    refine ⟨ih, q2WindowBits_pairwise_lt _, ?_⟩
    intro x hx y hy
    rw [List.mem_flatMap] at hx
    obtain ⟨q1, hq1, hx1⟩ := hx
    rw [List.mem_map] at hq1
    obtain ⟨k, hk, rfl⟩ := hq1
    rw [List.mem_range] at hk
    have hxq : i1bQ2 x = qStart + 2 * k := (mem_q2WindowBits_iff (qStart + 2 * k) x (by omega)).mp hx1
    have hyq : i1bQ2 y = qStart + 2 * m := (mem_q2WindowBits_iff (qStart + 2 * m) y (by omega)).mp hy
    have hltq : i1bQ2 x < i1bQ2 y := by omega
    unfold i1bQ2 at hltq
    omega

/-- **Theorem (`findBlocksStride2_eq_scalar`)**: the AVX2 stride-2 16-pattern bloom scanner
(`src/magic_avx2.rs`) emits the **exact same list** as the scalar stride-4 scanner
(`src/pooled.rs`) on every aligned stripe `(from_, to]` and every byte buffer `data`. -/
theorem findBlocksStride2_eq_scalar (data : List UInt8) (from_ to_ : ℕ)
    (hfrom : from_ % 4 = 0) (hto : to_ % 4 = 0) :
    findBlocksStride2 data from_ to_ = findBlocksStripe data from_ to_ := by
  rw [findBlocksStripe_eq_reference data from_ to_ hfrom hto]
  unfold findBlocksStride2
  set len := data.length
  by_cases hlen : len < 6
  · simp only [hlen, ite_true]
    symm
    rw [List.filter_eq_nil_iff]
    intro b hb
    rw [mem_referenceBitScan_iff] at hb
    unfold read48 at hb
    split_ifs at hb with hle
    · omega
  · simp only [hlen, ite_false]
    set toClamped := min to_ (lastProbe len)
    have htc4 : toClamped % 4 = 0 := by
      have hl := lastProbe_dvd4 len
      simp only [toClamped, Nat.min_def]
      split_ifs <;> omega
    by_cases hgt : from_ + 4 > toClamped
    · simp only [hgt, ite_true]
      symm
      rw [List.filter_eq_nil_iff]
      intro b hb
      rw [mem_referenceBitScan_iff] at hb
      have hbd : b + 48 ≤ 8 * len := by
        unfold read48 at hb; split_ifs at hb with hle; exact hle
      have hql := (q4_bounds_of_valid len b hbd).2.1
      have hq4 := (i1b_q2_covers_and_q4_matches b).2.2.2.1
      simp only [decide_eq_true_eq]
      intro ⟨hf, ht⟩
      have : i1bQ4 b ≤ toClamped := Nat.le_min.mpr ⟨ht, hql⟩
      omega
    · simp only [hgt, ite_false]
      set to2 := ((len - 3) / 2) * 2
      set scanEnd := min (toClamped + 2) to2
      set qStart := max from_ 2
      have hqs2 : qStart % 2 = 0 := by simp only [qStart, Nat.max_def]; split_ifs <;> omega
      have hqs_ge : 2 ≤ qStart := Nat.le_max_right from_ 2
      have hse2 : scanEnd % 2 = 0 := by simp only [scanEnd, to2, Nat.min_def]; split_ifs <;> omega
      have hle_scan : qStart ≤ scanEnd := by
        have hlp : lastProbe len = ((len - 2) / 4) * 4 := by unfold lastProbe; simp [hlen]
        have : toClamped ≤ lastProbe len := Nat.min_le_right _ _
        omega
      simp only [show ¬ (qStart > scanEnd) by omega, ite_false]
      have hcongr :
          ((List.range ((scanEnd - qStart) / 2 + 1)).map (fun k => qStart + 2 * k)).flatMap
            (fun q2 => confirm16At data q2 from_ toClamped) =
          (((List.range ((scanEnd - qStart) / 2 + 1)).map (fun k => qStart + 2 * k)).flatMap
            q2WindowBits).filter
            (fun b => decide (from_ < i1bQ4 b ∧ i1bQ4 b ≤ toClamped) &&
              read48 data b == some BLOCK_MAGIC) := by
        rw [List.filter_flatMap]
        apply List.flatMap_congr
        intro q2 hq2
        rw [List.mem_map] at hq2
        obtain ⟨k, _, rfl⟩ := hq2
        exact confirm16At_eq_window data (qStart + 2 * k) from_ toClamped (by omega)
      rw [hcongr]
      apply eq_of_pairwise_lt_mem_iff
      · exact (flatMap_q2WindowBits_pairwise_lt qStart _ hqs2).filter _
      · exact (referenceBitScan_pairwise_lt data).filter _
      · intro b
        rw [List.mem_filter, List.mem_filter, mem_referenceBitScan_iff, List.mem_flatMap]
        simp only [Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq]
        constructor
        · intro ⟨_, ⟨hf, ht⟩, hr⟩
          exact ⟨hr, hf, le_trans ht (Nat.min_le_left _ _)⟩
        · intro ⟨hr, hf, ht⟩
          have hbd : b + 48 ≤ 8 * len := by
            unfold read48 at hr; split_ifs at hr with hle; exact hle
          have hql := (q4_bounds_of_valid len b hbd).2.1
          have htc_le : i1bQ4 b ≤ toClamped := Nat.le_min.mpr ⟨ht, hql⟩
          have hiff := (i1b_stripe_filter_iff b from_ toClamped hfrom htc4).mpr ⟨hf, htc_le⟩
          have hcov := i1b_q2_covers_and_q4_matches b
          dsimp only at hcov
          have hq2_ge2 : 2 ≤ i1bQ2 b := by unfold i1bQ2; omega
          have hq2_to2 : i1bQ2 b ≤ to2 := by
            have : 8 * i1bQ2 b ≤ b + 23 := by omega
            have : i1bQ2 b % 2 = 0 := hcov.1
            omega
          have hq2_lo : qStart ≤ i1bQ2 b := Nat.max_le.mpr ⟨hiff.1, hq2_ge2⟩
          have hq2_hi : i1bQ2 b ≤ scanEnd := Nat.le_min.mpr ⟨hiff.2.1, hq2_to2⟩
          refine ⟨⟨i1bQ2 b, ?_, (mem_q2WindowBits_iff (i1bQ2 b) b hcov.1).mpr rfl⟩,
                  ⟨hf, htc_le⟩, hr⟩
          rw [List.mem_map]
          refine ⟨(i1bQ2 b - qStart) / 2, List.mem_range.mpr (by omega), by omega⟩

/-! ## 4. Bounded Dense-Magic Candidate Collection & Speculative Stream Header Guess -/

/-- Bounded candidate collection (`src/placed/contiguous.rs:40`, `src/pooled/par_fused.rs:85`):
returns `some cands` only when the total candidate count stays within `maxBlocks`. -/
def boundedCandidates (data : List UInt8) (workers maxBlocks : ℕ) : Option (List ℕ) :=
  if (blockMagicsParallel data workers).length ≤ maxBlocks then
    some (blockMagicsParallel data workers)
  else
    none

theorem boundedCandidates_sound (data : List UInt8) (workers maxBlocks : ℕ) (cs : List ℕ)
    (h : boundedCandidates data workers maxBlocks = some cs) :
    cs = referenceBitScan data ∧ cs.length ≤ maxBlocks := by
  unfold boundedCandidates at h
  split_ifs at h with hle
  · cases h
    rw [blockMagicsParallel_eq_reference] at hle ⊢
    exact ⟨rfl, hle⟩

/-- Speculative stream level header probe (`src/pooled.rs:210-218`):
checks for `"BZh1"`..`"BZh9"` immediately preceding a byte-aligned `bit ≥ 32`. -/
def headerLevel (data : List UInt8) (bit : ℕ) : Option ℕ :=
  if bit % 8 == 0 && 32 ≤ bit then
    let atByte := bit / 8
    if atByte ≤ data.length then
      let b0 := data.getD (atByte - 4) 0
      let b1 := data.getD (atByte - 3) 0
      let b2 := data.getD (atByte - 2) 0
      let b3 := data.getD (atByte - 1) 0
      if b0 == 0x42 && b1 == 0x5A && b2 == 0x68 && 0x31 ≤ b3 && b3 ≤ 0x39 then
        some (b3.toNat - 0x30)
      else none
    else none
  else none

/-- Speculative level assignment across sorted candidates (`src/pooled.rs:274-283`). -/
def guessLevels (data : List UInt8) (cands : List ℕ) : List ℕ :=
  (cands.foldl (fun (acc : List ℕ × ℕ) bit =>
    let lvl := match headerLevel data bit with
      | some l => l
      | none => acc.2
    (lvl :: acc.1, lvl)) ([], 9)).1.reverse

theorem guessLevels_length (data : List UInt8) (cands : List ℕ) :
    (guessLevels data cands).length = cands.length := by
  unfold guessLevels
  have h : ∀ (cs : List ℕ) (acc : List ℕ) (cur : ℕ),
      (cs.foldl (fun (st : List ℕ × ℕ) bit =>
        let lvl := match headerLevel data bit with | some l => l | none => st.2
        (lvl :: st.1, lvl)) (acc, cur)).1.length = acc.length + cs.length := by
    intro cs
    induction cs with
    | nil => intro acc cur; simp
    | cons c cs ih =>
      intro acc cur
      simp only [List.foldl_cons]
      rw [ih]
      simp; omega
  rw [List.length_reverse, h, List.length_nil, Nat.zero_add]

/-! ## 5. Kernel-Checked Concrete Differential Witnesses (`by decide`) -/

def plantMagic (buf : List UInt8) (bit : ℕ) (magic : UInt64) : List UInt8 :=
  (List.range 48).foldl (fun arr j =>
    let pos := bit + j
    let byteIdx := pos / 8
    let shift := 7 - pos % 8
    let v : UInt8 := UInt8.ofNat ((magic.toNat / 2 ^ (47 - j)) % 2)
    let cur := arr.getD byteIdx 0
    let mask : UInt8 := 1 <<< UInt8.ofNat shift
    let next : UInt8 := if v == 1 then cur ||| mask else cur &&& (~~~mask)
    arr.set byteIdx next) buf

/-- Concrete 20-byte buffer with `BLOCK_MAGIC` planted at bit 0 and bit 53, and `END_MAGIC`
planted at bit 103. -/
def sampleMagicBuf : List UInt8 :=
  [0x31, 0x41, 0x59, 0x26, 0x53, 0x59, 0xA1, 0x8A, 0x0A, 0xC9,
   0x32, 0x9A, 0xCC, 0x2E, 0xE4, 0x8A, 0x70, 0xA1, 0x21, 0xA5]

theorem sampleMagic_read_checks :
    read48 sampleMagicBuf 0 = some BLOCK_MAGIC ∧
    read48Word sampleMagicBuf 0 = some BLOCK_MAGIC ∧
    read48 sampleMagicBuf 53 = some BLOCK_MAGIC ∧
    read48Word sampleMagicBuf 53 = some BLOCK_MAGIC ∧
    read48 sampleMagicBuf 103 = some END_MAGIC := by
  decide

theorem sampleMagic_scan_checks :
    blockMagicsParallel sampleMagicBuf 1 = [0, 53] ∧
    blockMagicsParallel sampleMagicBuf 3 = [0, 53] ∧
    findBlocksStripe sampleMagicBuf 4 12 = [53] := by
  decide

theorem sampleMagic_stride2_and_ref_eq :
    referenceBitScan sampleMagicBuf = [0, 53] ∧
    findBlocksStride2 sampleMagicBuf 0 (lastProbe sampleMagicBuf.length) = [0, 53] ∧
    findBlocksStride2 sampleMagicBuf 4 12 = [53] := by
  have href : referenceBitScan sampleMagicBuf = [0, 53] := by
    rw [← blockMagicsParallel_eq_reference sampleMagicBuf 1]
    exact sampleMagic_scan_checks.1
  have h1 : findBlocksStride2 sampleMagicBuf 0 (lastProbe sampleMagicBuf.length) =
      findBlocksStripe sampleMagicBuf 0 (lastProbe sampleMagicBuf.length) :=
    findBlocksStride2_eq_scalar sampleMagicBuf 0 (lastProbe sampleMagicBuf.length)
      (by decide) (lastProbe_dvd4 _)
  have hfull : findBlocksStripe sampleMagicBuf 0 (lastProbe sampleMagicBuf.length) = [0, 53] := by
    rw [findBlocksStripe_eq_reference sampleMagicBuf 0 (lastProbe sampleMagicBuf.length)
      (by decide) (lastProbe_dvd4 _), href]
    decide
  have h2 : findBlocksStride2 sampleMagicBuf 4 12 = findBlocksStripe sampleMagicBuf 4 12 :=
    findBlocksStride2_eq_scalar sampleMagicBuf 4 12 (by decide) (by decide)
  exact ⟨href, h1.trans hfull, h2.trans sampleMagic_scan_checks.2.2⟩

end LeanBwt.Parallel
