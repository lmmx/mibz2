/-!
# Bitstream and Shipped `Reg` Semantics

Pure core Lean 4 formalization (zero Mathlib, zero sorry, zero custom axioms) of:
1. MSB-first infinite (zero-padded) bitstreams `BitStream := Nat → Bool`
   and their correspondence with big-endian 64-bit loads `word64`.
2. The `BitVec 64` reservoir predicate `ValidBuf s inp k buf` used to prove
   exact bit-level equivalence between `lanes.s`/`three.s` and the bitstream
   specification (and shipped `src/bits.rs` `Reg`).
3. Shipped `src/bits.rs` `Reg` state, invariant, `refill`, `peek`, and `skip`.
-/

namespace CfeLanes

/-- An MSB-first bitstream indexed from bit `0` upward (zero-padded past input end). -/
abbrev BitStream := Nat → Bool

/-- Pack `n` booleans `f 0, ..., f (n-1)` into a `Nat` where bit `i` equals `f i`. -/
def packBitsNat (f : Nat → Bool) : Nat → Nat
  | 0 => 0
  | n + 1 => packBitsNat f n + (if f n then 2 ^ n else 0)

theorem testBit_packBitsNat (f : Nat → Bool) (n i : Nat) :
    (packBitsNat f n).testBit i = (decide (i < n) && f i) := by
  induction n generalizing i with
  | zero => simp [packBitsNat]
  | succ n ih =>
    unfold packBitsNat
    have hlt : packBitsNat f n < 2 ^ n := by
      clear ih i
      induction n with
      | zero => simp [packBitsNat]
      | succ m ihm =>
        unfold packBitsNat
        have hpow : 2 ^ (m + 1) = 2 ^ m + 2 ^ m := by rw [Nat.pow_succ]; omega
        cases f m <;> simp <;> omega
    by_cases heq : i = n
    · subst heq
      rw [Nat.testBit_eq_decide_div_mod_eq]
      cases hfi : f i
      · simp [Nat.div_eq_of_lt hlt]
      · simp only [↓reduceIte, Nat.lt_succ_self, decide_true, Bool.true_and]
        have hdiv : (packBitsNat f i + 2 ^ i) / 2 ^ i = 1 := by
          have hpos : 0 < 2 ^ i := Nat.two_pow_pos i
          rw [Nat.add_div_right _ hpos, Nat.div_eq_of_lt hlt]
        rw [hdiv]; decide
    · have hne : i ≠ n := heq
      by_cases hlt_n : i < n
      · have h_add : (packBitsNat f n + if f n then 2 ^ n else 0).testBit i =
            (packBitsNat f n).testBit i := by
          cases hfn : f n
          · simp
          · simp only [↓reduceIte]
            rw [Nat.testBit_eq_decide_div_mod_eq, Nat.testBit_eq_decide_div_mod_eq]
            have hpow : 2 ^ n = 2 ^ (n - i) * 2 ^ i := by
              rw [← Nat.pow_add, Nat.sub_add_cancel (by omega)]
            rw [hpow, Nat.add_mul_div_right _ _ (Nat.two_pow_pos i)]
            have htwo : 2 ∣ 2 ^ (n - i) := by
              have : n - i = (n - i - 1) + 1 := by omega
              rw [this, Nat.pow_succ]
              exact Nat.dvd_mul_left 2 _
            rcases htwo with ⟨q, hq⟩
            rw [hq]
            have : (packBitsNat f n / 2 ^ i + 2 * q) % 2 = (packBitsNat f n / 2 ^ i) % 2 := by omega
            rw [this]
        rw [h_add, ih]
        simp [hlt_n, show i < n + 1 by omega]
      · have hge : n < i := by omega
        have hbound : packBitsNat f n + (if f n then 2 ^ n else 0) < 2 ^ (n + 1) := by
          have hpow : 2 ^ (n + 1) = 2 ^ n + 2 ^ n := by rw [Nat.pow_succ]; omega
          cases f n <;> simp <;> omega
        have hle : 2 ^ (n + 1) ≤ 2 ^ i := Nat.pow_le_pow_right (by omega) (by omega)
        have hfalse : (packBitsNat f n + if f n then 2 ^ n else 0).testBit i = false :=
          Nat.testBit_lt_two_pow (by omega)
        rw [hfalse]
        simp [show ¬(i < n + 1) by omega]

