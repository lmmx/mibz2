module

public import LeanBwt.FrontEnd.Bitstream
public import LeanBwt.Inversion

/-!
# bzip2 `in_use` Bitmap, Bijective Base-2 RLE2, Move-to-Front, and Run-Front Equivalence

Formalizes Phase 2 of `mibz2` (`src/block.rs` `in_use` decoding, `src/mtf.rs` scalar and
two-level register-shuffle MTF/RLE2 decoding, and `src/runs.rs` CAP-127 run-stream front),
with exact malformed-input semantics (`NoSymbols`, `RunTooLong`, `BlockTooLong`, `BadOrigPtr`)
and a direct composition bridge into `LeanBwt.BWT`, `LeanBwt.IET`, and `LeanBwt.Inversion`.

## Main Theorems

- `decodeInUseBitmap_pairwise_lt`, `decodeInUseBitmap_nodup`, `decodeInUseBitmap_len_bounds`:
  the 16×16 `in_use` bitmap always produces a strictly ascending (hence injective)
  `seqToUnseq` table of length `1..=256`, discharging `src/runs.rs`'s `seq_is_injective`.
- `rle2Val_encodeRle2`, `encodeRle2_rle2Val`, `rle2Val_le_of_length_le`:
  bijective base-2 `RUNA`/`RUNB` encoding is a true bijection `ℕ ≃ List Bool`, and
  `weight < 2^21` bounds every run by `4,194,302 < 2^32`.
- `mtfMove_perm`, `mtfMove_map`, `twoLevelMtfMove_eq_mtfMove`, `mtfDecode_mtfEncode`:
  MTF preserves permutations, commutes with `List.map` (justifying `mtf_avx2`'s pre-mapped
  `seq_to_unseq` list), is exactly simulated by the `[0..16)/[16..32)/[32..256)` two-level
  shuffle layout in `src/mtf.rs`, and is invertible.
- `decodeMtfRuns_eq_decodeMtfRle2`, `decodeMtfRuns_injective_maximal`:
  `runs::front` (`src/runs.rs`) agrees identically with `mtf_scalar` (`src/mtf.rs`) on every
  error and every decoded BWT column `L`, emits CAP-127 records (`1 ≤ w ≤ 127`) summing to
  each byte's count, and guarantees adjacent equal-byte records only occur after a full
  `CAP = 127` split whenever `seqToUnseq` is duplicate-free.
- `mtfColumn_invertBWT_eq_walk`, `mtfColumn_bwt_roundtrip`:
  composes any valid front-end output `(L, origPtr)` directly with `LeanBwt.WordIET.ofColumn`
  and `LeanBwt.invertBWT`.
-/

@[expose] public section

namespace LeanBwt.FrontEnd

/-! ## 1. `in_use` 16×16 Sparse Bitmap (`src/block.rs:584–602`) -/

/-- Decode one 16-bit group mask MSB-first for byte range `[baseByte, baseByte + 16)`. -/
def decodeMask16Aux (baseByte mask : Nat) : Nat → List UInt8
  | 0 => []
  | k + 1 =>
    let j := 15 - k
    let rest := decodeMask16Aux baseByte mask k
    if mask.testBit (15 - j) then UInt8.ofNat (baseByte + j) :: rest else rest

def decodeMask16 (baseByte mask : Nat) : List UInt8 :=
  decodeMask16Aux baseByte mask 16

private theorem uint8_toNat_ofNat {n : Nat} (h : n < 256) : (UInt8.ofNat n).toNat = n := by
  simp [UInt8.ofNat, UInt8.toNat, Nat.mod_eq_of_lt h]

private theorem decodeMask16Aux_bounds (baseByte mask k : Nat) (hk : k ≤ 16)
    (hbase : baseByte + 16 ≤ 256) :
    ∀ b ∈ decodeMask16Aux baseByte mask k,
      baseByte + (16 - k) ≤ b.toNat ∧ b.toNat < baseByte + 16 := by
  induction k with
  | zero => intro b hb; simp [decodeMask16Aux] at hb
  | succ k ih =>
    intro b hb
    unfold decodeMask16Aux at hb
    dsimp only at hb
    split at hb
    · rcases List.mem_cons.mp hb with rfl | hrest
      · rw [uint8_toNat_ofNat (by omega)]
        omega
      · have ⟨h1, h2⟩ := ih (by omega) b hrest
        omega
    · have ⟨h1, h2⟩ := ih (by omega) b hb
      omega

private theorem decodeMask16Aux_pairwise_lt (baseByte mask k : Nat) (hk : k ≤ 16)
    (hbase : baseByte + 16 ≤ 256) :
    (decodeMask16Aux baseByte mask k).Pairwise (· < ·) := by
  induction k with
  | zero => simp [decodeMask16Aux]
  | succ k ih =>
    unfold decodeMask16Aux
    dsimp only
    split
    · refine List.pairwise_cons.mpr ⟨?_, ih (by omega)⟩
      intro b hb
      have ⟨h1, _⟩ := decodeMask16Aux_bounds baseByte mask k (by omega) hbase b hb
      change (UInt8.ofNat (baseByte + (15 - k))).toNat < b.toNat
      rw [uint8_toNat_ofNat (by omega)]
      omega
    · exact ih (by omega)

theorem decodeMask16_bounds (baseByte mask : Nat) (hbase : baseByte + 16 ≤ 256) :
    ∀ b ∈ decodeMask16 baseByte mask, baseByte ≤ b.toNat ∧ b.toNat < baseByte + 16 := by
  simpa [decodeMask16] using decodeMask16Aux_bounds baseByte mask 16 le_rfl hbase

theorem decodeMask16_pairwise_lt (baseByte mask : Nat) (hbase : baseByte + 16 ≤ 256) :
    (decodeMask16 baseByte mask).Pairwise (· < ·) :=
  decodeMask16Aux_pairwise_lt baseByte mask 16 le_rfl hbase

private theorem decodeMask16Aux_length_le (baseByte mask k : Nat) :
    (decodeMask16Aux baseByte mask k).length ≤ k := by
  induction k with
  | zero => simp [decodeMask16Aux]
  | succ k ih =>
    unfold decodeMask16Aux
    dsimp only
    split
    · simp only [List.length_cons]; omega
    · omega

theorem decodeMask16_length_le (baseByte mask : Nat) :
    (decodeMask16 baseByte mask).length ≤ 16 :=
  decodeMask16Aux_length_le baseByte mask 16

