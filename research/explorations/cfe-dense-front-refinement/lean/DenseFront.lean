/-!
Formal semantics and refinement proofs for the compressed-front-end dense literal
front (`research/explorations/compressed-front-end/kern/src/dense.rs`) against
the shipped rank and open-block interfaces (`src/runs/ranks.rs`, `src/open.rs`,
`src/open/outq.rs`).

Pure core Lean 4 (4.37.1), zero Mathlib, zero `sorry`, zero custom axioms.
Every main theorem is audited with `#print axioms` at the end of this file.
-/

namespace DenseFront

-- ============================================================================
-- 0. Small core-Lean bitwise helpers (zero external deps)
-- ============================================================================

theorem nat_and_pow2_sub_one (x k : Nat) : x &&& (2 ^ k - 1) = x % 2 ^ k :=
  Nat.and_two_pow_sub_one_eq_mod x k

theorem nat_and_mul_pow2 (x m k : Nat) : x &&& (m * 2 ^ k) = ((x / 2 ^ k) &&& m) * 2 ^ k := by
  have hm : m * 2 ^ k = m <<< k := by simp [Nat.shiftLeft_eq]
  rw [hm]
  apply Nat.eq_of_testBit_eq
  intro i
  simp only [Nat.testBit_and, Nat.testBit_shiftLeft]
  by_cases hi : i < k
  · have hfalse : (decide (k ≤ i)) = false := by simp; omega
    have hmul : (((x / 2 ^ k) &&& m) * 2 ^ k).testBit i = false := by
      have : ((x / 2 ^ k) &&& m) * 2 ^ k = ((x / 2 ^ k) &&& m) <<< k := by simp [Nat.shiftLeft_eq]
      rw [this, Nat.testBit_shiftLeft, hfalse]; simp
    simp [hfalse, hmul]
  · have hge : k ≤ i := by omega
    have htrue : (decide (k ≤ i)) = true := by simp [hge]
    have hmul : (((x / 2 ^ k) &&& m) * 2 ^ k).testBit i =
        ((x / 2 ^ k) &&& m).testBit (i - k) := by
      have : ((x / 2 ^ k) &&& m) * 2 ^ k = ((x / 2 ^ k) &&& m) <<< k := by simp [Nat.shiftLeft_eq]
      rw [this, Nat.testBit_shiftLeft, htrue]; simp
    rw [hmul, Nat.testBit_and, htrue]
    have hdiv : (x / 2 ^ k).testBit (i - k) = x.testBit i := by
      rw [← Nat.shiftRight_eq_div_pow, Nat.testBit_shiftRight]
      congr 1; omega
    simp [hdiv]

theorem nat_or_eq_add_of_and_eq_zero (a b : Nat) (h : a &&& b = 0) : a ||| b = a + b := by
  have haux : ∀ n : Nat, ∀ a b : Nat, a < 2 ^ n → a &&& b = 0 → a ||| b = a + b := by
    intro n
    induction n with
    | zero =>
      intro a b ha _
      have : a = 0 := by omega
      subst this; simp
    | succ n ih =>
      intro a b ha hab
      have hdiv_and : (a / 2) &&& (b / 2) = 0 := by
        apply Nat.eq_of_testBit_eq
        intro i
        have hi : (a &&& b).testBit (i + 1) = false := by rw [hab]; simp
        rw [Nat.testBit_and] at hi ⊢
        rw [show a / 2 = a >>> 1 by simp [Nat.shiftRight_eq_div_pow],
            show b / 2 = b >>> 1 by simp [Nat.shiftRight_eq_div_pow],
            Nat.testBit_shiftRight, Nat.testBit_shiftRight]
        simpa [Nat.add_comm] using hi
      have ha' : a / 2 < 2 ^ n := by rw [Nat.pow_succ] at ha; omega
      have hih := ih (a / 2) (b / 2) ha' hdiv_and
      have hor_div : (a ||| b) / 2 = (a / 2) ||| (b / 2) := by
        apply Nat.eq_of_testBit_eq
        intro i
        rw [show (a ||| b) / 2 = (a ||| b) >>> 1 by simp [Nat.shiftRight_eq_div_pow],
            Nat.testBit_shiftRight, Nat.testBit_or, Nat.testBit_or,
            show a / 2 = a >>> 1 by simp [Nat.shiftRight_eq_div_pow],
            show b / 2 = b >>> 1 by simp [Nat.shiftRight_eq_div_pow],
            Nat.testBit_shiftRight, Nat.testBit_shiftRight]
      have h_or0 : (a ||| b).testBit 0 = (a.testBit 0 || b.testBit 0) := Nat.testBit_or a b 0
      have h_and0 : (a.testBit 0 && b.testBit 0) = false := by
        have := congrArg (fun x => x.testBit 0) hab
        simpa [Nat.testBit_and] using this
      simp only [Nat.testBit_zero] at h_or0 h_and0
      have ha2 : a % 2 < 2 := Nat.mod_lt a (by decide)
      have hb2 : b % 2 < 2 := Nat.mod_lt b (by decide)
      have hab2 : (a ||| b) % 2 < 2 := Nat.mod_lt (a ||| b) (by decide)
      have hmod_sum : (a ||| b) % 2 = a % 2 + b % 2 := by
        rcases (show a % 2 = 0 ∨ a % 2 = 1 by omega) with ha0 | ha0 <;>
        rcases (show b % 2 = 0 ∨ b % 2 = 1 by omega) with hb0 | hb0
        · have hf : decide ((a ||| b) % 2 = 1) = false := by rw [h_or0, ha0, hb0]; rfl
          have hne : (a ||| b) % 2 ≠ 1 := of_decide_eq_false hf
          omega
        · have ht : decide ((a ||| b) % 2 = 1) = true := by rw [h_or0, ha0, hb0]; rfl
          have heq1 : (a ||| b) % 2 = 1 := of_decide_eq_true ht
          omega
        · have ht : decide ((a ||| b) % 2 = 1) = true := by rw [h_or0, ha0, hb0]; rfl
          have heq1 : (a ||| b) % 2 = 1 := of_decide_eq_true ht
          omega
        · exfalso; simp [ha0, hb0] at h_and0
      have hdiva := Nat.div_add_mod a 2
      have hdivb := Nat.div_add_mod b 2
      have hdivab := Nat.div_add_mod (a ||| b) 2
      omega
  exact haux a a b (Nat.lt_two_pow_self) h

