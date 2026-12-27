module

public import Mathlib.Data.Nat.Basic
public import Mathlib.Order.MinMax
public import Mathlib.Algebra.Order.Group.Int
public import Mathlib.Tactic.Set
public import LeanBwt.BackEnd.Error

/-!
# bzip2 Phase 5: RLE1 Decoding, Run Planning, In-Place Shift, Streaming Expand, and Roundtrip

Concrete executable Lean 4 formalization of every RLE1 algorithm shipped in `src/rle.rs`
and the RLE1 quartet filter in `src/crc.rs`:

1. **`unrle` & `unrleScalarFrom`**: exact reference matching `src/rle.rs:unrle_scalar`,
   with explicit `ErrorKind.runUnfinished` when the input ends on 4 equal bytes with no count.
2. **`findRuns`, `expandFromRuns`, `planRle1`**: exact mirror of `src/rle.rs:find_runs_scalar`
   and `plan`, proving:
   - `findRuns` errors iff `unrle` errors (`ErrorKind.runUnfinished`);
   - `expandFromRuns rle 0 runs = out`;
   - `out.length = rle.length - runs.length + ∑ extra` (`plan_length_eq`);
   - `rle.length - rle.length / 5 ≤ out.length` (`unrle_length_lower_bound`, justifying the
     `room!` capacity test in `src/rle.rs:121-125`).
3. **In-place shift safety (`unrle_in_place`, `src/rle.rs:349-416`)**:
   proves that shifting `rle[first..n]` up by `shift = max(0, max_k ∑_{j < k} (extra_j - 1))`
   maintains `dst_k ≤ src_k` before every literal copy and after every run fill, so forward
   in-place expansion never overwrites unread input bytes and produces `unrle rle` byte-for-byte.
4. **Piecewise streaming `Expand` (`src/rle.rs:434-489`)**:
   proves draining `ExpandState` in arbitrary chunk sizes concatenates to `unrle rle`.
5. **Quartet predicate & SIMD bitmask (`src/rle.rs:160-162`, `src/crc.rs:239-344`)**:
   proves `hasRle1Quartet data = false → unrle data = .ok data`, adjacency mask
   `m &&& (m >>> 1) &&& (m >>> 2)` equivalence, and 64-byte cross-seam completeness.
6. **RLE1 encoder & constructive roundtrip (`rle1Encode`)**:
   proves `∀ raw : List UInt8, unrle (rle1Encode raw) = .ok raw` and
   `raw ≠ [] → rle1Encode raw ≠ []`.
-/

@[expose] public section

namespace LeanBwt.BackEnd

/-- A single RLE1 run found in a BWT-inverted block (`src/rle.rs:type Run = (u32, u8, u8)`). -/
structure RleRun where
  pos : Nat
  byte : UInt8
  extra : UInt8
  deriving BEq, DecidableEq, Repr

/-! ## 1. Reference RLE1 decoder (`unrle`) and index-based `unrleScalarFrom` -/

/-- Reference RLE1 decoder matching `src/rle.rs:unrle_scalar`:
4 equal bytes followed by `extra` emit `4 + extra` copies; 4 equal bytes at EOF return
`ErrorKind.runUnfinished`; all other bytes emit literally. -/
def unrle : List UInt8 → Except ErrorKind (List UInt8)
  | [] => .ok []
  | [a] => .ok [a]
  | [a, b] => .ok [a, b]
  | [a, b, c] => .ok [a, b, c]
  | a :: b :: c :: d :: rest =>
    if a == b && b == c && c == d then
      match rest with
      | [] => .error .runUnfinished
      | extra :: tail =>
        (unrle tail).map (List.replicate (4 + extra.toNat) a ++ ·)
    else
      (unrle (b :: c :: d :: rest)).map (a :: ·)
termination_by xs => xs.length

theorem unrle_nil : unrle [] = .ok [] := by simp [unrle]

theorem unrle_quartet_nil (a : UInt8) : unrle [a, a, a, a] = .error .runUnfinished := by
  simp [unrle]

theorem unrle_quartet_cons (a extra : UInt8) (tail : List UInt8) :
    unrle (a :: a :: a :: a :: extra :: tail) =
      (unrle tail).map (List.replicate (4 + extra.toNat) a ++ ·) := by
  simp [unrle]

theorem unrle_lit_short1 (a : UInt8) : unrle [a] = .ok [a] := by simp [unrle]

theorem unrle_lit_short2 (a b : UInt8) : unrle [a, b] = .ok [a, b] := by simp [unrle]

theorem unrle_lit_short3 (a b c : UInt8) : unrle [a, b, c] = .ok [a, b, c] := by simp [unrle]

theorem unrle_lit_ne (a b c d : UInt8) (rest : List UInt8)
    (hne : ¬(a = b ∧ b = c ∧ c = d)) :
    unrle (a :: b :: c :: d :: rest) = (unrle (b :: c :: d :: rest)).map (a :: ·) := by
  have hcond : (a == b && b == c && c == d) = false := by
    cases hab : (a == b) <;> cases hbc : (b == c) <;> cases hcd : (c == d) <;> simp_all
  rw [unrle.eq_def]
  simp only [hcond, Bool.false_eq_true, ↓reduceIte]

/-- Index-based loop directly mirroring `src/rle.rs:unrle_scalar(rle, out, i)`. -/
def unrleScalarFrom (rle : List UInt8) (i : Nat) : Except ErrorKind (List UInt8) :=
  if h0 : i < rle.length then
    let c := rle[i]
    if h3 : i + 3 < rle.length then
      if rle[i + 1] == c && rle[i + 2] == c && rle[i + 3] == c then
        if h4 : i + 4 < rle.length then
          let extra := rle[i + 4]
          (unrleScalarFrom rle (i + 5)).map (List.replicate (4 + extra.toNat) c ++ ·)
        else
          .error .runUnfinished
      else
        (unrleScalarFrom rle (i + 1)).map (c :: ·)
    else
      (unrleScalarFrom rle (i + 1)).map (c :: ·)
  else
    .ok []
termination_by rle.length - i

private theorem drop_eq_cons_four {α : Type*} {xs : List α} {i : Nat} (h3 : i + 3 < xs.length) :
    xs.drop i = xs[i] :: xs[i + 1] :: xs[i + 2] :: xs[i + 3] :: xs.drop (i + 4) := by
  rw [List.drop_eq_getElem_cons (by omega),
      List.drop_eq_getElem_cons (by omega),
      List.drop_eq_getElem_cons (by omega),
      List.drop_eq_getElem_cons h3]

private theorem quartet_beq_equiv (a b c d : UInt8) :
    (b == a && c == a && d == a) = (a == b && b == c && c == d) := by
  apply Bool.eq_iff_iff.mpr
  simp only [Bool.and_eq_true, beq_iff_eq]
  constructor
  · rintro ⟨⟨h1, h2⟩, h3⟩; exact ⟨⟨h1.symm, h1.trans h2.symm⟩, h2.trans h3.symm⟩
  · rintro ⟨⟨h1, h2⟩, h3⟩; exact ⟨⟨h1.symm, (h1.trans h2).symm⟩, (h1.trans (h2.trans h3)).symm⟩

/-- Exact equivalence between the index loop `unrleScalarFrom` and structural `unrle`. -/
theorem unrleScalarFrom_eq_unrle (rle : List UInt8) (i : Nat) :
    unrleScalarFrom rle i = unrle (rle.drop i) := by
  induction hk : rle.length - i using Nat.strong_induction_on generalizing i with
  | _ k ih =>
    unfold unrleScalarFrom
    split
    · rename_i h0
      dsimp only
      split
      · rename_i h3
        have hdrop4 := drop_eq_cons_four h3
        rw [hdrop4]
        conv_rhs => rw [unrle.eq_def]
        dsimp only
        rw [quartet_beq_equiv]
        split
        · rename_i hq
          split
          · rename_i h4
            rw [List.drop_eq_getElem_cons h4]
            dsimp only
            rw [ih (rle.length - (i + 5)) (by omega) (i + 5) rfl]
          · rename_i h4
            have hnil : rle.drop (i + 4) = [] := List.drop_eq_nil_of_le (by omega)
            rw [hnil]
        · rename_i hq
          have hdrop1 : rle.drop (i + 1) =
              rle[i + 1] :: rle[i + 2] :: rle[i + 3] :: rle.drop (i + 4) := by
            rw [List.drop_eq_getElem_cons (by omega),
                List.drop_eq_getElem_cons (by omega),
                List.drop_eq_getElem_cons h3]
          rw [← hdrop1, ih (rle.length - (i + 1)) (by omega) (i + 1) rfl]
      · rename_i h3
        have hdrop1 : rle.drop i = rle[i] :: rle.drop (i + 1) := List.drop_eq_getElem_cons h0
        have hlen_lt : (rle.drop (i + 1)).length < 3 := by simp; omega
        rw [hdrop1, ih (rle.length - (i + 1)) (by omega) (i + 1) rfl]
        generalize ht : rle.drop (i + 1) = t at hlen_lt ⊢
        match t with
        | [] => simp [unrle, Except.map]
        | [x] => simp [unrle, Except.map]
        | [x, y] => simp [unrle, Except.map]
        | _ :: _ :: _ :: _ => simp at hlen_lt; omega
    · rename_i h0
      rw [List.drop_eq_nil_of_le (by omega), unrle_nil]

theorem unrleScalarFrom_zero (rle : List UInt8) : unrleScalarFrom rle 0 = unrle rle := by
  simpa using unrleScalarFrom_eq_unrle rle 0

/-! ## 2. Run finder (`findRuns`), expansion (`expandFromRuns`), and `planRle1` -/

