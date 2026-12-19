module
prelude
public import Trusted.MirSemantics

@[expose] public section

namespace Spec

open Trusted.MirAst Trusted.MirSemantics

def narrowNodes : Nat := 65536
def flatSpace : Nat := 524288
def inlineLimit : Nat := 16

/-! ## Type Invariants (PR #3724 Invariant I) -/

/-- Type invariant for `NarrowArena(ptr)`: Invariant I on the arena backing `nodes` nodes
(`1 <= nodes <= 65536`), with 4 `u32` words (16 bytes) per node, 4-byte alignment,
all bytes initialized, every 16-bit link half `< nodes`, and every word's low 19 bits
`<= limit`. -/
def NarrowArenaInv (cm : CallerMemory) (ptr : PtrVal) (nodes limit : Nat) : Prop :=
  1 ≤ nodes ∧ nodes ≤ narrowNodes ∧ limit ≤ flatSpace ∧
  match ptr.allocId with
  | none => False
  | some aid =>
    ∃ a : Allocation,
      findAllocation aid cm.allocations = some a ∧
      a.live = true ∧
      a.mutability = .mut ∧
      isInBounds a ptr.offsetBytes.toNat (16 * nodes) = true ∧
      isAligned a ptr.offsetBytes.toNat 2 = true ∧
      isSliceAllInit ((a.bytes.drop ptr.offsetBytes.toNat).take (16 * nodes)) = true ∧
      (∀ id side high b0 b1 p0 p1,
        id < nodes → side < 2 → high < 2 →
        (a.bytes.drop (ptr.offsetBytes.toNat + 16 * id + 4 * side + 2 * high)).take 2 =
          [.init b0 p0, .init b1 p1] →
        decodeUInt .little [b0, b1] < nodes) ∧
      (∀ id b0 b1 b2 b3 p0 p1 p2 p3,
        id < nodes →
        (a.bytes.drop (ptr.offsetBytes.toNat + 16 * id + 12)).take 4 =
          [.init b0 p0, .init b1 p1, .init b2 p2, .init b3 p3] →
        Nat.mod (decodeUInt .little [b0, b1, b2, b3]) flatSpace ≤ limit)

/-- Type invariant for the flat tape pointer `v`: Invariant I on the tape (`limit <= 2^19`,
`stop <= limit`, `limit + 32 <= len`), backed by a live, mutable, initialized,
provenance-free byte allocation. -/
def TapeInv (cm : CallerMemory) (ptr : PtrVal) (len limit stop : Nat) : Prop :=
  limit ≤ flatSpace ∧ stop ≤ limit ∧ limit + 32 ≤ len ∧
  match ptr.allocId with
  | none => False
  | some aid =>
    ∃ a : Allocation,
      findAllocation aid cm.allocations = some a ∧
      a.live = true ∧
      a.mutability = .mut ∧
      isInBounds a ptr.offsetBytes.toNat len = true ∧
      isSliceAllInit ((a.bytes.drop ptr.offsetBytes.toNat).take len) = true ∧
      anyByteHasProv ((a.bytes.drop ptr.offsetBytes.toNat).take len) = false

/-! ## Identities -/

def halfId      : String := "rust-path-v1::NarrowArena::half"
def prevId      : String := "rust-path-v1::NarrowArena::prev"
def nextId      : String := "rust-path-v1::NarrowArena::next"
def setPrevId   : String := "rust-path-v1::NarrowArena::set_prev"
def setNextId   : String := "rust-path-v1::NarrowArena::set_next"
def widthId     : String := "rust-path-v1::NarrowArena::width"
def setWidthId  : String := "rust-path-v1::NarrowArena::set_width"
def wordId      : String := "rust-path-v1::NarrowArena::word"
def setWordId   : String := "rust-path-v1::NarrowArena::set_word"
def inlineJoinId : String := "rust-path-v1::inline_join"
def flushExitId : String := "rust-path-v1::flush_exit"

/-! ## Safety Preconditions (`SpecsV2.safety`) -/

def halfSafety (q : Query) : Prop :=
  match q.args with
  | [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high] =>
    ∃ nodes limit,
      NarrowArenaInv q.callerMem ptr nodes limit ∧
      id.bits.toNat < nodes ∧ side.bits.toNat < 2 ∧ high.bits.toNat < 2
  | _ => False

def linkReadSafety (q : Query) : Prop :=
  match q.args with
  | [.tuple [.ptr ptr], .scalar id, .scalar side] =>
    ∃ nodes limit,
      NarrowArenaInv q.callerMem ptr nodes limit ∧
      id.bits.toNat < nodes ∧ side.bits.toNat < 2
  | _ => False

