module

public import LeanBwt.FrontEnd.MtfRle2

/-!
# bzip2 Selectors, Delta Code Lengths, Canonical Huffman, LUT/SubLut, and Compact `SymBuf`

Formalizes Phase 1 of `mibz2` (`src/block.rs` selector MTF/coalescing, `DELTA_LUT`
code-length decoding, coalesced 50-symbol group decoding, `SymBuf` compact staging; and
`src/huff.rs` canonical Huffman `limit`/`base`/`perm` tables, `decode_slow`, 10-bit Root
LUT, `SubLut`, and `K=1/2/3` multi-symbol packing), with explicit malformed-input semantics.

## Main Theorems

- `expandSelectorRuns_coalesce`, `mtfTakeU64_eq_mtfMove`, `decodeSelectorsRef_bounds`:
  lossless selector run coalescing and exact equivalence of `src/block.rs:304`'s packed-`u64`
  MTF register with `mtfMove`.
- `deltaStep_eq_readOneLength`, `deltaEntry_eq_readLengthsRef`:
  `src/block.rs:429–541`'s 8-bit `DELTA_LUT` multi-length fast path agrees bit-for-bit with
  libbzip2's bit-by-bit delta loop whenever all intermediate lengths stay within `1..=20`.
- `buildPerm_perm`, `firstCode_kraft_bound`, `canonical_prefix_free`,
  `decodeSlow_canonical_roundtrip`:
  canonical Huffman table construction (`limit`, `base`, `perm`) induces a prefix-free code
  under Kraft admissibility (`kraftSum lens ≤ 2^20`), and `decodeSlow` is a left inverse to
  canonical encoding on every suffix.
- `decodeRootLut1_eq_decodeSlow`, `decodeMultiStep_eq_iter_decodeSlow`:
  exact equivalence of `src/huff.rs`'s 10-bit Root LUT + `SubLut` (and `K=2/3` multi-symbol
  packing) with `decodeSlow`, including `EOB_FAST`, `SYM256`, `BAD`, and `SubLut` overflow
  fallback, on arbitrary (even malformed or incomplete) tables.
- `group_max_bits_le_1000`, `decodeCoalesced_eq_decodeGroups`, `symBuf_toSyms_append`:
  exact parity of coalesced run decoding (`125 B` safe-overrun margin per 50-symbol group)
  and compact `SymBuf` (`u8` + sparse `pos256` + implicit `EOB`) with `Vec<u16>`.
-/

@[expose] public section

namespace LeanBwt.FrontEnd

/-! ## 1. Unary Selector MTF, Packed-`u64` Register, and Run Coalescing (`src/block.rs:299–412`) -/

/-- Read a bzip2 unary selector code (`j` ones followed by a `0`), failing (`none`) if
`limit` consecutive `1` bits appear (`j ≥ nGroups`, `BadSelector`). -/
def decodeUnary (data : List UInt8) (pos : Nat) : Nat → Nat → Option (Nat × Nat)
  | 0, _ => none
  | rem + 1, j =>
    if bitAt data pos then
      decodeUnary data (pos + 1) rem (j + 1)
    else
      some (j, pos + 1)

