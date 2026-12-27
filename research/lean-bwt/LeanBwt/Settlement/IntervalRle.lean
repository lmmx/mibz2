module

public import LeanBwt.Inversion
public import LeanBwt.Settlement.SwarQuartet

/-!
# Pre-Spelling Deferred Interval-Tour RLE1 Exact-Length and Dictionary Editing

Formalizes the mathematical core of `src/open/interval_rle.rs` (shipped default under
`out-scratch-flat` and consumed by `src/open/out_tail_tour/program.rs::Program::capture`
and `src/placed/contiguous.rs` for deferred exact-length placement):

1. **Canonical greedy RLE1 reference (`unrleRef`)** matching `src/rle.rs::unrle_scalar`,
   together with its indexing recurrence and quartet-free identity.
2. **Count-only replacement theorem (`countOnlyEdit_eq_unrleRef`)**:
   Under Guard A (no cyclic wrap-around / terminal unfinished quartet) and Guard B
   (`count ≠ letter` and no quartet starting at the count byte), replacing **only** each
   count byte `raw[p]` by `List.replicate raw[p].toNat raw[p - 1]` — without modifying
   the preceding 4 copies of `letter` — produces identically `unrleRef raw`, with exact
   output length `raw.length + ∑_{p} raw[p].toNat - |hits|`.
3. **Word-level in-place dictionary editing (`editWords_flatten_eq_countOnlyEdit`)**:
   Editing each return word `W_k` independently at its local hit offsets and flattening
   produces identically `countOnlyEdit` even when a quartet straddles 2, 3, or 4 words.
4. **Exhaustive word-boundary quartet classification (`boundary_quartet_classification`)**:
   Every quartet in `ws.flatten` is either strictly interior to one word `W_k` (caught by
   `swarU128HasInteriorQuartet` / `scanLongWordFlags` from `SwarQuartet.lean`) or ends
   with a trailing run `a^s` (`s ∈ {1, 2, 3, 4}`) of `W_k` followed by `a^(4 - s)` at the
   start of the remaining tour `W_{k+1} ++ …`.
5. **Single-hop lexicographic interval comparisons (`cmp2SingleHop_spec`, `cmp3SingleHop_spec`)**
   matching `interval_rle.rs:182-258` for locating `J(a, 2)` and `J(a, 3)` inside `J(a, 1)`.
6. **Guard A cyclic-seam safety & rollback restoration** (`guardA_rules_out_unfinished`,
   `rollbackDict_restores`) and **end-to-end composition with `LeanBwt.tourReadout_bwt`**.
-/

@[expose] public section

namespace LeanBwt.Settlement

/-- Diamond-free `LinearOrder UInt8` reusing Lean core's `LE`, `LT`, `Min`, `Max`, `Ord`, and
decidable comparison instances so `LeanBwt.BWT` / `tourReadout_bwt` instantiate directly on
bytes `UInt8`. -/
instance instLinearOrderUInt8 : LinearOrder UInt8 where
  le_refl a := Nat.le_refl a.toNat
  le_trans _ _ _ h1 h2 := Nat.le_trans h1 h2
  lt_iff_le_not_ge a b := by
    rw [UInt8.lt_iff_toNat_lt, UInt8.le_iff_toNat_le, UInt8.le_iff_toNat_le]; omega
  le_antisymm _ _ h1 h2 := UInt8.toNat_inj.mp (Nat.le_antisymm h1 h2)
  le_total a b := Nat.le_total a.toNat b.toNat
  toDecidableLE := inferInstance
  toDecidableEq := inferInstance
  toDecidableLT := inferInstance
  min := min
  max := max
  min_def _ _ := rfl
  max_def _ _ := rfl
  compare := compare
  compare_eq_compareOfLessAndEq _ _ := rfl

section GreedyRle1

/-- Error raised by bzip2 RLE1 decoding when a block ends with 4 identical bytes and no
5th count byte (`ErrorKind::RunUnfinished` in `src/rle.rs:36`). -/
inductive RleError
  | runUnfinished
  deriving DecidableEq, Repr

/-- Canonical greedy left-to-right RLE1 decoder matching `src/rle.rs::unrle_scalar`. -/
def unrleRef : List UInt8 → Except RleError (List UInt8)
  | [] => .ok []
  | [a] => .ok [a]
  | [a, b] => .ok [a, b]
  | [a, b, c] => .ok [a, b, c]
  | a :: b :: c :: d :: rest =>
    if a = b ∧ b = c ∧ c = d then
      match rest with
      | [] => .error .runUnfinished
      | extra :: tl =>
        (unrleRef tl).map (fun out => List.replicate (4 + extra.toNat) a ++ out)
    else
      (unrleRef (b :: c :: d :: rest)).map (a :: ·)

/-- Indexing recurrence for `unrleRef (raw.drop i)` at any offset `i < raw.length`. -/
theorem unrleRef_drop_step (raw : List UInt8) {i : ℕ} (hi : i < raw.length) :
    unrleRef (raw.drop i) =
      if hq : hasQuartetAt raw i then
        if h4 : i + 4 < raw.length then
          (unrleRef (raw.drop (i + 5))).map
            (fun out => List.replicate (4 + raw[i + 4].toNat) raw[i] ++ out)
        else
          .error .runUnfinished
      else
        (unrleRef (raw.drop (i + 1))).map (raw[i] :: ·) := by
  have hdrop_eq : ∀ k (hk : k < raw.length), raw.drop k = raw[k] :: raw.drop (k + 1) :=
    fun k hk => List.drop_eq_getElem_cons hk
  by_cases h3 : i + 3 < raw.length
  · have h0 : i < raw.length := hi
    have h1 : i + 1 < raw.length := by omega
    have h2 : i + 2 < raw.length := by omega
    have hcons : raw.drop i =
        raw[i] :: raw[i + 1] :: raw[i + 2] :: raw[i + 3] :: raw.drop (i + 4) := by
      rw [hdrop_eq i h0, hdrop_eq (i + 1) h1, hdrop_eq (i + 2) h2, hdrop_eq (i + 3) h3]
    have hcons1 : raw.drop (i + 1) =
        raw[i + 1] :: raw[i + 2] :: raw[i + 3] :: raw.drop (i + 4) := by
      rw [hdrop_eq (i + 1) h1, hdrop_eq (i + 2) h2, hdrop_eq (i + 3) h3]
    conv_lhs => rw [hcons]; unfold unrleRef
    by_cases heq : raw[i] = raw[i + 1] ∧ raw[i + 1] = raw[i + 2] ∧ raw[i + 2] = raw[i + 3]
    · have hq : hasQuartetAt raw i := ⟨h0, h1, h2, h3, heq⟩
      rw [dite_eq_left_of_eq_true (eq_true hq)]
      split_ifs with h4
      · rw [hdrop_eq (i + 4) h4]
      · have hnil : raw.drop (i + 4) = [] := List.drop_eq_nil_of_le (by omega)
        rw [hnil]
    · have hnq : ¬ hasQuartetAt raw i := by
        rintro ⟨_, _, _, _, h⟩
        exact heq h
      rw [dite_eq_right_of_eq_false (eq_false hnq), hcons1]
      split_ifs
      rfl
  · have hnq : ¬ hasQuartetAt raw i := by
      rintro ⟨_, _, _, h3', _⟩
      omega
    rw [dite_eq_right_of_eq_false (eq_false hnq)]
    have hlen : (raw.drop i).length = raw.length - i := List.length_drop
    by_cases h1 : i + 1 < raw.length
    · by_cases h2 : i + 2 < raw.length
      · have hnil3 : raw.drop (i + 3) = [] := List.drop_eq_nil_of_le (by omega)
        have hdrop3 : raw.drop i = [raw[i], raw[i + 1], raw[i + 2]] := by
          rw [hdrop_eq i hi, hdrop_eq (i + 1) h1, hdrop_eq (i + 2) h2, hnil3]
        have hdrop2 : raw.drop (i + 1) = [raw[i + 1], raw[i + 2]] := by
          rw [hdrop_eq (i + 1) h1, hdrop_eq (i + 2) h2, hnil3]
        rw [hdrop3, hdrop2]; rfl
      · have hnil2 : raw.drop (i + 2) = [] := List.drop_eq_nil_of_le (by omega)
        have hdrop2 : raw.drop i = [raw[i], raw[i + 1]] := by
          rw [hdrop_eq i hi, hdrop_eq (i + 1) h1, hnil2]
        have hdrop1 : raw.drop (i + 1) = [raw[i + 1]] := by
          rw [hdrop_eq (i + 1) h1, hnil2]
        rw [hdrop2, hdrop1]; rfl
    · have hnil1 : raw.drop (i + 1) = [] := List.drop_eq_nil_of_le (by omega)
      have hdrop1 : raw.drop i = [raw[i]] := by
        rw [hdrop_eq i hi, hnil1]
      rw [hdrop1, hnil1]; rfl

