module

public import LeanBwt.Cost

/-!
# Abstract counts and exactness lemmas for the 2026-12-20 atlas hill climb

Defines exact event counts matching `research/explorations/atlas-hill-climb-2026-12-20/census/`
for the four surviving Round 2 families:
- Inline-word concatenation bins (`puts_le3`, `puts_4_7`, `puts_8_16`, `puts_17_32`, `puts_gt32`)
  plus exact conservation summing to `puts` and packed 7-byte concatenation correctness.
- Seal band classes (`bands_lit`, `bands_inline`, `bands_long`) plus conservation summing to `bands`.
- Two-literal composed MTF prefix-rotation counts (`near16_pairs`, `near16_words`, `near7_triples`)
  plus exact composition equality `pair_rot_eq`.
- Partitioned `first_long` code-space spelling invariance (`firstLongPartition_eq`).
-/

@[expose] public section

namespace LeanBwt.HillClimbCounts

/-! ## 1. Family D: Inline-word concatenation bins & packed 7-byte concat -/

structure InlinePutCounts where
  puts_le3   : ℕ := 0
  puts_4_7   : ℕ := 0
  puts_8_16  : ℕ := 0
  puts_17_32 : ℕ := 0
  puts_gt32  : ℕ := 0
  deriving Repr, DecidableEq

def InlinePutCounts.total (c : InlinePutCounts) : ℕ :=
  c.puts_le3 + c.puts_4_7 + c.puts_8_16 + c.puts_17_32 + c.puts_gt32

def classifyPut (c : InlinePutCounts) (sumLen : ℕ) : InlinePutCounts :=
  if sumLen ≤ 3 then { c with puts_le3 := c.puts_le3 + 1 }
  else if sumLen ≤ 7 then { c with puts_4_7 := c.puts_4_7 + 1 }
  else if sumLen ≤ 16 then { c with puts_8_16 := c.puts_8_16 + 1 }
  else if sumLen ≤ 32 then { c with puts_17_32 := c.puts_17_32 + 1 }
  else { c with puts_gt32 := c.puts_gt32 + 1 }

def inlinePutCountsOf : List ℕ → InlinePutCounts
  | [] => {}
  | s :: ss => classifyPut (inlinePutCountsOf ss) s

theorem classifyPut_total (c : InlinePutCounts) (s : ℕ) :
    (classifyPut c s).total = c.total + 1 := by
  unfold classifyPut InlinePutCounts.total
  split_ifs <;> simp <;> omega

theorem inlinePutCountsOf_total (xs : List ℕ) :
    (inlinePutCountsOf xs).total = xs.length := by
  induction xs with
  | nil => rfl
  | cons s ss ih =>
    simp [inlinePutCountsOf, classifyPut_total, ih]

/-- Packed little-endian encoding of a byte list into a natural number (register word). -/
def packLE : List ℕ → ℕ
  | [] => 0
  | b :: bs => (b % 256) + 256 * packLE bs

/-- Concatenation in packed 64-bit register form equals `List.append` on bytes:
    `pack(x) + 256^(|x|) * pack(y) = pack(x ++ y)` (models `wx | (wy << (8 * lx))`). -/