/-- Big-endian 64-bit load starting at bit `8 * byte`:
    bit `i` (from LSB) holds stream bit `8 * byte + (63 - i)`. -/
def word64 (s : BitStream) (byte : Nat) : BitVec 64 :=
  BitVec.ofNat 64 (packBitsNat (fun i => s (8 * byte + (63 - i))) 64)

theorem word64_getLsbD (s : BitStream) (byte i : Nat) (hi : i < 64) :
    (word64 s byte).getLsbD i = s (8 * byte + (63 - i)) := by
  unfold word64
  rw [BitVec.getLsbD_ofNat, testBit_packBitsNat]
  simp [hi]

theorem getLsbD_eq_false_of_ge {w : Nat} (x : BitVec w) (i : Nat) (hi : w ≤ i) :
    x.getLsbD i = false := by
  exact BitVec.getLsbD_of_ge x i hi

/-- Extract the top `n` bits (`1 ≤ n ≤ 32`) of a 64-bit reservoir as a `Nat`, MSB first. -/
def peekTopNat (buf : BitVec 64) (n : Nat) : Nat :=
  (buf >>> (64 - n)).toNat

theorem testBit_shiftRight_64 (w : BitVec 64) (k i : Nat) :
    (w >>> k).getLsbD i = w.getLsbD (i + k) := by
  rw [BitVec.getLsbD_ushiftRight, Nat.add_comm]

theorem testBit_shiftLeft_64 (w : BitVec 64) (k i : Nat) (hi : i < 64) :
    (w <<< k).getLsbD i = (decide (k ≤ i) && w.getLsbD (i - k)) := by
  rw [BitVec.getLsbD_shiftLeft]
  simp only [hi, decide_true, Bool.true_and]
  by_cases h : i < k
  · simp [h, Nat.not_le_of_lt h]
  · have hle : k ≤ i := Nat.le_of_not_lt h
    simp [h, hle]

/-- Stream position represented by `(inp, k)` in `lanes.s` / `three.s`. -/
def laneBitPos (inp k : Nat) : Nat :=
  8 * inp + k - 63

/-- Core bit-reservoir invariant for `lanes.s` and `three.s`:
    - `k ≤ 63` (fits in low 6 bits of `acc`)
    - `63 ≤ 8 * inp + k` (no underflow of `laneBitPos`; implied by `inp ≥ 8`)
    - For every bit position `i < 64`:
      - strictly above `k` (`k < i < 64`): `buf[i] = s(8 * inp + k - i)` exactly;
      - at or below `k` (`i ≤ k`): `buf[i]` is either `false` (0) or `s(8 * inp + k - i)`.
    This single invariant covers BOTH `go` (where bits `r..k` already match `s(8*inp+...)`
    and bits `0..r-1` are 0) and `RUNEND` (where bits `0..k` are all 0), and is preserved
    identically by `shlx` and `REFILL`! -/
def ValidBuf (s : BitStream) (inp k : Nat) (buf : BitVec 64) : Prop :=
  k ≤ 63 ∧
  63 ≤ 8 * inp + k ∧
  (∀ i : Nat, k < i → i < 64 → buf.getLsbD i = s (8 * inp + k - i)) ∧
  (∀ i : Nat, i ≤ k → buf.getLsbD i = false ∨ buf.getLsbD i = s (8 * inp + k - i))

/-- Stronger invariant holding right after `REFILL` (all 64 bits exact). -/
def ExactBuf (s : BitStream) (inp k : Nat) (buf : BitVec 64) : Prop :=
  k ≤ 63 ∧
  63 ≤ 8 * inp + k ∧
  ∀ i : Nat, i < 64 → buf.getLsbD i = s (8 * inp + k - i)