theorem nat_and_255 (x : Nat) : x &&& 0xFF = x % 256 :=
  nat_and_pow2_sub_one x 8

theorem nat_and_768 (x : Nat) : x &&& 768 = ((x / 256) % 4) * 256 := by
  have h := nat_and_mul_pow2 x 3 8
  have : 3 * 2 ^ 8 = 768 := by decide
  rw [this] at h
  have h256 : (2 : Nat) ^ 8 = 256 := by decide
  rw [h256] at h
  rw [h, nat_and_pow2_sub_one (x / 256) 2]

theorem nat_and_high24 (x : Nat) (hx : x < 2 ^ 32) : x &&& 0xFFFFFF00 = (x / 256) * 256 := by
  have h := nat_and_mul_pow2 x (2 ^ 24 - 1) 8
  have hmask : (2 ^ 24 - 1) * 2 ^ 8 = 0xFFFFFF00 := by decide
  rw [hmask] at h
  have h256 : (2 : Nat) ^ 8 = 256 := by decide
  rw [h256] at h
  rw [h, nat_and_pow2_sub_one (x / 256) 24]
  have hlt : x / 256 < 2 ^ 24 := by omega
  rw [Nat.mod_eq_of_lt hlt]

theorem nat_and_E0 (x : Nat) (hx : x < 256) : x &&& 0xE0 = (x / 32) * 32 := by
  have h := nat_and_mul_pow2 x 7 5
  have hmask : 7 * 2 ^ 5 = 0xE0 := by decide
  rw [hmask] at h
  have h32 : (2 : Nat) ^ 5 = 32 := by decide
  rw [h32] at h
  rw [h, nat_and_pow2_sub_one (x / 32) 3]
  have hlt : x / 32 < 2 ^ 3 := by omega
  rw [Nat.mod_eq_of_lt hlt]

-- ============================================================================
-- 1. Shipped layout constants (`open/outq.rs`, `runs/ranks.rs`, `dense.rs`)
-- ============================================================================

def CHUNK : Nat := 1008
def STRIDE : Nat := 1024
def LIMIT : Nat := 16
def LEAD : Nat := 15
def EPOCH : Nat := 65536
def CAP : Nat := 127
def BATCH : Nat := 2048
def CHUNKS : Nat := 1024
def DENSE_FROM : Nat := 10
def DENSE_STRIPS : Nat := 16384
def NARROW_STRIPS : Nat := EPOCH / 3 - 1
def MAX_BLOCK : Nat := 900000
def MIN_SHARE : Nat := 25
def MAX_LITERALS : Nat := 16

theorem layout_invariants :
    CHUNK + LEAD = STRIDE - 1 ∧
    CHUNK + 16 ≤ STRIDE ∧
    STRIDE = 1024 ∧
    LIMIT = 16 ∧
    EPOCH = 2 ^ 16 ∧
    NARROW_STRIPS = 21844 ∧
    DENSE_STRIPS < NARROW_STRIPS ∧
    LIMIT * (BATCH + 1) < EPOCH ∧
    MAX_BLOCK < 2 ^ 20 ∧
    (2 ^ 22 - 1) < 2 ^ 24 := by
  decide

-- ============================================================================
-- 2. `structure`: width/strip lookup tables (`near`, `both`, `next`, `most`)
-- ============================================================================

def nearTbl (idx : Nat) : Nat :=
  match idx with
  | 0 => 4 | 1 => 5 | 2 => 1 | 3 => 0
  | 4 => 6 | 5 => 7 | 6 => 1 | 7 => 0
  | 8 => 2 | 9 => 3 | 10 => 1 | _ => 0

def bothTbl (idx : Nat) : Bool :=
  match idx with
  | 0 | 1 | 4 | 5 => true
  | _ => false

def nextTbl (idx : Nat) : Nat :=
  match idx with
  | 0 => 12 | 1 => 16 | 4 => 20 | 5 => 24
  | 8 => 4  | 9 => 8  | _ => 0

/-- Clamped symbol category: `0` = RUNA, `1` = RUNB, `2` = literal. -/
def symCat (s : Nat) : Nat := min 2 s

/-- Two-symbol packed code matching `code!(k)` in `dense.rs`. -/
def symCode (s1 s2 : Nat) : Nat :=
  symCat s1 + 4 * symCat s2

/-- Exact SIMD `w` computation in `structure` (`dense.rs:724-727`). -/
def simdRawW (s1 s2 s3 s4 : Nat) : Nat :=
  let one := symCode s1 s2
  let three := symCode s3 s4
  nearTbl one + if bothTbl one then nextTbl three else 0

/-- x86 `pavgb(a, b) = (a + b + 1) / 2` used for `most` (`dense.rs:729`). -/
def pavgb (a b : Nat) : Nat := (a + b + 1) / 2

def simdMost (s5 : Nat) : Nat := pavgb (symCat s5) 29

def simdIsStrip (s1 s2 s3 s4 s5 : Nat) : Bool :=
  decide (simdRawW s1 s2 s3 s4 > simdMost s5)

def simdWidth (s1 s2 s3 s4 s5 : Nat) : Nat :=
  if simdIsStrip s1 s2 s3 s4 s5 then 0 else simdRawW s1 s2 s3 s4

