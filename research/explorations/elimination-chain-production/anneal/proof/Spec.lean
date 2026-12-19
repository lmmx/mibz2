module
prelude
public import Trusted.MirSemantics
public import WordIETMirror

@[expose] public section

namespace Spec

open Trusted.MirAst Trusted.MirSemantics

def narrowNodes : Nat := 65536
def flatSpace : Nat := 524288
def inlineLimit : Nat := 16
def flatEsc : Nat := 8191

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

/-! ## Arena & Tape Byte Decoders and Coupled Loop Invariant -/

noncomputable def readU16At (allocs : List Allocation) (ptr : PtrVal) (relOff : Nat) : Nat :=
  match ptr.allocId with
  | none => 0
  | some aid =>
    match findAllocation aid allocs with
    | none => 0
    | some a =>
      match (a.bytes.drop (ptr.offsetBytes.toNat + relOff)).take 2 with
      | [.init b0 _, .init b1 _] => decodeUInt .little [b0, b1]
      | _ => 0

noncomputable def readU32At (allocs : List Allocation) (ptr : PtrVal) (relOff : Nat) : Nat :=
  match ptr.allocId with
  | none => 0
  | some aid =>
    match findAllocation aid allocs with
    | none => 0
    | some a =>
      match (a.bytes.drop (ptr.offsetBytes.toNat + relOff)).take 4 with
      | [.init b0 _, .init b1 _, .init b2 _, .init b3 _] =>
        decodeUInt .little [b0, b1, b2, b3]
      | _ => 0

noncomputable def arenaReadLink (allocs : List Allocation) (ptr : PtrVal) (id side high : Nat) : Nat :=
  readU16At allocs ptr (16 * id + 4 * side + 2 * high)

noncomputable def arenaReadWidth (allocs : List Allocation) (ptr : PtrVal) (id : Nat) : Nat :=
  readU32At allocs ptr (16 * id + 8)

noncomputable def arenaReadWord (allocs : List Allocation) (ptr : PtrVal) (id : Nat) : Nat :=
  readU32At allocs ptr (16 * id + 12)

/-- Full tape-word validity: either empty (`w = 0`), or its offset `p = w % 2^19 <= limit`
and its byte span lies inside `v[..stop]` (with a 4-byte little-endian length prefix at
`v[p - 4..p]` when `w / 2^19 >= FLAT_ESC`). -/
def WordInTape (allocs : List Allocation) (v : PtrVal) (limit stop w : Nat) : Prop :=
  w = 0 ∨
  (let p := Nat.mod w flatSpace
   let h := Nat.div w flatSpace
   p ≤ limit ∧
   (h < flatEsc → p + h ≤ stop) ∧
   (flatEsc ≤ h → 4 ≤ p ∧ p + readU32At allocs v (p - 4) ≤ stop))

def ArenaWordsValid (allocs : List Allocation) (a v : PtrVal) (nodes limit stop : Nat) : Prop :=
  ∀ id, id < nodes → WordInTape allocs v limit stop (arenaReadWord allocs a id)

noncomputable def logWidth (allocs : List Allocation) (ptr : PtrVal) (x y aw bw u : Nat) : Nat :=
  if u = 0 then 0
  else if u = x then aw
  else if u = y then bw
  else arenaReadWidth allocs ptr u

noncomputable def sumWidth (allocs : List Allocation) (ptr : PtrVal) (x y aw bw : Nat) : List Nat → Nat
  | [] => 0
  | u :: us => logWidth allocs ptr x y aw bw u + sumWidth allocs ptr x y aw bw us

def listNoDup (L : List Nat) : Prop :=
  ∀ i j u,
    Trusted.MirSemantics.getElem? L i = some u →
    Trusted.MirSemantics.getElem? L j = some u →
    i = j

noncomputable def listTail (L : List Nat) : Nat :=
  match L with
  | [] => 0
  | _ =>
    match Trusted.MirSemantics.getElem? L (L.length - 1) with
    | some u => u
    | none => 0

