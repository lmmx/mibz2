module

public import LeanBwt.FrontEnd.Errors
public import Mathlib.Data.Nat.Bitwise

/-!
# MSB-First bzip2 Bitstream Specification and Register-Buffer Equivalence

Formalizes two views of bzip2's MSB-first bitstream over a byte list `data : List UInt8`:

1. **Pure specification (`bitAt`, `readBits`, `BitCursor`)**: bit `k` is MSB-first inside
   byte `k / 8`, zero-padded past `8 * data.length`, with explicit `overran` predicate
   `pos > 8 * data.length`.
2. **Register-buffered reader (`BitReg`)**: faithful model of `src/bits.rs`'s `Reg`
   (`pos`, `buf : u64`, `live : u32`), including both the unmasked-OR 8-byte big-endian
   fast `refill` (`buf |= v >> live`, `take = (63 - live) >> 3`) and the byte-at-a-time
   zero-padded `refillSlow`.

## Main Theorems

- `readBits_add`, `readBits_div_pow`, `readBits_mod_pow`, `readBits_byte`, `readBits_be64`:
  exact field splitting, byte alignment, and 64-bit big-endian loading.
- `BitReg.Inv`: captures the exact `src/bits.rs` invariant (top `live` bits exact, low
  `64 - live` bits either zero or already matching the next input bits, and the non-underflow
  invariant `bytePos + 8 ≤ data.length → live ≤ 63`).
- `BitReg.at_inv`, `BitReg.refill_inv`, `BitReg.refill_bitPos`, `BitReg.refill_live_ge`,
  `BitReg.peekLive_eq_readBits`, `BitReg.peek_eq_readBits`, `BitReg.skip_inv`,
  `BitReg.bits_eq_readBits`, `BitReg.overran_iff`: full simulation proof that every
  sequence of `BitReg` operations reads the exact same bits, advances to the exact same
  `bitPos`, and agrees on `overran` with the pure specification.
-/

@[expose] public section

namespace LeanBwt.FrontEnd

/-- Byte at index `idx` of `data`, zero-padded past the end (matching `data.get(pos).copied().unwrap_or(0)`). -/
def getByte (data : List UInt8) (idx : Nat) : UInt8 :=
  data.getD idx 0

theorem getByte_eq_zero_of_ge (data : List UInt8) {idx : Nat} (h : data.length ≤ idx) :
    getByte data idx = 0 := by
  unfold getByte
  simp [List.getD_eq_getElem?_getD, List.getElem?_eq_none h]

theorem getByte_toNat_lt (data : List UInt8) (idx : Nat) : (getByte data idx).toNat < 256 :=
  (getByte data idx).toBitVec.isLt

/-- MSB-first bit `k` of `data` (bit 0 is bit 7 of byte 0), zero-padded past `8 * data.length`. -/
def bitAt (data : List UInt8) (k : Nat) : Bool :=
  (getByte data (k / 8)).toNat.testBit (7 - k % 8)

theorem bitAt_eq_false_of_ge (data : List UInt8) {k : Nat} (h : 8 * data.length ≤ k) :
    bitAt data k = false := by
  unfold bitAt
  have hdiv : data.length ≤ k / 8 := by omega
  rw [getByte_eq_zero_of_ge data hdiv]
  simp

/-- Read `n` bits MSB-first starting at bit offset `pos` of `data`, zero-padded past the end. -/
def readBits (data : List UInt8) (pos : Nat) : Nat → Nat
  | 0 => 0
  | n + 1 => 2 * readBits data pos n + (if bitAt data (pos + n) then 1 else 0)

theorem readBits_zero (data : List UInt8) (pos : Nat) : readBits data pos 0 = 0 := rfl

theorem readBits_one (data : List UInt8) (pos : Nat) :
    readBits data pos 1 = if bitAt data pos then 1 else 0 := by
  simp [readBits]

theorem readBits_lt (data : List UInt8) (pos n : Nat) : readBits data pos n < 2 ^ n := by
  induction n with
  | zero => simp [readBits]
  | succ n ih =>
    simp only [readBits, Nat.pow_succ]
    split <;> omega