/-- Quartet-free identity: if `raw` has no 4 consecutive equal bytes, `unrleRef raw = .ok raw`. -/
theorem unrleRef_of_no_quartet (raw : List UInt8) (hno : ¬ hasAnyQuartet raw) :
    unrleRef raw = .ok raw := by
  suffices ∀ i ≤ raw.length, unrleRef (raw.drop i) = .ok (raw.drop i) by
    simpa using this 0 (Nat.zero_le _)
  intro i hi
  induction hd : raw.length - i using Nat.strong_induction_on generalizing i with
  | _ d ih =>
    by_cases hlt : i < raw.length
    · rw [unrleRef_drop_step raw hlt]
      have hnq : ¬ hasQuartetAt raw i := fun hq => hno ⟨i, hq⟩
      rw [dite_eq_right_of_eq_false (eq_false hnq)]
      rw [ih (raw.length - (i + 1)) (by omega) (i + 1) (by omega) rfl]
      simp only [Except.map, List.drop_eq_getElem_cons hlt]
    · have hnil : raw.drop i = [] := List.drop_eq_nil_of_le (by omega)
      rw [hnil]; rfl

end GreedyRle1

section CountOnlyEdit

/-- Pure functional specification of count-only editing (`src/open/interval_rle.rs:671-740`):
walks `raw[i..]`, leaving every non-hit byte unchanged and replacing each hit count byte
`raw[p]` by `List.replicate raw[p].toNat (raw.getD (p - 1) 0)`. -/
def countOnlyEditAt (raw : List UInt8) (isCount : ℕ → Bool) (i : ℕ) : List UInt8 :=
  if h : i < raw.length then
    let piece :=
      if isCount i then
        List.replicate raw[i].toNat (raw.getD (i - 1) 0)
      else
        [raw[i]]
    piece ++ countOnlyEditAt raw isCount (i + 1)
  else
    []
termination_by raw.length - i

/-- Count-only edit of an entire byte stream `raw`. -/
abbrev countOnlyEdit (raw : List UInt8) (isCount : ℕ → Bool) : List UInt8 :=
  countOnlyEditAt raw isCount 0

/-- Exact quartet-count predicate: `p` is the count byte immediately following a quartet
`raw[p-4 .. p-1]`. -/
def isQuartetCount (raw : List UInt8) (isCount : ℕ → Bool) : Prop :=
  ∀ p, isCount p = true ↔ 4 ≤ p ∧ p < raw.length ∧ hasQuartetAt raw (p - 4)

/-- Guard A + Guard B conditions from `src/open/interval_rle.rs:616-663`:
- `noTerminalQuartet`: `raw` does not end with 4 identical bytes (guaranteed by Guard A
  checking cyclic hits at positions `0..4`).
- `guardB_ne_letter`: at every hit count position `p`, `raw[p] ≠ raw[p - 1]`.
- `guardB_no_next_quartet`: no quartet starts at any hit count position `p`. -/
structure IntervalRleGuards (raw : List UInt8) (isCount : ℕ → Bool) : Prop where
  exact : isQuartetCount raw isCount
  noTerminalQuartet : ¬ (4 ≤ raw.length ∧ hasQuartetAt raw (raw.length - 4))
  guardB_ne_letter : ∀ p (hp : p < raw.length) (hc : isCount p = true),
    raw[p] ≠ raw[p - 1]'(by
      have := (exact p).mp hc
      omega)
  guardB_no_next_quartet : ∀ p, isCount p = true → ¬ hasQuartetAt raw p

/-- Auxiliary lemma: `countOnlyEditAt` unfolds one step at `i < raw.length`. -/
private theorem countOnlyEditAt_step (raw : List UInt8) (isCount : ℕ → Bool)
    {i : ℕ} (hi : i < raw.length) :
    countOnlyEditAt raw isCount i =
      (if isCount i then List.replicate raw[i].toNat (raw.getD (i - 1) 0) else [raw[i]]) ++
        countOnlyEditAt raw isCount (i + 1) := by
  conv_lhs => unfold countOnlyEditAt
  rw [dite_eq_left_of_eq_true (eq_true hi)]

private theorem countOnlyEditAt_ge (raw : List UInt8) (isCount : ℕ → Bool)
    {i : ℕ} (hi : raw.length ≤ i) :
    countOnlyEditAt raw isCount i = [] := by
  conv_lhs => unfold countOnlyEditAt
  rw [dite_eq_right_of_eq_false (eq_false (Nat.not_lt.mpr hi))]

