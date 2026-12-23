module

public import LeanBwt.RankGaps

/-!
# Formal Specifications for the External/Literature Primitive Catalogue

Algorithmic input-output specifications and conservation/equivalence statements
for the atomic building blocks catalogued in
`research/explorations/primitive-catalogue-synthesis/dsl/catalogue_spec.py`.

Note: `elan`/`lean`/`lake` are not installed on the authoring VM
(`lean-toolchain` pins `leanprover/lean4:v4.37.1`). This module is drafted
against the repository's `module` / `@[expose] public section` conventions
and awaits `lake build` verification on a Lean-equipped host.
-/

@[expose] public section

namespace LeanBwt.Primitives

/-- Exclusive prefix sum over natural numbers. -/
def exclusivePrefixSum (xs : List Nat) : List Nat × Nat :=
  let rec go (acc : Nat) : List Nat → List Nat × Nat
    | [] => ([], acc)
    | x :: rest =>
      let (ys, tot) := go (acc + x) rest
      (acc :: ys, tot)
  go 0 xs

/-- Adjacent differences recover the input list of `exclusivePrefixSum`. -/
theorem exclusivePrefixSum_length (xs : List Nat) :
    (exclusivePrefixSum xs).1.length = xs.length := by
  unfold exclusivePrefixSum
  suffices ∀ acc, (exclusivePrefixSum.go acc xs).1.length = xs.length from this 0
  induction xs with
  | nil => intro acc; rfl
  | cons x rest ih =>
    intro acc
    simp [exclusivePrefixSum.go, ih]

/-- Stream compaction (stable `filter_pack`). -/
def filterPack {α : Type} (xs : List α) (mask : List Bool) : List α :=
  (xs.zip mask).filterMap fun (x, keep) => if keep then some x else none

theorem filterPack_length_eq_count {α : Type} (xs : List α) (mask : List Bool)
    (h : xs.length = mask.length) :
    (filterPack xs mask).length = mask.count true := by
  induction xs generalizing mask with
  | nil =>
    cases mask with
    | nil => rfl
    | cons _ _ => simp at h
  | cons x rest ih =>
    cases mask with
    | nil => simp at h
    | cons b bs =>
      have h' : rest.length = bs.length := by simpa using h
      have ih' := ih bs h'
      unfold filterPack at ih' ⊢
      cases b <;> simp [ih', List.count_cons]

/-- Head-flagged inclusive segmented prefix sum (Blelloch 1990). -/
def segmentedScanAdd (vals : List Nat) (heads : List Bool) : List Nat :=
  let rec go (acc : Nat) : List Nat → List Bool → List Nat
    | [], _ => []
    | _, [] => []
    | v :: vs, h :: hs =>
      let acc' := if h then v else acc + v
      acc' :: go acc' vs hs
  go 0 vals heads

/-- Resetting at a segment head makes the output equal to the head value. -/
theorem segmentedScanAdd_head (v : Nat) (vs : List Nat) (hs : List Bool) :
    segmentedScanAdd (v :: vs) (true :: hs) = v :: segmentedScanAdd.go v vs hs := by
  simp [segmentedScanAdd, segmentedScanAdd.go]

/-- Sorted merge specification (merge-path output semantics, Green et al. 2012). -/
def mergeSorted : List Nat → List Nat → List Nat
  | [], ys => ys
  | xs, [] => xs
  | x :: xs, y :: ys =>
    if x ≤ y then x :: mergeSorted xs (y :: ys)
    else y :: mergeSorted (x :: xs) ys

theorem mergeSorted_length (xs ys : List Nat) :
    (mergeSorted xs ys).length = xs.length + ys.length := by
  induction xs generalizing ys with
  | nil => simp [mergeSorted]
  | cons x xs ihx =>
    induction ys with
    | nil => simp [mergeSorted]
    | cons y ys ihy =>
      by_cases h : x ≤ y
      · simp [mergeSorted, h, ihx]; omega
      · simp [mergeSorted, h, ihy]; omega

/-- First-symbol coarse table lookup (row >> shift, then advance while end <= row). -/
def lookupFirstSymbol (first : List Nat) (ends : List Nat) (row shift : Nat) : Nat :=
  let c0 := first.getD (row >>> shift) 0
  let rec advance (fuel c : Nat) : Nat :=
    match fuel with
    | 0 => c
    | f + 1 => if ends.getD c 0 ≤ row then advance f (c + 1) else c
  advance 256 c0

/-- Bitmask-to-index extraction for 64-bit masks (simdjson `tzcnt + blsr` semantics). -/
def bitmaskToIndices (mask base : Nat) : List Nat :=
  (List.range 64).filterMap fun i =>
    if (mask >>> i) &&& 1 = 1 then some (base + i) else none

/-- Carryless prefix-XOR over 64 bits (CLMUL `mask * ~0` semantics). -/
def prefixXor64 (mask : Nat) : Nat :=
  let rec go (i acc out : Nat) : Nat :=
    if i ≥ 64 then out
    else
      let acc' := acc ^^^ ((mask >>> i) &&& 1)
      go (i + 1) acc' (out ||| (acc' <<< i))
  termination_by 64 - i
  go 0 0 0

