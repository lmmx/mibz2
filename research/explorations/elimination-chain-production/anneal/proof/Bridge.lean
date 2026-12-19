module

prelude
public import Init.Data.BitVec.Lemmas
public import Init.Data.Nat.Lemmas
public import Init.Data.List.Lemmas
public import Spec
public import Captured
public import ElimCore

/-!
# Functional Bridge Statement: `eliminate_narrow_raw` ↔ `WordIET.step`

**STATEMENT ONLY — UNPROVED (`sorry`).**

This file is intentionally **excluded** from `proof/request.json` and is **not** imported by
`Proof.lean`, so Anneal's safety receipt (`receipt.json`) remains untainted with `0 sorry`.

It writes down the functional refinement statement that would connect the Anneal-verified
raw-pointer elimination loop (`Captured.body_17`, `eliminate_narrow_raw`) to the mathematical
algorithm layer planned for `research/lean-bwt` (`WordIET`, `WordIET.step`, `step_totalWidth`):

1. **Abstraction relation (`ArenaRepresentsWordIET`)**: specifies which `WordIET` state the
   arena's doubly-linked lists (side 0 and side 1), logical widths (arena widths overridden by
   the register-resident tails `aw`, `bw`), and flat-tape words (arena words overridden by
   `wx`, `wy`, decoded across inline and `FLAT_ESC` cold entries) represent.
2. **Single-iteration refinement (`eliminate_narrow_iter_refines_wordIET_step`)**: states that
   one non-failing iteration of `eliminate_narrow_raw` (`bb7 → bb7` under `left > 0`,
   `failed = false`, and `Spec.CoupledInv`) performs exactly one `WordIET.step` on the
   represented state across all four branches (`x = y`, `aw < bw`, `bw < aw`, `aw = bw`),
   decreasing both `left` and `totalWidth` by `min aw bw`.

Because Anneal's verification environment forbids Mathlib and `research/lean-bwt` is not yet
on `master`, `WordIET` and `WordIET.step` are stated directly here in Anneal's Lean core
vocabulary so this file typechecks against `Spec`, `Captured`, and `ElimCore`. When
`research/lean-bwt` lands, `WordIET` / `WordIET.step` here can be replaced by (or shown
isomorphic to) the Mathlib-based `LeanBwt.WordIET` definitions.
-/

set_option maxHeartbeats 200000

public section

namespace Bridge

open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp Spec ElimCore

noncomputable section

/-! ## 1. Abstract `WordIET` State and One-Step Transition -/

/-- Abstract state of a word-carrying interval exchange (mirroring the `WordIET` layer in
`research/lean-bwt`): two orderings `side0` and `side1` of the active interval labels,
together with each label's positive width and accumulated byte word. The rightmost (tail)
elements of `side0` and `side1` are the active pair `(x, y)` operated on by `step`. -/
structure WordIET where
  side0 : List Nat
  side1 : List Nat
  width : Nat → Nat
  word  : Nat → List UInt8

/-- Total width of a list of interval labels under `width`. -/
def WordIET.listWidth (st : WordIET) : List Nat → Nat
  | [] => 0
  | u :: us => st.width u + st.listWidth us

/-- Total active width of a `WordIET` state (measured along `side0`; equals `side1`'s width
when `WellFormed`). -/
def WordIET.totalWidth (st : WordIET) : Nat :=
  st.listWidth st.side0

/-- Well-formedness of a `WordIET` state: duplicate-free sides over the same active label set,
with strictly positive widths on every active interval. -/
def WordIET.WellFormed (st : WordIET) : Prop :=
  listNoDup st.side0 ∧
  listNoDup st.side1 ∧
  (∀ u, u ∈ st.side0 ↔ u ∈ st.side1) ∧
  (∀ u, u ∈ st.side0 → 0 < st.width u)

/-- Drop the last element of a list (returns `[]` on `[]`). -/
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

/-- Pointwise function update. -/
def updateFn {α : Type} (f : Nat → α) (k : Nat) (v : α) : Nat → α :=
  fun u => if u = k then v else f u

/-- One step of right-end Rauzy / elimination-chain induction on a `WordIET` state, matching
the four branches of `eliminate_narrow` (`x = y`, `aw < bw`, `bw < aw`, `aw = bw`):

- **`x = y`** (self-matched tail, `aw = bw`): pop `x` from both `side0` and `side1`.
- **`x ≠ y`, `aw < bw`**: pop `x` from `side0`, re-insert `x` after `y` in `side0` carrying
  `word x ++ word y`, and shrink `y`'s width to `bw - aw`.
- **`x ≠ y`, `bw < aw`**: pop `y` from `side1`, re-insert `y` after `x` in `side1` carrying
  `word x ++ word y`, and shrink `x`'s width to `aw - bw`.