/-- Reference bzip2 RLE2 run width after a literal across a 5-symbol window. -/
def refWidthAfterLit (s1 s2 s3 s4 s5 : Nat) : Nat :=
  let w0 := 1
  if s1 ≥ 2 then w0
  else
    let w1 := w0 + (1 + s1) * 1
    if s2 ≥ 2 then w1
    else
      let w2 := w1 + (1 + s2) * 2
      if s3 ≥ 2 then w2
      else
        let w3 := w2 + (1 + s3) * 4
        if s4 ≥ 2 then w3
        else
          let w4 := w3 + (1 + s4) * 8
          if s5 ≥ 2 then w4
          else w4 + (1 + s5) * 16

/-- Exhaustive machine-checked proof over all `3^5 = 243` symbol windows:
    `structure`'s branchless 3-shuffle + `pavgb` classification exactly matches
    the reference bzip2 RLE2 width for thin runs (`≤ 16`) and sets width `0` iff
    the run is a thick strip (`> 16`). -/
theorem structure_tables_exact :
    ∀ s1 : Fin 3, ∀ s2 : Fin 3, ∀ s3 : Fin 3, ∀ s4 : Fin 3, ∀ s5 : Fin 3,
      let ref := refWidthAfterLit s1.val s2.val s3.val s4.val s5.val
      simdIsStrip s1.val s2.val s3.val s4.val s5.val = decide (ref > LIMIT) ∧
      simdWidth s1.val s2.val s3.val s4.val s5.val = (if ref > LIMIT then 0 else ref) ∧
      simdWidth s1.val s2.val s3.val s4.val s5.val ≤ LIMIT := by
  decide

theorem refWidth_eq_symCat (s1 s2 s3 s4 s5 : Nat) :
    (refWidthAfterLit s1 s2 s3 s4 s5 > LIMIT ↔
     refWidthAfterLit (symCat s1) (symCat s2) (symCat s3) (symCat s4) (symCat s5) > LIMIT) ∧
    ((if refWidthAfterLit s1 s2 s3 s4 s5 > LIMIT then 0 else refWidthAfterLit s1 s2 s3 s4 s5) =
     (if refWidthAfterLit (symCat s1) (symCat s2) (symCat s3) (symCat s4) (symCat s5) > LIMIT then 0
      else refWidthAfterLit (symCat s1) (symCat s2) (symCat s3) (symCat s4) (symCat s5))) := by
  have hcat_eq : ∀ s : Nat, s < 2 → symCat s = s := fun s hs => by unfold symCat; omega
  have hcat_ge : ∀ s : Nat, s ≥ 2 → symCat s = 2 := fun s hs => by unfold symCat; omega
  by_cases h1 : s1 ≥ 2
  · rw [hcat_ge s1 h1]; simp [refWidthAfterLit, h1, LIMIT]
  · rw [hcat_eq s1 (by omega)]
    by_cases h2 : s2 ≥ 2
    · rw [hcat_ge s2 h2]; simp [refWidthAfterLit, h1, h2, LIMIT]
    · rw [hcat_eq s2 (by omega)]
      by_cases h3 : s3 ≥ 2
      · rw [hcat_ge s3 h3]; simp [refWidthAfterLit, h1, h2, h3, LIMIT]
      · rw [hcat_eq s3 (by omega)]
        by_cases h4 : s4 ≥ 2
        · rw [hcat_ge s4 h4]; simp [refWidthAfterLit, h1, h2, h3, h4, LIMIT]
        · rw [hcat_eq s4 (by omega)]
          by_cases h5 : s5 ≥ 2
          · rw [hcat_ge s5 h5]; simp [refWidthAfterLit, h1, h2, h3, h4, h5, LIMIT]
          · rw [hcat_eq s5 (by omega)]; simp

theorem structure_tables_exact_all (s1 s2 s3 s4 s5 : Nat) :
    let ref := refWidthAfterLit s1 s2 s3 s4 s5
    simdIsStrip s1 s2 s3 s4 s5 = decide (ref > LIMIT) ∧
    simdWidth s1 s2 s3 s4 s5 = (if ref > LIMIT then 0 else ref) ∧
    simdWidth s1 s2 s3 s4 s5 ≤ LIMIT := by
  have h1 : symCat s1 < 3 := by unfold symCat; omega
  have h2 : symCat s2 < 3 := by unfold symCat; omega
  have h3 : symCat s3 < 3 := by unfold symCat; omega
  have h4 : symCat s4 < 3 := by unfold symCat; omega
  have h5 : symCat s5 < 3 := by unfold symCat; omega
  have hfin := structure_tables_exact ⟨symCat s1, h1⟩ ⟨symCat s2, h2⟩ ⟨symCat s3, h3⟩
    ⟨symCat s4, h4⟩ ⟨symCat s5, h5⟩
  have hcat := refWidth_eq_symCat s1 s2 s3 s4 s5
  have hcat_idem : ∀ s, symCat (symCat s) = symCat s := fun s => by unfold symCat; omega
  have hs : simdIsStrip s1 s2 s3 s4 s5 =
      simdIsStrip (symCat s1) (symCat s2) (symCat s3) (symCat s4) (symCat s5) := by
    simp only [simdIsStrip, simdRawW, symCode, simdMost, hcat_idem]; rfl
  have hw : simdWidth s1 s2 s3 s4 s5 =
      simdWidth (symCat s1) (symCat s2) (symCat s3) (symCat s4) (symCat s5) := by
    simp only [simdWidth, hs, simdRawW, symCode, hcat_idem]; rfl
  dsimp at hfin ⊢
  refine ⟨?_, ?_, ?_⟩
  · rw [hs, hfin.1]
    by_cases hr : refWidthAfterLit s1 s2 s3 s4 s5 > LIMIT
    · simp [hr, hcat.1.mp hr]
    · have : ¬ refWidthAfterLit (symCat s1) (symCat s2) (symCat s3) (symCat s4) (symCat s5) > LIMIT :=
        fun hc => hr (hcat.1.mpr hc)
      simp [hr, this]
  · rw [hw, hfin.2.1, ← hcat.2]
  · rw [hw]; exact hfin.2.2

-- ============================================================================
-- 3. `PACK` shuffle compaction table (`dense.rs:118-137`)
-- ============================================================================