/-- **Fundamental Count-Only Edit Theorem** (`src/open/interval_rle.rs:616-740`):
Whenever `isCount` marks every quartet count byte in `raw` and Guards A and B hold,
greedy left-to-right RLE1 decoding `unrleRef raw` succeeds and equals `countOnlyEdit raw isCount`
byte-for-byte. -/
theorem countOnlyEdit_eq_unrleRef {raw : List UInt8} {isCount : ℕ → Bool}
    (hg : IntervalRleGuards raw isCount) :
    unrleRef raw = .ok (countOnlyEdit raw isCount) := by
  -- Loop invariant at greedy scan index `i`: no hit lies in `[i, i + 4)`.
  suffices ∀ i ≤ raw.length,
      (∀ d < 4, i + d < raw.length → isCount (i + d) = false) →
      unrleRef (raw.drop i) = .ok (countOnlyEditAt raw isCount i) by
    have h0 : ∀ d < 4, 0 + d < raw.length → isCount (0 + d) = false := by
      intro d hd _
      by_contra hne
      have ht : isCount (0 + d) = true := Bool.eq_true_of_not_eq_false hne
      have hge4 := ((hg.exact (0 + d)).mp ht).1
      omega
    simpa [countOnlyEdit] using this 0 (Nat.zero_le _) h0
  intro i hi hinv
  induction hd : raw.length - i using Nat.strong_induction_on generalizing i with
  | _ d ih =>
    by_cases hlt : i < raw.length
    · rw [unrleRef_drop_step raw hlt]
      by_cases hq : hasQuartetAt raw i
      · rw [dite_eq_left_of_eq_true (eq_true hq)]
        rcases hq with ⟨h0, h1, h2, h3, heq01, heq12, heq23⟩
        have h4 : i + 4 < raw.length := by
          by_contra hge
          have heq_len : i = raw.length - 4 := by omega
          exact hg.noTerminalQuartet ⟨by omega, heq_len ▸ ⟨h0, h1, h2, h3, heq01, heq12, heq23⟩⟩
        rw [dite_eq_left_of_eq_true (eq_true h4)]
        -- `isCount (i + 4) = true`
        have hc4 : isCount (i + 4) = true :=
          (hg.exact (i + 4)).mpr ⟨by omega, h4, by simpa using ⟨h0, h1, h2, h3, heq01, heq12, heq23⟩⟩
        -- By Guard B1 at `i + 4`, `raw[i + 4] ≠ raw[i + 3]`.
        have hne43 : raw[i + 4] ≠ raw[i + 3] := by
          simpa [Nat.add_sub_cancel] using hg.guardB_ne_letter (i + 4) h4 hc4
        -- By Guard B2 at `i + 4`, `¬ hasQuartetAt raw (i + 4)`.
        have hnq4 : ¬ hasQuartetAt raw (i + 4) := hg.guardB_no_next_quartet (i + 4) hc4
        -- Prove the invariant holds at `i + 5`!
        have hinv5 : ∀ k < 4, (i + 5) + k < raw.length → isCount ((i + 5) + k) = false := by
          intro k hk hlt'
          by_contra hne
          have ht : isCount ((i + 5) + k) = true := Bool.eq_true_of_not_eq_false hne
          have hq' := ((hg.exact ((i + 5) + k)).mp ht).2.2
          rcases hq' with ⟨_, _, _, _, e1, e2, e3⟩
          have hk0123 : k = 0 ∨ k = 1 ∨ k = 2 ∨ k = 3 := by omega
          rcases hk0123 with rfl | rfl | rfl | rfl
          · -- k = 0: quartet at i + 1 forces raw[i+3] = raw[i+4], contradicting hne43!
            have hidx1 : (i + 5 + 0 - 4) + 2 = i + 3 := by omega
            have hidx2 : (i + 5 + 0 - 4) + 3 = i + 4 := by omega
            simp only [hidx1, hidx2] at e3
            exact hne43 e3.symm
          · -- k = 1: quartet at i + 2 forces raw[i+3] = raw[i+4]
            have hidx1 : (i + 5 + 1 - 4) + 1 = i + 3 := by omega
            have hidx2 : (i + 5 + 1 - 4) + 2 = i + 4 := by omega
            simp only [hidx1, hidx2] at e2
            exact hne43 e2.symm
          · -- k = 2: quartet at i + 3 forces raw[i+3] = raw[i+4]
            have hidx1 : (i + 5 + 2 - 4) = i + 3 := by omega
            simp only [hidx1] at e1
            exact hne43 e1.symm
          · -- k = 3: quartet at i + 4 contradicts Guard B2!
            have hidx : i + 5 + 3 - 4 = i + 4 := by omega
            have hq4' := ((hg.exact (i + 5 + 3)).mp ht).2.2
            rw [hidx] at hq4'
            exact hnq4 hq4'
        have hih := ih (raw.length - (i + 5)) (by omega) (i + 5) (by omega) hinv5 rfl
        rw [hih]
        simp only [Except.map]
        congr 1
        -- Unfold 5 steps of `countOnlyEditAt` using `hinv` for `i, i+1, i+2, i+3` and `hc4` for `i+4`.
        have hc0 : isCount i = false := by simpa using hinv 0 (by omega) h0
        have hc1 : isCount (i + 1) = false := hinv 1 (by omega) h1
        have hc2 : isCount (i + 2) = false := hinv 2 (by omega) h2
        have hc3 : isCount (i + 3) = false := hinv 3 (by omega) h3
        rw [countOnlyEditAt_step raw isCount h0, hc0,
            countOnlyEditAt_step raw isCount h1, hc1,
            countOnlyEditAt_step raw isCount h2, hc2,
            countOnlyEditAt_step raw isCount h3, hc3,
            countOnlyEditAt_step raw isCount h4, hc4]
        simp only [Bool.false_eq_true, ↓reduceIte, Nat.add_assoc]
        have hget3 : raw.getD (i + 4 - 1) 0 = raw[i] := by
          have hsub : i + 4 - 1 = i + 3 := by omega
          rw [hsub, List.getD, List.getElem?_eq_getElem h3]
          simp [← heq23, ← heq12, ← heq01]
        rw [hget3, ← heq23, ← heq12, ← heq01]
        have hrep4 : List.replicate (4 + raw[i + 4].toNat) raw[i] =
            [raw[i], raw[i], raw[i], raw[i]] ++ List.replicate raw[i + 4].toNat raw[i] := by
          rw [List.replicate_add]
          rfl
        simp [hrep4]
      · -- No quartet at `i`: step by 1.
        rw [dite_eq_right_of_eq_false (eq_false hq)]
        have hinv1 : ∀ k < 4, (i + 1) + k < raw.length → isCount ((i + 1) + k) = false := by
          intro k hk hlt'
          by_cases hk3 : k < 3
          · have hidx : (i + 1) + k = i + (k + 1) := by omega
            rw [hidx]
            exact hinv (k + 1) (by omega) (by omega)
          · have hk_eq : k = 3 := by omega
            subst hk_eq
            by_contra hne
            have ht : isCount (i + 1 + 3) = true := Bool.eq_true_of_not_eq_false hne
            have hq' := ((hg.exact (i + 1 + 3)).mp ht).2.2
            have hsub : i + 1 + 3 - 4 = i := by omega
            rw [hsub] at hq'
            exact hq hq'
        have hih := ih (raw.length - (i + 1)) (by omega) (i + 1) (by omega) hinv1 rfl
        rw [hih]
        simp only [Except.map]
        congr 1
        have hc0 : isCount i = false := by simpa using hinv 0 (by omega) hlt
        rw [countOnlyEditAt_step raw isCount hlt, hc0]
        simp
    · have hnil : raw.drop i = [] := List.drop_eq_nil_of_le (by omega)
      rw [hnil, countOnlyEditAt_ge raw isCount (by omega)]
      rfl