- **`x ≠ y`, `aw = bw`**: pop `x` from `side0`, replace `y` with `x` in `side0` carrying
  `word x ++ word y`, and pop `y` from `side1` (eliminating `y`). -/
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

/-! ## 2. Decoding Arena Links, Logical Widths, and Flat-Tape Words -/

/-- Extract initialized byte values from a slice of `AllocByte`s. -/
def extractInitBytes : List AllocByte → List UInt8
  | [] => []
  | .init b _ :: rest => b :: extractInitBytes rest
  | .uninit :: rest => 0 :: extractInitBytes rest

/-- Read `len` bytes from the flat tape allocation `v` starting at relative offset `relOff`. -/
def readTapeSlice (allocs : List Allocation) (v : PtrVal) (relOff len : Nat) : List UInt8 :=
  match v.allocId with
  | none => []
  | some aid =>
    match findAllocation aid allocs with
    | none => []
    | some a =>
      extractInitBytes ((a.bytes.drop (v.offsetBytes.toNat + relOff)).take len)

/-- Decode a packed 32-bit tape word `rawWord` into its byte sequence in `v`:
- `0` denotes the empty word `[]`;
- `hdr = rawWord / FLAT_SPACE < FLAT_ESC` denotes an inline/short word of length `hdr` at
  `p = rawWord % FLAT_SPACE`;
- `hdr ≥ FLAT_ESC` denotes a cold word whose 4-byte little-endian length `n` lives at `p - 4`
  and whose `n` payload bytes live at `p .. p + n`. -/
def decodeTapeWord (allocs : List Allocation) (v : PtrVal) (rawWord : Nat) : List UInt8 :=
  if rawWord = 0 then
    []
  else
    let p := Nat.mod rawWord flatSpace
    let hdr := Nat.div rawWord flatSpace
    let n := if hdr < flatEsc then hdr else readU32At allocs v (p - 4)
    readTapeSlice allocs v p n

/-- Logical packed word of node `u`, accounting for register-resident tails `wx` (at `x`)
and `wy` (at `y`). -/
def logWord (allocs : List Allocation) (a : PtrVal) (x y wx wy u : Nat) : Nat :=
  if u = 0 then 0
  else if u = x then wx
  else if u = y then wy
  else arenaReadWord allocs a u

/-- Abstraction relation: the concrete arena `a`, flat tape `v`, and loop-head registers
`(x, y, aw, bw, wx, wy)` represent the abstract `WordIET` state `st` with retained prefix
width `m` and remaining elimination budget `left` (so `st.totalWidth = m + left`). -/
def ArenaRepresentsWordIET
    (allocs : List Allocation) (a v : PtrVal)
    (nodes x y aw bw wx wy m left : Nat) (st : WordIET) : Prop :=
  st.WellFormed ∧
  (∀ u, u ∈ st.side0 → 1 ≤ u ∧ u < nodes) ∧
  listTail st.side0 = x ∧
  listTail st.side1 = y ∧
  DoublyLinkedSide allocs a 0 st.side0 ∧
  DoublyLinkedSide allocs a 1 st.side1 ∧
  (∀ u, u ∈ st.side0 → st.width u = logWidth allocs a x y aw bw u) ∧
  (∀ u, u ∈ st.side0 → st.word u = decodeTapeWord allocs v (logWord allocs a x y wx wy u)) ∧
  (x = y → aw = bw ∧ wx = wy) ∧
  st.totalWidth = m + left

/-! ## 3. Functional Refinement Statements (Unproved — `sorry`) -/

/-- Loop-head MIR frame of `Captured.body_17` (`eliminate_narrow_raw`) at `bb7`, statement 0,
carrying the concrete registers `(a, v, limit, stop, failed, left, taken, x, y, aw, bw, wx, wy)`. -/
def elimLoopHeadState (cm : CallerMemory) (mem : MemoryState)
    (a v : PtrVal) (limit stop left taken x y aw bw wx wy : ScalarVal) (failed : Bool) : State :=
  let locals :=
    initLocalsLoop Captured.body_17
      [.tuple [.ptr a], .ptr v, .scalar limit, .scalar stop, .bool failed, .scalar left, .scalar taken]
      0 Captured.body_17.locals
  let set (ls : List LocalSlot) (i : Nat) (s : LocalSlot) : List LocalSlot :=
    (setElem? ls i s).getD ls
  let ls :=
    set (set (set (set (set (set (set locals 8 (.immediate (some (.scalar x))))
      10 (.immediate (some (.scalar y))))
      12 (.immediate (some (.scalar aw))))
      15 (.immediate (some (.scalar bw))))
      18 (.immediate (some (.scalar wx))))
      21 (.immediate (some (.scalar wy))))
      24 (.immediate (some .unit))
  stateV2 (frameV2 17 7 0 ls) cm mem