theorem ExactBuf.toValidBuf {s : BitStream} {inp k : Nat} {buf : BitVec 64}
    (h : ExactBuf s inp k buf) : ValidBuf s inp k buf :=
  ⟨h.1, h.2.1, fun i _ hi => h.2.2 i hi, fun i hi => Or.inr (h.2.2 i (by have := h.1; omega))⟩

/-- When `ValidBuf` holds and `63 - k ≥ n`, the top `n` bits of `buf` equal the exact
    next `n` bits of the bitstream starting at `laneBitPos inp k`. -/
theorem validBuf_top_bit {s : BitStream} {inp k : Nat} {buf : BitVec 64}
    (h : ValidBuf s inp k buf) (n j : Nat) (hj : j < n) (havail : n ≤ 63 - k) :
    (buf >>> (64 - n)).getLsbD j = s (laneBitPos inp k + (n - 1 - j)) := by
  have hk : k ≤ 63 := h.1
  have hge : 63 ≤ 8 * inp + k := h.2.1
  have hgt : k < j + (64 - n) := by omega
  have hlt : j + (64 - n) < 64 := by omega
  rw [testBit_shiftRight_64, h.2.2.1 (j + (64 - n)) hgt hlt]
  congr 1
  unfold laneBitPos
  omega

/-- The top `n` bits extracted by `peekTopNat buf n` agree identically for any two
    `ValidBuf` states at the same bit position (for any `n ≤ 63 - k`). -/
theorem validBuf_peek_ext {s : BitStream} {inp1 k1 inp2 k2 : Nat} {b1 b2 : BitVec 64}
    (h1 : ValidBuf s inp1 k1 b1) (h2 : ValidBuf s inp2 k2 b2)
    (hpos : laneBitPos inp1 k1 = laneBitPos inp2 k2)
    (n : Nat) (ha1 : n ≤ 63 - k1) (ha2 : n ≤ 63 - k2) :
    b1 >>> (64 - n) = b2 >>> (64 - n) := by
  apply BitVec.eq_of_getLsbD_eq
  intro j hj
  by_cases hjn : j < n
  · rw [validBuf_top_bit h1 n j hjn ha1, validBuf_top_bit h2 n j hjn ha2, hpos]
  · rw [testBit_shiftRight_64, testBit_shiftRight_64]
    have hge : 64 ≤ j + (64 - n) := by omega
    rw [getLsbD_eq_false_of_ge b1 _ hge, getLsbD_eq_false_of_ge b2 _ hge]

/-- `peekTopNat` agrees identically for any two `ValidBuf` states at the same bit position. -/
theorem validBuf_peekTopNat_eq {s : BitStream} {inp1 k1 inp2 k2 : Nat} {b1 b2 : BitVec 64}
    (h1 : ValidBuf s inp1 k1 b1) (h2 : ValidBuf s inp2 k2 b2)
    (hpos : laneBitPos inp1 k1 = laneBitPos inp2 k2)
    (n : Nat) (ha1 : n ≤ 63 - k1) (ha2 : n ≤ 63 - k2) :
    peekTopNat b1 n = peekTopNat b2 n := by
  unfold peekTopNat
  rw [validBuf_peek_ext h1 h2 hpos n ha1 ha2]

/-- Exact characterization of `buf` in `lanes.s` for `shrx(buf, 54)` (10-bit root lookup). -/
theorem validBuf_root10_eq {s : BitStream} {inp1 k1 inp2 k2 : Nat} {b1 b2 : BitVec 64}
    (h1 : ValidBuf s inp1 k1 b1) (h2 : ValidBuf s inp2 k2 b2)
    (hpos : laneBitPos inp1 k1 = laneBitPos inp2 k2)
    (hk1 : k1 ≤ 53) (hk2 : k2 ≤ 53) :
    b1 >>> 54 = b2 >>> 54 :=
  validBuf_peek_ext h1 h2 hpos 10 (by omega) (by omega)

/-- Exact characterization of `ODD` second-level lookup `(buf <<< 10) >>> (64 - d)`:
    extracts the exact `d` bits immediately following the 10-bit root prefix. -/