/-- Exact length formula for `countOnlyEdit` matching `final_n = n + ∑_h (extra_h - 1)` in
`src/open/interval_rle.rs:709`:
`(countOnlyEdit raw isCount).length + countHits = raw.length + sumExtras`. -/
def countHitsFrom (raw : List UInt8) (isCount : ℕ → Bool) (i : ℕ) : ℕ :=
  if h : i < raw.length then
    (if isCount i then 1 else 0) + countHitsFrom raw isCount (i + 1)
  else 0
termination_by raw.length - i

def sumExtrasFrom (raw : List UInt8) (isCount : ℕ → Bool) (i : ℕ) : ℕ :=
  if h : i < raw.length then
    (if isCount i then raw[i].toNat else 0) + sumExtrasFrom raw isCount (i + 1)
  else 0
termination_by raw.length - i

theorem countOnlyEditAt_length_add (raw : List UInt8) (isCount : ℕ → Bool) (i : ℕ) :
    (countOnlyEditAt raw isCount i).length + countHitsFrom raw isCount i =
      (raw.length - i) + sumExtrasFrom raw isCount i := by
  induction hd : raw.length - i using Nat.strong_induction_on generalizing i with
  | _ d ih =>
    by_cases hlt : i < raw.length
    · rw [countOnlyEditAt_step raw isCount hlt]
      conv_lhs => unfold countHitsFrom; rw [dite_eq_left_of_eq_true (eq_true hlt)]
      conv_rhs => unfold sumExtrasFrom; rw [dite_eq_left_of_eq_true (eq_true hlt)]
      have hih := ih (raw.length - (i + 1)) (by omega) (i + 1) rfl
      rw [List.length_append]
      split_ifs <;> simp <;> omega
    · rw [countOnlyEditAt_ge raw isCount (by omega)]
      conv_lhs => unfold countHitsFrom; rw [dite_eq_right_of_eq_false (eq_false hlt)]
      conv_rhs => unfold sumExtrasFrom; rw [dite_eq_right_of_eq_false (eq_false hlt)]
      simp; omega

/-- Exact `edited_length` corollary: when Guards A and B hold, the length of `unrleRef raw`
equals `raw.length + sumExtras - countHits`. -/
theorem edited_length_exact {raw : List UInt8} {isCount : ℕ → Bool}
    (hg : IntervalRleGuards raw isCount) :
    ∃ out, unrleRef raw = .ok out ∧
      out.length + countHitsFrom raw isCount 0 = raw.length + sumExtrasFrom raw isCount 0 := by
  refine ⟨countOnlyEdit raw isCount, countOnlyEdit_eq_unrleRef hg, ?_⟩
  simpa [countOnlyEdit] using countOnlyEditAt_length_add raw isCount 0

end CountOnlyEdit

section WordBoundaryAndDictionaryEdit

/-- Edit a single word `w` starting at global offset `base` inside `raw`, replacing each local
position `j` where `isCount (base + j) = true` by `List.replicate w[j].toNat (raw.getD (base + j - 1) 0)`.
Models the per-row edit loop in `src/open/interval_rle.rs:680-728`. -/
def editWordAt (raw : List UInt8) (isCount : ℕ → Bool) (base : ℕ) (w : List UInt8) : List UInt8 :=
  go 0
where
  go (j : ℕ) : List UInt8 :=
    if h : j < w.length then
      let piece :=
        if isCount (base + j) then
          List.replicate w[j].toNat (raw.getD (base + j - 1) 0)
        else
          [w[j]]
      piece ++ go (j + 1)
    else
      []
  termination_by w.length - j

/-- Edit a list of words sequentially, advancing `base` by each word's length. -/
def editWordList (raw : List UInt8) (isCount : ℕ → Bool) :
    ℕ → List (List UInt8) → List (List UInt8)
  | _, [] => []
  | base, w :: ws => editWordAt raw isCount base w :: editWordList raw isCount (base + w.length) ws

private theorem editWordAt_go_eq (raw : List UInt8) (isCount : ℕ → Bool)
    (base : ℕ) (w : List UInt8)
    (hmatch : ∀ j (hj : j < w.length),
      ∃ hlt : base + j < raw.length, raw[base + j] = w[j])
    (j : ℕ) (hj : j ≤ w.length) :
    editWordAt.go raw isCount base w j ++ countOnlyEditAt raw isCount (base + w.length) =
      countOnlyEditAt raw isCount (base + j) := by
  induction hd : w.length - j using Nat.strong_induction_on generalizing j with
  | _ d ih =>
    by_cases hlt : j < w.length
    · conv_lhs => unfold editWordAt.go; rw [dite_eq_left_of_eq_true (eq_true hlt)]
      obtain ⟨hlt_raw, hbyte⟩ := hmatch j hlt
      rw [countOnlyEditAt_step raw isCount hlt_raw, List.append_assoc]
      have hih := ih (w.length - (j + 1)) (by omega) (j + 1) (by omega) rfl
      rw [show base + (j + 1) = base + j + 1 by omega] at hih
      rw [hih, hbyte]
    · conv_lhs => unfold editWordAt.go; rw [dite_eq_right_of_eq_false (eq_false hlt)]
      have heq : j = w.length := by omega
      subst heq
      simp