theorem inline7_concat_eq (x y : List ℕ) :
    packLE x + (256 ^ x.length) * packLE y = packLE (x ++ y) := by
  induction x with
  | nil => simp [packLE]
  | cons b bs ih =>
    simp only [packLE, List.cons_append, List.length_cons, pow_succ']
    rw [Nat.add_assoc, Nat.mul_assoc, ← Nat.mul_add, ih]

/-- When `|x| + |y| ≤ 7`, the packed result fits strictly below `2^56` (leaving 8 bits for length). -/
theorem packLE_lt_pow (x : List ℕ) : packLE x < 256 ^ x.length := by
  induction x with
  | nil => simp [packLE]
  | cons b bs ih =>
    simp only [packLE, List.length_cons, pow_succ']
    have hb : b % 256 < 256 := Nat.mod_lt b (by decide)
    omega

theorem inline7_fits_56bits (x y : List ℕ) (h : x.length + y.length ≤ 7) :
    packLE (x ++ y) < 256 ^ 7 := by
  have h1 := packLE_lt_pow (x ++ y)
  rw [List.length_append] at h1
  have h2 : 256 ^ (x.length + y.length) ≤ 256 ^ 7 :=
    Nat.pow_le_pow_right (by decide) h
  exact lt_of_lt_of_le h1 h2

/-! ## 2. Family D5: Seal band classification -/

structure SealBandCounts where
  bands_lit    : ℕ := 0
  bands_inline : ℕ := 0
  bands_long   : ℕ := 0
  deriving Repr, DecidableEq

def SealBandCounts.total (c : SealBandCounts) : ℕ :=
  c.bands_lit + c.bands_inline + c.bands_long

def classifyBand (inlineLimit : ℕ) (c : SealBandCounts) (wlen : ℕ) : SealBandCounts :=
  if wlen == 0 then { c with bands_lit := c.bands_lit + 1 }
  else if wlen < inlineLimit then { c with bands_inline := c.bands_inline + 1 }
  else { c with bands_long := c.bands_long + 1 }

def sealBandCountsOf (inlineLimit : ℕ) : List ℕ → SealBandCounts
  | [] => {}
  | w :: ws => classifyBand inlineLimit (sealBandCountsOf inlineLimit ws) w

theorem classifyBand_total (inlineLimit : ℕ) (c : SealBandCounts) (w : ℕ) :
    (classifyBand inlineLimit c w).total = c.total + 1 := by
  unfold classifyBand SealBandCounts.total
  split_ifs <;> simp <;> omega

theorem sealBandCountsOf_total (inlineLimit : ℕ) (ws : List ℕ) :
    (sealBandCountsOf inlineLimit ws).total = ws.length := by
  induction ws with
  | nil => rfl
  | cons w ws ih =>
    simp [sealBandCountsOf, classifyBand_total, ih]

/-! ## 3. Family B2: Two-literal composed MTF prefix rotation (`PAIR_SHUF16`) -/

/-- One MTF prefix move pulling index `s` to position 0 (list model). -/
def mtfStep (s : ℕ) (L : List ℕ) : List ℕ :=
  if h : s < L.length then
    L[s] :: (L.take s ++ L.drop (s + 1))
  else L

theorem mtfStep_length (s : ℕ) (L : List ℕ) :
    (mtfStep s L).length = L.length := by
  unfold mtfStep
  split_ifs with h
  · simp; omega
  · rfl

/-- Pure index permutation induced by one MTF move pulling `s` to 0. -/
def mtfIdx (s i : ℕ) : ℕ :=
  if i == 0 then s
  else if i ≤ s then i - 1
  else i

/-- Composed 2-literal index map `mtfIdx s1 (mtfIdx s2 i)` (emitted by `PAIR_SHUF16`). -/
def pairIdx (s1 s2 i : ℕ) : ℕ :=
  mtfIdx s1 (mtfIdx s2 i)

/-- Every composed pair with `s1 ≤ 15` and `s2 ≤ 15` leaves every slot `i ≥ 16` fixed:
    `f1` (indices `16..31`) and the 224-byte tail (`32..255`) are completely untouched. -/
theorem pairIdx_fixes_ge16 (s1 s2 i : ℕ) (h1 : s1 ≤ 15) (h2 : s2 ≤ 15) (hi : 16 ≤ i) :
    pairIdx s1 s2 i = i := by
  unfold pairIdx mtfIdx
  simp only [beq_iff_eq]
  split_ifs <;> omega

/-- Every composed pair with `s1, s2 ≤ 15` stays closed inside `[0..15]`:
    a single 16-byte `vpshufb` over `f0` realizes both MTF steps exactly. -/
theorem pairIdx_maps_lt16 (s1 s2 i : ℕ) (h1 : s1 ≤ 15) (h2 : s2 ≤ 15) (hi : i < 16) :
    pairIdx s1 s2 i < 16 := by
  unfold pairIdx mtfIdx
  simp only [beq_iff_eq]
  split_ifs <;> omega

/-- Exact list-level equivalence: indexing the MTF list through `mtfIdx s` equals `mtfStep s`. -/
theorem getElem_mtfStep (s i : ℕ) (L : List ℕ) (hs : s < L.length) (hi : i < L.length) :
    (mtfStep s L)[i]'(by rw [mtfStep_length]; exact hi) = L[mtfIdx s i]'(by
      unfold mtfIdx; simp only [beq_iff_eq]; split_ifs <;> omega) := by
  cases i with
  | zero =>
    simp [mtfStep, hs, mtfIdx]
  | succ k =>
    have hmtf : mtfStep s L = L[s] :: (L.take s ++ L.drop (s + 1)) := by
      simp [mtfStep, hs]
    have hidx : mtfIdx s (k + 1) = if k + 1 ≤ s then k else k + 1 := by
      simp [mtfIdx]
    simp only [hmtf, List.getElem_cons_succ, hidx]
    by_cases hle : k + 1 ≤ s
    · simp only [hle, ite_true]
      rw [List.getElem_append_left (by simp; omega)]
      simp [List.getElem_take]
    · simp only [hle, ite_false]
      rw [List.getElem_append_right (by simp; omega)]
      have htk : (L.take s).length = s := by simp; omega
      simp [List.getElem_drop, htk]
      congr 1; omega

/-- Composed 2-literal equivalence: pulling `s1` then `s2` equals indexing `L` through `pairIdx s1 s2`. -/
theorem pair_rot_eq (s1 s2 i : ℕ) (L : List ℕ)
    (h1 : s1 < L.length) (h2 : s2 < L.length) (hi : i < L.length) :
    (mtfStep s2 (mtfStep s1 L))[i]'(by
      rw [mtfStep_length, mtfStep_length]; exact hi) =
    L[pairIdx s1 s2 i]'(by
      unfold pairIdx mtfIdx; simp only [beq_iff_eq]; split_ifs <;> omega) := by
  have hlen1 : (mtfStep s1 L).length = L.length := mtfStep_length s1 L
  rw [getElem_mtfStep s2 i (mtfStep s1 L) (by omega) (by omega)]
  have hmid : mtfIdx s2 i < L.length := by
    unfold mtfIdx; simp only [beq_iff_eq]; split_ifs <;> omega
  exact getElem_mtfStep s1 (mtfIdx s2 i) L h1 hmid