/-- Run extraction starting at absolute offset `off`, matching `src/rle.rs:find_runs_scalar`. -/
def findRunsAux (off : Nat) : List UInt8 → Except ErrorKind (List RleRun)
  | [] => .ok []
  | [_] => .ok []
  | [_, _] => .ok []
  | [_, _, _] => .ok []
  | a :: b :: c :: d :: rest =>
    if a == b && b == c && c == d then
      match rest with
      | [] => .error .runUnfinished
      | extra :: tail =>
        (findRunsAux (off + 5) tail).map ({ pos := off, byte := a, extra := extra } :: ·)
    else
      findRunsAux (off + 1) (b :: c :: d :: rest)
termination_by xs => xs.length

/-- Extract all RLE1 runs of `rle` in left-to-right order (`src/rle.rs:find_runs`). -/
def findRuns (rle : List UInt8) : Except ErrorKind (List RleRun) :=
  findRunsAux 0 rle

/-- Pure well-spacedness invariant on run positions: `off ≤ r_0.pos`, `r_k.pos + 5 ≤ r_{k+1}.pos`,
and every run fits inside `[off, limit)`. -/
def RunsSpaced (off limit : Nat) : List RleRun → Prop
  | [] => off ≤ limit
  | r :: rs => off ≤ r.pos ∧ RunsSpaced (r.pos + 5) limit rs

theorem runsSpaced_length_bound {off limit : Nat} {runs : List RleRun}
    (h : RunsSpaced off limit runs) : off + 5 * runs.length ≤ limit := by
  induction runs generalizing off with
  | nil => simp [RunsSpaced] at h ⊢; exact h
  | cons r rs ih =>
    rcases h with ⟨hle, hrest⟩
    have h1 := ih hrest
    simp only [List.length_cons]
    omega

theorem findRunsAux_spaced (off : Nat) (xs : List UInt8) {runs : List RleRun}
    (h : findRunsAux off xs = .ok runs) : RunsSpaced off (off + xs.length) runs := by
  induction hn : xs.length using Nat.strong_induction_on generalizing off xs runs with
  | _ n ih =>
    match xs with
    | [] =>
      simp [findRunsAux] at h
      subst h
      simp [RunsSpaced]
    | [a] =>
      simp [findRunsAux] at h
      subst h
      simp [RunsSpaced]
    | [a, b] =>
      simp [findRunsAux] at h
      subst h
      simp [RunsSpaced]
    | [a, b, c] =>
      simp [findRunsAux] at h
      subst h
      simp [RunsSpaced]
    | a :: b :: c :: d :: rest =>
      rw [findRunsAux.eq_def] at h
      dsimp only at h
      by_cases hq : (a == b && b == c && c == d) = true
      · simp only [hq, ↓reduceIte] at h
        match rest with
        | [] => simp at h
        | extra :: tail =>
          cases htail : findRunsAux (off + 5) tail with
          | error e => simp [htail, Except.map] at h
          | ok rs =>
            simp [htail, Except.map] at h
            subst h
            have hsp := ih tail.length (by simp only [List.length_cons] at hn; omega) (off + 5) tail htail rfl
            refine ⟨Nat.le_refl off, ?_⟩
            have hlim : off + 5 + tail.length = off + n := by
              simp only [List.length_cons] at hn; omega
            rw [← hlim]
            exact hsp
      · simp only [hq] at h
        have hlt : (b :: c :: d :: rest).length < n := by
          simp only [List.length_cons] at hn ⊢; omega
        have hsp := ih (b :: c :: d :: rest).length hlt (off + 1) (b :: c :: d :: rest) h rfl
        have hlim : off + 1 + (b :: c :: d :: rest).length = off + n := by
          simp only [List.length_cons] at hn ⊢; omega
        rw [hlim] at hsp
        cases runs with
        | nil =>
          simp only [RunsSpaced] at hsp ⊢
          omega
        | cons r rs =>
          rcases hsp with ⟨hle, hrest⟩
          exact ⟨by omega, hrest⟩

/-- Expand a byte slice `xs` starting at absolute base `off` using its extracted `runs`. -/
def expandFromRunsAux (off : Nat) (xs : List UInt8) : List RleRun → List UInt8
  | [] => xs
  | r :: rs =>
    let lit := r.pos - off
    xs.take lit ++ List.replicate (4 + r.extra.toNat) r.byte ++
      expandFromRunsAux (r.pos + 5) (xs.drop (lit + 5)) rs

/-- Expand `rle` from run list `runs` (base offset 0). -/
def expandFromRuns (rle : List UInt8) (runs : List RleRun) : List UInt8 :=
  expandFromRunsAux 0 rle runs

/-- Exact coupling theorem: `findRunsAux` and `unrle` succeed on the exact same inputs,
fail with the exact same error (`ErrorKind.runUnfinished`), and `expandFromRunsAux` reproduces
`unrle` byte-for-byte. -/
theorem findRunsAux_spec (off : Nat) (xs : List UInt8) :
    match findRunsAux off xs with
    | .error e => e = .runUnfinished ∧ unrle xs = .error .runUnfinished
    | .ok runs => unrle xs = .ok (expandFromRunsAux off xs runs) := by
  induction hn : xs.length using Nat.strong_induction_on generalizing off xs with
  | _ n ih =>
    match xs with
    | [] => simp [findRunsAux, unrle, expandFromRunsAux]
    | [a] => simp [findRunsAux, unrle, expandFromRunsAux]
    | [a, b] => simp [findRunsAux, unrle, expandFromRunsAux]
    | [a, b, c] => simp [findRunsAux, unrle, expandFromRunsAux]
    | a :: b :: c :: d :: rest =>
      rw [findRunsAux.eq_def, unrle.eq_def]
      dsimp only
      by_cases hq : (a == b && b == c && c == d) = true
      · simp only [hq, ↓reduceIte]
        match rest with
        | [] => simp
        | extra :: tail =>
          have hsub := ih tail.length (by simp only [List.length_cons] at hn; omega) (off + 5) tail rfl
          cases hfr : findRunsAux (off + 5) tail with
          | error e =>
            rw [hfr] at hsub
            simp only [hfr, Except.map, hsub.2]
            exact ⟨hsub.1, trivial⟩
          | ok rs =>
            rw [hfr] at hsub
            simp only [hfr, Except.map, hsub, expandFromRunsAux, Nat.sub_self, List.take_zero,
              List.nil_append, Nat.zero_add, List.drop_succ_cons, List.drop_zero]
      · have hqf : (a == b && b == c && c == d) = false := Bool.eq_false_iff.mpr hq
        simp only [hqf, Bool.false_eq_true, ↓reduceIte]
        have hlt : (b :: c :: d :: rest).length < n := by
          simp only [List.length_cons] at hn ⊢; omega
        have hsub := ih (b :: c :: d :: rest).length hlt (off + 1) (b :: c :: d :: rest) rfl
        cases hfr : findRunsAux (off + 1) (b :: c :: d :: rest) with
        | error e =>
          rw [hfr] at hsub
          simp only [Except.map, hsub.2]
          exact ⟨hsub.1, trivial⟩
        | ok rs =>
          rw [hfr] at hsub
          simp only [hsub, Except.map]
          congr 1
          cases rs with
          | nil => simp [expandFromRunsAux]
          | cons r rs' =>
            have hsp := findRunsAux_spaced (off + 1) (b :: c :: d :: rest) hfr
            have hge : off + 1 ≤ r.pos := hsp.1
            have hpos : r.pos - off = (r.pos - (off + 1)) + 1 := by omega
            simp only [expandFromRunsAux, hpos, List.take_succ_cons, List.cons_append]
            congr 2

theorem findRuns_expand_eq_unrle (rle : List UInt8) {runs : List RleRun}
    (h : findRuns rle = .ok runs) : unrle rle = .ok (expandFromRuns rle runs) := by
  have hspec := findRunsAux_spec 0 rle
  rw [findRuns] at h
  rw [h] at hspec
  exact hspec

theorem findRuns_error_iff_unrle_error (rle : List UInt8) :
    (findRuns rle = .error .runUnfinished) ↔ (unrle rle = .error .runUnfinished) := by
  have hspec := findRunsAux_spec 0 rle
  unfold findRuns
  cases hfr : findRunsAux 0 rle with
  | error e =>
    rw [hfr] at hspec
    rcases hspec with ⟨rfl, hu⟩
    simp [hu]
  | ok rs =>
    rw [hfr] at hspec
    simp [hspec]

/-- Exact output length formula matching `src/rle.rs:plan` (`rle.len() - runs.len() + ∑ extra`). -/
def planLength (n : Nat) (runs : List RleRun) : Nat :=
  n - runs.length + (runs.map (fun r => r.extra.toNat)).sum

theorem expandFromRunsAux_length (off : Nat) (xs : List UInt8) {runs : List RleRun}
    (hsp : RunsSpaced off (off + xs.length) runs) :
    (expandFromRunsAux off xs runs).length = planLength xs.length runs := by
  induction runs generalizing off xs with
  | nil => simp [expandFromRunsAux, planLength]
  | cons r rs ih =>
    rcases hsp with ⟨hle, hrest⟩
    have hbound := runsSpaced_length_bound hrest
    have hlit_le : r.pos - off + 5 ≤ xs.length := by omega
    have hdrop_len : (xs.drop (r.pos - off + 5)).length = xs.length - (r.pos - off + 5) :=
      List.length_drop
    have heq : r.pos + 5 + (xs.drop (r.pos - off + 5)).length = off + xs.length := by
      rw [hdrop_len]; omega
    have hsp' : RunsSpaced (r.pos + 5) (r.pos + 5 + (xs.drop (r.pos - off + 5)).length) rs := by
      rw [heq]; exact hrest
    have hih := ih (r.pos + 5) (xs.drop (r.pos - off + 5)) hsp'
    have hrs_bound := runsSpaced_length_bound hsp'
    simp only [expandFromRunsAux, List.length_append, List.length_take, List.length_replicate,
      hih, planLength, List.length_cons, List.map_cons, List.sum_cons]
    rw [hdrop_len] at hrs_bound ⊢
    omega