/-- **Abstract cost / termination law (`step_totalWidth`)**: when `st` is well-formed and
non-empty (`x, y ≠ 0`), one `WordIET.step` reduces `st.totalWidth` by `min(aw, bw)`.

**STATEMENT ONLY — UNPROVED (`sorry`).** -/
theorem step_totalWidth (st : WordIET)
    (hWF : st.WellFormed)
    (hX : listTail st.side0 ≠ 0) (hY : listTail st.side1 ≠ 0) :
    let aw := st.width (listTail st.side0)
    let bw := st.width (listTail st.side1)
    st.step.totalWidth = st.totalWidth - (if aw < bw then aw else bw) := by
  sorry

/-- **Branch-by-branch characterization of `WordIET.step`**: makes explicit the four cases
(`x = y`, `aw < bw`, `bw < aw`, `aw = bw`) performed by `eliminate_narrow_raw`.

**STATEMENT ONLY — UNPROVED (`sorry`).** -/
theorem wordIET_step_four_branches (st : WordIET)
    (hX : listTail st.side0 ≠ 0) (hY : listTail st.side1 ≠ 0) :
    let x := listTail st.side0
    let y := listTail st.side1
    let aw := st.width x
    let bw := st.width y
    let joined := st.word x ++ st.word y
    (x = y →
      st.step = { st with side0 := dropLast st.side0, side1 := dropLast st.side1 }) ∧
    (x ≠ y → aw < bw →
      st.step = { side0 := insertAfter y x (dropLast st.side0)
                  side1 := st.side1
                  width := updateFn st.width y (bw - aw)
                  word  := updateFn st.word x joined }) ∧
    (x ≠ y → bw < aw →
      st.step = { side0 := st.side0
                  side1 := insertAfter x y (dropLast st.side1)
                  width := updateFn st.width x (aw - bw)
                  word  := updateFn st.word y joined }) ∧
    (x ≠ y → aw = bw →
      st.step = { side0 := replaceFirst y x (dropLast st.side0)
                  side1 := dropLast st.side1
                  width := st.width
                  word  := updateFn st.word x joined }) := by
  sorry

/-- **Main Bridge Statement (Functional Refinement of One Loop Iteration)**:

Starting at `bb7` of `Captured.body_17` (`eliminate_narrow_raw`) with `left > 0`,
`failed = false`, the coupled memory/list invariant `Spec.CoupledInv`, and concrete state
representing `st : WordIET`, one iteration of the loop (`bb7 → bb7`) reaches a next loop-head
state `(mem', stop', failed', left', taken', x', y', aw', bw', wx', wy')` such that:
- `left' = left - min(aw, bw)` (strictly decreasing);
- whenever the flat tape does not overflow (`failed' = false`), the new concrete arena, tape,
  and registers represent `st.step` (covering all four branches `x = y`, `aw < bw`, `bw < aw`,
  `aw = bw`), and `st.step.totalWidth = m + left'`.

**STATEMENT ONLY — UNPROVED (`sorry`).** -/
theorem eliminate_narrow_iter_refines_wordIET_step
    (cm : CallerMemory) (mem : MemoryState)
    (a v : PtrVal) (limit stop left taken x y aw bw wx wy : ScalarVal)
    (nodes len m : Nat) (st : WordIET)
    (hCoupled : CoupledInv ⟨mem.allocations⟩ a v nodes len limit.bits.toNat stop.bits.toNat
      x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
      m left.bits.toNat)
    (hLeftPos : 0 < left.bits.toNat)
    (hRep : ArenaRepresentsWordIET mem.allocations a v nodes
      x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
      m left.bits.toNat st) :
    ∃ (mem' : MemoryState)
      (stop' left' taken' x' y' aw' bw' wx' wy' : ScalarVal) (failed' : Bool),
      let w := if aw.bits.toNat < bw.bits.toNat then aw.bits.toNat else bw.bits.toNat
      left'.bits.toNat = left.bits.toNat - w ∧
      SafeTraceTo (entryProgForBody Captured.program 17) Spec.safetyPre
        (elimLoopHeadState cm mem a v limit stop left taken x y aw bw wx wy false)
        (elimLoopHeadState cm mem' a v limit stop' left' taken' x' y' aw' bw' wx' wy' failed') ∧
      (failed' = false →
        ArenaRepresentsWordIET mem'.allocations a v nodes
          x'.bits.toNat y'.bits.toNat aw'.bits.toNat bw'.bits.toNat wx'.bits.toNat wy'.bits.toNat
          m left'.bits.toNat st.step) := by
  sorry

end

end Bridge

end