/-- Non-overlapping greedy count of `(s0 ≤ 16 && s1 ≤ 16)` literal pairs (1-based `sym` index `s ∈ 2..256`). -/
def countNear16Pairs : List ℕ → ℕ
  | s0 :: s1 :: rest =>
    if s0 ≤ 16 && s1 ≤ 16 then 1 + countNear16Pairs rest
    else countNear16Pairs (s1 :: rest)
  | _ => 0

/-- Non-overlapping greedy count of `(s0 ≤ 7 && s1 ≤ 7 && s2 ≤ 7)` literal triples. -/
def countNear7Triples : List ℕ → ℕ
  | s0 :: s1 :: s2 :: rest =>
    if s0 ≤ 7 && s1 ≤ 7 && s2 ≤ 7 then 1 + countNear7Triples rest
    else countNear7Triples (s1 :: s2 :: rest)
  | _ => 0

/-- Count of 64-symbol words (with ≥1 literal) whose literals all satisfy `s ≤ 16`. -/
def countNear16Words (symBlocks : List (List ℕ)) : ℕ :=
  symBlocks.countP fun blk =>
    let lits := blk.filter (· > 1)
    !lits.isEmpty && lits.all (· ≤ 16)

/-! ## 4. Family G1: Partitioned `first_long` code-space spelling invariance -/

/-- Permuting codes by a bijection `perm` while updating the dictionary identically preserves
    the exact spelled output for every tour code sequence. -/
theorem firstLongPartition_eq {α : Type*} (perm : ℕ ≃ ℕ)
    (word : ℕ → List α) (tour : List ℕ) :
    (tour.map perm).flatMap (fun c => word (perm.symm c)) = tour.flatMap word := by
  induction tour with
  | nil => rfl
  | cons c cs ih =>
    simp [ih]

/-- Partition property: if `firstLong` separates short codes (`< firstLong`) from long codes
    (`≥ firstLong`), the threshold test `c ≥ firstLong` matches `isLong (perm.symm c)` iff `perm`
    maps short codes below `firstLong` and long codes at or above it. -/
theorem firstLong_iff (perm : ℕ ≃ ℕ) (isLong : ℕ → Bool) (firstLong : ℕ)
    (hpart : ∀ c, isLong c = true ↔ firstLong ≤ perm c) (c : ℕ) :
    isLong (perm.symm c) = true ↔ firstLong ≤ c := by
  simpa using hpart (perm.symm c)

/-! ## 5. Family D1 (`BM8`): 32-byte inline tape-access bounds -/

/-- Whenever `1 ≤ m ≤ 32`, `1 ≤ n ≤ 32`, `pa, pb ≤ limit`, `p + m + n ≤ limit`,
    and `limit + 32 ≤ vlen`, all four 32-byte unaligned accesses performed by `BM8`
    (`[pa, pa+32)`, `[pb, pb+32)`, `[p, p+32)`, `[p+m, p+m+32)`) stay strictly in bounds. -/
theorem bm8_inline32_bounds (pa pb p m n limit vlen : ℕ)
    (hpa : pa ≤ limit) (hpb : pb ≤ limit)
    (hm1 : 1 ≤ m) (hm32 : m ≤ 32)
    (hn1 : 1 ≤ n) (hn32 : n ≤ 32)
    (hend : p + m + n ≤ limit)
    (hvlen : limit + 32 ≤ vlen) :
    pa + 32 ≤ vlen ∧ pb + 32 ≤ vlen ∧ p + 32 ≤ vlen ∧ p + m + 32 ≤ vlen := by
  omega

