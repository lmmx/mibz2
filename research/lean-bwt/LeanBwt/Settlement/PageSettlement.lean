module

public import LeanBwt.Settlement.IntervalRle

/-!
# Local-Page Fused RLE1 + CRC-32 Settlement (`PageSettlement`) and In-Place Shift Safety

Formalizes the shipped local 8 KiB page settlement and in-place RLE1+CRC fusion from
`src/open/out_tail_tour.rs:108-275` (`PageSettlement`, `SettleOutcome`),
`src/crc.rs:356-563` (`CleanRle1Result` prefix-CRC hand-back under `atlas-settle-v6`), and
`src/rle.rs:349-416` (`unrle_in_place` high-water shift safety):

1. **Executable CRC-32/BZIP2 specification (`crcUpdate`, `crc32`)** with exact check value
   `crc32 "123456789" = 0xFC891918` and exact chunk concatenation homomorphism
   `crcUpdate s (a ++ b) = crcUpdate (crcUpdate s a) b`.
2. **In-place prefix-growth high-water shift theorem (`shift_no_overwrite`)**:
   Proves that shifting `data[first..n]` upward by `shift = max_{0 ≤ k ≤ R} ∑_{r < k} (e_r - 1)`
   guarantees `dst_k ≤ src_k` at every run `k` (exact gap `src_k - dst_k = shift - excess_k ≥ 0`),
   so neither literal copies nor `4 + extra` fills ever overwrite unread bytes, and bytes
   strictly below the first run remain untouched (`out[..first_rel] = data[..first_rel]`).
3. **Clean-seam fast path (`seam_clean_splits_unrle`)** (`out_tail_tour.rs:174-205`):
   If neither `data[..commitLen]` nor the `≤ 7`-byte seam `data[commitLen - 3 ..]` contains
   a quartet, then for EVERY future suffix `rest`,
   `unrleRef (data ++ rest) = (unrleRef (data.drop commitLen ++ rest)).map (data.take commitLen ++ ·)`.
4. **General chunked carry boundary theorem (`findRuns_carry_splits_unrle`)**
   (`out_tail_tour.rs:209-262`):
   Explains and proves why shrinking `carry := min 4 (data.length - lastRunEnd)` keeps ONLY
   raw unexpanded trailing bytes in the carry buffer (never re-scanning already-expanded run
   bytes) while ensuring no quartet straddles the commit/carry boundary across chunks.
5. **`atlas-settle-v6` prefix-CRC hand-back reuse guard (`prefix_crc_reuse_sound`)**
   (`out_tail_tour.rs:265-272`):
   Proves that when `prefix_len ≤ first_rel` and `prefix_len ≤ committed.length`, reusing
   `prefix_crc = crcUpdate s (data.take prefix_len)` yields identically
   `crcUpdate s committed`, plus a constructive witness showing `prefix_len ≤ first_rel`
   is strictly necessary.
6. **`SettleOutcome` fallback soundness (`settleOutcome_sound`)**:
   `Finished(crc)`, `NotApplied`, and `RetryFromRuns` all agree with `unrleRef` + `crc32`
   (including exact `RunUnfinished` preservation when `last = true` hits an unfinished quartet).
-/

@[expose] public section

namespace LeanBwt.Settlement

section Crc32Bzip2

/-- Standard bzip2 MSB-first CRC-32 polynomial (`src/crc.rs:8`). -/
def CRC32_POLY : UInt32 := 0x04C11DB7

/-- One MSB-first CRC-32 bit step. -/
def crcBit (s : UInt32) : UInt32 :=
  if (s &&& 0x80000000) != 0 then (s <<< 1) ^^^ CRC32_POLY else s <<< 1

/-- One MSB-first CRC-32 byte step (`src/crc.rs:14-24`). -/
def crcByte (s : UInt32) (b : UInt8) : UInt32 :=
  let s0 := s ^^^ (b.toUInt32 <<< 24)
  crcBit (crcBit (crcBit (crcBit (crcBit (crcBit (crcBit (crcBit s0)))))))

/-- CRC-32/BZIP2 register update across a byte list (`src/crc.rs::update_with`). -/
def crcUpdate (s : UInt32) (bs : List UInt8) : UInt32 :=
  bs.foldl crcByte s

/-- Full CRC-32/BZIP2 (`!update(!0, data)`, `src/crc.rs:43-45`). -/
def crc32 (bs : List UInt8) : UInt32 :=
  (crcUpdate 0xFFFFFFFF bs) ^^^ 0xFFFFFFFF

/-- Exact piecewise / tiled composition homomorphism (`src/crc.rs:47-50`). -/
theorem crcUpdate_append (s : UInt32) (a b : List UInt8) :
    crcUpdate s (a ++ b) = crcUpdate (crcUpdate s a) b := by
  simp [crcUpdate, List.foldl_append]

/-- Standard CRC-32/BZIP2 check value (`src/crc.rs:587`: `crc32(b"123456789") == 0xFC89_1918`). -/
theorem crc32_check_123456789 :
    crc32 [0x31, 0x32, 0x33, 0x34, 0x35, 0x36, 0x37, 0x38, 0x39] = 0xFC891918 := by
  have h1 : crcByte 0xFFFFFFFF 0x31 = 0x9EFBCF93 := by decide
  have h2 : crcByte 0x9EFBCF93 0x32 = 0x3FEC5E6A := by decide
  have h3 : crcByte 0x3FEC5E6A 0x33 = 0xD952F164 := by decide
  have h4 : crcByte 0xD952F164 0x34 = 0xA695C4AA := by decide
  have h5 : crcByte 0xA695C4AA 0x35 = 0xBD9AB747 := by decide
  have h6 : crcByte 0xBD9AB747 0x36 = 0xD8F06C8F := by decide
  have h7 : crcByte 0xD8F06C8F 0x37 = 0x0D8A14C4 := by decide
  have h8 : crcByte 0x0D8A14C4 0x38 = 0x49E3C2FB := by decide
  have h9 : crcByte 0x49E3C2FB 0x39 = 0x0376E6E7 := by decide
  simp only [crc32, crcUpdate, List.foldl, h1, h2, h3, h4, h5, h6, h7, h8, h9]
  decide

/-- Empty block CRC-32/BZIP2 is `0`. -/
theorem crc32_nil : crc32 [] = 0x00000000 := by
  decide

end Crc32Bzip2

section InPlaceShiftSafety

/-- A single RLE1 run found in a block's inverted bytes (`src/rle.rs:327`: `type Run = (u32, u8, u8)`). -/
structure RleRun where
  pos : ℕ
  byte : UInt8
  extra : UInt8
  deriving DecidableEq, Repr

/-- Net output-minus-input byte growth across a prefix of runs: `∑ (extra - 1)`
(`src/rle.rs:370`, `src/open/out_tail_tour.rs:221`). -/
def runsExcess : List RleRun → ℤ
  | [] => 0
  | r :: rs => ((r.extra.toNat : ℤ) - 1) + runsExcess rs