def DoublyLinkedSide (allocs : List Allocation) (ptr : PtrVal) (side : Nat) (L : List Nat) : Prop :=
  ∀ i u,
    Trusted.MirSemantics.getElem? L i = some u →
    arenaReadLink allocs ptr u side 0 =
      (match i with
       | 0 => 0
       | k + 1 =>
         match Trusted.MirSemantics.getElem? L k with
         | some v => v
         | none => 0) ∧
    arenaReadLink allocs ptr u side 1 =
      (match Trusted.MirSemantics.getElem? L (i + 1) with
       | some v => v
       | none => 0)

/-- Inductive doubly-linked list & width invariant at every loop head of `eliminate_narrow_raw`:
both side-0 and side-1 lists are duplicate-free permutations of the same set of active nodes
in `1..nodes`, every active node has strictly positive logical width, and each list splits
into `P ++ Q` with `sum P = m` and `sum Q = left` (so both total `m + left`, ensuring
`0 < w <= left` whenever `left > 0` and proving `step_out_of_range()` unreachable). -/
def ElimListsInv (allocs : List Allocation) (ptr : PtrVal) (nodes x y aw bw m left : Nat) : Prop :=
  ∃ P0 Q0 P1 Q1 : List Nat,
    listNoDup (P0 ++ Q0) ∧
    listNoDup (P1 ++ Q1) ∧
    (∀ u, u ∈ P0 ++ Q0 ↔ u ∈ P1 ++ Q1) ∧
    (∀ u, u ∈ P0 ++ Q0 → 1 ≤ u ∧ u < nodes) ∧
    (∀ u, u ∈ P0 ++ Q0 → 0 < logWidth allocs ptr x y aw bw u) ∧
    listTail (P0 ++ Q0) = x ∧
    listTail (P1 ++ Q1) = y ∧
    DoublyLinkedSide allocs ptr 0 (P0 ++ Q0) ∧
    DoublyLinkedSide allocs ptr 1 (P1 ++ Q1) ∧
    sumWidth allocs ptr x y aw bw P0 = m ∧
    sumWidth allocs ptr x y aw bw Q0 = left ∧
    sumWidth allocs ptr x y aw bw P1 = m ∧
    sumWidth allocs ptr x y aw bw Q1 = left ∧
    (x = y → aw = bw)

def elimEntryListsInv (allocs : List Allocation) (ptr : PtrVal) (nodes m left : Nat) : Prop :=
  let x := arenaReadLink allocs ptr 0 0 0
  let y := arenaReadLink allocs ptr 0 1 0
  let aw := arenaReadWidth allocs ptr x
  let bw := arenaReadWidth allocs ptr y
  ElimListsInv allocs ptr nodes x y aw bw m left

/-- Coupled loop invariant for `eliminate_narrow_raw` (Plan A): disjoint arena and tape
allocations, one shared `limit < FLAT_SPACE`, both `NarrowArenaInv` and `TapeInv`, valid
tape words across the arena and registers, and `ElimListsInv`. -/
def CoupledInv (cm : CallerMemory) (a v : PtrVal)
    (nodes len limit stop x y aw bw wx wy m left : Nat) : Prop :=
  a.allocId ≠ v.allocId ∧
  limit < flatSpace ∧
  NarrowArenaInv cm a nodes limit ∧
  TapeInv cm v len limit stop ∧
  ArenaWordsValid cm.allocations a v nodes limit stop ∧
  WordInTape cm.allocations v limit stop wx ∧
  WordInTape cm.allocations v limit stop wy ∧
  x < nodes ∧ y < nodes ∧
  ElimListsInv cm.allocations a nodes x y aw bw m left