def filterIdx (m : Nat) : List Nat :=
  (List.range 8).filter (fun k => (m >>> k) &&& 1 == 1)

def packRow (m : Nat) : List Nat :=
  let kept := (filterIdx m).flatMap (fun k => [2 * k, 2 * k + 1])
  kept ++ List.replicate (16 - kept.length) 0x80

theorem length_flatMap_pair (l : List Nat) :
    (l.flatMap (fun k => [2 * k, 2 * k + 1])).length = 2 * l.length := by
  induction l with
  | nil => simp
  | cons _ tl ih => simp [ih]; omega

theorem pack_compacts_in_order (m : Nat) :
    let ks := filterIdx m
    (packRow m).length = 16 ∧
    (packRow m).take (2 * ks.length) = ks.flatMap (fun k => [2 * k, 2 * k + 1]) ∧
    (packRow m).drop (2 * ks.length) = List.replicate (16 - 2 * ks.length) 0x80 ∧
    ks.length ≤ 8 ∧
    ks.Pairwise (· < ·) := by
  dsimp only
  have hlen : (filterIdx m).length ≤ 8 := by
    unfold filterIdx
    calc ((List.range 8).filter _).length ≤ (List.range 8).length := List.length_filter_le _ _
      _ = 8 := by simp
  have hflat : ((filterIdx m).flatMap (fun k => [2 * k, 2 * k + 1])).length =
      2 * (filterIdx m).length := length_flatMap_pair (filterIdx m)
  refine ⟨?_, ?_, ?_, hlen, ?_⟩
  · unfold packRow; simp [hflat]; omega
  · unfold packRow
    rw [List.take_append_of_le_length (by omega), List.take_of_length_le (by omega)]
  · unfold packRow
    rw [List.drop_append_of_le_length (by omega)]
    rw [List.drop_eq_nil_of_le (by omega), List.nil_append, hflat]
  · unfold filterIdx
    exact List.Pairwise.filter _ (List.pairwise_lt_range)

-- ============================================================================
-- 4. `append` carry, `LEAD = 15`, `both = 0xE0FF`, and slot-32 guard proofs
-- ============================================================================

def wideByte (rank w : Nat) : Nat :=
  (w + (rank &&& 0xE0)) &&& 0xFF

def lowCarry (c wide : Nat) : Bool :=
  decide ((c &&& 0xFF) + wide ≥ 256)

def cursorNoCarry (c wide : Nat) : Nat :=
  (c &&& 0xFFFFFF00) + (((c &&& 0xFF) + wide) &&& 0xFF)

def cursorAfterCarryAdd (c wide : Nat) : Nat :=
  cursorNoCarry c wide + 256

def exitsToSlow (cAfter : Nat) : Bool :=
  decide ((cAfter &&& 768) = 0)

theorem wideByte_shallow (rank w : Nat) (hr : rank < 32) (hw : w ≤ LIMIT) :
    wideByte rank w = w := by
  unfold wideByte LIMIT at *
  rw [nat_and_E0 rank (by omega), nat_and_255]
  omega

theorem wideByte_deep_bounds (rank w : Nat) (hr1 : 32 ≤ rank) (hr2 : rank < 256) (hw : w ≤ LIMIT) :
    32 ≤ wideByte rank w ∧ wideByte rank w ≤ 240 := by
  unfold wideByte LIMIT at *
  rw [nat_and_E0 rank hr2, nat_and_255]
  omega

theorem append_shallow_cursor_exact (id place w : Nat)
    (hid : id < CHUNKS) (hp : place ≤ CHUNK) (hw : w ≤ LIMIT) :
    let c := id * STRIDE + LEAD + place
    place + 16 ≤ STRIDE ∧
    (if lowCarry c w then
       exitsToSlow (cursorAfterCarryAdd c w) = decide (place + w > CHUNK) ∧
       (exitsToSlow (cursorAfterCarryAdd c w) = false →
          cursorAfterCarryAdd c w = c + w ∧
          (cursorAfterCarryAdd c w) / STRIDE = id)
     else
       place + w ≤ CHUNK ∧
       cursorNoCarry c w = c + w ∧
       (cursorNoCarry c w) / STRIDE = id) := by
  have hstore : place + 16 ≤ STRIDE := by unfold CHUNK STRIDE at *; omega
  refine ⟨hstore, ?_⟩
  unfold lowCarry cursorAfterCarryAdd cursorNoCarry exitsToSlow CHUNKS CHUNK STRIDE LEAD LIMIT at *
  have hc_lt : id * 1024 + 15 + place < 2 ^ 32 := by omega
  rw [nat_and_255, nat_and_high24 _ hc_lt]
  by_cases hcarry : (id * 1024 + 15 + place) % 256 + w ≥ 256
  · simp only [hcarry, decide_true, ↓reduceIte]
    have hsum : ((id * 1024 + 15 + place) % 256 + w) &&& 0xFF =
        (id * 1024 + 15 + place) % 256 + w - 256 := by
      rw [nat_and_255]; omega
    rw [hsum]
    have heq : (id * 1024 + 15 + place) / 256 * 256 +
        ((id * 1024 + 15 + place) % 256 + w - 256) + 256 =
        id * 1024 + 15 + place + w := by omega
    rw [heq, nat_and_768]
    constructor
    · by_cases hover : place + w > 1008
      · have hzero : (id * 1024 + 15 + place + w) / 256 % 4 = 0 := by
          have hge1024 : 1024 ≤ 15 + place + w := by omega
          have hr : 15 + place + w - 1024 < 256 := by omega
          have hmul : 256 * ((id + 1) * 4) = id * 1024 + 1024 := by
            rw [Nat.add_mul, Nat.one_mul, Nat.mul_add]
            have h1 : 256 * (id * 4) = id * 1024 := by
              rw [Nat.mul_comm id 4, ← Nat.mul_assoc, show 256 * 4 = 1024 by decide, Nat.mul_comm]
            rw [h1]
          have hsplit : id * 1024 + 15 + place + w = id * 1024 + (15 + place + w) := by
            rw [Nat.add_assoc, Nat.add_assoc, Nat.add_assoc]
          have hsub : 15 + place + w = (15 + place + w - 1024) + 1024 :=
            (Nat.sub_add_cancel hge1024).symm
          have heq2 : id * 1024 + 15 + place + w = (15 + place + w - 1024) + 256 * ((id + 1) * 4) := by
            rw [hmul, hsplit, hsub]
            rw [Nat.add_left_comm (id * 1024), Nat.add_assoc, Nat.add_sub_cancel]
          have hres : ((15 + place + w - 1024) + 256 * ((id + 1) * 4)) / 256 = (id + 1) * 4 := by
            rw [Nat.add_mul_div_left _ _ (by decide : 0 < 256), Nat.div_eq_of_lt hr, Nat.zero_add]
          rw [heq2, hres, Nat.mul_mod_left]
        simp only [hzero, Nat.zero_mul, decide_true, hover]
      · have hnz : (id * 1024 + 15 + place + w) / 256 % 4 ≠ 0 := by
          have hlo : 15 ≤ 15 + place + w := by omega
          have hhi : 15 + place + w < 1024 := by omega
          omega
        have hnz2 : (id * 1024 + 15 + place + w) / 256 % 4 * 256 ≠ 0 := by omega
        simp only [hover, decide_false, hnz2]
    · intro hnot
      have hover : ¬ (place + w > 1008) := by
        intro ho
        have hzero : (id * 1024 + 15 + place + w) / 256 % 4 = 0 := by omega
        rw [hzero] at hnot
        simp at hnot
      omega
  · simp only [hcarry, decide_false, Bool.false_eq_true, ↓reduceIte]
    have hsum : ((id * 1024 + 15 + place) % 256 + w) &&& 0xFF =
        (id * 1024 + 15 + place) % 256 + w := by
      rw [nat_and_255]; omega
    rw [hsum]
    omega