/-- High-water mark of prefix growth (`shift = max_{0 ≤ k ≤ R} excess_k`,
`src/rle.rs:368-373`, `src/open/out_tail_tour.rs:219-224`). -/
def runsShiftAux (cur maxSoFar : ℤ) : List RleRun → ℤ
  | [] => maxSoFar
  | r :: rs =>
    let cur' := cur + ((r.extra.toNat : ℤ) - 1)
    runsShiftAux cur' (max maxSoFar cur') rs

/-- Non-negative high-water shift for `runs`. -/
def runsShift (runs : List RleRun) : ℕ :=
  (runsShiftAux 0 0 runs).toNat

private theorem runsShiftAux_ge_max (cur mx : ℤ) (runs : List RleRun) :
    mx ≤ runsShiftAux cur mx runs := by
  induction runs generalizing cur mx with
  | nil => exact le_refl mx
  | cons r rs ih =>
    unfold runsShiftAux
    exact le_trans (le_max_left mx _) (ih _ _)

/-- Inductive prefix bound: whenever `cur ≤ mx`, `runsShiftAux cur mx runs` upper-bounds
`cur + runsExcess (runs.take k)` for every prefix `0 ≤ k ≤ runs.length`. -/
theorem runsShiftAux_ge_prefix_of_le (cur mx : ℤ) (hcm : cur ≤ mx) (runs : List RleRun) :
    ∀ k ≤ runs.length, cur + runsExcess (runs.take k) ≤ runsShiftAux cur mx runs := by
  induction runs generalizing cur mx with
  | nil =>
    intro k hk
    have hk0 : k = 0 := by simp at hk; omega
    subst hk0
    simpa [runsExcess, runsShiftAux] using hcm
  | cons r rs ih =>
    intro k hk
    cases k with
    | zero =>
      simp only [List.take_zero, runsExcess, add_zero]
      exact le_trans hcm (runsShiftAux_ge_max cur mx (r :: rs))
    | succ k' =>
      simp only [List.take_succ_cons, runsExcess, runsShiftAux]
      have hk' : k' ≤ rs.length := by simp at hk; omega
      have hih := ih (cur + ((r.extra.toNat : ℤ) - 1))
        (max mx (cur + ((r.extra.toNat : ℤ) - 1))) (le_max_right _ _) k' hk'
      linarith

/-- Non-negativity of `runsShiftAux 0 0 runs`. -/
theorem runsShiftAux_nonneg (runs : List RleRun) : 0 ≤ runsShiftAux 0 0 runs :=
  runsShiftAux_ge_max 0 0 runs

/-- **High-Water Shift No-Overwrite Theorem** (`src/rle.rs:344-415`,
`src/open/out_tail_tour.rs:219-260`):
For every `k ≤ runs.length`, the cumulative growth `runsExcess (runs.take k)` is at most
`(runsShift runs : ℤ)`. Consequently, at step `k` of the forward in-place expansion where
unread input starts at `src_k = pos_k + shift` and write cursor is `dst_k = pos_k + excess_k`,
we always have **`dst_k ≤ src_k`** (with exact safety margin `src_k - dst_k = shift - excess_k ≥ 0`),
and after writing run `k`'s `4 + extra_k` bytes (`dst_k' = dst_k + 4 + extra_k`) against
`src_k' = src_k + 5`, we STILL have `dst_k' ≤ src_k'`! -/
theorem shift_no_overwrite (runs : List RleRun) (k : ℕ) (hk : k ≤ runs.length) :
    runsExcess (runs.take k) ≤ (runsShift runs : ℤ) := by
  have h0 := runsShiftAux_ge_prefix_of_le 0 0 (le_refl 0) runs k hk
  have hnn := runsShiftAux_nonneg runs
  unfold runsShift
  rw [Int.toNat_of_nonneg hnn]
  simpa using h0

/-- Step-by-step write-cursor safety: if `dst_k = base + runsExcess (runs.take k)` and
`src_k = base + runsShift runs`, then:
1. Before run `k`: `dst_k ≤ src_k`;
2. After expanding run `k` (consuming 5 input bytes and writing `4 + extra_k` output bytes):
   `dst_k + (4 + extra_k) ≤ src_k + 5`. -/
theorem shift_step_cursor_safe (runs : List RleRun) (k : ℕ) (hk : k < runs.length) (base : ℤ) :
    let shift : ℤ := (runsShift runs : ℤ)
    let dst_before := base + runsExcess (runs.take k)
    let src_before := base + shift
    let r := runs[k]
    dst_before ≤ src_before ∧
    dst_before + (4 + (r.extra.toNat : ℤ)) ≤ src_before + 5 := by
  have h1 := shift_no_overwrite runs k (le_of_lt hk)
  have h2 := shift_no_overwrite runs (k + 1) (Nat.succ_le_of_lt hk)
  have htake : runs.take (k + 1) = runs.take k ++ [runs[k]] := List.take_succ_eq_append_getElem hk
  have hex_append : ∀ (l : List RleRun) (x : RleRun),
      runsExcess (l ++ [x]) = runsExcess l + ((x.extra.toNat : ℤ) - 1) := by
    intro l x
    induction l with
    | nil => simp [runsExcess]
    | cons a as ih => simp [runsExcess, ih]; ring
  rw [htake, hex_append] at h2
  constructor <;> linarith

/-- Pure functional expansion of a byte slice given its list of non-overlapping runs
(matching `Expand` in `src/rle.rs:434-489` and the loop in `PageSettlement::settle`). -/
def expandWithRuns (data : List UInt8) : ℕ → List RleRun → List UInt8
  | src, [] => data.drop src
  | src, r :: rs =>
    (data.drop src).take (r.pos - src) ++
      List.replicate (4 + r.extra.toNat) r.byte ++
      expandWithRuns data (r.pos + 5) rs