theorem testBit_readBits (data : List UInt8) (pos n i : Nat) :
    (readBits data pos n).testBit i = (decide (i < n) && bitAt data (pos + (n - 1 - i))) := by
  induction n generalizing i with
  | zero => simp [readBits]
  | succ n ih =>
    simp only [readBits]
    cases i with
    | zero =>
      have hsub : n + 1 - 1 - 0 = n := by omega
      rw [hsub]
      simp only [Nat.zero_lt_succ, decide_true, Bool.true_and]
      cases hb : bitAt data (pos + n) <;> simp [Nat.testBit_zero]
    | succ i =>
      rw [show 2 * readBits data pos n + (if bitAt data (pos + n) then 1 else 0) =
          (if bitAt data (pos + n) then 1 else 0) + 2 * readBits data pos n by omega]
      have hbit : ((if bitAt data (pos + n) then 1 else 0) + 2 * readBits data pos n).testBit (i + 1) =
          (readBits data pos n).testBit i := by
        cases bitAt data (pos + n)
        · simp [Nat.testBit_succ, Nat.mul_div_right _ (by omega : 0 < 2)]
        · simp only [↓reduceIte, Nat.testBit_succ]
          congr 1; omega
      rw [hbit, ih i]
      by_cases hlt : i < n
      · have hlt' : i + 1 < n + 1 := by omega
        have heq : n - (i + 1) = n - 1 - i := by omega
        simp [hlt, hlt', heq]
      · have hlt' : ¬(i + 1 < n + 1) := by omega
        simp [hlt, hlt']

/-- Reading `m + n` bits splits into the high `m` bits and low `n` bits. -/
theorem readBits_add (data : List UInt8) (pos m n : Nat) :
    readBits data pos (m + n) = readBits data pos m * 2 ^ n + readBits data (pos + m) n := by
  induction n with
  | zero => simp [readBits]
  | succ n ih =>
    rw [← Nat.add_assoc, readBits, ih, readBits, Nat.pow_succ]
    have hpos : pos + (m + n) = pos + m + n := by omega
    rw [hpos]
    rw [Nat.mul_add, ← Nat.mul_assoc, Nat.mul_comm 2 (readBits data pos m), Nat.mul_assoc,
      Nat.mul_comm 2 (2 ^ n)]
    omega

theorem readBits_div_pow (data : List UInt8) (pos m n : Nat) :
    readBits data pos (m + n) / 2 ^ n = readBits data pos m := by
  rw [readBits_add, Nat.mul_comm (readBits data pos m), Nat.mul_add_div (Nat.two_pow_pos n),
    Nat.div_eq_of_lt (readBits_lt data (pos + m) n), Nat.add_zero]

theorem readBits_mod_pow (data : List UInt8) (pos m n : Nat) :
    readBits data pos (m + n) % 2 ^ n = readBits data (pos + m) n := by
  rw [readBits_add, Nat.mul_add_mod_of_lt (readBits_lt data (pos + m) n)]

theorem readBits_succ_left (data : List UInt8) (pos n : Nat) :
    readBits data pos (n + 1) =
      (if bitAt data pos then 1 else 0) * 2 ^ n + readBits data (pos + 1) n := by
  simpa [Nat.add_comm, readBits_one] using readBits_add data pos 1 n

/-- Reading 8 bits on a byte boundary recovers `getByte data j`. -/
theorem readBits_byte (data : List UInt8) (j : Nat) :
    readBits data (8 * j) 8 = (getByte data j).toNat := by
  apply Nat.eq_of_testBit_eq
  intro i
  rw [testBit_readBits]
  by_cases hi : i < 8
  · simp only [hi, decide_true, Bool.true_and, bitAt]
    have hdiv : (8 * j + (8 - 1 - i)) / 8 = j := by omega
    have hmod : 7 - (8 * j + (8 - 1 - i)) % 8 = i := by omega
    rw [hdiv, hmod]
  · simp only [hi, decide_false, Bool.false_and]
    have hlt : (getByte data j).toNat < 2 ^ i :=
      lt_of_lt_of_le (getByte_toNat_lt data j)
        (show 2 ^ 8 ≤ 2 ^ i from Nat.pow_le_pow_right (by omega) (by omega))
    exact (Nat.testBit_eq_false_of_lt hlt).symm

/-- Reading past `8 * data.length` always yields 0. -/
theorem readBits_eq_zero_of_ge (data : List UInt8) {pos : Nat} (h : 8 * data.length ≤ pos) (n : Nat) :
    readBits data pos n = 0 := by
  induction n with
  | zero => rfl
  | succ n ih =>
    simp only [readBits, ih, Nat.mul_zero, Nat.zero_add]
    rw [bitAt_eq_false_of_ge data (by omega)]
    rfl

/-- Big-endian 64-bit word loaded at byte offset `j` (`u64::from_be_bytes` in `src/bits.rs:34`). -/
def be64 (data : List UInt8) (j : Nat) : Nat :=
  (((((((getByte data j).toNat * 256 + (getByte data (j + 1)).toNat) * 256
       + (getByte data (j + 2)).toNat) * 256
      + (getByte data (j + 3)).toNat) * 256
     + (getByte data (j + 4)).toNat) * 256
    + (getByte data (j + 5)).toNat) * 256
   + (getByte data (j + 6)).toNat) * 256
  + (getByte data (j + 7)).toNat

/-- Loading 8 big-endian bytes equals reading 64 MSB-first bits. -/
theorem readBits_be64 (data : List UInt8) (j : Nat) :
    readBits data (8 * j) 64 = be64 data j := by
  have step : ∀ k, readBits data (8 * j) (8 * k + 8) =
      readBits data (8 * j) (8 * k) * 256 + (getByte data (j + k)).toNat := by
    intro k
    rw [readBits_add, show 8 * j + 8 * k = 8 * (j + k) by omega, readBits_byte]
    rfl
  unfold be64
  have h1 : readBits data (8 * j) 8 = (getByte data j).toNat := readBits_byte data j
  have h2 := step 1
  have h3 := step 2
  have h4 := step 3
  have h5 := step 4
  have h6 := step 5
  have h7 := step 6
  have h8 := step 7
  rw [show (64 : Nat) = 8 * 7 + 8 by rfl, h8, h7, h6, h5, h4, h3, h2, h1]

/-- Pure mathematical bit cursor over `data : List UInt8`. -/
structure BitCursor where
  pos : Nat := 0
  deriving DecidableEq, Repr, BEq

namespace BitCursor

def peek (data : List UInt8) (c : BitCursor) (n : Nat) : Nat :=
  readBits data c.pos n

def skip (c : BitCursor) (n : Nat) : BitCursor :=
  ⟨c.pos + n⟩

def read (data : List UInt8) (c : BitCursor) (n : Nat) : Nat × BitCursor :=
  (readBits data c.pos n, ⟨c.pos + n⟩)

def readBit (data : List UInt8) (c : BitCursor) : Bool × BitCursor :=
  (bitAt data c.pos, ⟨c.pos + 1⟩)

def overran (data : List UInt8) (c : BitCursor) : Bool :=
  decide (c.pos > 8 * data.length)

def alignByte (c : BitCursor) : BitCursor :=
  ⟨((c.pos + 7) / 8) * 8⟩

theorem alignByte_ge (c : BitCursor) : c.pos ≤ c.alignByte.pos := by
  unfold alignByte; dsimp; omega

theorem alignByte_lt (c : BitCursor) : c.alignByte.pos < c.pos + 8 := by
  unfold alignByte; dsimp; omega

theorem alignByte_dvd (c : BitCursor) : 8 ∣ c.alignByte.pos :=
  ⟨(c.pos + 7) / 8, by simp [alignByte, Nat.mul_comm]⟩

theorem overran_mono (data : List UInt8) {c₁ c₂ : BitCursor} (hle : c₁.pos ≤ c₂.pos)
    (h : c₁.overran data = true) : c₂.overran data = true := by
  simp only [overran, decide_eq_true_eq] at h ⊢
  omega

end BitCursor

/-!
## Register-Buffered Bit Reader (`src/bits.rs: Reg`)

Exact formal model of `src/bits.rs`'s `Reg { pos, buf: u64, live: u32 }` and proof that
every operation simulates `BitCursor` identically, including the unmasked-OR fast refill
and the non-underflow bound `bytePos + 8 ≤ data.length → live ≤ 63`.
-/

/-- Concrete register-buffered reader matching `src/bits.rs: Reg`. -/
structure BitReg where
  bytePos : Nat
  buf : Nat
  live : Nat
  deriving DecidableEq, Repr, BEq

namespace BitReg

/-- Number of bits consumed from the start of the slice (`src/bits.rs:116`). -/
def bitPos (r : BitReg) : Nat :=
  8 * r.bytePos - r.live

/-- Whether more bits were consumed than `data` holds (`src/bits.rs:122`). -/
def overran (data : List UInt8) (r : BitReg) : Bool :=
  decide (r.bitPos > 8 * data.length)

/-- Structural invariant of `BitReg` matching `src/bits.rs`:
1. `live ≤ 64` and `live ≤ 8 * bytePos` (so `bitPos = 8 * bytePos - live` does not underflow);
2. `buf < 2 ^ 64` (valid 64-bit register);
3. `bytePos + 8 ≤ data.length → live ≤ 63` (guarantees `63 - live` in `refill` never underflows);
4. Top `live` bits of `buf` equal `bitAt data (bitPos + k)` for `k < live`;
5. Low `64 - live` bits of `buf` are either `0` or already equal to `bitAt data (bitPos + k)`
   (so unmasked `buf ||| (v >>> live)` is exact without clearing low bits). -/
structure Inv (data : List UInt8) (r : BitReg) : Prop where
  live_le : r.live ≤ 64
  live_le_pos : r.live ≤ 8 * r.bytePos
  buf_lt : r.buf < 2 ^ 64
  fast_live_lt : r.bytePos + 8 ≤ data.length → r.live ≤ 63
  top_exact : ∀ k, k < r.live → r.buf.testBit (63 - k) = bitAt data (r.bitPos + k)
  low_sub : ∀ k, r.live ≤ k → k < 64 →
    r.buf.testBit (63 - k) = true → bitAt data (r.bitPos + k) = true

/-- One step of `refill_slow`: append one byte (or 0 past EOF) at shift `56 - live`. -/
def refillSlowStep (data : List UInt8) (r : BitReg) : BitReg :=
  let b := (getByte data r.bytePos).toNat
  { bytePos := r.bytePos + 1
    buf := r.buf ||| (b <<< (56 - r.live))
    live := r.live + 8 }

/-- Byte-at-a-time slow refill loop (`src/bits.rs:47`, `while live <= 56`).
Terminates in at most 8 steps since each step increases `live` by 8. -/
def refillSlowFuel (data : List UInt8) : Nat → BitReg → BitReg
  | 0, r => r
  | fuel + 1, r =>
    if r.live ≤ 56 then
      refillSlowFuel data fuel (refillSlowStep data r)
    else
      r

def refillSlow (data : List UInt8) (r : BitReg) : BitReg :=
  refillSlowFuel data 8 r

/-- Fast 8-byte unmasked-OR refill (`src/bits.rs:32-41`). -/
def refill (data : List UInt8) (r : BitReg) : BitReg :=
  if r.bytePos + 8 ≤ data.length then
    let v := be64 data r.bytePos
    let take := (63 - r.live) / 8
    { bytePos := r.bytePos + take
      buf := r.buf ||| (v >>> r.live)
      live := r.live + 8 * take }
  else
    refillSlow data r

/-- Peek top `n` live bits (`src/bits.rs:70`, `buf >> (64 - n)`). -/
def peekLive (r : BitReg) (n : Nat) : Nat :=
  r.buf >>> (64 - n)

/-- Consume `n` live bits (`src/bits.rs:96`, `buf <<= n; live -= n`). -/
def skip (r : BitReg) (n : Nat) : BitReg :=
  { bytePos := r.bytePos
    buf := if n ≥ 64 then 0 else (r.buf <<< n) % 2 ^ 64
    live := r.live - n }

/-- Peek next `n` bits (`1 ≤ n ≤ 32`), refilling first if `live < n` (`src/bits.rs:59`). -/
def peek (data : List UInt8) (r : BitReg) (n : Nat) : Nat × BitReg :=
  let r' := if r.live < n then refill data r else r
  (peekLive r' n, r')

/-- Read and consume `n` bits (`1 ≤ n ≤ 32`) (`src/bits.rs:103`). -/
def bits (data : List UInt8) (r : BitReg) (n : Nat) : Nat × BitReg :=
  let (v, r') := peek data r n
  (v, skip r' n)

/-- Initialize a `BitReg` at arbitrary bit offset `bit` (`src/bits.rs:129`). -/
def atBit (data : List UInt8) (bit : Nat) : BitReg :=
  let r0 : BitReg := { bytePos := bit / 8, buf := 0, live := 0 }
  let rem := bit % 8
  if rem = 0 then r0 else skip (refill data r0) rem

private theorem Nat.lt_two_pow_64_of_testBit {x : Nat}
    (h : ∀ i, 64 ≤ i → x.testBit i = false) : x < 2 ^ 64 := by
  by_contra hge
  have hge' : 2 ^ 64 ≤ x := Nat.le_of_not_lt hge
  have hne : x >>> 64 ≠ 0 := by
    rw [Nat.shiftRight_eq_div_pow]
    exact Nat.ne_of_gt (Nat.div_pos hge' (Nat.two_pow_pos 64))
  have ⟨i, hi⟩ : ∃ i, (x >>> 64).testBit i = true := by
    by_contra hall
    push Not at hall
    apply hne
    apply Nat.eq_of_testBit_eq
    intro i
    simp [Bool.eq_false_iff.mpr (hall i)]
  rw [Nat.testBit_shiftRight] at hi
  have := h (64 + i) (by omega)
  rw [this] at hi
  cases hi

private theorem lor_lt_two_pow_64 {a b : Nat} (ha : a < 2 ^ 64) (hb : b < 2 ^ 64) :
    (a ||| b) < 2 ^ 64 := by
  apply Nat.lt_two_pow_64_of_testBit
  intro i hi
  rw [Nat.testBit_or]
  have ha' : a.testBit i = false :=
    Nat.testBit_eq_false_of_lt (lt_of_lt_of_le ha (Nat.pow_le_pow_right (by omega) hi))
  have hb' : b.testBit i = false :=
    Nat.testBit_eq_false_of_lt (lt_of_lt_of_le hb (Nat.pow_le_pow_right (by omega) hi))
  simp [ha', hb']

theorem refillSlowStep_bitPos (data : List UInt8) {r : BitReg} (h : r.Inv data) (_hle : r.live ≤ 56) :
    (refillSlowStep data r).bitPos = r.bitPos := by
  simp only [refillSlowStep, bitPos]
  have := h.live_le_pos
  omega

theorem refillSlowStep_inv (data : List UInt8) {r : BitReg} (h : r.Inv data)
    (hslow : ¬(r.bytePos + 8 ≤ data.length)) (hle : r.live ≤ 56) :
    (refillSlowStep data r).Inv data := by
  have hbp : (refillSlowStep data r).bitPos = r.bitPos := refillSlowStep_bitPos data h hle
  have hb_lt : (getByte data r.bytePos).toNat < 2 ^ 8 := getByte_toNat_lt data r.bytePos
  have hshift_lt : ((getByte data r.bytePos).toNat <<< (56 - r.live)) < 2 ^ 64 := by
    rw [Nat.shiftLeft_eq]
    calc (getByte data r.bytePos).toNat * 2 ^ (56 - r.live)
        < 2 ^ 8 * 2 ^ (56 - r.live) := Nat.mul_lt_mul_of_pos_right hb_lt (Nat.two_pow_pos _)
      _ = 2 ^ (8 + (56 - r.live)) := (Nat.pow_add 2 8 (56 - r.live)).symm
      _ ≤ 2 ^ 64 := Nat.pow_le_pow_right (by omega) (by omega)
  refine ⟨by simp [refillSlowStep]; omega,
    by simp [refillSlowStep]; have := h.live_le_pos; omega,
    lor_lt_two_pow_64 h.buf_lt hshift_lt,
    by intro hfast; simp [refillSlowStep] at hfast; omega,
    ?_, ?_⟩
  · intro k hk
    rw [hbp]
    simp only [refillSlowStep, Nat.testBit_or, Nat.testBit_shiftLeft] at hk ⊢
    by_cases hkl : k < r.live
    · have hge : 56 - r.live ≤ 63 - k := by omega
      have hge8 : 8 ≤ (63 - k) - (56 - r.live) := by omega
      have htb : (getByte data r.bytePos).toNat.testBit ((63 - k) - (56 - r.live)) = false :=
        Nat.testBit_eq_false_of_lt (lt_of_lt_of_le hb_lt (Nat.pow_le_pow_right (by omega) hge8))
      rw [h.top_exact k hkl, htb]
      simp
    · have hge : 56 - r.live ≤ 63 - k := by omega
      have hsub : (63 - k) - (56 - r.live) = 7 - (k - r.live) := by omega
      have hbit_eq : (getByte data r.bytePos).toNat.testBit (7 - (k - r.live)) =
          bitAt data (r.bitPos + k) := by
        unfold bitAt
        have hpos_eq : r.bitPos + k = 8 * r.bytePos + (k - r.live) := by
          unfold bitPos; have := h.live_le_pos; omega
        rw [hpos_eq]
        have hdiv : (8 * r.bytePos + (k - r.live)) / 8 = r.bytePos := by omega
        have hmod : (8 * r.bytePos + (k - r.live)) % 8 = k - r.live := by omega
        rw [hdiv, hmod]
      rw [decide_eq_true hge, Bool.true_and, hsub, hbit_eq]
      cases hbuf : r.buf.testBit (63 - k)
      · simp
      · rw [h.low_sub k (by omega) (by omega) hbuf]; simp
  · intro k hk1 hk2 htrue
    rw [hbp]
    simp only [refillSlowStep, Nat.testBit_or, Nat.testBit_shiftLeft] at hk1 htrue
    have hlt_shift : ¬(56 - r.live ≤ 63 - k) := by omega
    rw [decide_eq_false hlt_shift, Bool.false_and, Bool.or_false] at htrue
    exact h.low_sub k (by omega) hk2 htrue

theorem refillSlowFuel_inv (data : List UInt8) (fuel : Nat) {r : BitReg} (h : r.Inv data)
    (hslow : ¬(r.bytePos + 8 ≤ data.length)) :
    (refillSlowFuel data fuel r).Inv data ∧
    (refillSlowFuel data fuel r).bitPos = r.bitPos ∧
    (r.live + 8 * fuel ≥ 57 → 57 ≤ (refillSlowFuel data fuel r).live) := by
  induction fuel generalizing r with
  | zero =>
    refine ⟨h, rfl, fun hge => by simpa [refillSlowFuel] using hge⟩
  | succ fuel ih =>
    unfold refillSlowFuel
    split
    · next hle =>
      have hstep := refillSlowStep_inv data h hslow hle
      have hbp := refillSlowStep_bitPos data h hle
      have hslow' : ¬((refillSlowStep data r).bytePos + 8 ≤ data.length) := by
        simp [refillSlowStep]; omega
      obtain ⟨hinv', hbp', hlive'⟩ := ih hstep hslow'
      refine ⟨hinv', hbp'.trans hbp, fun hge => hlive' (by simp [refillSlowStep]; omega)⟩
    · next hgt =>
      exact ⟨h, rfl, fun _ => by omega⟩

theorem refill_inv (data : List UInt8) {r : BitReg} (h : r.Inv data) :
    (refill data r).Inv data := by
  unfold refill
  split
  · next hfast =>
    dsimp only
    have hlive63 : r.live ≤ 63 := h.fast_live_lt hfast
    have hv_eq : be64 data r.bytePos = readBits data (8 * r.bytePos) 64 :=
      (readBits_be64 data r.bytePos).symm
    have hv_lt : be64 data r.bytePos < 2 ^ 64 := hv_eq ▸ readBits_lt data (8 * r.bytePos) 64
    have hsh_lt : (be64 data r.bytePos >>> r.live) < 2 ^ 64 := by
      rw [Nat.shiftRight_eq_div_pow]
      exact lt_of_le_of_lt (Nat.div_le_self _ _) hv_lt
    have hbp : (8 * (r.bytePos + (63 - r.live) / 8) - (r.live + 8 * ((63 - r.live) / 8))) = r.bitPos := by
      unfold bitPos; have := h.live_le_pos; omega
    have hall : ∀ k < 64, (r.buf ||| (be64 data r.bytePos >>> r.live)).testBit (63 - k) =
        bitAt data (r.bitPos + k) := by
      intro k hk
      rw [Nat.testBit_or, Nat.testBit_shiftRight, hv_eq, testBit_readBits]
      by_cases hkl : k < r.live
      · have hge : ¬(r.live + (63 - k) < 64) := by omega
        rw [decide_eq_false hge, Bool.false_and, Bool.or_false]
        exact h.top_exact k hkl
      · have hlt : r.live + (63 - k) < 64 := by omega
        rw [decide_eq_true hlt, Bool.true_and]
        have hidx : 8 * r.bytePos + (64 - 1 - (r.live + (63 - k))) = r.bitPos + k := by
          unfold bitPos; have := h.live_le_pos; omega
        rw [hidx]
        cases hbuf : r.buf.testBit (63 - k)
        · simp
        · rw [h.low_sub k (by omega) hk hbuf]; simp
    refine ⟨by simp; omega, by simp; have := h.live_le_pos; omega, lor_lt_two_pow_64 h.buf_lt hsh_lt,
      by intro _; simp; omega, ?_, ?_⟩
    · intro k hk
      simp only at hk
      change (r.buf ||| (be64 data r.bytePos >>> r.live)).testBit (63 - k) =
        bitAt data (8 * (r.bytePos + (63 - r.live) / 8) - (r.live + 8 * ((63 - r.live) / 8)) + k)
      rw [hbp]
      exact hall k (by omega)
    · intro k _ hk htrue
      change bitAt data (8 * (r.bytePos + (63 - r.live) / 8) - (r.live + 8 * ((63 - r.live) / 8)) + k) = true
      rw [hbp]
      rw [hall k hk] at htrue
      exact htrue
  · next hslow =>
    exact (refillSlowFuel_inv data 8 h hslow).1

theorem refill_bitPos (data : List UInt8) {r : BitReg} (h : r.Inv data) :
    (refill data r).bitPos = r.bitPos := by
  unfold refill
  split
  · next hfast =>
    have := h.live_le_pos
    have := h.fast_live_lt hfast
    simp only [bitPos]; omega
  · next hslow =>
    exact (refillSlowFuel_inv data 8 h hslow).2.1

/-- Every `refill` leaves at least 56 live bits (`src/bits.rs:28`). -/
theorem refill_live_ge (data : List UInt8) {r : BitReg} (h : r.Inv data) :
    56 ≤ (refill data r).live := by
  unfold refill
  split
  · next hfast =>
    have := h.fast_live_lt hfast
    simp only; omega
  · next hslow =>
    unfold refillSlow
    have := (refillSlowFuel_inv data 8 h hslow).2.2 (by omega)
    omega

theorem peekLive_eq_readBits (data : List UInt8) {r : BitReg} (h : r.Inv data)
    {n : Nat} (hn : n ≤ r.live) :
    r.peekLive n = readBits data r.bitPos n := by
  have hn64 : n ≤ 64 := le_trans hn h.live_le
  apply Nat.eq_of_testBit_eq
  intro i
  unfold peekLive
  rw [Nat.testBit_shiftRight, testBit_readBits]
  by_cases hi : i < n
  · simp only [hi, decide_true, Bool.true_and]
    have hidx : 64 - n + i = 63 - (n - 1 - i) := by omega
    rw [hidx, h.top_exact (n - 1 - i) (by omega)]
  · simp only [hi, decide_false, Bool.false_and]
    have hge : 64 ≤ 64 - n + i := by omega
    exact Nat.testBit_eq_false_of_lt
      (lt_of_lt_of_le h.buf_lt (Nat.pow_le_pow_right (by omega) hge))

theorem skip_bitPos {data : List UInt8} {r : BitReg} (h : r.Inv data) {n : Nat} (hn : n ≤ r.live) :
    (r.skip n).bitPos = r.bitPos + n := by
  simp only [skip, bitPos]
  have := h.live_le_pos
  omega

theorem skip_inv (data : List UInt8) {r : BitReg} (h : r.Inv data) {n : Nat} (hn : n ≤ r.live) :
    (r.skip n).Inv data := by
  have hbp : (r.skip n).bitPos = r.bitPos + n := skip_bitPos h hn
  unfold skip
  refine ⟨by dsimp; have := h.live_le; omega,
    by dsimp; have := h.live_le_pos; omega,
    ?_,
    by intro hfast; dsimp; have := h.fast_live_lt hfast; omega,
    ?_, ?_⟩
  · dsimp
    split
    · exact Nat.two_pow_pos 64
    · exact Nat.mod_lt _ (Nat.two_pow_pos 64)
  · intro k hk
    dsimp only at hk ⊢
    change (if n ≥ 64 then 0 else (r.buf <<< n) % 2 ^ 64).testBit (63 - k) =
      bitAt data ((r.skip n).bitPos + k)
    rw [hbp]
    have hlt64 : ¬(n ≥ 64) := by have := h.live_le; omega
    have hkn : n ≤ 63 - k := by have := h.live_le; omega
    rw [ite_eq_right_iff.mpr (fun h => absurd h hlt64), Nat.testBit_mod_two_pow,
      decide_eq_true (by omega : 63 - k < 64), Bool.true_and, Nat.testBit_shiftLeft,
      decide_eq_true hkn, Bool.true_and]
    have hsub : 63 - k - n = 63 - (k + n) := by omega
    rw [hsub, h.top_exact (k + n) (by omega)]
    congr 1; omega
  · intro k hk1 hk2 htrue
    dsimp only at hk1 htrue
    change bitAt data ((r.skip n).bitPos + k) = true
    rw [hbp]
    split at htrue
    · simp at htrue
    · rw [Nat.testBit_mod_two_pow, decide_eq_true (by omega : 63 - k < 64),
        Bool.true_and, Nat.testBit_shiftLeft] at htrue
      by_cases hkn : n ≤ 63 - k
      · rw [decide_eq_true hkn, Bool.true_and] at htrue
        have hsub : 63 - k - n = 63 - (k + n) := by omega
        rw [hsub] at htrue
        have hres := h.low_sub (k + n) (by omega) (by omega) htrue
        simpa [Nat.add_assoc, Nat.add_comm, Nat.add_left_comm] using hres
      · rw [decide_eq_false hkn, Bool.false_and] at htrue
        cases htrue

theorem peek_eq_readBits (data : List UInt8) {r : BitReg} (h : r.Inv data)
    {n : Nat} (hn : n ≤ 56) :
    (peek data r n).1 = readBits data r.bitPos n ∧
    (peek data r n).2.Inv data ∧
    (peek data r n).2.bitPos = r.bitPos ∧
    n ≤ (peek data r n).2.live := by
  unfold peek
  split
  · next hlt =>
    dsimp only
    have hinv := refill_inv data h
    have hbp := refill_bitPos data h
    have hlive : n ≤ (refill data r).live := le_trans hn (refill_live_ge data h)
    refine ⟨?_, hinv, hbp, hlive⟩
    rw [peekLive_eq_readBits data hinv hlive, hbp]
  · next hge =>
    dsimp only
    have hlive : n ≤ r.live := Nat.le_of_not_lt hge
    exact ⟨peekLive_eq_readBits data h hlive, h, rfl, hlive⟩

/-- Main simulation theorem for `BitReg.bits`: reading `n ≤ 56` bits returns the exact pure
`readBits` value, preserves `Inv`, and advances `bitPos` by `n`. -/
theorem bits_eq_readBits (data : List UInt8) {r : BitReg} (h : r.Inv data)
    {n : Nat} (hn : n ≤ 56) :
    (bits data r n).1 = readBits data r.bitPos n ∧
    (bits data r n).2.Inv data ∧
    (bits data r n).2.bitPos = r.bitPos + n := by
  unfold bits
  dsimp only
  obtain ⟨hv, hinv, hbp, hlive⟩ := peek_eq_readBits data h hn
  refine ⟨hv, skip_inv data hinv hlive, ?_⟩
  rw [skip_bitPos hinv hlive, hbp]

theorem atBit_inv (data : List UInt8) (bit : Nat) :
    (atBit data bit).Inv data ∧ (atBit data bit).bitPos = bit := by
  have h0 : ({ bytePos := bit / 8, buf := 0, live := 0 } : BitReg).Inv data := by
    refine ⟨by simp, by simp, Nat.two_pow_pos 64, fun _ => by simp,
      fun k hk => by simp at hk, fun k _ _ ht => by simp at ht⟩
  have hbp0 : ({ bytePos := bit / 8, buf := 0, live := 0 } : BitReg).bitPos = 8 * (bit / 8) := by
    simp [bitPos]
  unfold atBit
  dsimp only
  split
  · next hrem =>
    exact ⟨h0, by rw [hbp0]; omega⟩
  · next hrem =>
    have href := refill_inv data h0
    have hbp := refill_bitPos data h0
    have hlive : bit % 8 ≤ (refill data { bytePos := bit / 8, buf := 0, live := 0 }).live :=
      le_trans (by omega) (refill_live_ge data h0)
    refine ⟨skip_inv data href hlive, ?_⟩
    rw [skip_bitPos href hlive, hbp, hbp0]
    omega

theorem overran_iff (data : List UInt8) (r : BitReg) :
    r.overran data = (BitCursor.mk r.bitPos).overran data := rfl

end BitReg

end LeanBwt.FrontEnd