/-- **Word-Level In-Place Dictionary Edit Theorem**:
Editing each word `w ∈ ws` independently at its local hit positions and flattening the edited
words produces identically `countOnlyEdit ws.flatten isCount` — even when a 4-byte quartet
straddles 2, 3, or 4 consecutive return words! -/
theorem editWordList_flatten_eq_countOnlyEdit (ws : List (List UInt8)) (isCount : ℕ → Bool) :
    (editWordList ws.flatten isCount 0 ws).flatten = countOnlyEdit ws.flatten isCount := by
  suffices ∀ (pref suf : List (List UInt8)),
      (editWordList (pref.flatten ++ suf.flatten) isCount pref.flatten.length suf).flatten =
        countOnlyEditAt (pref.flatten ++ suf.flatten) isCount pref.flatten.length by
    simpa [countOnlyEdit] using this [] ws
  intro pref suf
  induction suf generalizing pref with
  | nil =>
    simp [editWordList, countOnlyEditAt_ge]
  | cons w ws' ih =>
    simp only [editWordList, List.flatten_cons]
    have hassoc : pref.flatten ++ (w ++ ws'.flatten) = (pref ++ [w]).flatten ++ ws'.flatten := by
      simp [List.append_assoc]
    have hlen_eq : pref.flatten.length + w.length = (pref ++ [w]).flatten.length := by
      simp
    have htail := ih (pref ++ [w])
    rw [← hassoc, ← hlen_eq] at htail
    rw [htail]
    have hmatch : ∀ j (hj : j < w.length),
        ∃ hlt : pref.flatten.length + j < (pref.flatten ++ (w ++ ws'.flatten)).length,
          (pref.flatten ++ (w ++ ws'.flatten))[pref.flatten.length + j] = w[j] := by
      intro j hj
      refine ⟨by simp; omega, ?_⟩
      have h1 := List.getElem_append_right (as := pref.flatten) (bs := w ++ ws'.flatten)
        (i := pref.flatten.length + j) (h₁ := by omega) (h₂ := by simp; omega)
      rw [h1]
      have hsub : pref.flatten.length + j - pref.flatten.length = j := Nat.add_sub_cancel_left _ _
      simp only [hsub, List.getElem_append_left hj]
    exact editWordAt_go_eq (pref.flatten ++ (w ++ ws'.flatten)) isCount
      pref.flatten.length w hmatch 0 (Nat.zero_le _)

/-- Locate global byte index `pos` inside `ws.flatten` as `(wordIndex, intraWordOffset)`. -/
def locateInWords : List (List UInt8) → ℕ → Option (ℕ × ℕ)
  | [], _ => none
  | w :: ws, pos =>
    if pos < w.length then
      some (0, pos)
    else
      (locateInWords ws (pos - w.length)).map (fun (k, off) => (k + 1, off))

/-- Every `pos < ws.flatten.length` locates to a unique word `k < ws.length` and offset
`off < ws[k].length` splitting `ws.flatten = (ws.take k).flatten ++ ws[k] ++ (ws.drop (k+1)).flatten`. -/
theorem locateInWords_spec (ws : List (List UInt8)) {pos : ℕ} (hpos : pos < ws.flatten.length) :
    ∃ (k off : ℕ) (hk : k < ws.length),
      locateInWords ws pos = some (k, off) ∧
      off < ws[k].length ∧
      pos = (ws.take k).flatten.length + off := by
  induction ws generalizing pos with
  | nil => simp at hpos
  | cons w ws' ih =>
    simp only [List.flatten_cons, List.length_append] at hpos
    unfold locateInWords
    by_cases hlt : pos < w.length
    · simp only [hlt, ↓reduceIte]
      exact ⟨0, pos, by simp, rfl, hlt, by simp⟩
    · simp only [hlt, ↓reduceIte]
      obtain ⟨k, off, hk, hloc, hoff, hsum⟩ := ih (by omega : pos - w.length < ws'.flatten.length)
      refine ⟨k + 1, off, Nat.succ_lt_succ hk, by simp [hloc], hoff, ?_⟩
      simp only [List.take_succ_cons, List.flatten_cons, List.length_append]
      omega

/-- **Exhaustive Word-Boundary Quartet Classification** (`src/open/interval_rle.rs:441-609`):
Every quartet `a, a, a, a` starting at position `q` (`q + 4 < ws.flatten.length`) with
`locateInWords ws q = some (k, off)` falls into **exact one of five cases** by
`s = ws[k].length - off`:
- `s ≥ 5`: strictly interior to `ws[k]` (`hasInteriorQuartet ws[k]` — caught by `InteriorBand`
  + `swarU128HasInteriorQuartet` / `scanLongWordFlags`);
- `s ∈ {1, 2, 3, 4}`: `ws[k]` ends with `s` copies of `a` (so `trailingRunLenCap4 ws[k] ≥ s`,
  caught by `AaBand` for `s = 1` or `SuffixBand` for `s ∈ {2, 3, 4}`) AND the next `4 - s`
  bytes of the remaining tour `(ws.drop (k + 1)).flatten` are all equal to `a`
  (i.e. the successor row lies in `J(a, 4 - s)`!). -/
theorem boundary_quartet_classification (ws : List (List UInt8)) {q : ℕ}
    (hq4 : q + 4 < ws.flatten.length) (hq : hasQuartetAt ws.flatten q) :
    ∃ (k off : ℕ) (hk : k < ws.length),
      locateInWords ws q = some (k, off) ∧
      off < ws[k].length ∧
      let a := ws.flatten[q]'(by omega)
      let s := ws[k].length - off
      (5 ≤ s ∧ hasInteriorQuartet ws[k]) ∨
      (1 ≤ s ∧ s ≤ 4 ∧
        (∀ d (hd : d < s), ws[k][ws[k].length - 1 - d]'(by omega) = a) ∧
        (∀ d, d < 4 - s →
          ∃ hlt : d < (ws.drop (k + 1)).flatten.length,
            (ws.drop (k + 1)).flatten[d]'hlt = a)) := by
  obtain ⟨k, off, hk, hloc, hoff, hq_sum⟩ := locateInWords_spec ws (pos := q) (by omega)
  refine ⟨k, off, hk, hloc, hoff, ?_⟩
  set raw := ws.flatten
  set a := raw[q]'(by omega)
  set s := ws[k].length - off
  have hsplit : ws = ws.take k ++ ws[k] :: ws.drop (k + 1) := by
    conv_lhs => rw [← List.take_append_drop k ws]
    rw [List.drop_eq_getElem_cons hk]
  have hflat : raw = (ws.take k).flatten ++ (ws[k] ++ (ws.drop (k + 1)).flatten) := by
    have h1 : ws.flatten = (ws.take k ++ ws[k] :: ws.drop (k + 1)).flatten :=
      congrArg List.flatten hsplit
    rw [List.flatten_append, List.flatten_cons] at h1
    exact h1
  have hget_word : ∀ j (hj : j < ws[k].length),
      ∃ hlt : (ws.take k).flatten.length + j < raw.length,
        raw[(ws.take k).flatten.length + j]'hlt = ws[k][j] := by
    intro j hj
    refine ⟨by rw [hflat]; simp only [List.length_append]; omega, ?_⟩
    simp only [hflat]
    have h1 := List.getElem_append_right (as := (ws.take k).flatten)
      (bs := ws[k] ++ (ws.drop (k + 1)).flatten)
      (i := (ws.take k).flatten.length + j) (h₁ := by omega)
      (h₂ := by simp only [List.length_append]; omega)
    rw [h1]
    have hsub : (ws.take k).flatten.length + j - (ws.take k).flatten.length = j :=
      Nat.add_sub_cancel_left _ _
    simp only [hsub, List.getElem_append_left hj]
  have hget_after : ∀ d (hd : d < (ws.drop (k + 1)).flatten.length),
      ∃ hlt : (ws.take k).flatten.length + ws[k].length + d < raw.length,
        raw[(ws.take k).flatten.length + ws[k].length + d]'hlt =
          (ws.drop (k + 1)).flatten[d]'hd := by
    intro d hd
    refine ⟨by rw [hflat]; simp only [List.length_append]; omega, ?_⟩
    simp only [hflat]
    have h1 := List.getElem_append_right (as := (ws.take k).flatten)
      (bs := ws[k] ++ (ws.drop (k + 1)).flatten)
      (i := (ws.take k).flatten.length + ws[k].length + d) (h₁ := by omega)
      (h₂ := by simp only [List.length_append]; omega)
    rw [h1]
    have hsub1 :
        (ws.take k).flatten.length + ws[k].length + d - (ws.take k).flatten.length =
          ws[k].length + d := by omega
    simp only [hsub1]
    have h2 := List.getElem_append_right (as := ws[k]) (bs := (ws.drop (k + 1)).flatten)
      (i := ws[k].length + d) (h₁ := by omega)
      (h₂ := by simp only [List.length_append]; omega)
    rw [h2]
    have hsub2 : ws[k].length + d - ws[k].length = d := Nat.add_sub_cancel_left _ _
    simp only [hsub2]
  rcases hq with ⟨hq0, hq1, hq2, hq3, heq01, heq12, heq23⟩
  have hq_byte : ∀ t (ht : t < 4), raw[q + t]'(by omega) = a := by
    intro t ht
    have ht' : t = 0 ∨ t = 1 ∨ t = 2 ∨ t = 3 := by omega
    rcases ht' with rfl | rfl | rfl | rfl
    · rfl
    · exact heq01.symm
    · exact (heq01.trans heq12).symm
    · exact (heq01.trans (heq12.trans heq23)).symm
  by_cases hs5 : 5 ≤ s
  · left
    refine ⟨hs5, off, by omega, hoff, by omega, by omega, by omega, ?_, ?_, ?_⟩
    · have h0 := (hget_word off hoff).2
      have h1 := (hget_word (off + 1) (by omega)).2
      rw [← h0, ← h1]
      have eq0 : (ws.take k).flatten.length + off = q := by omega
      have eq1 : (ws.take k).flatten.length + (off + 1) = q + 1 := by omega
      simp only [eq0, eq1]
      exact heq01
    · have h1 := (hget_word (off + 1) (by omega)).2
      have h2 := (hget_word (off + 2) (by omega)).2
      rw [← h1, ← h2]
      have eq1 : (ws.take k).flatten.length + (off + 1) = q + 1 := by omega
      have eq2 : (ws.take k).flatten.length + (off + 2) = q + 2 := by omega
      simp only [eq1, eq2]
      exact heq12
    · have h2 := (hget_word (off + 2) (by omega)).2
      have h3 := (hget_word (off + 3) (by omega)).2
      rw [← h2, ← h3]
      have eq2 : (ws.take k).flatten.length + (off + 2) = q + 2 := by omega
      have eq3 : (ws.take k).flatten.length + (off + 3) = q + 3 := by omega
      simp only [eq2, eq3]
      exact heq23
  · right
    refine ⟨by omega, by omega, ?_, ?_⟩
    · intro d hd
      have hj : ws[k].length - 1 - d < ws[k].length := by omega
      have hgw := (hget_word (ws[k].length - 1 - d) hj).2
      rw [← hgw]
      have hidx : (ws.take k).flatten.length + (ws[k].length - 1 - d) = q + (s - 1 - d) := by omega
      simp only [hidx]
      exact hq_byte (s - 1 - d) (by omega)
    · intro d hd
      have hraw_len : raw.length =
          (ws.take k).flatten.length + ws[k].length + (ws.drop (k + 1)).flatten.length := by
        rw [hflat]; simp [Nat.add_assoc]
      have hd_lt : d < (ws.drop (k + 1)).flatten.length := by omega
      refine ⟨hd_lt, ?_⟩
      have hga := (hget_after d hd_lt).2
      rw [← hga]
      have hidx : (ws.take k).flatten.length + ws[k].length + d = q + (s + d) := by omega
      simp only [hidx]
      exact hq_byte (s + d) (by omega)

end WordBoundaryAndDictionaryEdit

section SingleHopIntervalSearch

/-- Abstract single-hop view of the retained prefix `[0, m)` matching `interval_rle.rs:182-258`:
each retained row `r < m` has a non-empty word `word r` and forward successor `next r < m`,
and the first-letter interval of byte `a` is `[lo1 a, hi1 a)` where
`r ∈ [lo1 a, hi1 a) ↔ (word r)[0] = a` and `r < lo1 a ↔ (word r)[0] < a`. -/
structure SingleHopPrefix (m : ℕ) where
  word : Fin m → List UInt8
  next : Fin m → Fin m
  word_pos : ∀ r, 0 < (word r).length
  lo1 : UInt8 → ℕ
  hi1 : UInt8 → ℕ
  j1_lt : ∀ (r : Fin m) (a : UInt8),
    r.val < lo1 a ↔ (word r)[0]'(word_pos r) < a
  j1_ge : ∀ (r : Fin m) (a : UInt8),
    hi1 a ≤ r.val ↔ a < (word r)[0]'(word_pos r)

/-- Second output byte emitted along the forward tour starting from retained row `r`. -/
def SingleHopPrefix.secondByte {m : ℕ} (P : SingleHopPrefix m) (r : Fin m) : UInt8 :=
  if h : 1 < (P.word r).length then
    (P.word r)[1]'h
  else
    (P.word (P.next r))[0]'(P.word_pos (P.next r))

/-- Third output byte emitted along the forward tour starting from retained row `r`. -/
def SingleHopPrefix.thirdByte {m : ℕ} (P : SingleHopPrefix m) (r : Fin m) : UInt8 :=
  if h2 : 2 < (P.word r).length then
    (P.word r)[2]'h2
  else if 1 < (P.word r).length then
    (P.word (P.next r))[0]'(P.word_pos (P.next r))
  else
    P.secondByte (P.next r)

/-- Single-hop comparison of `secondByte r` against `a`, matching `cmp2_single_hop`
(`src/open/interval_rle.rs:182-209`). -/
def SingleHopPrefix.cmp2 {m : ℕ} (P : SingleHopPrefix m) (r : Fin m) (a : UInt8) : Ordering :=
  if h : 1 < (P.word r).length then
    compare ((P.word r)[1]'h) a
  else
    let y := (P.next r).val
    if y < P.lo1 a then .lt
    else if P.hi1 a ≤ y then .gt
    else .eq

/-- Exactness of `cmp2_single_hop`: compares `P.secondByte r` against `a` in a single hop. -/
theorem SingleHopPrefix.cmp2_eq_compare {m : ℕ} (P : SingleHopPrefix m) (r : Fin m) (a : UInt8) :
    P.cmp2 r a = compare (P.secondByte r) a := by
  unfold SingleHopPrefix.cmp2 SingleHopPrefix.secondByte
  by_cases h1 : 1 < (P.word r).length
  · rw [dite_eq_left_of_eq_true (eq_true h1), dite_eq_left_of_eq_true (eq_true h1)]
  · rw [dite_eq_right_of_eq_false (eq_false h1), dite_eq_right_of_eq_false (eq_false h1)]
    dsimp only
    set y := P.next r
    set b := (P.word y)[0]'(P.word_pos y)
    split_ifs with hlt hge
    · exact (compare_lt_iff_lt.mpr ((P.j1_lt y a).mp hlt)).symm
    · exact (compare_gt_iff_gt.mpr ((P.j1_ge y a).mp hge)).symm
    · have hnotlt : ¬ b < a := fun h => hlt ((P.j1_lt y a).mpr h)
      have hnotgt : ¬ a < b := fun h => hge ((P.j1_ge y a).mpr h)
      have hbeq : b = a := le_antisymm (not_lt.mp hnotgt) (not_lt.mp hnotlt)
      exact (compare_eq_iff_eq.mpr hbeq).symm

/-- Single-hop comparison of `thirdByte r` against `a` given the `J(a, 2) = [lo2, hi2)` bounds
of byte `a`, matching `cmp3_single_hop` (`src/open/interval_rle.rs:214-258`). -/
def SingleHopPrefix.cmp3 {m : ℕ} (P : SingleHopPrefix m) (r : Fin m) (a : UInt8)
    (lo2 hi2 : ℕ) : Ordering :=
  if h2 : 2 < (P.word r).length then
    compare ((P.word r)[2]'h2) a
  else if 1 < (P.word r).length then
    let y := (P.next r).val
    if y < P.lo1 a then .lt
    else if P.hi1 a ≤ y then .gt
    else .eq
  else
    let y := (P.next r).val
    if y < lo2 then .lt
    else if hi2 ≤ y then .gt
    else .eq

/-- Exactness of `cmp3_single_hop`: when `[lo2, hi2)` is the exact `J(a, 2)` interval on
rows starting with `a` (`y ∈ [lo2, hi2) ↔ secondByte y = a`, etc. for `y ∈ J(a, 1)`),
`P.cmp3 r a lo2 hi2` compares `P.thirdByte r` against `a` in a single hop. -/
theorem SingleHopPrefix.cmp3_eq_compare {m : ℕ} (P : SingleHopPrefix m) (r : Fin m) (a : UInt8)
    {lo2 hi2 : ℕ}
    (hj2_lt : (P.word r).length = 1 → ((P.next r).val < lo2 ↔ P.secondByte (P.next r) < a))
    (hj2_ge : (P.word r).length = 1 → (hi2 ≤ (P.next r).val ↔ a < P.secondByte (P.next r))) :
    P.cmp3 r a lo2 hi2 = compare (P.thirdByte r) a := by
  unfold SingleHopPrefix.cmp3 SingleHopPrefix.thirdByte
  by_cases h2 : 2 < (P.word r).length
  · rw [dite_eq_left_of_eq_true (eq_true h2), dite_eq_left_of_eq_true (eq_true h2)]
  · rw [dite_eq_right_of_eq_false (eq_false h2), dite_eq_right_of_eq_false (eq_false h2)]
    by_cases h1 : 1 < (P.word r).length
    · simp only [h1, ↓reduceIte]
      set y := P.next r
      set b := (P.word y)[0]'(P.word_pos y)
      split_ifs with hlt hge
      · exact (compare_lt_iff_lt.mpr ((P.j1_lt y a).mp hlt)).symm
      · exact (compare_gt_iff_gt.mpr ((P.j1_ge y a).mp hge)).symm
      · have hnotlt : ¬ b < a := fun h => hlt ((P.j1_lt y a).mpr h)
        have hnotgt : ¬ a < b := fun h => hge ((P.j1_ge y a).mpr h)
        exact (compare_eq_iff_eq.mpr (le_antisymm (not_lt.mp hnotgt) (not_lt.mp hnotlt))).symm
    · simp only [h1, ↓reduceIte]
      have hlen1 : (P.word r).length = 1 := by
        have := P.word_pos r
        omega
      set y := P.next r
      set b := P.secondByte y
      split_ifs with hlt hge
      · exact (compare_lt_iff_lt.mpr ((hj2_lt hlen1).mp hlt)).symm
      · exact (compare_gt_iff_gt.mpr ((hj2_ge hlen1).mp hge)).symm
      · have hnotlt : ¬ b < a := fun h => hlt ((hj2_lt hlen1).mpr h)
        have hnotgt : ¬ a < b := fun h => hge ((hj2_ge hlen1).mpr h)
        exact (compare_eq_iff_eq.mpr (le_antisymm (not_lt.mp hnotgt) (not_lt.mp hnotlt))).symm

end SingleHopIntervalSearch

section GuardAAndRollback

/-- Cyclic quartet predicate at index `q` modulo `raw.length` (`raw.length ≥ 4`):
four cyclically consecutive equal bytes starting at `q`. -/
def hasCyclicQuartetAt (raw : List UInt8) (q : ℕ) : Prop :=
  ∃ h4 : 4 ≤ raw.length,
    let n := raw.length
    have hpos : 0 < n := by omega
    raw[q % n]'(Nat.mod_lt _ hpos) = raw[(q + 1) % n]'(Nat.mod_lt _ hpos) ∧
    raw[(q + 1) % n]'(Nat.mod_lt _ hpos) = raw[(q + 2) % n]'(Nat.mod_lt _ hpos) ∧
    raw[(q + 2) % n]'(Nat.mod_lt _ hpos) = raw[(q + 3) % n]'(Nat.mod_lt _ hpos)

/-- **Guard A Soundness Theorem** (`src/open/interval_rle.rs:616-629`):
If no cyclic quartet's count byte `(q + 4) % n` lands in `{0, 1, 2, 3}`, then in particular
`raw` cannot end with an unfinished 4-equal-byte quartet (which would put its cyclic count
byte at `(n - 4 + 4) % n = 0 ∈ {0, 1, 2, 3}`!). -/
theorem guardA_rules_out_unfinished (raw : List UInt8)
    (hguardA : ∀ q, hasCyclicQuartetAt raw q → ¬ ((q + 4) % raw.length < 4)) :
    ¬ (4 ≤ raw.length ∧ hasQuartetAt raw (raw.length - 4)) := by
  rintro ⟨hn4, h0, h1, h2, h3, e1, e2, e3⟩
  have hcyc : hasCyclicQuartetAt raw (raw.length - 4) := by
    refine ⟨hn4, ?_, ?_, ?_⟩
    · have m0 : (raw.length - 4) % raw.length = raw.length - 4 := Nat.mod_eq_of_lt (by omega)
      have m1 : (raw.length - 4 + 1) % raw.length = raw.length - 4 + 1 := Nat.mod_eq_of_lt (by omega)
      simp only [m0, m1]
      exact e1
    · have m1 : (raw.length - 4 + 1) % raw.length = raw.length - 4 + 1 := Nat.mod_eq_of_lt (by omega)
      have m2 : (raw.length - 4 + 2) % raw.length = raw.length - 4 + 2 := Nat.mod_eq_of_lt (by omega)
      simp only [m1, m2]
      exact e2
    · have m2 : (raw.length - 4 + 2) % raw.length = raw.length - 4 + 2 := Nat.mod_eq_of_lt (by omega)
      have m3 : (raw.length - 4 + 3) % raw.length = raw.length - 4 + 3 := Nat.mod_eq_of_lt (by omega)
      simp only [m2, m3]
      exact e3
  have hmod0 : (raw.length - 4 + 4) % raw.length = 0 := by
    rw [Nat.sub_add_cancel hn4, Nat.mod_self]
  exact hguardA (raw.length - 4) hcyc (by rw [hmod0]; omega)

/-- Pure rollback model of `interval_rle.rs:673-737`: applying a list of edge edits while
recording `(row, orig_edge)` pairs and appending to dictionary tables, then rolling back on
any decline restores the exact original edge table and dictionary lengths. -/
structure DictState where
  edges : List UInt32
  dictLen : ℕ
  spellingLen : ℕ
  deriving DecidableEq

/-- Apply a single reversible edge update, recording `(row, oldEdge)` onto the revert log. -/
def applyEdgeEdit (st : DictState) (revert : List (ℕ × UInt32))
    (row : ℕ) (newEdge : UInt32) (addDict addSpell : ℕ) :
    DictState × List (ℕ × UInt32) :=
  let oldEdge := st.edges.getD row 0
  ({ edges := st.edges.set row newEdge
     dictLen := st.dictLen + addDict
     spellingLen := st.spellingLen + addSpell },
   (row, oldEdge) :: revert)

/-- Replay the revert log in reverse order (LIFO) and truncate dictionary/spelling lengths. -/
def rollbackDict (st : DictState) (revert : List (ℕ × UInt32))
    (savedDict savedSpell : ℕ) : DictState :=
  { edges := revert.foldl (fun es (row, old) => es.set row old) st.edges
    dictLen := savedDict
    spellingLen := savedSpell }

/-- Rollback restoration theorem: undoing any sequence of in-bounds edge edits restores
`st0` identically (`src/open/interval_rle.rs:730-738`, asserted in `program.rs:79`). -/
theorem rollbackDict_step_inv (st : DictState) (row : ℕ) (newEdge : UInt32)
    (hrow : row < st.edges.length) :
    (st.edges.set row newEdge).set row (st.edges.getD row 0) = st.edges := by
  apply List.ext_getElem
  · simp
  · intro i hi1 hi2
    by_cases hir : i = row
    · subst hir
      simp [List.getD, hrow]
    · simp [List.getElem_set_ne (Ne.symm hir)]

theorem rollbackDict_list_inv (st0 : DictState) (edits : List (ℕ × UInt32 × ℕ × ℕ))
    (hbounds : ∀ e ∈ edits, e.1 < st0.edges.length) :
    let (stFinal, revLog) := edits.foldl
      (fun (s, r) (row, edge, ad, as_) => applyEdgeEdit s r row edge ad as_)
      (st0, [])
    rollbackDict stFinal revLog st0.dictLen st0.spellingLen = st0 := by
  suffices ∀ (st : DictState) (rev : List (ℕ × UInt32))
      (es : List (ℕ × UInt32 × ℕ × ℕ))
      (hb : ∀ e ∈ es, e.1 < st.edges.length),
      let (stF, revF) := es.foldl
        (fun (s, r) (row, edge, ad, as_) => applyEdgeEdit s r row edge ad as_) (st, rev)
      rollbackDict stF revF st0.dictLen st0.spellingLen =
        rollbackDict st rev st0.dictLen st0.spellingLen by
    have h := this st0 [] edits hbounds
    cases st0
    simpa [rollbackDict] using h
  intro st rev es
  induction es generalizing st rev with
  | nil => intro _; rfl
  | cons hd tl ih =>
    intro hb
    rcases hd with ⟨row, newEdge, ad, as_⟩
    have hrow : row < st.edges.length := hb (row, newEdge, ad, as_) (List.mem_cons_self ..)
    simp only [List.foldl_cons]
    have hst' : (applyEdgeEdit st rev row newEdge ad as_).1.edges.length = st.edges.length := by
      simp [applyEdgeEdit]
    have htl_b : ∀ e ∈ tl, e.1 < (applyEdgeEdit st rev row newEdge ad as_).1.edges.length := by
      intro e he
      rw [hst']
      exact hb e (List.mem_cons_of_mem _ he)
    rw [ih _ _ htl_b]
    simp only [rollbackDict, applyEdgeEdit, List.foldl_cons]
    congr 1
    rw [rollbackDict_step_inv st row newEdge hrow]

end GuardAAndRollback

section EndToEndBwtCompose

/-- **End-to-end BWT + Deferred Interval-Tour RLE1 Composition Theorem**:
Given any non-empty pre-RLE1 block `t : Fin n → UInt8`, any `WordIET` state `S` representing
`(lf (bwtLast t), bwtLast t)` on `[0, m)` meeting `bwtOrigPtr t`'s orbit (e.g., produced by
`elimToPrefix` or `spiralElimToWidth`), and any cyclic tour word decomposition `ws` whose
flattening equals `tourReadout S p₀ r₀ n`: if `isCount` satisfies Guards A and B on `ws.flatten`,
then spelling the count-only edited words `(editWordList ws.flatten isCount 0 ws).flatten`
recovers **`unrleRef (List.ofFn t)`** identically, with exact length
`n + sumExtras - countHits` known before spelling. -/
theorem bwt_tourReadout_intervalRle_eq {n : ℕ} [NeZero n] {ι : Type*} [DecidableEq ι]
    {t : Fin n → UInt8} {S : WordIET UInt8 ι}
    (hrep : S.Represents (lf (bwtLast t)) (bwtLast t))
    (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (hmeet : ∃ k : ℕ, ((Tuple.sort (bwtLast t))^[k] (bwtOrigPtr t)).val < S.totalWidth)
    {ws : List (List UInt8)}
    (hws : ws.flatten =
      tourReadout S (startRow (lf (bwtLast t)) S.totalWidth (bwtOrigPtr t) hmeet).val
        (startOffset (lf (bwtLast t)) S.totalWidth (bwtOrigPtr t) hmeet) n)
    {isCount : ℕ → Bool}
    (hg : IntervalRleGuards ws.flatten isCount) :
    unrleRef (List.ofFn t) = .ok (editWordList ws.flatten isCount 0 ws).flatten ∧
    (editWordList ws.flatten isCount 0 ws).flatten.length + countHitsFrom ws.flatten isCount 0 =
      n + sumExtrasFrom ws.flatten isCount 0 := by
  have ht : ws.flatten = List.ofFn t := hws.trans (tourReadout_bwt hrep hw hmeet)
  rw [editWordList_flatten_eq_countOnlyEdit]
  constructor
  · rw [← ht]
    exact countOnlyEdit_eq_unrleRef hg
  · have hlen := countOnlyEditAt_length_add ws.flatten isCount 0
    have hflat_len : ws.flatten.length = n := by rw [ht, List.length_ofFn]
    simpa [countOnlyEdit, hflat_len] using hlen

end EndToEndBwtCompose

end LeanBwt.Settlement