/-- **Untouched Prefix Theorem** (underpinning `atlas-settle-v6`'s `prefix_len ≤ first_rel` guard):
Every byte strictly before the first run `r0.pos` is emitted verbatim at the front of
`expandWithRuns data 0 (r0 :: rs)`. -/
theorem expandWithRuns_take_before_first (data : List UInt8) (r0 : RleRun) (rs : List RleRun)
    (p : ℕ) (hp : p ≤ r0.pos) (hdata : r0.pos ≤ data.length) :
    (expandWithRuns data 0 (r0 :: rs)).take p = data.take p := by
  unfold expandWithRuns
  simp only [List.drop_zero, Nat.sub_zero, List.append_assoc]
  rw [List.take_append_of_le_length (by rw [List.length_take]; omega),
      List.take_take, Nat.min_eq_left hp]

/-- When `runs = []`, `expandWithRuns data 0 [] = data`. -/
theorem expandWithRuns_nil (data : List UInt8) :
    expandWithRuns data 0 [] = data := by
  simp [expandWithRuns]

/-- Executable `findRuns` matching `src/rle.rs::find_runs_scalar` (`src/rle.rs:514-529`). -/
def findRunsFrom (data : List UInt8) (i : ℕ) : Except RleError (List RleRun) :=
  if h3 : i + 3 < data.length then
    let c := data[i]'(by omega)
    if data[i + 1]'(by omega) = c ∧ data[i + 2]'(by omega) = c ∧ data[i + 3]'(by omega) = c then
      if h4 : i + 4 < data.length then
        let extra := data[i + 4]'h4
        (findRunsFrom data (i + 5)).map (⟨i, c, extra⟩ :: ·)
      else
        .error .runUnfinished
    else
      findRunsFrom data (i + 1)
  else
    .ok []
termination_by data.length - i

abbrev findRuns (data : List UInt8) : Except RleError (List RleRun) :=
  findRunsFrom data 0

private theorem findRunsFrom_pos_ge (data : List UInt8) (j : ℕ) (r0 : RleRun) (rs : List RleRun)
    (hrec : findRunsFrom data j = .ok (r0 :: rs)) : j ≤ r0.pos := by
  induction hrem : data.length - j using Nat.strong_induction_on generalizing j with
  | _ rem ih =>
    unfold findRunsFrom at hrec
    by_cases h3 : j + 3 < data.length
    · rw [dite_eq_left_of_eq_true (eq_true h3)] at hrec
      dsimp only at hrec
      split_ifs at hrec with heq h4
      · cases hsub : findRunsFrom data (j + 5) with
        | error e => rw [hsub] at hrec; cases hrec
        | ok tl =>
          rw [hsub] at hrec
          simp only [Except.map, Except.ok.injEq, List.cons.injEq] at hrec
          rw [← hrec.1]
      · exact Nat.le_trans (Nat.le_succ j) (ih (data.length - (j + 1)) (by omega) (j + 1) hrec rfl)
    · rw [dite_eq_right_of_eq_false (eq_false h3)] at hrec
      cases hrec

/-- Exact equivalence between `findRuns` + `expandWithRuns` and canonical `unrleRef`:
`findRuns data` fails with `runUnfinished` iff `unrleRef data` fails, and when
`findRuns data = .ok runs`, `unrleRef data = .ok (expandWithRuns data 0 runs)`. -/
theorem findRunsFrom_eq_unrleRef (data : List UInt8) (i : ℕ) (hi : i ≤ data.length) :
    (findRunsFrom data i).map (expandWithRuns data i) = unrleRef (data.drop i) := by
  induction hd : data.length - i using Nat.strong_induction_on generalizing i with
  | _ d ih =>
    by_cases hlt : i < data.length
    · rw [unrleRef_drop_step data hlt]
      by_cases h3 : i + 3 < data.length
      · have hunfold : findRunsFrom data i =
            let c := data[i]'(by omega)
            if data[i + 1]'(by omega) = c ∧ data[i + 2]'(by omega) = c ∧ data[i + 3]'(by omega) = c
            then
              if h4 : i + 4 < data.length then
                (findRunsFrom data (i + 5)).map (⟨i, c, data[i + 4]'h4⟩ :: ·)
              else .error .runUnfinished
            else findRunsFrom data (i + 1) := by
          conv_lhs => unfold findRunsFrom
          rw [dite_eq_left_of_eq_true (eq_true h3)]
        dsimp only at hunfold
        split_ifs at hunfold with heq h4
        · have hq : hasQuartetAt data i :=
            ⟨hlt, by omega, by omega, h3, heq.1.symm, heq.1.trans heq.2.1.symm,
              heq.2.1.trans heq.2.2.symm⟩
          rw [hunfold, dite_eq_left_of_eq_true (eq_true hq), dite_eq_left_of_eq_true (eq_true h4)]
          have hih := ih (data.length - (i + 5)) (by omega) (i + 5) (by omega) rfl
          cases hrec : findRunsFrom data (i + 5) with
          | error e =>
            rw [hrec] at hih
            rw [← hih]
            rfl
          | ok rs =>
            rw [hrec] at hih
            rw [← hih]
            simp [Except.map, expandWithRuns]
        · have hq : hasQuartetAt data i :=
            ⟨hlt, by omega, by omega, h3, heq.1.symm, heq.1.trans heq.2.1.symm,
              heq.2.1.trans heq.2.2.symm⟩
          rw [hunfold, dite_eq_left_of_eq_true (eq_true hq), dite_eq_right_of_eq_false (eq_false h4)]
          rfl
        · have hnq : ¬ hasQuartetAt data i := by
            rintro ⟨_, _, _, _, e1, e2, e3⟩
            exact heq ⟨e1.symm, (e1.trans e2).symm, (e1.trans (e2.trans e3)).symm⟩
          rw [hunfold, dite_eq_right_of_eq_false (eq_false hnq)]
          have hih := ih (data.length - (i + 1)) (by omega) (i + 1) (by omega) rfl
          cases hrec : findRunsFrom data (i + 1) with
          | error e =>
            rw [hrec] at hih
            rw [← hih]
            rfl
          | ok rs =>
            rw [hrec] at hih
            rw [← hih]
            simp only [Except.map]
            congr 1
            cases rs with
            | nil =>
              simp only [expandWithRuns, List.drop_eq_getElem_cons hlt]
            | cons r0 rs' =>
              have hr0_ge : i + 1 ≤ r0.pos := findRunsFrom_pos_ge data (i + 1) r0 rs' hrec
              simp only [expandWithRuns]
              have htake_cons : (data.drop i).take (r0.pos - i) =
                  data[i]'hlt :: (data.drop (i + 1)).take (r0.pos - (i + 1)) := by
                rw [List.drop_eq_getElem_cons hlt,
                    show r0.pos - i = (r0.pos - (i + 1)) + 1 by omega,
                    List.take_succ_cons]
              rw [htake_cons, List.cons_append, List.cons_append]
      · conv_lhs => unfold findRunsFrom
        rw [dite_eq_right_of_eq_false (eq_false h3)]
        have hnq : ¬ hasQuartetAt data i := by
          rintro ⟨_, _, _, h3', _⟩; omega
        rw [dite_eq_right_of_eq_false (eq_false hnq)]
        have hno_drop : ¬ hasAnyQuartet (data.drop (i + 1)) := by
          rintro ⟨k, _, _, _, hk3, _⟩
          rw [List.length_drop] at hk3
          omega
        rw [unrleRef_of_no_quartet _ hno_drop]
        simp only [Except.map, expandWithRuns, List.drop_eq_getElem_cons hlt]
    · have heq : i = data.length := by omega
      subst heq
      conv_lhs => unfold findRunsFrom
      rw [dite_eq_right_of_eq_false (eq_false (by omega))]
      simp [Except.map, expandWithRuns, unrleRef]

/-- Exact top-level equivalence between `findRuns` + `expandWithRuns` and `unrleRef`. -/
theorem findRuns_expand_eq_unrleRef (data : List UInt8) :
    (findRuns data).map (expandWithRuns data 0) = unrleRef data := by
  simpa [findRuns] using findRunsFrom_eq_unrleRef data 0 (Nat.zero_le _)

end InPlaceShiftSafety

section SeamAndPrefixCrc

/-- Helper: if `k + 3 < a.length`, then `hasQuartetAt (a ++ b) k ↔ hasQuartetAt a k`. -/
private theorem hasQuartetAt_append_left (a b : List UInt8) {k : ℕ} (hk : k + 3 < a.length) :
    hasQuartetAt (a ++ b) k ↔ hasQuartetAt a k := by
  constructor
  · rintro ⟨h0, h1, h2, h3, e1, e2, e3⟩
    refine ⟨by omega, by omega, by omega, hk, ?_, ?_, ?_⟩
    · simpa [List.getElem_append_left (by omega : k < a.length),
        List.getElem_append_left (by omega : k + 1 < a.length)] using e1
    · simpa [List.getElem_append_left (by omega : k + 1 < a.length),
        List.getElem_append_left (by omega : k + 2 < a.length)] using e2
    · simpa [List.getElem_append_left (by omega : k + 2 < a.length),
        List.getElem_append_left hk] using e3
  · rintro ⟨h0, h1, h2, h3, e1, e2, e3⟩
    refine ⟨by simp; omega, by simp; omega, by simp; omega, by simp; omega, ?_, ?_, ?_⟩
    · simpa [List.getElem_append_left h0, List.getElem_append_left h1] using e1
    · simpa [List.getElem_append_left h1, List.getElem_append_left h2] using e2
    · simpa [List.getElem_append_left h2, List.getElem_append_left h3] using e3

/-- **Clean-Seam Fast Path Theorem** (`src/open/out_tail_tour.rs:174-205`):
Given a chunk `data` split into `commit = data.take commitLen` and `carry = data.drop commitLen`
with `carry.length ≥ 4` (or `rest = []`, the final chunk `last = true`), if `commit` has no
quartet AND the seam `data.drop (commitLen - 3)` has no quartet, then for **every** suffix `rest`:
`unrleRef (data ++ rest) = (unrleRef (carry ++ rest)).map (commit ++ ·)`.
Therefore committing `commit` directly and folding its CRC without expanding RLE1 is exact! -/
theorem seam_clean_splits_unrle (data rest : List UInt8) {commitLen : ℕ}
    (hcle : commitLen ≤ data.length)
    (hcarry : commitLen + 4 ≤ data.length ∨ rest = [])
    (hclean_commit : ¬ hasAnyQuartet (data.take commitLen))
    (hclean_seam : ¬ hasAnyQuartet (data.drop (commitLen - 3))) :
    unrleRef (data ++ rest) =
      (unrleRef (data.drop commitLen ++ rest)).map (data.take commitLen ++ ·) := by
  have hno_in : ∀ k < commitLen, ¬ hasQuartetAt (data ++ rest) k := by
    intro k hk hq
    by_cases hk3 : k + 3 < commitLen
    · have hsplit : data ++ rest = data.take commitLen ++ (data.drop commitLen ++ rest) := by
        rw [← List.append_assoc, List.take_append_drop]
      rw [hsplit] at hq
      have hq' := (hasQuartetAt_append_left (data.take commitLen) _
        (by rw [List.length_take]; omega)).mp hq
      exact hclean_commit ⟨k, hq'⟩
    · have hk_data : k + 3 < data.length := by
        rcases hcarry with hge4 | rfl
        · omega
        · rcases hq with ⟨_, _, _, h3, _⟩
          simpa using h3
      have hq_data := (hasQuartetAt_append_left data rest hk_data).mp hq
      rcases hq_data with ⟨h0, h1, h2, h3, e1, e2, e3⟩
      have hs : commitLen - 3 ≤ k := by omega
      refine hclean_seam ⟨k - (commitLen - 3),
        by rw [List.length_drop]; omega,
        by rw [List.length_drop]; omega,
        by rw [List.length_drop]; omega,
        by rw [List.length_drop]; omega, ?_, ?_, ?_⟩
      · simp only [List.getElem_drop]
        have eq0 : commitLen - 3 + (k - (commitLen - 3)) = k := by omega
        have eq1 : commitLen - 3 + (k - (commitLen - 3) + 1) = k + 1 := by omega
        simpa only [eq0, eq1] using e1
      · simp only [List.getElem_drop]
        have eq1 : commitLen - 3 + (k - (commitLen - 3) + 1) = k + 1 := by omega
        have eq2 : commitLen - 3 + (k - (commitLen - 3) + 2) = k + 2 := by omega
        simpa only [eq1, eq2] using e2
      · simp only [List.getElem_drop]
        have eq2 : commitLen - 3 + (k - (commitLen - 3) + 2) = k + 2 := by omega
        have eq3 : commitLen - 3 + (k - (commitLen - 3) + 3) = k + 3 := by omega
        simpa only [eq2, eq3] using e3
  suffices ∀ i ≤ commitLen,
      unrleRef ((data ++ rest).drop i) =
        (unrleRef ((data ++ rest).drop commitLen)).map
          (((data ++ rest).drop i).take (commitLen - i) ++ ·) by
    have h0 := this 0 (Nat.zero_le _)
    have htake : (data ++ rest).take commitLen = data.take commitLen :=
      List.take_append_of_le_length hcle
    have hdrop : (data ++ rest).drop commitLen = data.drop commitLen ++ rest :=
      List.drop_append_of_le_length hcle
    simpa [htake, hdrop] using h0
  intro i hi
  induction hd : commitLen - i using Nat.strong_induction_on generalizing i with
  | _ d ih =>
    by_cases hlt : i < commitLen
    · have hi_len : i < (data ++ rest).length := by simp; omega
      rw [unrleRef_drop_step (data ++ rest) hi_len,
          dite_eq_right_of_eq_false (eq_false (hno_in i hlt))]
      rw [ih (commitLen - (i + 1)) (by omega) (i + 1) (by omega) rfl]
      cases unrleRef ((data ++ rest).drop commitLen) with
      | error e => rfl
      | ok out =>
        simp only [Except.map]
        congr 1
        rw [List.drop_eq_getElem_cons hi_len, ← hd,
            show commitLen - i = (commitLen - (i + 1)) + 1 by omega,
            List.take_succ_cons, List.cons_append]
    · have hd0 : d = 0 := by omega
      have heq : i = commitLen := by omega
      subst hd0
      rw [heq]
      cases h : unrleRef ((data ++ rest).drop commitLen) <;> simp [Except.map]

/-- **`atlas-settle-v6` Prefix-CRC Hand-Back Reuse Theorem** (`src/open/out_tail_tour.rs:265-272`,
`src/crc.rs:535-561`):
When `CleanRle1Result::Quartet { prefixLen, prefixCrc }` returns the exact CRC
`prefixCrc = crcUpdate oldCrc (data.take prefixLen)` AND the reuse guard
`prefixLen ≤ firstRel ∧ prefixLen ≤ committed.length` holds (with `committed` produced by
in-place expansion whose first run starts at `firstRel`), then resuming CRC calculation from
`prefixCrc` over `committed.drop prefixLen` produces identically `crcUpdate oldCrc committed`! -/
theorem prefix_crc_reuse_sound (oldCrc : UInt32) (data committed : List UInt8)
    (prefixLen : ℕ)
    (hprefix_eq : committed.take prefixLen = data.take prefixLen) :
    crcUpdate (crcUpdate oldCrc (data.take prefixLen)) (committed.drop prefixLen) =
      crcUpdate oldCrc committed := by
  rw [← hprefix_eq, ← crcUpdate_append, List.take_append_drop]

/-- Direct corollary instantiating `prefix_crc_reuse_sound` on `expandWithRuns` under
`prefixLen ≤ r0.pos` (`prefix_len <= first_rel` in `out_tail_tour.rs:266`). -/
theorem prefix_crc_reuse_expandWithRuns (oldCrc : UInt32) (data : List UInt8)
    (r0 : RleRun) (rs : List RleRun) (prefixLen commitLen : ℕ)
    (hguard1 : prefixLen ≤ r0.pos) (hguard2 : prefixLen ≤ commitLen)
    (hr0_le : r0.pos ≤ data.length) :
    let expanded := expandWithRuns data 0 (r0 :: rs)
    let committed := expanded.take commitLen
    let prefixCrc := crcUpdate oldCrc (data.take prefixLen)
    crcUpdate prefixCrc (committed.drop prefixLen) = crcUpdate oldCrc committed := by
  intro expanded committed prefixCrc
  have htake : committed.take prefixLen = data.take prefixLen := by
    simp only [committed, List.take_take, Nat.min_eq_left hguard2]
    exact expandWithRuns_take_before_first data r0 rs prefixLen hguard1 hr0_le
  exact prefix_crc_reuse_sound oldCrc data committed prefixLen htake

/-- Constructive necessity witness for the `prefix_len ≤ first_rel` guard (`src/crc.rs:537-539`):
When a quartet starts at `first_rel = 2 < prefix_len = 7` (e.g. `[1, 2, 7, 7, 7, 7, 0]` expands
to `[1, 2, 7, 7, 7, 7]` of length 6), the raw 7-byte prefix CRC differs from the expanded
6-byte output CRC, so skipping the `prefix_len ≤ first_rel` guard would corrupt the block CRC! -/
theorem prefix_crc_guard_necessary :
    let data : List UInt8 := [1, 2, 7, 7, 7, 7, 0]
    let expanded : List UInt8 := [1, 2, 7, 7, 7, 7]
    unrleRef data = .ok expanded ∧
    crcUpdate 0xFFFFFFFF data ≠ crcUpdate 0xFFFFFFFF expanded := by
  constructor
  · simp [unrleRef, Except.map]
  · have h1 : crcByte 0xFFFFFFFF 1 = 0x4AC9A203 := by decide
    have h2 : crcByte 0x4AC9A203 2 = 0xDB2C9ECF := by decide
    have h3 : crcByte 0xDB2C9ECF 7 = 0x08091F8D := by decide
    have h4 : crcByte 0x08091F8D 7 = 0x315030BD := by decide
    have h5 : crcByte 0x315030BD 7 = 0x9E849D22 := by decide
    have h6 : crcByte 0x9E849D22 7 = 0x8349E991 := by decide
    have h7 : crcByte 0x8349E991 0 = 0x2DA65737 := by decide
    simp only [crcUpdate, List.foldl, h1, h2, h3, h4, h5, h6, h7]
    decide

end SeamAndPrefixCrc

section RunsCarryBranch

/-- All complete 5-byte runs in `data[i..]`, matching `find_runs`'s populated `runs` vector even
when `last = false` and `find_runs` returns `Err(RunUnfinished)` on a trailing 4-byte quartet at
`data.length - 4` (`src/open/out_tail_tour.rs:208-212`). -/
def findCompleteRunsFrom (data : List UInt8) (i : ℕ) : List RleRun :=
  if h3 : i + 3 < data.length then
    let c := data[i]'(by omega)
    if data[i + 1]'(by omega) = c ∧ data[i + 2]'(by omega) = c ∧ data[i + 3]'(by omega) = c then
      if h4 : i + 4 < data.length then
        ⟨i, c, data[i + 4]'h4⟩ :: findCompleteRunsFrom data (i + 5)
      else
        []
    else
      findCompleteRunsFrom data (i + 1)
  else
    []
termination_by data.length - i

abbrev findCompleteRuns (data : List UInt8) : List RleRun :=
  findCompleteRunsFrom data 0

/-- End byte offset in `data` immediately past the last complete run (`0` if `runs = []`). -/
def lastRunEnd (runs : List RleRun) : ℕ :=
  match runs.getLast? with
  | none => 0
  | some r => r.pos + 5

/-- Expanded output of `data[src..rawEnd]` given all complete runs inside `[src, rawEnd]`,
matching `&out[at..*d - carry]` in `PageSettlement::settle` (`src/open/out_tail_tour.rs:243-262`). -/
def expandPrefix (data : List UInt8) (src rawEnd : ℕ) : List RleRun → List UInt8
  | [] => (data.drop src).take (rawEnd - src)
  | r :: rs =>
    (data.drop src).take (r.pos - src) ++
      List.replicate (4 + r.extra.toNat) r.byte ++
      expandPrefix data (r.pos + 5) rawEnd rs

private theorem findCompleteRunsFrom_pos_ge (data : List UInt8) (j : ℕ) :
    ∀ r ∈ findCompleteRunsFrom data j, j ≤ r.pos ∧ r.pos + 5 ≤ data.length := by
  induction hrem : data.length - j using Nat.strong_induction_on generalizing j with
  | _ rem ih =>
    intro r hr
    unfold findCompleteRunsFrom at hr
    by_cases h3 : j + 3 < data.length
    · rw [dite_eq_left_of_eq_true (eq_true h3)] at hr
      dsimp only at hr
      split_ifs at hr with heq h4
      · simp only [List.mem_cons] at hr
        rcases hr with rfl | htail
        · dsimp only; exact ⟨le_refl j, by omega⟩
        · obtain ⟨hge, hle⟩ := ih (data.length - (j + 5)) (by omega) (j + 5) rfl r htail
          exact ⟨by omega, hle⟩
      · simp at hr
      · obtain ⟨hge, hle⟩ := ih (data.length - (j + 1)) (by omega) (j + 1) rfl r hr
        exact ⟨by omega, hle⟩
    · rw [dite_eq_right_of_eq_false (eq_false h3)] at hr
      simp at hr

private theorem lastRunEnd_cons (r : RleRun) (rs : List RleRun) :
    lastRunEnd (r :: rs) = match rs with | [] => r.pos + 5 | _ :: _ => lastRunEnd rs := by
  cases rs <;> simp [lastRunEnd]

private theorem lastRunEnd_ge_of_ne_nil (data : List UInt8) (j : ℕ)
    (r : RleRun) (rs : List RleRun) (h : findCompleteRunsFrom data j = r :: rs) :
    j + 5 ≤ lastRunEnd (r :: rs) := by
  have hne : r :: rs ≠ [] := List.cons_ne_nil r rs
  have hmem : (r :: rs).getLast hne ∈ findCompleteRunsFrom data j := by
    rw [h]; exact List.getLast_mem hne
  have hge := (findCompleteRunsFrom_pos_ge data j _ hmem).1
  unfold lastRunEnd
  rw [List.getLast?_eq_some_getLast hne]
  dsimp only
  omega

/-- **General Runs-Branch Carry-Shrinking Theorem** (`src/open/out_tail_tour.rs:208-262`):
For ANY chunk `data` and ANY future suffix `rest`, collecting all complete runs
`runs = findCompleteRunsFrom data i` and shrinking the carry to
`carryLen = min 4 (data.length - max i (lastRunEnd runs))` (matching
`carry = carry_default.min(end - src)` in `out_tail_tour.rs:258`) commits `expandPrefix` and
keeps ONLY raw unexpanded trailing bytes `data.drop (data.length - carryLen)` in the carry,
preserving exact `unrleRef` semantics across chunk boundaries — even when `find_runs` encounters
a mid-block unfinished 4-byte quartet at the end of `data`! -/
theorem findCompleteRunsFrom_splits_unrle (data rest : List UInt8) (i : ℕ) (hi : i ≤ data.length) :
    let runs := findCompleteRunsFrom data i
    let endPos := max i (lastRunEnd runs)
    let carryLen := min 4 (data.length - endPos)
    let commitRawEnd := data.length - carryLen
    unrleRef (data.drop i ++ rest) =
      (unrleRef (data.drop commitRawEnd ++ rest)).map
        (expandPrefix data i commitRawEnd runs ++ ·) := by
  induction hd : data.length - i using Nat.strong_induction_on generalizing i with
  | _ d ih =>
    intro runs endPos carryLen commitRawEnd
    have hdrop_app : ∀ k ≤ data.length, (data ++ rest).drop k = data.drop k ++ rest :=
      fun k hk => List.drop_append_of_le_length hk
    by_cases h3 : i + 3 < data.length
    · have hlt : i < data.length := by omega
      have hunfold : runs =
          let c := data[i]'hlt
          if data[i + 1]'(by omega) = c ∧ data[i + 2]'(by omega) = c ∧ data[i + 3]'(by omega) = c
          then
            if h4 : i + 4 < data.length then
              ⟨i, c, data[i + 4]'h4⟩ :: findCompleteRunsFrom data (i + 5)
            else []
          else findCompleteRunsFrom data (i + 1) := by
        change findCompleteRunsFrom data i = _
        conv_lhs => unfold findCompleteRunsFrom
        rw [dite_eq_left_of_eq_true (eq_true h3)]
      dsimp only at hunfold
      split_ifs at hunfold with heq h4
      · -- Complete run at `i`: consumes 5 bytes, emits `4 + extra`, recurses at `i + 5`.
        set rs := findCompleteRunsFrom data (i + 5)
        have hih := ih (data.length - (i + 5)) (by omega) (i + 5) (by omega) rfl
        have hend_eq : endPos = max (i + 5) (lastRunEnd rs) := by
          simp only [endPos, hunfold, lastRunEnd_cons]
          cases hrs : rs with
          | nil =>
            simp only [lastRunEnd, List.getLast?_nil]
            omega
          | cons r' rs' =>
            dsimp only
            have hge := lastRunEnd_ge_of_ne_nil data (i + 5) r' rs' hrs
            omega
        have hcommit_eq : commitRawEnd = data.length - min 4 (data.length - max (i + 5) (lastRunEnd rs)) := by
          simp only [commitRawEnd, carryLen, hend_eq]
        have hq : hasQuartetAt (data ++ rest) i := by
          refine ⟨by simp; omega, by simp; omega, by simp; omega, by simp; omega, ?_, ?_, ?_⟩
          · simp [List.getElem_append_left hlt, List.getElem_append_left (by omega : i + 1 < data.length),
              heq.1.symm]
          · simp [List.getElem_append_left (by omega : i + 1 < data.length),
              List.getElem_append_left (by omega : i + 2 < data.length), heq.1, heq.2.1]
          · simp [List.getElem_append_left (by omega : i + 2 < data.length),
              List.getElem_append_left h3, heq.2.1, heq.2.2]
        rw [← hdrop_app i hi, unrleRef_drop_step (data ++ rest) (by simp; omega),
            dite_eq_left_of_eq_true (eq_true hq),
            dite_eq_left_of_eq_true (eq_true (by simp; omega : i + 4 < (data ++ rest).length)),
            hdrop_app (i + 5) (by omega), hih]
        rw [List.getElem_append_left hlt, List.getElem_append_left h4]
        simp only [hunfold, hcommit_eq, expandPrefix, Nat.sub_self, List.take_zero, List.nil_append]
        cases hres : unrleRef (data.drop (data.length - min 4 (data.length - max (i + 5) (lastRunEnd rs))) ++ rest) with
        | error e => rfl
        | ok out => simp [Except.map, List.append_assoc, rs]
      · -- Unfinished quartet at `i = data.length - 4`: `runs = []`, `commitRawEnd = i`.
        have hcommit_i : commitRawEnd = i := by
          have : runs = [] := hunfold
          simp only [commitRawEnd, carryLen, endPos, this, lastRunEnd, List.getLast?_nil]
          omega
        simp only [hunfold, hcommit_i, expandPrefix, Nat.sub_self, List.take_zero, List.nil_append]
        cases h : unrleRef (data.drop i ++ rest) <;> simp [Except.map]
      · -- No quartet at `i`: recurse at `i + 1`.
        set rs := findCompleteRunsFrom data (i + 1)
        by_cases hlast4 : i + 4 = data.length ∧ rs = []
        · -- `i = data.length - 4` and no runs: `commitRawEnd = i`, nothing committed here.
          rcases hlast4 with ⟨heq4, hrs_nil⟩
          have hcommit_i : commitRawEnd = i := by
            have : runs = [] := hunfold.trans hrs_nil
            simp only [commitRawEnd, carryLen, endPos, this, lastRunEnd, List.getLast?_nil]
            omega
          simp only [hunfold, hrs_nil, hcommit_i, expandPrefix, Nat.sub_self, List.take_zero,
            List.nil_append]
          cases h : unrleRef (data.drop i ++ rest) <;> simp [Except.map]
        · -- Either `i + 4 < data.length` or `rs ≠ []`: `commitRawEnd` agrees with `i + 1`!
          have hcommit_eq :
              commitRawEnd = data.length - min 4 (data.length - max (i + 1) (lastRunEnd rs)) := by
            simp only [commitRawEnd, carryLen, endPos, hunfold]
            cases hrs : rs with
            | nil =>
              simp only [lastRunEnd, List.getLast?_nil]
              have : i + 4 < data.length := by
                by_contra hge
                exact hlast4 ⟨by omega, hrs⟩
              omega
            | cons r' rs' =>
              have hge := lastRunEnd_ge_of_ne_nil data (i + 1) r' rs' hrs
              omega
          have hnq : ¬ hasQuartetAt (data ++ rest) i := by
            intro hq
            have hqd := (hasQuartetAt_append_left data rest h3).mp hq
            rcases hqd with ⟨_, _, _, _, e1, e2, e3⟩
            exact heq ⟨e1.symm, (e1.trans e2).symm, (e1.trans (e2.trans e3)).symm⟩
          have hih := ih (data.length - (i + 1)) (by omega) (i + 1) (by omega) rfl
          rw [← hdrop_app i hi, unrleRef_drop_step (data ++ rest) (by simp; omega),
              dite_eq_right_of_eq_false (eq_false hnq),
              hdrop_app (i + 1) (by omega), hih, List.getElem_append_left hlt]
          simp only [hunfold, hcommit_eq]
          cases hres : unrleRef (data.drop (data.length - min 4 (data.length - max (i + 1) (lastRunEnd rs))) ++ rest) with
          | error e => rfl
          | ok out =>
            simp only [Except.map]
            congr 1
            cases hrs : rs with
            | nil =>
              have hrs' : findCompleteRunsFrom data (i + 1) = [] := hrs
              rw [hrs']
              simp only [expandPrefix, lastRunEnd, List.getLast?_nil]
              have hlt4 : i + 4 < data.length := by
                by_contra hge
                exact hlast4 ⟨by omega, hrs⟩
              have htake_cons :
                  (data.drop i).take (data.length - min 4 (data.length - max (i + 1) 0) - i) =
                    data[i]'hlt ::
                      (data.drop (i + 1)).take (data.length - min 4 (data.length - max (i + 1) 0) - (i + 1)) := by
                rw [List.drop_eq_getElem_cons hlt,
                    show data.length - min 4 (data.length - max (i + 1) 0) - i =
                      (data.length - min 4 (data.length - max (i + 1) 0) - (i + 1)) + 1 by omega,
                    List.take_succ_cons]
              rw [htake_cons, List.cons_append]
            | cons r0 rs' =>
              have hrs' : findCompleteRunsFrom data (i + 1) = r0 :: rs' := hrs
              have hr0_ge : i + 1 ≤ r0.pos :=
                (findCompleteRunsFrom_pos_ge data (i + 1) r0 (by rw [hrs']; exact List.mem_cons_self ..)).1
              rw [hrs']
              simp only [expandPrefix]
              have htake_cons : (data.drop i).take (r0.pos - i) =
                  data[i]'hlt :: (data.drop (i + 1)).take (r0.pos - (i + 1)) := by
                rw [List.drop_eq_getElem_cons hlt,
                    show r0.pos - i = (r0.pos - (i + 1)) + 1 by omega,
                    List.take_succ_cons]
              rw [htake_cons, List.cons_append, List.cons_append, List.cons_append]
    · -- Fewer than 4 bytes left: `runs = []`, `commitRawEnd = i`, nothing committed here.
      have hnil : runs = [] := by
        change findCompleteRunsFrom data i = []
        conv_lhs => unfold findCompleteRunsFrom
        rw [dite_eq_right_of_eq_false (eq_false h3)]
      have hcommit_i : commitRawEnd = i := by
        simp only [commitRawEnd, carryLen, endPos, hnil, lastRunEnd, List.getLast?_nil]
        omega
      simp only [hnil, hcommit_i, expandPrefix, Nat.sub_self, List.take_zero, List.nil_append]
      cases h : unrleRef (data.drop i ++ rest) <;> simp [Except.map]

end RunsCarryBranch

section PageSettlementStateMachine

/-- Outcome of `Arena::try_walk_settle` (`src/open/out_tail_tour.rs:31-35`). -/
inductive SettleOutcome
  | notApplied
  | finished (out : List UInt8) (crc : UInt32)
  | retryFromRuns
  deriving DecidableEq, Repr

/-- Abstract state of `PageSettlement` (`src/open/out_tail_tour.rs:109-116`):
- `committed`: RLE1-expanded bytes already finalized and folded into `crc`;
- `carry`: raw unexpanded trailing bytes (`≤ 4`) held across chunk boundaries;
- `crc`: running CRC-32/BZIP2 register (`crcUpdate 0xFFFFFFFF committed`). -/
structure SettleState where
  committed : List UInt8
  carry : List UInt8
  crc : UInt32
  deriving DecidableEq, Repr

/-- Initial `PageSettlement` state (`out_tail_tour.rs:120-128`). -/
def SettleState.init : SettleState :=
  { committed := [], carry := [], crc := 0xFFFFFFFF }

/-- Global semantic invariant of `PageSettlement` against full raw block `target`:
for the remaining unspelled raw bytes `rem`, decoding `st.carry ++ rem` and prepending
`st.committed` matches `unrleRef target`, and `st.crc` is the exact CRC register of
`st.committed`. -/
def SettleState.Inv (st : SettleState) (rem target : List UInt8) : Prop :=
  (unrleRef (st.carry ++ rem)).map (st.committed ++ ·) = unrleRef target ∧
  st.crc = crcUpdate 0xFFFFFFFF st.committed

theorem SettleState.init_inv (target : List UInt8) :
    SettleState.init.Inv target target := by
  unfold SettleState.Inv SettleState.init
  refine ⟨?_, rfl⟩
  cases h : unrleRef target <;> simp [Except.map, h]

/-- One fast-path clean chunk settlement step (`out_tail_tour.rs:170-205`):
appends a new raw chunk `chunk` to `carry` (leaving `rem'`), verifies the `commitLen` prefix
and `≤ 7`-byte seam are quartet-free, commits `data.take commitLen`, updates `crc`, and keeps
`data.drop commitLen` as the new carry. -/
def SettleState.stepClean (st : SettleState) (chunk : List UInt8) (commitLen : ℕ) : SettleState :=
  let data := st.carry ++ chunk
  let commit := data.take commitLen
  let nextCarry := data.drop commitLen
  { committed := st.committed ++ commit
    carry := nextCarry
    crc := crcUpdate st.crc commit }

/-- Fast-path chunk settlement preserves `SettleState.Inv` for any remaining suffix `rem'`. -/
theorem SettleState.stepClean_inv {st : SettleState} {chunk rem' target : List UInt8}
    (hinv : st.Inv (chunk ++ rem') target)
    {commitLen : ℕ} (hcle : commitLen ≤ (st.carry ++ chunk).length)
    (hcarry : commitLen + 4 ≤ (st.carry ++ chunk).length ∨ rem' = [])
    (hclean_commit : ¬ hasAnyQuartet ((st.carry ++ chunk).take commitLen))
    (hclean_seam : ¬ hasAnyQuartet ((st.carry ++ chunk).drop (commitLen - 3))) :
    (st.stepClean chunk commitLen).Inv rem' target := by
  rcases hinv with ⟨hunrle, hcrc⟩
  have hsplit := seam_clean_splits_unrle (st.carry ++ chunk) rem' hcle hcarry
    hclean_commit hclean_seam
  rw [List.append_assoc] at hsplit
  unfold SettleState.Inv SettleState.stepClean
  dsimp only
  refine ⟨?_, ?_⟩
  · rw [← hunrle, hsplit]
    cases unrleRef ((st.carry ++ chunk).drop commitLen ++ rem') with
    | error e => rfl
    | ok out => simp [Except.map, List.append_assoc]
  · rw [hcrc, ← crcUpdate_append]

/-- General `find_runs` + carry-shrinking chunk settlement step (`out_tail_tour.rs:208-273`):
expands all complete runs in `data = st.carry ++ chunk`, shrinks carry to
`min 4 (data.length - lastRunEnd runs)`, commits `expandPrefix`, and folds its CRC. -/
def SettleState.stepRuns (st : SettleState) (chunk : List UInt8) : SettleState :=
  let data := st.carry ++ chunk
  let runs := findCompleteRuns data
  let carryLen := min 4 (data.length - lastRunEnd runs)
  let commitRawEnd := data.length - carryLen
  let commit := expandPrefix data 0 commitRawEnd runs
  let nextCarry := data.drop commitRawEnd
  { committed := st.committed ++ commit
    carry := nextCarry
    crc := crcUpdate st.crc commit }

/-- The general `find_runs` + carry-shrinking branch preserves `SettleState.Inv` for ANY chunk
and ANY remaining suffix `rem'` (including when a mid-block unfinished quartet lies at the end
of `st.carry ++ chunk`). -/
theorem SettleState.stepRuns_inv {st : SettleState} {chunk rem' target : List UInt8}
    (hinv : st.Inv (chunk ++ rem') target) :
    (st.stepRuns chunk).Inv rem' target := by
  rcases hinv with ⟨hunrle, hcrc⟩
  have hsplit := findCompleteRunsFrom_splits_unrle (st.carry ++ chunk) rem' 0 (Nat.zero_le _)
  simp only [List.drop_zero, Nat.zero_max] at hsplit
  rw [List.append_assoc] at hsplit
  unfold SettleState.Inv SettleState.stepRuns findCompleteRuns
  dsimp only
  refine ⟨?_, ?_⟩
  · rw [← hunrle, hsplit]
    cases unrleRef ((st.carry ++ chunk).drop
        ((st.carry ++ chunk).length -
          min 4 ((st.carry ++ chunk).length - lastRunEnd (findCompleteRunsFrom (st.carry ++ chunk) 0))) ++
        rem') with
    | error e => rfl
    | ok out => simp [Except.map, List.append_assoc]
  · rw [hcrc, ← crcUpdate_append]

/-- Final settlement (`last = true`, `rem = []`, `out_tail_tour.rs:142-148`):
decodes all remaining `st.carry` bytes via `unrleRef`, returning `.finished` with exact
output and finalized CRC-32, or `.retryFromRuns` on `runUnfinished` so the caller reaches
the stock `ErrorKind::RunUnfinished` path. -/
def SettleState.complete (st : SettleState) : SettleOutcome :=
  match unrleRef st.carry with
  | .error .runUnfinished => .retryFromRuns
  | .ok tailOut =>
    let full := st.committed ++ tailOut
    let finalCrc := (crcUpdate st.crc tailOut) ^^^ 0xFFFFFFFF
    .finished full finalCrc

/-- Completion soundness: when `st.Inv [] target`, `st.complete`:
- returns `.finished out crc` iff `unrleRef target = .ok out`, with `crc = crc32 out`;
- returns `.retryFromRuns` iff `unrleRef target = .error .runUnfinished`! -/
theorem SettleState.complete_sound {st : SettleState} {target : List UInt8}
    (hinv : st.Inv [] target) :
    match st.complete with
    | .finished out crc => unrleRef target = .ok out ∧ crc = crc32 out
    | .retryFromRuns => unrleRef target = .error .runUnfinished
    | .notApplied => False := by
  rcases hinv with ⟨hunrle, hcrc⟩
  rw [List.append_nil] at hunrle
  unfold SettleState.complete
  cases h : unrleRef st.carry with
  | error e =>
    cases e
    rw [h] at hunrle
    exact hunrle.symm
  | ok tailOut =>
    rw [h] at hunrle
    simp only [Except.map] at hunrle
    refine ⟨hunrle.symm, ?_⟩
    rw [hcrc, ← crcUpdate_append]
    rfl

/-- Unified `SettleOutcome` dispatch matching `src/open.rs:843-872`:
`finished` returns the settled bytes and CRC directly; `notApplied` and `retryFromRuns`
run the stock `unrleRef` + `crc32` fallback over the reconstructed tour. -/
def resolveSettleOutcome (outcome : SettleOutcome) (raw : List UInt8) :
    Except RleError (List UInt8 × UInt32) :=
  match outcome with
  | .finished out crc => .ok (out, crc)
  | .notApplied => (unrleRef raw).map (fun out => (out, crc32 out))
  | .retryFromRuns => (unrleRef raw).map (fun out => (out, crc32 out))

/-- Whenever `outcome` is sound (`finished out crc → unrleRef raw = .ok out ∧ crc = crc32 out`),
`resolveSettleOutcome outcome raw` equals `(unrleRef raw).map (fun out => (out, crc32 out))`
on EVERY input — including malformed blocks raising `RleError.runUnfinished`! -/
theorem resolveSettleOutcome_sound (outcome : SettleOutcome) (raw : List UInt8)
    (hsound : ∀ out crc, outcome = .finished out crc →
      unrleRef raw = .ok out ∧ crc = crc32 out) :
    resolveSettleOutcome outcome raw =
      (unrleRef raw).map (fun out => (out, crc32 out)) := by
  cases outcome with
  | notApplied => rfl
  | retryFromRuns => rfl
  | finished out crc =>
    obtain ⟨hout, hcrc⟩ := hsound out crc rfl
    simp [resolveSettleOutcome, hout, hcrc, Except.map]

end PageSettlementStateMachine

end LeanBwt.Settlement