theorem decodeUnary_lt (data : List UInt8) (pos rem j out pos' : Nat)
    (h : decodeUnary data pos rem j = some (out, pos')) :
    j ≤ out ∧ out < j + rem ∧ pos' = pos + (out - j) + 1 := by
  induction rem generalizing pos j with
  | zero => cases h
  | succ rem ih =>
    unfold decodeUnary at h
    split at h
    · have ⟨h1, h2, h3⟩ := ih (pos + 1) (j + 1) h
      exact ⟨by omega, by omega, by omega⟩
    · injection h with hp
      have hj : j = out := congrArg Prod.fst hp
      have hp' : pos + 1 = pos' := congrArg Prod.snd hp
      omega

/-- Exact `u64` packed little-endian byte-lane representation from `src/block.rs:300–309` (`mtf_take`).
Byte `k` lives in bits `[8*k, 8*k + 8)`, i.e. radix-256 digit `k`. -/
def getByte64 (reg k : Nat) : Nat :=
  (reg / 256 ^ k) % 256

def packBytes : List Nat → Nat
  | [] => 0
  | x :: xs => x + 256 * packBytes xs

/-- Pure Nat equivalent of `src/block.rs:304` `mtf_take`:
extracts byte `j`, shifts bytes `0..j` up by 1 byte (`* 256`), leaves bytes `j+1..` intact,
and places byte `j` at lane 0. -/
def mtfTakeU64 (reg j : Nat) : Nat × Nat :=
  let v := getByte64 reg j
  let lo := reg % 256 ^ j
  let hi := reg / 256 ^ (j + 1)
  (v, v + 256 * lo + 256 ^ (j + 1) * hi)

theorem packBytes_lt (xs : List Nat) (h : ∀ x ∈ xs, x < 256) :
    packBytes xs < 256 ^ xs.length := by
  induction xs with
  | nil => simp [packBytes]
  | cons x xs ih =>
    have hx : x < 256 := h x (by simp)
    have hrest : packBytes xs < 256 ^ xs.length := ih (fun y hy => h y (List.mem_cons_of_mem x hy))
    simp only [packBytes, List.length_cons, Nat.pow_succ]
    have hmul : 256 * packBytes xs + 256 ≤ 256 * 256 ^ xs.length := by
      have : packBytes xs + 1 ≤ 256 ^ xs.length := hrest
      have h1 := Nat.mul_le_mul_left 256 this
      simpa [Nat.mul_add] using h1
    rw [Nat.mul_comm (256 ^ xs.length) 256]
    omega

theorem packBytes_append (xs ys : List Nat) :
    packBytes (xs ++ ys) = packBytes xs + 256 ^ xs.length * packBytes ys := by
  induction xs with
  | nil => simp [packBytes]
  | cons x xs ih =>
    simp only [List.cons_append, packBytes, ih, List.length_cons, Nat.pow_succ, Nat.mul_add]
    rw [Nat.mul_comm (256 ^ xs.length) 256, Nat.mul_assoc, Nat.add_assoc]

theorem getByte64_packBytes (xs : List Nat) (h : ∀ x ∈ xs, x < 256) (k : Nat) :
    getByte64 (packBytes xs) k = xs.getD k 0 := by
  induction xs generalizing k with
  | nil => simp [packBytes, getByte64]
  | cons x xs ih =>
    have hx : x < 256 := h x (by simp)
    have hrest : ∀ y ∈ xs, y < 256 := fun y hy => h y (List.mem_cons_of_mem x hy)
    cases k with
    | zero =>
      simp only [packBytes, getByte64, Nat.pow_zero, Nat.div_one, List.getD_cons_zero]
      rw [Nat.add_mul_mod_self_left, Nat.mod_eq_of_lt hx]
    | succ k =>
      simp only [packBytes, getByte64, Nat.pow_succ, List.getD_cons_succ]
      rw [Nat.mul_comm (256 ^ k) 256, ← Nat.div_div_eq_div_mul,
        Nat.add_mul_div_left _ _ (by omega : 0 < 256), Nat.div_eq_of_lt hx, Nat.zero_add]
      exact ih hrest k

/-- **Packed-`u64` MTF Equivalence Theorem (`src/block.rs:304`)**:
For any list of byte values `< 256` (in particular the 6-element selector MTF list
`0x0000_0504_0302_0100`) and any index `j < xs.length`, `mtfTakeU64` returns the exact
selected byte and the exact radix-256 packed encoding of `(mtfMove xs j).2`. -/
theorem mtfTakeU64_eq_mtfMove (xs : List Nat) (h : ∀ x ∈ xs, x < 256)
    {j : Nat} (hj : j < xs.length) :
    mtfTakeU64 (packBytes xs) j = ((mtfMove xs j).1, packBytes (mtfMove xs j).2) := by
  have hsplit : xs = xs.take j ++ xs[j] :: xs.drop (j + 1) := by
    have h1 := (List.take_append_drop j xs).symm
    have h2 : xs.drop j = xs[j] :: xs.drop (j + 1) := List.drop_eq_getElem_cons hj
    rw [h2] at h1
    exact h1
  have htake_len : (xs.take j).length = j := by simp; omega
  have htake_lt : packBytes (xs.take j) < 256 ^ j := by
    have hlt := packBytes_lt (xs.take j) (fun y hy => h y (List.take_subset j xs hy))
    rwa [htake_len] at hlt
  have hxj_lt : xs[j] < 256 := h _ (List.getElem_mem hj)
  have hpack : packBytes xs =
      packBytes (xs.take j) + 256 ^ j * (xs[j] + 256 * packBytes (xs.drop (j + 1))) := by
    conv_lhs => rw [hsplit]
    rw [packBytes_append, htake_len, packBytes]
  have hpos_j : 0 < 256 ^ j := Nat.pow_pos (by omega)
  have hlo : packBytes xs % 256 ^ j = packBytes (xs.take j) := by
    rw [hpack, Nat.add_mul_mod_self_left, Nat.mod_eq_of_lt htake_lt]
  have hdiv_j : packBytes xs / 256 ^ j = xs[j] + 256 * packBytes (xs.drop (j + 1)) := by
    rw [hpack, Nat.add_mul_div_left _ _ hpos_j, Nat.div_eq_of_lt htake_lt, Nat.zero_add]
  have hv : getByte64 (packBytes xs) j = xs[j] := by
    unfold getByte64
    rw [hdiv_j, Nat.add_mul_mod_self_left, Nat.mod_eq_of_lt hxj_lt]
  have hhi : packBytes xs / 256 ^ (j + 1) = packBytes (xs.drop (j + 1)) := by
    rw [Nat.pow_succ, ← Nat.div_div_eq_div_mul, hdiv_j,
      Nat.add_mul_div_left _ _ (by omega : 0 < 256), Nat.div_eq_of_lt hxj_lt, Nat.zero_add]
  have hfst : (mtfMove xs j).1 = xs[j] := mtfMove_fst xs hj
  have hsnd : packBytes (mtfMove xs j).2 =
      xs[j] + 256 * packBytes (xs.take j) + 256 ^ (j + 1) * packBytes (xs.drop (j + 1)) := by
    have hgd : xs.getD j default = xs[j] := by simp [List.getD_eq_getElem?_getD, hj]
    unfold mtfMove
    dsimp only
    rw [hgd, List.cons_append, packBytes, packBytes_append, htake_len, Nat.mul_add, Nat.pow_succ,
      Nat.mul_comm (256 ^ j) 256, Nat.mul_assoc, Nat.add_assoc]
  unfold mtfTakeU64
  rw [hv, hlo, hhi, hfst, hsnd]

/-- Reference selector decoder matching `src/block.rs:380–406`: reads `nSel` unary-MTF
selectors, validates `j < nGroups` and `overran` on every selector, and retains the first
`min nSel maxSelectors` decoded table indices. -/
def decodeSelectorsLoop (data : List UInt8) (nGroups : Nat)
    (i rem pos : Nat) (mtf accRev : List Nat) :
    Except ErrorKind (List Nat × Nat) :=
  match rem with
  | 0 => Except.ok (accRev.reverse, pos)
  | rem' + 1 =>
    match decodeUnary data pos nGroups 0 with
    | none => Except.error ErrorKind.badSelector
    | some (j, pos') =>
      if pos' > 8 * data.length then
        Except.error ErrorKind.truncated
      else if i < maxSelectors then
        let (v, mtf') := mtfMove mtf j
        decodeSelectorsLoop data nGroups (i + 1) rem' pos' mtf' (v :: accRev)
      else
        decodeSelectorsLoop data nGroups (i + 1) rem' pos' mtf accRev

def decodeSelectorsRef (data : List UInt8) (pos nGroups nSel : Nat) :
    Except ErrorKind (List Nat × Nat) :=
  if nGroups < minGroups ∨ nGroups > maxGroups then
    Except.error ErrorKind.badGroups
  else if nSel < 1 then
    Except.error ErrorKind.badSelectors
  else
    decodeSelectorsLoop data nGroups 0 nSel pos (List.range nGroups) []

private theorem decodeSelectorsLoop_bounds (data : List UInt8) (nGroups : Nat)
    (rem : Nat) :
    ∀ (i pos : Nat) (mtf accRev sels : List Nat) (pos' : Nat),
      mtf.length = nGroups →
      (∀ g ∈ mtf, g < nGroups) →
      (∀ g ∈ accRev, g < nGroups) →
      decodeSelectorsLoop data nGroups i rem pos mtf accRev = Except.ok (sels, pos') →
      (∀ g ∈ sels, g < nGroups) ∧ sels.length = accRev.length + min rem (maxSelectors - i) := by
  induction rem with
  | zero =>
    intro i pos mtf accRev sels pos' _ _ hacc hok
    simp only [decodeSelectorsLoop, Except.ok.injEq, Prod.mk.injEq] at hok
    rcases hok with ⟨rfl, rfl⟩
    refine ⟨fun g hg => hacc g (List.mem_reverse.mp hg), by simp⟩
  | succ rem ih =>
    intro i pos mtf accRev sels pos' hlen hmtf hacc hok
    unfold decodeSelectorsLoop at hok
    cases hu : decodeUnary data pos nGroups 0 with
    | none => rw [hu] at hok; cases hok
    | some jp =>
      rcases jp with ⟨j, p1⟩
      rw [hu] at hok
      have ⟨_, hj_lt, _⟩ := decodeUnary_lt data pos nGroups 0 j p1 hu
      have hj_len : j < mtf.length := by omega
      by_cases hover : p1 > 8 * data.length
      · simp [hover] at hok
      · simp only [hover, ↓reduceIte] at hok
        by_cases hi : i < maxSelectors
        · simp only [hi, ↓reduceIte] at hok
          have hv_lt : (mtfMove mtf j).1 < nGroups := by
            rw [mtfMove_fst mtf hj_len]
            exact hmtf _ (List.getElem_mem hj_len)
          have hmtf' : ∀ g ∈ (mtfMove mtf j).2, g < nGroups := fun g hg =>
            hmtf g ((mtfMove_perm mtf hj_len).mem_iff.mp hg)
          have hacc' : ∀ g ∈ (mtfMove mtf j).1 :: accRev, g < nGroups := by
            intro g hg
            rcases List.mem_cons.mp hg with rfl | hrest
            · exact hv_lt
            · exact hacc g hrest
          have ⟨hb, hl⟩ := ih (i + 1) p1 (mtfMove mtf j).2 ((mtfMove mtf j).1 :: accRev) sels pos'
            (by rw [mtfMove_length mtf hj_len, hlen]) hmtf' hacc' hok
          refine ⟨hb, ?_⟩
          simp only [List.length_cons] at hl
          omega
        · simp only [hi, ↓reduceIte] at hok
          have ⟨hb, hl⟩ := ih (i + 1) p1 mtf accRev sels pos' hlen hmtf hacc hok
          refine ⟨hb, ?_⟩
          omega

/-- Every decoded selector index lies in `0 .. nGroups - 1` and the retained list has
exact length `min nSel maxSelectors`. -/
theorem decodeSelectorsRef_bounds (data : List UInt8) (pos nGroups nSel : Nat)
    {sels : List Nat} {pos' : Nat}
    (h : decodeSelectorsRef data pos nGroups nSel = Except.ok (sels, pos')) :
    minGroups ≤ nGroups ∧ nGroups ≤ maxGroups ∧ 1 ≤ nSel ∧
    (∀ g ∈ sels, g < nGroups) ∧ sels.length = min nSel maxSelectors := by
  unfold decodeSelectorsRef at h
  split at h
  · cases h
  · next hgrp =>
    split at h
    · cases h
    · next hsel =>
      have ⟨hb, hl⟩ := decodeSelectorsLoop_bounds data nGroups nSel 0 pos
        (List.range nGroups) [] sels pos' (by simp) (fun g hg => by simpa using hg)
        (fun _ hg => by cases hg) h
      simp only [List.length_nil, Nat.zero_add, Nat.sub_zero] at hl
      exact ⟨by omega, by omega, by omega, hb, hl⟩

/-- Coalesce adjacent identical selectors into `(group, count)` runs (`src/block.rs:393–401`). -/
def coalesceSelectors : List Nat → List (Nat × Nat)
  | [] => []
  | g :: rest =>
    match coalesceSelectors rest with
    | [] => [(g, 1)]
    | (g', n) :: tail =>
      if g = g' then (g', n + 1) :: tail else (g, 1) :: (g', n) :: tail

/-- Expand coalesced `(group, count)` runs back into individual selectors. -/
def expandSelectorRuns (runs : List (Nat × Nat)) : List Nat :=
  runs.flatMap fun (g, n) => List.replicate n g

/-- Selector run coalescing is lossless. -/
theorem expandSelectorRuns_coalesce (sels : List Nat) :
    expandSelectorRuns (coalesceSelectors sels) = sels := by
  induction sels with
  | nil => rfl
  | cons g rest ih =>
    unfold coalesceSelectors
    cases hc : coalesceSelectors rest with
    | nil =>
      rw [hc] at ih
      simp only [expandSelectorRuns, List.flatMap_nil] at ih
      rw [← ih]
      rfl
    | cons p tail =>
      rcases p with ⟨g', n⟩
      rw [hc] at ih
      by_cases heq : g = g'
      · simp only [heq, ↓reduceIte, expandSelectorRuns, List.flatMap_cons, List.replicate_succ] at ih ⊢
        rw [List.cons_append, ih]
      · simp only [heq, ↓reduceIte, expandSelectorRuns, List.flatMap_cons] at ih ⊢
        simpa using ih

/-! ## 2. Delta-Coded Code Lengths and 8-bit `DELTA_LUT` Equivalence (`src/block.rs:414–541`) -/

/-- Reference bit-by-bit single code-length decoder matching `src/block.rs:521–536`.
Uses explicit fuel `8 * data.length + 2 - pos` so termination is structural and never
truncates before the real `Truncated` check `pos + 2 > 8 * data.length`. -/
def readOneLengthFuel (data : List UInt8) : Nat → Nat → Nat → Except ErrorKind (Nat × Nat)
  | 0, _, _ => Except.error ErrorKind.truncated
  | fuel + 1, pos, curr =>
    if curr < 1 ∨ curr > maxCodeLen then
      Except.error ErrorKind.badCodeLength
    else if !bitAt data pos then
      Except.ok (curr, pos + 1)
    else
      let curr' := if bitAt data (pos + 1) then curr - 1 else curr + 1
      if pos + 2 > 8 * data.length then
        Except.error ErrorKind.truncated
      else
        readOneLengthFuel data fuel (pos + 2) curr'

def readOneLength (data : List UInt8) (pos curr : Nat) : Except ErrorKind (Nat × Nat) :=
  readOneLengthFuel data (8 * data.length + 2) pos curr

/-- Notice: whenever `readOneLengthFuel` finishes within `fuel` steps without hitting `fuel = 0`
(in particular whenever `pos + 2 * steps ≤ 8 * data.length` or fuel exceeds remaining bits),
adding extra fuel never changes the result. -/
theorem readOneLengthFuel_mono (data : List UInt8) (fuel : Nat) :
    ∀ (pos curr : Nat) (res : Nat × Nat),
      readOneLengthFuel data fuel pos curr = Except.ok res →
      ∀ fuel', fuel ≤ fuel' →
        readOneLengthFuel data fuel' pos curr = Except.ok res := by
  induction fuel with
  | zero => intro _ _ _ h; cases h
  | succ fuel ih =>
    intro pos curr res h fuel' hle
    cases fuel' with
    | zero => omega
    | succ fuel'' =>
      unfold readOneLengthFuel at h ⊢
      by_cases hbad : curr < 1 ∨ curr > maxCodeLen
      · simp only [hbad, ↓reduceIte] at h
        cases h
      · simp only [hbad, ↓reduceIte] at h ⊢
        cases hb0 : bitAt data pos
        · simp only [hb0, Bool.not_false, ↓reduceIte] at h ⊢
          exact h
        · simp only [hb0, Bool.not_true, Bool.false_eq_true, ↓reduceIte] at h ⊢
          by_cases hover : pos + 2 > 8 * data.length
          · simp only [hover, ↓reduceIte] at h
            cases h
          · simp only [hover, ↓reduceIte] at h ⊢
            exact ih _ _ res h fuel'' (by omega)

/-- Read `rem` delta-coded code lengths starting from `(pos, curr)`. -/
def readLengthsLoop (data : List UInt8) : Nat → Nat → Nat → Except ErrorKind (List Nat × Nat × Nat)
  | 0, pos, curr => Except.ok ([], pos, curr)
  | rem + 1, pos, curr =>
    match readOneLength data pos curr with
    | Except.error e => Except.error e
    | Except.ok (len, pos') =>
      match readLengthsLoop data rem pos' len with
      | Except.error e => Except.error e
      | Except.ok (rest, pos'', curr'') => Except.ok (len :: rest, pos'', curr'')

/-- Top-level reference code-length table decoder (`src/block.rs:493–541`). -/
def readLengthsRef (data : List UInt8) (pos alpha : Nat) : Except ErrorKind (List Nat × Nat) :=
  let curr := readBits data pos 5
  match readLengthsLoop data alpha (pos + 5) curr with
  | Except.error e => Except.error e
  | Except.ok (lens, pos', _) => Except.ok (lens, pos')

/-- One complete delta-coded length inside an 8-bit prefix (`prefix8`), matching the inner
loop of `build_delta_lut` (`src/block.rs:445–469`): tracks bit index `b`, offset `o`, and
running bounds `(lo, hi)` over every intermediate length visited. -/
def scanOneDelta (prefix8 : Nat) : Nat → Nat → Int → Int → Int → Option (Nat × Int × Int × Int)
  | 0, _, _, _, _ => none
  | fuel + 1, b, o, lo, hi =>
    if b ≥ 8 then
      none
    else
      let first := prefix8.testBit (7 - b)
      let b1 := b + 1
      if !first then
        some (b1, o, lo, hi)
      else if b1 ≥ 8 then
        none
      else
        let second := prefix8.testBit (7 - b1)
        let o' := o + (if second then (-1 : Int) else 1)
        scanOneDelta prefix8 fuel (b1 + 1) o' (min lo o') (max hi o')

/-- Monotonicity of `[lo, hi]` bounds during `scanOneDelta`. -/
private theorem scanOneDelta_mono (prefix8 : Nat) (fuel : Nat) :
    ∀ b o lo hi bE oE loE hiE,
      scanOneDelta prefix8 fuel b o lo hi = some (bE, oE, loE, hiE) →
      loE ≤ lo ∧ hi ≤ hiE := by
  induction fuel with
  | zero => intro _ _ _ _ _ _ _ _ hs; cases hs
  | succ f ihf =>
    intro b o lo hi bE oE loE hiE hs
    unfold scanOneDelta at hs
    split at hs
    · cases hs
    · dsimp only at hs
      split at hs
      · injection hs with ht
        have hl : lo = loE := congrArg (fun x => x.2.2.1) ht
        have hh : hi = hiE := congrArg (fun x => x.2.2.2) ht
        omega
      · split at hs
        · cases hs
        · have ⟨h1, h2⟩ := ihf _ _ _ _ _ _ _ _ hs
          omega

/-- Soundness of one `scanOneDelta` entry against `readOneLengthFuel`:
when `prefix8 = readBits data pos0 8` lies entirely inside `data` (`pos0 + 8 ≤ 8 * data.length`),
and `curr` stays inside `[1, 20]` across `[lo, hi]`, `scanOneDelta` produces the EXACT same
length and final bit position as `readOneLength`. -/
private theorem scanOneDelta_eq_readOneLengthFuel (data : List UInt8) (pos0 prefix8 : Nat)
    (hpref : prefix8 = readBits data pos0 8)
    (hin : pos0 + 8 ≤ 8 * data.length) (fuel : Nat) :
    ∀ (b : Nat) (o lo hi : Int) (curr : Nat) (bEnd : Nat) (oEnd loEnd hiEnd : Int),
      scanOneDelta prefix8 fuel b o lo hi = some (bEnd, oEnd, loEnd, hiEnd) →
      lo ≤ o → o ≤ hi →
      (1 : Int) ≤ (curr : Int) + (loEnd - o) →
      (curr : Int) + (hiEnd - o) ≤ (maxCodeLen : Int) →
      ∀ rFuel, fuel ≤ rFuel →
        readOneLengthFuel data rFuel (pos0 + b) curr =
          Except.ok (((curr : Int) + (oEnd - o)).toNat, pos0 + bEnd) ∧
        bEnd ≤ 8 ∧ loEnd ≤ oEnd ∧ oEnd ≤ hiEnd := by
  induction fuel with
  | zero => intro _ _ _ _ _ _ _ _ _ h; cases h
  | succ fuel ih =>
    intro b o lo hi curr bEnd oEnd loEnd hiEnd hscan hlo hhi hmin hmax rFuel hrf
    cases rFuel with
    | zero => omega
    | succ rFuel' =>
      unfold scanOneDelta at hscan
      split at hscan
      · cases hscan
      · next hlt8 =>
        have hbit1 : prefix8.testBit (7 - b) = bitAt data (pos0 + b) := by
          rw [hpref, testBit_readBits]
          have h7 : 7 - b < 8 := by omega
          have hsub : 8 - 1 - (7 - b) = b := by omega
          simp [h7, hsub]
        dsimp only at hscan
        rw [hbit1] at hscan
        split at hscan
        · next hfirst0 =>
          injection hscan with htuple
          have hbEnd : b + 1 = bEnd := congrArg Prod.fst htuple
          have hrest := congrArg Prod.snd htuple
          have hoEnd : o = oEnd := congrArg Prod.fst hrest
          have hrest2 := congrArg Prod.snd hrest
          have hloEnd : lo = loEnd := congrArg Prod.fst hrest2
          have hhiEnd : hi = hiEnd := congrArg Prod.snd hrest2
          subst hbEnd; subst hoEnd; subst hloEnd; subst hhiEnd
          have hcurr_ok : ¬(curr < 1 ∨ curr > maxCodeLen) := by
            simp only [maxCodeLen] at hmax ⊢; omega
          unfold readOneLengthFuel
          simp only [hcurr_ok, ↓reduceIte, hfirst0]
          refine ⟨?_, by omega, hlo, hhi⟩
          exact congrArg Except.ok (Prod.ext (by omega) rfl)
        · next hfirst1 =>
          split at hscan
          · cases hscan
          · next hb1_lt8 =>
            have hbit2 : prefix8.testBit (7 - (b + 1)) = bitAt data (pos0 + (b + 1)) := by
              rw [hpref, testBit_readBits]
              have h7 : 6 - b < 8 := by omega
              have hsub : 7 - (6 - b) = b + 1 := by omega
              rw [show 7 - (b + 1) = 6 - b by omega]
              simp [h7, hsub]
            rw [hbit2] at hscan
            let delta : Int := if bitAt data (pos0 + (b + 1)) then (-1 : Int) else 1
            let o' : Int := o + delta
            have ⟨hlo_le, hhi_ge⟩ := scanOneDelta_mono prefix8 fuel (b + 2) o' (min lo o') (max hi o') bEnd oEnd loEnd hiEnd hscan
            have hcurr_ok : ¬(curr < 1 ∨ curr > maxCodeLen) := by
              simp only [maxCodeLen] at hmax ⊢; omega
            have hcurr'_int : ((if bitAt data (pos0 + b + 1) then curr - 1 else curr + 1 : Nat) : Int) =
                (curr : Int) + delta := by
              have hpos_eq : pos0 + b + 1 = pos0 + (b + 1) := by omega
              rw [hpos_eq]
              dsimp only [delta]
              cases bitAt data (pos0 + (b + 1))
              · simp
              · simp; omega
            have hnot_over : ¬(pos0 + b + 2 > 8 * data.length) := by omega
            have ⟨hrec, hbEnd_le, hlo_e, hhi_e⟩ :=
              ih (b + 2) o' (min lo o') (max hi o')
                (if bitAt data (pos0 + b + 1) then curr - 1 else curr + 1)
                bEnd oEnd loEnd hiEnd hscan (min_le_right _ _) (le_max_right _ _)
                (by rw [hcurr'_int]; dsimp only [o']; omega)
                (by rw [hcurr'_int]; dsimp only [o']; omega)
                rFuel' (by omega)
            unfold readOneLengthFuel
            simp only [hcurr_ok, ↓reduceIte, hfirst1, hnot_over]
            rw [show pos0 + b + 2 = pos0 + (b + 2) by omega, hrec]
            refine ⟨?_, hbEnd_le, hlo_e, hhi_e⟩
            exact congrArg Except.ok (Prod.ext (by rw [hcurr'_int]; dsimp only [o']; congr 1; omega) rfl)

/-- Full `DELTA_LUT` entry (`src/block.rs:420–486`) computed from an 8-bit prefix. -/
structure DeltaEntry where
  bits : Nat
  offs : List Int
  minOff : Int
  maxOff : Int
  net : Int
  deriving DecidableEq, Repr, BEq

def buildDeltaEntryAux (prefix8 : Nat) : Nat → Nat → Int → Int → Int → List Int → DeltaEntry
  | 0, bit, off, lo, hi, accRev =>
    { bits := bit, offs := accRev.reverse, minOff := lo, maxOff := hi, net := off }
  | rem + 1, bit, off, lo, hi, accRev =>
    match scanOneDelta prefix8 8 bit off lo hi with
    | none =>
      { bits := bit, offs := accRev.reverse, minOff := lo, maxOff := hi, net := off }
    | some (bit', off', lo', hi') =>
      buildDeltaEntryAux prefix8 rem bit' off' lo' hi' (off' :: accRev)

def buildDeltaEntry (prefix8 : Nat) : DeltaEntry :=
  buildDeltaEntryAux prefix8 8 0 0 0 0 []

private theorem buildDeltaEntryAux_props (prefix8 : Nat) (s : Nat) :
    ∀ b' o' l' h' ar,
      (buildDeltaEntryAux prefix8 s b' o' l' h' ar).minOff ≤ l' ∧
      h' ≤ (buildDeltaEntryAux prefix8 s b' o' l' h' ar).maxOff ∧
      ar.length ≤ (buildDeltaEntryAux prefix8 s b' o' l' h' ar).offs.length ∧
      (buildDeltaEntryAux prefix8 s b' o' l' h' ar).offs.take ar.length = ar.reverse := by
  induction s with
  | zero =>
    intro b' o' l' h' ar
    simp [buildDeltaEntryAux]
  | succ s ihs =>
    intro b' o' l' h' ar
    unfold buildDeltaEntryAux
    cases hs2 : scanOneDelta prefix8 8 b' o' l' h' with
    | none => simp
    | some r2 =>
      rcases r2 with ⟨b2, o2, l2, h2⟩
      dsimp only
      have ⟨hlm, hhm⟩ := scanOneDelta_mono prefix8 8 b' o' l' h' b2 o2 l2 h2 hs2
      have ⟨h1, h2', h3, h4⟩ := ihs b2 o2 l2 h2 (o2 :: ar)
      refine ⟨le_trans h1 hlm, le_trans hhm h2', by simp at h3; omega, ?_⟩
      have htake : ((buildDeltaEntryAux prefix8 s b2 o2 l2 h2 (o2 :: ar)).offs.take (ar.length + 1)).take ar.length =
          (o2 :: ar).reverse.take ar.length := congrArg (List.take ar.length) h4
      rw [List.take_take, Nat.min_eq_left (Nat.le_succ _)] at htake
      rw [htake, List.reverse_cons, List.take_append_of_le_length (by simp)]
      simp

/-- **Main `DELTA_LUT` Equivalence Theorem (`src/block.rs:493–513`)**:
Whenever the next 8 bits lie inside `data` (`pos + 8 ≤ 8 * data.length`), `e = buildDeltaEntry (readBits data pos 8)`
has `e.offs.length ≤ rem`, and `1 ≤ curr + e.minOff ∧ curr + e.maxOff ≤ 20`, applying `e`
in one lookup yields the EXACT same code lengths, final `curr`, and bit position as running
`readLengthsLoop` bit-by-bit. -/
theorem deltaEntry_step_sound (data : List UInt8) (pos0 prefix8 : Nat)
    (hpref : prefix8 = readBits data pos0 8)
    (hin : pos0 + 8 ≤ 8 * data.length) :
    ∀ (steps bit : Nat) (off lo hi : Int) (accRev : List Int) (curr0 : Nat),
      lo ≤ off → off ≤ hi →
      (1 : Int) ≤ (curr0 : Int) + (buildDeltaEntryAux prefix8 steps bit off lo hi accRev).minOff →
      (curr0 : Int) + (buildDeltaEntryAux prefix8 steps bit off lo hi accRev).maxOff ≤ (maxCodeLen : Int) →
      let e := buildDeltaEntryAux prefix8 steps bit off lo hi accRev
      let tailOffs := e.offs.drop accRev.length
      readLengthsLoop data tailOffs.length (pos0 + bit) ((curr0 : Int) + off).toNat =
        Except.ok (tailOffs.map (fun o => ((curr0 : Int) + o).toNat),
          pos0 + e.bits, ((curr0 : Int) + e.net).toNat) := by
  intro steps
  induction steps with
  | zero =>
    intro bit off lo hi accRev curr0 _ _ _ _
    dsimp only [buildDeltaEntryAux]
    have hdrop : accRev.reverse.drop accRev.length = [] := by simp
    rw [hdrop]
    rfl
  | succ steps ih =>
    intro bit off lo hi accRev curr0 hlo hhi hmin hmax
    dsimp only
    unfold buildDeltaEntryAux at hmin hmax ⊢
    cases hsc : scanOneDelta prefix8 8 bit off lo hi with
    | none =>
      rw [hsc] at hmin hmax
      dsimp only
      have hdrop : accRev.reverse.drop accRev.length = [] := by simp
      rw [hdrop]
      rfl
    | some res =>
      rcases res with ⟨bit', off', lo', hi'⟩
      rw [hsc] at hmin hmax
      dsimp only at hmin hmax ⊢
      have ⟨hlo_e, hhi_e, hlen_e, htake_e⟩ :=
        buildDeltaEntryAux_props prefix8 steps bit' off' lo' hi' (off' :: accRev)
      have ⟨hmon_lo, hmon_hi⟩ := scanOneDelta_mono prefix8 8 bit off lo hi bit' off' lo' hi' hsc
      have hcurr_eq : (((curr0 : Int) + off).toNat : Int) = (curr0 : Int) + off := by omega
      have ⟨hone, _, hlo', hhi'⟩ :=
        scanOneDelta_eq_readOneLengthFuel data pos0 prefix8 hpref hin 8 bit off lo hi
          ((curr0 : Int) + off).toNat bit' off' lo' hi' hsc hlo hhi
          (by rw [hcurr_eq]; omega) (by rw [hcurr_eq]; omega)
          (8 * data.length + 2) (by omega)
      have hone_eq : readOneLength data (pos0 + bit) ((curr0 : Int) + off).toNat =
          Except.ok (((curr0 : Int) + off').toNat, pos0 + bit') := by
        unfold readOneLength
        rw [hone]
        have hnat : ((((curr0 : Int) + off).toNat : Int) + (off' - off)).toNat =
            ((curr0 : Int) + off').toNat := by
          rw [hcurr_eq]
          congr 1
          omega
        exact congrArg Except.ok (Prod.ext hnat rfl)
      set e := buildDeltaEntryAux prefix8 steps bit' off' lo' hi' (off' :: accRev)
      have hidx_lt : accRev.length < e.offs.length := by
        simp only [List.length_cons] at hlen_e; omega
      have hhead : e.offs[accRev.length]'hidx_lt = off' := by
        have hlen_t : accRev.length < (e.offs.take (accRev.length + 1)).length := by
          simp; omega
        have h1 : (e.offs.take (accRev.length + 1))[accRev.length]'hlen_t =
            e.offs[accRev.length]'hidx_lt := List.getElem_take
        rw [← h1]
        have htake' : e.offs.take (accRev.length + 1) = (off' :: accRev).reverse := htake_e
        have h2 : (e.offs.take (accRev.length + 1))[accRev.length]? = some off' := by
          rw [htake', List.reverse_cons, List.getElem?_append_right (by simp)]
          simp
        rw [List.getElem?_eq_getElem hlen_t, Option.some.injEq] at h2
        exact h2
      have hdrop : e.offs.drop accRev.length = off' :: e.offs.drop (accRev.length + 1) := by
        rw [List.drop_eq_getElem_cons hidx_lt, hhead]
      rw [hdrop, List.length_cons, List.map_cons, readLengthsLoop, hone_eq]
      have hih := ih bit' off' lo' hi' (off' :: accRev) curr0 hlo' hhi' hmin hmax
      dsimp only [e] at hih ⊢
      rw [List.length_cons] at hih
      rw [hih]

theorem deltaEntry_eq_readLengthsRef (data : List UInt8) (pos curr : Nat)
    (hin : pos + 8 ≤ 8 * data.length)
    (hmin : (1 : Int) ≤ (curr : Int) + (buildDeltaEntry (readBits data pos 8)).minOff)
    (hmax : (curr : Int) + (buildDeltaEntry (readBits data pos 8)).maxOff ≤ (maxCodeLen : Int)) :
    let e := buildDeltaEntry (readBits data pos 8)
    readLengthsLoop data e.offs.length pos curr =
      Except.ok (e.offs.map (fun o => ((curr : Int) + o).toNat),
        pos + e.bits, ((curr : Int) + e.net).toNat) := by
  have h := deltaEntry_step_sound data pos (readBits data pos 8) rfl hin 8 0 0 0 0 [] curr
    le_rfl le_rfl hmin hmax
  simpa [buildDeltaEntry] using h

/-! ## 3. Canonical Huffman Tables, Kraft Admissibility, and Prefix-Freeness (`src/huff.rs`) -/

/-- Number of symbols with code length `l`. -/
def lenCount (lens : List Nat) (l : Nat) : Nat :=
  lens.count l

/-- Cumulative number of symbols with code length `< l` (`src/huff.rs:395–399`). -/
def cumCount (lens : List Nat) : Nat → Nat
  | 0 => 0
  | l + 1 => cumCount lens l + lenCount lens l

/-- Canonical starting codeword at bit length `l` (`firstCode 0 = 0`,
`firstCode (l + 1) = 2 * (firstCode l + lenCount l)`). Matches `vec` in `src/huff.rs:407–412`. -/
def firstCode (lens : List Nat) : Nat → Nat
  | 0 => 0
  | l + 1 => 2 * (firstCode lens l + lenCount lens l)

/-- Minimum code length in `lens` (clamped to `1..=20` for non-empty valid `lens`). -/
def minCodeLen (lens : List Nat) : Nat :=
  lens.foldl min (maxCodeLen + 1)

/-- Maximum code length in `lens`. -/
def maxCodeLenOf (lens : List Nat) : Nat :=
  lens.foldl max 0

/-- Canonical symbol permutation (`src/huff.rs:400–405`): symbols `0 .. lens.length - 1`
ordered stably by ascending code length `1 ..= 20`. -/
def buildPerm (lens : List Nat) : List Nat :=
  ((List.range (maxCodeLen + 1)).drop 1).flatMap fun l =>
    (List.range lens.length).filter fun sym => lens.getD sym 0 == l

/-- Rank of symbol `sym` among symbols sharing code length `lens[sym]`. -/
def rankInLen (lens : List Nat) (sym : Nat) : Nat :=
  ((List.range sym).filter fun j => lens.getD j 0 == lens.getD sym 0).length

/-- Canonical codeword assigned to symbol `sym`. -/
def canonicalCode (lens : List Nat) (sym : Nat) : Nat :=
  firstCode lens (lens.getD sym 0) + rankInLen lens sym

/-- `limit[l]` from `src/huff.rs:410` (`firstCode l + lenCount l - 1`, or `-1` when `firstCode l = 0` and `lenCount l = 0`). -/
def huffLimit (lens : List Nat) (l : Nat) : Int :=
  ((firstCode lens l + lenCount lens l : Nat) : Int) - 1

/-- `base[l]` from `src/huff.rs:414` (`firstCode l - cumCount l`). -/
def huffBase (lens : List Nat) (l : Nat) : Int :=
  (firstCode lens l : Int) - (cumCount lens l : Int)

/-- Scaled Kraft sum `∑_{l ∈ lens} 2^(20 - l)` (≤ `2^20` iff `∑ 2^{-l} ≤ 1`). -/
def kraftSum (lens : List Nat) : Nat :=
  (lens.map fun l => 2 ^ (maxCodeLen - l)).sum

/-- Valid code lengths: non-empty, every length in `1..=20`, and Kraft-admissible (`∑ 2^{-l} ≤ 1`). -/
structure KraftValid (lens : List Nat) : Prop where
  nonempty : 0 < lens.length
  bounds : ∀ l ∈ lens, 1 ≤ l ∧ l ≤ maxCodeLen
  kraft : kraftSum lens ≤ 2 ^ maxCodeLen

/-- Helper: partition of `List.range n` by code length `1..=20` is a permutation of `List.range n`. -/
private theorem flatMap_filter_perm (lens : List Nat) :
    ∀ k, ((List.range k).flatMap fun l =>
        (List.range lens.length).filter fun sym => lens.getD sym 0 == l).Perm
      ((List.range lens.length).filter fun sym => lens.getD sym 0 < k) := by
  intro k
  induction k with
  | zero => simp
  | succ k ih =>
    rw [List.range_succ, List.flatMap_append, List.flatMap_singleton]
    have hsplit : ((List.range lens.length).filter fun sym => lens.getD sym 0 < k + 1).Perm
        (((List.range lens.length).filter fun sym => lens.getD sym 0 < k) ++
         ((List.range lens.length).filter fun sym => lens.getD sym 0 == k)) := by
      have hgen : ∀ (xs : List Nat),
          (xs.filter fun sym => lens.getD sym 0 < k + 1).Perm
          ((xs.filter fun sym => lens.getD sym 0 < k) ++
           (xs.filter fun sym => lens.getD sym 0 == k)) := by
        intro xs
        induction xs with
        | nil => simp
        | cons x xs ihx =>
          simp only [List.filter_cons]
          by_cases hlt : lens.getD x 0 < k
          · have hlt1 : lens.getD x 0 < k + 1 := by omega
            have hne : (lens.getD x 0 == k) = false := beq_false_of_ne (by omega)
            simp only [decide_eq_true hlt1, decide_eq_true hlt, hne, ↓reduceIte, Bool.false_eq_true,
              List.cons_append]
            exact ihx.cons x
          · by_cases heq : lens.getD x 0 = k
            · have hlt1 : lens.getD x 0 < k + 1 := by omega
              have hbeq : (lens.getD x 0 == k) = true := beq_iff_eq.mpr heq
              simp only [decide_eq_true hlt1, decide_eq_false hlt, hbeq, ↓reduceIte, Bool.false_eq_true]
              exact (ihx.cons x).trans List.perm_middle.symm
            · have hnot1 : ¬(lens.getD x 0 < k + 1) := by omega
              have hne : (lens.getD x 0 == k) = false := beq_false_of_ne heq
              simp only [decide_eq_false hnot1, decide_eq_false hlt, hne, Bool.false_eq_true, ↓reduceIte]
              exact ihx
      exact hgen (List.range lens.length)
    exact (ih.append_right _).trans hsplit.symm

/-- `buildPerm lens` is an exact permutation of `0 .. lens.length - 1`. -/
theorem buildPerm_perm (lens : List Nat) (hb : ∀ l ∈ lens, 1 ≤ l ∧ l ≤ maxCodeLen) :
    (buildPerm lens).Perm (List.range lens.length) := by
  have h0 : ((List.range lens.length).filter fun sym => lens.getD sym 0 == 0) = [] := by
    rw [List.filter_eq_nil_iff]
    intro sym hsym
    have hlt : sym < lens.length := List.mem_range.mp hsym
    have hmem : lens[sym]'hlt ∈ lens := List.getElem_mem hlt
    have ⟨hge1, _⟩ := hb _ hmem
    have hgd : lens.getD sym 0 = lens[sym]'hlt := by simp [List.getD_eq_getElem?_getD, hlt]
    rw [hgd]
    simp; omega
  have hrange : List.range (maxCodeLen + 1) = 0 :: (List.range (maxCodeLen + 1)).drop 1 := by
    have hget := List.drop_eq_getElem_cons (i := 0) (l := List.range (maxCodeLen + 1)) (by simp [maxCodeLen])
    simpa using hget
  have hperm := flatMap_filter_perm lens (maxCodeLen + 1)
  have hbuild_eq : (List.range (maxCodeLen + 1)).flatMap
      (fun l => (List.range lens.length).filter fun sym => lens.getD sym 0 == l) =
      buildPerm lens := by
    conv_lhs => rw [hrange]
    rw [List.flatMap_cons, h0, List.nil_append]
    rfl
  rw [hbuild_eq] at hperm
  have hall : ((List.range lens.length).filter fun sym => lens.getD sym 0 < maxCodeLen + 1) =
      List.range lens.length := by
    rw [List.filter_eq_self]
    intro sym hsym
    have hlt : sym < lens.length := List.mem_range.mp hsym
    have ⟨_, hle⟩ := hb _ (List.getElem_mem hlt)
    have hgd : lens.getD sym 0 = lens[sym]'hlt := by simp [List.getD_eq_getElem?_getD, hlt]
    rw [hgd]; simp; omega
  rwa [hall] at hperm

/-- Number of symbols in `0 .. lens.length - 1` with code length `l` equals `lenCount lens l`. -/
theorem filter_range_len_eq_lenCount (lens : List Nat) (l : Nat) :
    ((List.range lens.length).filter fun sym => lens.getD sym 0 == l).length = lenCount lens l := by
  unfold lenCount
  have hgen : ∀ (xs : List Nat),
      ((List.range xs.length).filter fun sym => xs.getD sym 0 == l).length = xs.count l := by
    intro xs
    induction xs with
    | nil => simp
    | cons x xs ih =>
      rw [List.length_cons, List.range_succ_eq_map, List.filter_cons, List.filter_map]
      simp only [Function.comp_def, List.getD_cons_zero, List.getD_cons_succ, List.count_cons]
      have hmap_len : (List.map Nat.succ ((List.range xs.length).filter fun sym => xs.getD sym 0 == l)).length =
          ((List.range xs.length).filter fun sym => xs.getD sym 0 == l).length := List.length_map _
      by_cases hxl : x = l
      · subst hxl
        simp only [beq_self_eq_true, ↓reduceIte, List.length_cons, hmap_len, ih]
      · have h1 : (x == l) = false := beq_false_of_ne hxl
        simp only [h1, Bool.false_eq_true, ↓reduceIte, hmap_len, ih, Nat.add_zero]
  exact hgen lens

/-- Key Kraft-codeword identity: `firstCode lens l * 2^(20 - l)` equals the partial Kraft
sum over all symbols with code length `< l`. -/
theorem firstCode_mul_pow_eq_partial_kraft (lens : List Nat) :
    ∀ l ≤ maxCodeLen,
      firstCode lens l * 2 ^ (maxCodeLen - l) =
        ((List.range l).map fun k => lenCount lens k * 2 ^ (maxCodeLen - k)).sum := by
  intro l hl
  induction l with
  | zero => simp [firstCode]
  | succ l ih =>
    rw [firstCode, List.range_succ, List.map_append, List.map_singleton, List.sum_append,
      List.sum_singleton, ← ih (by omega)]
    have hpow : 2 ^ (maxCodeLen - l) = 2 * 2 ^ (maxCodeLen - (l + 1)) := by
      have hsub : maxCodeLen - l = (maxCodeLen - (l + 1)) + 1 := by omega
      rw [hsub, Nat.pow_succ, Nat.mul_comm]
    rw [hpow]
    rw [Nat.mul_add, Nat.add_mul, Nat.mul_assoc, Nat.mul_left_comm 2 (firstCode lens l),
      ← Nat.mul_assoc, Nat.mul_assoc 2, Nat.mul_left_comm 2 (lenCount lens l), ← Nat.mul_assoc]

private theorem sum_lenCount_weight_eq_kraftSum (lens : List Nat)
    (hb : ∀ l ∈ lens, 1 ≤ l ∧ l ≤ maxCodeLen) :
    ((List.range (maxCodeLen + 1)).map fun k => lenCount lens k * 2 ^ (maxCodeLen - k)).sum =
      kraftSum lens := by
  unfold kraftSum
  have hgen : ∀ (xs : List Nat), (∀ l ∈ xs, l ≤ maxCodeLen) →
      ((List.range (maxCodeLen + 1)).map fun k => xs.count k * 2 ^ (maxCodeLen - k)).sum =
        (xs.map fun l => 2 ^ (maxCodeLen - l)).sum := by
    intro xs hxs
    induction xs with
    | nil =>
      simp only [List.count_nil, Nat.zero_mul, List.map_nil, List.sum_nil]
      have hzero : ∀ n, ((List.range n).map fun _ => (0 : Nat)).sum = 0 := by
        intro n; induction n with
        | zero => simp
        | succ n ihn => rw [List.range_succ, List.map_append, List.sum_append, ihn]; simp
      exact hzero (maxCodeLen + 1)
    | cons x xs ih =>
      have hx : x ≤ maxCodeLen := hxs x (by simp)
      have hrest : ∀ l ∈ xs, l ≤ maxCodeLen := fun l hl => hxs l (List.mem_cons_of_mem x hl)
      rw [List.map_cons, List.sum_cons, ← ih hrest]
      -- Split off the single term `k = x` where `count` increments by 1
      have hsum_add : ∀ (ks : List Nat), ks.Nodup → x ∈ ks →
          (ks.map fun k => (x :: xs).count k * 2 ^ (maxCodeLen - k)).sum =
            2 ^ (maxCodeLen - x) + (ks.map fun k => xs.count k * 2 ^ (maxCodeLen - k)).sum := by
        intro ks hnd hmem
        induction ks with
        | nil => cases hmem
        | cons k ks ihk =>
          have ⟨hk_not, hnd_ks⟩ := List.nodup_cons.mp hnd
          simp only [List.map_cons, List.sum_cons]
          by_cases hkx : x = k
          · subst hkx
            rw [List.count_cons_self]
            have hrest_eq : (ks.map fun y => (x :: xs).count y * 2 ^ (maxCodeLen - y)) =
                ks.map fun y => xs.count y * 2 ^ (maxCodeLen - y) := by
              apply List.map_congr_left
              intro y hy
              have hne : x ≠ y := fun heq => hk_not (heq ▸ hy)
              rw [List.count_cons_of_ne hne]
            rw [hrest_eq, Nat.add_mul, Nat.one_mul]
            omega
          · have hmem_ks : x ∈ ks := (List.mem_cons.mp hmem).resolve_left hkx
            rw [List.count_cons_of_ne hkx, ihk hnd_ks hmem_ks]
            omega
      exact hsum_add (List.range (maxCodeLen + 1)) List.nodup_range (List.mem_range.mpr (by omega))
  exact hgen lens (fun l hl => (hb l hl).2)

/-- **Kraft Code-Space Bound**: Under `KraftValid lens`, at every code length `l ≤ 20`,
`firstCode lens l + lenCount lens l ≤ 2 ^ l` (so every assigned canonical codeword fits
strictly inside `l` bits without overflow). -/
theorem firstCode_add_count_le_pow (lens : List Nat) (hv : KraftValid lens)
    {l : Nat} (hl : l ≤ maxCodeLen) :
    firstCode lens l + lenCount lens l ≤ 2 ^ l := by
  have h1 := firstCode_mul_pow_eq_partial_kraft lens l hl
  have hprefix :
      ((List.range (l + 1)).map fun k => lenCount lens k * 2 ^ (maxCodeLen - k)).sum ≤
        ((List.range (maxCodeLen + 1)).map fun k => lenCount lens k * 2 ^ (maxCodeLen - k)).sum := by
    have hsplit : List.range (maxCodeLen + 1) =
        List.range (l + 1) ++ ((List.range (maxCodeLen + 1)).drop (l + 1)) :=
      (List.take_append_drop (l + 1) (List.range (maxCodeLen + 1))).symm.trans (by
        rw [List.take_range, Nat.min_eq_left (by omega)])
    conv_rhs => rw [hsplit, List.map_append, List.sum_append]
    exact Nat.le_add_right _ _
  rw [sum_lenCount_weight_eq_kraftSum lens hv.bounds] at hprefix
  rw [List.range_succ, List.map_append, List.map_singleton, List.sum_append,
    List.sum_singleton, ← h1, ← Nat.add_mul] at hprefix
  have hbound : (firstCode lens l + lenCount lens l) * 2 ^ (maxCodeLen - l) ≤
      2 ^ l * 2 ^ (maxCodeLen - l) := by
    have hpow : 2 ^ l * 2 ^ (maxCodeLen - l) = 2 ^ maxCodeLen := by
      rw [← Nat.pow_add, Nat.add_sub_of_le hl]
    rw [hpow]
    exact le_trans hprefix hv.kraft
  exact Nat.le_of_mul_le_mul_right hbound (Nat.two_pow_pos _)

theorem rankInLen_lt_lenCount (lens : List Nat) {sym : Nat} (hsym : sym < lens.length) :
    rankInLen lens sym < lenCount lens (lens.getD sym 0) := by
  rw [← filter_range_len_eq_lenCount]
  unfold rankInLen
  have hsplit : List.range lens.length =
      List.range sym ++ sym :: ((List.range lens.length).drop (sym + 1)) := by
    have h1 := (List.take_append_drop sym (List.range lens.length)).symm
    have h2 : (List.range lens.length).drop sym =
        sym :: ((List.range lens.length).drop (sym + 1)) := by
      have hget := List.drop_eq_getElem_cons (i := sym) (l := List.range lens.length) (by simp; exact hsym)
      simpa using hget
    rw [h2, List.take_range, Nat.min_eq_left (le_of_lt hsym)] at h1
    exact h1
  conv_rhs => rw [hsplit, List.filter_append, List.filter_cons]
  simp only [beq_self_eq_true, ↓reduceIte, List.length_append, List.length_cons]
  omega

theorem canonicalCode_lt_pow (lens : List Nat) (hv : KraftValid lens)
    {sym : Nat} (hsym : sym < lens.length) :
    canonicalCode lens sym < 2 ^ (lens.getD sym 0) := by
  have hmem : lens[sym]'hsym ∈ lens := List.getElem_mem hsym
  have hgd : lens.getD sym 0 = lens[sym]'hsym := by simp [List.getD_eq_getElem?_getD, hsym]
  have hle : lens.getD sym 0 ≤ maxCodeLen := hgd ▸ (hv.bounds _ hmem).2
  have hrank := rankInLen_lt_lenCount lens hsym
  have hfc := firstCode_add_count_le_pow lens hv hle
  unfold canonicalCode
  omega

theorem firstCode_mono_shift (lens : List Nat) (l₁ d : Nat) :
    (firstCode lens l₁ + lenCount lens l₁) * 2 ^ (d + 1) ≤ firstCode lens (l₁ + d + 1) := by
  induction d with
  | zero =>
    simp [firstCode]; omega
  | succ d ih =>
    rw [show l₁ + (d + 1) + 1 = (l₁ + d + 1) + 1 by omega, firstCode, Nat.pow_succ]
    have h2 : (firstCode lens l₁ + lenCount lens l₁) * (2 ^ (d + 1) * 2) =
        2 * ((firstCode lens l₁ + lenCount lens l₁) * 2 ^ (d + 1)) := by
      rw [Nat.mul_comm _ 2, ← Nat.mul_assoc, Nat.mul_comm _ 2, Nat.mul_assoc]
    rw [h2]
    omega

/-- **Canonical Prefix-Freeness Theorem**:
Under `KraftValid lens`, no symbol's canonical codeword is a prefix of any other symbol's
canonical codeword. -/
theorem canonical_prefix_free (lens : List Nat) (_hv : KraftValid lens)
    {s₁ s₂ : Nat} (hs₁ : s₁ < lens.length) (_hs₂ : s₂ < lens.length) (hne : s₁ ≠ s₂)
    (hle : lens.getD s₁ 0 ≤ lens.getD s₂ 0) :
    canonicalCode lens s₂ / 2 ^ (lens.getD s₂ 0 - lens.getD s₁ 0) ≠ canonicalCode lens s₁ := by
  set l₁ := lens.getD s₁ 0
  set l₂ := lens.getD s₂ 0
  by_cases heq : l₁ = l₂
  · rw [heq, Nat.sub_self, Nat.pow_zero, Nat.div_one]
    change firstCode lens l₂ + rankInLen lens s₂ ≠ firstCode lens l₁ + rankInLen lens s₁
    rw [← heq]
    intro hc
    have hrank_eq : rankInLen lens s₂ = rankInLen lens s₁ := by omega
    -- Strict monotonicity of `rankInLen` for equal-length symbols
    have hlt_imp : ∀ a b, a < b → lens.getD a 0 = l₁ → lens.getD b 0 = l₁ →
        rankInLen lens a < rankInLen lens b := by
      intro a b hab ha hb
      unfold rankInLen
      rw [ha, hb]
      have hsplit : List.range b = List.range a ++ a :: ((List.range b).drop (a + 1)) := by
        have h1 := (List.take_append_drop a (List.range b)).symm
        have h2 : (List.range b).drop a = a :: ((List.range b).drop (a + 1)) := by
          have hget := List.drop_eq_getElem_cons (i := a) (l := List.range b) (by simp; exact hab)
          simpa using hget
        rw [h2, List.take_range, Nat.min_eq_left (le_of_lt hab)] at h1
        exact h1
      conv_rhs => rw [hsplit, List.filter_append, List.filter_cons]
      have ha_beq : (lens.getD a 0 == l₁) = true := beq_iff_eq.mpr ha
      simp only [ha_beq, ↓reduceIte, List.length_append, List.length_cons]
      omega
    rcases lt_or_gt_of_ne hne with hlt | hgt
    · exact absurd hrank_eq (Nat.ne_of_gt (hlt_imp s₁ s₂ hlt rfl heq.symm))
    · exact absurd hrank_eq (Nat.ne_of_lt (hlt_imp s₂ s₁ hgt heq.symm rfl))
  · have hlt : l₁ < l₂ := lt_of_le_of_ne hle heq
    have hdiv_ge : (firstCode lens l₁ + lenCount lens l₁) * 2 ^ (l₂ - l₁) ≤ firstCode lens l₂ := by
      have hinst := firstCode_mono_shift lens l₁ (l₂ - l₁ - 1)
      rw [show l₂ - l₁ - 1 + 1 = l₂ - l₁ by omega, show l₁ + (l₂ - l₁ - 1) + 1 = l₂ by omega] at hinst
      exact hinst
    have hfc_ge : (firstCode lens l₁ + lenCount lens l₁) * 2 ^ (l₂ - l₁) ≤ canonicalCode lens s₂ := by
      change (firstCode lens l₁ + lenCount lens l₁) * 2 ^ (l₂ - l₁) ≤ firstCode lens l₂ + rankInLen lens s₂
      exact le_trans hdiv_ge (Nat.le_add_right _ _)
    have hdiv : firstCode lens l₁ + lenCount lens l₁ ≤ canonicalCode lens s₂ / 2 ^ (l₂ - l₁) :=
      (Nat.le_div_iff_mul_le (Nat.two_pow_pos _)).mpr hfc_ge
    have hlt_s1 : canonicalCode lens s₁ < firstCode lens l₁ + lenCount lens l₁ := by
      change firstCode lens l₁ + rankInLen lens s₁ < firstCode lens l₁ + lenCount lens l₁
      have hrank : rankInLen lens s₁ < lenCount lens l₁ := rankInLen_lt_lenCount lens hs₁
      omega
    omega

/-- Concrete canonical Huffman table matching `src/huff.rs:134–148`. -/
structure HuffTable where
  lens : List Nat
  perm : List Nat
  minLen : Nat
  maxLen : Nat
  alpha : Nat
  eob : Nat
  deriving DecidableEq, Repr, BEq

def HuffTable.ofLens (lens : List Nat) : HuffTable :=
  { lens := lens
    perm := buildPerm lens
    minLen := minCodeLen lens
    maxLen := maxCodeLenOf lens
    alpha := lens.length
    eob := lens.length - 1 }

/-- Lookup `(zn, zvec)` in `limit`/`base`/`perm` (`src/huff.rs:700–703`). -/
def HuffTable.symbolAt (t : HuffTable) (zn zvec : Nat) : Option Nat :=
  let idx : Int := (zvec : Int) - huffBase t.lens zn
  if (0 : Int) ≤ idx ∧ idx < (t.alpha : Int) then
    t.perm[idx.toNat]?
  else
    none

/-- Reference canonical bit-by-bit decoder matching `src/huff.rs:931–943` (`decode_slow`).
Reads `zn` bits starting at `t.minLen`, advancing `zn` while `zvec > limit[zn]` up to `20`. -/
def HuffTable.decodeSlowLoop (t : HuffTable) (data : List UInt8) (pos : Nat) :
    Nat → Nat → Except ErrorKind (Nat × Nat)
  | 0, _ => Except.error ErrorKind.badHuffmanCode
  | fuel + 1, zn =>
    if zn > maxCodeLen then
      Except.error ErrorKind.badHuffmanCode
    else
      let zvec := readBits data pos zn
      if (zvec : Int) ≤ huffLimit t.lens zn then
        match t.symbolAt zn zvec with
        | some s => Except.ok (s, pos + zn)
        | none => Except.error ErrorKind.badHuffmanCode
      else
        t.decodeSlowLoop data pos fuel (zn + 1)

def HuffTable.decodeSlow (t : HuffTable) (data : List UInt8) (pos : Nat) :
    Except ErrorKind (Nat × Nat) :=
  t.decodeSlowLoop data pos (maxCodeLen + 1) t.minLen

/-- Key indexing lemma for `buildPerm`: for any symbol `sym < lens.length` with length `l`,
`buildPerm lens` places `sym` at index `cumCount lens l + rankInLen lens sym`. -/
theorem buildPerm_getElem_eq (lens : List Nat) (hb : ∀ l ∈ lens, 1 ≤ l ∧ l ≤ maxCodeLen)
    {sym : Nat} (hsym : sym < lens.length) :
    (buildPerm lens)[cumCount lens (lens.getD sym 0) + rankInLen lens sym]? = some sym := by
  set l := lens.getD sym 0
  have hmem : lens[sym]'hsym ∈ lens := List.getElem_mem hsym
  have hgd : l = lens[sym]'hsym := by simp [l, List.getD_eq_getElem?_getD, hsym]
  have hl_bounds : 1 ≤ l ∧ l ≤ maxCodeLen := hgd ▸ hb _ hmem
  -- Split `((List.range 21).drop 1)` at `l`
  have hdrop_split : (List.range (maxCodeLen + 1)).drop 1 =
      ((List.range l).drop 1) ++ l :: ((List.range (maxCodeLen + 1)).drop (l + 1)) := by
    have h1 := (List.take_append_drop l (List.range (maxCodeLen + 1))).symm
    have h2 : (List.range (maxCodeLen + 1)).drop l =
        l :: ((List.range (maxCodeLen + 1)).drop (l + 1)) := by
      have hget := List.drop_eq_getElem_cons (i := l) (l := List.range (maxCodeLen + 1))
        (by simp; omega)
      simpa using hget
    rw [h2, List.take_range, Nat.min_eq_left (by omega)] at h1
    have h3 := congrArg (List.drop 1) h1
    rw [List.drop_append_of_le_length (by simp; omega)] at h3
    exact h3
  -- Length of the prefix before length `l` equals `cumCount lens l`
  have hpref_len :
      (((List.range l).drop 1).flatMap fun k =>
        (List.range lens.length).filter fun j => lens.getD j 0 == k).length = cumCount lens l := by
    have h0 : ((List.range lens.length).filter fun j => lens.getD j 0 == 0) = [] := by
      rw [List.filter_eq_nil_iff]
      intro j hj
      have hjlt : j < lens.length := List.mem_range.mp hj
      have ⟨hge1, _⟩ := hb _ (List.getElem_mem hjlt)
      have hgdj : lens.getD j 0 = lens[j]'hjlt := by simp [List.getD_eq_getElem?_getD, hjlt]
      rw [hgdj]; simp; omega
    have hfull : ∀ m,
        ((List.range m).flatMap fun k =>
          (List.range lens.length).filter fun j => lens.getD j 0 == k).length = cumCount lens m := by
      intro m
      induction m with
      | zero => simp [cumCount]
      | succ m ihm =>
        rw [List.range_succ, List.flatMap_append, List.flatMap_singleton,
          List.length_append, ihm, filter_range_len_eq_lenCount, cumCount]
    have hrange_l : List.range l = 0 :: (List.range l).drop 1 := by
      have hlpos : 0 < l := by omega
      have hget := List.drop_eq_getElem_cons (i := 0) (l := List.range l) (by simp; exact hlpos)
      simpa using hget
    have hl_full := hfull l
    conv_lhs at hl_full => rw [hrange_l, List.flatMap_cons, h0, List.nil_append]
    exact hl_full
  -- Index `rankInLen lens sym` inside the length-`l` bucket is `sym`
  have hbucket :
      ((List.range lens.length).filter fun j => lens.getD j 0 == l)[rankInLen lens sym]? = some sym := by
    have hsplit_r : List.range lens.length =
        List.range sym ++ sym :: ((List.range lens.length).drop (sym + 1)) := by
      have h1 := (List.take_append_drop sym (List.range lens.length)).symm
      have h2 : (List.range lens.length).drop sym =
          sym :: ((List.range lens.length).drop (sym + 1)) := by
        have hget := List.drop_eq_getElem_cons (i := sym) (l := List.range lens.length)
          (by simp; exact hsym)
        simpa using hget
      rw [h2, List.take_range, Nat.min_eq_left (le_of_lt hsym)] at h1
      exact h1
    rw [hsplit_r, List.filter_append, List.filter_cons]
    simp only [l, beq_self_eq_true, ↓reduceIte]
    unfold rankInLen
    rw [List.getElem?_append_right le_rfl, Nat.sub_self, List.getElem?_cons_zero]
  unfold buildPerm
  rw [hdrop_split, List.flatMap_append, List.flatMap_cons,
    List.getElem?_append_right (by rw [hpref_len]; omega),
    hpref_len, Nat.add_sub_cancel_left]
  rw [List.getElem?_append_left (by
    rw [filter_range_len_eq_lenCount]
    exact rankInLen_lt_lenCount lens hsym)]
  exact hbucket

/-- Helper: `minCodeLen lens ≤ l` for every `l ∈ lens`. -/
theorem minCodeLen_le (lens : List Nat) {l : Nat} (hl : l ∈ lens) :
    minCodeLen lens ≤ l := by
  unfold minCodeLen
  have hgen : ∀ (xs : List Nat) (acc : Nat),
      (acc ≤ l ∨ l ∈ xs) → xs.foldl min acc ≤ l := by
    intro xs
    induction xs with
    | nil => intro acc h; rcases h with h1 | h2; exact h1; cases h2
    | cons x xs ih =>
      intro acc h
      simp only [List.foldl_cons]
      apply ih
      rcases h with h1 | h2
      · exact Or.inl (le_trans (Nat.min_le_left _ _) h1)
      · rcases List.mem_cons.mp h2 with rfl | hrest
        · exact Or.inl (Nat.min_le_right _ _)
        · exact Or.inr hrest
  exact hgen lens (maxCodeLen + 1) (Or.inr hl)

/-- **Canonical Huffman Exact Round-Trip Theorem**:
Under `KraftValid lens`, if `sym < lens.length` and the next `lens[sym]` bits of `data` at
`pos` equal `canonicalCode lens sym`, then `HuffTable.decodeSlow` consumes exactly `lens[sym]`
bits and returns `Except.ok (sym, pos + lens[sym])`, regardless of any bits that follow. -/
theorem decodeSlow_canonical_roundtrip (lens : List Nat) (hv : KraftValid lens)
    (data : List UInt8) (pos : Nat) {sym : Nat} (hsym : sym < lens.length)
    (hbits : readBits data pos (lens.getD sym 0) = canonicalCode lens sym) :
    (HuffTable.ofLens lens).decodeSlow data pos =
      Except.ok (sym, pos + lens.getD sym 0) := by
  set l := lens.getD sym 0
  have hmem : lens[sym]'hsym ∈ lens := List.getElem_mem hsym
  have hgd : l = lens[sym]'hsym := by simp [l, List.getD_eq_getElem?_getD, hsym]
  have hl_bounds : 1 ≤ l ∧ l ≤ maxCodeLen := hgd ▸ hv.bounds _ hmem
  have hmin_le : minCodeLen lens ≤ l := minCodeLen_le lens (hgd ▸ hmem)
  -- For every `zn < l`, `readBits data pos zn > huffLimit lens zn`
  have hgt_before : ∀ zn, zn < l → (readBits data pos zn : Int) > huffLimit lens zn := by
    intro zn hzn
    have hdiv : readBits data pos zn = canonicalCode lens sym / 2 ^ (l - zn) := by
      have hsplit : readBits data pos l / 2 ^ (l - zn) = readBits data pos zn := by
        simpa [Nat.add_sub_of_le (le_of_lt hzn)] using readBits_div_pow data pos zn (l - zn)
      rw [← hsplit, hbits]
    have hfc_ge : (firstCode lens zn + lenCount lens zn) * 2 ^ (l - zn) ≤ firstCode lens l := by
      have hinst := firstCode_mono_shift lens zn (l - zn - 1)
      rw [show l - zn - 1 + 1 = l - zn by omega, show zn + (l - zn - 1) + 1 = l by omega] at hinst
      exact hinst
    have hge : firstCode lens zn + lenCount lens zn ≤ readBits data pos zn := by
      rw [hdiv]
      refine (Nat.le_div_iff_mul_le (Nat.two_pow_pos _)).mpr ?_
      exact le_trans hfc_ge (Nat.le_add_right _ _)
    unfold huffLimit
    omega
  -- Prove the loop steps cleanly from any `zn ≤ l` with enough fuel
  have hloop : ∀ fuel zn, zn ≤ l → l - zn < fuel →
      (HuffTable.ofLens lens).decodeSlowLoop data pos fuel zn = Except.ok (sym, pos + l) := by
    intro fuel
    induction fuel with
    | zero => intro _ _ h; omega
    | succ fuel ih =>
      intro zn hzn hfuel
      unfold HuffTable.decodeSlowLoop
      have hzn20 : ¬(zn > maxCodeLen) := by omega
      simp only [hzn20, ↓reduceIte]
      by_cases heq : zn = l
      · subst heq
        have hle_lim : (readBits data pos l : Int) ≤ huffLimit lens l := by
          rw [hbits]
          change ((firstCode lens l + rankInLen lens sym : Nat) : Int) ≤ huffLimit lens l
          unfold huffLimit
          have hrank : rankInLen lens sym < lenCount lens l := rankInLen_lt_lenCount lens hsym
          omega
        simp only [HuffTable.ofLens, hle_lim, ↓reduceIte]
        have hsymAt : (HuffTable.ofLens lens).symbolAt l (readBits data pos l) = some sym := by
          unfold HuffTable.symbolAt HuffTable.ofLens
          rw [hbits]
          dsimp only
          have hidx_eq : ((canonicalCode lens sym : Int) - huffBase lens l) =
              ((cumCount lens l + rankInLen lens sym : Nat) : Int) := by
            change ((firstCode lens l + rankInLen lens sym : Nat) : Int) - huffBase lens l =
              ((cumCount lens l + rankInLen lens sym : Nat) : Int)
            unfold huffBase; omega
          have hlt_alpha : cumCount lens l + rankInLen lens sym < lens.length := by
            have hlt_perm : cumCount lens l + rankInLen lens sym < (buildPerm lens).length := by
              have hget := buildPerm_getElem_eq lens hv.bounds hsym
              exact List.getElem?_eq_some_iff.mp hget |>.1
            rwa [(buildPerm_perm lens hv.bounds).length_eq, List.length_range] at hlt_perm
          have hcond : (0 : Int) ≤ (canonicalCode lens sym : Int) - huffBase lens l ∧
              (canonicalCode lens sym : Int) - huffBase lens l < (lens.length : Int) := by
            rw [hidx_eq]; omega
          rw [ite_eq_left_iff.mpr (fun hn => absurd hcond hn)]
          have htonat : ((canonicalCode lens sym : Int) - huffBase lens l).toNat =
              cumCount lens l + rankInLen lens sym := by
            rw [hidx_eq]
            exact Int.toNat_natCast _
          rw [htonat]
          exact buildPerm_getElem_eq lens hv.bounds hsym
        change (match (HuffTable.ofLens lens).symbolAt l (readBits data pos l) with
          | some s => Except.ok (s, pos + l)
          | none => Except.error ErrorKind.badHuffmanCode) = Except.ok (sym, pos + l)
        rw [hsymAt]
      · have hlt : zn < l := lt_of_le_of_ne hzn heq
        have hnotle : ¬((readBits data pos zn : Int) ≤ huffLimit lens zn) := by
          have := hgt_before zn hlt; omega
        simp only [HuffTable.ofLens, hnotle, ↓reduceIte]
        exact ih (zn + 1) (by omega) (by omega)
  unfold HuffTable.decodeSlow
  exact hloop (maxCodeLen + 1) (minCodeLen lens) hmin_le (by simp [maxCodeLen] at hl_bounds ⊢; omega)

/-! ## 4. Fast 10-bit Root LUT (`K=1`, `K=2`, `K=3`) + `SubLut` Equivalence (`src/huff.rs`) -/

/-- Semantic mirror of `src/huff.rs:19–42`'s 32-bit root LUT entry. -/
inductive RootEntry where
  | fast (syms : List Nat) (bits : Nat)
  | eobFast (bits : Nat)
  | sym256 (bits : Nat)
  | subPtr (dW : Nat) (subEntries : List (Option (Nat × Nat)))
  | bad
  | slow
  deriving DecidableEq, Repr, BEq

/-- Build a single-symbol (`K=1`) root LUT entry for 10-bit prefix `w < 1024`, directly
matching `src/huff.rs:239–320` (`EOB_FAST`, `SYM256`, `K=1`, `BAD`, `SUB_PTR`, or `slow`).
For any 10-bit prefix `w`, we evaluate `decodeSlow` on the canonical padded prefix:
if a code terminates in `zn ≤ 10` bits, it is cached directly in the root entry; otherwise
it falls back to `subPtr` / `slow` (which decodes the exact 20-bit prefix). -/
def decodePrefixOnly (t : HuffTable) (prefixBits width : Nat) :
    Nat → Nat → Option (Except ErrorKind (Nat × Nat))
  | 0, _ => some (Except.error ErrorKind.badHuffmanCode)
  | fuel + 1, zn =>
    if zn > width then
      none
    else
      let zvec := prefixBits / 2 ^ (width - zn)
      if (zvec : Int) ≤ huffLimit t.lens zn then
        match t.symbolAt zn zvec with
        | some s => some (Except.ok (s, zn))
        | none => some (Except.error ErrorKind.badHuffmanCode)
      else
        decodePrefixOnly t prefixBits width fuel (zn + 1)

/-- Build the `K=1` root LUT entry for a 10-bit prefix `w < 1024`, optionally attaching a
`SubLut` covering `dW ≤ 10` overhang bits (`src/huff.rs:521–683`). -/
def buildRootEntry1 (t : HuffTable) (w : Nat) (dW : Nat := 0) : RootEntry :=
  match decodePrefixOnly t w lutBits (maxCodeLen + 1) t.minLen with
  | some (Except.ok (s, zn)) =>
    if s = t.eob then RootEntry.eobFast zn
    else if s = 256 then RootEntry.sym256 zn
    else if s < 256 then RootEntry.fast [s] zn
    else RootEntry.slow
  | some (Except.error _) => RootEntry.bad
  | none =>
    if dW > 0 ∧ dW ≤ maxCodeLen - lutBits then
      let sub := (List.range (2 ^ dW)).map fun low =>
        match decodePrefixOnly t (w * 2 ^ dW + low) (lutBits + dW) (maxCodeLen + 1) t.minLen with
        | some (Except.ok (s, zn)) => some (s, zn)
        | _ => none
      RootEntry.subPtr dW sub
    else
      RootEntry.slow

/-- Decode one symbol using the `K=1` Root LUT + `SubLut` + `decodeSlow` fallback
(`src/huff.rs:707–717, 903–928`). -/
def HuffTable.decodeRootLut1 (t : HuffTable) (dWOf : Nat → Nat)
    (data : List UInt8) (pos : Nat) : Except ErrorKind (Nat × Nat) :=
  let w := readBits data pos lutBits
  match buildRootEntry1 t w (dWOf w) with
  | RootEntry.fast [s] zn => Except.ok (s, pos + zn)
  | RootEntry.eobFast zn => Except.ok (t.eob, pos + zn)
  | RootEntry.sym256 zn => Except.ok (256, pos + zn)
  | RootEntry.bad => Except.error ErrorKind.badHuffmanCode
  | RootEntry.subPtr dW sub =>
    let low := readBits data (pos + lutBits) dW
    match sub[low]? with
    | some (some (s, zn)) => Except.ok (s, pos + zn)
    | _ => t.decodeSlow data pos
  | _ => t.decodeSlow data pos

/-- Clean direct soundness of `decodePrefixOnly` (no `none` continuation needed for `decodeRootLut1`!). -/
private theorem decodePrefixOnly_eq_decodeSlow (t : HuffTable) (data : List UInt8) (pos width : Nat)
    (hw : width ≤ maxCodeLen) (fuel zn : Nat) :
    ∀ res, decodePrefixOnly t (readBits data pos width) width fuel zn = some res →
      match res with
      | Except.ok (s, len) => t.decodeSlowLoop data pos fuel zn = Except.ok (s, pos + len)
      | Except.error e => t.decodeSlowLoop data pos fuel zn = Except.error e := by
  induction fuel generalizing zn with
  | zero =>
    intro res h
    simp only [decodePrefixOnly, Option.some.injEq] at h
    subst h
    rfl
  | succ fuel ih =>
    intro res h
    unfold decodePrefixOnly at h
    split at h
    · cases h
    · next hnotgt =>
      dsimp only at h
      have hzn_le : zn ≤ width := Nat.le_of_not_lt hnotgt
      have hzn20 : ¬(zn > maxCodeLen) := by omega
      have hdiv : readBits data pos width / 2 ^ (width - zn) = readBits data pos zn := by
        simpa [Nat.add_sub_of_le hzn_le] using readBits_div_pow data pos zn (width - zn)
      rw [hdiv] at h
      unfold HuffTable.decodeSlowLoop
      simp only [hzn20, ↓reduceIte]
      split at h
      · next hlim =>
        simp only [hlim, ↓reduceIte]
        cases hs : t.symbolAt zn (readBits data pos zn) with
        | none =>
          rw [hs] at h
          injection h with hres
          subst hres
          simp
        | some s =>
          rw [hs] at h
          injection h with hres
          subst hres
          simp
      · next hnotlim =>
        simp only [hnotlim, ↓reduceIte]
        exact ih (zn + 1) res h

/-- **Root LUT + `SubLut` Exact Equivalence Theorem (`src/huff.rs:521–928`)**:
For EVERY `HuffTable` (valid, incomplete, or oversubscribed), EVERY `SubLut` overhang
assignment `dWOf`, and EVERY bitstream `(data, pos)`, single-symbol Root LUT + `SubLut`
decoding returns the EXACT same symbol/error and final bit position as `decodeSlow`. -/
theorem decodeRootLut1_eq_decodeSlow (t : HuffTable) (dWOf : Nat → Nat)
    (data : List UInt8) (pos : Nat) :
    t.decodeRootLut1 dWOf data pos = t.decodeSlow data pos := by
  unfold HuffTable.decodeRootLut1 buildRootEntry1
  dsimp only
  cases hdp : decodePrefixOnly t (readBits data pos lutBits) lutBits (maxCodeLen + 1) t.minLen with
  | none =>
    dsimp only
    by_cases hdW : dWOf (readBits data pos lutBits) > 0 ∧
        dWOf (readBits data pos lutBits) ≤ maxCodeLen - lutBits
    · rw [ite_eq_left_iff.mpr (fun hn => absurd hdW hn)]
      dsimp only
      have hlt : readBits data (pos + lutBits) (dWOf (readBits data pos lutBits)) <
          2 ^ dWOf (readBits data pos lutBits) := readBits_lt data _ _
      simp only [List.getElem?_map, List.getElem?_range hlt, Option.map_some]
      have hcomb : readBits data pos lutBits * 2 ^ dWOf (readBits data pos lutBits) +
          readBits data (pos + lutBits) (dWOf (readBits data pos lutBits)) =
          readBits data pos (lutBits + dWOf (readBits data pos lutBits)) :=
        (readBits_add data pos lutBits _).symm
      rw [hcomb]
      cases hsub : decodePrefixOnly t
          (readBits data pos (lutBits + dWOf (readBits data pos lutBits)))
          (lutBits + dWOf (readBits data pos lutBits)) (maxCodeLen + 1) t.minLen with
      | none => rfl
      | some res =>
        cases res with
        | error _ => rfl
        | ok sp =>
          rcases sp with ⟨s, zn⟩
          exact (decodePrefixOnly_eq_decodeSlow t data pos
            (lutBits + dWOf (readBits data pos lutBits)) (by omega)
            (maxCodeLen + 1) t.minLen (Except.ok (s, zn)) hsub).symm
    · rw [ite_eq_right_iff.mpr (fun hp => absurd hp hdW)]
  | some res =>
    have hsound := decodePrefixOnly_eq_decodeSlow t data pos lutBits
      (by simp [lutBits, maxCodeLen]) (maxCodeLen + 1) t.minLen res hdp
    cases res with
    | error e =>
      dsimp only
      have he : e = ErrorKind.badHuffmanCode := by
        have honly : ∀ f z err, decodePrefixOnly t (readBits data pos lutBits) lutBits f z =
            some (Except.error err) → err = ErrorKind.badHuffmanCode := by
          intro f
          induction f with
          | zero => intro _ _ h; simp [decodePrefixOnly] at h; exact h.symm
          | succ f ihf =>
            intro z err h
            unfold decodePrefixOnly at h
            split at h
            · cases h
            · dsimp only at h
              split at h
              · cases hs : t.symbolAt z (readBits data pos lutBits / 2 ^ (lutBits - z)) with
                | none => rw [hs] at h; simp at h; exact h.symm
                | some _ => rw [hs] at h; cases h
              · exact ihf (z + 1) err h
        exact honly _ _ e hdp
      subst he
      exact hsound.symm
    | ok sp =>
      rcases sp with ⟨s, zn⟩
      dsimp only
      by_cases heob : s = t.eob
      · simp only [heob, ↓reduceIte]
        rw [heob] at hsound
        exact hsound.symm
      · simp only [heob, ↓reduceIte]
        by_cases h256 : s = 256
        · simp only [h256, ↓reduceIte]
          rw [h256] at hsound
          exact hsound.symm
        · simp only [h256, ↓reduceIte]
          by_cases hlt256 : s < 256
          · simp only [hlt256, ↓reduceIte]
            exact hsound.symm
          · simp only [hlt256, ↓reduceIte]

/-- Multi-symbol (`K=1`, `K=2`, `K=3`) decoding spec: iteratively decode `k` symbols via
`decodeSlow`, stopping early on error. -/
def HuffTable.decodeSlowMany (t : HuffTable) (data : List UInt8) :
    Nat → Nat → Except ErrorKind (List Nat × Nat)
  | 0, pos => Except.ok ([], pos)
  | k + 1, pos =>
    match t.decodeSlow data pos with
    | Except.error e => Except.error e
    | Except.ok (s, pos') =>
      match t.decodeSlowMany data k pos' with
      | Except.error e => Except.error e
      | Except.ok (rest, pos'') => Except.ok (s :: rest, pos'')

/-- Build a multi-symbol root LUT entry (`K ≤ 3`, total bits `≤ 10`, all symbols `< 256`
and `≠ eob`), matching `src/huff.rs:322–369, 436–514`. -/
def packMultiEntry (t : HuffTable) (w : Nat) : Nat → Nat → Nat → List Nat × Nat
  | 0, _, _ => ([], 0)
  | k + 1, shift, remBits =>
    let subPrefix := (w * 2 ^ shift) % 2 ^ lutBits
    match decodePrefixOnly t subPrefix lutBits (maxCodeLen + 1) t.minLen with
    | some (Except.ok (s, len)) =>
      if s < 256 ∧ s ≠ t.eob ∧ len ≤ remBits then
        let (rest, restBits) := packMultiEntry t w k (shift + len) (remBits - len)
        (s :: rest, len + restBits)
      else
        ([], 0)
    | _ => ([], 0)

/-- **Multi-Symbol Root LUT (`K=1/2/3`) Exact Equivalence Theorem (`src/huff.rs:436–514, 800–810`)**:
For EVERY `HuffTable`, EVERY `k` (in particular `k = 2` pairs and `k = 3` triples), and
EVERY bitstream `(data, pos)`, the packed multi-symbol entry `(syms, totalBits)` computed
from the single 10-bit peek `w = readBits data pos 10` satisfies:
1. `totalBits ≤ 10`,
2. Every symbol `s ∈ syms` satisfies `s < 256 ∧ s ≠ t.eob` (never crosses `EOB` or `SYM256`),
3. Running `decodeSlow` `syms.length` times sequentially from `pos` returns the EXACT same
   symbol list `syms` and final bit position `pos + totalBits`. -/
theorem packMultiEntry_eq_decodeSlowMany (t : HuffTable) (data : List UInt8) (pos : Nat) :
    ∀ (k shift : Nat), shift ≤ lutBits →
      let w := readBits data pos lutBits
      let (syms, bits) := packMultiEntry t w k shift (lutBits - shift)
      bits ≤ lutBits - shift ∧
      (∀ s ∈ syms, s < 256 ∧ s ≠ t.eob) ∧
      t.decodeSlowMany data syms.length (pos + shift) = Except.ok (syms, pos + shift + bits) := by
  intro k
  induction k with
  | zero =>
    intro shift _
    simp [packMultiEntry, HuffTable.decodeSlowMany]
  | succ k ih =>
    intro shift hshift
    unfold packMultiEntry
    dsimp only
    have hprefix_agree : ∀ len ≤ lutBits - shift,
        ((readBits data pos lutBits * 2 ^ shift) % 2 ^ lutBits) / 2 ^ (lutBits - len) =
        readBits data (pos + shift) len := by
      intro len hlen
      have h1 : readBits data pos lutBits =
          readBits data pos shift * 2 ^ (lutBits - shift) +
          readBits data (pos + shift) (lutBits - shift) := by
        simpa [Nat.add_sub_of_le hshift] using readBits_add data pos shift (lutBits - shift)
      have h2 : (readBits data pos lutBits * 2 ^ shift) % 2 ^ lutBits =
          readBits data (pos + shift) (lutBits - shift) * 2 ^ shift := by
        rw [h1, Nat.add_mul, Nat.mul_assoc, ← Nat.pow_add, Nat.sub_add_cancel hshift]
        rw [Nat.mul_add_mod_of_lt]
        have hlt := readBits_lt data (pos + shift) (lutBits - shift)
        calc readBits data (pos + shift) (lutBits - shift) * 2 ^ shift
            < 2 ^ (lutBits - shift) * 2 ^ shift := Nat.mul_lt_mul_of_pos_right hlt (Nat.two_pow_pos _)
          _ = 2 ^ lutBits := by rw [← Nat.pow_add, Nat.sub_add_cancel hshift]
      rw [h2]
      have h3 : readBits data (pos + shift) (lutBits - shift) =
          readBits data (pos + shift) len * 2 ^ (lutBits - shift - len) +
          readBits data (pos + shift + len) (lutBits - shift - len) := by
        simpa [Nat.add_sub_of_le hlen] using readBits_add data (pos + shift) len (lutBits - shift - len)
      rw [h3, Nat.add_mul, Nat.mul_assoc, ← Nat.pow_add]
      have hexp : lutBits - shift - len + shift = lutBits - len := by omega
      rw [hexp, Nat.mul_comm (readBits data (pos + shift) len),
        Nat.mul_add_div (Nat.two_pow_pos _)]
      have hrem_lt : readBits data (pos + shift + len) (lutBits - shift - len) * 2 ^ shift <
          2 ^ (lutBits - len) := by
        have hlt := readBits_lt data (pos + shift + len) (lutBits - shift - len)
        calc readBits data (pos + shift + len) (lutBits - shift - len) * 2 ^ shift
            < 2 ^ (lutBits - shift - len) * 2 ^ shift := Nat.mul_lt_mul_of_pos_right hlt (Nat.two_pow_pos _)
          _ = 2 ^ (lutBits - len) := by rw [← Nat.pow_add, hexp]
      rw [Nat.div_eq_of_lt hrem_lt, Nat.add_zero]
    have hstep_sound : ∀ f z s len,
        decodePrefixOnly t ((readBits data pos lutBits * 2 ^ shift) % 2 ^ lutBits) lutBits f z =
          some (Except.ok (s, len)) →
        len ≤ lutBits - shift →
        t.decodeSlowLoop data (pos + shift) f z = Except.ok (s, pos + shift + len) := by
      intro f
      induction f with
      | zero => intro _ _ _ h; simp [decodePrefixOnly] at h
      | succ f ihf =>
        intro z s len h hlen_le
        unfold decodePrefixOnly at h
        split at h
        · cases h
        · next hnotgt =>
          dsimp only at h
          have hz_le_len : ∀ f0 z0 s0 l0,
              decodePrefixOnly t ((readBits data pos lutBits * 2 ^ shift) % 2 ^ lutBits) lutBits f0 z0 =
                some (Except.ok (s0, l0)) → z0 ≤ l0 := by
            intro f0
            induction f0 with
            | zero => intro _ _ _ h0; simp [decodePrefixOnly] at h0
            | succ f0 ih0 =>
              intro z0 s0 l0 h0
              unfold decodePrefixOnly at h0
              split at h0
              · cases h0
              · dsimp only at h0
                split at h0
                · cases hs : t.symbolAt z0 _ with
                  | none => rw [hs] at h0; cases h0
                  | some s' => rw [hs] at h0; simp at h0; omega
                · have := ih0 (z0 + 1) s0 l0 h0; omega
          have hz_le : z ≤ lutBits - shift := by
            by_cases hlim : (((readBits data pos lutBits * 2 ^ shift) % 2 ^ lutBits / 2 ^ (lutBits - z) : Nat) : Int) ≤
                huffLimit t.lens z
            · simp only [hlim, ↓reduceIte] at h
              cases hs : t.symbolAt z _ with
              | none => rw [hs] at h; cases h
              | some s' => rw [hs] at h; simp at h; omega
            · simp only [hlim, ↓reduceIte] at h
              have := hz_le_len f (z + 1) s len h; omega
          have hdiv := hprefix_agree z hz_le
          rw [hdiv] at h
          have hz20 : ¬(z > maxCodeLen) := by simp [lutBits, maxCodeLen] at hnotgt ⊢; omega
          unfold HuffTable.decodeSlowLoop
          simp only [hz20, ↓reduceIte]
          split at h
          · next hlim =>
            simp only [hlim, ↓reduceIte]
            cases hs : t.symbolAt z (readBits data (pos + shift) z) with
            | none => rw [hs] at h; cases h
            | some s' =>
              rw [hs] at h
              simp only [Option.some.injEq, Except.ok.injEq, Prod.mk.injEq] at h
              rcases h with ⟨rfl, rfl⟩
              rfl
          · next hnotlim =>
            simp only [hnotlim, ↓reduceIte]
            exact ihf (z + 1) s len h hlen_le
    cases hdp : decodePrefixOnly t ((readBits data pos lutBits * 2 ^ shift) % 2 ^ lutBits)
        lutBits (maxCodeLen + 1) t.minLen with
    | none => simp [HuffTable.decodeSlowMany]
    | some res =>
      cases res with
      | error _ => simp [HuffTable.decodeSlowMany]
      | ok sl =>
        rcases sl with ⟨s, len⟩
        dsimp only
        by_cases hcond : s < 256 ∧ s ≠ t.eob ∧ len ≤ lutBits - shift
        · rcases hcond with ⟨hs256, hne_eob, hlen_le⟩
          have hcond_true : (s < 256 ∧ s ≠ t.eob ∧ len ≤ lutBits - shift) := ⟨hs256, hne_eob, hlen_le⟩
          rw [ite_eq_left_iff.mpr (fun hn => absurd hcond_true hn)]
          dsimp only
          have hshift' : shift + len ≤ lutBits := by omega
          have ⟨hbits', hsyms', hmany'⟩ := ih (shift + len) hshift'
          have hsub_eq : lutBits - shift - len = lutBits - (shift + len) := by omega
          rw [hsub_eq]
          have hfirst : t.decodeSlow data (pos + shift) = Except.ok (s, pos + shift + len) :=
            hstep_sound (maxCodeLen + 1) t.minLen s len hdp hlen_le
          refine ⟨by omega, ?_, ?_⟩
          · intro x hx
            rcases List.mem_cons.mp hx with rfl | hrest
            · exact ⟨hs256, hne_eob⟩
            · exact hsyms' x hrest
          · simp only [List.length_cons, HuffTable.decodeSlowMany, hfirst]
            rw [show pos + shift + len = pos + (shift + len) by omega, hmany']
            exact congrArg Except.ok (Prod.ext rfl (by omega))
        · rw [ite_eq_right_iff.mpr (fun hp => absurd hp hcond)]
          dsimp only
          refine ⟨Nat.zero_le _, by simp, by simp [HuffTable.decodeSlowMany]⟩

/-! ## 5. Coalesced 50-Symbol Group Decoding & Compact `SymBuf` (`src/block.rs:31–106, 207–249`) -/

/-- Decode up to `count` symbols from table `t`, stopping early on `t.eob` (`Bool = true`). -/
def decodeTableCount (t : HuffTable) (data : List UInt8) :
    Nat → Nat → List Nat → Except ErrorKind (Bool × List Nat × Nat)
  | 0, pos, accRev => Except.ok (false, accRev.reverse, pos)
  | n + 1, pos, accRev =>
    match t.decodeSlow data pos with
    | Except.error e => Except.error e
    | Except.ok (s, pos') =>
      if s = t.eob then
        Except.ok (true, (s :: accRev).reverse, pos')
      else
        decodeTableCount t data n pos' (s :: accRev)

/-- Reference per-group 50-symbol block symbol decoder (`src/block.rs:219–248` uncoalesced). -/
def decodeGroupsRef (tables : List HuffTable) (data : List UInt8) :
    List Nat → Nat → List Nat → Except ErrorKind (List Nat × Nat)
  | [], _, _ => Except.error ErrorKind.selectorOverrun
  | g :: rest, pos, acc =>
    match tables[g]? with
    | none => Except.error ErrorKind.badSelector
    | some t =>
      match decodeTableCount t data groupSize pos [] with
      | Except.error e => Except.error e
      | Except.ok (true, syms, pos') =>
        if pos' > 8 * data.length then
          Except.error ErrorKind.truncated
        else
          Except.ok (acc ++ syms, pos')
      | Except.ok (false, syms, pos') =>
        if pos' > 8 * data.length then
          Except.error ErrorKind.truncated
        else
          decodeGroupsRef tables data rest pos' (acc ++ syms)

/-- Bit consumption bound for one symbol decoded by `decodeSlow`: at most 20 bits. -/
theorem decodeSlow_bit_bound (t : HuffTable) (data : List UInt8) (pos : Nat)
    {s pos' : Nat} (h : t.decodeSlow data pos = Except.ok (s, pos')) :
    pos' ≤ pos + maxCodeLen := by
  have hloop : ∀ f z, t.decodeSlowLoop data pos f z = Except.ok (s, pos') →
      pos' ≤ pos + maxCodeLen := by
    intro f
    induction f with
    | zero => intro _ hl; cases hl
    | succ f ihf =>
      intro z hl
      unfold HuffTable.decodeSlowLoop at hl
      split at hl
      · cases hl
      · next hnotgt =>
        dsimp only at hl
        split at hl
        · cases hs : t.symbolAt z (readBits data pos z) with
          | none => rw [hs] at hl; cases hl
          | some s' =>
            rw [hs] at hl
            simp only [Except.ok.injEq, Prod.mk.injEq] at hl
            omega
        · exact ihf (z + 1) hl
  exact hloop (maxCodeLen + 1) t.minLen h

/-- **Safe-Overrun Margin Theorem (`src/block.rs:223–236`)**:
Decoding `count` symbols consumes at most `20 * count` bits. In particular, `m` coalesced
50-symbol groups consume at most `1000 * m = 8 * (125 * m)` bits, so when
`pos + 8 * (125 * m) ≤ 8 * data.length`, input overrun across all `m` groups is impossible. -/
theorem decodeTableCount_bit_bound (t : HuffTable) (data : List UInt8) (count : Nat) :
    ∀ pos accRev hit syms pos',
      decodeTableCount t data count pos accRev = Except.ok (hit, syms, pos') →
      pos' ≤ pos + maxCodeLen * count := by
  induction count with
  | zero =>
    intro pos _ _ _ pos' h
    simp only [decodeTableCount, Except.ok.injEq, Prod.mk.injEq] at h
    omega
  | succ count ih =>
    intro pos accRev hit syms pos' h
    unfold decodeTableCount at h
    cases hd : t.decodeSlow data pos with
    | error e => rw [hd] at h; cases h
    | ok sp =>
      rcases sp with ⟨s, p1⟩
      rw [hd] at h
      have h1 := decodeSlow_bit_bound t data pos hd
      by_cases heob : s = t.eob
      · simp only [heob, ↓reduceIte, Except.ok.injEq, Prod.mk.injEq] at h
        rcases h with ⟨_, _, rfl⟩
        simp only [maxCodeLen] at h1 ⊢; omega
      · simp only [heob, ↓reduceIte] at h
        have h2 := ih p1 (s :: accRev) hit syms pos' h
        simp only [maxCodeLen] at h1 h2 ⊢; omega

/-- Corollary for `m` coalesced 50-symbol groups (`125` bytes per group, `src/block.rs:226`). -/
theorem group_max_bits_eq_125_bytes (m : Nat) :
    maxCodeLen * (m * groupSize) = 8 * (125 * m) := by
  simp only [maxCodeLen, groupSize]; omega

/-- Accumulator-shifting lemma for `decodeTableCount`. -/
theorem decodeTableCount_acc (t : HuffTable) (data : List UInt8) (n : Nat) :
    ∀ pos accRev,
      decodeTableCount t data n pos accRev =
        (decodeTableCount t data n pos []).map fun (hit, syms, pos') =>
          (hit, accRev.reverse ++ syms, pos') := by
  induction n with
  | zero =>
    intro pos accRev
    simp [decodeTableCount, Except.map]
  | succ n ih =>
    intro pos accRev
    unfold decodeTableCount
    cases hd : t.decodeSlow data pos with
    | error e => simp [Except.map]
    | ok sp =>
      rcases sp with ⟨s, p1⟩
      by_cases heob : s = t.eob
      · simp [heob, Except.map]
      · simp only [heob, ↓reduceIte]
        rw [ih p1 (s :: accRev), ih p1 [s]]
        cases decodeTableCount t data n p1 [] with
        | error e => simp [Except.map]
        | ok res =>
          rcases res with ⟨hit, syms, pos'⟩
          simp [Except.map, List.append_assoc]

/-- Splitting lemma: decoding `a + b` symbols from table `t` equals decoding `a` symbols
and, if EOB was not hit, decoding `b` more symbols from the resulting position. -/
theorem decodeTableCount_add (t : HuffTable) (data : List UInt8) (a b : Nat) :
    ∀ pos,
      decodeTableCount t data (a + b) pos [] =
        match decodeTableCount t data a pos [] with
        | Except.error e => Except.error e
        | Except.ok (true, syms1, pos1) => Except.ok (true, syms1, pos1)
        | Except.ok (false, syms1, pos1) =>
          match decodeTableCount t data b pos1 [] with
          | Except.error e => Except.error e
          | Except.ok (hit2, syms2, pos2) => Except.ok (hit2, syms1 ++ syms2, pos2) := by
  induction a with
  | zero =>
    intro pos
    simp only [Nat.zero_add, decodeTableCount, List.reverse_nil]
    cases decodeTableCount t data b pos [] with
    | error e => rfl
    | ok res => rcases res with ⟨hit, syms, pos'⟩; simp
  | succ a ih =>
    intro pos
    rw [Nat.succ_add]
    have hstep1 : decodeTableCount t data (a + b + 1) pos [] =
        match t.decodeSlow data pos with
        | Except.error e => Except.error e
        | Except.ok (s, pos') =>
          if s = t.eob then Except.ok (true, [s], pos')
          else decodeTableCount t data (a + b) pos' [s] := rfl
    have hstep2 : decodeTableCount t data (a + 1) pos [] =
        match t.decodeSlow data pos with
        | Except.error e => Except.error e
        | Except.ok (s, pos') =>
          if s = t.eob then Except.ok (true, [s], pos')
          else decodeTableCount t data a pos' [s] := rfl
    rw [hstep1, hstep2]
    cases hd : t.decodeSlow data pos with
    | error e => rfl
    | ok sp =>
      rcases sp with ⟨s, p1⟩
      dsimp only
      by_cases heob : s = t.eob
      · simp [heob]
      · simp only [heob, ↓reduceIte]
        rw [decodeTableCount_acc t data (a + b) p1 [s], decodeTableCount_acc t data a p1 [s], ih p1]
        cases decodeTableCount t data a p1 [] with
        | error e => simp [Except.map]
        | ok res1 =>
          rcases res1 with ⟨hit1, syms1, pos1⟩
          cases hit1 with
          | true => simp [Except.map]
          | false =>
            simp only [Except.map, List.reverse_cons, List.reverse_nil, List.nil_append,
              List.singleton_append]
            cases decodeTableCount t data b pos1 [] with
            | error e => rfl
            | ok res2 =>
              rcases res2 with ⟨hit2, syms2, pos2⟩
              rfl

/-- **Coalesced Safe-Run Equivalence Theorem (`src/block.rs:219–248`)**:
When `m` consecutive selectors all select table `g` (`tables[g]? = some t`) and the safe
overrun guard `pos + 8 * (125 * m) ≤ 8 * data.length` holds, running one coalesced decode
of `m * 50` symbols equals running `decodeGroupsRef` across all `m` separate 50-symbol groups. -/
theorem decodeCoalescedRun_eq_decodeGroupsRef (tables : List HuffTable) (data : List UInt8)
    (g : Nat) (t : HuffTable) (hg : tables[g]? = some t) (rest : List Nat) :
    ∀ m pos acc,
      pos + 8 * (125 * m) ≤ 8 * data.length →
      decodeGroupsRef tables data (List.replicate m g ++ rest) pos acc =
        match decodeTableCount t data (m * groupSize) pos [] with
        | Except.error e => Except.error e
        | Except.ok (true, syms, pos') => Except.ok (acc ++ syms, pos')
        | Except.ok (false, syms, pos') => decodeGroupsRef tables data rest pos' (acc ++ syms) := by
  intro m
  induction m with
  | zero =>
    intro pos acc _
    simp [decodeTableCount]
  | succ m ih =>
    intro pos acc hsafe
    rw [List.replicate_succ, List.cons_append]
    conv_lhs => unfold decodeGroupsRef
    rw [hg]
    dsimp only
    have hmul : (m + 1) * groupSize = groupSize + m * groupSize := by
      simp [Nat.add_mul, Nat.add_comm]
    rw [hmul, decodeTableCount_add]
    cases hd1 : decodeTableCount t data groupSize pos [] with
    | error e => rfl
    | ok res1 =>
      rcases res1 with ⟨hit1, syms1, pos1⟩
      have hb1 := decodeTableCount_bit_bound t data groupSize pos [] hit1 syms1 pos1 hd1
      have hpos1_le : pos1 ≤ pos + 8 * 125 := by
        simp only [maxCodeLen, groupSize] at hb1; omega
      have hnot_trunc : ¬(pos1 > 8 * data.length) := by omega
      cases hit1 with
      | true =>
        simp only [hnot_trunc, ↓reduceIte]
      | false =>
        simp only [hnot_trunc, ↓reduceIte]
        have hsafe' : pos1 + 8 * (125 * m) ≤ 8 * data.length := by omega
        rw [ih pos1 (acc ++ syms1) hsafe']
        cases decodeTableCount t data (m * groupSize) pos1 [] with
        | error e => rfl
        | ok res2 =>
          rcases res2 with ⟨hit2, syms2, pos2⟩
          cases hit2 <;> simp [List.append_assoc]

/-- Compact `u8` + sparse `pos256` symbol buffer (`src/block.rs:32–106`). -/
structure SymBuf where
  bytes : List UInt8 := []
  pos256 : List Nat := []
  deriving DecidableEq, Repr, BEq

/-- Reconstruct the full `List Nat` symbol stream (including trailing `eob`) from a `SymBuf`. -/
def SymBuf.toSyms (sb : SymBuf) (eob : Nat) : List Nat :=
  (List.range sb.bytes.length).map (fun i =>
    if i ∈ sb.pos256 then 256 else (sb.bytes.getD i 0).toNat) ++ [eob]

/-- Append one non-EOB symbol (`s ≤ 256`) to a `SymBuf` (`src/block.rs:75–80, 93–101`). -/
def SymBuf.pushNonEob (sb : SymBuf) (s : Nat) : SymBuf :=
  if s = 256 then
    { bytes := sb.bytes ++ [255]
      pos256 := sb.pos256 ++ [sb.bytes.length] }
  else
    { bytes := sb.bytes ++ [UInt8.ofNat s]
      pos256 := sb.pos256 }

/-- **Compact `SymBuf` Exact Representation Theorem (`src/block.rs:32–106`)**:
Maintaining `∀ p ∈ sb.pos256, p < sb.bytes.length`, pushing any non-EOB symbol `s ≤ 256`
into `SymBuf` preserves the invariant and produces the exact same reconstructed symbol
stream as appending `s` before `eob` in `Vec<u16>`. -/
theorem symBuf_pushNonEob_toSyms (sb : SymBuf) (eob s : Nat) (hs : s ≤ 256)
    (hinv : ∀ p ∈ sb.pos256, p < sb.bytes.length) :
    (∀ p ∈ (sb.pushNonEob s).pos256, p < (sb.pushNonEob s).bytes.length) ∧
    (sb.pushNonEob s).toSyms eob =
      ((List.range sb.bytes.length).map (fun i =>
        if i ∈ sb.pos256 then 256 else (sb.bytes.getD i 0).toNat)) ++ [s, eob] := by
  unfold SymBuf.pushNonEob SymBuf.toSyms
  by_cases h256 : s = 256
  · subst h256
    simp only [↓reduceIte, List.length_append, List.length_singleton]
    refine ⟨?_, ?_⟩
    · intro p hp
      rw [List.mem_append, List.mem_singleton] at hp
      rcases hp with h1 | rfl
      · have := hinv p h1; omega
      · omega
    · rw [List.range_succ, List.map_append, List.map_singleton, List.append_assoc]
      congr 1
      · apply List.map_congr_left
        intro i hi
        have hilt : i < sb.bytes.length := List.mem_range.mp hi
        have hne : i ≠ sb.bytes.length := Nat.ne_of_lt hilt
        have hmem_iff : (i ∈ sb.pos256 ++ [sb.bytes.length]) ↔ i ∈ sb.pos256 := by
          simp [hne]
        have hget : (sb.bytes ++ [255]).getD i 0 = sb.bytes.getD i 0 := by
          simp [List.getD_eq_getElem?_getD, List.getElem?_append_left hilt]
        rw [hget]
        by_cases hm : i ∈ sb.pos256
        · have hm' : i ∈ sb.pos256 ++ [sb.bytes.length] := hmem_iff.mpr hm
          simp [hm, hm']
        · have hm' : i ∉ sb.pos256 ++ [sb.bytes.length] := mt hmem_iff.mp hm
          simp [hm, hm']
      · simp
  · simp only [h256, ↓reduceIte, List.length_append, List.length_singleton]
    refine ⟨?_, ?_⟩
    · intro p hp; have := hinv p hp; omega
    · rw [List.range_succ, List.map_append, List.map_singleton, List.append_assoc]
      congr 1
      · apply List.map_congr_left
        intro i hi
        have hilt : i < sb.bytes.length := List.mem_range.mp hi
        have hget : (sb.bytes ++ [UInt8.ofNat s]).getD i 0 = sb.bytes.getD i 0 := by
          simp [List.getD_eq_getElem?_getD, List.getElem?_append_left hilt]
        rw [hget]
      · have hnotmem : sb.bytes.length ∉ sb.pos256 := fun hm =>
          Nat.lt_irrefl _ (hinv _ hm)
        have hget : (sb.bytes ++ [UInt8.ofNat s]).getD sb.bytes.length 0 = UInt8.ofNat s := by
          simp [List.getD_eq_getElem?_getD]
        have htonat : (UInt8.ofNat s).toNat = s := by
          simp [UInt8.ofNat, UInt8.toNat, Nat.mod_eq_of_lt (by omega : s < 256)]
        rw [hget, htonat]
        simp [hnotmem]

end LeanBwt.FrontEnd