theorem append_deep_slot32_always_exits (rank w : Nat)
    (hr1 : 32 ≤ rank) (hr2 : rank < 256) (hw : w ≤ LIMIT) :
    let slot32 := STRIDE - 1
    let wide := wideByte rank w
    lowCarry slot32 wide = true ∧
    exitsToSlow (cursorAfterCarryAdd slot32 wide) = true := by
  have ⟨hlo, hhi⟩ := wideByte_deep_bounds rank w hr1 hr2 hw
  dsimp only
  unfold lowCarry exitsToSlow cursorAfterCarryAdd cursorNoCarry STRIDE
  have hlt : 1023 < 2 ^ 32 := by decide
  change decide ((1023 &&& 0xFF) + wideByte rank w ≥ 256) = true ∧
    decide (((1023 &&& 0xFFFFFF00) + (((1023 &&& 0xFF) + wideByte rank w) &&& 0xFF) + 256) &&& 768 = 0) = true
  rw [nat_and_255 1023, nat_and_high24 1023 hlt]
  have hmod : 1023 % 256 = 255 := by decide
  rw [hmod]
  constructor
  · simp only [decide_eq_true_eq]; omega
  · rw [nat_and_255, nat_and_768]
    simp only [decide_eq_true_eq]; omega

-- ============================================================================
-- 5. `p` register MTF permutation update (including signed `vpcmpgtb`)
-- ============================================================================

def toI8 (b : Nat) : Int :=
  if b < 128 then (b : Int) else (b : Int) - 256

def simdPLane (pVal rank : Nat) : Nat :=
  let eq := pVal == rank
  let gt := decide (toI8 rank > toI8 pVal)
  let p1 := if eq then 0 else if gt then pVal + 1 else pVal
  if rank < 32 then p1
  else
    let neg := decide ((0 : Int) > toI8 rank)
    let p2 := if neg then p1 + 1 else p1
    if p2 == 32 then 0 else p2

def refPLane (pVal rank : Nat) : Nat :=
  if rank < 32 then
    if pVal == rank then 0
    else if pVal < rank then pVal + 1
    else pVal
  else
    if pVal == 31 then 0 else pVal + 1

/-- Universal proof over all `pVal < 32` and `rank < 256` that signed `vpcmpgtb`
    + deep-rank negative-byte correction matches exact MTF update. -/
theorem simd_p_refines_mtf (pVal : Fin 32) (rank : Fin 256) :
    simdPLane pVal.val rank.val = refPLane pVal.val rank.val := by
  unfold simdPLane refPLane toI8
  have hp : pVal.val < 32 := pVal.isLt
  have hr : rank.val < 256 := rank.isLt
  by_cases h32 : rank.val < 32
  · have hpi : pVal.val < 128 := by omega
    have hri : rank.val < 128 := by omega
    simp only [h32, hpi, hri, ↓reduceIte]
    by_cases heq : pVal.val = rank.val
    · simp [heq]
    · by_cases hlt : pVal.val < rank.val <;> simp [heq, hlt] <;> omega
  · by_cases h128 : rank.val < 128
    · have hpi : pVal.val < 128 := by omega
      have hne : pVal.val ≠ rank.val := by omega
      have hgt : (rank.val : Int) > (pVal.val : Int) := by omega
      have hnotneg : ¬ ((0 : Int) > (rank.val : Int)) := by omega
      simp [h32, h128, hpi, hne, hgt, hnotneg]
    · have hpi : pVal.val < 128 := by omega
      have hne : pVal.val ≠ rank.val := by omega
      have hnotgt : ¬ ((rank.val : Int) - 256 > (pVal.val : Int)) := by omega
      have hneg : (0 : Int) > (rank.val : Int) - 256 := by omega
      simp [h32, h128, hpi, hne, hnotgt, hneg]