/-- `plan` computes the exact decoded length of `unrle rle` (`src/rle.rs:420-429`). -/
theorem planLength_eq_unrle_length (rle : List UInt8) {runs : List RleRun} {out : List UInt8}
    (hfr : findRuns rle = .ok runs) (hu : unrle rle = .ok out) :
    out.length = planLength rle.length runs := by
  have hexp := findRuns_expand_eq_unrle rle hfr
  rw [hu] at hexp
  cases hexp
  have hsp := findRunsAux_spaced 0 rle hfr
  simpa [expandFromRuns] using expandFromRunsAux_length 0 rle hsp

/-- Lower bound justifying `room!` in `src/rle.rs:121-125`:
every `n` input bytes produce at least `n - n / 5` decoded bytes (each 5-byte run outputs ≥ 4). -/
theorem unrle_length_lower_bound (rle : List UInt8) {out : List UInt8}
    (hu : unrle rle = .ok out) :
    rle.length - rle.length / 5 ≤ out.length := by
  have hspec := findRunsAux_spec 0 rle
  cases hfr : findRunsAux 0 rle with
  | error e =>
    rw [hfr] at hspec
    rw [hu] at hspec
    cases hspec.2
  | ok runs =>
    have hsp := findRunsAux_spaced 0 rle hfr
    have h5 := runsSpaced_length_bound hsp
    have hlen := planLength_eq_unrle_length rle hfr hu
    unfold planLength at hlen
    omega

/-! ## 3. In-place shift safety & exactness (`src/rle.rs:unrle_in_place`) -/

/-- Cumulative net growth `(∑_{j < k} (extra_j - 1))` and running maximum shift after processing
a list of runs (`src/rle.rs:368-373`). -/
def growthAndShift : List RleRun → Int × Int
  | [] => (0, 0)
  | r :: rs =>
    let rec go (grown shift : Int) : List RleRun → Int × Int
      | [] => (grown, shift)
      | x :: xs =>
        let g := grown + ((x.extra.toNat : Int) - 1)
        go g (max shift g) xs
    go 0 0 (r :: rs)

/-- Helper computing `(grown, shift)` by left fold over runs. -/
def foldGrowthShift (init : Int × Int) : List RleRun → Int × Int
  | [] => init
  | r :: rs =>
    let g := init.1 + ((r.extra.toNat : Int) - 1)
    foldGrowthShift (g, max init.2 g) rs

theorem foldGrowthShift_fst (g s : Int) (runs : List RleRun) :
    (foldGrowthShift (g, s) runs).1 =
      g + (runs.map (fun r => (r.extra.toNat : Int) - 1)).sum := by
  induction runs generalizing g s with
  | nil => simp [foldGrowthShift]
  | cons r rs ih =>
    simp only [foldGrowthShift, List.map_cons, List.sum_cons, ih]
    omega

theorem foldGrowthShift_snd_ge_init (g s : Int) (runs : List RleRun) :
    s ≤ (foldGrowthShift (g, s) runs).2 := by
  induction runs generalizing g s with
  | nil => simp [foldGrowthShift]
  | cons r rs ih =>
    simp only [foldGrowthShift]
    exact le_trans (le_max_left s _) (ih _ _)

theorem foldGrowthShift_append (init : Int × Int) (a b : List RleRun) :
    foldGrowthShift init (a ++ b) = foldGrowthShift (foldGrowthShift init a) b := by
  induction a generalizing init with
  | nil => rfl
  | cons r rs ih => simp [foldGrowthShift, ih]

/-- **Core Shift-Watermark Theorem (`src/rle.rs:344-348, 368-409`)**:
for any prefix `runs.take k` (`0 ≤ k ≤ runs.length`), the cumulative net output growth
`grown_k = ∑_{j < k} (extra_j - 1)` is bounded above by the global maximum `shift`. -/
theorem prefix_growth_le_shift (runs : List RleRun) (k : Nat) :
    ((runs.take k).map (fun r => (r.extra.toNat : Int) - 1)).sum ≤
      (foldGrowthShift (0, 0) runs).2 := by
  have hsplit : runs = runs.take k ++ runs.drop k := (List.take_append_drop k runs).symm
  conv_rhs => rw [hsplit, foldGrowthShift_append]
  have hle_tail := foldGrowthShift_snd_ge_init
    (foldGrowthShift (0, 0) (runs.take k)).1
    (foldGrowthShift (0, 0) (runs.take k)).2
    (runs.drop k)
  have hle_pre : ∀ (g s : Int) (xs : List RleRun), g ≤ s →
      (foldGrowthShift (g, s) xs).1 ≤ (foldGrowthShift (g, s) xs).2 := by
    intro g s xs hgs
    induction xs generalizing g s with
    | nil => simpa [foldGrowthShift] using hgs
    | cons x xs' ih =>
      simp only [foldGrowthShift]
      exact ih _ _ (le_max_right _ _)
  have h1 := hle_pre 0 0 (runs.take k) (le_refl 0)
  rw [foldGrowthShift_fst, zero_add] at h1
  exact le_trans h1 hle_tail

theorem shift_nonneg (runs : List RleRun) : 0 ≤ (foldGrowthShift (0, 0) runs).2 :=
  foldGrowthShift_snd_ge_init 0 0 runs

/-- **In-Place Non-Overlapping Pointer Invariant (`src/rle.rs:395-412`)**:
Let `shift = (foldGrowthShift (0, 0) runs).2.toNat`. After copying `rle[first..n]` up by `shift`,
at any step `k` (having expanded `runs.take k` of `runs`), the write cursor `dst_k` and read
cursor `src_k` satisfy `dst_k ≤ src_k`:
- `src_k = pos_k + shift`, where `pos_k` is the next unread input index in original `rle`;
- `dst_k = pos_k + grown_k`, the exact number of output bytes produced from `rle[..pos_k]`.
Hence every forward literal copy `buf.copy_within(src..from, dst)` satisfies `dst ≤ src`, and
every run fill `buf[dst..dst + 4 + extra].fill(c)` ends at `dst_{k+1} ≤ src_{k+1} = from + 5`,
strictly below all remaining unread bytes. -/
theorem inPlace_dst_le_src (runs : List RleRun) (k : Nat) (pos : Nat) :
    let shift : Int := (foldGrowthShift (0, 0) runs).2
    let grown : Int := ((runs.take k).map (fun r => (r.extra.toNat : Int) - 1)).sum
    (pos : Int) + grown ≤ (pos : Int) + shift := by
  intro shift grown
  have h := prefix_growth_le_shift runs k
  omega

/-- Exact final length identity for `unrle_in_place` (`src/rle.rs:373`):
`(n : Int) + grown_final = planLength n runs`. -/
theorem final_growth_eq_planLength (n : Nat) (runs : List RleRun) (h5 : 5 * runs.length ≤ n) :
    ((n : Int) + (runs.map (fun r => (r.extra.toNat : Int) - 1)).sum) =
      (planLength n runs : Int) := by
  have hsum : (runs.map (fun r => (r.extra.toNat : Int) - 1)).sum =
      (((runs.map (fun r => r.extra.toNat)).sum : Nat) : Int) - (runs.length : Int) := by
    clear h5
    induction runs with
    | nil => simp
    | cons r rs ih =>
      simp only [List.map_cons, List.sum_cons, List.length_cons]
      omega
  have hlen_le : runs.length ≤ n := by omega
  unfold planLength
  rw [hsum]
  omega