/-! ## 6. Family D9 (`V6c`): Hoisted construction bounds -/

/-- A gap word (`0`) always has its tape offset (`word &&& (524288 - 1)`) within `limit`. -/
theorem v6c_gap_word_in_limit (limit : ℕ) :
    (0 &&& (524288 - 1)) ≤ limit := by
  simp

/-- Any atom word `524288 ||| c` with `c < 256` masks to `c`, which lies within `limit`
    whenever `255 ≤ limit` (checked once at entry via `FlatSlice::new`'s `limit ≥ 4096`). -/
theorem v6c_atom_word_in_limit (c limit : ℕ) (hc : c < 256) (hlim : 255 ≤ limit) :
    ((524288 ||| c) &&& (524288 - 1)) ≤ limit := by
  have hmask : (524288 ||| c) &&& (524288 - 1) = c := by
    change (2^19 ||| c) &&& (2^19 - 1) = c
    rw [Nat.and_or_distrib_right, Nat.and_two_pow_sub_one_eq_mod, Nat.and_two_pow_sub_one_eq_mod]
    simp only [Nat.mod_self, Nat.zero_or]
    exact Nat.mod_eq_of_lt (by omega)
  omega

/-- Sequential node creation starting at `nodes = ns + 1` (after allocating strips `1..=ns`)
    guarantees every valid node id (`< nodes`) and prior tail (`< nodes`) stays in bounds
    when appending a newly created node or closing a list. -/
theorem v6c_append_lt_nodes (ns id tail : ℕ) (hid : id ≤ ns) (htail : tail ≤ ns) :
    id < ns + 1 ∧ tail < ns + 1 := by
  omega

theorem v6c_fresh_node_bounds (nodes tail : ℕ) (htail : tail < nodes) :
    nodes < nodes + 1 ∧ tail < nodes + 1 := by
  omega

/-! ## 7. Family I1b: Stride-2 magic scan coverage & canonical `q4` stripe ownership -/

/-- Canonical stride-2 byte offset covering bit `b` with `8 ≤ q2 * 8 - b ≤ 23`. -/
def i1bQ2 (b : ℕ) : ℕ := ((b + 23) / 16) * 2

/-- Canonical stride-4 byte offset used by `src/pooled.rs` `PAT32` (`1 ≤ q4 * 8 - b ≤ 32`). -/
def i1bQ4 (b : ℕ) : ℕ := ((b + 32) / 32) * 4

/-- For every bit position `b`:
    - `q2` is even and satisfies `8 ≤ q2 * 8 - b ≤ 23` (so `data[q2..q2+3]` lies inside `PAT16`),
    - `q4` is a multiple of 4 and satisfies `1 ≤ q4 * 8 - b ≤ 32` (matching `PAT32`),
    - `q4 ≤ q2 + 2` and `q2 ≤ q4 + 2` (so scanning `q2` over `[from.max 2, to + 2]` visits
      every magic whose canonical `q4` falls in `(from, to]`). -/
theorem i1b_q2_covers_and_q4_matches (b : ℕ) :
    let q2 := i1bQ2 b
    let q4 := i1bQ4 b
    q2 % 2 = 0 ∧
    b + 8 ≤ q2 * 8 ∧ q2 * 8 ≤ b + 23 ∧
    q4 % 4 = 0 ∧
    b + 1 ≤ q4 * 8 ∧ q4 * 8 ≤ b + 32 ∧
    q4 ≤ q2 + 2 ∧ q2 ≤ q4 + 2 := by
  unfold i1bQ2 i1bQ4
  omega

/-- Stripe filter equivalence: for any stripe `(from, to]` (both multiples of 4) and any
    magic starting at bit `b`, the magic is emitted by the stride-2 scan of
    `q2 ∈ [from, to + 2]` filtered by `from < q4 ∧ q4 ≤ to` iff `from < q4 ∧ q4 ≤ to`. -/
theorem i1b_stripe_filter_iff (b from_ to_ : ℕ)
    (hfrom : from_ % 4 = 0) (hto : to_ % 4 = 0) :
    (from_ ≤ i1bQ2 b ∧ i1bQ2 b ≤ to_ + 2 ∧ from_ < i1bQ4 b ∧ i1bQ4 b ≤ to_) ↔
    (from_ < i1bQ4 b ∧ i1bQ4 b ≤ to_) := by
  have h := i1b_q2_covers_and_q4_matches b
  dsimp only at h
  omega

end LeanBwt.HillClimbCounts