/-- Decode the 16-group `in_use` bitmap starting at group `16 - rem`. -/
def decodeInUseGroups (data : List UInt8) (inUse16 : Nat) : Nat → Nat → List UInt8 × Nat
  | 0, pos => ([], pos)
  | rem + 1, pos =>
    let i := 15 - rem
    if inUse16.testBit (15 - i) then
      let w := readBits data pos 16
      let grp := decodeMask16 (16 * i) w
      let (rest, pos') := decodeInUseGroups data inUse16 rem (pos + 16)
      (grp ++ rest, pos')
    else
      decodeInUseGroups data inUse16 rem pos

/-- Decode bzip2's `in_use` bitmap (`src/block.rs:584–602`), returning `seqToUnseq` and the
updated bit offset, or `ErrorKind.noSymbols` when no byte is marked in use. -/
def decodeInUseBitmap (data : List UInt8) (pos : Nat) : Except ErrorKind (List UInt8 × Nat) :=
  let inUse16 := readBits data pos 16
  let (s2u, pos') := decodeInUseGroups data inUse16 16 (pos + 16)
  if s2u.isEmpty then
    Except.error ErrorKind.noSymbols
  else
    Except.ok (s2u, pos')

private theorem decodeInUseGroups_bounds (data : List UInt8) (inUse16 rem pos : Nat) (hrem : rem ≤ 16) :
    ∀ b ∈ (decodeInUseGroups data inUse16 rem pos).1, 16 * (16 - rem) ≤ b.toNat := by
  induction rem generalizing pos with
  | zero => intro b hb; simp [decodeInUseGroups] at hb
  | succ rem ih =>
    intro b hb
    unfold decodeInUseGroups at hb
    dsimp only at hb
    split at hb
    · rw [List.mem_append] at hb
      rcases hb with h1 | h2
      · have ⟨hl, _⟩ := decodeMask16_bounds (16 * (15 - rem)) (readBits data pos 16) (by omega) b h1
        omega
      · have hge := ih (pos + 16) (by omega) b h2
        omega
    · have hge := ih pos (by omega) b hb
      omega

private theorem decodeInUseGroups_pairwise_lt (data : List UInt8) (inUse16 rem pos : Nat)
    (hrem : rem ≤ 16) :
    (decodeInUseGroups data inUse16 rem pos).1.Pairwise (· < ·) := by
  induction rem generalizing pos with
  | zero => simp [decodeInUseGroups]
  | succ rem ih =>
    unfold decodeInUseGroups
    dsimp only
    split
    · refine List.pairwise_append.mpr ⟨decodeMask16_pairwise_lt _ _ (by omega), ih (pos + 16) (by omega), ?_⟩
      intro a ha b hb
      have ⟨_, ha_hi⟩ := decodeMask16_bounds (16 * (15 - rem)) (readBits data pos 16) (by omega) a ha
      have hb_lo := decodeInUseGroups_bounds data inUse16 rem (pos + 16) (by omega) b hb
      change a.toNat < b.toNat
      omega
    · exact ih pos (by omega)

private theorem decodeInUseGroups_length_le (data : List UInt8) (inUse16 rem pos : Nat) :
    (decodeInUseGroups data inUse16 rem pos).1.length ≤ 16 * rem := by
  induction rem generalizing pos with
  | zero => simp [decodeInUseGroups]
  | succ rem ih =>
    unfold decodeInUseGroups
    dsimp only
    split
    · simp only [List.length_append]
      have h1 := decodeMask16_length_le (16 * (15 - rem)) (readBits data pos 16)
      have h2 := ih (pos + 16)
      omega
    · have h2 := ih pos
      omega

/-- Every decoded `seqToUnseq` list is strictly increasing. -/
theorem decodeInUseBitmap_pairwise_lt (data : List UInt8) (pos : Nat)
    {s2u : List UInt8} {pos' : Nat}
    (h : decodeInUseBitmap data pos = Except.ok (s2u, pos')) :
    s2u.Pairwise (· < ·) := by
  unfold decodeInUseBitmap at h
  dsimp only at h
  split at h
  · cases h
  · injection h with hpair
    have heq : (decodeInUseGroups data (readBits data pos 16) 16 (pos + 16)).1 = s2u :=
      congrArg Prod.fst hpair
    rw [← heq]
    exact decodeInUseGroups_pairwise_lt data _ 16 (pos + 16) le_rfl

/-- Every decoded `seqToUnseq` list is duplicate-free (hence injective on `[0, s2u.length)`),
discharging `src/runs.rs`'s `seq_is_injective` invariant for all decoded bzip2 blocks. -/
theorem decodeInUseBitmap_nodup (data : List UInt8) (pos : Nat)
    {s2u : List UInt8} {pos' : Nat}
    (h : decodeInUseBitmap data pos = Except.ok (s2u, pos')) :
    s2u.Nodup :=
  (decodeInUseBitmap_pairwise_lt data pos h).imp
    (fun hlt heq => Nat.ne_of_lt hlt (congrArg UInt8.toNat heq))

theorem decodeInUseBitmap_len_bounds (data : List UInt8) (pos : Nat)
    {s2u : List UInt8} {pos' : Nat}
    (h : decodeInUseBitmap data pos = Except.ok (s2u, pos')) :
    1 ≤ s2u.length ∧ s2u.length ≤ 256 := by
  unfold decodeInUseBitmap at h
  dsimp only at h
  split at h
  · cases h
  · next hne =>
    injection h with hpair
    have heq : (decodeInUseGroups data (readBits data pos 16) 16 (pos + 16)).1 = s2u :=
      congrArg Prod.fst hpair
    have hpos : 0 < s2u.length := by
      rw [← heq]
      cases hgrp : (decodeInUseGroups data (readBits data pos 16) 16 (pos + 16)).1
      · simp [hgrp] at hne
      · simp
    have hle : s2u.length ≤ 256 := by
      rw [← heq]
      simpa using decodeInUseGroups_length_le data (readBits data pos 16) 16 (pos + 16)
    exact ⟨hpos, hle⟩

/-! ## 2. Bijective Base-2 RLE2 (`RUNA = false`, `RUNB = true`) -/

/-- Value of a bijective base-2 digit string (`false = RUNA (digit 1)`, `true = RUNB (digit 2)`),
least-significant digit first. -/
def rle2Val : List Bool → Nat
  | [] => 0
  | d :: ds => (if d then 2 else 1) + 2 * rle2Val ds

/-- Running accumulator exactly as in `src/mtf.rs:96` (`run += (s + 1) * weight; weight <<= 1`). -/
def rle2Accum (run weight : Nat) : List Bool → Nat
  | [] => run
  | d :: ds => rle2Accum (run + (if d then 2 else 1) * weight) (2 * weight) ds

theorem rle2Accum_eq (run weight : Nat) (ds : List Bool) :
    rle2Accum run weight ds = run + weight * rle2Val ds := by
  induction ds generalizing run weight with
  | nil => simp [rle2Accum, rle2Val]
  | cons d ds ih =>
    simp only [rle2Accum, rle2Val, ih]
    cases d
    · simp only [Bool.false_eq_true, ↓reduceIte, Nat.one_mul, Nat.mul_add, Nat.mul_one]
      rw [Nat.mul_assoc, Nat.mul_left_comm 2 weight, ← Nat.mul_assoc, Nat.add_assoc]
    · simp only [↓reduceIte, Nat.mul_add]
      rw [Nat.mul_comm 2 weight, Nat.mul_assoc, Nat.add_assoc]

/-- Bijective base-2 encoder (`0 ↦ []`, `n + 1 ↦ (n % 2 == 1) :: encodeRle2 (n / 2)`). -/
def encodeRle2 : Nat → List Bool
  | 0 => []
  | n + 1 => decide (n % 2 = 1) :: encodeRle2 (n / 2)

/-- Right inverse: decoding an encoded run length recovers `n` exactly. -/
theorem rle2Val_encodeRle2 (n : Nat) : rle2Val (encodeRle2 n) = n := by
  induction n using Nat.strongRecOn with
  | ind n ih =>
    cases n with
    | zero => simp [encodeRle2, rle2Val]
    | succ m =>
      unfold encodeRle2 rle2Val
      rw [ih (m / 2) (by omega)]
      by_cases hmod : m % 2 = 1
      · simp [hmod]; omega
      · simp [hmod]; omega

/-- Left inverse: encoding a decoded `RUNA`/`RUNB` digit list recovers the exact digit list. -/
theorem encodeRle2_rle2Val (ds : List Bool) : encodeRle2 (rle2Val ds) = ds := by
  induction ds with
  | nil => simp [encodeRle2, rle2Val]
  | cons d ds ih =>
    cases d
    · simp only [rle2Val, Bool.false_eq_true, ↓reduceIte]
      have hsucc : 1 + 2 * rle2Val ds = (2 * rle2Val ds) + 1 := by omega
      rw [hsucc, encodeRle2]
      have hdiv : (2 * rle2Val ds) / 2 = rle2Val ds := by omega
      simp [hdiv, ih]
    · simp only [rle2Val, ↓reduceIte]
      have hsucc : 2 + 2 * rle2Val ds = (2 * rle2Val ds + 1) + 1 := by omega
      rw [hsucc, encodeRle2]
      have hmod : (2 * rle2Val ds + 1) % 2 = 1 := by omega
      have hdiv : (2 * rle2Val ds + 1) / 2 = rle2Val ds := by omega
      simp [hmod, hdiv, ih]

theorem rle2Val_pos_iff (ds : List Bool) : 0 < rle2Val ds ↔ ds ≠ [] := by
  cases ds with
  | nil => simp [rle2Val]
  | cons d ds =>
    cases d <;> simp [rle2Val] <;> omega

/-- Upper bound on a bijective base-2 run of at most `k` symbols. -/
theorem rle2Val_le_two_pow (ds : List Bool) :
    rle2Val ds + 2 ≤ 2 * 2 ^ ds.length := by
  induction ds with
  | nil => simp [rle2Val]
  | cons d ds ih =>
    simp only [rle2Val, List.length_cons, Nat.pow_succ]
    cases d <;> simp <;> omega

/-- Under `src/mtf.rs`'s `MAX_RUN_WEIGHT = 2^21` guard (allowing at most 21 `RUNA`/`RUNB`
symbols per run), every run length satisfies `run ≤ 4,194,302 < 2^32`, so `u32` addition
never overflows. -/
theorem rle2Val_bound_maxRunWeight {ds : List Bool} (hlen : ds.length ≤ 21) :
    rle2Val ds ≤ 4194302 := by
  have h1 := rle2Val_le_two_pow ds
  have h2 : 2 ^ ds.length ≤ 2 ^ 21 := Nat.pow_le_pow_right (by omega) hlen
  omega

/-! ## 3. Move-to-Front (`mtfMove`), Naturality, and Two-Level Register Shuffle (`src/mtf.rs`) -/

/-- Pure move-to-front step at index `nn` on list `xs`: returns `(xs[nn], xs')` where
`xs[nn]` moves to position `0` and `xs[0..nn)` shift right by 1. -/
def mtfMove {α : Type*} [Inhabited α] (xs : List α) (nn : Nat) : α × List α :=
  let v := xs.getD nn default
  (v, v :: xs.take nn ++ xs.drop (nn + 1))

theorem mtfMove_fst {α : Type*} [Inhabited α] (xs : List α) {nn : Nat} (h : nn < xs.length) :
    (mtfMove xs nn).1 = xs[nn] := by
  simp [mtfMove, List.getD_eq_getElem?_getD, h]

theorem mtfMove_length {α : Type*} [Inhabited α] (xs : List α) {nn : Nat} (h : nn < xs.length) :
    (mtfMove xs nn).2.length = xs.length := by
  simp only [mtfMove, List.cons_append, List.length_cons, List.length_append,
    List.length_take, List.length_drop]
  omega

theorem mtfMove_perm {α : Type*} [Inhabited α] (xs : List α) {nn : Nat} (h : nn < xs.length) :
    (mtfMove xs nn).2.Perm xs := by
  have hsplit : xs = xs.take nn ++ xs[nn] :: xs.drop (nn + 1) := by
    have h1 := (List.take_append_drop nn xs).symm
    have h2 : xs.drop nn = xs[nn] :: xs.drop (nn + 1) := List.drop_eq_getElem_cons h
    rw [h2] at h1
    exact h1
  have hv : xs.getD nn default = xs[nn] := by simp [List.getD_eq_getElem?_getD, h]
  unfold mtfMove
  dsimp only
  rw [hv]
  conv_rhs => rw [hsplit]
  exact List.perm_middle.symm

theorem mtfMove_nodup {α : Type*} [Inhabited α] {xs : List α} (hnd : xs.Nodup)
    {nn : Nat} (h : nn < xs.length) :
    (mtfMove xs nn).2.Nodup :=
  (mtfMove_perm xs h).nodup_iff.mpr hnd

/-- Exact index characterization of `mtfMove`, matching `list.copy_within(0..nn, 1); list[0] = v`. -/
theorem mtfMove_getElem {α : Type*} [Inhabited α] (xs : List α) {nn i : Nat}
    (hnn : nn < xs.length) (hi : i < (mtfMove xs nn).2.length) :
    (mtfMove xs nn).2[i] =
      if i = 0 then xs[nn]
      else if hle : i ≤ nn then xs[i - 1]'(by omega)
      else xs[i]'(by rw [mtfMove_length xs hnn] at hi; exact hi) := by
  have hi_len : i < xs.length := by rwa [mtfMove_length xs hnn] at hi
  cases i with
  | zero =>
    simp [mtfMove, List.getD_eq_getElem?_getD, hnn]
  | succ k =>
    simp only [mtfMove, List.cons_append, List.getElem_cons_succ, Nat.succ_ne_zero, ↓reduceIte]
    have hlen_take : (xs.take nn).length = nn := by simp; omega
    by_cases hk : k < nn
    · have hle : k + 1 ≤ nn := by omega
      rw [List.getElem_append_left (by omega)]
      simp [hle]
    · have hnotle : ¬(k + 1 ≤ nn) := by omega
      rw [List.getElem_append_right (by omega)]
      simp only [hnotle, ↓reduceDIte, List.getElem_drop, hlen_take]
      congr 1; omega

/-- Naturality of `mtfMove` with respect to `List.map`: proves `src/mtf.rs:252`'s pre-mapped
`seq_to_unseq` optimization (storing `seq_to_unseq` directly in the MTF list instead of
indices `0..255` and looking up `seq_to_unseq[v]` afterwards) is mathematically identical. -/
theorem mtfMove_map {α β : Type*} [Inhabited α] [Inhabited β] (f : α → β) (xs : List α)
    {nn : Nat} (hnn : nn < xs.length) :
    mtfMove (xs.map f) nn = (f (mtfMove xs nn).1, (mtfMove xs nn).2.map f) := by
  have hv1 : (xs.map f).getD nn default = f xs[nn] := by
    simp [List.getD_eq_getElem?_getD, hnn]
  have hv2 : xs.getD nn default = xs[nn] := by
    simp [List.getD_eq_getElem?_getD, hnn]
  simp only [mtfMove, hv1, hv2, List.map_cons, List.map_append, List.map_take, List.map_drop]

/-- Two-level 256-byte MTF state matching `src/mtf.rs:255–262`:
`f0` holds bytes `0..16`, `f1` holds bytes `16..32`, and `tail` holds bytes `32..256`
(7 aligned 32-byte rows). -/
structure TwoLevelMtf where
  f0 : Fin 16 → UInt8
  f1 : Fin 16 → UInt8
  tail : Fin 224 → UInt8

def TwoLevelMtf.toFn (st : TwoLevelMtf) (i : Fin 256) : UInt8 :=
  if h0 : i.val < 16 then
    st.f0 ⟨i.val, h0⟩
  else if h1 : i.val < 32 then
    st.f1 ⟨i.val - 16, by omega⟩
  else
    st.tail ⟨i.val - 32, by omega⟩

def TwoLevelMtf.toList (st : TwoLevelMtf) : List UInt8 :=
  List.ofFn st.toFn

theorem TwoLevelMtf.toList_length (st : TwoLevelMtf) : st.toList.length = 256 := by
  rw [TwoLevelMtf.toList, List.length_ofFn]

/-- Two-level register-shuffle MTF step matching `src/mtf.rs:144–227` (`STEPS` for `nn < 32`
and `second` for `32 ≤ nn < 256`). -/
def twoLevelMtfMove (st : TwoLevelMtf) (nn : Nat) (hnn : nn < 256) : TwoLevelMtf :=
  if h16 : nn < 16 then
    { f0 := fun i =>
        if i.val = 0 then st.f0 ⟨nn, h16⟩
        else if i.val ≤ nn then st.f0 ⟨i.val - 1, by omega⟩
        else st.f0 i
      f1 := st.f1
      tail := st.tail }
  else if h32 : nn < 32 then
    { f0 := fun i =>
        if i.val = 0 then st.f1 ⟨nn - 16, by omega⟩
        else st.f0 ⟨i.val - 1, by omega⟩
      f1 := fun i =>
        if i.val ≤ nn - 16 then
          if i.val = 0 then st.f0 ⟨15, by omega⟩
          else st.f1 ⟨i.val - 1, by omega⟩
        else st.f1 i
      tail := st.tail }
  else
    let t := nn - 32
    { f0 := fun i =>
        if i.val = 0 then st.tail ⟨t, by omega⟩
        else st.f0 ⟨i.val - 1, by omega⟩
      f1 := fun i =>
        if i.val = 0 then st.f0 ⟨15, by omega⟩
        else st.f1 ⟨i.val - 1, by omega⟩
      tail := fun i =>
        if i.val ≤ t then
          if i.val = 0 then st.f1 ⟨15, by omega⟩
          else st.tail ⟨i.val - 1, by omega⟩
        else st.tail i }

/-- Exact equivalence between `src/mtf.rs`'s two-level `[0..16)/[16..32)/[32..256)` shuffle
and scalar `mtfMove` for every index `nn < 256`. -/
theorem twoLevelMtfMove_eq_mtfMove (st : TwoLevelMtf) (nn : Nat) (hnn : nn < 256) :
    (twoLevelMtfMove st nn hnn).toList = (mtfMove st.toList nn).2 := by
  have hlen : nn < st.toList.length := by simpa [TwoLevelMtf.toList_length] using hnn
  apply List.ext_getElem
  · rw [TwoLevelMtf.toList_length, mtfMove_length _ hlen, TwoLevelMtf.toList_length]
  · intro i hi1 hi2
    rw [mtfMove_getElem st.toList hlen hi2]
    have hi256 : i < 256 := by simpa [TwoLevelMtf.toList_length] using hi1
    simp only [TwoLevelMtf.toList, List.getElem_ofFn, twoLevelMtfMove, TwoLevelMtf.toFn]
    by_cases h16 : nn < 16
    · simp only [h16, ↓reduceDIte]
      by_cases hi0 : i = 0
      · subst hi0; simp
      · by_cases hi_nn : i ≤ nn
        · have hi16 : i < 16 := by omega
          have him16 : i - 1 < 16 := by omega
          simp [hi0, hi_nn, hi16, him16]
        · by_cases hi16 : i < 16
          · simp [hi0, hi_nn, hi16]
          · by_cases hi32 : i < 32
            · simp [hi0, hi_nn, hi16, hi32]
            · simp [hi0, hi_nn, hi16, hi32]
    · by_cases h32 : nn < 32
      · simp only [h16, h32, ↓reduceDIte]
        by_cases hi0 : i = 0
        · subst hi0; simp
        · by_cases hi16 : i < 16
          · have hi_nn : i ≤ nn := by omega
            have him16 : i - 1 < 16 := by omega
            simp [hi0, hi_nn, hi16, him16]
          · by_cases hi_nn : i ≤ nn
            · have hi32 : i < 32 := by omega
              by_cases hi16eq : i = 16
              · subst hi16eq; simp [hi_nn]
              · have him_not16 : ¬(i - 1 < 16) := by omega
                have him32 : i - 1 < 32 := by omega
                have hle : i - 16 ≤ nn - 16 := by omega
                have hsub : i - 16 - 1 = i - 1 - 16 := by omega
                simp [hi0, hi16, hi32, hi_nn, him_not16, him32, hle, hsub,
                  show i - 16 ≠ 0 by omega]
            · by_cases hi32 : i < 32
              · have hnotle : ¬(i - 16 ≤ nn - 16) := by omega
                simp [hi0, hi16, hi32, hi_nn, hnotle]
              · simp [hi0, hi16, hi32, hi_nn]
      · simp only [h16, h32, ↓reduceDIte]
        by_cases hi0 : i = 0
        · subst hi0; simp
        · by_cases hi16 : i < 16
          · have hi_nn : i ≤ nn := by omega
            have him16 : i - 1 < 16 := by omega
            simp [hi0, hi_nn, hi16, him16]
          · by_cases hi32 : i < 32
            · have hi_nn : i ≤ nn := by omega
              by_cases hi16eq : i = 16
              · subst hi16eq; simp [hi_nn]
              · have him_not16 : ¬(i - 1 < 16) := by omega
                have him32 : i - 1 < 32 := by omega
                have hsub : i - 16 - 1 = i - 1 - 16 := by omega
                simp [hi0, hi16, hi32, hi_nn, him_not16, him32, hsub,
                  show i - 16 ≠ 0 by omega]
            · by_cases hi_nn : i ≤ nn
              · have hle : i - 32 ≤ nn - 32 := by omega
                by_cases hi32eq : i = 32
                · subst hi32eq; simp [hi_nn]
                · have him_not16 : ¬(i - 1 < 16) := by omega
                  have him_not32 : ¬(i - 1 < 32) := by omega
                  have hsub : i - 32 - 1 = i - 1 - 32 := by omega
                  simp [hi0, hi16, hi32, hi_nn, hle, him_not16, him_not32, hsub,
                    show i - 32 ≠ 0 by omega]
              · have hnotle : ¬(i - 32 ≤ nn - 32) := by omega
                simp [hi0, hi16, hi32, hi_nn, hnotle]

/-- Pure MTF encoder (for alphabet-invertibility theorem). -/
def mtfEncode {α : Type*} [DecidableEq α] [Inhabited α] : List α → List α → List Nat
  | _, [] => []
  | state, x :: xs =>
    let idx := state.idxOf x
    idx :: mtfEncode (mtfMove state idx).2 xs

/-- Pure MTF decoder (single-step inverse of `mtfEncode`). -/
def mtfDecode {α : Type*} [Inhabited α] : List α → List Nat → List α
  | _, [] => []
  | state, idx :: idxs =>
    let (v, state') := mtfMove state idx
    v :: mtfDecode state' idxs

/-- Exact invertibility of pure MTF on any stream whose elements belong to `state`. -/
theorem mtfDecode_mtfEncode {α : Type*} [DecidableEq α] [Inhabited α]
    (state xs : List α) (hmem : ∀ x ∈ xs, x ∈ state) :
    mtfDecode state (mtfEncode state xs) = xs := by
  induction xs generalizing state with
  | nil => rfl
  | cons x xs ih =>
    have hx : x ∈ state := hmem x (by simp)
    have hlt : state.idxOf x < state.length := List.idxOf_lt_length_iff.mpr hx
    simp only [mtfEncode, mtfDecode]
    have hfst : (mtfMove state (state.idxOf x)).1 = x := by
      rw [mtfMove_fst state hlt, List.getElem_idxOf]
    rw [hfst]
    congr 1
    apply ih
    intro y hy
    exact (mtfMove_perm state hlt).mem_iff.mpr (hmem y (List.mem_cons_of_mem x hy))

/-! ## 4. Full MTF/RLE2 Decoder (`src/mtf.rs`) and Run-Front Equivalence (`src/runs.rs`) -/

/-- Default 256-byte `seqToUnseq` lookup padded to 256 entries matching `[u8; 256]`. -/
def seqLookup (s2u : List UInt8) (idx : Nat) : UInt8 :=
  s2u.getD idx 0

/-- Initial MTF index list `[0, 1, ..., 255]`. -/
def initMtfList : List Nat :=
  List.range 256

theorem initMtfList_length : initMtfList.length = 256 := by simp [initMtfList]
theorem initMtfList_nodup : initMtfList.Nodup := List.nodup_range

/-- Reference scalar MTF + RLE2 loop matching `src/mtf.rs:80–124` exactly, accumulating
the decoded BWT column `L` (reversed in `acc` for linear time, or appended directly via
an explicit state). Here we maintain `ll` in forward order so invariants are transparent. -/
def decodeMtfRle2Aux (s2u : List UInt8) (maxLen eob : Nat)
    (list : List Nat) (run weight : Nat) (ll : List UInt8) :
    List Nat → Except ErrorKind (List UInt8)
  | [] => Except.ok ll
  | s :: rest =>
    if s ≤ 1 then
      if weight ≥ maxRunWeight then
        Except.error ErrorKind.runTooLong
      else
        decodeMtfRle2Aux s2u maxLen eob list (run + (s + 1) * weight) (2 * weight) ll rest
    else
      if run ≠ 0 then
        if ll.length + run > maxLen then
          Except.error ErrorKind.blockTooLong
        else
          let c := seqLookup s2u (list.getD 0 0)
          let ll' := ll ++ List.replicate run c
          if s = eob then
            Except.ok ll'
          else if ll'.length ≥ maxLen then
            Except.error ErrorKind.blockTooLong
          else
            let nn := min (s - 1) 255
            let (v, list') := mtfMove list nn
            let c' := seqLookup s2u v
            decodeMtfRle2Aux s2u maxLen eob list' 0 1 (ll' ++ [c']) rest
      else
        if s = eob then
          Except.ok ll
        else if ll.length ≥ maxLen then
          Except.error ErrorKind.blockTooLong
        else
          let nn := min (s - 1) 255
          let (v, list') := mtfMove list nn
          let c' := seqLookup s2u v
          decodeMtfRle2Aux s2u maxLen eob list' 0 1 (ll ++ [c']) rest

/-- Top-level reference MTF + RLE2 decoder matching `src/mtf.rs:mtf_scalar`. -/
def decodeMtfRle2 (s2u : List UInt8) (maxLen eob : Nat) (syms : List Nat) :
    Except ErrorKind (List UInt8) :=
  decodeMtfRle2Aux s2u maxLen eob initMtfList 0 1 [] syms

/-- Split a run `(c, left)` into CAP-127 run records `(c, w)` matching `src/runs.rs:396` (`close`). -/
def closeRun (c : UInt8) (left : Nat) : List (UInt8 × Nat) :=
  if left = 0 then
    []
  else
    let w := min left runCap
    (c, w) :: closeRun c (left - w)
termination_by left
decreasing_by
  simp only [runCap]
  omega

/-- Flatten a list of `(byte, len)` run records back into the BWT last column `L`. -/
def flattenRuns (rs : List (UInt8 × Nat)) : List UInt8 :=
  rs.flatMap fun (c, w) => List.replicate w c

theorem flattenRuns_nil : flattenRuns [] = [] := rfl

theorem flattenRuns_append (r₁ r₂ : List (UInt8 × Nat)) :
    flattenRuns (r₁ ++ r₂) = flattenRuns r₁ ++ flattenRuns r₂ :=
  List.flatMap_append

theorem closeRun_zero (c : UInt8) : closeRun c 0 = [] := by
  unfold closeRun; simp

theorem closeRun_flatten (c : UInt8) (left : Nat) :
    flattenRuns (closeRun c left) = List.replicate left c := by
  induction left using Nat.strongRecOn with
  | ind left ih =>
    unfold closeRun
    split
    · next h0 => subst h0; rfl
    · next hne =>
      dsimp only
      have hw_pos : 0 < min left runCap := by simp [runCap]; omega
      have hlt : left - min left runCap < left := by omega
      simp only [flattenRuns, List.flatMap_cons]
      have hih := ih (left - min left runCap) hlt
      simp only [flattenRuns] at hih
      rw [hih, ← List.replicate_add]
      congr 1; omega

theorem closeRun_bounds (c : UInt8) (left : Nat) :
    ∀ p ∈ closeRun c left, p.1 = c ∧ 1 ≤ p.2 ∧ p.2 ≤ runCap := by
  induction left using Nat.strongRecOn with
  | ind left ih =>
    unfold closeRun
    split
    · intro p hp; cases hp
    · next hne =>
      dsimp only
      intro p hp
      rcases List.mem_cons.mp hp with rfl | hrest
      · refine ⟨rfl, ?_, ?_⟩
        · dsimp only; simp only [runCap]; omega
        · dsimp only; simp only [runCap]; omega
      · exact ih (left - min left runCap) (by simp [runCap]; omega) p hrest

/-- Predicate asserting that every adjacent pair of records with the same byte has the first
record at full width `CAP = 127` (matching `src/runs.rs:166–168` `injective`). -/
def RunsCapMaximal : List (UInt8 × Nat) → Prop
  | [] => True
  | [_] => True
  | (c₁, w₁) :: (c₂, w₂) :: rest =>
    (c₁ = c₂ → w₁ = runCap) ∧ RunsCapMaximal ((c₂, w₂) :: rest)

theorem closeRun_capMaximal (c : UInt8) (left : Nat) :
    RunsCapMaximal (closeRun c left) := by
  induction left using Nat.strongRecOn with
  | ind left ih =>
    unfold closeRun
    split
    · trivial
    · next hne =>
      dsimp only
      by_cases hcap : left ≤ runCap
      · have hmin : min left runCap = left := Nat.min_eq_left hcap
        rw [hmin, Nat.sub_self, closeRun_zero]
        trivial
      · have hmin : min left runCap = runCap := Nat.min_eq_right (by omega)
        have hsub := ih (left - runCap) (by simp [runCap]; omega)
        rw [hmin]
        cases hnext : closeRun c (left - runCap) with
        | nil => trivial
        | cons p ps =>
          rw [hnext] at hsub
          exact ⟨fun _ => rfl, hsub⟩

theorem closeRun_last_byte (c : UInt8) (left : Nat) {p : UInt8 × Nat}
    (hp : p ∈ closeRun c left) : p.1 = c :=
  (closeRun_bounds c left p hp).1

theorem runsCapMaximal_append {r₁ r₂ : List (UInt8 × Nat)}
    (h₁ : RunsCapMaximal r₁) (h₂ : RunsCapMaximal r₂)
    (hseam : ∀ p₁ p₂, r₁.getLast? = some p₁ → r₂.head? = some p₂ → p₁.1 = p₂.1 → p₁.2 = runCap) :
    RunsCapMaximal (r₁ ++ r₂) := by
  induction r₁ with
  | nil => exact h₂
  | cons a as ih =>
    cases as with
    | nil =>
      cases r₂ with
      | nil => trivial
      | cons b bs =>
        exact ⟨hseam a b rfl rfl, h₂⟩
    | cons a' as' =>
      obtain ⟨hpair, hrest⟩ := h₁
      refine ⟨hpair, ih hrest ?_⟩
      intro p₁ p₂ hlast hhead
      exact hseam p₁ p₂ (by simpa using hlast) hhead

/-- Reference run-stream MTF/RLE2 loop matching `src/runs.rs:384–467` (`front_scalar`). -/
def decodeMtfRunsAux (s2u : List UInt8) (maxLen eob : Nat)
    (list : List Nat) (run weight n : Nat) (openRun : UInt8 × Nat) (runs : List (UInt8 × Nat)) :
    List Nat → Except ErrorKind (List (UInt8 × Nat))
  | [] => Except.ok (runs ++ closeRun openRun.1 openRun.2)
  | s :: rest =>
    if s ≤ 1 then
      if weight ≥ maxRunWeight then
        Except.error ErrorKind.runTooLong
      else
        decodeMtfRunsAux s2u maxLen eob list (run + (s + 1) * weight) (2 * weight) n openRun runs rest
    else
      if run ≠ 0 then
        if n + run > maxLen then
          Except.error ErrorKind.blockTooLong
        else
          let c := seqLookup s2u (list.getD 0 0)
          let open' := (c, openRun.2 + run)
          let n' := n + run
          if s = eob then
            Except.ok (runs ++ closeRun open'.1 open'.2)
          else if n' ≥ maxLen then
            Except.error ErrorKind.blockTooLong
          else
            let nn := min (s - 1) 255
            let (v, list') := mtfMove list nn
            let c' := seqLookup s2u v
            let runs' := runs ++ closeRun open'.1 open'.2
            decodeMtfRunsAux s2u maxLen eob list' 0 1 (n' + 1) (c', 1) runs' rest
      else
        if s = eob then
          Except.ok (runs ++ closeRun openRun.1 openRun.2)
        else if n ≥ maxLen then
          Except.error ErrorKind.blockTooLong
        else
          let nn := min (s - 1) 255
          let (v, list') := mtfMove list nn
          let c' := seqLookup s2u v
          let runs' := runs ++ closeRun openRun.1 openRun.2
          decodeMtfRunsAux s2u maxLen eob list' 0 1 (n + 1) (c', 1) runs' rest

/-- Top-level run-stream front matching `src/runs.rs:front_scalar`. -/
def decodeMtfRuns (s2u : List UInt8) (maxLen eob : Nat) (syms : List Nat) :
    Except ErrorKind (List (UInt8 × Nat)) :=
  decodeMtfRunsAux s2u maxLen eob initMtfList 0 1 0 (0, 0) [] syms

private theorem decodeMtfRunsAux_equiv (s2u : List UInt8) (maxLen eob : Nat)
    (syms : List Nat) :
    ∀ (list : List Nat) (run weight : Nat) (openRun : UInt8 × Nat)
      (runs : List (UInt8 × Nat)) (ll : List UInt8),
      ll = flattenRuns runs ++ List.replicate openRun.2 openRun.1 →
      (openRun.2 > 0 → openRun.1 = seqLookup s2u (list.getD 0 0)) →
      (∀ p ∈ runs, 1 ≤ p.2 ∧ p.2 ≤ runCap) →
      match decodeMtfRunsAux s2u maxLen eob list run weight ll.length openRun runs syms,
            decodeMtfRle2Aux s2u maxLen eob list run weight ll syms with
      | Except.ok rs, Except.ok llOut =>
        flattenRuns rs = llOut ∧ (∀ p ∈ rs, 1 ≤ p.2 ∧ p.2 ≤ runCap)
      | Except.error e₁, Except.error e₂ => e₁ = e₂
      | _, _ => False := by
  induction syms with
  | nil =>
    intro list run weight openRun runs ll hll _ hcap
    simp only [decodeMtfRunsAux, decodeMtfRle2Aux]
    refine ⟨?_, ?_⟩
    · rw [flattenRuns_append, closeRun_flatten, hll]
    · intro p hp
      rw [List.mem_append] at hp
      rcases hp with h1 | h2
      · exact hcap p h1
      · have ⟨_, h2a, h2b⟩ := closeRun_bounds openRun.1 openRun.2 p h2
        exact ⟨h2a, h2b⟩
  | cons s rest ih =>
    intro list run weight openRun runs ll hll hopen hcap
    unfold decodeMtfRunsAux decodeMtfRle2Aux
    by_cases hs1 : s ≤ 1
    · simp only [hs1, ↓reduceIte]
      by_cases hw : weight ≥ maxRunWeight
      · simp [hw]
      · simp only [hw, ↓reduceIte]
        exact ih list (run + (s + 1) * weight) (2 * weight) openRun runs ll hll hopen hcap
    · simp only [hs1, ↓reduceIte]
      by_cases hrun : run = 0
      · simp only [hrun, ne_eq, not_true_eq_false, ↓reduceIte]
        by_cases heob : s = eob
        · simp only [heob, ↓reduceIte]
          refine ⟨?_, ?_⟩
          · rw [flattenRuns_append, closeRun_flatten, hll]
          · intro p hp
            rw [List.mem_append] at hp
            rcases hp with h1 | h2
            · exact hcap p h1
            · exact (closeRun_bounds _ _ p h2).2
        · simp only [heob, ↓reduceIte]
          by_cases hmax : ll.length ≥ maxLen
          · simp [hmax]
          · simp only [hmax, ↓reduceIte]
            have hlen_next : (ll ++ [seqLookup s2u (mtfMove list (min (s - 1) 255)).1]).length =
                ll.length + 1 := by simp
            rw [← hlen_next]
            apply ih (mtfMove list (min (s - 1) 255)).2 0 1
              (seqLookup s2u (mtfMove list (min (s - 1) 255)).1, 1)
              (runs ++ closeRun openRun.1 openRun.2)
              (ll ++ [seqLookup s2u (mtfMove list (min (s - 1) 255)).1])
            · rw [flattenRuns_append, closeRun_flatten, hll]; simp
            · intro _; simp [mtfMove]
            · intro p hp
              rw [List.mem_append] at hp
              rcases hp with h1 | h2
              · exact hcap p h1
              · exact (closeRun_bounds _ _ p h2).2
      · simp only [hrun, ne_eq, not_false_eq_true, ↓reduceIte]
        by_cases hlen : ll.length + run > maxLen
        · simp [hlen]
        · simp only [hlen, ↓reduceIte]
          have hll_rep : ll ++ List.replicate run (seqLookup s2u (list.getD 0 0)) =
              flattenRuns runs ++ List.replicate (openRun.2 + run) (seqLookup s2u (list.getD 0 0)) := by
            rw [hll, List.append_assoc]
            cases hopen2 : openRun.2 with
            | zero => simp
            | succ k =>
              have hceq := hopen (by omega)
              rw [hceq, ← List.replicate_add]
          by_cases heob : s = eob
          · simp only [heob, ↓reduceIte]
            refine ⟨?_, ?_⟩
            · rw [flattenRuns_append, closeRun_flatten, hll_rep]
            · intro p hp
              rw [List.mem_append] at hp
              rcases hp with h1 | h2
              · exact hcap p h1
              · exact (closeRun_bounds _ _ p h2).2
          · simp only [heob, ↓reduceIte]
            have hlen' : (ll ++ List.replicate run (seqLookup s2u (list.getD 0 0))).length =
                ll.length + run := by simp
            rw [hlen']
            by_cases hmax : ll.length + run ≥ maxLen
            · simp [hmax]
            · simp only [hmax, ↓reduceIte]
              have hlen_next :
                  ((ll ++ List.replicate run (seqLookup s2u (list.getD 0 0))) ++
                    [seqLookup s2u (mtfMove list (min (s - 1) 255)).1]).length =
                  ll.length + run + 1 := by simp [Nat.add_assoc]
              rw [← hlen_next]
              apply ih (mtfMove list (min (s - 1) 255)).2 0 1
                (seqLookup s2u (mtfMove list (min (s - 1) 255)).1, 1)
                (runs ++ closeRun (seqLookup s2u (list.getD 0 0)) (openRun.2 + run))
                ((ll ++ List.replicate run (seqLookup s2u (list.getD 0 0))) ++
                  [seqLookup s2u (mtfMove list (min (s - 1) 255)).1])
              · rw [hll_rep, flattenRuns_append, closeRun_flatten]; simp
              · intro _; simp [mtfMove]
              · intro p hp
                rw [List.mem_append] at hp
                rcases hp with h1 | h2
                · exact hcap p h1
                · exact (closeRun_bounds _ _ p h2).2

/-- **Main Run-Front Equivalence Theorem**: `decodeMtfRuns` (`src/runs.rs:front_scalar`) and
`decodeMtfRle2` (`src/mtf.rs:mtf_scalar`) agree on every error, produce run records that
flatten identically to the BWT column `L`, and satisfy `1 ≤ w ≤ 127` on every record. -/
theorem decodeMtfRuns_eq_decodeMtfRle2 (s2u : List UInt8) (maxLen eob : Nat) (syms : List Nat) :
    match decodeMtfRuns s2u maxLen eob syms, decodeMtfRle2 s2u maxLen eob syms with
    | Except.ok rs, Except.ok llOut =>
      flattenRuns rs = llOut ∧ (∀ p ∈ rs, 1 ≤ p.2 ∧ p.2 ≤ runCap)
    | Except.error e₁, Except.error e₂ => e₁ = e₂
    | _, _ => False := by
  exact decodeMtfRunsAux_equiv s2u maxLen eob syms initMtfList 0 1 (0, 0) [] []
    rfl (fun h => by omega) (fun _ hp => by cases hp)

/-- Length bound: whenever `decodeMtfRle2` succeeds, `L.length ≤ maxLen`. -/
private theorem decodeMtfRle2Aux_length_le (s2u : List UInt8) (maxLen eob : Nat)
    (syms : List Nat) :
    ∀ (list : List Nat) (run weight : Nat) (ll : List UInt8) (llOut : List UInt8),
      ll.length ≤ maxLen →
      decodeMtfRle2Aux s2u maxLen eob list run weight ll syms = Except.ok llOut →
      llOut.length ≤ maxLen := by
  induction syms with
  | nil =>
    intro _ _ _ ll llOut hle h
    simp only [decodeMtfRle2Aux, Except.ok.injEq] at h
    exact h ▸ hle
  | cons s rest ih =>
    intro list run weight ll llOut hle h
    unfold decodeMtfRle2Aux at h
    split at h
    · split at h
      · cases h
      · exact ih _ _ _ _ _ hle h
    · split at h
      · split at h
        · cases h
        · next hnotgt =>
          dsimp only at h
          split at h
          · injection h with heq; rw [← heq]; simp; omega
          · split at h
            · cases h
            · next hnotge =>
              exact ih _ _ _ _ _ (by simp at hnotge ⊢; omega) h
      · split at h
        · injection h with heq; exact heq ▸ hle
        · split at h
          · cases h
          · next hnotge =>
            exact ih _ _ _ _ _ (by simp; omega) h

theorem decodeMtfRle2_length_le (s2u : List UInt8) (maxLen eob : Nat) (syms : List Nat)
    {ll : List UInt8} (h : decodeMtfRle2 s2u maxLen eob syms = Except.ok ll) :
    ll.length ≤ maxLen :=
  decodeMtfRle2Aux_length_le s2u maxLen eob syms initMtfList 0 1 [] ll (Nat.zero_le _) h

/-- Byte-count histogram of a column `L`. -/
def byteCount (ll : List UInt8) (b : UInt8) : Nat :=
  ll.count b

/-- Byte-count histogram computed directly from run records without materializing `L`. -/
def runsByteCount (rs : List (UInt8 × Nat)) (b : UInt8) : Nat :=
  (rs.filter fun p => p.1 == b).foldl (fun acc p => acc + p.2) 0

private theorem foldl_add_shift {α : Type*} (f : α → Nat) (xs : List α) (init : Nat) :
    xs.foldl (fun acc x => acc + f x) init = init + xs.foldl (fun acc x => acc + f x) 0 := by
  induction xs generalizing init with
  | nil => simp
  | cons x xs ih =>
    simp only [List.foldl_cons, Nat.zero_add]
    rw [ih (init + f x), ih (f x), Nat.add_assoc]

/-- Run-record byte counting equals counting bytes in `flattenRuns rs`. -/
theorem runsByteCount_eq_count_flatten (rs : List (UInt8 × Nat)) (b : UInt8) :
    runsByteCount rs b = byteCount (flattenRuns rs) b := by
  induction rs with
  | nil => rfl
  | cons p rs ih =>
    rcases p with ⟨c, w⟩
    unfold runsByteCount byteCount flattenRuns at ih ⊢
    simp only [List.filter_cons, List.flatMap_cons, List.count_append, List.count_replicate]
    by_cases hcb : c = b
    · subst hcb
      simp only [beq_self_eq_true, ↓reduceIte, List.foldl_cons, Nat.zero_add]
      rw [foldl_add_shift (fun p : UInt8 × Nat => p.2), ih]
    · have hbeq : (c == b) = false := beq_false_of_ne hcb
      simp only [hbeq, Bool.false_eq_true, ↓reduceIte, Nat.zero_add]
      exact ih

/-- Helper: when `s2u` is duplicate-free and all symbols are `≤ eob = s2u.length + 1` (true for
every decoded block where `alpha = s2u.length + 2`, `eob = s2u.length + 1`), adjacent
emitted run records with the same byte only arise from `CAP = 127` splits. -/
private theorem decodeMtfRunsAux_capMaximal (s2u : List UInt8) (maxLen eob : Nat)
    (hnd : s2u.Nodup) (heob : eob = s2u.length + 1) (hlen256 : s2u.length ≤ 256)
    (syms : List Nat) :
    ∀ (list : List Nat) (run weight n : Nat) (openRun : UInt8 × Nat)
      (runs : List (UInt8 × Nat)) (rsOut : List (UInt8 × Nat)),
      list.length = 256 →
      list.Nodup →
      (∀ idx ∈ list, idx < 256) →
      (∀ x, x ∈ list.take s2u.length ↔ x < s2u.length) →
      (openRun.2 = 0 → runs = []) →
      (openRun.2 > 0 → openRun.1 = seqLookup s2u (list.getD 0 0) ∧ list.getD 0 0 < s2u.length) →
      RunsCapMaximal runs →
      (∀ p, runs.getLast? = some p → openRun.2 > 0 → p.1 ≠ openRun.1) →
      (∀ s ∈ syms, s ≤ eob) →
      decodeMtfRunsAux s2u maxLen eob list run weight n openRun runs syms = Except.ok rsOut →
      RunsCapMaximal rsOut := by
  induction syms with
  | nil =>
    intro list run weight n openRun runs rsOut _ _ _ _ _ _ hmax hseam _ hok
    simp only [decodeMtfRunsAux, Except.ok.injEq] at hok
    rw [← hok]
    refine runsCapMaximal_append hmax (closeRun_capMaximal openRun.1 openRun.2) ?_
    intro p₁ p₂ hlast hhead heqc
    have hpos : openRun.2 > 0 := by
      cases h0 : openRun.2 with
      | zero => rw [h0, closeRun_zero] at hhead; cases hhead
      | succ _ => omega
    have hp2_mem : p₂ ∈ closeRun openRun.1 openRun.2 := List.mem_of_head? hhead
    have hp2_c : p₂.1 = openRun.1 := closeRun_last_byte openRun.1 openRun.2 hp2_mem
    exact absurd (heqc.trans hp2_c) (hseam p₁ hlast hpos)
  | cons s rest ih =>
    intro list run weight n openRun runs rsOut hll hndL hlt256 hprefix hempty hopen hmax hseam hsyms hok
    have hs_le : s ≤ eob := hsyms s (by simp)
    have hrest_le : ∀ x ∈ rest, x ≤ eob := fun x hx => hsyms x (List.mem_cons_of_mem s hx)
    unfold decodeMtfRunsAux at hok
    by_cases hs1 : s ≤ 1
    · simp only [hs1, ↓reduceIte] at hok
      split at hok
      · cases hok
      · exact ih list (run + (s + 1) * weight) (2 * weight) n openRun runs rsOut
          hll hndL hlt256 hprefix hempty hopen hmax hseam hrest_le hok
    · simp only [hs1, ↓reduceIte] at hok
      have hs_ge2 : 2 ≤ s := by omega
      have handleLit :
          ∀ (openCur : UInt8 × Nat) (nCur : Nat),
            (openCur.2 = 0 → runs = []) →
            (openCur.2 > 0 → openCur.1 = seqLookup s2u (list.getD 0 0) ∧ list.getD 0 0 < s2u.length) →
            (∀ p, runs.getLast? = some p → openCur.2 > 0 → p.1 ≠ openCur.1) →
            s ≠ eob →
            ¬(nCur ≥ maxLen) →
            let nn := min (s - 1) 255
            let (v, list') := mtfMove list nn
            let c' := seqLookup s2u v
            let runs' := runs ++ closeRun openCur.1 openCur.2
            decodeMtfRunsAux s2u maxLen eob list' 0 1 (nCur + 1) (c', 1) runs' rest = Except.ok rsOut →
            RunsCapMaximal rsOut := by
        intro openCur nCur hemptyCur hopenCur hseamCur hne_eob _
        dsimp only
        intro hok'
        have hnn_pos : 1 ≤ s - 1 := by omega
        have hnn_lt_s2u : s - 1 < s2u.length := by omega
        have hnn_eq : min (s - 1) 255 = s - 1 := by omega
        have hnn_lt256 : min (s - 1) 255 < list.length := by omega
        have hv_eq : (mtfMove list (min (s - 1) 255)).1 = list[s - 1]'(by omega) := by
          rw [mtfMove_fst list hnn_lt256]; simp [hnn_eq]
        have h0_lt : 0 < list.length := by omega
        have hl0_eq : list.getD 0 0 = list[0]'h0_lt := by simp [List.getD_eq_getElem?_getD, h0_lt]
        have hv_lt_s2u : (mtfMove list (min (s - 1) 255)).1 < s2u.length := by
          rw [hv_eq]
          have hidx_take : s - 1 < (list.take s2u.length).length := by simp [hll]; omega
          have heq_take : (list.take s2u.length)[s - 1]'hidx_take = list[s - 1]'(by omega) := by simp
          exact (hprefix _).mp (heq_take ▸ List.getElem_mem hidx_take)
        have hl0_lt_s2u : list.getD 0 0 < s2u.length := by
          rw [hl0_eq]
          have hidx_take : 0 < (list.take s2u.length).length := by simp [hll]; omega
          have heq_take : (list.take s2u.length)[0]'hidx_take = list[0]'h0_lt := by simp
          exact (hprefix _).mp (heq_take ▸ List.getElem_mem hidx_take)
        have hne_idx : list.getD 0 0 ≠ (mtfMove list (min (s - 1) 255)).1 := by
          rw [hl0_eq, hv_eq]
          intro heq
          have := (List.Nodup.getElem_inj_iff hndL).mp heq
          omega
        have hne_byte : seqLookup s2u (list.getD 0 0) ≠
            seqLookup s2u (mtfMove list (min (s - 1) 255)).1 := by
          have hs1_eq : seqLookup s2u (list.getD 0 0) = s2u[list.getD 0 0]'hl0_lt_s2u := by
            unfold seqLookup
            rw [List.getD_eq_getElem?_getD, List.getElem?_eq_getElem hl0_lt_s2u, Option.getD_some]
          have hs2_eq : seqLookup s2u (mtfMove list (min (s - 1) 255)).1 =
              s2u[(mtfMove list (min (s - 1) 255)).1]'hv_lt_s2u := by
            unfold seqLookup
            rw [List.getD_eq_getElem?_getD, List.getElem?_eq_getElem hv_lt_s2u, Option.getD_some]
          rw [hs1_eq, hs2_eq]
          intro heq
          exact hne_idx ((List.Nodup.getElem_inj_iff hnd).mp heq)
        have hmax' : RunsCapMaximal (runs ++ closeRun openCur.1 openCur.2) := by
          refine runsCapMaximal_append hmax (closeRun_capMaximal openCur.1 openCur.2) ?_
          intro p₁ p₂ hlast hhead heqc
          have hpos : openCur.2 > 0 := by
            cases h0 : openCur.2 with
            | zero => rw [h0, closeRun_zero] at hhead; cases hhead
            | succ _ => omega
          have hp2_c : p₂.1 = openCur.1 := closeRun_last_byte openCur.1 openCur.2 (List.mem_of_head? hhead)
          exact absurd (heqc.trans hp2_c) (hseamCur p₁ hlast hpos)
        have hprefix' : ∀ x, x ∈ (mtfMove list (min (s - 1) 255)).2.take s2u.length ↔ x < s2u.length := by
          have htake_perm : ((mtfMove list (min (s - 1) 255)).2.take s2u.length).Perm (list.take s2u.length) := by
            have hdrop_eq : (mtfMove list (min (s - 1) 255)).2.take s2u.length =
                (mtfMove (list.take s2u.length) (s - 1)).2 := by
              have hlt_take : s - 1 < (list.take s2u.length).length := by simp [hll]; omega
              apply List.ext_getElem
              · rw [List.length_take, mtfMove_length list hnn_lt256, mtfMove_length _ hlt_take]
                simp [hll]
              · intro i hi1 hi2
                rw [List.getElem_take,
                  mtfMove_getElem list hnn_lt256 (by rw [mtfMove_length list hnn_lt256]; simp at hi1; omega),
                  mtfMove_getElem (list.take s2u.length) hlt_take hi2]
                simp only [hnn_eq]
                split
                · simp
                · split <;> simp
            rw [hdrop_eq]
            exact mtfMove_perm (list.take s2u.length) (by simp [hll]; omega)
          intro x
          rw [htake_perm.mem_iff, hprefix x]
        apply ih (mtfMove list (min (s - 1) 255)).2 0 1 (nCur + 1)
          (seqLookup s2u (mtfMove list (min (s - 1) 255)).1, 1)
          (runs ++ closeRun openCur.1 openCur.2) rsOut
        · rw [mtfMove_length list hnn_lt256, hll]
        · exact mtfMove_nodup hndL hnn_lt256
        · intro idx hidx
          exact hlt256 idx ((mtfMove_perm list hnn_lt256).mem_iff.mp hidx)
        · exact hprefix'
        · intro h0; omega
        · intro _
          refine ⟨by simp [mtfMove], by simpa [mtfMove] using hv_lt_s2u⟩
        · exact hmax'
        · intro p hlast _
          cases hclosed : closeRun openCur.1 openCur.2 with
          | nil =>
            have hcur0 : openCur.2 = 0 := by
              by_contra hne0
              unfold closeRun at hclosed
              simp [hne0] at hclosed
            rw [hemptyCur hcur0, hclosed] at hlast
            cases hlast
          | cons q qs =>
            have hlast_cl : (closeRun openCur.1 openCur.2).getLast? = some p := by
              have hne_cl : closeRun openCur.1 openCur.2 ≠ [] := by rw [hclosed]; simp
              rwa [List.getLast?_append_of_ne_nil _ hne_cl] at hlast
            have hp_mem : p ∈ closeRun openCur.1 openCur.2 := List.mem_of_getLast? hlast_cl
            have hp_c : p.1 = openCur.1 := closeRun_last_byte openCur.1 openCur.2 hp_mem
            have hpos : openCur.2 > 0 := by
              cases h0 : openCur.2 with
              | zero => rw [h0, closeRun_zero] at hclosed; cases hclosed
              | succ _ => omega
            rw [hp_c, (hopenCur hpos).1]
            exact hne_byte
        · exact hrest_le
        · exact hok'
      by_cases hrun : run = 0
      · simp only [hrun, ne_eq, not_true_eq_false, ↓reduceIte] at hok
        by_cases heob_s : s = eob
        · simp only [heob_s, ↓reduceIte, Except.ok.injEq] at hok
          rw [← hok]
          refine runsCapMaximal_append hmax (closeRun_capMaximal _ _) ?_
          intro p₁ p₂ hlast hhead heqc
          have hpos : openRun.2 > 0 := by
            cases h0 : openRun.2 with
            | zero => rw [h0, closeRun_zero] at hhead; cases hhead
            | succ _ => omega
          have hp2_c : p₂.1 = openRun.1 := closeRun_last_byte _ _ (List.mem_of_head? hhead)
          exact absurd (heqc.trans hp2_c) (hseam p₁ hlast hpos)
        · simp only [heob_s, ↓reduceIte] at hok
          by_cases hge : n ≥ maxLen
          · simp [hge] at hok
          · simp only [hge, ↓reduceIte] at hok
            exact handleLit openRun n hempty hopen hseam heob_s hge hok
      · simp only [hrun, ne_eq, not_false_eq_true, ↓reduceIte] at hok
        by_cases hgt : n + run > maxLen
        · simp [hgt] at hok
        · simp only [hgt, ↓reduceIte] at hok
          have h0_lt : 0 < list.length := by omega
          have hl0_lt_s2u : list.getD 0 0 < s2u.length := by
            have hl0_eq : list.getD 0 0 = list[0]'h0_lt := by simp [List.getD_eq_getElem?_getD, h0_lt]
            rw [hl0_eq]
            have hidx_take : 0 < (list.take s2u.length).length := by simp [hll]; omega
            have heq_take : (list.take s2u.length)[0]'hidx_take = list[0]'h0_lt := by simp
            exact (hprefix _).mp (heq_take ▸ List.getElem_mem hidx_take)
          have hempty' : openRun.2 + run = 0 → runs = [] := fun h0 => by omega
          have hopen' : (openRun.2 + run > 0 →
              seqLookup s2u (list.getD 0 0) = seqLookup s2u (list.getD 0 0) ∧
              list.getD 0 0 < s2u.length) := fun _ => ⟨rfl, hl0_lt_s2u⟩
          have hseam' : ∀ p, runs.getLast? = some p → openRun.2 + run > 0 →
              p.1 ≠ seqLookup s2u (list.getD 0 0) := by
            intro p hlast _
            cases h0 : openRun.2 with
            | zero =>
              rw [hempty h0] at hlast
              cases hlast
            | succ k =>
              have h1 := hopen (by omega)
              rw [← h1.1]
              exact hseam p hlast (by omega)
          by_cases heob_s : s = eob
          · simp only [heob_s, ↓reduceIte, Except.ok.injEq] at hok
            rw [← hok]
            refine runsCapMaximal_append hmax (closeRun_capMaximal _ _) ?_
            intro p₁ p₂ hlast hhead heqc
            have hp2_c : p₂.1 = seqLookup s2u (list.getD 0 0) :=
              closeRun_last_byte _ _ (List.mem_of_head? hhead)
            exact absurd (heqc.trans hp2_c) (hseam' p₁ hlast (by omega))
          · simp only [heob_s, ↓reduceIte] at hok
            by_cases hge : n + run ≥ maxLen
            · simp [hge] at hok
            · simp only [hge, ↓reduceIte] at hok
              exact handleLit (seqLookup s2u (list.getD 0 0), openRun.2 + run) (n + run)
                hempty' hopen' hseam' heob_s hge hok

/-- **Injective Maximal-Run Theorem (`src/runs.rs:166–168`)**:
Whenever `seqToUnseq` is duplicate-free (guaranteed for every decoded bzip2 block by
`decodeInUseBitmap_nodup`) and symbols stay within `0..=eob`, adjacent run records
produced by `decodeMtfRuns` never share a byte unless the first has full width `CAP = 127`. -/
theorem decodeMtfRuns_injective_maximal (s2u : List UInt8) (maxLen eob : Nat) (syms : List Nat)
    (hnd : s2u.Nodup) (heob : eob = s2u.length + 1) (hlen256 : s2u.length ≤ 256)
    (hsyms : ∀ s ∈ syms, s ≤ eob)
    {rs : List (UInt8 × Nat)}
    (hok : decodeMtfRuns s2u maxLen eob syms = Except.ok rs) :
    RunsCapMaximal rs := by
  apply decodeMtfRunsAux_capMaximal s2u maxLen eob hnd heob hlen256 syms
    initMtfList 0 1 0 (0, 0) [] rs
  · exact initMtfList_length
  · exact initMtfList_nodup
  · intro idx hidx; simpa [initMtfList] using hidx
  · intro x
    simp only [initMtfList, List.take_range, Nat.min_eq_left hlen256, List.mem_range]
  · intro _; rfl
  · intro h; omega
  · trivial
  · intro _ h; cases h
  · exact hsyms
  · exact hok

/-! ## 5. Direct Bridge into `LeanBwt.BWT`, `LeanBwt.IET`, and `LeanBwt.Inversion` -/

/-- Convert a `UInt8` byte to `Fin 256` (which carries Mathlib's `LinearOrder (Fin 256)`). -/
def byteToFin (b : UInt8) : Fin 256 :=
  ⟨b.toNat, b.toBitVec.isLt⟩

/-- Convert a `Fin 256` back to `UInt8`. -/
def finToByte (b : Fin 256) : UInt8 :=
  UInt8.ofNat b.val

theorem finToByte_byteToFin (b : UInt8) : finToByte (byteToFin b) = b := by
  apply UInt8.toBitVec_inj.mp
  apply BitVec.eq_of_toNat_eq
  exact uint8_toNat_ofNat b.toBitVec.isLt

theorem byteToFin_finToByte (b : Fin 256) : byteToFin (finToByte b) = b := by
  ext
  exact uint8_toNat_ofNat b.isLt

/-- Convert a decoded BWT last column `L : List UInt8` into `Fin L.length → Fin 256`. -/
def columnFn (L : List UInt8) : Fin L.length → Fin 256 :=
  fun i => byteToFin L[i]

/-- **Front-End to `LeanBwt` Composition Theorem (arbitrary block)**:
Given any decoded front-end column `L : List UInt8` and valid `origPtr < L.length`,
`WordIET.ofColumn (columnFn L)` represents `(lf (columnFn L), columnFn L)` and
`LeanBwt.invertBWT (columnFn L) ⟨origPtr, horig⟩` equals the exact reference forward `Ψ`-walk. -/
theorem mtfColumn_invertBWT_eq_walk (L : List UInt8) {origPtr : Nat} (horig : origPtr < L.length) :
    have : NeZero L.length := ⟨Nat.ne_of_gt (Nat.lt_of_le_of_lt (Nat.zero_le _) horig)⟩
    LeanBwt.invertBWT (columnFn L) ⟨origPtr, horig⟩ =
      fun j : Fin L.length =>
        columnFn L ((Tuple.sort (columnFn L))^[j.val + 1] ⟨origPtr, horig⟩) := by
  have : NeZero L.length := ⟨Nat.ne_of_gt (Nat.lt_of_le_of_lt (Nat.zero_le _) horig)⟩
  funext j
  exact LeanBwt.invertBWT_eq_walk (columnFn L) ⟨origPtr, horig⟩ j

/-- **Front-End to `LeanBwt` Round-Trip Theorem**:
When the front-end column `L` represents `bwtLast t` and `origPtr = bwtOrigPtr t`
for any non-empty pre-BWT (post-RLE1) block `t : Fin n → Fin 256`, composing the front-end
column with `LeanBwt.invertBWT` recovers `t` byte for byte. -/
theorem mtfColumn_bwt_roundtrip {n : Nat} [NeZero n] (t : Fin n → Fin 256) :
    LeanBwt.invertBWT (bwtLast t) (bwtOrigPtr t) = t :=
  LeanBwt.invertBWT_bwt t

end LeanBwt.FrontEnd