theorem refPLane_bijection_fin32 (rank : Fin 256) :
    (∀ pVal : Fin 32, refPLane pVal.val rank.val < 32) ∧
    (∀ a b : Fin 32, refPLane a.val rank.val = refPLane b.val rank.val → a = b) := by
  constructor
  · intro pVal
    have hp := pVal.isLt
    unfold refPLane
    by_cases hr : rank.val < 32
    · simp only [hr, ↓reduceIte]
      by_cases h1 : pVal.val = rank.val
      · simp [h1]
      · by_cases h2 : pVal.val < rank.val <;> simp [h1, h2] <;> omega
    · simp only [hr, ↓reduceIte]
      by_cases h31 : pVal.val = 31 <;> simp [h31] <;> omega
  · intro a b hab
    apply Fin.ext
    have ha := a.isLt
    have hb := b.isLt
    unfold refPLane at hab
    by_cases hr : rank.val < 32 <;> simp only [hr, ↓reduceIte] at hab
    · by_cases ha1 : a.val = rank.val <;> by_cases hb1 : b.val = rank.val <;>
        by_cases ha2 : a.val < rank.val <;> by_cases hb2 : b.val < rank.val <;>
        simp [ha1, hb1, ha2, hb2] at hab <;> omega
    · by_cases ha31 : a.val = 31 <;> by_cases hb31 : b.val = 31 <;>
        simp [ha31, hb31] at hab <;> omega

-- ============================================================================
-- 6. `strip!` bijective binary RLE2 width formula (`dense.rs:1082`)
-- ============================================================================

def rle2Extra : List Bool → Nat
  | [] => 0
  | d :: ds => (if d then 2 else 1) + 2 * rle2Extra ds

def runbMask : List Bool → Nat
  | [] => 0
  | d :: ds => (if d then 1 else 0) + 2 * runbMask ds

theorem rle2Extra_eq_pow_sub_one_add_mask (ds : List Bool) :
    rle2Extra ds = (2 ^ ds.length - 1) + runbMask ds := by
  induction ds with
  | nil => simp [rle2Extra, runbMask]
  | cons d tl ih =>
    simp only [rle2Extra, runbMask, List.length_cons, Nat.pow_succ]
    have hpos : 1 ≤ 2 ^ tl.length := Nat.one_le_pow _ _ (by decide)
    cases d <;> simp [ih] <;> omega

theorem strip_width_formula (ds : List Bool) :
    1 + rle2Extra ds = 2 ^ ds.length + runbMask ds := by
  rw [rle2Extra_eq_pow_sub_one_add_mask]
  have hpos : 1 ≤ 2 ^ ds.length := Nat.one_le_pow _ _ (by decide)
  omega

theorem runbMask_lt_pow (ds : List Bool) : runbMask ds < 2 ^ ds.length := by
  induction ds with
  | nil => simp [runbMask]
  | cons d tl ih =>
    simp only [runbMask, List.length_cons, Nat.pow_succ]
    cases d <;> simp <;> omega

theorem strip_width_eq_or (ds : List Bool) :
    1 + rle2Extra ds = (1 <<< ds.length) ||| runbMask ds := by
  rw [strip_width_formula, Nat.shiftLeft_eq, Nat.one_mul]
  have hlt := runbMask_lt_pow ds
  have hdisj : 2 ^ ds.length &&& runbMask ds = 0 := by
    have := nat_and_mul_pow2 (runbMask ds) 1 ds.length
    rw [Nat.one_mul] at this
    rw [Nat.and_comm, this, Nat.div_eq_of_lt hlt]
    simp
  rw [nat_or_eq_add_of_and_eq_zero _ _ hdisj]

theorem strip_width_fits_24bits (ds : List Bool) (hk : ds.length ≤ 21) :
    1 + rle2Extra ds < 2 ^ 24 := by
  rw [strip_width_formula]
  have hlt := runbMask_lt_pow ds
  have hpow : 2 ^ ds.length ≤ 2 ^ 21 := Nat.pow_le_pow_right (by decide) hk
  omega

theorem strip_k_gt_21_exceeds_max_block (ds : List Bool) (hk : ds.length ≥ 22) :
    1 + rle2Extra ds > MAX_BLOCK := by
  rw [strip_width_formula]
  have hpow : 2 ^ 22 ≤ 2 ^ ds.length := Nat.pow_le_pow_right (by decide) hk
  unfold MAX_BLOCK
  omega

-- ============================================================================
-- 7. `lift` and epoch-crossing arithmetic (`dense.rs:390, 395-397, 1181-1189`)
-- ============================================================================

def u32Add (a b : Nat) : Nat := (a + b) % 2 ^ 32
def u32Sub (a b : Nat) : Nat := (a + 2 ^ 32 - b % 2 ^ 32) % 2 ^ 32

def stripRawFrom (m m_s rows_s : Nat) : Nat :=
  let lead := (m / EPOCH) * EPOCH + 1
  let last := if m_s = m ∧ m % EPOCH = 0 then 2 ^ 32 - 1 else (m_s - 1) % EPOCH
  u32Add last (rows_s + lead)

def stripAfterLift (raw m m1 rows_s : Nat) : Nat :=
  if m1 / EPOCH ≠ m / EPOCH then
    if u32Sub raw rows_s < m then raw + EPOCH else raw
  else
    raw