theorem validBuf_sub_bit {s : BitStream} {inp k : Nat} {buf : BitVec 64}
    (h : ValidBuf s inp k buf) (d j : Nat) (hd1 : 1 ≤ d) (hd2 : d ≤ 10) (hj : j < d)
    (hk : k ≤ 43) :
    ((buf <<< 10) >>> (64 - d)).getLsbD j = s (laneBitPos inp k + 10 + (d - 1 - j)) := by
  have hge := h.2.1
  have hlt : j + (64 - d) < 64 := by omega
  have hge10 : 10 ≤ j + (64 - d) := by omega
  rw [testBit_shiftRight_64, testBit_shiftLeft_64 _ _ _ hlt]
  simp only [hge10, decide_true, Bool.true_and]
  have hidx_gt : k < j + (64 - d) - 10 := by omega
  have hidx_lt : j + (64 - d) - 10 < 64 := by omega
  rw [h.2.2.1 _ hidx_gt hidx_lt]
  congr 1
  unfold laneBitPos
  omega

/-- Shipped `src/bits.rs` `Reg` state model. -/
structure ShippedReg where
  pos : Nat
  live : Nat
  buf : BitVec 64

/-- Shipped `Reg` invariant (`src/bits.rs` line 21). -/
def ValidShippedReg (s : BitStream) (r : ShippedReg) : Prop :=
  r.live ≤ 64 ∧
  r.live ≤ 8 * r.pos ∧
  (∀ i : Nat, 64 - r.live ≤ i → i < 64 → r.buf.getLsbD i = s (8 * r.pos - r.live + (63 - i))) ∧
  (∀ i : Nat, i < 64 - r.live → r.buf.getLsbD i = false ∨ r.buf.getLsbD i = s (8 * r.pos - r.live + (63 - i)))

/-- Equivalence of `lanes` `(inp, k, buf)` and shipped `Reg` at the same bit position. -/
theorem lane_matches_shipped_peek {s : BitStream} {inp k : Nat} {buf : BitVec 64}
    {r : ShippedReg} (hl : ValidBuf s inp k buf) (hr : ValidShippedReg s r)
    (hpos : laneBitPos inp k = 8 * r.pos - r.live)
    (n : Nat) (hnl : n ≤ 63 - k) (hnr : n ≤ r.live) :
    buf >>> (64 - n) = r.buf >>> (64 - n) := by
  apply BitVec.eq_of_getLsbD_eq
  intro j hj
  by_cases hjn : j < n
  · rw [validBuf_top_bit hl n j hjn hnl, testBit_shiftRight_64]
    have hlo : 64 - r.live ≤ j + (64 - n) := by omega
    have hhi : j + (64 - n) < 64 := by omega
    rw [hr.2.2.1 _ hlo hhi, hpos]
    congr 1; omega
  · rw [testBit_shiftRight_64, testBit_shiftRight_64]
    have hge : 64 ≤ j + (64 - n) := by omega
    rw [getLsbD_eq_false_of_ge buf _ hge, getLsbD_eq_false_of_ge r.buf _ hge]

/-- Shipped `Reg::refill` (fast path `pos + 8 ≤ data.len()`). -/
def shippedRefill (s : BitStream) (r : ShippedReg) : ShippedReg :=
  let take := (63 - r.live) / 8
  { pos := r.pos + take
    live := r.live + take * 8
    buf := r.buf ||| (word64 s r.pos >>> r.live) }

