module

prelude
public import Init.Prelude
public import Init.Data.List.Basic
public import Init.Data.UInt.Basic

/-!
# Mathlib-Free `WordIET` Mirror (Cross-Toolchain Seam)

This module is intentionally kept **byte-for-byte identical** in two Lean environments:
1. `research/explorations/elimination-chain-production/anneal/proof/WordIETMirror.lean`
   (Lean 4.35.0, Anneal `"role": "specification"` module — its SHA-256 is recorded in
   `receipt.json`, with zero Mathlib and zero Anneal-specific imports);
2. `research/lean-bwt/LeanBwt/WordIETMirror.lean`
   (Lean 4.37.1, imported by `LeanBwt.AnnealBridge` to prove exact equality with
   `LeanBwt.WordIET.step` and `(LeanBwt.elimToWidth target S hS).1`).

Because it imports only `Init.Prelude`, `Init.Data.List.Basic`, and `Init.Data.UInt.Basic`,
the entire cross-toolchain seam between Anneal's MIR semantics and `lean-bwt`'s Mathlib-backed
BWT inversion proof reduces to checking the SHA-256 identity of this single file.
-/

@[expose] public section

namespace WordIETMirror

/-- Purely recursive list indexing (`none` if out of range), avoiding any dependency on
either Mathlib or Anneal's `Trusted.MirSemantics`. -/
def nth? {α : Type} : List α → Nat → Option α
  | [], _ => none
  | x :: _, 0 => some x
  | _ :: xs, n + 1 => nth? xs n

/-- Duplicate-free list predicate (`nth? L i = some u → nth? L j = some u → i = j`). -/
def listNoDup (L : List Nat) : Prop :=
  ∀ i j u, nth? L i = some u → nth? L j = some u → i = j

/-- Rightmost element of a list of 1-based node IDs (`0` for the empty list). -/
def listTail (L : List Nat) : Nat :=
  match L with
  | [] => 0
  | _ =>
    match nth? L (L.length - 1) with
    | some u => u
    | none => 0

/-- Drop the last element of a list (`[]` on `[]`). -/
def dropLast : List Nat → List Nat
  | [] => []
  | [_] => []
  | u :: us => u :: dropLast us

/-- Insert `ins` immediately after the first occurrence of `anchor` in a list. -/
def insertAfter (anchor ins : Nat) : List Nat → List Nat
  | [] => []
  | u :: us => if u = anchor then u :: ins :: us else u :: insertAfter anchor ins us

/-- Replace the first occurrence of `old` with `new` in a list. -/
def replaceFirst (old new : Nat) : List Nat → List Nat
  | [] => []
  | u :: us => if u = old then new :: us else u :: replaceFirst old new us

/-- Pointwise function update on `Nat`. -/
def updateFn {α : Type} (f : Nat → α) (k : Nat) (v : α) : Nat → α :=
  fun u => if u = k then v else f u

/-- Abstract state of a word-carrying interval exchange (Mathlib-free mirror of
`LeanBwt.WordIET UInt8 Nat`): two orderings `side0` (`top`) and `side1` (`bot`) of the
active interval labels, together with each label's width and accumulated byte word. -/
structure WordIET where
  side0 : List Nat
  side1 : List Nat
  width : Nat → Nat
  word  : Nat → List UInt8

/-- Total width of a list of interval labels under `st.width`. -/
def WordIET.listWidth (st : WordIET) : List Nat → Nat
  | [] => 0
  | u :: us => st.width u + st.listWidth us

/-- Total active width of a `WordIET` state (measured along `side0`). -/
def WordIET.totalWidth (st : WordIET) : Nat :=
  st.listWidth st.side0

/-- Well-formedness of a `WordIET` state: duplicate-free sides over the same active label
set, with strictly positive widths on every active interval. -/
def WordIET.WellFormed (st : WordIET) : Prop :=
  listNoDup st.side0 ∧
  listNoDup st.side1 ∧
  (∀ u, u ∈ st.side0 ↔ u ∈ st.side1) ∧
  (∀ u, u ∈ st.side0 → 0 < st.width u)

/-- One step of right-end Rauzy / elimination-chain induction on `WordIET`, matching the
four branches of `eliminate_narrow` (`x = y`, `aw < bw`, `bw < aw`, `aw = bw`). -/
def WordIET.step (st : WordIET) : WordIET :=
  let x := listTail st.side0
  let y := listTail st.side1
  let aw := st.width x
  let bw := st.width y
  if x = 0 ∨ y = 0 then
    st
  else if x = y then
    { st with
      side0 := dropLast st.side0
      side1 := dropLast st.side1 }
  else
    let joined := st.word x ++ st.word y
    if aw < bw then
      { side0 := insertAfter y x (dropLast st.side0)
        side1 := st.side1
        width := updateFn st.width y (bw - aw)
        word  := updateFn st.word x joined }
    else if bw < aw then
      { side0 := st.side0
        side1 := insertAfter x y (dropLast st.side1)
        width := updateFn st.width x (aw - bw)
        word  := updateFn st.word y joined }
    else
      { side0 := replaceFirst y x (dropLast st.side0)
        side1 := dropLast st.side1
        width := st.width
        word  := updateFn st.word x joined }

/-- Fuel-bounded right-end elimination loop: step while `totalWidth > target`. -/
def WordIET.elimLoop (target : Nat) : Nat → WordIET → WordIET
  | 0, st => st
  | fuel + 1, st =>
    if st.totalWidth ≤ target then st
    else WordIET.elimLoop target fuel st.step

/-- Mathlib-free mirror of `(LeanBwt.elimToWidth target S hS).1`: run `WordIET.step`
until `totalWidth ≤ target` (bounded by `st.totalWidth` steps because every active step
removes at least one row). -/
def WordIET.elimToWidth (st : WordIET) (target : Nat) : WordIET :=
  WordIET.elimLoop target st.totalWidth st

end WordIETMirror

end