theorem strip_lift_exact (m m_s m1 rows_s : Nat)
    (h_lo : m ≤ m_s) (h_hi : m_s ≤ m1)
    (h_span : m1 - m < EPOCH)
    (h_max : m1 + rows_s ≤ MAX_BLOCK) :
    stripAfterLift (stripRawFrom m m_s rows_s) m m1 rows_s = m_s + rows_s := by
  unfold stripAfterLift stripRawFrom u32Add u32Sub EPOCH MAX_BLOCK at *
  by_cases h_ms0 : m_s = m ∧ m % 65536 = 0
  · rcases h_ms0 with ⟨hms_eq, hm_mod⟩
    have hnocross : m1 / 65536 = m / 65536 := by omega
    simp only [hms_eq, hm_mod, and_self, ↓reduceIte, hnocross, ne_eq, not_true_eq_false]
    have hraw : (2 ^ 32 - 1 + (rows_s + (m / 65536 * 65536 + 1))) % 2 ^ 32 = m + rows_s := by
      omega
    exact hraw
  · simp only [h_ms0, ↓reduceIte]
    have hraw : ((m_s - 1) % 65536 + (rows_s + (m / 65536 * 65536 + 1))) % 2 ^ 32 =
        (m_s - 1) % 65536 + 1 + m / 65536 * 65536 + rows_s := by
      omega
    rw [hraw]
    have hsub : ((m_s - 1) % 65536 + 1 + m / 65536 * 65536 + rows_s + 2 ^ 32 - rows_s % 2 ^ 32) % 2 ^ 32 =
        (m_s - 1) % 65536 + 1 + m / 65536 * 65536 := by
      omega
    rw [hsub]
    by_cases hcross : m1 / 65536 ≠ m / 65536
    · rw [ite_eq_left hcross]
      by_cases h_after : m_s > (m / 65536 + 1) * 65536
      · have hlt : (m_s - 1) % 65536 + 1 + m / 65536 * 65536 < m := by omega
        rw [ite_eq_left hlt]; omega
      · have hge : ¬ ((m_s - 1) % 65536 + 1 + m / 65536 * 65536 < m) := by omega
        rw [ite_eq_right hge]; omega
    · rw [ite_eq_right hcross]; omega

-- ============================================================================
-- 8. `cut` backward-walk invariant (`dense.rs:1194-1205`)
-- ============================================================================

def cutWalkStep (state : (Nat → Nat) × Nat) (entry : Nat × Nat) : (Nat → Nat) × Nat :=
  let (row, over) := state
  let (a, w) := entry
  let take := min w over
  (fun b => if b = a then row b - take else row b, over - take)

theorem cutWalk_spec (entries : List (Nat × Nat)) (row : Nat → Nat) (over : Nat)
    (h_avail : ∀ a, ((entries.filter (fun p => p.1 == a)).map (fun p => p.2)).sum ≤ row a) :
    let res := entries.foldl cutWalkStep (row, over)
    res.2 = over - (entries.map (fun p => p.2)).sum ∧
    ∀ a, res.1 a ≤ row a := by
  induction entries generalizing row over with
  | nil => simp
  | cons hd tl ih =>
    rcases hd with ⟨a0, w0⟩
    simp only [List.foldl_cons, List.map_cons, List.sum_cons, cutWalkStep]
    have h_next_avail : ∀ a,
        ((tl.filter (fun p => p.1 == a)).map (fun p => p.2)).sum ≤
        (if a = a0 then row a - min w0 over else row a) := by
      intro a
      have ha := h_avail a
      by_cases heq : a = a0
      · subst heq
        simp only [List.filter_cons, beq_self_eq_true, ↓reduceIte, List.map_cons, List.sum_cons] at ha ⊢
        omega
      · have hne : (a0 == a) = false := by
          simp only [beq_eq_false_iff_ne]; exact fun h => heq h.symm
        simp only [List.filter_cons, hne, Bool.false_eq_true, ↓reduceIte, heq] at ha ⊢
        exact ha
    have ⟨h_over, h_le⟩ := ih (fun b => if b = a0 then row b - min w0 over else row b)
      (over - min w0 over) h_next_avail
    refine ⟨?_, ?_⟩
    · rw [h_over]; omega
    · intro a
      have := h_le a
      by_cases heq : a = a0
      · subst heq; simp at this; omega
      · simp [heq] at this; exact this

theorem cutWalk_drops_exact_total (entries : List (Nat × Nat)) (row : Nat → Nat) (over : Nat)
    (h_le : over ≤ (entries.map (fun p => p.2)).sum)
    (h_avail : ∀ a, ((entries.filter (fun p => p.1 == a)).map (fun p => p.2)).sum ≤ row a) :
    (entries.foldl cutWalkStep (row, over)).2 = 0 := by
  have ⟨h_over, _⟩ := cutWalk_spec entries row over h_avail
  omega

-- ============================================================================
-- 9. `OpenCells::cap` vs `dense`'s `class(r)` & `more_records` bound
-- ============================================================================

def lazyCountsAdmit (r n : Nat) : Bool :=
  decide (r * 20 < n * 3) && decide (r * 64 ≥ n)

def shippedCapClass (r n p : Nat) : Nat :=
  if n = 0 ∨ n > MAX_BLOCK ∨ p ≥ n then 0
  else if lazyCountsAdmit r n then
    if r * 10 < n then 1 else 2
  else if r * 64 ≥ n ∧ r * 100 < n * 21 then 2
  else 0

def denseClass (r n : Nat) : Nat :=
  (if r * 64 ≥ n then 1 else 0) +
  (if r * 10 ≥ n then 1 else 0) +
  (if r * 100 ≥ n * 21 then 1 else 0)

theorem denseClass_eq_shippedCapClass (r n p : Nat)
    (hn0 : 0 < n) (hn1 : n ≤ MAX_BLOCK) (hp : p < n) :
    (match denseClass r n with | 1 => 1 | 2 => 2 | _ => 0) = shippedCapClass r n p := by
  unfold denseClass shippedCapClass lazyCountsAdmit
  have hnotbad : ¬ (n = 0 ∨ n > MAX_BLOCK ∨ p ≥ n) := by omega
  simp only [hnotbad, ↓reduceIte]
  by_cases h64 : r * 64 ≥ n <;> by_cases h10 : r * 10 ≥ n <;>
    by_cases h20 : r * 20 < n * 3 <;> by_cases h21 : r * 100 ≥ n * 21
  all_goals simp [h64, h10, h20, h21] <;> omega