/-- Pure functional model of `buf.copy_within(src..end, dst)` on a byte buffer `buf`
(used to verify `unrle_in_place`'s buffer mutations). -/
def copyWithin (buf : List UInt8) (src srcEnd dst : Nat) : List UInt8 :=
  let seg := (buf.drop src).take (srcEnd - src)
  buf.take dst ++ seg ++ buf.drop (dst + seg.length)

/-- Pure functional model of `buf[dst..dst + len].fill(c)`. -/
def fillRange (buf : List UInt8) (dst len : Nat) (c : UInt8) : List UInt8 :=
  buf.take dst ++ List.replicate len c ++ buf.drop (dst + len)

/-- Executable in-place RLE1 loop mirror (`src/rle.rs:395-413`) operating on a shifted buffer
`buf` of length `n + shift`. -/
def inPlaceLoop (shift : Nat) (n : Nat) (runs : List RleRun)
    (src dst : Nat) (buf : List UInt8) : List UInt8 :=
  match runs with
  | [] =>
    let tailEnd := n + shift
    if src < tailEnd && dst != src then
      copyWithin buf src tailEnd dst
    else
      buf
  | r :: rs =>
    let fromIdx := r.pos + shift
    let (dst1, buf1) :=
      if fromIdx > src then
        let b := if dst != src then copyWithin buf src fromIdx dst else buf
        (dst + (fromIdx - src), b)
      else
        (dst, buf)
    let runLen := 4 + r.extra.toNat
    let buf2 := fillRange buf1 dst1 runLen r.byte
    inPlaceLoop shift n rs (fromIdx + 5) (dst1 + runLen) buf2

/-- Complete executable model of `src/rle.rs:unrle_in_place` (buffer transformation). -/
def unrleInPlace (rle : List UInt8) : Except ErrorKind (List UInt8) := do
  let runs ← findRuns rle
  match runs with
  | [] => return rle
  | r0 :: _ =>
    let (grown, shiftI) := foldGrowthShift (0, 0) runs
    let shift := shiftI.toNat
    let finalLen := ((rle.length : Int) + grown).toNat
    let first := r0.pos
    let buf0 :=
      if shift > 0 then
        let padded := rle ++ List.replicate shift 0
        copyWithin padded first rle.length (first + shift)
      else
        rle
    let bufEnd := inPlaceLoop shift rle.length runs (first + shift) first buf0
    return bufEnd.take finalLen

private theorem copyWithin_length {buf : List UInt8} {src srcEnd dst : Nat}
    (hsrc : srcEnd ≤ buf.length) (hdst : dst + (srcEnd - src) ≤ buf.length) :
    (copyWithin buf src srcEnd dst).length = buf.length := by
  unfold copyWithin
  have hseg : ((buf.drop src).take (srcEnd - src)).length = srcEnd - src := by
    simp; omega
  simp [hseg]; omega

private theorem fillRange_length {buf : List UInt8} {dst len : Nat} {c : UInt8}
    (h : dst + len ≤ buf.length) :
    (fillRange buf dst len c).length = buf.length := by
  unfold fillRange
  simp; omega

private theorem copyWithin_take_drop {buf : List UInt8} {src srcEnd dst : Nat}
    (h1 : src ≤ srcEnd) (h2 : srcEnd ≤ buf.length) (h3 : dst ≤ src) :
    (copyWithin buf src srcEnd dst).take (dst + (srcEnd - src)) =
      buf.take dst ++ (buf.drop src).take (srcEnd - src) ∧
    (copyWithin buf src srcEnd dst).drop srcEnd = buf.drop srcEnd := by
  unfold copyWithin
  have hseg : ((buf.drop src).take (srcEnd - src)).length = srcEnd - src := by
    simp; omega
  have htake_len : (buf.take dst).length = dst := by simp; omega
  constructor
  · rw [List.take_append_of_le_length (by simp [htake_len, hseg])]
    rw [List.take_of_length_le (by simp [htake_len, hseg])]
  · have hleft_len : (buf.take dst ++ (buf.drop src).take (srcEnd - src)).length =
        dst + (srcEnd - src) := by simp [htake_len, hseg]
    rw [List.drop_append, List.drop_eq_nil_of_le (by rw [hleft_len]; omega), List.nil_append,
        hleft_len, hseg, List.drop_drop]
    congr 1
    omega

private theorem fillRange_take_drop {buf : List UInt8} {dst len nextSrc : Nat} {c : UInt8}
    (h1 : dst + len ≤ nextSrc) (h2 : nextSrc ≤ buf.length) :
    (fillRange buf dst len c).take (dst + len) = buf.take dst ++ List.replicate len c ∧
    (fillRange buf dst len c).drop nextSrc = buf.drop nextSrc := by
  unfold fillRange
  have htake_len : (buf.take dst).length = dst := by simp; omega
  constructor
  · rw [List.take_append_of_le_length (by simp [htake_len])]
    rw [List.take_of_length_le (by simp [htake_len])]
  · have hleft_len : (buf.take dst ++ List.replicate len c).length = dst + len := by
      simp [htake_len]
    rw [List.drop_append, List.drop_eq_nil_of_le (by rw [hleft_len]; exact h1), List.nil_append,
        hleft_len, List.drop_drop]
    congr 1
    omega

private theorem inPlaceLoop_invariant
    (shift n : Nat) (rle : List UInt8) (hn : n = rle.length)
    (runs : List RleRun) (off dst : Nat) (buf : List UInt8)
    (hbufLen : buf.length = n + shift)
    (hsp : RunsSpaced off n runs)
    (hdrop : buf.drop (off + shift) = rle.drop off)
    (hshift_ge : ∀ k, (dst : Int) + ((runs.take k).map (fun r => (r.extra.toNat : Int) - 1)).sum ≤
      (off : Int) + (shift : Int)) :
    (inPlaceLoop shift n runs (off + shift) dst buf).take
      (dst + (expandFromRunsAux off (rle.drop off) runs).length) =
    buf.take dst ++ expandFromRunsAux off (rle.drop off) runs := by
  induction runs generalizing off dst buf with
  | nil =>
    have hoff_le : off ≤ n := by simpa [RunsSpaced] using hsp
    have hdst_le : dst ≤ off + shift := by
      have h0 := hshift_ge 0
      simp at h0
      omega
    have hexp_eq : expandFromRunsAux off (rle.drop off) [] = rle.drop off := rfl
    have hdrop_len : (rle.drop off).length = n - off := by simp [hn]
    have hsrc_le : off + shift ≤ n + shift := by omega
    rw [hexp_eq, hdrop_len]
    unfold inPlaceLoop
    dsimp only
    by_cases h1 : off + shift < n + shift
    · by_cases h2 : dst = off + shift
      · have hcond : (decide (off + shift < n + shift) && (dst != off + shift)) = false := by
          simp [h2]
        rw [hcond]; simp only [Bool.false_eq_true, ↓reduceIte, h2]
        have htake_all : buf.take (off + shift + (n - off)) = buf :=
          List.take_of_length_le (by omega)
        rw [htake_all]
        conv_lhs => rw [← List.take_append_drop (off + shift) buf, hdrop]
      · have hcond : (decide (off + shift < n + shift) && (dst != off + shift)) = true := by
          simp [h1, h2]
        rw [hcond]; simp only [↓reduceIte]
        have hcw := copyWithin_take_drop (buf := buf) (src := off + shift) (srcEnd := n + shift)
          (dst := dst) hsrc_le (by omega) hdst_le
        have hdiff : n + shift - (off + shift) = n - off := by omega
        rw [hdiff] at hcw
        have htake_drop : (buf.drop (off + shift)).take (n - off) = rle.drop off := by
          rw [hdrop]
          exact List.take_of_length_le (by rw [hdrop_len])
        rw [htake_drop] at hcw
        exact hcw.1
    · have hoff_eq : off = n := by omega
      have hcond : (decide (off + shift < n + shift) && (dst != off + shift)) = false := by
        simp [h1]
      rw [hcond]; simp only [Bool.false_eq_true, ↓reduceIte, hoff_eq]
      simp [show rle.drop n = [] from List.drop_eq_nil_of_le (by omega)]
  | cons r rs ih =>
    rcases hsp with ⟨hle, hrest⟩
    have hbound := runsSpaced_length_bound hrest
    have hdst_le : dst ≤ off + shift := by
      have h0 := hshift_ge 0
      simp at h0
      omega
    have hdst1_le : dst + (r.pos - off) ≤ r.pos + shift := by omega
    have hdst2_le : dst + (r.pos - off) + (4 + r.extra.toNat) ≤ r.pos + shift + 5 := by
      have h1 := hshift_ge 1
      simp only [List.take_succ_cons, List.take_zero, List.map_cons, List.map_nil,
        List.sum_cons, List.sum_nil, add_zero] at h1
      omega
    unfold inPlaceLoop
    dsimp only
    set fromIdx := r.pos + shift
    set step1 : Nat × List UInt8 :=
      if fromIdx > off + shift then
        (dst + (fromIdx - (off + shift)),
          if dst != off + shift then copyWithin buf (off + shift) fromIdx dst else buf)
      else
        (dst, buf)
    have hstep1 :
        step1.1 = dst + (r.pos - off) ∧
        step1.2.length = n + shift ∧
        step1.2.take step1.1 = buf.take dst ++ (rle.drop off).take (r.pos - off) ∧
        step1.2.drop (r.pos + shift) = rle.drop r.pos := by
      dsimp only [step1, fromIdx]
      by_cases hgt : r.pos + shift > off + shift
      · have hdiff : r.pos + shift - (off + shift) = r.pos - off := by omega
        rw [ite_eq_left_of_eq_true _ _ (eq_true hgt)]
        by_cases hEq : dst = off + shift
        · rw [ite_eq_right_of_eq_false _ _ (eq_false (by simp [hEq]))]
          refine ⟨by omega, hbufLen, ?_, ?_⟩
          · rw [hdiff, hEq]
            have hsplit := List.take_add (l := buf) (i := off + shift) (j := r.pos - off)
            rw [hsplit, hdrop]
          · have hdd : buf.drop (r.pos + shift) = (buf.drop (off + shift)).drop (r.pos - off) := by
              rw [List.drop_drop]; congr 1; omega
            rw [hdd, hdrop, List.drop_drop]
            congr 1; omega
        · rw [ite_eq_left_of_eq_true _ _ (eq_true (by simp [hEq]))]
          have hcwLen := copyWithin_length (buf := buf) (src := off + shift) (srcEnd := r.pos + shift)
            (dst := dst) (by omega) (by omega)
          have hcw := copyWithin_take_drop (buf := buf) (src := off + shift) (srcEnd := r.pos + shift)
            (dst := dst) (by omega) (by omega) hdst_le
          rw [hdiff] at hcw
          refine ⟨by omega, by rw [hcwLen, hbufLen], ?_, ?_⟩
          · rw [hdiff, hcw.1, hdrop]
          · rw [hcw.2]
            have hdd : buf.drop (r.pos + shift) = (buf.drop (off + shift)).drop (r.pos - off) := by
              rw [List.drop_drop]; congr 1; omega
            rw [hdd, hdrop, List.drop_drop]
            congr 1; omega
      · have hreq : r.pos = off := by omega
        rw [ite_eq_right_of_eq_false _ _ (eq_false hgt)]
        refine ⟨by omega, hbufLen, by simp [hreq], by simpa [hreq] using hdrop⟩
    rcases hstep1 with ⟨hdst1_eq, hbuf1_len, hbuf1_take, hbuf1_drop⟩
    set runLen := 4 + r.extra.toNat
    set buf2 := fillRange step1.2 step1.1 runLen r.byte
    have hbuf2_len : buf2.length = n + shift := by
      have := fillRange_length (buf := step1.2) (dst := step1.1) (len := runLen) (c := r.byte)
        (by rw [hbuf1_len, hdst1_eq]; omega)
      rw [this, hbuf1_len]
    have hfill := fillRange_take_drop (buf := step1.2) (dst := step1.1) (len := runLen)
      (nextSrc := r.pos + 5 + shift) (c := r.byte)
      (by rw [hdst1_eq]; omega) (by rw [hbuf1_len]; omega)
    have hbuf2_drop : buf2.drop (r.pos + 5 + shift) = rle.drop (r.pos + 5) := by
      rw [hfill.2]
      have hdd : step1.2.drop (r.pos + 5 + shift) = (step1.2.drop (r.pos + shift)).drop 5 := by
        rw [List.drop_drop]; congr 1; omega
      rw [hdd, hbuf1_drop, List.drop_drop]
    have hshift_next : ∀ k, (step1.1 + runLen : Int) +
        ((rs.take k).map (fun x => (x.extra.toNat : Int) - 1)).sum ≤
        (r.pos + 5 : Int) + (shift : Int) := by
      intro k
      have hk := hshift_ge (k + 1)
      simp only [List.take_succ_cons, List.map_cons, List.sum_cons] at hk
      rw [hdst1_eq]
      omega
    have hih := ih (r.pos + 5) (step1.1 + runLen) buf2 hbuf2_len hrest hbuf2_drop hshift_next
    have hsrc_eq : fromIdx + 5 = r.pos + 5 + shift := by omega
    rw [hsrc_eq]
    have hdrop_eq : (rle.drop off).drop (r.pos - off + 5) = rle.drop (r.pos + 5) := by
      rw [List.drop_drop]; congr 1; omega
    have hexp_step : expandFromRunsAux off (rle.drop off) (r :: rs) =
        (rle.drop off).take (r.pos - off) ++ List.replicate runLen r.byte ++
          expandFromRunsAux (r.pos + 5) (rle.drop (r.pos + 5)) rs := by
      simp [expandFromRunsAux, runLen, hdrop_eq]
    have hlit_len : ((rle.drop off).take (r.pos - off)).length = r.pos - off := by
      simp; omega
    have hlen_eq : dst + (expandFromRunsAux off (rle.drop off) (r :: rs)).length =
        step1.1 + runLen + (expandFromRunsAux (r.pos + 5) (rle.drop (r.pos + 5)) rs).length := by
      rw [hexp_step]
      simp only [List.length_append, hlit_len, List.length_replicate, hdst1_eq]
      omega
    rw [hlen_eq]
    change (inPlaceLoop shift n rs (r.pos + 5 + shift) (step1.1 + runLen) buf2).take _ = _
    rw [hih, hfill.1, hbuf1_take, hexp_step]
    simp only [List.append_assoc]

/-- **Full `unrle_in_place` Exactness Theorem (`src/rle.rs:349-416`)**:
for every input `rle : List UInt8`, the shifted in-place forward expander `unrleInPlace`
produces the exact same result (bytes or `ErrorKind.runUnfinished`) as `unrle`. -/
theorem unrleInPlace_eq_unrle (rle : List UInt8) :
    unrleInPlace rle = unrle rle := by
  unfold unrleInPlace
  have hspec := findRunsAux_spec 0 rle
  cases hfr : findRuns rle with
  | error e =>
    rw [findRuns] at hfr
    rw [hfr] at hspec
    simp [bind, Except.bind, hspec.1, hspec.2]
  | ok runs =>
    have hsp := findRunsAux_spaced 0 rle hfr
    have h5 := runsSpaced_length_bound hsp
    have hu := findRuns_expand_eq_unrle rle hfr
    rw [hu]
    simp only [bind, Except.bind, pure, Except.pure]
    cases runs with
    | nil =>
      simp [expandFromRuns, expandFromRunsAux]
    | cons r0 rs =>
      dsimp only
      set gs := foldGrowthShift (0, 0) (r0 :: rs)
      set shift := gs.2.toNat
      set finalLen := ((rle.length : Int) + gs.1).toNat
      have hshift_nonneg : 0 ≤ gs.2 := shift_nonneg (r0 :: rs)
      have hshift_cast : (shift : Int) = gs.2 := Int.toNat_of_nonneg hshift_nonneg
      have hfinal_eq : finalLen = (expandFromRuns rle (r0 :: rs)).length := by
        have hlen1 := expandFromRunsAux_length 0 rle hsp
        have hlen2 := final_growth_eq_planLength rle.length (r0 :: rs) (by simpa using h5)
        have hgst := foldGrowthShift_fst 0 0 (r0 :: rs)
        rw [zero_add] at hgst
        change finalLen = (expandFromRunsAux 0 rle (r0 :: rs)).length
        rw [hlen1]
        have : ((rle.length : Int) + gs.1) = (planLength rle.length (r0 :: rs) : Int) := by
          simpa [gs, hgst] using hlen2
        omega
      set first := r0.pos
      have hfirst_le : first ≤ rle.length := by
        rcases hsp with ⟨_, hrest⟩
        have hb := runsSpaced_length_bound hrest
        omega
      set buf0 :=
        if shift > 0 then
          copyWithin (rle ++ List.replicate shift 0) first rle.length (first + shift)
        else
          rle
      have hbuf0_len : buf0.length = rle.length + shift := by
        dsimp [buf0]
        split
        · have hpad : (rle ++ List.replicate shift 0).length = rle.length + shift := by simp
          rw [copyWithin_length (by rw [hpad]; omega) (by rw [hpad]; omega), hpad]
        · omega
      have hbuf0_take : buf0.take first = rle.take first := by
        dsimp [buf0]
        split
        · unfold copyWithin
          have htake1 : ((rle ++ List.replicate shift 0).take (first + shift)).take first =
              rle.take first := by
            rw [List.take_take, Nat.min_eq_left (by omega),
                List.take_append_of_le_length hfirst_le]
          rw [List.take_append_of_le_length (by simp; omega),
              List.take_append_of_le_length (by simp; omega), htake1]
        · rfl
      have hbuf0_drop : buf0.drop (first + shift) = rle.drop first := by
        dsimp [buf0]
        split
        · unfold copyWithin
          set padded := rle ++ List.replicate shift 0
          have hp_len : padded.length = rle.length + shift := by simp [padded]
          have hseg_eq : (padded.drop first).take (rle.length - first) = rle.drop first := by
            have hd : padded.drop first = rle.drop first ++ List.replicate shift 0 :=
              List.drop_append_of_le_length hfirst_le
            rw [hd, List.take_append_of_le_length (by simp), List.take_of_length_le (by simp)]
          have hleft_len : (padded.take (first + shift)).length = first + shift := by
            simp [hp_len]; omega
          rw [List.append_assoc, List.drop_append,
              List.drop_eq_nil_of_le (by rw [hleft_len]), List.nil_append,
              hleft_len, Nat.sub_self, List.drop_zero, hseg_eq]
          have htail_nil : padded.drop (first + shift + (rle.drop first).length) = [] :=
            List.drop_eq_nil_of_le (by simp [hp_len]; omega)
          rw [htail_nil, List.append_nil]
        · rename_i h0
          have hs0 : shift = 0 := by omega
          simp [hs0]
      have hsp_first : RunsSpaced first rle.length (r0 :: rs) := by
        rcases hsp with ⟨_, hrest⟩
        exact ⟨Nat.le_refl first, by simpa using hrest⟩
      have hshift_ge : ∀ k, (first : Int) +
          (((r0 :: rs).take k).map (fun r => (r.extra.toNat : Int) - 1)).sum ≤
          (first : Int) + (shift : Int) := by
        intro k
        rw [hshift_cast]
        exact inPlace_dst_le_src (r0 :: rs) k first
      have hloop := inPlaceLoop_invariant shift rle.length rle rfl (r0 :: rs) first first buf0
        hbuf0_len hsp_first hbuf0_drop hshift_ge
      have hsplit_exp : expandFromRuns rle (r0 :: rs) =
          rle.take first ++ expandFromRunsAux first (rle.drop first) (r0 :: rs) := by
        simp only [expandFromRuns, expandFromRunsAux, Nat.sub_zero, first]
        have hdrop_eq : (rle.drop r0.pos).drop 5 = rle.drop (r0.pos + 5) := by
          rw [List.drop_drop]
        simp only [Nat.sub_self, List.take_zero, List.nil_append, Nat.zero_add, hdrop_eq,
          List.append_assoc]
      have htake_len : (rle.take first).length = first := by simp; omega
      have hlen_sum : finalLen = first + (expandFromRunsAux first (rle.drop first) (r0 :: rs)).length := by
        rw [hfinal_eq, hsplit_exp, List.length_append, htake_len]
      congr 1
      rw [hlen_sum, hloop, hbuf0_take, hsplit_exp]

/-! ## 4. Piecewise streaming `Expand` equivalence (`src/rle.rs:434-489`) -/

private theorem replicate_add_eq {α : Type*} (a b : Nat) (x : α) :
    List.replicate (a + b) x = List.replicate a x ++ List.replicate b x := by
  induction a with
  | zero => simp
  | succ n ih =>
    rw [Nat.succ_add, List.replicate_succ, List.replicate_succ, List.cons_append, ih]

/-- State of the piecewise RLE1 expander matching `src/rle.rs:Expand`. -/
structure ExpandState where
  src : Nat
  runs : List RleRun
  fill : UInt8 := 0
  left : Nat := 0
  deriving BEq, DecidableEq, Repr

/-- Exact remaining output bytes represented by an `ExpandState`. -/
def expandRemaining (rle : List UInt8) (st : ExpandState) : List UInt8 :=
  List.replicate st.left st.fill ++ expandFromRunsAux st.src (rle.drop st.src) st.runs

/-- Emit up to `k` decoded bytes from `st`, matching `src/rle.rs:Expand::fill_next`. -/
def expandTake (rle : List UInt8) (st : ExpandState) (k : Nat) : List UInt8 × ExpandState :=
  if k = 0 then
    ([], st)
  else if st.left > 0 then
    let m := min st.left k
    let (rest, st') := expandTake rle { st with left := st.left - m } (k - m)
    (List.replicate m st.fill ++ rest, st')
  else
    match _hruns : st.runs with
    | [] =>
      let rem := rle.length - st.src
      if rem = 0 then
        ([], st)
      else
        let m := min rem k
        let chunk := (rle.drop st.src).take m
        (chunk, { st with src := st.src + m })
    | r :: rs =>
      if st.src < r.pos then
        let m := min (r.pos - st.src) k
        let chunk := (rle.drop st.src).take m
        let (rest, st') := expandTake rle { st with src := st.src + m } (k - m)
        (chunk ++ rest, st')
      else
        expandTake rle { src := r.pos + 5, runs := rs, fill := r.byte, left := 4 + r.extra.toNat } k
termination_by (k, st.runs.length)
decreasing_by
  · apply Prod.Lex.left; omega
  · apply Prod.Lex.left; omega
  · apply Prod.Lex.right; simp [_hruns]

/-- **Streaming `Expand` Preservation Theorem (`src/rle.rs:458-488`)**:
pulling any chunk of `k` bytes from `ExpandState` emits the exact prefix `(expandRemaining rle st).take k`
and leaves the remaining stream equal to `(expandRemaining rle st).drop k`. -/
theorem expandTake_spec (rle : List UInt8) (st : ExpandState) (k : Nat)
    (hsp : RunsSpaced st.src rle.length st.runs) :
    let res := expandTake rle st k
    res.1 = (expandRemaining rle st).take k ∧
    expandRemaining rle res.2 = (expandRemaining rle st).drop k ∧
    RunsSpaced res.2.src rle.length res.2.runs := by
  induction k using Nat.strong_induction_on generalizing st with
  | _ k ihk =>
    induction hr : st.runs.length using Nat.strong_induction_on generalizing st with
    | _ rl ihr =>
      dsimp only
      rw [expandTake.eq_def]
      by_cases hk0 : k = 0
      · simp [hk0, hsp]
      · simp only [hk0, ↓reduceIte]
        by_cases hl : st.left > 0
        · simp only [hl, ↓reduceIte]
          set m := min st.left k
          have hm_le_l : m ≤ st.left := Nat.min_le_left _ _
          have hm_le_k : m ≤ k := Nat.min_le_right _ _
          have hm_pos : 0 < m := by omega
          have hsub := ihk (k - m) (by omega) { st with left := st.left - m } hsp
          rcases hsub with ⟨h1, h2, h3⟩
          have hrep : List.replicate st.left st.fill =
              List.replicate m st.fill ++ List.replicate (st.left - m) st.fill := by
            rw [← replicate_add_eq]; congr 1; omega
          refine ⟨?_, ?_, h3⟩
          · simp only [expandRemaining] at h1 ⊢
            rw [h1]
            conv_rhs =>
              rw [hrep, List.append_assoc, List.take_append, List.length_replicate,
                  List.take_of_length_le (by rw [List.length_replicate]; exact hm_le_k)]
          · simp only [expandRemaining] at h2 ⊢
            rw [h2]
            conv_rhs =>
              rw [hrep, List.append_assoc, List.drop_append, List.length_replicate,
                  List.drop_eq_nil_of_le (by rw [List.length_replicate]; exact hm_le_k),
                  List.nil_append]
        · have hl0 : st.left = 0 := by omega
          simp only [hl, ↓reduceIte]
          cases st with
          | mk src runs fill left =>
            dsimp only at hr hl hl0 hsp ⊢
            cases runs with
            | nil =>
              have hsrc_le : src ≤ rle.length := by simpa [RunsSpaced] using hsp
              by_cases hrem : rle.length - src = 0
              · simp only [hrem, ↓reduceIte]
                have hnil : rle.drop src = [] := List.drop_eq_nil_of_le (by omega)
                refine ⟨?_, ?_, hsp⟩
                · simp [expandRemaining, hl0, expandFromRunsAux, hnil]
                · simp [expandRemaining, hl0, expandFromRunsAux, hnil]
              · simp only [hrem, ↓reduceIte]
                set m := min (rle.length - src) k
                refine ⟨?_, ?_, ?_⟩
                · simp only [expandRemaining, hl0, List.replicate_zero, List.nil_append,
                    expandFromRunsAux]
                  have hlen : (rle.drop src).length = rle.length - src := List.length_drop
                  by_cases hle : rle.length - src ≤ k
                  · have hm : m = rle.length - src := Nat.min_eq_left hle
                    rw [hm, List.take_of_length_le (by omega), List.take_of_length_le (by omega)]
                  · have hm : m = k := Nat.min_eq_right (by omega)
                    rw [hm]
                · simp only [expandRemaining, hl0, List.replicate_zero, List.nil_append,
                    expandFromRunsAux]
                  by_cases hle : rle.length - src ≤ k
                  · have hm : m = rle.length - src := Nat.min_eq_left hle
                    rw [hm, List.drop_eq_nil_of_le (by omega),
                        List.drop_eq_nil_of_le (by simp; omega)]
                  · have hm : m = k := Nat.min_eq_right (by omega)
                    rw [hm, List.drop_drop]
                · simp only [RunsSpaced]; omega
            | cons r rs =>
              rcases hsp with ⟨hle, hrest⟩
              have hb := runsSpaced_length_bound hrest
              by_cases hlt : src < r.pos
              · simp only [hlt, ↓reduceIte]
                set m := min (r.pos - src) k
                have hm_le_d : m ≤ r.pos - src := Nat.min_le_left _ _
                have hm_le_k : m ≤ k := Nat.min_le_right _ _
                have hm_pos : 0 < m := by omega
                have hsp_next : RunsSpaced (src + m) rle.length (r :: rs) := ⟨by omega, hrest⟩
                have hsub := ihk (k - m) (by omega)
                  { src := src + m, runs := r :: rs, fill := fill, left := left } hsp_next
                rcases hsub with ⟨h1, h2, h3⟩
                have hrem_split :
                    expandRemaining rle { src := src, runs := r :: rs, fill := fill, left := left } =
                      (rle.drop src).take m ++
                        expandRemaining rle { src := src + m, runs := r :: rs, fill := fill, left := left } := by
                  simp only [expandRemaining, hl0, List.replicate_zero, List.nil_append,
                    expandFromRunsAux]
                  have hlit_split : (rle.drop src).take (r.pos - src) =
                      (rle.drop src).take m ++ (rle.drop (src + m)).take (r.pos - (src + m)) := by
                    have := List.take_add (l := rle.drop src) (i := m) (j := r.pos - (src + m))
                    rw [show m + (r.pos - (src + m)) = r.pos - src by omega, List.drop_drop] at this
                    exact this
                  have hdrop_eq : (rle.drop (src + m)).drop (r.pos - (src + m) + 5) =
                      (rle.drop src).drop (r.pos - src + 5) := by
                    rw [List.drop_drop, List.drop_drop]; congr 1; omega
                  rw [hlit_split, hdrop_eq]
                  simp only [List.append_assoc]
                have hchunk_len : ((rle.drop src).take m).length = m := by simp; omega
                refine ⟨?_, ?_, h3⟩
                · rw [h1]
                  conv_rhs =>
                    rw [hrem_split, List.take_append, hchunk_len,
                        List.take_of_length_le (by rw [hchunk_len]; exact hm_le_k)]
                · rw [h2]
                  conv_rhs =>
                    rw [hrem_split, List.drop_append, hchunk_len,
                        List.drop_eq_nil_of_le (by rw [hchunk_len]; exact hm_le_k),
                        List.nil_append]
              · simp only [hlt, ↓reduceIte]
                have heq : src = r.pos := by omega
                have hsub := ihr rs.length (by simp only [List.length_cons] at hr; omega)
                  { src := r.pos + 5, runs := rs, fill := r.byte, left := 4 + r.extra.toNat }
                  hrest rfl
                have hrem_eq :
                    expandRemaining rle { src := src, runs := r :: rs, fill := fill, left := left } =
                      expandRemaining rle
                        { src := r.pos + 5, runs := rs, fill := r.byte, left := 4 + r.extra.toNat } := by
                  simp only [expandRemaining, hl0, heq, List.replicate_zero, List.nil_append,
                    expandFromRunsAux, Nat.sub_self, List.take_zero, Nat.zero_add, List.drop_drop]
                rw [hrem_eq]
                exact hsub

/-- Draining `ExpandState` in an arbitrary sequence of chunk sizes `ks`. -/
def expandChunks (rle : List UInt8) (st : ExpandState) : List Nat → List UInt8
  | [] => []
  | k :: ks =>
    let (chunk, st') := expandTake rle st k
    chunk ++ expandChunks rle st' ks

theorem expandChunks_eq_take (rle : List UInt8) (st : ExpandState) (ks : List Nat)
    (hsp : RunsSpaced st.src rle.length st.runs) :
    expandChunks rle st ks = (expandRemaining rle st).take ks.sum := by
  induction ks generalizing st with
  | nil => simp [expandChunks]
  | cons k ks ih =>
    simp only [expandChunks, List.sum_cons]
    have ⟨h1, h2, h3⟩ := expandTake_spec rle st k hsp
    rw [ih (expandTake rle st k).2 h3, h1, h2, ← List.take_add]

/-- Corollary: draining `Expand` in ANY sequence of chunk sizes covering `out.length`
produces `unrle rle` byte-for-byte. -/
theorem expandChunks_eq_unrle (rle : List UInt8) {runs : List RleRun} {out : List UInt8}
    (hfr : findRuns rle = .ok runs) (hu : unrle rle = .ok out)
    (ks : List Nat) (hsum : out.length ≤ ks.sum) :
    expandChunks rle { src := 0, runs := runs } ks = out := by
  have hsp := findRunsAux_spaced 0 rle hfr
  have hexp := findRuns_expand_eq_unrle rle hfr
  rw [hu] at hexp
  cases hexp
  have hrem : expandRemaining rle { src := 0, runs := runs } = expandFromRuns rle runs := by
    simp [expandRemaining, expandFromRuns]
  rw [expandChunks_eq_take rle _ ks (by simpa using hsp), hrem]
  exact List.take_of_length_le hsum

/-! ## 5. Quartet predicate, clean-RLE1 identity, and SIMD adjacency bitmask -/

/-- Exact quartet detector matching `src/crc.rs:has_rle1_quartet`. -/
def hasRle1Quartet : List UInt8 → Bool
  | a :: b :: c :: d :: rest =>
    (a == b && b == c && c == d) || hasRle1Quartet (b :: c :: d :: rest)
  | _ => false

/-- **Clean-RLE1 Identity Theorem (`src/crc.rs:try_update_clean_rle1_with`)**:
if a block has no 4-equal-byte quartet, RLE1 decoding is the identity (`unrle xs = .ok xs`). -/
theorem unrle_of_not_hasRle1Quartet (xs : List UInt8) (h : hasRle1Quartet xs = false) :
    unrle xs = .ok xs := by
  induction hn : xs.length using Nat.strong_induction_on generalizing xs with
  | _ n ih =>
    match xs with
    | [] => simp [unrle]
    | [a] => simp [unrle]
    | [a, b] => simp [unrle]
    | [a, b, c] => simp [unrle]
    | a :: b :: c :: d :: rest =>
      simp only [hasRle1Quartet, Bool.or_eq_false_iff] at h
      rw [unrle.eq_def]
      dsimp only
      simp only [h.1, Bool.false_eq_true, ↓reduceIte]
      have hlt : (b :: c :: d :: rest).length < n := by
        simp only [List.length_cons] at hn ⊢; omega
      rw [ih (b :: c :: d :: rest).length hlt (b :: c :: d :: rest) h.2 rfl]
      rfl

theorem hasRle1Quartet_iff_exists (xs : List UInt8) :
    hasRle1Quartet xs = true ↔
      ∃ (i : Nat) (h : i + 3 < xs.length),
        xs[i] = xs[i + 1] ∧ xs[i + 1] = xs[i + 2] ∧ xs[i + 2] = xs[i + 3] := by
  induction xs with
  | nil => simp [hasRle1Quartet]
  | cons a tail ih =>
    match tail with
    | [] => simp [hasRle1Quartet]
    | [b] => simp [hasRle1Quartet]
    | [b, c] =>
      simp only [hasRle1Quartet, Bool.false_eq_true, false_iff, not_exists]
      intro i hi; simp at hi; omega
    | b :: c :: d :: rest =>
      simp only [hasRle1Quartet, Bool.or_eq_true, Bool.and_eq_true, beq_iff_eq, ih]
      constructor
      · rintro (⟨⟨hab, hbc⟩, hcd⟩ | ⟨i, hi, h1, h2, h3⟩)
        · exact ⟨0, by simp, hab, hbc, hcd⟩
        · exact ⟨i + 1, by simp at hi ⊢; omega, h1, h2, h3⟩
      · rintro ⟨i, hi, h1, h2, h3⟩
        cases i with
        | zero => exact Or.inl ⟨⟨h1, h2⟩, h3⟩
        | succ j => exact Or.inr ⟨j, by simp at hi ⊢; omega, h1, h2, h3⟩

/-- **AVX2/BMI1 62-byte adjacency-mask theorem (`src/rle.rs:160-162`, `src/crc.rs:298, 329`)**:
If bit `k` of `m : BitVec 64` encodes `rle[i+k] == rle[i+k+1]`, then for every `k < 62`,
bit `k` of `m &&& (m >>> 1) &&& (m >>> 2)` is `true` iff bits `k`, `k+1`, `k+2` of `m` are all
`true` (i.e. `rle[i+k] == rle[i+k+1] == rle[i+k+2] == rle[i+k+3]`). -/
theorem adjMask_tri_getLsbD (m : BitVec 64) (k : Nat) (_hk : k < 62) :
    (m &&& (m >>> 1) &&& (m >>> 2)).getLsbD k =
      (m.getLsbD k && m.getLsbD (k + 1) && m.getLsbD (k + 2)) := by
  simp [BitVec.getLsbD_and, BitVec.getLsbD_ushiftRight, Nat.add_comm]

/-- **64-byte cross-block seam theorem (`src/crc.rs:328-329`)**:
If `prev_top2` carries adjacency bits `62` and `63` of block `b - 1` into bits `0` and `1` of
`cross = (m <<< 2) ||| prev_top2`, then bit `0` of `cross &&& (cross >>> 1) &&& (cross >>> 2)`
detects a quartet starting at `64*b - 2` (straddling `62, 63, 64, 65`) and bit `1` detects a
quartet starting at `64*b - 1` (straddling `63, 64, 65, 66`). -/
theorem cross_seam_bits (prev m : BitVec 64) :
    let prevTop2 := prev >>> 62
    let cross := (m <<< 2) ||| prevTop2
    let triCross := cross &&& (cross >>> 1) &&& (cross >>> 2)
    triCross.getLsbD 0 = (prev.getLsbD 62 && prev.getLsbD 63 && m.getLsbD 0) ∧
    triCross.getLsbD 1 = (prev.getLsbD 63 && m.getLsbD 0 && m.getLsbD 1) := by
  dsimp only
  constructor <;> simp

/-- **Concatenation quartet decomposition**: a quartet in `a ++ b` lies inside `a`, inside `b`,
or in the 6-byte seam `a.drop (a.length - 3) ++ b.take 3`. -/
theorem hasRle1Quartet_append (a b : List UInt8) :
    hasRle1Quartet (a ++ b) = true ↔
      hasRle1Quartet a = true ∨
      hasRle1Quartet b = true ∨
      hasRle1Quartet (a.drop (a.length - 3) ++ b.take 3) = true := by
  rw [hasRle1Quartet_iff_exists, hasRle1Quartet_iff_exists,
      hasRle1Quartet_iff_exists, hasRle1Quartet_iff_exists]
  constructor
  · rintro ⟨i, hi, h1, h2, h3⟩
    by_cases ha : i + 3 < a.length
    · refine Or.inl ⟨i, ha, ?_, ?_, ?_⟩
      · simpa [List.getElem_append_left (by omega : i < a.length),
               List.getElem_append_left (by omega : i + 1 < a.length)] using h1
      · simpa [List.getElem_append_left (by omega : i + 1 < a.length),
               List.getElem_append_left (by omega : i + 2 < a.length)] using h2
      · simpa [List.getElem_append_left (by omega : i + 2 < a.length),
               List.getElem_append_left ha] using h3
    · by_cases hb : a.length ≤ i
      · have hbi : i - a.length + 3 < b.length := by simp at hi; omega
        refine Or.inr (Or.inl ⟨i - a.length, hbi, ?_, ?_, ?_⟩)
        · have h1' : (a ++ b)[i] = b[i - a.length] := List.getElem_append_right hb
          have h2' : (a ++ b)[i + 1] = b[i - a.length + 1] := by
            rw [List.getElem_append_right (by omega)]; congr 1; omega
          exact h1'.symm.trans (h1.trans h2')
        · have h1' : (a ++ b)[i + 1] = b[i - a.length + 1] := by
            rw [List.getElem_append_right (by omega)]; congr 1; omega
          have h2' : (a ++ b)[i + 2] = b[i - a.length + 2] := by
            rw [List.getElem_append_right (by omega)]; congr 1; omega
          exact h1'.symm.trans (h2.trans h2')
        · have h1' : (a ++ b)[i + 2] = b[i - a.length + 2] := by
            rw [List.getElem_append_right (by omega)]; congr 1; omega
          have h2' : (a ++ b)[i + 3] = b[i - a.length + 3] := by
            rw [List.getElem_append_right (by omega)]; congr 1; omega
          exact h1'.symm.trans (h3.trans h2')
      · set s := a.length - 3
        have his : s ≤ i := by omega
        set j := i - s
        have hseam_get : ∀ d (hd : d ≤ 3),
            (a.drop s ++ b.take 3)[j + d]'(by simp at hi ⊢; omega) =
              (a ++ b)[i + d]'(by omega) := by
          intro d hd
          by_cases hlt : i + d < a.length
          · rw [List.getElem_append_left (by simp; omega), List.getElem_drop,
                List.getElem_append_left hlt]
            congr 1; omega
          · rw [List.getElem_append_right (by simp; omega), List.getElem_take,
                List.getElem_append_right (by omega)]
            congr 1; simp; omega
        have h0 := hseam_get 0 (by omega)
        simp only [Nat.add_zero] at h0
        refine Or.inr (Or.inr ⟨j, by simp at hi ⊢; omega, ?_, ?_, ?_⟩)
        · rw [h0, hseam_get 1 (by omega)]; exact h1
        · rw [hseam_get 1 (by omega), hseam_get 2 (by omega)]; exact h2
        · rw [hseam_get 2 (by omega), hseam_get 3 (by omega)]; exact h3
  · rintro (⟨i, hi, h1, h2, h3⟩ | ⟨i, hi, h1, h2, h3⟩ | ⟨j, hj, h1, h2, h3⟩)
    · refine ⟨i, by simp; omega, ?_, ?_, ?_⟩
      · simpa [List.getElem_append_left (by omega : i < a.length),
               List.getElem_append_left (by omega : i + 1 < a.length)] using h1
      · simpa [List.getElem_append_left (by omega : i + 1 < a.length),
               List.getElem_append_left (by omega : i + 2 < a.length)] using h2
      · simpa [List.getElem_append_left (by omega : i + 2 < a.length),
               List.getElem_append_left hi] using h3
    · refine ⟨a.length + i, by simp; omega, ?_, ?_, ?_⟩
      · rw [List.getElem_append_right (by omega), List.getElem_append_right (by omega)]
        simpa [Nat.add_sub_cancel_left, show a.length + i + 1 - a.length = i + 1 by omega] using h1
      · rw [List.getElem_append_right (by omega), List.getElem_append_right (by omega)]
        simpa [show a.length + i + 1 - a.length = i + 1 by omega,
               show a.length + i + 2 - a.length = i + 2 by omega] using h2
      · rw [List.getElem_append_right (by omega), List.getElem_append_right (by omega)]
        simpa [show a.length + i + 2 - a.length = i + 2 by omega,
               show a.length + i + 3 - a.length = i + 3 by omega] using h3
    · set s := a.length - 3
      have hhj : j + 3 < (a.drop s).length + (b.take 3).length := by
        simpa [s, List.length_append] using hj
      have hdrop_s : (a.drop s).length = a.length - s := List.length_drop
      have htake_3 : (b.take 3).length = min 3 b.length := List.length_take
      have hseam_get : ∀ d (hd : d ≤ 3),
          (a ++ b)[s + j + d]'(by simp [List.length_append]; omega) =
            (a.drop s ++ b.take 3)[j + d]'(by rw [List.length_append]; omega) := by
        intro d hd
        by_cases hlt : j + d < (a.drop s).length
        · rw [List.getElem_append_left hlt, List.getElem_drop,
              List.getElem_append_left (by omega)]
          congr 1; omega
        · rw [List.getElem_append_right (by omega), List.getElem_append_right (by omega),
              List.getElem_take]
          congr 1; omega
      have h0 := hseam_get 0 (by omega)
      simp only [Nat.add_zero] at h0
      refine ⟨s + j, by simp [List.length_append]; omega, ?_, ?_, ?_⟩
      · rw [h0, hseam_get 1 (by omega)]; exact h1
      · rw [hseam_get 1 (by omega), hseam_get 2 (by omega)]; exact h2
      · rw [hseam_get 2 (by omega), hseam_get 3 (by omega)]; exact h3

/-! ## 6. RLE1 encoder and constructive roundtrip theorem (`unrle (rle1Encode raw) = .ok raw`) -/

/-- Count leading copies of `c` in `xs`. -/
def countLeading (c : UInt8) : List UInt8 → Nat
  | [] => 0
  | x :: xs => if x == c then 1 + countLeading c xs else 0

private theorem take_countLeading (c : UInt8) (xs : List UInt8) (k : Nat)
    (hk : k ≤ countLeading c xs) :
    xs.take k = List.replicate k c ∧ k ≤ xs.length := by
  induction xs generalizing k with
  | nil =>
    simp [countLeading] at hk
    subst hk
    simp
  | cons x xs ih =>
    cases k with
    | zero => simp
    | succ k' =>
      simp only [countLeading] at hk
      by_cases hxc : x == c
      · simp only [hxc, ↓reduceIte] at hk
        have ⟨h1, h2⟩ := ih k' (by omega)
        have hxeq : x = c := by simpa [beq_iff_eq] using hxc
        subst hxeq
        exact ⟨by simp [List.take_succ_cons, List.replicate_succ, h1], by simp; omega⟩
      · simp [hxc] at hk

private theorem drop_countLeading_head_ne (c : UInt8) (xs : List UInt8) :
    match xs.drop (countLeading c xs) with
    | [] => True
    | y :: _ => y ≠ c := by
  induction xs with
  | nil => simp [countLeading]
  | cons x xs ih =>
    simp only [countLeading]
    by_cases hxc : x == c
    · simp only [hxc, ↓reduceIte, show 1 + countLeading c xs = countLeading c xs + 1 by omega,
        List.drop_succ_cons]
      exact ih
    · simp only [hxc, Bool.false_eq_true, ↓reduceIte, List.drop_zero]
      intro h; exact hxc (by simp [h])

/-- Standard bzip2 RLE1 encoder: maximal equal-byte runs split into chunks of at most 259 bytes;
runs of length `1..=3` emit literally; runs of length `4 + e` (`0 ≤ e ≤ 255`) emit
`[c, c, c, c, e]`. -/
def rle1Encode : List UInt8 → List UInt8
  | [] => []
  | c :: rest =>
    let k := min 258 (countLeading c rest)
    let tail := rest.drop k
    if k < 3 then
      List.replicate (1 + k) c ++ rle1Encode tail
    else
      c :: c :: c :: c :: UInt8.ofNat (k - 3) :: rle1Encode tail
termination_by xs => xs.length
decreasing_by
  all_goals (simp only [List.length_drop, List.length_cons]; omega)

/-- `rle1Encode` preserves non-emptiness and preserves the first byte of any non-empty input. -/
theorem rle1Encode_head_eq (c : UInt8) (rest : List UInt8) :
    ∃ tail', rle1Encode (c :: rest) = c :: tail' := by
  rw [rle1Encode]
  dsimp only
  split
  · refine ⟨List.replicate (min 258 (countLeading c rest)) c ++
      rle1Encode (rest.drop (min 258 (countLeading c rest))), ?_⟩
    rw [show 1 + min 258 (countLeading c rest) = min 258 (countLeading c rest) + 1 by omega,
        List.replicate_succ, List.cons_append]
  · exact ⟨_, rfl⟩

theorem rle1Encode_nonempty {raw : List UInt8} (h : raw ≠ []) : rle1Encode raw ≠ [] := by
  cases raw with
  | nil => contradiction
  | cons c rest =>
    obtain ⟨t, ht⟩ := rle1Encode_head_eq c rest
    rw [ht]; simp

/-- Helper: prepending `m ≤ 3` copies of `c` before a list `ys` whose head (if any) is `≠ c`
commutes through `unrle`. -/
private theorem unrle_prepend_short_lit (c : UInt8) (m : Nat) (hm : m ≤ 3) (ys : List UInt8)
    (hhead : ∀ y ys', ys = y :: ys' → y ≠ c) :
    unrle (List.replicate m c ++ ys) = (unrle ys).map (List.replicate m c ++ ·) := by
  match m with
  | 0 =>
    simp only [List.replicate_zero, List.nil_append]
    cases unrle ys <;> rfl
  | 1 =>
    simp only [List.replicate_one, List.singleton_append]
    cases ys with
    | nil => simp [unrle, Except.map]
    | cons y1 r1 =>
      have hne1 : y1 ≠ c := hhead y1 r1 rfl
      cases r1 with
      | nil => simp [unrle, Except.map]
      | cons y2 r2 =>
        cases r2 with
        | nil => simp [unrle, Except.map]
        | cons y3 r3 =>
          rw [unrle_lit_ne c y1 y2 y3 r3 (fun h => hne1 h.1.symm)]
  | 2 =>
    simp only [List.replicate_succ, List.replicate_zero, List.cons_append, List.nil_append]
    cases ys with
    | nil => simp [unrle, Except.map]
    | cons y1 r1 =>
      have hne1 : y1 ≠ c := hhead y1 r1 rfl
      cases r1 with
      | nil => simp [unrle, Except.map]
      | cons y2 r2 =>
        rw [unrle_lit_ne c c y1 y2 r2 (fun h => hne1 h.2.1.symm)]
        have h1 := unrle_prepend_short_lit c 1 (by omega) (y1 :: y2 :: r2)
          (fun y _ hy => by cases hy; exact hne1)
        simp only [List.replicate_one, List.singleton_append] at h1
        rw [h1]
        cases unrle (y1 :: y2 :: r2) <;> rfl
  | 3 =>
    simp only [List.replicate_succ, List.replicate_zero, List.cons_append, List.nil_append]
    cases ys with
    | nil => simp [unrle, Except.map]
    | cons y1 r1 =>
      have hne1 : y1 ≠ c := hhead y1 r1 rfl
      rw [unrle_lit_ne c c c y1 r1 (fun h => hne1 h.2.2.symm)]
      have h2 := unrle_prepend_short_lit c 2 (by omega) (y1 :: r1)
        (fun y _ hy => by cases hy; exact hne1)
      simp only [List.replicate_succ, List.replicate_zero, List.cons_append, List.nil_append] at h2
      rw [h2]
      cases unrle (y1 :: r1) <;> rfl

/-- **RLE1 Constructive Roundtrip Theorem**:
For every byte sequence `raw : List UInt8`, decoding the RLE1-encoded sequence recovers `raw`
exactly with zero error. -/
theorem unrle_rle1Encode (raw : List UInt8) : unrle (rle1Encode raw) = .ok raw := by
  induction hn : raw.length using Nat.strong_induction_on generalizing raw with
  | _ n ih =>
    match raw with
    | [] => simp [rle1Encode, unrle]
    | c :: rest =>
      rw [rle1Encode]
      dsimp only
      set k := min 258 (countLeading c rest)
      set tail := rest.drop k
      have hk_le : k ≤ countLeading c rest := Nat.min_le_right _ _
      have ⟨htake, _⟩ := take_countLeading c rest k hk_le
      have hih : unrle (rle1Encode tail) = .ok tail :=
        ih tail.length (by simp [tail] at hn ⊢; omega) tail rfl
      have hraw_split : c :: rest = List.replicate (1 + k) c ++ tail := by
        have h1 : rest = rest.take k ++ tail := (List.take_append_drop k rest).symm
        rw [h1, htake, show 1 + k = k + 1 by omega, List.replicate_succ, List.cons_append]
      split
      · rename_i hlt
        have hk_eq : k = countLeading c rest := by omega
        have hhead_tail : ∀ y ys', rle1Encode tail = y :: ys' → y ≠ c := by
          intro y ys' heq
          have hdrop := drop_countLeading_head_ne c rest
          rw [← hk_eq] at hdrop
          cases htail : tail with
          | nil => rw [htail, rle1Encode] at heq; cases heq
          | cons t0 ts =>
            have hdrop' : rest.drop k = t0 :: ts := htail
            rw [hdrop'] at hdrop
            rw [htail] at heq
            obtain ⟨t', ht'⟩ := rle1Encode_head_eq t0 ts
            rw [ht'] at heq
            cases heq
            exact hdrop
        rw [unrle_prepend_short_lit c (1 + k) (by omega) (rle1Encode tail) hhead_tail,
            hih]
        simp [Except.map, hraw_split]
      · rename_i hge
        have hlt256 : k - 3 < UInt8.size := by change k - 3 < 256; omega
        have htoNat : (UInt8.ofNat (k - 3)).toNat = k - 3 := UInt8.toNat_ofNat_of_lt hlt256
        rw [unrle_quartet_cons, hih]
        simp only [Except.map, htoNat, show 4 + (k - 3) = 1 + k by omega]
        rw [← hraw_split]

end LeanBwt.BackEnd