def linkWriteSafety (q : Query) : Prop :=
  match q.args with
  | [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] =>
    ∃ nodes limit,
      NarrowArenaInv q.callerMem ptr nodes limit ∧
      id.bits.toNat < nodes ∧ side.bits.toNat < 2 ∧ to.bits.toNat < nodes
  | _ => False

def nodeReadSafety (q : Query) : Prop :=
  match q.args with
  | [.tuple [.ptr ptr], .scalar id] =>
    ∃ nodes limit,
      NarrowArenaInv q.callerMem ptr nodes limit ∧
      id.bits.toNat < nodes
  | _ => False

def setWidthSafety (q : Query) : Prop :=
  match q.args with
  | [.tuple [.ptr ptr], .scalar id, .scalar _] =>
    ∃ nodes limit,
      NarrowArenaInv q.callerMem ptr nodes limit ∧
      id.bits.toNat < nodes
  | _ => False

def setWordSafety (q : Query) : Prop :=
  match q.args with
  | [.tuple [.ptr ptr], .scalar id, .scalar w] =>
    ∃ nodes limit,
      NarrowArenaInv q.callerMem ptr nodes limit ∧
      id.bits.toNat < nodes ∧
      Nat.mod w.bits.toNat flatSpace ≤ limit
  | _ => False

def inlineJoinSafety (q : Query) : Prop :=
  match q.args with
  | [.ptr v, .scalar stop, .scalar wx, .scalar wy] =>
    ∃ len limit,
      TapeInv q.callerMem v len limit stop.bits.toNat ∧
      Nat.div wx.bits.toNat flatSpace ≤ inlineLimit ∧
      Nat.div wy.bits.toNat flatSpace ≤ inlineLimit ∧
      stop.bits.toNat + Nat.div wx.bits.toNat flatSpace +
        Nat.div wy.bits.toNat flatSpace ≤ limit ∧
      Nat.mod wx.bits.toNat flatSpace ≤ limit ∧
      Nat.mod wy.bits.toNat flatSpace ≤ limit
  | _ => False

def flushExitSafety (q : Query) : Prop :=
  match q.args with
  | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar _, .scalar _] =>
    ∃ nodes limit,
      NarrowArenaInv q.callerMem ptr nodes limit ∧
      x.bits.toNat < nodes ∧ y.bits.toNat < nodes
  | _ => False

def safetyPre (identity : String) (q : Query) : Prop :=
  if identity = halfId then halfSafety q
  else if identity = prevId then linkReadSafety q
  else if identity = nextId then linkReadSafety q
  else if identity = setPrevId then linkWriteSafety q
  else if identity = setNextId then linkWriteSafety q
  else if identity = widthId then nodeReadSafety q
  else if identity = setWidthId then setWidthSafety q
  else if identity = wordId then nodeReadSafety q
  else if identity = setWordId then setWordSafety q
  else if identity = inlineJoinId then inlineJoinSafety q
  else if identity = flushExitId then flushExitSafety q
  else False

/-! ## Behavioral & Invariant-Preservation Postconditions (`SpecsV2.property`) -/

def halfPost (p : Program) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies 0 with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q → halfSafety q →
      match q.args with
      | [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high] =>
        let expected : PtrVal :=
          { ptr with
            offsetBytes := UInt64.ofNat
              (ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat +
                2 * high.bits.toNat) }
        BehaviorV2 (entryProgForBody p 0) q (.returned ⟨.ptr expected, q.callerMem⟩)
      | _ => False

def linkReadPost (p : Program) (defId : DefId) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies defId with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q →
      match q.args with
      | [.tuple [.ptr ptr], .scalar id, .scalar side] =>
        ∀ nodes limit,
          NarrowArenaInv q.callerMem ptr nodes limit →
          id.bits.toNat < nodes → side.bits.toNat < 2 →
          ∃ sv : ScalarVal,
            sv.bits.toNat < nodes ∧
            BehaviorV2 (entryProgForBody p defId) q (.returned ⟨.scalar sv, q.callerMem⟩)
      | _ => False