theorem denseClass_monotone (r1 r2 n : Nat) (h : r1 ≤ r2) :
    denseClass r1 n ≤ denseClass r2 n := by
  unfold denseClass
  have h1 : r1 * 64 ≤ r2 * 64 := Nat.mul_le_mul_right 64 h
  have h2 : r1 * 10 ≤ r2 * 10 := Nat.mul_le_mul_right 10 h
  have h3 : r1 * 100 ≤ r2 * 100 := Nat.mul_le_mul_right 100 h
  split <;> split <;> split <;> split <;> split <;> split <;> omega

theorem denseClass_sandwich (lo r hi n : Nat)
    (h1 : lo ≤ r) (h2 : r ≤ hi) (heq : denseClass lo n = denseClass hi n) :
    denseClass r n = denseClass lo n := by
  have hm1 := denseClass_monotone lo r n h1
  have hm2 := denseClass_monotone r hi n h2
  omega

def extraRecords (ws : List Nat) : Nat :=
  (ws.map (fun w => (w + CAP - 1) / CAP - 1)).sum

theorem extraRecords_le_sum_div_cap (ws : List Nat) (hpos : ∀ w ∈ ws, w ≥ 1) :
    extraRecords ws ≤ ws.sum / CAP := by
  induction ws with
  | nil => simp [extraRecords]
  | cons w tl ih =>
    have hw : w ≥ 1 := hpos w (by simp)
    have htl : ∀ x ∈ tl, x ≥ 1 := fun x hx => hpos x (by simp [hx])
    have ih' := ih htl
    simp only [extraRecords, List.map_cons, List.sum_cons] at ih' ⊢
    unfold CAP at ih' ⊢
    omega

theorem more_records_sound (ws : List Nat) (n m : Nat)
    (hpos : ∀ w ∈ ws, w ≥ 1)
    (hsum : ws.sum ≤ n - m + 1) :
    extraRecords ws ≤ (n - m + 1) / CAP := by
  have h1 := extraRecords_le_sum_div_cap ws hpos
  have h2 : ws.sum / CAP ≤ (n - m + 1) / CAP := Nat.div_le_div_right hsum
  omega

-- ============================================================================
-- 10. `counted` vs `strip_runs` / `many` soundness & `OutQ16` epoch round-trip
-- ============================================================================

theorem many_implies_over_narrow_and_dense (strips : Nat) (split opening last : Bool)
    (hmany : strips > NARROW_STRIPS + 4) :
    let longRuns := strips - if split then 1 else 0
    let counted := longRuns - (if opening then 1 else 0) - (if last then 1 else 0)
    counted > NARROW_STRIPS ∧ counted > DENSE_STRIPS := by
  unfold NARROW_STRIPS DENSE_STRIPS EPOCH at *
  cases split <;> cases opening <;> cases last <;> simp <;> omega

theorem outq_epoch_roundtrip (r : Nat) :
    ((r / EPOCH) * EPOCH) ||| (r % EPOCH) = r := by
  have hmod : r % EPOCH < EPOCH := Nat.mod_lt r (by unfold EPOCH; decide)
  have hdisj : ((r / EPOCH) * EPOCH) &&& (r % EPOCH) = 0 := by
    have := nat_and_mul_pow2 (r % EPOCH) (r / EPOCH) 16
    have he : (2 : Nat) ^ 16 = EPOCH := by unfold EPOCH; decide
    rw [he] at this
    rw [Nat.and_comm, this, show r % EPOCH / EPOCH = 0 from Nat.div_eq_of_lt hmod]
    simp
  rw [nat_or_eq_add_of_and_eq_zero _ _ hdisj]
  unfold EPOCH at *; omega

-- ============================================================================
-- 11. `save` / `back` / `release` undo-log rollback exactness (`dense.rs:804-833`)
-- ============================================================================

theorem undo_by_exact (writes : List (Nat × Nat)) (by0 : Nat → Nat) :
    let run := writes.foldl
      (fun (f, undo) (a, newC) =>
        (fun x => if x = a then newC else f x, (a, f a) :: undo))
      (by0, [])
    run.2.foldl (fun f (a, oldC) => fun x => if x = a then oldC else f x) run.1 = by0 := by
  have gen : ∀ (ws : List (Nat × Nat)) (f0 : Nat → Nat) (u0 : List (Nat × Nat)),
      let res := ws.foldl
        (fun (f, undo) (a, newC) =>
          (fun x => if x = a then newC else f x, (a, f a) :: undo))
        (f0, u0)
      res.2.foldl (fun f (a, oldC) => fun x => if x = a then oldC else f x) res.1 =
        u0.foldl (fun f (a, oldC) => fun x => if x = a then oldC else f x) f0 := by
    intro ws
    induction ws with
    | nil => intro f0 u0; rfl
    | cons hd tl ih =>
      rcases hd with ⟨a, newC⟩
      intro f0 u0
      simp only [List.foldl_cons]
      rw [ih]
      simp only [List.foldl_cons]
      congr 1
      funext x
      by_cases h : x = a
      · subst h; simp
      · simp [h]
  exact gen writes by0 []

-- ============================================================================
-- Axiom Audit (`#print axioms`)
-- ============================================================================

#print axioms layout_invariants
#print axioms structure_tables_exact
#print axioms structure_tables_exact_all
#print axioms pack_compacts_in_order
#print axioms wideByte_shallow
#print axioms wideByte_deep_bounds
#print axioms append_shallow_cursor_exact
#print axioms append_deep_slot32_always_exits
#print axioms simd_p_refines_mtf
#print axioms refPLane_bijection_fin32
#print axioms strip_width_formula
#print axioms strip_width_eq_or
#print axioms strip_width_fits_24bits
#print axioms strip_k_gt_21_exceeds_max_block
#print axioms strip_lift_exact
#print axioms cutWalk_spec
#print axioms cutWalk_drops_exact_total
#print axioms denseClass_eq_shippedCapClass
#print axioms denseClass_monotone
#print axioms denseClass_sandwich
#print axioms more_records_sound
#print axioms many_implies_over_narrow_and_dense
#print axioms outq_epoch_roundtrip
#print axioms undo_by_exact

end DenseFront