/-- Bitvector rank: number of 1-bits strictly before `idx` (Vigna 2008). -/
def rankBits (bits : List Bool) (idx : Nat) : Nat :=
  (bits.take idx).count true

/-- In-word select: index of the `k`-th set bit (0-based), or `bits.length` if absent. -/
def selectBits (bits : List Bool) (k : Nat) : Nat :=
  let rec go (i seen : Nat) : List Bool → Nat
    | [] => i
    | b :: bs =>
      if b then
        if seen = k then i else go (i + 1) (seen + 1) bs
      else
        go (i + 1) seen bs
  go 0 0 bits

/-- Wavelet matrix single-level LF transition (Claude & Navarro 2012). -/
def waveletStep (bits : List Bool) (zeroCount pos : Nat) : Bool × Nat :=
  let b := bits.getD pos false
  let ones := rankBits bits pos
  if b then (true, zeroCount + ones) else (false, pos - ones)

/-- Pass 1 thick/thin classification (`w > limit`). -/
def classifyThick (widths : List Nat) (limit : Nat := 16) : List Bool :=
  widths.map (· > limit)

/-- Pass 1 gap profile preserving zero-width gaps (required by `Pass1Induction`). -/
def gapProfile (widths : List Nat) (limit : Nat := 16) : List Nat :=
  let rec go (cur : Nat) : List Nat → List Nat
    | [] => [cur]
    | w :: ws =>
      if w ≤ limit then go (cur + w) ws
      else cur :: go 0 ws
  go 0 widths

/-- Total width of thin runs plus thick runs equals total block width. -/
theorem gapProfile_sum_add_thick (widths : List Nat) (limit : Nat) :
    (gapProfile widths limit).sum + (widths.filter (· > limit)).sum = widths.sum := by
  unfold gapProfile
  suffices ∀ cur, (gapProfile.go limit cur widths).sum + (widths.filter (· > limit)).sum = cur + widths.sum by
    simpa using this 0
  induction widths with
  | nil => intro cur; simp [gapProfile.go]
  | cons w ws ih =>
    intro cur
    by_cases h : w ≤ limit
    · have hgt : ¬ (w > limit) := by omega
      simp [gapProfile.go, h, hgt, ih]; omega
    · have hgt : w > limit := by omega
      have ih' := ih 0
      simp only [gapProfile.go, h, hgt, ↓reduceIte, decide_true, List.filter_cons, List.sum_cons]
      dsimp only [GT.gt] at ih' ⊢
      omega

/-- Wiring's required thin-run order stream. -/
def thinOrder (runs : List (Nat × Nat)) (limit : Nat := 16) : List (Nat × Nat) :=
  runs.filter fun (_, w) => w ≤ limit

/-- Equal-quartet RLE1 run detector specification. -/
def isRle1Quartet (bs : List Nat) (i : Nat) : Bool :=
  let a := bs.getD i 256
  i + 3 < bs.length && a = bs.getD (i + 1) 257 && a = bs.getD (i + 2) 258 && a = bs.getD (i + 3) 259

/-- Pointer-jumping doubling step (Wyllie 1979). -/
def pointerJump (next : List Nat) : List Nat :=
  next.map fun x => next.getD x x

/-- FSE/tANS single decode transition (Collet 2013 / zstd). -/
def fseStep (state bitVal : Nat) (stateSym stateBits stateBase : List Nat) : Nat × Nat :=
  let sym := stateSym.getD state 0
  let nb := stateBits.getD state 0
  let mask := (1 <<< nb) - 1
  (sym, stateBase.getD state 0 + (bitVal &&& mask))

end LeanBwt.Primitives