theorem shippedRefill_spec {s : BitStream} {r : ShippedReg}
    (hr : ValidShippedReg s r) (hlive : r.live ≤ 63) :
    let r' := shippedRefill s r
    ValidShippedReg s r' ∧
    56 ≤ r'.live ∧
    r'.live ≤ 63 ∧
    8 * r'.pos - r'.live = 8 * r.pos - r.live := by
  simp only [shippedRefill, ValidShippedReg]
  have hlive_ge56 : 56 ≤ r.live + (63 - r.live) / 8 * 8 := by omega
  have hlive_le63 : r.live + (63 - r.live) / 8 * 8 ≤ 63 := by omega
  have hpos_eq : 8 * (r.pos + (63 - r.live) / 8) - (r.live + (63 - r.live) / 8 * 8) =
      8 * r.pos - r.live := by omega
  have hlive_pos : r.live + (63 - r.live) / 8 * 8 ≤ 8 * (r.pos + (63 - r.live) / 8) := by
    have := hr.2.1; omega
  refine ⟨⟨by omega, hlive_pos, ?_, ?_⟩, hlive_ge56, hlive_le63, hpos_eq⟩
  · intro i hi hlt
    rw [BitVec.getLsbD_or, testBit_shiftRight_64]
    by_cases htop : 64 - r.live ≤ i
    · have hge : 64 ≤ i + r.live := by omega
      rw [hr.2.2.1 i htop hlt, getLsbD_eq_false_of_ge _ _ hge, Bool.or_false]
      congr 1; omega
    · have hlt_w : i + r.live < 64 := by omega
      rw [word64_getLsbD s r.pos (i + r.live) hlt_w]
      have hsub := hr.2.2.2 i (by omega)
      have hidx : 8 * r.pos - r.live + (63 - i) = 8 * r.pos + (63 - (i + r.live)) := by omega
      have hidx' : 8 * (r.pos + (63 - r.live) / 8) - (r.live + (63 - r.live) / 8 * 8) + (63 - i) =
          8 * r.pos + (63 - (i + r.live)) := by omega
      rw [hidx']
      rcases hsub with h0 | hs
      · rw [h0, Bool.false_or]
      · rw [hs, hidx, Bool.or_self]
  · intro i hi
    right
    rw [BitVec.getLsbD_or, testBit_shiftRight_64]
    have hlt_w : i + r.live < 64 := by omega
    rw [word64_getLsbD s r.pos (i + r.live) hlt_w]
    have hsub := hr.2.2.2 i (by omega)
    have hidx : 8 * r.pos - r.live + (63 - i) = 8 * r.pos + (63 - (i + r.live)) := by omega
    have hidx' : 8 * (r.pos + (63 - r.live) / 8) - (r.live + (63 - r.live) / 8 * 8) + (63 - i) =
        8 * r.pos + (63 - (i + r.live)) := by omega
    rw [hidx']
    rcases hsub with h0 | hs
    · rw [h0, Bool.false_or]
    · rw [hs, hidx, Bool.or_self]

/-- Shipped `Reg::skip_short`. -/
def shippedSkip (r : ShippedReg) (n : Nat) : ShippedReg :=
  { pos := r.pos, live := r.live - n, buf := r.buf <<< n }

theorem shippedSkip_spec {s : BitStream} {r : ShippedReg} (hr : ValidShippedReg s r)
    (n : Nat) (hn : n ≤ r.live) :
    let r' := shippedSkip r n
    ValidShippedReg s r' ∧ 8 * r'.pos - r'.live = 8 * r.pos - r.live + n := by
  simp only [shippedSkip, ValidShippedReg]
  have hpos_eq : 8 * r.pos - (r.live - n) = 8 * r.pos - r.live + n := by
    have := hr.2.1; omega
  refine ⟨⟨by have := hr.1; omega, by have := hr.2.1; omega, ?_, ?_⟩, hpos_eq⟩
  · intro i hi hlt
    rw [testBit_shiftLeft_64 _ _ _ hlt]
    have hni : n ≤ i := by have := hr.1; omega
    simp only [hni, decide_true, Bool.true_and]
    rw [hr.2.2.1 (i - n) (by omega) (by omega)]
    congr 1; omega
  · intro i hi
    have hlt : i < 64 := by have := hr.1; omega
    rw [testBit_shiftLeft_64 _ _ _ hlt]
    by_cases hni : n ≤ i
    · simp only [hni, decide_true, Bool.true_and]
      have := hr.2.2.2 (i - n) (by omega)
      rcases this with h0 | hs
      · left; exact h0
      · right; rw [hs]; congr 1; omega
    · left; simp [hni]

end CfeLanes