/-- Tape writes only touch bytes at offsets `>= stop` inside `v`'s allocation and leave every
other allocation untouched. -/
def TapeOnlyAfterStop (allocs allocs' : List Allocation) (v : PtrVal) (stop : Nat) : Prop :=
  (∀ aid, some aid ≠ v.allocId →
    findAllocation aid allocs' = findAllocation aid allocs) ∧
  (∀ aid a a', v.allocId = some aid →
    findAllocation aid allocs = some a →
    findAllocation aid allocs' = some a' →
    ∀ j, j < stop →
      Trusted.MirSemantics.getElem? a'.bytes (v.offsetBytes.toNat + j) =
      Trusted.MirSemantics.getElem? a.bytes (v.offsetBytes.toNat + j))

/-! ## Tape-Word Decoders and `WordIET` Abstraction Relation -/

/-- Extract initialized byte values from a slice of `AllocByte`s. -/
def extractInitBytes : List AllocByte → List UInt8
  | [] => []
  | .init b _ :: rest => b :: extractInitBytes rest
  | .uninit :: rest => 0 :: extractInitBytes rest

/-- Read `len` bytes from the flat tape allocation `v` starting at relative offset `relOff`. -/
noncomputable def readTapeSlice (allocs : List Allocation) (v : PtrVal) (relOff len : Nat) : List UInt8 :=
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
noncomputable def decodeTapeWord (allocs : List Allocation) (v : PtrVal) (rawWord : Nat) : List UInt8 :=
  if rawWord = 0 then
    []
  else
    let p := Nat.mod rawWord flatSpace
    let hdr := Nat.div rawWord flatSpace
    let n := if hdr < flatEsc then hdr else readU32At allocs v (p - 4)
    readTapeSlice allocs v p n

/-- Logical packed word of node `u`, accounting for register-resident tails `wx` (at `x`)
and `wy` (at `y`). -/
noncomputable def logWord (allocs : List Allocation) (a : PtrVal) (x y wx wy u : Nat) : Nat :=
  if u = 0 then 0
  else if u = x then wx
  else if u = y then wy
  else arenaReadWord allocs a u

/-- Abstraction relation: the concrete arena `a`, flat tape `v`, and loop-head registers
`(x, y, aw, bw, wx, wy)` represent the abstract `WordIETMirror.WordIET` state `st` with
retained prefix width `m` and remaining elimination budget `left` (`st.totalWidth = m + left`). -/
def ArenaRepresentsWordIET
    (allocs : List Allocation) (a v : PtrVal)
    (nodes x y aw bw wx wy m left : Nat) (st : WordIETMirror.WordIET) : Prop :=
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

/-- Flushed abstraction relation (used at entry and after `flush_exit`): the arena memory alone
(with `x = prev(0, 0)`, `y = prev(0, 1)`, and widths/words read directly from arena memory)
represents `st : WordIETMirror.WordIET`. -/
def ArenaFlushedRepresentsWordIET
    (allocs : List Allocation) (a v : PtrVal)
    (nodes m left : Nat) (st : WordIETMirror.WordIET) : Prop :=
  let x := arenaReadLink allocs a 0 0 0
  let y := arenaReadLink allocs a 0 1 0
  let aw := arenaReadWidth allocs a x
  let bw := arenaReadWidth allocs a y
  let wx := arenaReadWord allocs a x
  let wy := arenaReadWord allocs a y
  ArenaRepresentsWordIET allocs a v nodes x y aw bw wx wy m left st

/-! ## Identities -/

def halfId       : String := "rust-path-v1::NarrowArena::half"
def prevId       : String := "rust-path-v1::NarrowArena::prev"
def nextId       : String := "rust-path-v1::NarrowArena::next"
def setPrevId    : String := "rust-path-v1::NarrowArena::set_prev"
def setNextId    : String := "rust-path-v1::NarrowArena::set_next"
def widthId      : String := "rust-path-v1::NarrowArena::width"
def setWidthId   : String := "rust-path-v1::NarrowArena::set_width"
def wordId       : String := "rust-path-v1::NarrowArena::word"
def setWordId    : String := "rust-path-v1::NarrowArena::set_word"
def inlineJoinId : String := "rust-path-v1::inline_join"
def flushExitId  : String := "rust-path-v1::flush_exit"
def putColdId    : String := "rust-path-v1::put_cold_raw"
def joinWordId   : String := "rust-path-v1::join_word"
def stepSameId   : String := "rust-path-v1::step_same_node"
def stepLtId     : String := "rust-path-v1::step_aw_lt_bw"
def stepGtId     : String := "rust-path-v1::step_aw_gt_bw"
def stepEqId     : String := "rust-path-v1::step_aw_eq_bw"
def elimLoopId   : String := "rust-path-v1::eliminate_narrow_raw"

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

def tapeJoinSafety (q : Query) : Prop :=
  match q.args with
  | [.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy] =>
    ∃ len,
      limit.bits.toNat < flatSpace ∧
      TapeInv q.callerMem v len limit.bits.toNat stop.bits.toNat ∧
      WordInTape q.callerMem.allocations v limit.bits.toNat stop.bits.toNat wx.bits.toNat ∧
      WordInTape q.callerMem.allocations v limit.bits.toNat stop.bits.toNat wy.bits.toNat
  | _ => False

def stepSameSafety (q : Query) : Prop :=
  match q.args with
  | [.tuple [.ptr ptr], .scalar x] =>
    ∃ nodes limit,
      NarrowArenaInv q.callerMem ptr nodes limit ∧
      x.bits.toNat < nodes
  | _ => False

def stepLtGtSafety (q : Query) : Prop :=
  match q.args with
  | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar _, .scalar _, .scalar word] =>
    ∃ nodes limit,
      NarrowArenaInv q.callerMem ptr nodes limit ∧
      x.bits.toNat < nodes ∧ y.bits.toNat < nodes ∧
      Nat.mod word.bits.toNat flatSpace ≤ limit
  | _ => False

def stepEqSafety (q : Query) : Prop :=
  match q.args with
  | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar _, .scalar word] =>
    ∃ nodes limit,
      NarrowArenaInv q.callerMem ptr nodes limit ∧
      x.bits.toNat < nodes ∧ y.bits.toNat < nodes ∧
      Nat.mod word.bits.toNat flatSpace ≤ limit
  | _ => False