def linkWritePost (p : Program) (defId : DefId) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies defId with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q →
      match q.args with
      | [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] =>
        ∀ nodes limit,
          NarrowArenaInv q.callerMem ptr nodes limit →
          id.bits.toNat < nodes → side.bits.toNat < 2 → to.bits.toNat < nodes →
          ∃ cm' : CallerMemory,
            NarrowArenaInv cm' ptr nodes limit ∧
            BehaviorV2 (entryProgForBody p defId) q (.returned ⟨.unit, cm'⟩)
      | _ => False

def widthPost (p : Program) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies 5 with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q → nodeReadSafety q →
      ∃ sv : ScalarVal,
        BehaviorV2 (entryProgForBody p 5) q (.returned ⟨.scalar sv, q.callerMem⟩)

def setWidthPost (p : Program) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies 6 with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q →
      match q.args with
      | [.tuple [.ptr ptr], .scalar id, .scalar _] =>
        ∀ nodes limit,
          NarrowArenaInv q.callerMem ptr nodes limit →
          id.bits.toNat < nodes →
          ∃ cm' : CallerMemory,
            NarrowArenaInv cm' ptr nodes limit ∧
            BehaviorV2 (entryProgForBody p 6) q (.returned ⟨.unit, cm'⟩)
      | _ => False

def wordPost (p : Program) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies 7 with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q →
      match q.args with
      | [.tuple [.ptr ptr], .scalar id] =>
        ∀ nodes limit,
          NarrowArenaInv q.callerMem ptr nodes limit →
          id.bits.toNat < nodes →
          ∃ sv : ScalarVal,
            Nat.mod sv.bits.toNat flatSpace ≤ limit ∧
            BehaviorV2 (entryProgForBody p 7) q (.returned ⟨.scalar sv, q.callerMem⟩)
      | _ => False

def setWordPost (p : Program) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies 8 with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q →
      match q.args with
      | [.tuple [.ptr ptr], .scalar id, .scalar w] =>
        ∀ nodes limit,
          NarrowArenaInv q.callerMem ptr nodes limit →
          id.bits.toNat < nodes →
          Nat.mod w.bits.toNat flatSpace ≤ limit →
          ∃ cm' : CallerMemory,
            NarrowArenaInv cm' ptr nodes limit ∧
            BehaviorV2 (entryProgForBody p 8) q (.returned ⟨.unit, cm'⟩)
      | _ => False

def inlineJoinPost (p : Program) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies 9 with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q →
      match q.args with
      | [.ptr v, .scalar stop, .scalar wx, .scalar wy] =>
        ∀ len limit,
          TapeInv q.callerMem v len limit stop.bits.toNat →
          Nat.div wx.bits.toNat flatSpace ≤ inlineLimit →
          Nat.div wy.bits.toNat flatSpace ≤ inlineLimit →
          stop.bits.toNat + Nat.div wx.bits.toNat flatSpace +
            Nat.div wy.bits.toNat flatSpace ≤ limit →
          Nat.mod wx.bits.toNat flatSpace ≤ limit →
          Nat.mod wy.bits.toNat flatSpace ≤ limit →
          ∃ (wordSv endSv : ScalarVal) (cm' : CallerMemory),
            endSv.bits.toNat =
              stop.bits.toNat + Nat.div wx.bits.toNat flatSpace +
                Nat.div wy.bits.toNat flatSpace ∧
            Nat.mod wordSv.bits.toNat flatSpace ≤ limit ∧
            (stop.bits.toNat < flatSpace →
              Nat.mod wordSv.bits.toNat flatSpace = stop.bits.toNat) ∧
            TapeInv cm' v len limit endSv.bits.toNat ∧
            BehaviorV2 (entryProgForBody p 9) q
              (.returned ⟨.tuple [.scalar wordSv, .scalar endSv], cm'⟩)
      | _ => False

def flushExitPost (p : Program) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies 10 with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q →
      match q.args with
      | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar _, .scalar _] =>
        ∀ nodes limit,
          NarrowArenaInv q.callerMem ptr nodes limit →
          x.bits.toNat < nodes → y.bits.toNat < nodes →
          ∃ cm' : CallerMemory,
            NarrowArenaInv cm' ptr nodes limit ∧
            BehaviorV2 (entryProgForBody p 10) q (.returned ⟨.unit, cm'⟩)
      | _ => False

def property (p : Program) : Prop :=
  halfPost p ∧
  linkReadPost p 1 ∧
  linkReadPost p 2 ∧
  linkWritePost p 3 ∧
  linkWritePost p 4 ∧
  widthPost p ∧
  setWidthPost p ∧
  wordPost p ∧
  setWordPost p ∧
  inlineJoinPost p ∧
  flushExitPost p

def specs : SpecsV2 := ⟨safetyPre, property⟩

end Spec

end