def elimLoopSafety (q : Query) : Prop :=
  match q.args with
  | [.tuple [.ptr a], .ptr v, .scalar limit, .scalar stop, .bool _, .scalar left, .scalar _] =>
    ∃ nodes len m,
      a.allocId ≠ v.allocId ∧
      limit.bits.toNat < flatSpace ∧
      NarrowArenaInv q.callerMem a nodes limit.bits.toNat ∧
      TapeInv q.callerMem v len limit.bits.toNat stop.bits.toNat ∧
      ArenaWordsValid q.callerMem.allocations a v nodes limit.bits.toNat stop.bits.toNat ∧
      elimEntryListsInv q.callerMem.allocations a nodes m left.bits.toNat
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
  else if identity = putColdId then tapeJoinSafety q
  else if identity = joinWordId then tapeJoinSafety q
  else if identity = stepSameId then stepSameSafety q
  else if identity = stepLtId then stepLtGtSafety q
  else if identity = stepGtId then stepLtGtSafety q
  else if identity = stepEqId then stepEqSafety q
  else if identity = elimLoopId then elimLoopSafety q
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

def tapeJoinPost (p : Program) (defId : DefId) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies defId with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q →
      match q.args with
      | [.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy] =>
        ∀ len,
          limit.bits.toNat < flatSpace →
          TapeInv q.callerMem v len limit.bits.toNat stop.bits.toNat →
          WordInTape q.callerMem.allocations v limit.bits.toNat stop.bits.toNat wx.bits.toNat →
          WordInTape q.callerMem.allocations v limit.bits.toNat stop.bits.toNat wy.bits.toNat →
          ∃ (wordSv stopSv : ScalarVal) (failed : Bool) (cm' : CallerMemory),
            stop.bits.toNat ≤ stopSv.bits.toNat ∧
            TapeInv cm' v len limit.bits.toNat stopSv.bits.toNat ∧
            WordInTape cm'.allocations v limit.bits.toNat stopSv.bits.toNat wordSv.bits.toNat ∧
            TapeOnlyAfterStop q.callerMem.allocations cm'.allocations v stop.bits.toNat ∧
            BehaviorV2 (entryProgForBody p defId) q
              (.returned ⟨.tuple [.scalar wordSv, .scalar stopSv, .bool failed], cm'⟩)
      | _ => False

def stepSamePost (p : Program) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies 13 with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q →
      match q.args with
      | [.tuple [.ptr ptr], .scalar x] =>
        ∀ nodes limit,
          NarrowArenaInv q.callerMem ptr nodes limit →
          x.bits.toNat < nodes →
          ∃ (px py aw bw wx wy : ScalarVal) (cm' : CallerMemory),
            px.bits.toNat < nodes ∧ py.bits.toNat < nodes ∧
            Nat.mod wx.bits.toNat flatSpace ≤ limit ∧
            Nat.mod wy.bits.toNat flatSpace ≤ limit ∧
            NarrowArenaInv cm' ptr nodes limit ∧
            BehaviorV2 (entryProgForBody p 13) q
              (.returned ⟨.tuple [.scalar px, .scalar py, .scalar aw, .scalar bw,
                .scalar wx, .scalar wy], cm'⟩)
      | _ => False

def stepLtGtPost (p : Program) (defId : DefId) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies defId with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q →
      match q.args with
      | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar _, .scalar _, .scalar word] =>
        ∀ nodes limit,
          NarrowArenaInv q.callerMem ptr nodes limit →
          x.bits.toNat < nodes → y.bits.toNat < nodes →
          Nat.mod word.bits.toNat flatSpace ≤ limit →
          ∃ (nId naw nbw nw : ScalarVal) (cm' : CallerMemory),
            nId.bits.toNat < nodes ∧
            Nat.mod nw.bits.toNat flatSpace ≤ limit ∧
            NarrowArenaInv cm' ptr nodes limit ∧
            BehaviorV2 (entryProgForBody p defId) q
              (.returned ⟨.tuple [.scalar nId, .scalar naw, .scalar nbw, .scalar nw], cm'⟩)
      | _ => False

def stepEqPost (p : Program) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies 16 with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q →
      match q.args with
      | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar _, .scalar word] =>
        ∀ nodes limit,
          NarrowArenaInv q.callerMem ptr nodes limit →
          x.bits.toNat < nodes → y.bits.toNat < nodes →
          Nat.mod word.bits.toNat flatSpace ≤ limit →
          ∃ (nx ny naw nbw nwx nwy : ScalarVal) (cm' : CallerMemory),
            nx.bits.toNat < nodes ∧ ny.bits.toNat < nodes ∧
            Nat.mod nwx.bits.toNat flatSpace ≤ limit ∧
            Nat.mod nwy.bits.toNat flatSpace ≤ limit ∧
            NarrowArenaInv cm' ptr nodes limit ∧
            BehaviorV2 (entryProgForBody p 16) q
              (.returned ⟨.tuple [.scalar nx, .scalar ny, .scalar naw, .scalar nbw,
                .scalar nwx, .scalar nwy], cm'⟩)
      | _ => False

/-- End-to-end postcondition for `eliminate_narrow_raw`: terminates with zero panics
(in particular `left' = 0 ∨ failed' = true`, proving `step_out_of_range()` unreachable)
and preserves `NarrowArenaInv`, `TapeInv`, and `ArenaWordsValid` with one shared `limit`. -/
def elimLoopPost (p : Program) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies 17 with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q →
      match q.args with
      | [.tuple [.ptr a], .ptr v, .scalar limit, .scalar stop, .bool _, .scalar left, .scalar _] =>
        ∀ nodes len m,
          a.allocId ≠ v.allocId →
          limit.bits.toNat < flatSpace →
          NarrowArenaInv q.callerMem a nodes limit.bits.toNat →
          TapeInv q.callerMem v len limit.bits.toNat stop.bits.toNat →
          ArenaWordsValid q.callerMem.allocations a v nodes limit.bits.toNat stop.bits.toNat →
          elimEntryListsInv q.callerMem.allocations a nodes m left.bits.toNat →
          ∃ (stop' left' taken' : ScalarVal) (failed' : Bool) (cm' : CallerMemory),
            stop.bits.toNat ≤ stop'.bits.toNat ∧
            (left'.bits.toNat = 0 ∨ failed' = true) ∧
            NarrowArenaInv cm' a nodes limit.bits.toNat ∧
            TapeInv cm' v len limit.bits.toNat stop'.bits.toNat ∧
            ArenaWordsValid cm'.allocations a v nodes limit.bits.toNat stop'.bits.toNat ∧
            BehaviorV2 (entryProgForBody p 17) q
              (.returned ⟨.tuple [.scalar stop', .bool failed', .scalar left', .scalar taken'], cm'⟩)
      | _ => False

/-- End-to-end functional refinement postcondition for `eliminate_narrow_raw`:
starting from valid entry memory representing `st : WordIETMirror.WordIET` with total width
`m + left`, whenever `eliminate_narrow_raw` terminates without tape overflow (`failed' = false`),
`left' = 0` and the flushed arena in memory represents `st.elimToWidth m`. -/
def elimLoopBridgePost (p : Program) : Prop :=
  match Trusted.MirSemantics.getElem? p.bodies 17 with
  | none => False
  | some body =>
    ∀ q, ValidEntryArgsV2 body q →
      match q.args with
      | [.tuple [.ptr a], .ptr v, .scalar limit, .scalar stop, .bool _, .scalar left, .scalar _] =>
        ∀ nodes len m (st : WordIETMirror.WordIET),
          a.allocId ≠ v.allocId →
          limit.bits.toNat < flatSpace →
          NarrowArenaInv q.callerMem a nodes limit.bits.toNat →
          TapeInv q.callerMem v len limit.bits.toNat stop.bits.toNat →
          ArenaWordsValid q.callerMem.allocations a v nodes limit.bits.toNat stop.bits.toNat →
          elimEntryListsInv q.callerMem.allocations a nodes m left.bits.toNat →
          ArenaFlushedRepresentsWordIET q.callerMem.allocations a v nodes m left.bits.toNat st →
          ∃ (stop' left' taken' : ScalarVal) (failed' : Bool) (cm' : CallerMemory),
            stop.bits.toNat ≤ stop'.bits.toNat ∧
            (left'.bits.toNat = 0 ∨ failed' = true) ∧
            NarrowArenaInv cm' a nodes limit.bits.toNat ∧
            TapeInv cm' v len limit.bits.toNat stop'.bits.toNat ∧
            ArenaWordsValid cm'.allocations a v nodes limit.bits.toNat stop'.bits.toNat ∧
            (failed' = false →
              left'.bits.toNat = 0 ∧
              ArenaFlushedRepresentsWordIET cm'.allocations a v nodes m 0 (st.elimToWidth m)) ∧
            BehaviorV2 (entryProgForBody p 17) q
              (.returned ⟨.tuple [.scalar stop', .bool failed', .scalar left', .scalar taken'], cm'⟩)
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
  flushExitPost p ∧
  tapeJoinPost p 11 ∧
  tapeJoinPost p 12 ∧
  stepSamePost p ∧
  stepLtGtPost p 14 ∧
  stepLtGtPost p 15 ∧
  stepEqPost p ∧
  elimLoopPost p ∧
  elimLoopBridgePost p

def specs : SpecsV2 := ⟨safetyPre, property⟩

end Spec

end
