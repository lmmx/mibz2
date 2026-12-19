module

prelude
public import Init.Data.BitVec.Lemmas
public import Init.Data.Nat.Lemmas
public import Init.Omega
public import Spec
public import ElimCore
public import ElimLoop
public import ElimHelpers
public import Anneal.MirWp.V2StepShield
public import Anneal.MirWp.V2ReturnMem
public import Anneal.CallSummaryV2

/-!
  Anneal Profile v2 end-to-end safety and coupled-invariant proof for `elim_narrow_anneal`
  (all 18 captured bodies: `body_0..body_10` in `ElimHelpers`, `body_11..body_17` here).

  - Plan C (`body_11`, `put_cold_raw`): raw-pointer cold-tape append with unaligned u32
    length prefix read/write and `core::ptr::copy` byte copies.
  - Plan B (`body_12`, `join_word`): fast-path `m <= INLINE && n <= INLINE && end <= limit`
    discharging `inline_join`'s `CallSiteSafetyV2` and `WordInTape`, plus cold fallback.
  - Loop steps (`body_13..body_16`): `step_same_node`, `step_aw_lt_bw`, `step_aw_gt_bw`,
    `step_aw_eq_bw` exposing exact arena link/width/word update chains.
  - Plan A (`body_17`, `eliminate_narrow_raw`): coupled loop invariant over disjoint arena
    and tape allocations with one shared `limit`, `ElimListsInv` proving `0 < w <= left` at
    every loop head so `step_out_of_range()` (`panicAbort`) is unreachable, and termination
    by strong induction on `left`.
-/

set_option maxHeartbeats 200000

open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp Anneal.CallSummaryV2 ElimCore ElimLoop ElimHelpers

public section

namespace ElimSteps

/-! ## Local Stepping Helpers & Value Shapes -/

theorem step_nop {entryId defId : DefId} {blk i : Nat}
    {body : Body} {bb : BasicBlock} {locals : List LocalSlot}
    {sys : Option SysrootNumOp} {rd : Option Place} {rt : Option BasicBlockId}
    {callers : List FrameState} {cm : CallerMemory} {m : MemoryState} {s₂ : State}
    (hBody : activeFrameBody (prog entryId) ⟨defId, blk, i, locals, sys, rd, rt⟩ = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks blk = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = some .nop)
    (hRest : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i + 1, locals, sys, rd, rt⟩ :: callers) cm m) s₂) :
    SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i, locals, sys, rd, rt⟩ :: callers) cm m) s₂ := by
  have hEv : evalStatementV2 body ⟨defId, blk, i, locals, sys, rd, rt⟩ m cm .nop = .step (stateV2 ⟨defId, blk, i + 1, locals, sys, rd, rt⟩ cm m) := rfl
  exact SafeTraceTo.same_depth (evalStepV2_stmt_callers hBody hBB hStmt hEv) (Nat.le_refl _) hRest

theorem evalRvalueV2_ptrToPtr_move {bodyLocals : List MirTy} {locals l1 : List LocalSlot}
    {m : MemoryState} {lid : LocalId} {srcTy castTy : MirTy} {p : PtrVal} {vtables : List VTableDesc}
    (hTy : Trusted.MirSemantics.getElem? bodyLocals lid = some srcTy)
    (hSlot : Trusted.MirSemantics.getElem? locals lid = some (.immediate (some (.ptr p))))
    (hSet : setElem? locals lid (liveUninitSlot srcTy) = some l1)
    (hSupp : isSupportedV2LocalTy srcTy = true)
    (hCast : evalPtrToPtrCastV2 srcTy (.ptr p) castTy = .ok (.ptr p))
    (hBeq : MirTy.beq castTy castTy = true) :
    evalRvalueV2 bodyLocals locals m castTy
      (.cast .ptrToPtr (.move ⟨lid, []⟩) castTy) vtables = .ok (.ptr p, l1, m) := by
  unfold evalRvalueV2
  dsimp only
  rw [hBeq]
  simp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte]
  have hOp : evalOperandToSlotV2 bodyLocals locals m (.move ⟨lid, []⟩) = .ok (srcTy, some (.ptr p), l1, m) := by
    unfold evalOperandToSlotV2 readPlaceV2; dsimp only
    rw [hTy, hSlot]
    simp only [hSupp, Bool.not_true, Bool.false_eq_true, ↓reduceIte, hSet]
  rw [hOp]; dsimp only; rw [hCast]

theorem evalRvalueV2_agg_struct {bodyLocals : List MirTy} {locals l1 : List LocalSlot}
    {m : MemoryState} {lay : StructLayout} {fieldTys : List MirTy}
    {ops : List Operand} {typedVals : List (MirTy × Val)} {vtables : List VTableDesc}
    (hBeq : MirTy.beq (.struct_ lay fieldTys) (.struct_ lay fieldTys) = true)
    (hArgs : evalArgOperandsV2 bodyLocals locals m ops = .ok (typedVals, l1, m))
    (hTM : typedArgsMatchV2 typedVals fieldTys = true)
    (hChk : checkValV2 (.tuple (argValues typedVals)) (.struct_ lay fieldTys) = true) :
    evalRvalueV2 bodyLocals locals m (.struct_ lay fieldTys)
      (.aggregateStruct (.struct_ lay fieldTys) ops) vtables =
      .ok (.tuple (argValues typedVals), l1, m) := by
  unfold evalRvalueV2
  dsimp only
  rw [hBeq]
  simp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte]
  rw [hArgs]; dsimp only
  have hChkL : checkValV2List (argValues typedVals) fieldTys = true := hChk
  change (if (!typedArgsMatchV2 typedVals fieldTys || !checkValV2List (argValues typedVals) fieldTys) = true then
    Except.error FaultKind.unsupported else Except.ok (Val.tuple (argValues typedVals), l1, m)) = _
  rw [hTM, hChkL]; rfl

theorem checkValV2_bool (b : Bool) : checkValV2 (.bool b) .bool = true := rfl

theorem checkValV2_ptr_shared_u8 {p : PtrVal} (hW : p.width = .isize) :
    checkValV2 (.ptr p) (.rawPtr .shared (.int .i8 false)) = true := by
  unfold checkValV2; rw [hW]; rfl

theorem checkValV2_ptr_shared_u32 {p : PtrVal} (hW : p.width = .isize) :
    checkValV2 (.ptr p) (.rawPtr .shared (.int .i32 false)) = true := by
  unfold checkValV2; rw [hW]; rfl

theorem checkValV2_ty2 {v1 v2 : Val} {b : Bool}
    (h1 : checkValV2 v1 (.int .i32 false) = true)
    (h2 : checkValV2 v2 (.int .isize false) = true) :
    checkValV2 (.tuple [v1, v2, .bool b]) Captured.ty_2 = true := by
  change (checkValV2 v1 (.int .i32 false) && (checkValV2 v2 (.int .isize false) &&
    (checkValV2 (.bool b) .bool && true))) = true
  rw [h1, h2]; rfl

theorem checkValV2_ty3 {v1 v2 v3 v4 v5 v6 : Val}
    (h1 : checkValV2 v1 (.int .i32 false) = true) (h2 : checkValV2 v2 (.int .i32 false) = true)
    (h3 : checkValV2 v3 (.int .i32 false) = true) (h4 : checkValV2 v4 (.int .i32 false) = true)
    (h5 : checkValV2 v5 (.int .i32 false) = true) (h6 : checkValV2 v6 (.int .i32 false) = true) :
    checkValV2 (.tuple [v1, v2, v3, v4, v5, v6]) Captured.ty_3 = true := by
  change (checkValV2 v1 _ && (checkValV2 v2 _ && (checkValV2 v3 _ &&
    (checkValV2 v4 _ && (checkValV2 v5 _ && (checkValV2 v6 _ && true)))))) = true
  rw [h1, h2, h3, h4, h5, h6]; rfl

theorem checkValV2_ty4 {v1 v2 v3 v4 : Val}
    (h1 : checkValV2 v1 (.int .i32 false) = true) (h2 : checkValV2 v2 (.int .i32 false) = true)
    (h3 : checkValV2 v3 (.int .i32 false) = true) (h4 : checkValV2 v4 (.int .i32 false) = true) :
    checkValV2 (.tuple [v1, v2, v3, v4]) Captured.ty_4 = true := by
  change (checkValV2 v1 _ && (checkValV2 v2 _ && (checkValV2 v3 _ && (checkValV2 v4 _ && true)))) = true
  rw [h1, h2, h3, h4]; rfl

theorem checkValV2_ty5 {v1 v2 v3 : Val}
    (h1 : checkValV2 v1 (.int .i32 false) = true) (h2 : checkValV2 v2 (.int .i32 false) = true)
    (h3 : checkValV2 v3 (.int .i32 false) = true) :
    checkValV2 (.tuple [v1, v2, v3]) Captured.ty_5 = true := by
  change (checkValV2 v1 _ && (checkValV2 v2 _ && (checkValV2 v3 _ && true))) = true
  rw [h1, h2, h3]; rfl

theorem checkValV2_ty6 {v1 v3 v4 : Val} {b : Bool}
    (h1 : checkValV2 v1 (.int .isize false) = true)
    (h3 : checkValV2 v3 (.int .i32 false) = true)
    (h4 : checkValV2 v4 (.int .isize false) = true) :
    checkValV2 (.tuple [v1, .bool b, v3, v4]) Captured.ty_6 = true := by
  change (checkValV2 v1 _ && (checkValV2 (.bool b) .bool && (checkValV2 v3 _ && (checkValV2 v4 _ && true)))) = true
  rw [h1, h3, h4]; rfl

theorem truncateBits_isize_4 : truncateBits .isize (BitVec.ofNat 128 4) = BitVec.ofNat 128 4 := rfl
theorem truncateBits_isize_16 : truncateBits .isize (BitVec.ofNat 128 16) = BitVec.ofNat 128 16 := rfl
theorem truncateBits_isize_8191 : truncateBits .isize (BitVec.ofNat 128 8191) = BitVec.ofNat 128 8191 := rfl
theorem truncateBits_u32_1 : truncateBits .i32 (BitVec.ofNat 128 1) = BitVec.ofNat 128 1 := rfl
theorem isize_const_wf_4 : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 4 } : ScalarVal).wf = true := rfl
theorem isize_const_wf_16 : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 16 } : ScalarVal).wf = true := rfl
theorem isize_const_wf_8191 : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 8191 } : ScalarVal).wf = true := rfl
theorem u32_const_wf_1 : ({ width := .i32, signed := false, bits := BitVec.ofNat 128 1 } : ScalarVal).wf = true := rfl

theorem checkValV2_isize_4 :
    checkValV2 (.scalar ⟨.isize, false, BitVec.ofNat 128 4⟩) (.int .isize false) = true := rfl
theorem checkValV2_isize_8191 :
    checkValV2 (.scalar ⟨.isize, false, BitVec.ofNat 128 8191⟩) (.int .isize false) = true := rfl
theorem checkValV2_u32_1 :
    checkValV2 (.scalar ⟨.i32, false, BitVec.ofNat 128 1⟩) (.int .i32 false) = true := rfl

theorem bodyCallAdmitted_11 : bodyCallAdmittedV2 Captured.body_11 = true := rfl
theorem bodyCallAdmitted_12 : bodyCallAdmittedV2 Captured.body_12 = true := rfl
theorem bodyCallAdmitted_13 : bodyCallAdmittedV2 Captured.body_13 = true := rfl
theorem bodyCallAdmitted_14 : bodyCallAdmittedV2 Captured.body_14 = true := rfl
theorem bodyCallAdmitted_15 : bodyCallAdmittedV2 Captured.body_15 = true := rfl
theorem bodyCallAdmitted_16 : bodyCallAdmittedV2 Captured.body_16 = true := rfl

theorem safetyPre_body_11 (q : Query) :
    Spec.safetyPre Captured.body_11.identity q = Spec.tapeJoinSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_11.identity = Spec.putColdId from rfl]
  simp only [show Spec.putColdId ≠ Spec.halfId by decide, show Spec.putColdId ≠ Spec.prevId by decide,
    show Spec.putColdId ≠ Spec.nextId by decide, show Spec.putColdId ≠ Spec.setPrevId by decide,
    show Spec.putColdId ≠ Spec.setNextId by decide, show Spec.putColdId ≠ Spec.widthId by decide,
    show Spec.putColdId ≠ Spec.setWidthId by decide, show Spec.putColdId ≠ Spec.wordId by decide,
    show Spec.putColdId ≠ Spec.setWordId by decide, show Spec.putColdId ≠ Spec.inlineJoinId by decide,
    show Spec.putColdId ≠ Spec.flushExitId by decide, ↓reduceIte]

theorem safetyPre_body_12 (q : Query) :
    Spec.safetyPre Captured.body_12.identity q = Spec.tapeJoinSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_12.identity = Spec.joinWordId from rfl]
  simp only [show Spec.joinWordId ≠ Spec.halfId by decide, show Spec.joinWordId ≠ Spec.prevId by decide,
    show Spec.joinWordId ≠ Spec.nextId by decide, show Spec.joinWordId ≠ Spec.setPrevId by decide,
    show Spec.joinWordId ≠ Spec.setNextId by decide, show Spec.joinWordId ≠ Spec.widthId by decide,
    show Spec.joinWordId ≠ Spec.setWidthId by decide, show Spec.joinWordId ≠ Spec.wordId by decide,
    show Spec.joinWordId ≠ Spec.setWordId by decide, show Spec.joinWordId ≠ Spec.inlineJoinId by decide,
    show Spec.joinWordId ≠ Spec.flushExitId by decide, show Spec.joinWordId ≠ Spec.putColdId by decide,
    ↓reduceIte]

theorem safetyPre_body_13 (q : Query) :
    Spec.safetyPre Captured.body_13.identity q = Spec.stepSameSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_13.identity = Spec.stepSameId from rfl]
  simp only [show Spec.stepSameId ≠ Spec.halfId by decide, show Spec.stepSameId ≠ Spec.prevId by decide,
    show Spec.stepSameId ≠ Spec.nextId by decide, show Spec.stepSameId ≠ Spec.setPrevId by decide,
    show Spec.stepSameId ≠ Spec.setNextId by decide, show Spec.stepSameId ≠ Spec.widthId by decide,
    show Spec.stepSameId ≠ Spec.setWidthId by decide, show Spec.stepSameId ≠ Spec.wordId by decide,
    show Spec.stepSameId ≠ Spec.setWordId by decide, show Spec.stepSameId ≠ Spec.inlineJoinId by decide,
    show Spec.stepSameId ≠ Spec.flushExitId by decide, show Spec.stepSameId ≠ Spec.putColdId by decide,
    show Spec.stepSameId ≠ Spec.joinWordId by decide, ↓reduceIte]

theorem safetyPre_body_14 (q : Query) :
    Spec.safetyPre Captured.body_14.identity q = Spec.stepLtGtSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_14.identity = Spec.stepLtId from rfl]
  simp only [show Spec.stepLtId ≠ Spec.halfId by decide, show Spec.stepLtId ≠ Spec.prevId by decide,
    show Spec.stepLtId ≠ Spec.nextId by decide, show Spec.stepLtId ≠ Spec.setPrevId by decide,
    show Spec.stepLtId ≠ Spec.setNextId by decide, show Spec.stepLtId ≠ Spec.widthId by decide,
    show Spec.stepLtId ≠ Spec.setWidthId by decide, show Spec.stepLtId ≠ Spec.wordId by decide,
    show Spec.stepLtId ≠ Spec.setWordId by decide, show Spec.stepLtId ≠ Spec.inlineJoinId by decide,
    show Spec.stepLtId ≠ Spec.flushExitId by decide, show Spec.stepLtId ≠ Spec.putColdId by decide,
    show Spec.stepLtId ≠ Spec.joinWordId by decide, show Spec.stepLtId ≠ Spec.stepSameId by decide,
    ↓reduceIte]

theorem safetyPre_body_15 (q : Query) :
    Spec.safetyPre Captured.body_15.identity q = Spec.stepLtGtSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_15.identity = Spec.stepGtId from rfl]
  simp only [show Spec.stepGtId ≠ Spec.halfId by decide, show Spec.stepGtId ≠ Spec.prevId by decide,
    show Spec.stepGtId ≠ Spec.nextId by decide, show Spec.stepGtId ≠ Spec.setPrevId by decide,
    show Spec.stepGtId ≠ Spec.setNextId by decide, show Spec.stepGtId ≠ Spec.widthId by decide,
    show Spec.stepGtId ≠ Spec.setWidthId by decide, show Spec.stepGtId ≠ Spec.wordId by decide,
    show Spec.stepGtId ≠ Spec.setWordId by decide, show Spec.stepGtId ≠ Spec.inlineJoinId by decide,
    show Spec.stepGtId ≠ Spec.flushExitId by decide, show Spec.stepGtId ≠ Spec.putColdId by decide,
    show Spec.stepGtId ≠ Spec.joinWordId by decide, show Spec.stepGtId ≠ Spec.stepSameId by decide,
    show Spec.stepGtId ≠ Spec.stepLtId by decide, ↓reduceIte]

theorem safetyPre_body_16 (q : Query) :
    Spec.safetyPre Captured.body_16.identity q = Spec.stepEqSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_16.identity = Spec.stepEqId from rfl]
  simp only [show Spec.stepEqId ≠ Spec.halfId by decide, show Spec.stepEqId ≠ Spec.prevId by decide,
    show Spec.stepEqId ≠ Spec.nextId by decide, show Spec.stepEqId ≠ Spec.setPrevId by decide,
    show Spec.stepEqId ≠ Spec.setNextId by decide, show Spec.stepEqId ≠ Spec.widthId by decide,
    show Spec.stepEqId ≠ Spec.setWidthId by decide, show Spec.stepEqId ≠ Spec.wordId by decide,
    show Spec.stepEqId ≠ Spec.setWordId by decide, show Spec.stepEqId ≠ Spec.inlineJoinId by decide,
    show Spec.stepEqId ≠ Spec.flushExitId by decide, show Spec.stepEqId ≠ Spec.putColdId by decide,
    show Spec.stepEqId ≠ Spec.joinWordId by decide, show Spec.stepEqId ≠ Spec.stepSameId by decide,
    show Spec.stepEqId ≠ Spec.stepLtId by decide, show Spec.stepEqId ≠ Spec.stepGtId by decide,
    ↓reduceIte]

theorem safetyPre_body_17 (q : Query) :
    Spec.safetyPre Captured.body_17.identity q = Spec.elimLoopSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_17.identity = Spec.elimLoopId from rfl]
  simp only [show Spec.elimLoopId ≠ Spec.halfId by decide, show Spec.elimLoopId ≠ Spec.prevId by decide,
    show Spec.elimLoopId ≠ Spec.nextId by decide, show Spec.elimLoopId ≠ Spec.setPrevId by decide,
    show Spec.elimLoopId ≠ Spec.setNextId by decide, show Spec.elimLoopId ≠ Spec.widthId by decide,
    show Spec.elimLoopId ≠ Spec.setWidthId by decide, show Spec.elimLoopId ≠ Spec.wordId by decide,
    show Spec.elimLoopId ≠ Spec.setWordId by decide, show Spec.elimLoopId ≠ Spec.inlineJoinId by decide,
    show Spec.elimLoopId ≠ Spec.flushExitId by decide, show Spec.elimLoopId ≠ Spec.putColdId by decide,
    show Spec.elimLoopId ≠ Spec.joinWordId by decide, show Spec.elimLoopId ≠ Spec.stepSameId by decide,
    show Spec.elimLoopId ≠ Spec.stepLtId by decide, show Spec.elimLoopId ≠ Spec.stepGtId by decide,
    show Spec.elimLoopId ≠ Spec.stepEqId by decide, ↓reduceIte]

local macro "s_live" : tactic =>
  `(tactic| (apply step_live; rfl; rfl; rfl; rfl; rfl; rfl; rfl))
local macro "s_dead" : tactic =>
  `(tactic| (apply step_dead; rfl; rfl; rfl; rfl; rfl; rfl; rfl))
local macro "s_nop" : tactic =>
  `(tactic| (apply step_nop; rfl; rfl; rfl))
local macro "s_copy" hChk:term : tactic =>
  `(tactic| (apply step_assign; rfl; rfl; rfl; rfl; rfl; exact ($hChk); rfl; rfl; rfl))
local macro "s_cast" hC:term "," hChk:term : tactic =>
  `(tactic| (apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_cast_move rfl rfl rfl ($hC)); exact ($hChk); rfl; rfl; rfl))
local macro "s_pcast" hChk:term : tactic =>
  `(tactic| (apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_ptrToPtr_move rfl rfl rfl rfl rfl rfl); exact ($hChk); rfl; rfl; rfl))
local macro "s_binop" hOp:term "," hChk:term : tactic =>
  `(tactic| (apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_ok (fun h => by cases h) rfl rfl ($hOp)); exact ($hChk); rfl; rfl; rfl))
local macro "s_core" hOp:term "," hChk:term : tactic =>
  `(tactic| (apply step_core_ok; rfl; rfl; rfl; rfl; rfl; rfl; rfl; rfl; exact ($hOp); exact ($hChk); rfl; rfl; rfl; rfl; rfl))
local macro "s_goto" : tactic =>
  `(tactic| (apply step_goto; rfl; rfl; rfl; rfl; rfl))

theorem checkValV2_bool_shape {v : Val} (h : checkValV2 v .bool = true) :
    ∃ b : Bool, v = .bool b := by
  cases v with
  | bool b => exact ⟨b, rfl⟩
  | _ => simp [checkValV2] at h

theorem args_shape_tape4 {args : List Val}
    (h : checkArgsMatchV2 args
      [.rawPtr .mut (.int .i8 false), .int .isize false, .int .isize false,
       .int .i32 false, .int .i32 false] = true) :
    ∃ (v : PtrVal) (limit stop wx wy : ScalarVal),
      args = [.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy] := by
  match args with
  | [v1, v2, v3, v4, v5] =>
    unfold checkArgsMatchV2 at h
    have h1 := Bool.and_eq_true_iff.mp h
    have h2 := Bool.and_eq_true_iff.mp h1.2
    have h3 := Bool.and_eq_true_iff.mp h2.2
    have h4 := Bool.and_eq_true_iff.mp h3.2
    have h5 := Bool.and_eq_true_iff.mp h4.2
    rcases checkValV2_u8ptr_shape h1.1 with ⟨v, rfl⟩
    rcases checkValV2_scalar_shape h2.1 with ⟨limit, rfl⟩
    rcases checkValV2_scalar_shape h3.1 with ⟨stop, rfl⟩
    rcases checkValV2_scalar_shape h4.1 with ⟨wx, rfl⟩
    rcases checkValV2_scalar_shape h5.1 with ⟨wy, rfl⟩
    exact ⟨v, limit, stop, wx, wy, rfl⟩
  | [] | [_] | [_, _] | [_, _, _] | [_, _, _, _] | _ :: _ :: _ :: _ :: _ :: _ :: _ =>
    simp [checkArgsMatchV2] at h

theorem args_shape_arena5 {args : List Val}
    (h : checkArgsMatchV2 args
      [Captured.ty_0, .int .i32 false, .int .i32 false,
       .int .i32 false, .int .i32 false, .int .i32 false] = true) :
    ∃ (ptr : PtrVal) (a b c d e : ScalarVal),
      args = [.tuple [.ptr ptr], .scalar a, .scalar b, .scalar c, .scalar d, .scalar e] := by
  match args with
  | [v1, v2, v3, v4, v5, v6] =>
    unfold checkArgsMatchV2 at h
    have h1 := Bool.and_eq_true_iff.mp h
    have h2 := Bool.and_eq_true_iff.mp h1.2
    have h3 := Bool.and_eq_true_iff.mp h2.2
    have h4 := Bool.and_eq_true_iff.mp h3.2
    have h5 := Bool.and_eq_true_iff.mp h4.2
    have h6 := Bool.and_eq_true_iff.mp h5.2
    rcases checkValV2_arena_shape h1.1 with ⟨ptr, rfl⟩
    rcases checkValV2_scalar_shape h2.1 with ⟨a, rfl⟩
    rcases checkValV2_scalar_shape h3.1 with ⟨b, rfl⟩
    rcases checkValV2_scalar_shape h4.1 with ⟨c, rfl⟩
    rcases checkValV2_scalar_shape h5.1 with ⟨d, rfl⟩
    rcases checkValV2_scalar_shape h6.1 with ⟨e, rfl⟩
    exact ⟨ptr, a, b, c, d, e, rfl⟩
  | [] | [_] | [_, _] | [_, _, _] | [_, _, _, _] | [_, _, _, _, _] | _ :: _ :: _ :: _ :: _ :: _ :: _ :: _ =>
    simp [checkArgsMatchV2] at h

theorem args_shape_elim_loop {args : List Val}
    (h : checkArgsMatchV2 args
      [Captured.ty_0, .rawPtr .mut (.int .i8 false), .int .isize false,
       .int .isize false, .bool, .int .i32 false, .int .isize false] = true) :
    ∃ (a v : PtrVal) (limit stop : ScalarVal) (failed : Bool) (left taken : ScalarVal),
      args = [.tuple [.ptr a], .ptr v, .scalar limit, .scalar stop,
              .bool failed, .scalar left, .scalar taken] := by
  match args with
  | [v1, v2, v3, v4, v5, v6, v7] =>
    unfold checkArgsMatchV2 at h
    have h1 := Bool.and_eq_true_iff.mp h
    have h2 := Bool.and_eq_true_iff.mp h1.2
    have h3 := Bool.and_eq_true_iff.mp h2.2
    have h4 := Bool.and_eq_true_iff.mp h3.2
    have h5 := Bool.and_eq_true_iff.mp h4.2
    have h6 := Bool.and_eq_true_iff.mp h5.2
    have h7 := Bool.and_eq_true_iff.mp h6.2
    rcases checkValV2_arena_shape h1.1 with ⟨a, rfl⟩
    rcases checkValV2_u8ptr_shape h2.1 with ⟨v, rfl⟩
    rcases checkValV2_scalar_shape h3.1 with ⟨limit, rfl⟩
    rcases checkValV2_scalar_shape h4.1 with ⟨stop, rfl⟩
    rcases checkValV2_bool_shape h5.1 with ⟨failed, rfl⟩
    rcases checkValV2_scalar_shape h6.1 with ⟨left, rfl⟩
    rcases checkValV2_scalar_shape h7.1 with ⟨taken, rfl⟩
    exact ⟨a, v, limit, stop, failed, left, taken, rfl⟩
  | [] | [_] | [_, _] | [_, _, _] | [_, _, _, _] | [_, _, _, _, _] | [_, _, _, _, _, _] | _ :: _ :: _ :: _ :: _ :: _ :: _ :: _ :: _ =>
    simp [checkArgsMatchV2] at h

/-! ## Body 11: `put_cold_raw` (Plan C) -/

/-- Decodes word `wx` (body_11 `bb0 -> bb5`): extracts `px = wx & 0x7ffff`, `m = wx >> 19`,
and if `m >= 8191` reads the 4-byte unaligned length prefix at `v + (px - 4)`. -/
theorem put_cold_decode_x {entryId : DefId} {callers : List FrameState}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    {cm : CallerMemory} {m : MemoryState}
    {v : PtrVal} {limitSv stopSv wx wy : ScalarVal} {len : Nat}
    (hVW : v.width = .isize)
    (hWxW : wx.width = .i32) (hWxS : wx.signed = false) (hWxWf : wx.wf = true)
    (hBound64 : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hInv : Spec.TapeInv ⟨m.allocations⟩ v len limitSv.bits.toNat stopSv.bits.toNat)
    (hWxIn : Spec.WordInTape m.allocations v limitSv.bits.toNat stopSv.bits.toNat wx.bits.toNat) :
    ∃ (pxSv mxSv : ScalarVal),
      pxSv.width = .isize ∧ pxSv.signed = false ∧ pxSv.wf = true ∧
      mxSv.width = .isize ∧ mxSv.signed = false ∧ mxSv.wf = true ∧
      pxSv.bits.toNat = wx.bits.toNat % Spec.flatSpace ∧
      pxSv.bits.toNat + mxSv.bits.toNat ≤ stopSv.bits.toNat ∧
      (wx.bits.toNat ≠ 0 →
        Spec.readTapeSlice m.allocations v pxSv.bits.toNat mxSv.bits.toNat =
          Spec.decodeTapeWord m.allocations v wx.bits.toNat) ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 11 0 0 (initLocalsLoop Captured.body_11
          [.ptr v, .scalar limitSv, .scalar stopSv, .scalar wx, .scalar wy] 0 Captured.body_11.locals)
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2 ({ frameV2 11 5 0
          ([.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)), .immediate (some (.scalar wy)), .immediate (some (.scalar pxSv)), .dead, .dead, .immediate (some (.scalar mxSv)), .dead, .dead, .immediate (some .unit), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead])
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m) := by
  have hInvCopy := hInv
  rcases hInv with ⟨hLim, hStopLe, hLen, hRest⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, _, hBnd, _, _⟩
    have hLenGe : v.offsetBytes.toNat + len ≤ a.bytes.length := Nat.le_of_ble_eq_true hBnd
    have hPow32 : Nat.pow 2 32 = 4294967296 := rfl
    have hPow64 : Nat.pow 2 64 = 18446744073709551616 := rfl
    have hWxLt32 : wx.bits.toNat < Nat.pow 2 32 := scalar_u32_toNat_lt hWxW hWxWf
    have hAnd : evalBinOp .bitAnd (.scalar wx) (.scalar ⟨.i32, false, BitVec.ofNat 128 524287⟩) =
        .ok (.scalar ⟨.i32, false, BitVec.ofNat 128 (wx.bits.toNat % Spec.flatSpace)⟩) := by
      cases wx with | mk w s b =>
      dsimp only at hWxW hWxS hWxWf; subst hWxW hWxS
      exact evalBinOp_u32_and_flatMask hWxWf
    have hShr : evalBinOp .shr (.scalar wx) (.scalar ⟨.i32, true, BitVec.ofNat 128 19⟩) =
        .ok (.scalar ⟨.i32, false, BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace)⟩) := by
      cases wx with | mk w s b =>
      dsimp only at hWxW hWxS hWxWf hWxLt32; subst hWxW hWxS
      exact evalBinOp_u32_shr19 hWxWf hWxLt32
    let px32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 (wx.bits.toNat % Spec.flatSpace)⟩
    let pxSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wx.bits.toNat % Spec.flatSpace)⟩
    let hdr32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace)⟩
    let hdrSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace)⟩
    have hModLt : wx.bits.toNat % Spec.flatSpace < Spec.flatSpace := Nat.mod_lt _ (by decide)
    have hDivLt : wx.bits.toNat / Spec.flatSpace < 8192 := by
      rw [show Spec.flatSpace = 524288 from rfl] at *; rw [hPow32] at hWxLt32; omega
    have hPx32Wf : px32.wf = true := scalar_wf_ofNat_lt (w := .i32) (by change _ < Nat.pow 2 32; rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; rw [hPow32]; omega)
    have hPxSvWf : pxSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change _ < Nat.pow 2 64; rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; rw [hPow64]; omega)
    have hHdr32Wf : hdr32.wf = true := scalar_wf_ofNat_lt (w := .i32) (by change _ < Nat.pow 2 32; rw [hPow32]; omega)
    have hHdrSvWf : hdrSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change _ < Nat.pow 2 64; rw [hPow64]; omega)
    have hPxNat : pxSv.bits.toNat = wx.bits.toNat % Spec.flatSpace :=
      toNat_bitvec128_of_lt64 (by rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; rw [hPow64]; omega)
    have hHdrNat : hdrSv.bits.toNat = wx.bits.toNat / Spec.flatSpace :=
      toNat_bitvec128_of_lt64 (by rw [hPow64]; omega)
    have hCastPx : evalIntToIntCast (.scalar px32) (.int .isize false) = .ok (.scalar pxSv) :=
      evalIntToIntCast_unsigned (w1 := .i32) (w2 := .isize) hPx32Wf (by
        change px32.bits.toNat < Nat.pow 2 64; dsimp only [px32]
        rw [toNat_bitvec128_of_lt64 (by rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; rw [hPow64]; omega), hPow64]
        rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; omega)
    have hCastHdr : evalIntToIntCast (.scalar hdr32) (.int .isize false) = .ok (.scalar hdrSv) :=
      evalIntToIntCast_unsigned (w1 := .i32) (w2 := .isize) hHdr32Wf (by
        change hdr32.bits.toNat < Nat.pow 2 64; dsimp only [hdr32]
        rw [toNat_bitvec128_of_lt64 (by rw [hPow64]; omega), hPow64]; omega)
    have hGe : evalBinOp .ge (.scalar hdrSv) (.scalar ⟨.isize, false, BitVec.ofNat 128 8191⟩) =
        .ok (.bool (decide (hdrSv.bits.toNat ≥ 8191))) :=
      evalBinOp_unsigned_ge (w := .isize) hHdrSvWf isize_const_wf_8191
    have hInitLoc : initLocalsLoop Captured.body_11
        [.ptr v, .scalar limitSv, .scalar stopSv, .scalar wx, .scalar wy] 0 Captured.body_11.locals =
        [.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)), .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := rfl
    have hChkWx := checkValV2_scalar_ok hWxW hWxS hWxWf
    have hChkPx32 := checkValV2_scalar_ok (sv := px32) rfl rfl hPx32Wf
    have hChkPxSv := checkValV2_scalar_ok (sv := pxSv) rfl rfl hPxSvWf
    have hChkHdr32 := checkValV2_scalar_ok (sv := hdr32) rfl rfl hHdr32Wf
    have hChkHdrSv := checkValV2_scalar_ok (sv := hdrSv) rfl rfl hHdrSvWf
    cases hBr : decide (hdrSv.bits.toNat ≥ 8191) with
    | false =>
      rw [hBr] at hGe
      have hHdrLt : wx.bits.toNat / Spec.flatSpace < Spec.flatEsc := by
        rw [show Spec.flatEsc = 8191 from rfl]; rw [hHdrNat] at hBr; simp only [decide_eq_false_iff_not, ge_iff_le, Nat.not_le] at hBr; omega
      have hInB : pxSv.bits.toNat + hdrSv.bits.toNat ≤ stopSv.bits.toNat := by
        rcases hWxIn with hZ | ⟨_, hInl, _⟩
        · rw [hPxNat, hHdrNat, hZ]; simp
        · rw [hPxNat, hHdrNat]; exact hInl hHdrLt
      have hDecX : wx.bits.toNat ≠ 0 →
          Spec.readTapeSlice m.allocations v pxSv.bits.toNat hdrSv.bits.toNat =
            Spec.decodeTapeWord m.allocations v wx.bits.toNat := by
        intro hNe
        unfold Spec.decodeTapeWord
        simp only [hNe, ↓reduceIte]
        have h1 : Nat.div wx.bits.toNat Spec.flatSpace < Spec.flatEsc := hHdrLt
        simp only [h1, ↓reduceIte, hPxNat, hHdrNat]; rfl
      refine ⟨pxSv, hdrSv, rfl, rfl, hPxSvWf, rfl, rfl, hHdrSvWf, hPxNat, hInB, hDecX, ?_⟩
      rw [hInitLoc]
      s_live; s_live; s_live; s_copy hChkWx
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_flatMask]; rfl) hAnd); exact hChkPx32; rfl; rfl; rfl
      s_dead; s_cast hCastPx, hChkPxSv; s_dead
      s_live; s_live; s_live; s_copy hChkWx
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_19]; rfl) hShr); exact hChkHdr32; rfl; rfl; rfl
      s_dead; s_cast hCastHdr, hChkHdrSv; s_dead
      s_live; s_live; s_live; s_copy hChkHdrSv
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_8191]; rfl) hGe); exact (checkValV2_bool false); rfl; rfl; rfl
      apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
      -- bb4
      s_dead; s_copy rfl; s_goto
      exact .refl _
    | true =>
      rw [hBr] at hGe
      have hHdrGe : Spec.flatEsc ≤ wx.bits.toNat / Spec.flatSpace := by
        rw [show Spec.flatEsc = 8191 from rfl]; rw [hHdrNat] at hBr; simp only [decide_eq_true_eq, ge_iff_le] at hBr; omega
      have hWxNz : wx.bits.toNat ≠ 0 := by intro hZ; rw [hZ] at hHdrGe; rw [show Spec.flatEsc = 8191 from rfl] at hHdrGe; simp at hHdrGe
      rcases hWxIn with hZ | ⟨hModLe, _, hCold⟩
      · exact False.elim (hWxNz hZ)
      rcases hCold hHdrGe with ⟨hPxGe4, hReadIn⟩
      have hRelIn : (pxSv.bits.toNat - 4) + 4 ≤ len := by change wx.bits.toNat % Spec.flatSpace ≤ limitSv.bits.toNat at hModLe; rw [hPxNat]; omega
      rcases tape_read_u32_ok hVW hBound64 hInvCopy hRelIn with
        ⟨len32, hLen32W, hLen32S, hLen32Wf, hLen32Eq, hCoreRead, hChkLen32⟩
      let mxSv : ScalarVal := ⟨.isize, false, len32.bits⟩
      have hLen32Lt32 : len32.bits.toNat < Nat.pow 2 32 := scalar_u32_toNat_lt hLen32W hLen32Wf
      have hMxWf : mxSv.wf = true := by
        show (truncateBits .isize len32.bits == len32.bits) = true
        have hEq := truncateBits_ofNat_of_lt .isize (n := len32.bits.toNat) (by
          show len32.bits.toNat < Nat.pow 2 64; rw [hPow64]; rw [hPow32] at hLen32Lt32; omega)
        rw [bv128_ofNat_toNat] at hEq; rw [hEq]; exact beq_self_eq_true _
      have hCastMx : evalIntToIntCast (.scalar len32) (.int .isize false) = .ok (.scalar mxSv) := by
        cases len32 with | mk w s b =>
        dsimp only at hLen32W hLen32S hLen32Wf hLen32Lt32; subst hLen32W hLen32S
        exact evalIntToIntCast_unsigned (w1 := .i32) (w2 := .isize) hLen32Wf (by
          show b.toNat < Nat.pow 2 64; rw [hPow64]; rw [hPow32] at hLen32Lt32; omega)
      have hChkMx := checkValV2_scalar_ok (sv := mxSv) rfl rfl hMxWf
      have hSub4 : evalBinOp .sub (.scalar pxSv) (.scalar ⟨.isize, false, BitVec.ofNat 128 4⟩) =
          .ok (.scalar ⟨.isize, false, BitVec.ofNat 128 (pxSv.bits.toNat - 4)⟩) :=
        evalBinOp_usize_sub hPxSvWf isize_const_wf_4 (by rw [hPxNat]; exact hPxGe4)
          (by rw [hPxNat, hPow64]; rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; omega)
      let pxm4 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (pxSv.bits.toNat - 4)⟩
      have hPxm4Nat : pxm4.bits.toNat = pxSv.bits.toNat - 4 :=
        toNat_bitvec128_of_lt64 (by rw [hPxNat, hPow64]; rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; omega)
      have hPxm4Wf : pxm4.wf = true :=
        scalar_wf_ofNat_lt (w := .isize) (by change _ < Nat.pow 2 64; rw [hPxNat, hPow64]; rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; omega)
      have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
      have hPtrAdd := execCoreCall_ptrAdd_ok (w := .i8) (lay := ⟨1, 0⟩) (m := m) (p := v)
        (aid := aid) (a := a) (countSv := pxm4)
        rfl hAid hFind hLive
        (by dsimp only; rw [hPxm4Nat, hPxNat, hIsizeMax]; rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; omega)
        (by dsimp only; rw [hPxm4Nat, hPxNat]; omega)
      have hPtrEq : ({ v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + pxm4.bits.toNat * 1) } : PtrVal) =
          { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + (pxSv.bits.toNat - 4)) } := by
        rw [hPxm4Nat, Nat.mul_one]
      rw [hPtrEq] at hPtrAdd
      have hInB : pxSv.bits.toNat + mxSv.bits.toNat ≤ stopSv.bits.toNat := by
        show pxSv.bits.toNat + len32.bits.toNat ≤ stopSv.bits.toNat
        rw [hLen32Eq, hPxNat]; exact hReadIn
      have hDecX : wx.bits.toNat ≠ 0 →
          Spec.readTapeSlice m.allocations v pxSv.bits.toNat mxSv.bits.toNat =
            Spec.decodeTapeWord m.allocations v wx.bits.toNat := by
        intro hNe
        unfold Spec.decodeTapeWord
        simp only [hNe, ↓reduceIte]
        have h1 : ¬ (Nat.div wx.bits.toNat Spec.flatSpace < Spec.flatEsc) := Nat.not_lt.mpr hHdrGe
        simp only [h1, ↓reduceIte]
        change Spec.readTapeSlice m.allocations v pxSv.bits.toNat len32.bits.toNat = _
        rw [hLen32Eq, hPxNat]; rfl
      refine ⟨pxSv, mxSv, rfl, rfl, hPxSvWf, rfl, rfl, hMxWf, hPxNat, hInB, hDecX, ?_⟩
      rw [hInitLoc]
      s_live; s_live; s_live; s_copy hChkWx
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_flatMask]; rfl) hAnd); exact hChkPx32; rfl; rfl; rfl
      s_dead; s_cast hCastPx, hChkPxSv; s_dead
      s_live; s_live; s_live; s_copy hChkWx
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_19]; rfl) hShr); exact hChkHdr32; rfl; rfl; rfl
      s_dead; s_cast hCastHdr, hChkHdrSv; s_dead
      s_live; s_live; s_live; s_copy hChkHdrSv
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_8191]; rfl) hGe); exact (checkValV2_bool true); rfl; rfl; rfl
      apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
      -- bb1
      s_dead; s_live; s_live; s_live; s_live; s_copy (checkValV2_ptr_mut_u8 hVW)
      s_live; s_live; s_copy hChkPxSv
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_4]; rfl) hSub4); exact (checkValV2_scalar_ok (sv := pxm4) rfl rfl hPxm4Wf); rfl; rfl; rfl
      s_dead
      s_core hPtrAdd, (checkValV2_ptr_mut_u8 hVW)
      -- bb2
      s_dead; s_dead
      s_pcast (checkValV2_ptr_shared_u32 hVW)
      s_dead
      s_core hCoreRead, hChkLen32
      -- bb3
      s_dead
      s_cast hCastMx, hChkMx
      s_dead; s_copy rfl; s_goto
      exact .refl _

/-- Decodes word `wy` (body_11 `bb5 -> bb10`), symmetric to `put_cold_decode_x`. -/
theorem put_cold_decode_y {entryId : DefId} {callers : List FrameState}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    {cm : CallerMemory} {m : MemoryState}
    {v : PtrVal} {limitSv stopSv wx wy pxSv mxSv : ScalarVal} {len : Nat}
    (hVW : v.width = .isize)
    (hWyW : wy.width = .i32) (hWyS : wy.signed = false) (hWyWf : wy.wf = true)
    (hBound64 : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hInv : Spec.TapeInv ⟨m.allocations⟩ v len limitSv.bits.toNat stopSv.bits.toNat)
    (hWyIn : Spec.WordInTape m.allocations v limitSv.bits.toNat stopSv.bits.toNat wy.bits.toNat) :
    ∃ (pySv nySv : ScalarVal),
      pySv.width = .isize ∧ pySv.signed = false ∧ pySv.wf = true ∧
      nySv.width = .isize ∧ nySv.signed = false ∧ nySv.wf = true ∧
      pySv.bits.toNat = wy.bits.toNat % Spec.flatSpace ∧
      pySv.bits.toNat + nySv.bits.toNat ≤ stopSv.bits.toNat ∧
      (wy.bits.toNat ≠ 0 →
        Spec.readTapeSlice m.allocations v pySv.bits.toNat nySv.bits.toNat =
          Spec.decodeTapeWord m.allocations v wy.bits.toNat) ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 11 5 0
          ([.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)), .immediate (some (.scalar wy)), .immediate (some (.scalar pxSv)), .dead, .dead, .immediate (some (.scalar mxSv)), .dead, .dead, .immediate (some .unit), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead])
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2 ({ frameV2 11 10 0
          ([.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)), .immediate (some (.scalar wy)), .immediate (some (.scalar pxSv)), .dead, .dead, .immediate (some (.scalar mxSv)), .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .immediate (some (.scalar pySv)), .dead, .dead, .immediate (some (.scalar nySv)), .dead, .dead, .immediate (some .unit), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead])
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m) := by
  have hInvCopy := hInv
  rcases hInv with ⟨hLim, hStopLe, hLen, hRest⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, _, hBnd, _, _⟩
    have hLenGe : v.offsetBytes.toNat + len ≤ a.bytes.length := Nat.le_of_ble_eq_true hBnd
    have hPow32 : Nat.pow 2 32 = 4294967296 := rfl
    have hPow64 : Nat.pow 2 64 = 18446744073709551616 := rfl
    have hWyLt32 : wy.bits.toNat < Nat.pow 2 32 := scalar_u32_toNat_lt hWyW hWyWf
    have hAnd : evalBinOp .bitAnd (.scalar wy) (.scalar ⟨.i32, false, BitVec.ofNat 128 524287⟩) =
        .ok (.scalar ⟨.i32, false, BitVec.ofNat 128 (wy.bits.toNat % Spec.flatSpace)⟩) := by
      cases wy with | mk w s b =>
      dsimp only at hWyW hWyS hWyWf; subst hWyW hWyS
      exact evalBinOp_u32_and_flatMask hWyWf
    have hShr : evalBinOp .shr (.scalar wy) (.scalar ⟨.i32, true, BitVec.ofNat 128 19⟩) =
        .ok (.scalar ⟨.i32, false, BitVec.ofNat 128 (wy.bits.toNat / Spec.flatSpace)⟩) := by
      cases wy with | mk w s b =>
      dsimp only at hWyW hWyS hWyWf hWyLt32; subst hWyW hWyS
      exact evalBinOp_u32_shr19 hWyWf hWyLt32
    let py32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 (wy.bits.toNat % Spec.flatSpace)⟩
    let pySv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wy.bits.toNat % Spec.flatSpace)⟩
    let hdr32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 (wy.bits.toNat / Spec.flatSpace)⟩
    let hdrSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wy.bits.toNat / Spec.flatSpace)⟩
    have hModLt : wy.bits.toNat % Spec.flatSpace < Spec.flatSpace := Nat.mod_lt _ (by decide)
    have hDivLt : wy.bits.toNat / Spec.flatSpace < 8192 := by
      rw [show Spec.flatSpace = 524288 from rfl] at *; rw [hPow32] at hWyLt32; omega
    have hPy32Wf : py32.wf = true := scalar_wf_ofNat_lt (w := .i32) (by change _ < Nat.pow 2 32; rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; rw [hPow32]; omega)
    have hPySvWf : pySv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change _ < Nat.pow 2 64; rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; rw [hPow64]; omega)
    have hHdr32Wf : hdr32.wf = true := scalar_wf_ofNat_lt (w := .i32) (by change _ < Nat.pow 2 32; rw [hPow32]; omega)
    have hHdrSvWf : hdrSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change _ < Nat.pow 2 64; rw [hPow64]; omega)
    have hPyNat : pySv.bits.toNat = wy.bits.toNat % Spec.flatSpace :=
      toNat_bitvec128_of_lt64 (by rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; rw [hPow64]; omega)
    have hHdrNat : hdrSv.bits.toNat = wy.bits.toNat / Spec.flatSpace :=
      toNat_bitvec128_of_lt64 (by rw [hPow64]; omega)
    have hCastPy : evalIntToIntCast (.scalar py32) (.int .isize false) = .ok (.scalar pySv) :=
      evalIntToIntCast_unsigned (w1 := .i32) (w2 := .isize) hPy32Wf (by
        change py32.bits.toNat < Nat.pow 2 64; dsimp only [py32]
        rw [toNat_bitvec128_of_lt64 (by rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; rw [hPow64]; omega), hPow64]
        rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; omega)
    have hCastHdr : evalIntToIntCast (.scalar hdr32) (.int .isize false) = .ok (.scalar hdrSv) :=
      evalIntToIntCast_unsigned (w1 := .i32) (w2 := .isize) hHdr32Wf (by
        change hdr32.bits.toNat < Nat.pow 2 64; dsimp only [hdr32]
        rw [toNat_bitvec128_of_lt64 (by rw [hPow64]; omega), hPow64]; omega)
    have hGe : evalBinOp .ge (.scalar hdrSv) (.scalar ⟨.isize, false, BitVec.ofNat 128 8191⟩) =
        .ok (.bool (decide (hdrSv.bits.toNat ≥ 8191))) :=
      evalBinOp_unsigned_ge (w := .isize) hHdrSvWf isize_const_wf_8191
    have hChkWy := checkValV2_scalar_ok hWyW hWyS hWyWf
    have hChkPy32 := checkValV2_scalar_ok (sv := py32) rfl rfl hPy32Wf
    have hChkPySv := checkValV2_scalar_ok (sv := pySv) rfl rfl hPySvWf
    have hChkHdr32 := checkValV2_scalar_ok (sv := hdr32) rfl rfl hHdr32Wf
    have hChkHdrSv := checkValV2_scalar_ok (sv := hdrSv) rfl rfl hHdrSvWf
    cases hBr : decide (hdrSv.bits.toNat ≥ 8191) with
    | false =>
      rw [hBr] at hGe
      have hHdrLt : wy.bits.toNat / Spec.flatSpace < Spec.flatEsc := by
        rw [show Spec.flatEsc = 8191 from rfl]; rw [hHdrNat] at hBr; simp only [decide_eq_false_iff_not, ge_iff_le, Nat.not_le] at hBr; omega
      have hInB : pySv.bits.toNat + hdrSv.bits.toNat ≤ stopSv.bits.toNat := by
        rcases hWyIn with hZ | ⟨_, hInl, _⟩
        · rw [hPyNat, hHdrNat, hZ]; simp
        · rw [hPyNat, hHdrNat]; exact hInl hHdrLt
      have hDecY : wy.bits.toNat ≠ 0 →
          Spec.readTapeSlice m.allocations v pySv.bits.toNat hdrSv.bits.toNat =
            Spec.decodeTapeWord m.allocations v wy.bits.toNat := by
        intro hNe
        unfold Spec.decodeTapeWord
        simp only [hNe, ↓reduceIte]
        have h1 : Nat.div wy.bits.toNat Spec.flatSpace < Spec.flatEsc := hHdrLt
        simp only [h1, ↓reduceIte, hPyNat, hHdrNat]; rfl
      refine ⟨pySv, hdrSv, rfl, rfl, hPySvWf, rfl, rfl, hHdrSvWf, hPyNat, hInB, hDecY, ?_⟩
      s_dead; s_dead
      s_live; s_live; s_live; s_copy hChkWy
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_flatMask]; rfl) hAnd); exact hChkPy32; rfl; rfl; rfl
      s_dead; s_cast hCastPy, hChkPySv; s_dead
      s_live; s_live; s_live; s_copy hChkWy
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_19]; rfl) hShr); exact hChkHdr32; rfl; rfl; rfl
      s_dead; s_cast hCastHdr, hChkHdrSv; s_dead
      s_live; s_live; s_live; s_copy hChkHdrSv
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_8191]; rfl) hGe); exact (checkValV2_bool false); rfl; rfl; rfl
      apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
      -- bb9
      s_dead; s_copy rfl; s_goto
      exact .refl _
    | true =>
      rw [hBr] at hGe
      have hHdrGe : Spec.flatEsc ≤ wy.bits.toNat / Spec.flatSpace := by
        rw [show Spec.flatEsc = 8191 from rfl]; rw [hHdrNat] at hBr; simp only [decide_eq_true_eq, ge_iff_le] at hBr; omega
      have hWyNz : wy.bits.toNat ≠ 0 := by intro hZ; rw [hZ] at hHdrGe; rw [show Spec.flatEsc = 8191 from rfl] at hHdrGe; simp at hHdrGe
      rcases hWyIn with hZ | ⟨hModLe, _, hCold⟩
      · exact False.elim (hWyNz hZ)
      rcases hCold hHdrGe with ⟨hPyGe4, hReadIn⟩
      have hRelIn : (pySv.bits.toNat - 4) + 4 ≤ len := by change wy.bits.toNat % Spec.flatSpace ≤ limitSv.bits.toNat at hModLe; rw [hPyNat]; omega
      rcases tape_read_u32_ok hVW hBound64 hInvCopy hRelIn with
        ⟨len32, hLen32W, hLen32S, hLen32Wf, hLen32Eq, hCoreRead, hChkLen32⟩
      let nySv : ScalarVal := ⟨.isize, false, len32.bits⟩
      have hLen32Lt32 : len32.bits.toNat < Nat.pow 2 32 := scalar_u32_toNat_lt hLen32W hLen32Wf
      have hNyWf : nySv.wf = true := by
        show (truncateBits .isize len32.bits == len32.bits) = true
        have hEq := truncateBits_ofNat_of_lt .isize (n := len32.bits.toNat) (by
          show len32.bits.toNat < Nat.pow 2 64; rw [hPow64]; rw [hPow32] at hLen32Lt32; omega)
        rw [bv128_ofNat_toNat] at hEq; rw [hEq]; exact beq_self_eq_true _
      have hCastNy : evalIntToIntCast (.scalar len32) (.int .isize false) = .ok (.scalar nySv) := by
        cases len32 with | mk w s b =>
        dsimp only at hLen32W hLen32S hLen32Wf hLen32Lt32; subst hLen32W hLen32S
        exact evalIntToIntCast_unsigned (w1 := .i32) (w2 := .isize) hLen32Wf (by
          show b.toNat < Nat.pow 2 64; rw [hPow64]; rw [hPow32] at hLen32Lt32; omega)
      have hChkNy := checkValV2_scalar_ok (sv := nySv) rfl rfl hNyWf
      have hSub4 : evalBinOp .sub (.scalar pySv) (.scalar ⟨.isize, false, BitVec.ofNat 128 4⟩) =
          .ok (.scalar ⟨.isize, false, BitVec.ofNat 128 (pySv.bits.toNat - 4)⟩) :=
        evalBinOp_usize_sub hPySvWf isize_const_wf_4 (by rw [hPyNat]; exact hPyGe4)
          (by rw [hPyNat, hPow64]; rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; omega)
      let pym4 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (pySv.bits.toNat - 4)⟩
      have hPym4Nat : pym4.bits.toNat = pySv.bits.toNat - 4 :=
        toNat_bitvec128_of_lt64 (by rw [hPyNat, hPow64]; rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; omega)
      have hPym4Wf : pym4.wf = true :=
        scalar_wf_ofNat_lt (w := .isize) (by change _ < Nat.pow 2 64; rw [hPyNat, hPow64]; rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; omega)
      have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
      have hPtrAdd := execCoreCall_ptrAdd_ok (w := .i8) (lay := ⟨1, 0⟩) (m := m) (p := v)
        (aid := aid) (a := a) (countSv := pym4)
        rfl hAid hFind hLive
        (by dsimp only; rw [hPym4Nat, hPyNat, hIsizeMax]; rw [show Spec.flatSpace = 524288 from rfl] at hModLt ⊢; omega)
        (by dsimp only; rw [hPym4Nat, hPyNat]; omega)
      have hPtrEq : ({ v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + pym4.bits.toNat * 1) } : PtrVal) =
          { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + (pySv.bits.toNat - 4)) } := by
        rw [hPym4Nat, Nat.mul_one]
      rw [hPtrEq] at hPtrAdd
      have hInB : pySv.bits.toNat + nySv.bits.toNat ≤ stopSv.bits.toNat := by
        show pySv.bits.toNat + len32.bits.toNat ≤ stopSv.bits.toNat
        rw [hLen32Eq, hPyNat]; exact hReadIn
      have hDecY : wy.bits.toNat ≠ 0 →
          Spec.readTapeSlice m.allocations v pySv.bits.toNat nySv.bits.toNat =
            Spec.decodeTapeWord m.allocations v wy.bits.toNat := by
        intro hNe
        unfold Spec.decodeTapeWord
        simp only [hNe, ↓reduceIte]
        have h1 : ¬ (Nat.div wy.bits.toNat Spec.flatSpace < Spec.flatEsc) := Nat.not_lt.mpr hHdrGe
        simp only [h1, ↓reduceIte]
        change Spec.readTapeSlice m.allocations v pySv.bits.toNat len32.bits.toNat = _
        rw [hLen32Eq, hPyNat]; rfl
      refine ⟨pySv, nySv, rfl, rfl, hPySvWf, rfl, rfl, hNyWf, hPyNat, hInB, hDecY, ?_⟩
      s_dead; s_dead
      s_live; s_live; s_live; s_copy hChkWy
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_flatMask]; rfl) hAnd); exact hChkPy32; rfl; rfl; rfl
      s_dead; s_cast hCastPy, hChkPySv; s_dead
      s_live; s_live; s_live; s_copy hChkWy
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_19]; rfl) hShr); exact hChkHdr32; rfl; rfl; rfl
      s_dead; s_cast hCastHdr, hChkHdrSv; s_dead
      s_live; s_live; s_live; s_copy hChkHdrSv
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_8191]; rfl) hGe); exact (checkValV2_bool true); rfl; rfl; rfl
      apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
      -- bb6
      s_dead; s_live; s_live; s_live; s_live; s_copy (checkValV2_ptr_mut_u8 hVW)
      s_live; s_live; s_copy hChkPySv
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_4]; rfl) hSub4); exact (checkValV2_scalar_ok (sv := pym4) rfl rfl hPym4Wf); rfl; rfl; rfl
      s_dead
      s_core hPtrAdd, (checkValV2_ptr_mut_u8 hVW)
      -- bb7
      s_dead; s_dead
      s_pcast (checkValV2_ptr_shared_u32 hVW)
      s_dead
      s_core hCoreRead, hChkLen32
      -- bb8
      s_dead
      s_cast hCastNy, hChkNy
      s_dead; s_copy rfl; s_goto
      exact .refl _

/-- Copies `mx` bytes from `px` and `ny` bytes from `py` to `out`, packs `(hdr << 19) | out`,
and returns `(word, new_stop, false)` (body_11 `bb20 -> bb30`). -/
theorem put_cold_copy_and_pack {entryId : DefId} {callers : List FrameState}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    {cm : CallerMemory} {m1 : MemoryState}
    {v : PtrVal} {limitSv stopSv wx wy pxSv mxSv pySv nySv totSv prefSv newStopSv outSv : ScalarVal}
    {len : Nat}
    (hVW : v.width = .isize)
    (hPxW : pxSv.width = .isize) (hPxS : pxSv.signed = false) (hPxWf : pxSv.wf = true)
    (hMxW : mxSv.width = .isize) (hMxS : mxSv.signed = false) (hMxWf : mxSv.wf = true)
    (hPyW : pySv.width = .isize) (hPyS : pySv.signed = false) (hPyWf : pySv.wf = true)
    (hNyW : nySv.width = .isize) (hNyS : nySv.signed = false) (hNyWf : nySv.wf = true)
    (hTotW : totSv.width = .isize) (hTotS : totSv.signed = false) (hTotWf : totSv.wf = true)
    (hNewStopW : newStopSv.width = .isize) (hNewStopS : newStopSv.signed = false) (hNewStopWf : newStopSv.wf = true)
    (hOutW : outSv.width = .isize) (hOutS : outSv.signed = false) (hOutWf : outSv.wf = true)
    (hBound64 : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hLimLt : limitSv.bits.toNat < Spec.flatSpace)
    (hInv1 : Spec.TapeInv ⟨m1.allocations⟩ v len limitSv.bits.toNat stopSv.bits.toNat)
    (hPxIn : pxSv.bits.toNat + mxSv.bits.toNat ≤ stopSv.bits.toNat)
    (hPyIn : pySv.bits.toNat + nySv.bits.toNat ≤ stopSv.bits.toNat)
    (hTotEq : totSv.bits.toNat = mxSv.bits.toNat + nySv.bits.toNat)
    (hOutGe : stopSv.bits.toNat ≤ outSv.bits.toNat)
    (hOutGe4 : totSv.bits.toNat ≥ 8191 → 4 ≤ outSv.bits.toNat ∧ Spec.readU32At m1.allocations v (outSv.bits.toNat - 4) = totSv.bits.toNat)
    (hNewStopEq : newStopSv.bits.toNat = outSv.bits.toNat + totSv.bits.toNat)
    (hNewStopLe : newStopSv.bits.toNat ≤ limitSv.bits.toNat) :
    ∃ (wordSv : ScalarVal) (m3 : MemoryState) (retLocals : List LocalSlot),
      wordSv.width = .i32 ∧ wordSv.signed = false ∧ wordSv.wf = true ∧
      Spec.TapeInv ⟨m3.allocations⟩ v len limitSv.bits.toNat newStopSv.bits.toNat ∧
      Spec.WordInTape m3.allocations v limitSv.bits.toNat newStopSv.bits.toNat wordSv.bits.toNat ∧
      Spec.TapeOnlyAfterStop m1.allocations m3.allocations v outSv.bits.toNat ∧
      Spec.decodeTapeWord m3.allocations v wordSv.bits.toNat =
        Spec.readTapeSlice m1.allocations v pxSv.bits.toNat mxSv.bits.toNat ++
        Spec.readTapeSlice m1.allocations v pySv.bits.toNat nySv.bits.toNat ∧
      (∀ alloc, alloc ∈ m3.allocations → alloc.allocId ∈ allocIdsOf m1.allocations) ∧
      Trusted.MirSemantics.getElem? retLocals 0 =
        some (.immediate (some (.tuple [.scalar wordSv, .scalar newStopSv, .bool false]))) ∧
      deallocateFrameLocalsV2 m3 retLocals = .ok m3 ∧
      checkValV2 (.tuple [.scalar wordSv, .scalar newStopSv, .bool false]) Captured.ty_2 = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 11 20 0
          [.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)),
           .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)),
           .immediate (some (.scalar wy)), .immediate (some (.scalar pxSv)),
           .dead, .dead, .immediate (some (.scalar mxSv)), .dead, .dead,
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
           .immediate (some (.scalar pySv)), .dead, .dead, .immediate (some (.scalar nySv)),
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
           .immediate (some (.scalar totSv)), .dead, .dead,
           .immediate (some (.scalar prefSv)), .dead, .dead,
           .immediate (some (.scalar newStopSv)),
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .immediate none, .dead,
           .immediate (some (.scalar outSv)), .dead, .dead,
           .immediate (some .unit), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m1)
        (stackStateV2 ({ frameV2 11 30 0 retLocals
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m3) := by
  have hInv1Copy := hInv1
  rcases hInv1 with ⟨hLim, hStopLe, hLen, hRest1⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hRest1; exact False.elim hRest1
  | some aid =>
    rw [hAid] at hRest1
    rcases hRest1 with ⟨a1, hFind1, hLive1, _, hBnd1, _, _⟩
    have hLenGe1 : v.offsetBytes.toNat + len ≤ a1.bytes.length := Nat.le_of_ble_eq_true hBnd1
    have hFS : Spec.flatSpace = 524288 := rfl
    have hFE : Spec.flatEsc = 8191 := rfl
    have hPow32 : Nat.pow 2 32 = 4294967296 := rfl
    have hPow64 : Nat.pow 2 64 = 18446744073709551616 := rfl
    have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
    have hLim524 : limitSv.bits.toNat < 524288 := by rw [hFS] at hLimLt; exact hLimLt
    have hChkPx := checkValV2_scalar_ok hPxW hPxS hPxWf
    have hChkMx := checkValV2_scalar_ok hMxW hMxS hMxWf
    have hChkPy := checkValV2_scalar_ok hPyW hPyS hPyWf
    have hChkNy := checkValV2_scalar_ok hNyW hNyS hNyWf
    have hChkTot := checkValV2_scalar_ok hTotW hTotS hTotWf
    have hChkNewStop := checkValV2_scalar_ok hNewStopW hNewStopS hNewStopWf
    have hChkOut := checkValV2_scalar_ok hOutW hOutS hOutWf
    -- First copy: `mx` bytes from `v + px` to `v + out`
    have hPtrAddPx := execCoreCall_ptrAdd_ok (w := .i8) (lay := ⟨1, 0⟩) (m := m1) (p := v)
      (aid := aid) (a := a1) (countSv := pxSv) rfl hAid hFind1 hLive1
      (by dsimp only; rw [hIsizeMax]; omega) (by dsimp only; omega)
    have hPtrAddOut := execCoreCall_ptrAdd_ok (w := .i8) (lay := ⟨1, 0⟩) (m := m1) (p := v)
      (aid := aid) (a := a1) (countSv := outSv) rfl hAid hFind1 hLive1
      (by dsimp only; rw [hIsizeMax]; omega) (by dsimp only; omega)
    have hPtrPxEq : ({ v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + pxSv.bits.toNat * 1) } : PtrVal) =
        { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + pxSv.bits.toNat) } := by rw [Nat.mul_one]
    have hPtrOutEq : ({ v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + outSv.bits.toNat * 1) } : PtrVal) =
        { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + outSv.bits.toNat) } := by rw [Nat.mul_one]
    rw [hPtrPxEq] at hPtrAddPx; rw [hPtrOutEq] at hPtrAddOut
    rcases tape_copy_u8_preserves (stop' := newStopSv.bits.toNat) (srcOff := pxSv.bits.toNat) (dstOff := outSv.bits.toNat)
        (countSv := mxSv) hVW hBound64 hInv1Copy hNewStopLe hMxW hMxS hMxWf
        (by omega) (by omega) (by rw [hIsizeMax]; omega) with ⟨m2, hCoreCp1, hIds2, hInv2, hFr2, hCp1⟩
    -- Second copy: `ny` bytes from `v + py` to `v + out + mx`
    have hInv2Copy := hInv2
    rcases hInv2 with ⟨_, _, _, hRest2⟩
    rw [hAid] at hRest2
    rcases hRest2 with ⟨a2, hFind2, hLive2, _, hBnd2, _, _⟩
    have hLenGe2 : v.offsetBytes.toNat + len ≤ a2.bytes.length := Nat.le_of_ble_eq_true hBnd2
    let outMxNat := outSv.bits.toNat + mxSv.bits.toNat
    have hOutMxLt64 : outMxNat < Nat.pow 2 64 := by dsimp only [outMxNat]; rw [hPow64]; omega
    let outMxSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 outMxNat⟩
    have hOutMxNat : outMxSv.bits.toNat = outMxNat := toNat_bitvec128_of_lt64 hOutMxLt64
    have hOutMxWf : outMxSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change outMxNat < Nat.pow 2 64; exact hOutMxLt64)
    have hAddOutMx : evalBinOp .add (.scalar outSv) (.scalar mxSv) = .ok (.scalar outMxSv) := by
      cases outSv with | mk wo so bo => cases mxSv with | mk wm sm bm =>
      dsimp only [outMxSv, outMxNat] at hOutW hOutS hOutWf hMxW hMxS hMxWf hOutMxLt64 ⊢
      subst hOutW hOutS hMxW hMxS
      exact evalBinOp_usize_add hOutWf hMxWf hOutMxLt64
    have hPtrAddPy := execCoreCall_ptrAdd_ok (w := .i8) (lay := ⟨1, 0⟩) (m := m2) (p := v)
      (aid := aid) (a := a2) (countSv := pySv) rfl hAid hFind2 hLive2
      (by dsimp only; rw [hIsizeMax]; omega) (by dsimp only; omega)
    have hPtrAddOutMx := execCoreCall_ptrAdd_ok (w := .i8) (lay := ⟨1, 0⟩) (m := m2) (p := v)
      (aid := aid) (a := a2) (countSv := outMxSv) rfl hAid hFind2 hLive2
      (by dsimp only; rw [hOutMxNat, hIsizeMax]; omega) (by dsimp only; rw [hOutMxNat]; dsimp only [outMxNat]; omega)
    have hPtrPyEq : ({ v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + pySv.bits.toNat * 1) } : PtrVal) =
        { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + pySv.bits.toNat) } := by rw [Nat.mul_one]
    have hPtrOutMxEq : ({ v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + outMxSv.bits.toNat * 1) } : PtrVal) =
        { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + outMxNat) } := by rw [hOutMxNat, Nat.mul_one]
    rw [hPtrPyEq] at hPtrAddPy; rw [hPtrOutMxEq] at hPtrAddOutMx
    rcases tape_copy_u8_preserves (stop' := newStopSv.bits.toNat) (srcOff := pySv.bits.toNat) (dstOff := outMxNat)
        (countSv := nySv) hVW hBound64 hInv2Copy hNewStopLe hNyW hNyS hNyWf
        (by omega) (by dsimp only [outMxNat]; omega) (by rw [hIsizeMax]; omega) with ⟨m3, hCoreCp2, hIds3, hInv3, hFr3, hCp2⟩
    have hInv2OutMx : Spec.TapeInv ⟨m2.allocations⟩ v len limitSv.bits.toNat outMxNat := by
      rcases hInv2Copy with ⟨hA, _, hC, hD⟩
      exact ⟨hA, by dsimp only [outMxNat]; omega, hC, hD⟩
    have hFr23 : Spec.TapeOnlyAfterStop m1.allocations m3.allocations v outSv.bits.toNat :=
      tapeOnlyAfterStop_trans hInv2OutMx (by dsimp only [outMxNat]; omega) hFr2 hFr3
    have hInv1Out : Spec.TapeInv ⟨m1.allocations⟩ v len limitSv.bits.toNat outSv.bits.toNat := by
      rcases hInv1Copy with ⟨hA, _, hC, hD⟩
      exact ⟨hA, by omega, hC, hD⟩
    have hSlice3 : Spec.readTapeSlice m3.allocations v outSv.bits.toNat totSv.bits.toNat =
        Spec.readTapeSlice m1.allocations v pxSv.bits.toNat mxSv.bits.toNat ++
        Spec.readTapeSlice m1.allocations v pySv.bits.toNat nySv.bits.toNat := by
      rw [hTotEq, readTapeSlice_add]
      have hPart1 : Spec.readTapeSlice m3.allocations v outSv.bits.toNat mxSv.bits.toNat =
          Spec.readTapeSlice m1.allocations v pxSv.bits.toNat mxSv.bits.toNat := by
        rw [tapeOnlyAfterStop_preserves_readTapeSlice hInv2OutMx hInv3 hFr3 (Nat.le_refl _), hCp1]
      have hPart2 : Spec.readTapeSlice m3.allocations v (outSv.bits.toNat + mxSv.bits.toNat) nySv.bits.toNat =
          Spec.readTapeSlice m1.allocations v pySv.bits.toNat nySv.bits.toNat := by
        have hPyPres : Spec.readTapeSlice m2.allocations v pySv.bits.toNat nySv.bits.toNat =
            Spec.readTapeSlice m1.allocations v pySv.bits.toNat nySv.bits.toNat :=
          tapeOnlyAfterStop_preserves_readTapeSlice hInv1Out hInv2Copy hFr2 (by omega)
        exact hCp2.trans hPyPres
      rw [hPart1, hPart2]
    -- Pack header and word
    let hdrNat : Nat := if totSv.bits.toNat < 8191 then totSv.bits.toNat else 8191
    let hdrSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 hdrNat⟩
    let hdr32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 hdrNat⟩
    let shl32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 (hdrNat * Spec.flatSpace)⟩
    let out32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 outSv.bits.toNat⟩
    let wordNat := (hdrNat * Spec.flatSpace) ||| outSv.bits.toNat
    let wordSv : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 wordNat⟩
    have hHdrLe : hdrNat ≤ 8191 := by dsimp only [hdrNat]; split <;> omega
    have hOutLtFS : outSv.bits.toNat < Spec.flatSpace := by rw [hFS]; omega
    have hHdrWf : hdrSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change hdrNat < Nat.pow 2 64; rw [hPow64]; omega)
    have hHdr32Wf : hdr32.wf = true := scalar_wf_ofNat_lt (w := .i32) (by change hdrNat < Nat.pow 2 32; rw [hPow32]; omega)
    have hShlLt32 : hdrNat * Spec.flatSpace < Nat.pow 2 32 := by rw [hFS, hPow32]; omega
    have hShl32Wf : shl32.wf = true := scalar_wf_ofNat_lt (w := .i32) (by change _ < Nat.pow 2 32; exact hShlLt32)
    have hOutLt32 : outSv.bits.toNat < Nat.pow 2 32 := by rw [hPow32]; omega
    have hOut32Wf : out32.wf = true := scalar_wf_ofNat_lt (w := .i32) (by change _ < Nat.pow 2 32; exact hOutLt32)
    have hPackEq : wordNat = hdrNat * Spec.flatSpace + outSv.bits.toNat := nat_or_mul_flatSpace hOutLtFS
    have hWordLt32 : wordNat < Nat.pow 2 32 := by rw [hPackEq, hFS, hPow32]; omega
    have hWordWf : wordSv.wf = true := scalar_wf_ofNat_lt (w := .i32) (by change _ < Nat.pow 2 32; exact hWordLt32)
    have hWordEq : wordSv.bits.toNat = wordNat := toNat_bitvec128_of_lt64 (by rw [hPow64]; rw [hPow32] at hWordLt32; omega)
    have hLtTot : evalBinOp .lt (.scalar totSv) (.scalar ⟨.isize, false, BitVec.ofNat 128 8191⟩) =
        .ok (.bool (decide (totSv.bits.toNat < 8191))) := by
      cases totSv with | mk wt st bt =>
      dsimp only at hTotW hTotS hTotWf ⊢; subst hTotW hTotS
      exact evalBinOp_unsigned_lt (w := .isize) hTotWf isize_const_wf_8191
    have hCastHdr32 : evalIntToIntCast (.scalar hdrSv) (.int .i32 false) = .ok (.scalar hdr32) :=
      evalIntToIntCast_unsigned (w1 := .isize) (w2 := .i32) hHdrWf (by
        show hdrSv.bits.toNat < Nat.pow 2 32; dsimp only [hdrSv]
        rw [toNat_bitvec128_of_lt64 (by rw [hPow64]; omega), hPow32]; omega)
    have hShl : evalBinOp .shl (.scalar hdr32) (.scalar ⟨.i32, true, BitVec.ofNat 128 19⟩) = .ok (.scalar shl32) := by
      have hHdr32Nat : hdr32.bits.toNat = hdrNat := toNat_bitvec128_of_lt64 (by rw [hPow64]; omega)
      have h := evalBinOp_u32_shl19 hHdr32Wf (by rw [hHdr32Nat]; exact hShlLt32)
      rw [hHdr32Nat] at h; exact h
    have hCastOut32 : evalIntToIntCast (.scalar outSv) (.int .i32 false) = .ok (.scalar out32) := by
      cases outSv with | mk wo so bo =>
      dsimp only [out32] at hOutW hOutS hOutWf hOutLt32 ⊢; subst hOutW hOutS
      have h := evalIntToIntCast_unsigned (w1 := .isize) (w2 := .i32) hOutWf hOutLt32
      rw [bv128_ofNat_toNat]; exact h
    have hOr : evalBinOp .bitOr (.scalar shl32) (.scalar out32) = .ok (.scalar wordSv) := by
      have hS : shl32.bits.toNat = hdrNat * Spec.flatSpace := toNat_bitvec128_of_lt64 (by rw [hPow64]; rw [hPow32] at hShlLt32; omega)
      have hO : out32.bits.toNat = outSv.bits.toNat := toNat_bitvec128_of_lt64 (by rw [hPow64]; rw [hPow32] at hOutLt32; omega)
      have h := evalBinOp_u32_or hShl32Wf hOut32Wf (by rw [hS]; exact hShlLt32) (by rw [hO]; exact hOutLt32)
      rw [hS, hO] at h; exact h
    have hWordIn3 : Spec.WordInTape m3.allocations v limitSv.bits.toNat newStopSv.bits.toNat wordSv.bits.toNat := by
      rw [hWordEq]
      cases hTb : decide (totSv.bits.toNat < 8191) with
      | true =>
        have hT : totSv.bits.toNat < 8191 := by simpa using hTb
        have hH : hdrNat = totSv.bits.toNat := by dsimp only [hdrNat]; simp [hT]
        rw [show wordNat = (totSv.bits.toNat * Spec.flatSpace) ||| outSv.bits.toNat by dsimp only [wordNat]; rw [hH]]
        exact wordInTape_of_pack_inline hOutLtFS (by omega) (by rw [hFE]; omega) (by omega)
      | false =>
        have hT : ¬ (totSv.bits.toNat < 8191) := by simpa using hTb
        have hH : hdrNat = Spec.flatEsc := by dsimp only [hdrNat]; rw [hFE]; simp [hT]
        rcases hOutGe4 (by omega) with ⟨hGe4, hRd1⟩
        have hInv1Out : Spec.TapeInv ⟨m1.allocations⟩ v len limitSv.bits.toNat outSv.bits.toNat := by
          rcases hInv1Copy with ⟨hA, _, hC, hD⟩
          exact ⟨hA, by omega, hC, hD⟩
        have hRd3 : Spec.readU32At m3.allocations v (outSv.bits.toNat - 4) = totSv.bits.toNat := by
          have hEq := tapeOnlyAfterStop_readU32At_lt (relOff := outSv.bits.toNat - 4) hInv1Out hInv3 hFr23 (by omega)
          rw [hEq]; exact hRd1
        rw [show wordNat = (Spec.flatEsc * Spec.flatSpace) ||| outSv.bits.toNat by dsimp only [wordNat]; rw [hH]]
        exact wordInTape_of_pack_cold hOutLtFS (by omega) hGe4 hRd3 (by omega)
    have hDecWord3 : Spec.decodeTapeWord m3.allocations v wordSv.bits.toNat =
        Spec.readTapeSlice m1.allocations v pxSv.bits.toNat mxSv.bits.toNat ++
        Spec.readTapeSlice m1.allocations v pySv.bits.toNat nySv.bits.toNat := by
      rw [← hSlice3]
      unfold Spec.decodeTapeWord
      have ⟨hDiv, hMod⟩ := packed_word_div_mod (hdr := hdrNat) hOutLtFS
      split
      · rename_i hW0
        rw [hWordEq, hPackEq] at hW0
        have hH0 : hdrNat = 0 :=
          (Nat.mul_eq_zero.mp (Nat.add_eq_zero_iff.mp hW0).1).resolve_right (by rw [hFS]; intro h; cases h)
        have hTot0 : totSv.bits.toNat = 0 := by
          dsimp only [hdrNat] at hH0
          split at hH0
          · exact hH0
          · cases hH0
        rw [hTot0]
        unfold Spec.readTapeSlice; cases v.allocId with | none => rfl | some aid' => dsimp only; cases findAllocation aid' m3.allocations with | none => rfl | some a' => rfl
      · dsimp only
        rw [hWordEq, hDiv, hMod]
        cases hTb : decide (totSv.bits.toNat < 8191) with
        | true =>
          have hT : totSv.bits.toNat < 8191 := by simpa using hTb
          have hH : hdrNat = totSv.bits.toNat := by dsimp only [hdrNat]; simp [hT]
          rw [hH, ite_eq_left (by rw [hFE]; exact hT)]
        | false =>
          have hT : ¬ (totSv.bits.toNat < 8191) := by simpa using hTb
          have hH : hdrNat = Spec.flatEsc := by dsimp only [hdrNat]; rw [hFE]; simp [hT]
          rcases hOutGe4 (by omega) with ⟨hGe4, hRd1⟩
          have hRd3 : Spec.readU32At m3.allocations v (outSv.bits.toNat - 4) = totSv.bits.toNat := by
            have hEq := tapeOnlyAfterStop_readU32At_lt (relOff := outSv.bits.toNat - 4) hInv1Out hInv3 hFr23 (by omega)
            rw [hEq]; exact hRd1
          rw [hH, ite_eq_right (Nat.lt_irrefl _), hRd3]
    have hChkRet := checkValV2_ty2 (b := false) (checkValV2_scalar_ok (sv := wordSv) rfl rfl hWordWf) hChkNewStop
    refine ⟨wordSv, m3,
      [.immediate (some (.tuple [.scalar wordSv, .scalar newStopSv, .bool false])),
       .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)),
       .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)),
       .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead],
      rfl, rfl, hWordWf, hInv3, hWordIn3, hFr23, hDecWord3, allocIds_trans hIds2 hIds3, rfl, rfl, hChkRet, ?_⟩
    -- bb20..bb22 (first copy)
    s_dead; s_dead; s_live; s_live; s_live; s_live; s_copy (checkValV2_ptr_mut_u8 hVW)
    s_live; s_copy hChkPx
    s_core hPtrAddPx, (checkValV2_ptr_mut_u8 hVW)
    s_pcast (checkValV2_ptr_shared_u8 hVW); s_dead; s_dead; s_dead
    s_live; s_live; s_copy (checkValV2_ptr_mut_u8 hVW); s_live; s_copy hChkOut
    s_core hPtrAddOut, (checkValV2_ptr_mut_u8 hVW)
    s_dead; s_dead; s_live; s_copy hChkMx
    s_core hCoreCp1, rfl
    -- bb23..bb25 (second copy)
    s_dead; s_dead; s_dead; s_dead
    s_live; s_live; s_live; s_live; s_copy (checkValV2_ptr_mut_u8 hVW); s_live; s_copy hChkPy
    s_core hPtrAddPy, (checkValV2_ptr_mut_u8 hVW)
    s_pcast (checkValV2_ptr_shared_u8 hVW); s_dead; s_dead; s_dead
    s_live; s_live; s_copy (checkValV2_ptr_mut_u8 hVW)
    s_live; s_live; s_copy hChkOut; s_live; s_copy hChkMx
    s_binop hAddOutMx, (checkValV2_scalar_ok (sv := outMxSv) rfl rfl hOutMxWf)
    s_dead; s_dead
    s_core hPtrAddOutMx, (checkValV2_ptr_mut_u8 hVW)
    s_dead; s_dead; s_live; s_copy hChkNy
    s_core hCoreCp2, rfl
    -- bb26..bb30
    s_dead; s_dead; s_dead; s_dead
    s_live; s_live; s_live; s_copy hChkTot
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_8191]; rfl) hLtTot); exact (checkValV2_bool _); rfl; rfl; rfl
    have hTail29 : SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 11 29 0
          [.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)),
           .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)),
           .immediate (some (.scalar wy)), .immediate (some (.scalar pxSv)),
           .dead, .dead, .immediate (some (.scalar mxSv)), .dead, .dead,
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
           .immediate (some (.scalar pySv)), .dead, .dead, .immediate (some (.scalar nySv)),
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
           .immediate (some (.scalar totSv)), .dead, .dead,
           .immediate (some (.scalar prefSv)), .dead, .dead,
           .immediate (some (.scalar newStopSv)),
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .immediate none, .dead,
           .immediate (some (.scalar outSv)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead,
           .immediate (some (.scalar hdrSv)), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m3)
        (stackStateV2 ({ frameV2 11 30 0
          [.immediate (some (.tuple [.scalar wordSv, .scalar newStopSv, .bool false])),
           .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)),
           .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)),
           .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m3) := by
      s_dead; s_live; s_live; s_live; s_live
      s_copy (checkValV2_scalar_ok (sv := hdrSv) rfl rfl hHdrWf)
      s_cast hCastHdr32, (checkValV2_scalar_ok (sv := hdr32) rfl rfl hHdr32Wf)
      s_dead
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_19]; rfl) hShl); exact (checkValV2_scalar_ok (sv := shl32) rfl rfl hShl32Wf); rfl; rfl; rfl
      s_dead; s_live; s_live; s_copy hChkOut
      s_cast hCastOut32, (checkValV2_scalar_ok (sv := out32) rfl rfl hOut32Wf)
      s_dead
      s_binop hOr, (checkValV2_scalar_ok (sv := wordSv) rfl rfl hWordWf)
      s_dead; s_dead; s_live; s_copy hChkNewStop
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct rfl rfl rfl hChkRet); exact hChkRet; rfl; rfl; rfl
      s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead
      s_goto; exact .refl _
    cases hHBr : decide (totSv.bits.toNat < 8191) with
    | true =>
      have hHdrEq : hdrSv = totSv := by
        have hT : totSv.bits.toNat < 8191 := by simpa using hHBr
        cases totSv with | mk wt st bt =>
        dsimp only at hTotW hTotS hT; subst hTotW hTotS
        dsimp only [hdrSv, hdrNat]; simp [hT, bv128_ofNat_toNat]
      apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
      s_dead; s_copy hChkTot
      s_goto; rw [hHdrEq] at hTail29; exact hTail29
    | false =>
      have hHdrEq : hdrSv = ⟨.isize, false, BitVec.ofNat 128 8191⟩ := by
        have hT : ¬ (totSv.bits.toNat < 8191) := by simpa using hHBr
        dsimp only [hdrSv, hdrNat]; simp [hT]
      apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
      s_dead; s_copy checkValV2_isize_8191
      s_goto; rw [hHdrEq] at hTail29; exact hTail29

theorem put_cold_write_and_copy {entryId : DefId} {callers : List FrameState}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    {cm : CallerMemory} {m : MemoryState}
    {v : PtrVal} {limitSv stopSv wx wy pxSv mxSv pySv nySv : ScalarVal} {len : Nat}
    (hVW : v.width = .isize)
    (hLimW : limitSv.width = .isize) (hLimS : limitSv.signed = false) (hLimWf : limitSv.wf = true)
    (hStopW : stopSv.width = .isize) (hStopS : stopSv.signed = false) (hStopWf : stopSv.wf = true)
    (hPxW : pxSv.width = .isize) (hPxS : pxSv.signed = false) (hPxWf : pxSv.wf = true)
    (hMxW : mxSv.width = .isize) (hMxS : mxSv.signed = false) (hMxWf : mxSv.wf = true)
    (hPyW : pySv.width = .isize) (hPyS : pySv.signed = false) (hPyWf : pySv.wf = true)
    (hNyW : nySv.width = .isize) (hNyS : nySv.signed = false) (hNyWf : nySv.wf = true)
    (hBound64 : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hLimLt : limitSv.bits.toNat < Spec.flatSpace)
    (hInv : Spec.TapeInv ⟨m.allocations⟩ v len limitSv.bits.toNat stopSv.bits.toNat)
    (hPxIn : pxSv.bits.toNat + mxSv.bits.toNat ≤ stopSv.bits.toNat)
    (hPyIn : pySv.bits.toNat + nySv.bits.toNat ≤ stopSv.bits.toNat) :
    ∃ (wordSv stopSv' : ScalarVal) (failed : Bool) (m' : MemoryState) (retLocals : List LocalSlot),
      wordSv.width = .i32 ∧ wordSv.signed = false ∧ wordSv.wf = true ∧
      stopSv'.width = .isize ∧ stopSv'.signed = false ∧ stopSv'.wf = true ∧
      stopSv.bits.toNat ≤ stopSv'.bits.toNat ∧
      Spec.TapeInv ⟨m'.allocations⟩ v len limitSv.bits.toNat stopSv'.bits.toNat ∧
      Spec.WordInTape m'.allocations v limitSv.bits.toNat stopSv'.bits.toNat wordSv.bits.toNat ∧
      Spec.TapeOnlyAfterStop m.allocations m'.allocations v stopSv.bits.toNat ∧
      (failed = false →
        Spec.decodeTapeWord m'.allocations v wordSv.bits.toNat =
          Spec.readTapeSlice m.allocations v pxSv.bits.toNat mxSv.bits.toNat ++
          Spec.readTapeSlice m.allocations v pySv.bits.toNat nySv.bits.toNat) ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Trusted.MirSemantics.getElem? retLocals 0 =
        some (.immediate (some (.tuple [.scalar wordSv, .scalar stopSv', .bool failed]))) ∧
      deallocateFrameLocalsV2 m' retLocals = .ok m' ∧
      checkValV2 (.tuple [.scalar wordSv, .scalar stopSv', .bool failed]) Captured.ty_2 = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 11 10 0
          ([.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)), .immediate (some (.scalar wy)), .immediate (some (.scalar pxSv)), .dead, .dead, .immediate (some (.scalar mxSv)), .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .immediate (some (.scalar pySv)), .dead, .dead, .immediate (some (.scalar nySv)), .dead, .dead, .immediate (some .unit), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead])
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2 ({ frameV2 11 30 0 retLocals
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m') := by
  have hInvCopy := hInv
  rcases hInv with ⟨hLim, hStopLe, hLen, hRest⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, _, hBnd, _, _⟩
    have hLenGe : v.offsetBytes.toNat + len ≤ a.bytes.length := Nat.le_of_ble_eq_true hBnd
    have hFS : Spec.flatSpace = 524288 := rfl
    have hFE : Spec.flatEsc = 8191 := rfl
    have hPow32 : Nat.pow 2 32 = 4294967296 := rfl
    have hPow64 : Nat.pow 2 64 = 18446744073709551616 := rfl
    have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
    have hStopLtFS : stopSv.bits.toNat < 524288 := by rw [hFS] at hLimLt; omega
    let totNat := mxSv.bits.toNat + nySv.bits.toNat
    have hTotLt64 : totNat < Nat.pow 2 64 := by dsimp only [totNat]; rw [hPow64]; omega
    let totSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 totNat⟩
    have hTotNat : totSv.bits.toNat = totNat := toNat_bitvec128_of_lt64 hTotLt64
    have hTotWf : totSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change totNat < Nat.pow 2 64; exact hTotLt64)
    have hAddTot : evalBinOp .add (.scalar mxSv) (.scalar nySv) = .ok (.scalar totSv) := by
      cases mxSv with | mk w1 s1 b1 => cases nySv with | mk w2 s2 b2 =>
      dsimp only [totSv, totNat] at hMxW hMxS hMxWf hNyW hNyS hNyWf hTotLt64 ⊢
      subst hMxW hMxS hNyW hNyS
      exact evalBinOp_usize_add hMxWf hNyWf hTotLt64
    have hGeTot : evalBinOp .ge (.scalar totSv) (.scalar ⟨.isize, false, BitVec.ofNat 128 8191⟩) =
        .ok (.bool (decide (totSv.bits.toNat ≥ 8191))) :=
      evalBinOp_unsigned_ge (w := .isize) hTotWf isize_const_wf_8191
    let prefNat : Nat := if totNat ≥ 8191 then 4 else 0
    let prefSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 prefNat⟩
    have hPrefNat : prefSv.bits.toNat = prefNat := toNat_bitvec128_of_lt64 (by dsimp only [prefNat]; rw [hPow64]; split <;> omega)
    have hPrefWf : prefSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change prefNat < Nat.pow 2 64; dsimp only [prefNat]; rw [hPow64]; split <;> omega)
    have hPrefLe4 : prefNat ≤ 4 := by dsimp only [prefNat]; split <;> omega
    let stNat := stopSv.bits.toNat + totNat
    let newStopNat := stNat + prefNat
    have hStLt64 : stNat < Nat.pow 2 64 := by dsimp only [stNat, totNat]; rw [hPow64]; omega
    have hNewStopLt64 : newStopNat < Nat.pow 2 64 := by dsimp only [newStopNat, stNat, totNat]; rw [hPow64]; omega
    let stSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 stNat⟩
    let newStopSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 newStopNat⟩
    have hStNat : stSv.bits.toNat = stNat := toNat_bitvec128_of_lt64 hStLt64
    have hStWf : stSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change stNat < Nat.pow 2 64; exact hStLt64)
    have hNewStopNat : newStopSv.bits.toNat = newStopNat := toNat_bitvec128_of_lt64 hNewStopLt64
    have hNewStopWf : newStopSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change newStopNat < Nat.pow 2 64; exact hNewStopLt64)
    have hAddSt : evalBinOp .add (.scalar stopSv) (.scalar totSv) = .ok (.scalar stSv) := by
      cases stopSv with | mk ws ss bs =>
      dsimp only [stSv, stNat] at hStopW hStopS hStopWf hStLt64 ⊢
      subst hStopW hStopS
      have h := evalBinOp_usize_add hStopWf hTotWf (by rw [hTotNat]; exact hStLt64)
      rw [hTotNat] at h; exact h
    have hAddNewStop : evalBinOp .add (.scalar stSv) (.scalar prefSv) = .ok (.scalar newStopSv) := by
      have h := evalBinOp_usize_add hStWf hPrefWf (by rw [hStNat, hPrefNat]; exact hNewStopLt64)
      rw [hStNat, hPrefNat] at h; exact h
    have hGtLim : evalBinOp .gt (.scalar newStopSv) (.scalar limitSv) =
        .ok (.bool (decide (newStopSv.bits.toNat > limitSv.bits.toNat))) := by
      cases limitSv with | mk wl sl bl =>
      dsimp only at hLimW hLimS hLimWf ⊢; subst hLimW hLimS
      exact evalBinOp_unsigned_gt (w := .isize) hNewStopWf hLimWf
    -- Step bb10 -> bb13 (prefix selection)
    have hChkLim := checkValV2_scalar_ok hLimW hLimS hLimWf
    have hChkStop := checkValV2_scalar_ok hStopW hStopS hStopWf
    have hChkPx := checkValV2_scalar_ok hPxW hPxS hPxWf
    have hChkMx := checkValV2_scalar_ok hMxW hMxS hMxWf
    have hChkPy := checkValV2_scalar_ok hPyW hPyS hPyWf
    have hChkNy := checkValV2_scalar_ok hNyW hNyS hNyWf
    have hChkTot := checkValV2_scalar_ok (sv := totSv) rfl rfl hTotWf
    have hChkPref := checkValV2_scalar_ok (sv := prefSv) rfl rfl hPrefWf
    have hChkSt := checkValV2_scalar_ok (sv := stSv) rfl rfl hStWf
    have hChkNewStop := checkValV2_scalar_ok (sv := newStopSv) rfl rfl hNewStopWf
    have hT10_13 : SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 11 10 0
          ([.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)), .immediate (some (.scalar wy)), .immediate (some (.scalar pxSv)), .dead, .dead, .immediate (some (.scalar mxSv)), .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .immediate (some (.scalar pySv)), .dead, .dead, .immediate (some (.scalar nySv)), .dead, .dead, .immediate (some .unit), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead])
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2 ({ frameV2 11 13 0
          ([.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)), .immediate (some (.scalar wy)), .immediate (some (.scalar pxSv)), .dead, .dead, .immediate (some (.scalar mxSv)), .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .immediate (some (.scalar pySv)), .dead, .dead, .immediate (some (.scalar nySv)), .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .immediate (some (.scalar totSv)), .dead, .dead, .immediate (some (.scalar prefSv)), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead])
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m) := by
      s_dead; s_dead
      s_live; s_live; s_copy hChkMx; s_live; s_copy hChkNy
      s_binop hAddTot, hChkTot
      s_dead; s_dead
      s_live; s_live; s_live; s_copy hChkTot
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_8191]; rfl) hGeTot); exact (checkValV2_bool _); rfl; rfl; rfl
      cases hPBr : decide (totSv.bits.toNat ≥ 8191) with
      | false =>
        have hPN0 : prefNat = 0 := by
          dsimp only [prefNat]; rw [hTotNat] at hPBr
          simp only [decide_eq_false_iff_not, ge_iff_le] at hPBr; simp [hPBr]
        apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
        s_dead
        have hPfEq : prefSv = ⟨.isize, false, BitVec.ofNat 128 0⟩ := by dsimp only [prefSv]; rw [hPN0]
        rw [hPfEq]
        s_copy checkValV2_isize_0
        s_goto; exact .refl _
      | true =>
        have hPN4 : prefNat = 4 := by
          dsimp only [prefNat]; rw [hTotNat] at hPBr
          simp only [decide_eq_true_eq, ge_iff_le] at hPBr; simp [hPBr]
        apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
        s_dead
        have hPfEq : prefSv = ⟨.isize, false, BitVec.ofNat 128 4⟩ := by dsimp only [prefSv]; rw [hPN4]
        rw [hPfEq]
        s_copy checkValV2_isize_4
        s_goto; exact .refl _
    -- Now branch on new_stop > limit (bb13)
    cases hOvf : decide (newStopSv.bits.toNat > limitSv.bits.toNat) with
    | true =>
      rw [hOvf] at hGtLim
      let z32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 0⟩
      have hWord0 : Spec.WordInTape m.allocations v limitSv.bits.toNat stopSv.bits.toNat z32.bits.toNat :=
        .inl rfl
      have hChkRet := checkValV2_ty2 (b := true) checkValV2_u32_0 hChkStop
      refine ⟨z32, stopSv, true, m,
        [.immediate (some (.tuple [.scalar z32, .scalar stopSv, .bool true])),
         .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)),
         .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)),
         .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead], rfl, rfl, u32_const_wf_0, hStopW, hStopS, hStopWf,
        Nat.le_refl _, hInvCopy, hWord0, tapeOnlyAfterStop_refl _ _ _, (fun h => by cases h),
        fun _ hm => mem_allocIdsOf hm, rfl, rfl, hChkRet, hT10_13.trans ?_⟩
      -- bb13 -> bb14 -> bb30
      s_dead; s_live; s_live; s_live; s_copy hChkStop; s_live; s_copy hChkTot
      s_binop hAddSt, hChkSt; s_dead; s_dead
      s_live; s_copy hChkPref; s_binop hAddNewStop, hChkNewStop; s_dead; s_dead
      s_live; s_live; s_live; s_copy hChkNewStop; s_live; s_copy hChkLim
      s_binop hGtLim, (checkValV2_bool true)
      apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
      -- bb14
      s_dead; s_dead; s_live; s_copy hChkStop
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct
        (typedVals := [(.int .i32 false, .scalar z32), (.int .isize false, .scalar stopSv), (.bool, .bool true)])
        rfl (by dsimp only [z32]; rw [← truncateBits_u32_0]; rfl) rfl hChkRet); exact hChkRet; rfl; rfl; rfl
      s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead
      s_goto; exact .refl _
    | false =>
      rw [hOvf] at hGtLim
      have hNewStopLe : newStopNat ≤ limitSv.bits.toNat := by
        rw [hNewStopNat] at hOvf; simp only [decide_eq_false_iff_not, gt_iff_lt, Nat.not_lt] at hOvf; omega
      let outNat := stopSv.bits.toNat + prefNat
      have hOutLt64 : outNat < Nat.pow 2 64 := by dsimp only [outNat]; rw [hPow64]; omega
      let outSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 outNat⟩
      have hOutNat : outSv.bits.toNat = outNat := toNat_bitvec128_of_lt64 hOutLt64
      have hOutWf : outSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change outNat < Nat.pow 2 64; exact hOutLt64)
      have hChkOut := checkValV2_scalar_ok (sv := outSv) rfl rfl hOutWf
      have hAddOut : evalBinOp .add (.scalar stopSv) (.scalar prefSv) = .ok (.scalar outSv) := by
        cases stopSv with | mk ws ss bs =>
        dsimp only [outSv, outNat] at hStopW hStopS hStopWf hOutLt64 ⊢; subst hStopW hStopS
        have h := evalBinOp_usize_add hStopWf hPrefWf (by rw [hPrefNat]; exact hOutLt64)
        rw [hPrefNat] at h; exact h
      have hPrefNe0 : evalBinOp .ne (.scalar prefSv) (.scalar ⟨.isize, false, BitVec.ofNat 128 0⟩) =
          .ok (.bool (decide (prefSv.bits.toNat ≠ 0))) :=
        evalBinOp_unsigned_ne (w := .isize) hPrefWf isize_const_wf_0
      -- Step bb13 -> bb15 -> bb20 (optional 4-byte prefix write)
      have hPrefixStage : ∃ m1 : MemoryState,
          (∀ alloc, alloc ∈ m1.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
          Spec.TapeInv ⟨m1.allocations⟩ v len limitSv.bits.toNat stopSv.bits.toNat ∧
          Spec.TapeOnlyAfterStop m.allocations m1.allocations v stopSv.bits.toNat ∧
          (totNat ≥ 8191 → Spec.readU32At m1.allocations v (outNat - 4) = totNat) ∧
          SafeTraceTo (prog entryId) Spec.safetyPre
            (stackStateV2 ({ frameV2 11 13 0
              ([.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)), .immediate (some (.scalar wy)), .immediate (some (.scalar pxSv)), .dead, .dead, .immediate (some (.scalar mxSv)), .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .immediate (some (.scalar pySv)), .dead, .dead, .immediate (some (.scalar nySv)), .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .immediate (some (.scalar totSv)), .dead, .dead, .immediate (some (.scalar prefSv)), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead])
              with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
            (stackStateV2 ({ frameV2 11 20 0
              ([.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)), .immediate (some (.scalar wy)), .immediate (some (.scalar pxSv)), .dead, .dead, .immediate (some (.scalar mxSv)), .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .immediate (some (.scalar pySv)), .dead, .dead, .immediate (some (.scalar nySv)), .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .immediate (some (.scalar totSv)), .dead, .dead, .immediate (some (.scalar prefSv)), .dead, .dead, .immediate (some (.scalar newStopSv)), .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .immediate none, .dead, .immediate (some (.scalar outSv)), .dead, .dead, .immediate (some .unit), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead])
              with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m1) := by
        cases hPN : decide (prefSv.bits.toNat ≠ 0) with
        | false =>
          rw [hPN] at hPrefNe0
          have hTotLt8191 : ¬ (totNat ≥ 8191) := by
            rw [hPrefNat] at hPN; dsimp only [prefNat] at hPN
            intro hGe; simp [hGe] at hPN
          refine ⟨m, fun _ hm => mem_allocIdsOf hm, hInvCopy, tapeOnlyAfterStop_refl _ _ _,
            fun hGe => False.elim (hTotLt8191 hGe), ?_⟩
          s_dead; s_live; s_live; s_live; s_copy hChkStop; s_live; s_copy hChkTot
          s_binop hAddSt, hChkSt; s_dead; s_dead
          s_live; s_copy hChkPref; s_binop hAddNewStop, hChkNewStop; s_dead; s_dead
          s_live; s_live; s_live; s_copy hChkNewStop; s_live; s_copy hChkLim
          s_binop hGtLim, (checkValV2_bool false)
          apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
          -- bb15
          s_dead; s_dead; s_copy rfl; s_dead; s_dead
          s_live; s_live; s_copy hChkStop; s_live; s_copy hChkPref
          s_binop hAddOut, hChkOut; s_dead; s_dead
          s_live; s_live; s_live; s_copy hChkPref
          apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_0]; rfl) hPrefNe0); exact (checkValV2_bool false); rfl; rfl; rfl
          apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
          -- bb17
          s_dead; s_copy rfl; s_goto; exact .refl _
        | true =>
          rw [hPN] at hPrefNe0
          have hPrefEq4 : prefNat = 4 := by
            rw [hPrefNat] at hPN; dsimp only [prefNat] at hPN ⊢
            split at hPN <;> simp_all
          have hOutM4 : outNat - 4 = stopSv.bits.toNat := by dsimp only [outNat]; omega
          have hSub4 : evalBinOp .sub (.scalar outSv) (.scalar ⟨.isize, false, BitVec.ofNat 128 4⟩) =
              .ok (.scalar ⟨.isize, false, BitVec.ofNat 128 (outNat - 4)⟩) := by
            have h := evalBinOp_usize_sub hOutWf isize_const_wf_4 (by rw [hOutNat, show (BitVec.ofNat 128 4).toNat = 4 from rfl]; dsimp only [outNat]; omega)
              (by rw [hOutNat]; exact hOutLt64)
            rw [hOutNat] at h; exact h
          let outm4 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (outNat - 4)⟩
          have hOutm4Nat : outm4.bits.toNat = outNat - 4 :=
            toNat_bitvec128_of_lt64 (by rw [hPow64]; omega)
          have hOutm4Wf : outm4.wf = true :=
            scalar_wf_ofNat_lt (w := .isize) (by change _ < Nat.pow 2 64; rw [hPow64]; omega)
          have hPtrAdd := execCoreCall_ptrAdd_ok (w := .i8) (lay := ⟨1, 0⟩) (m := m) (p := v)
            (aid := aid) (a := a) (countSv := outm4)
            rfl hAid hFind hLive
            (by dsimp only; rw [hOutm4Nat, hIsizeMax]; omega)
            (by dsimp only; rw [hOutm4Nat]; omega)
          have hPtrEq : ({ v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + outm4.bits.toNat * 1) } : PtrVal) =
              { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + (outNat - 4)) } := by
            rw [hOutm4Nat, Nat.mul_one]
          rw [hPtrEq] at hPtrAdd
          have hTotLt32 : totNat < Nat.pow 2 32 := by rw [hPow32]; rw [hFS] at hLimLt; dsimp only [newStopNat, stNat] at hNewStopLe; omega
          let tot32 : ScalarVal := ⟨.i32, false, totSv.bits⟩
          have hTot32Wf : tot32.wf = true := by
            show (truncateBits .i32 totSv.bits == totSv.bits) = true
            have hEq := truncateBits_ofNat_of_lt .i32 (n := totSv.bits.toNat) (by
              show totSv.bits.toNat < Nat.pow 2 32; rw [hTotNat]; exact hTotLt32)
            rw [bv128_ofNat_toNat] at hEq; rw [hEq]; exact beq_self_eq_true _
          have hCastTot32 : evalIntToIntCast (.scalar totSv) (.int .i32 false) = .ok (.scalar tot32) :=
            evalIntToIntCast_unsigned (w1 := .isize) (w2 := .i32) hTotWf (by
              show totSv.bits.toNat < Nat.pow 2 32; rw [hTotNat]; exact hTotLt32)
          have hChkTot32 := checkValV2_scalar_ok (sv := tot32) rfl rfl hTot32Wf
          rcases tape_write_u32_preserves (relOff := outNat - 4) (sv := tot32)
              hVW hBound64 hInvCopy (by dsimp only [outNat, newStopNat, stNat] at hNewStopLe ⊢; omega)
              rfl rfl hTot32Wf with ⟨m1, hCoreWr, hIds1, hInv1, hFr1, hRd1⟩
          refine ⟨m1, hIds1, hInv1, by rw [hOutM4] at hFr1; exact hFr1,
            fun _ => by rw [hRd1]; exact hTotNat, ?_⟩
          s_dead; s_live; s_live; s_live; s_copy hChkStop; s_live; s_copy hChkTot
          s_binop hAddSt, hChkSt; s_dead; s_dead
          s_live; s_copy hChkPref; s_binop hAddNewStop, hChkNewStop; s_dead; s_dead
          s_live; s_live; s_live; s_copy hChkNewStop; s_live; s_copy hChkLim
          s_binop hGtLim, (checkValV2_bool false)
          apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
          -- bb15
          s_dead; s_dead; s_copy rfl; s_dead; s_dead
          s_live; s_live; s_copy hChkStop; s_live; s_copy hChkPref
          s_binop hAddOut, hChkOut; s_dead; s_dead
          s_live; s_live; s_live; s_copy hChkPref
          apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_0]; rfl) hPrefNe0); exact (checkValV2_bool true); rfl; rfl; rfl
          apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
          -- bb16
          s_dead; s_live; s_live; s_live; s_live; s_copy (checkValV2_ptr_mut_u8 hVW)
          s_live; s_live; s_copy hChkOut
          apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_4]; rfl) hSub4); exact (checkValV2_scalar_ok (sv := outm4) rfl rfl hOutm4Wf); rfl; rfl; rfl
          s_dead
          s_core hPtrAdd, (checkValV2_ptr_mut_u8 hVW)
          -- bb18
          s_dead; s_dead
          s_pcast (checkValV2_ptr_mut_u32 hVW)
          s_dead; s_live; s_live; s_copy hChkTot
          s_cast hCastTot32, hChkTot32; s_dead
          s_core hCoreWr, rfl
          -- bb19
          s_dead; s_dead; s_dead; s_copy rfl; s_goto; exact .refl _
      rcases hPrefixStage with ⟨m1, hIds1, hInv1, hFr1, hRd1, hT13_20⟩
      rcases put_cold_copy_and_pack (entryId := entryId) (callers := callers)
          (retDst? := retDst?) (retTarget? := retTarget?) (cm := cm) (m1 := m1)
          (limitSv := limitSv) (stopSv := stopSv) (wx := wx) (wy := wy)
          (prefSv := prefSv) (newStopSv := newStopSv) (outSv := outSv)
          hVW hPxW hPxS hPxWf hMxW hMxS hMxWf hPyW hPyS hPyWf hNyW hNyS hNyWf
          rfl rfl hTotWf rfl rfl hNewStopWf rfl rfl hOutWf
          hBound64 hLimLt hInv1 hPxIn hPyIn hTotNat (by rw [hOutNat]; dsimp only [outNat]; omega)
          (fun hGe => ⟨by rw [hOutNat]; rw [hTotNat] at hGe; dsimp only [outNat, prefNat]; simp [hGe],
            by rw [hOutNat, hTotNat]; rw [hTotNat] at hGe; exact hRd1 hGe⟩)
          (by rw [hNewStopNat, hOutNat, hTotNat]; dsimp only [newStopNat, stNat, outNat]; omega)
          (by rw [hNewStopNat]; exact hNewStopLe) with
        ⟨wordSv, m3, retLocals, hWW, hWS, hWWf, hInv3, hWIn3, hFr23, hDecWord3, hIds23, hSlot, hDealloc, hChkRet, hT20_30⟩
      have hInv1Out : Spec.TapeInv ⟨m1.allocations⟩ v len limitSv.bits.toNat outSv.bits.toNat := by
        rcases hInv1 with ⟨hA, _, hC, hD⟩
        exact ⟨hA, by rw [hOutNat]; dsimp only [outNat, newStopNat, stNat] at hNewStopLe ⊢; omega, hC, hD⟩
      have hFrAll : Spec.TapeOnlyAfterStop m.allocations m3.allocations v stopSv.bits.toNat :=
        tapeOnlyAfterStop_trans hInv1Out (by rw [hOutNat]; dsimp only [outNat]; omega) hFr1 hFr23
      have hDecAll : false = false →
          Spec.decodeTapeWord m3.allocations v wordSv.bits.toNat =
            Spec.readTapeSlice m.allocations v pxSv.bits.toNat mxSv.bits.toNat ++
            Spec.readTapeSlice m.allocations v pySv.bits.toNat nySv.bits.toNat := by
        intro _
        rw [hDecWord3,
          tapeOnlyAfterStop_preserves_readTapeSlice hInvCopy hInv1 hFr1 hPxIn,
          tapeOnlyAfterStop_preserves_readTapeSlice hInvCopy hInv1 hFr1 hPyIn]
      exact ⟨wordSv, newStopSv, false, m3, retLocals, hWW, hWS, hWWf, rfl, rfl, hNewStopWf,
        by rw [hNewStopNat]; dsimp only [newStopNat, stNat]; omega,
        hInv3, hWIn3, hFrAll, hDecAll, allocIds_trans hIds1 hIds23, hSlot, hDealloc, hChkRet,
        (hT10_13.trans hT13_20).trans hT20_30⟩

/-- Stack-polymorphic execution theorem for `put_cold_raw` (`body_11`). -/
theorem put_cold_raw_exec {entryId : DefId} {callers : List FrameState}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    {cm : CallerMemory} {m : MemoryState}
    {v : PtrVal} {limitSv stopSv wx wy : ScalarVal} {len : Nat}
    (hVW : v.width = .isize)
    (hLimW : limitSv.width = .isize) (hLimS : limitSv.signed = false) (hLimWf : limitSv.wf = true)
    (hStopW : stopSv.width = .isize) (hStopS : stopSv.signed = false) (hStopWf : stopSv.wf = true)
    (hWxW : wx.width = .i32) (hWxS : wx.signed = false) (hWxWf : wx.wf = true)
    (hWyW : wy.width = .i32) (hWyS : wy.signed = false) (hWyWf : wy.wf = true)
    (hBound64 : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hLimLt : limitSv.bits.toNat < Spec.flatSpace)
    (hInv : Spec.TapeInv ⟨m.allocations⟩ v len limitSv.bits.toNat stopSv.bits.toNat)
    (hWxIn : Spec.WordInTape m.allocations v limitSv.bits.toNat stopSv.bits.toNat wx.bits.toNat)
    (hWyIn : Spec.WordInTape m.allocations v limitSv.bits.toNat stopSv.bits.toNat wy.bits.toNat) :
    ∃ (wordSv stopSv' : ScalarVal) (failed : Bool) (m' : MemoryState) (retLocals : List LocalSlot),
      wordSv.width = .i32 ∧ wordSv.signed = false ∧ wordSv.wf = true ∧
      stopSv'.width = .isize ∧ stopSv'.signed = false ∧ stopSv'.wf = true ∧
      stopSv.bits.toNat ≤ stopSv'.bits.toNat ∧
      Spec.TapeInv ⟨m'.allocations⟩ v len limitSv.bits.toNat stopSv'.bits.toNat ∧
      Spec.WordInTape m'.allocations v limitSv.bits.toNat stopSv'.bits.toNat wordSv.bits.toNat ∧
      Spec.TapeOnlyAfterStop m.allocations m'.allocations v stopSv.bits.toNat ∧
      (wx.bits.toNat ≠ 0 → wy.bits.toNat ≠ 0 → failed = false →
        Spec.decodeTapeWord m'.allocations v wordSv.bits.toNat =
          Spec.decodeTapeWord m.allocations v wx.bits.toNat ++
          Spec.decodeTapeWord m.allocations v wy.bits.toNat) ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Trusted.MirSemantics.getElem? retLocals 0 =
        some (.immediate (some (.tuple [.scalar wordSv, .scalar stopSv', .bool failed]))) ∧
      deallocateFrameLocalsV2 m' retLocals = .ok m' ∧
      checkValV2 (.tuple [.scalar wordSv, .scalar stopSv', .bool failed]) Captured.ty_2 = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 11 0 0 (initLocalsLoop Captured.body_11
          [.ptr v, .scalar limitSv, .scalar stopSv, .scalar wx, .scalar wy] 0 Captured.body_11.locals)
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2 ({ frameV2 11 30 0 retLocals
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m') := by
  rcases put_cold_decode_x (entryId := entryId) (callers := callers)
      (retDst? := retDst?) (retTarget? := retTarget?) (cm := cm)
      hVW hWxW hWxS hWxWf hBound64 hInv hWxIn with
    ⟨pxSv, mxSv, hPxW, hPxS, hPxWf, hMxW, hMxS, hMxWf, _, hPxIn, hDecX, hTx⟩
  rcases put_cold_decode_y (entryId := entryId) (callers := callers)
      (retDst? := retDst?) (retTarget? := retTarget?) (cm := cm)
      (pxSv := pxSv) (mxSv := mxSv) hVW hWyW hWyS hWyWf hBound64 hInv hWyIn with
    ⟨pySv, nySv, hPyW, hPyS, hPyWf, hNyW, hNyS, hNyWf, _, hPyIn, hDecY, hTy⟩
  rcases put_cold_write_and_copy (entryId := entryId) (callers := callers)
      (retDst? := retDst?) (retTarget? := retTarget?) (cm := cm)
      hVW hLimW hLimS hLimWf hStopW hStopS hStopWf
      hPxW hPxS hPxWf hMxW hMxS hMxWf hPyW hPyS hPyWf hNyW hNyS hNyWf
      hBound64 hLimLt hInv hPxIn hPyIn with
    ⟨wordSv, stopSv', failed, m', retLocals, hWW, hWS, hWWf, hSW, hSS, hSWf,
     hMon, hInv', hWIn', hFr, hDecW, hIds, hSlot, hDealloc, hChk, hTw⟩
  exact ⟨wordSv, stopSv', failed, m', retLocals, hWW, hWS, hWWf, hSW, hSS, hSWf,
    hMon, hInv', hWIn', hFr,
    fun hWxNe hWyNe hF => by rw [hDecW hF, hDecX hWxNe, hDecY hWyNe],
    hIds, hSlot, hDealloc, hChk, (hTx.trans hTy).trans hTw⟩

theorem findAllocation_extractCallerAllocations_none (m : MemoryState) (aid : AllocId) :
    ∀ (xs : List Allocation),
      findAllocation aid xs = none →
      findAllocation aid (extractCallerAllocations m xs) = none
  | [], _ => rfl
  | x :: rest, hFind => by
    unfold findAllocation at hFind
    let y : Allocation := (findAllocation x.allocId m.allocations).getD x
    have hYid : y.allocId = x.allocId := by
      dsimp only [y]
      cases hX : findAllocation x.allocId m.allocations with
      | none => rfl
      | some z => exact findAllocation_allocId_eq hX
    change (if Nat.beq y.allocId aid then some y
      else findAllocation aid (extractCallerAllocations m rest)) = none
    rw [hYid]
    cases hEq : Nat.beq x.allocId aid with
    | true => rw [hEq] at hFind; cases hFind
    | false =>
      rw [hEq] at hFind
      exact findAllocation_extractCallerAllocations_none m aid rest hFind

theorem findAllocation_extractCaller_eq_of_eq {cm : CallerMemory} {m : MemoryState} {aid : AllocId}
    (hEq : findAllocation aid m.allocations = findAllocation aid cm.allocations) :
    findAllocation aid (extractCallerMemory cm m).allocations = findAllocation aid cm.allocations := by
  cases hC : findAllocation aid cm.allocations with
  | none =>
    exact findAllocation_extractCallerAllocations_none m aid cm.allocations hC
  | some a =>
    rw [hC] at hEq
    exact findAllocation_extractCallerAllocations m aid cm.allocations a a hC hEq

theorem wordInTape_extractCaller {cm : CallerMemory} {m : MemoryState}
    {v : PtrVal} {len limit stop stop' word : Nat}
    (hOld : Spec.TapeInv cm v len limit stop)
    (hNew : Spec.TapeInv ⟨m.allocations⟩ v len limit stop')
    (hW : Spec.WordInTape m.allocations v limit stop' word) :
    Spec.WordInTape (extractCallerMemory cm m).allocations v limit stop' word := by
  rcases hOld with ⟨_, _, _, hOldR⟩
  rcases hNew with ⟨_, _, _, hNewR⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hNewR; exact False.elim hNewR
  | some aid =>
    rw [hAid] at hOldR hNewR
    rcases hOldR with ⟨aOld, hFindOld, _⟩
    rcases hNewR with ⟨aNew, hFindNew, _⟩
    have hFindEx : findAllocation aid (extractCallerMemory cm m).allocations = some aNew := findAllocation_extractCallerAllocations m aid cm.allocations aOld aNew hFindOld hFindNew
    rcases hW with hZ | ⟨hMod, hInl, hCold⟩
    · exact .inl hZ
    refine .inr ⟨hMod, hInl, fun hGe => ?_⟩
    rcases hCold hGe with ⟨hGe4, hRd⟩
    refine ⟨hGe4, ?_⟩
    have hEqRd : Spec.readU32At (extractCallerMemory cm m).allocations v (Nat.mod word Spec.flatSpace - 4) =
        Spec.readU32At m.allocations v (Nat.mod word Spec.flatSpace - 4) := by
      unfold Spec.readU32At; rw [hAid]; dsimp only; rw [hFindEx, hFindNew]
    rw [hEqRd]; exact hRd

theorem tapeOnlyAfterStop_extractCaller {cm : CallerMemory} {m : MemoryState}
    {v : PtrVal} {len limit stop stop' : Nat}
    (hOld : Spec.TapeInv cm v len limit stop)
    (hNew : Spec.TapeInv ⟨m.allocations⟩ v len limit stop')
    (hFr : Spec.TapeOnlyAfterStop cm.allocations m.allocations v stop) :
    Spec.TapeOnlyAfterStop cm.allocations (extractCallerMemory cm m).allocations v stop := by
  rcases hFr with ⟨hOth, hTape⟩
  refine ⟨fun aid hNe => findAllocation_extractCaller_eq_of_eq (hOth aid hNe), ?_⟩
  rcases hOld with ⟨_, _, _, hOldR⟩
  rcases hNew with ⟨_, _, _, hNewR⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hNewR; exact False.elim hNewR
  | some aid =>
    rw [hAid] at hOldR hNewR
    rcases hOldR with ⟨aOld, hFindOld, _⟩
    rcases hNewR with ⟨aNew, hFindNew, _⟩
    have hFindEx : findAllocation aid (extractCallerMemory cm m).allocations = some aNew := findAllocation_extractCallerAllocations m aid cm.allocations aOld aNew hFindOld hFindNew
    intro aid1 a1 a2 hAidEq hF1 hF2 j hJ
    have hEq1 : aid1 = aid := by injection hAidEq with h; exact h.symm
    subst aid1
    rw [hFindOld] at hF1; injection hF1 with hA1; subst hA1
    rw [hFindEx] at hF2; injection hF2 with hA2; subst hA2
    exact hTape aid aOld aNew hAid hFindOld hFindNew j hJ

theorem arenaWordsValid_extractCaller {cm : CallerMemory} {m : MemoryState}
    {a v : PtrVal} {nodes len limit stop stop' : Nat}
    (hAOld : Spec.NarrowArenaInv cm a nodes limit)
    (hANew : Spec.NarrowArenaInv ⟨m.allocations⟩ a nodes limit)
    (hTOld : Spec.TapeInv cm v len limit stop)
    (hTNew : Spec.TapeInv ⟨m.allocations⟩ v len limit stop')
    (hAW : Spec.ArenaWordsValid m.allocations a v nodes limit stop') :
    Spec.ArenaWordsValid (extractCallerMemory cm m).allocations a v nodes limit stop' := by
  intro id hId
  have hAWid := hAW id hId
  rcases hAOld with ⟨_, _, _, hAOldR⟩
  rcases hANew with ⟨_, _, _, hANewR⟩
  cases hAid : a.allocId with
  | none => rw [hAid] at hANewR; exact False.elim hANewR
  | some aid =>
    rw [hAid] at hAOldR hANewR
    rcases hAOldR with ⟨aOld, hFindOld, _⟩
    rcases hANewR with ⟨aNew, hFindNew, _⟩
    have hFindEx : findAllocation aid (extractCallerMemory cm m).allocations = some aNew := findAllocation_extractCallerAllocations m aid cm.allocations aOld aNew hFindOld hFindNew
    have hEqW : Spec.arenaReadWord (extractCallerMemory cm m).allocations a id =
        Spec.arenaReadWord m.allocations a id := by
      unfold Spec.arenaReadWord Spec.readU32At; rw [hAid]; dsimp only; rw [hFindEx, hFindNew]
    rw [hEqW]
    exact wordInTape_extractCaller hTOld hTNew hAWid

theorem body11_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_11 q)
    (hSafe : Spec.tapeJoinSafety q) :
    match q.args with
    | [.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy] =>
      WellFormedV2 (prog 11) q ∧
      CallSiteSafetyV2 (prog 11) Spec.safetyPre q ∧
      ∀ len,
        limit.bits.toNat < Spec.flatSpace →
        Spec.TapeInv q.callerMem v len limit.bits.toNat stop.bits.toNat →
        Spec.WordInTape q.callerMem.allocations v limit.bits.toNat stop.bits.toNat wx.bits.toNat →
        Spec.WordInTape q.callerMem.allocations v limit.bits.toNat stop.bits.toNat wy.bits.toNat →
        ∃ (wordSv stopSv : ScalarVal) (failed : Bool) (cm' : CallerMemory),
          stop.bits.toNat ≤ stopSv.bits.toNat ∧
          Spec.TapeInv cm' v len limit.bits.toNat stopSv.bits.toNat ∧
          Spec.WordInTape cm'.allocations v limit.bits.toNat stopSv.bits.toNat wordSv.bits.toNat ∧
          Spec.TapeOnlyAfterStop q.callerMem.allocations cm'.allocations v stop.bits.toNat ∧
          BehaviorV2 (prog 11) q (.returned ⟨.tuple [.scalar wordSv, .scalar stopSv, .bool failed], cm'⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.tapeJoinSafety at hSafe; dsimp only at hSafe ⊢
  match args, hSafe with
  | [.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1
    unfold checkArgsMatchV2 at hChk
    have h1 := Bool.and_eq_true_iff.mp hChk
    have h2 := Bool.and_eq_true_iff.mp h1.2
    have h3 := Bool.and_eq_true_iff.mp h2.2
    have h4 := Bool.and_eq_true_iff.mp h3.2
    have h5 := Bool.and_eq_true_iff.mp h4.2
    have hVW := ptr_width_of_check_u8 h1.1
    rcases scalar_fields_of_check h2.1 with ⟨hLimW, hLimS, hLimWf⟩
    rcases scalar_fields_of_check h3.1 with ⟨hStopW, hStopS, hStopWf⟩
    rcases scalar_fields_of_check h4.1 with ⟨hWxW, hWxS, hWxWf⟩
    rcases scalar_fields_of_check h5.1 with ⟨hWyW, hWyS, hWyWf⟩
    have hRun : ∀ len,
        limit.bits.toNat < Spec.flatSpace →
        Spec.TapeInv cm v len limit.bits.toNat stop.bits.toNat →
        Spec.WordInTape cm.allocations v limit.bits.toNat stop.bits.toNat wx.bits.toNat →
        Spec.WordInTape cm.allocations v limit.bits.toNat stop.bits.toNat wy.bits.toNat →
        ∃ (wordSv stopSv : ScalarVal) (failed : Bool) (cm' : CallerMemory),
          stop.bits.toNat ≤ stopSv.bits.toNat ∧
          Spec.TapeInv cm' v len limit.bits.toNat stopSv.bits.toNat ∧
          Spec.WordInTape cm'.allocations v limit.bits.toNat stopSv.bits.toNat wordSv.bits.toNat ∧
          Spec.TapeOnlyAfterStop cm.allocations cm'.allocations v stop.bits.toNat ∧
          WellFormedV2 (prog 11) ⟨[.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy], cm⟩ ∧
          BehaviorV2 (prog 11) ⟨[.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy], cm⟩
            (.returned ⟨.tuple [.scalar wordSv, .scalar stopSv, .bool failed], cm'⟩) ∧
          CallSiteSafetyV2 (prog 11) Spec.safetyPre
            ⟨[.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy], cm⟩ := by
      intro len hLimLt hInv hWxIn hWyIn
      have hBound64 := tape_offset_bound64 hCM hInv
      have hInvOrig := hInv
      rcases hInv with ⟨hLim, hStopLe, hLen, hRest⟩
      cases hAid : v.allocId with
      | none => rw [hAid] at hRest; exact False.elim hRest
      | some aid =>
        rw [hAid] at hRest
        rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, hInitB, hNoP⟩
        have hEntryMem : entryMemoryForArgsV2 cm
            ((Captured.body_11.locals.drop 1).take Captured.body_11.argumentCount)
            [.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_tape_find (rest := [limit, stop, wx, wy]) hAid hFind
        have hInit : initStateV2 (prog 11) ⟨[.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy], cm⟩ =
            .ok (stateV2 (frameV2 11 0 0 (initLocalsLoop Captured.body_11
              [.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy] 0 Captured.body_11.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 11, Captured.body_11⟩ rfl
            (bodyStaticAdmittedV2_entryProg 11 body_adm_11) hValid
          rw [hEntryMem] at h; exact h
        have hInvM : Spec.TapeInv ⟨(entryMemoryWithCaller cm).allocations⟩ v len limit.bits.toNat stop.bits.toNat :=
          hInvOrig
        rcases put_cold_raw_exec (entryId := 11) (callers := []) (retDst? := none) (retTarget? := none)
            (cm := cm) (m := entryMemoryWithCaller cm)
            hVW hLimW hLimS hLimWf hStopW hStopS hStopWf hWxW hWxS hWxWf hWyW hWyS hWyWf
            hBound64 hLimLt hInvM hWxIn hWyIn with
          ⟨wordSv, stopSv', failed, m', retLocals, _, _, _, _, _, _, hMon, hInv', hWIn', hFr, _, hIds,
           hSlot, hDealloc, hChkRet, hTr⟩
        have hDone : evalStepV2 (prog 11) (stateV2 (frameV2 11 30 0 retLocals) cm m') =
            .done (.returned ⟨.tuple [.scalar wordSv, .scalar stopSv', .bool failed], extractCallerMemory cm m'⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl hSlot rfl rfl rfl rfl hIds rfl
        rcases (hTr.to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with
          ⟨hWF, hBeh, hCS⟩
        have hTapeEx := tapeInv_extractCaller hInvOrig hInv'
        have hWInEx := wordInTape_extractCaller hInvOrig hInv' hWIn'
        have hFrEx := tapeOnlyAfterStop_extractCaller hInvOrig hInv' hFr
        exact ⟨wordSv, stopSv', failed, extractCallerMemory cm m', hMon, hTapeEx,
          hWInEx, hFrEx, hWF, hBeh, hCS⟩
    rcases hSafe with ⟨len0, hLim0, hInv0, hWx0, hWy0⟩
    rcases hRun len0 hLim0 hInv0 hWx0 hWy0 with ⟨_, _, _, _, _, _, _, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun len hLimLt hInv hWx hWy =>
      let ⟨w, st, f, cm', hMon, hInv', hWIn', hFr, _, hBeh, _⟩ := hRun len hLimLt hInv hWx hWy
      ⟨w, st, f, cm', hMon, hInv', hWIn', hFr, hBeh⟩⟩

/-! ## Body 12: `join_word` (Plan B: fast-path `inline_join` + cold fallback) -/

/-- Stack-polymorphic execution theorem for `join_word` (`body_12`), discharging
`inline_join`'s `CallSiteSafetyV2` on the `m <= INLINE && n <= INLINE && end <= limit`
branch and falling back to `put_cold_raw_exec` otherwise. -/
theorem join_word_exec {entryId : DefId} {callers : List FrameState}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    {cm : CallerMemory} {m : MemoryState}
    {v : PtrVal} {limitSv stopSv wx wy : ScalarVal} {len : Nat}
    (hVW : v.width = .isize)
    (hLimW : limitSv.width = .isize) (hLimS : limitSv.signed = false) (hLimWf : limitSv.wf = true)
    (hStopW : stopSv.width = .isize) (hStopS : stopSv.signed = false) (hStopWf : stopSv.wf = true)
    (hWxW : wx.width = .i32) (hWxS : wx.signed = false) (hWxWf : wx.wf = true)
    (hWyW : wy.width = .i32) (hWyS : wy.signed = false) (hWyWf : wy.wf = true)
    (hBound64 : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hLimLt : limitSv.bits.toNat < Spec.flatSpace)
    (hInv : Spec.TapeInv ⟨m.allocations⟩ v len limitSv.bits.toNat stopSv.bits.toNat)
    (hWxIn : Spec.WordInTape m.allocations v limitSv.bits.toNat stopSv.bits.toNat wx.bits.toNat)
    (hWyIn : Spec.WordInTape m.allocations v limitSv.bits.toNat stopSv.bits.toNat wy.bits.toNat) :
    ∃ (wordSv stopSv' : ScalarVal) (failed : Bool) (m' : MemoryState) (retLocals : List LocalSlot),
      wordSv.width = .i32 ∧ wordSv.signed = false ∧ wordSv.wf = true ∧
      stopSv'.width = .isize ∧ stopSv'.signed = false ∧ stopSv'.wf = true ∧
      stopSv.bits.toNat ≤ stopSv'.bits.toNat ∧
      Spec.TapeInv ⟨m'.allocations⟩ v len limitSv.bits.toNat stopSv'.bits.toNat ∧
      Spec.WordInTape m'.allocations v limitSv.bits.toNat stopSv'.bits.toNat wordSv.bits.toNat ∧
      Spec.TapeOnlyAfterStop m.allocations m'.allocations v stopSv.bits.toNat ∧
      (failed = false →
        Spec.decodeTapeWord m'.allocations v wordSv.bits.toNat =
          Spec.decodeTapeWord m.allocations v wx.bits.toNat ++
          Spec.decodeTapeWord m.allocations v wy.bits.toNat) ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Trusted.MirSemantics.getElem? retLocals 0 =
        some (.immediate (some (.tuple [.scalar wordSv, .scalar stopSv', .bool failed]))) ∧
      deallocateFrameLocalsV2 m' retLocals = .ok m' ∧
      checkValV2 (.tuple [.scalar wordSv, .scalar stopSv', .bool failed]) Captured.ty_2 = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 12 0 0 (initLocalsLoop Captured.body_12
          [.ptr v, .scalar limitSv, .scalar stopSv, .scalar wx, .scalar wy] 0 Captured.body_12.locals)
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2 ({ frameV2 12 16 1 retLocals
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m') := by
  have hInvCopy := hInv
  rcases hInv with ⟨hLim, hStopLe, hLen, _⟩
  have hFS : Spec.flatSpace = 524288 := rfl
  have hIL : Spec.inlineLimit = 16 := rfl
  have hPow32 : Nat.pow 2 32 = 4294967296 := rfl
  have hPow64 : Nat.pow 2 64 = 18446744073709551616 := rfl
  have hChkV := checkValV2_ptr_mut_u8 hVW
  have hChkLim := checkValV2_scalar_ok hLimW hLimS hLimWf
  have hChkStop := checkValV2_scalar_ok hStopW hStopS hStopWf
  have hChkWx := checkValV2_scalar_ok hWxW hWxS hWxWf
  have hChkWy := checkValV2_scalar_ok hWyW hWyS hWyWf
  have hInitLoc : initLocalsLoop Captured.body_12
      [.ptr v, .scalar limitSv, .scalar stopSv, .scalar wx, .scalar wy] 0 Captured.body_12.locals =
      [.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)),
       .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)),
       .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := rfl
  have hEqWx : evalBinOp .eq (.scalar wx) (.scalar ⟨.i32, false, BitVec.ofNat 128 0⟩) =
      .ok (.bool (decide (wx.bits.toNat = 0))) := by
    cases wx with | mk w s b =>
    dsimp only at hWxW hWxS hWxWf ⊢; subst hWxW hWxS
    exact evalBinOp_unsigned_eq (w := .i32) hWxWf u32_const_wf_0
  cases hWx0 : decide (wx.bits.toNat = 0) with
  | true =>
    rw [hWx0] at hEqWx
    have hWxEq0 : wx.bits.toNat = 0 := by simpa using hWx0
    have hChkRet := checkValV2_ty2 (b := false) hChkWy hChkStop
    refine ⟨wy, stopSv, false, m,
      [.immediate (some (.tuple [.scalar wy, .scalar stopSv, .bool false])),
       .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)),
       .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)),
       .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead], hWyW, hWyS, hWyWf, hStopW, hStopS, hStopWf,
      Nat.le_refl _, hInvCopy, hWyIn, tapeOnlyAfterStop_refl _ _ _,
      (fun _ => by rw [hWxEq0]; unfold Spec.decodeTapeWord; simp),
      fun _ hm => mem_allocIdsOf hm, rfl, rfl, hChkRet, ?_⟩
    rw [hInitLoc]
    s_live; s_live; s_copy hChkWx
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hEqWx); exact (checkValV2_bool true); rfl; rfl; rfl
    apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
    -- bb1 -> bb16
    s_dead; s_live; s_copy hChkWy; s_live; s_copy hChkStop
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct rfl rfl rfl hChkRet); exact hChkRet; rfl; rfl; rfl
    s_dead; s_dead; s_goto; s_dead; exact .refl _
  | false =>
    rw [hWx0] at hEqWx
    have hWxNe0 : wx.bits.toNat ≠ 0 := by simpa using hWx0
    have hEqWy : evalBinOp .eq (.scalar wy) (.scalar ⟨.i32, false, BitVec.ofNat 128 0⟩) =
        .ok (.bool (decide (wy.bits.toNat = 0))) := by
      cases wy with | mk w s b =>
      dsimp only at hWyW hWyS hWyWf ⊢; subst hWyW hWyS
      exact evalBinOp_unsigned_eq (w := .i32) hWyWf u32_const_wf_0
    cases hWy0 : decide (wy.bits.toNat = 0) with
    | true =>
      rw [hWy0] at hEqWy
      have hWyEq0 : wy.bits.toNat = 0 := by simpa using hWy0
      have hChkRet := checkValV2_ty2 (b := false) hChkWx hChkStop
      refine ⟨wx, stopSv, false, m,
        [.immediate (some (.tuple [.scalar wx, .scalar stopSv, .bool false])),
         .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)),
         .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)),
         .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead], hWxW, hWxS, hWxWf, hStopW, hStopS, hStopWf,
        Nat.le_refl _, hInvCopy, hWxIn, tapeOnlyAfterStop_refl _ _ _,
        (fun _ => by rw [hWyEq0]; unfold Spec.decodeTapeWord; simp),
        fun _ hm => mem_allocIdsOf hm, rfl, rfl, hChkRet, ?_⟩
      rw [hInitLoc]
      s_live; s_live; s_copy hChkWx
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hEqWx); exact (checkValV2_bool false); rfl; rfl; rfl
      apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
      -- bb2
      s_dead; s_live; s_live; s_copy hChkWy
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hEqWy); exact (checkValV2_bool true); rfl; rfl; rfl
      apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
      -- bb3 -> bb15 -> bb16
      s_dead; s_live; s_copy hChkWx; s_live; s_copy hChkStop
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct rfl rfl rfl hChkRet); exact hChkRet; rfl; rfl; rfl
      s_dead; s_dead; s_goto; s_dead; s_goto; s_dead; exact .refl _
    | false =>
      rw [hWy0] at hEqWy
      have hWyNe0 : wy.bits.toNat ≠ 0 := by simpa using hWy0
      -- bb4: compute m = (wx >> 19) as usize, n = (wy >> 19) as usize, end = stop + m + n
      have hWxLt32 : wx.bits.toNat < Nat.pow 2 32 := scalar_u32_toNat_lt hWxW hWxWf
      have hWyLt32 : wy.bits.toNat < Nat.pow 2 32 := scalar_u32_toNat_lt hWyW hWyWf
      have hMxLt : wx.bits.toNat / Spec.flatSpace < 8192 := by rw [hFS]; rw [hPow32] at hWxLt32; omega
      have hNyLt : wy.bits.toNat / Spec.flatSpace < 8192 := by rw [hFS]; rw [hPow32] at hWyLt32; omega
      have hShrX : evalBinOp .shr (.scalar wx) (.scalar ⟨.i32, true, BitVec.ofNat 128 19⟩) =
          .ok (.scalar ⟨.i32, false, BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace)⟩) := by
        cases wx with | mk w s b =>
        dsimp only at hWxW hWxS hWxWf hWxLt32; subst hWxW hWxS
        exact evalBinOp_u32_shr19 hWxWf hWxLt32
      have hShrY : evalBinOp .shr (.scalar wy) (.scalar ⟨.i32, true, BitVec.ofNat 128 19⟩) =
          .ok (.scalar ⟨.i32, false, BitVec.ofNat 128 (wy.bits.toNat / Spec.flatSpace)⟩) := by
        cases wy with | mk w s b =>
        dsimp only at hWyW hWyS hWyWf hWyLt32; subst hWyW hWyS
        exact evalBinOp_u32_shr19 hWyWf hWyLt32
      let m32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace)⟩
      let mSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace)⟩
      let n32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 (wy.bits.toNat / Spec.flatSpace)⟩
      let nSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wy.bits.toNat / Spec.flatSpace)⟩
      have hM32Wf : m32.wf = true := scalar_wf_ofNat_lt (w := .i32) (by change _ < Nat.pow 2 32; rw [hPow32]; omega)
      have hMSvWf : mSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change _ < Nat.pow 2 64; rw [hPow64]; omega)
      have hN32Wf : n32.wf = true := scalar_wf_ofNat_lt (w := .i32) (by change _ < Nat.pow 2 32; rw [hPow32]; omega)
      have hNSvWf : nSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change _ < Nat.pow 2 64; rw [hPow64]; omega)
      have hMNat : mSv.bits.toNat = wx.bits.toNat / Spec.flatSpace := toNat_bitvec128_of_lt64 (by rw [hPow64]; omega)
      have hNNat : nSv.bits.toNat = wy.bits.toNat / Spec.flatSpace := toNat_bitvec128_of_lt64 (by rw [hPow64]; omega)
      have hCastM : evalIntToIntCast (.scalar m32) (.int .isize false) = .ok (.scalar mSv) :=
        evalIntToIntCast_unsigned (w1 := .i32) (w2 := .isize) hM32Wf (by
          show m32.bits.toNat < Nat.pow 2 64; dsimp only [m32]
          rw [toNat_bitvec128_of_lt64 (by rw [hPow64]; omega), hPow64]; omega)
      have hCastN : evalIntToIntCast (.scalar n32) (.int .isize false) = .ok (.scalar nSv) :=
        evalIntToIntCast_unsigned (w1 := .i32) (w2 := .isize) hN32Wf (by
          show n32.bits.toNat < Nat.pow 2 64; dsimp only [n32]
          rw [toNat_bitvec128_of_lt64 (by rw [hPow64]; omega), hPow64]; omega)
      let smNat := stopSv.bits.toNat + wx.bits.toNat / Spec.flatSpace
      let endNat := smNat + wy.bits.toNat / Spec.flatSpace
      have hStopLtFS : stopSv.bits.toNat < 524288 := by rw [hFS] at hLimLt; omega
      have hSmLt64 : smNat < Nat.pow 2 64 := by dsimp only [smNat]; rw [hPow64]; omega
      have hEndLt64 : endNat < Nat.pow 2 64 := by dsimp only [endNat, smNat]; rw [hPow64]; omega
      let smSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 smNat⟩
      let endSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 endNat⟩
      have hSmNat : smSv.bits.toNat = smNat := toNat_bitvec128_of_lt64 hSmLt64
      have hSmWf : smSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change _ < Nat.pow 2 64; exact hSmLt64)
      have hEndNat : endSv.bits.toNat = endNat := toNat_bitvec128_of_lt64 hEndLt64
      have hEndWf : endSv.wf = true := scalar_wf_ofNat_lt (w := .isize) (by change _ < Nat.pow 2 64; exact hEndLt64)
      have hAddSM : evalBinOp .add (.scalar stopSv) (.scalar mSv) = .ok (.scalar smSv) := by
        cases stopSv with | mk ws ss bs =>
        dsimp only [smSv, smNat] at hStopW hStopS hStopWf hSmLt64 ⊢; subst hStopW hStopS
        have h := evalBinOp_usize_add hStopWf hMSvWf (by rw [hMNat]; exact hSmLt64)
        rw [hMNat] at h; exact h
      have hAddEnd : evalBinOp .add (.scalar smSv) (.scalar nSv) = .ok (.scalar endSv) := by
        have h := evalBinOp_usize_add hSmWf hNSvWf (by rw [hSmNat, hNNat]; exact hEndLt64)
        rw [hSmNat, hNNat] at h; exact h
      have hLeM : evalBinOp .le (.scalar mSv) (.scalar ⟨.isize, false, BitVec.ofNat 128 16⟩) =
          .ok (.bool (decide (mSv.bits.toNat ≤ 16))) :=
        evalBinOp_unsigned_le (w := .isize) hMSvWf isize_const_wf_16
      have hLeN : evalBinOp .le (.scalar nSv) (.scalar ⟨.isize, false, BitVec.ofNat 128 16⟩) =
          .ok (.bool (decide (nSv.bits.toNat ≤ 16))) :=
        evalBinOp_unsigned_le (w := .isize) hNSvWf isize_const_wf_16
      have hLeEnd : evalBinOp .le (.scalar endSv) (.scalar limitSv) =
          .ok (.bool (decide (endSv.bits.toNat ≤ limitSv.bits.toNat))) := by
        cases limitSv with | mk wl sl bl =>
        dsimp only at hLimW hLimS hLimWf ⊢; subst hLimW hLimS
        exact evalBinOp_unsigned_le (w := .isize) hEndWf hLimWf
      have hChkM32 := checkValV2_scalar_ok (sv := m32) rfl rfl hM32Wf
      have hChkMSv := checkValV2_scalar_ok (sv := mSv) rfl rfl hMSvWf
      have hChkN32 := checkValV2_scalar_ok (sv := n32) rfl rfl hN32Wf
      have hChkNSv := checkValV2_scalar_ok (sv := nSv) rfl rfl hNSvWf
      have hChkSm := checkValV2_scalar_ok (sv := smSv) rfl rfl hSmWf
      have hChkEnd := checkValV2_scalar_ok (sv := endSv) rfl rfl hEndWf
      -- Shared cold-path helper from bb12 (for any values of locals 26, 28, 30)
      have hColdFrom12 : ∀ (s26 s28 s30 : LocalSlot) (hD26 : ∀ mx, deallocateLocal mx s26 = .ok mx) (hD28 : ∀ mx, deallocateLocal mx s28 = .ok mx) (hD30 : ∀ mx, deallocateLocal mx s30 = .ok mx),
          ∃ (wordSv stopSv' : ScalarVal) (failed : Bool) (m' : MemoryState) (retLocals : List LocalSlot),
            wordSv.width = .i32 ∧ wordSv.signed = false ∧ wordSv.wf = true ∧
            stopSv'.width = .isize ∧ stopSv'.signed = false ∧ stopSv'.wf = true ∧
            stopSv.bits.toNat ≤ stopSv'.bits.toNat ∧
            Spec.TapeInv ⟨m'.allocations⟩ v len limitSv.bits.toNat stopSv'.bits.toNat ∧
            Spec.WordInTape m'.allocations v limitSv.bits.toNat stopSv'.bits.toNat wordSv.bits.toNat ∧
            Spec.TapeOnlyAfterStop m.allocations m'.allocations v stopSv.bits.toNat ∧
            (failed = false →
              Spec.decodeTapeWord m'.allocations v wordSv.bits.toNat =
                Spec.decodeTapeWord m.allocations v wx.bits.toNat ++
                Spec.decodeTapeWord m.allocations v wy.bits.toNat) ∧
            (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
            Trusted.MirSemantics.getElem? retLocals 0 =
              some (.immediate (some (.tuple [.scalar wordSv, .scalar stopSv', .bool failed]))) ∧
            deallocateFrameLocalsV2 m' retLocals = .ok m' ∧
            checkValV2 (.tuple [.scalar wordSv, .scalar stopSv', .bool failed]) Captured.ty_2 = true ∧
            SafeTraceTo (prog entryId) Spec.safetyPre
              (stackStateV2 ({ frameV2 12 12 0
                [.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)),
                 .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)),
                 .immediate (some (.scalar wy)), .immediate none, .dead, .dead, .dead,
                 .immediate none, .dead, .dead, .dead,
                 .immediate (some (.scalar mSv)), .dead, .dead,
                 .immediate (some (.scalar nSv)), .dead, .dead,
                 .immediate (some (.scalar stopSv)), .immediate (some (.scalar endSv)),
                 .dead, .dead, .dead, .dead, s26, .dead, s28, .dead, s30,
                 .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
                 .dead, .dead, .dead, .dead, .dead, .dead, .dead]
                with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
              (stackStateV2 ({ frameV2 12 16 1 retLocals
                with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m') := by
        intro s26 s28 s30 hD26 hD28 hD30
        rcases put_cold_raw_exec (entryId := entryId) (callers := _)
            (retDst? := some ⟨0, []⟩) (retTarget? := some 13) (cm := cm) (m := m)
            hVW hLimW hLimS hLimWf hStopW hStopS hStopWf hWxW hWxS hWxWf hWyW hWyS hWyWf
            hBound64 hLimLt hInvCopy hWxIn hWyIn with
          ⟨wordSv, stopSv', failed, m', coldLoc, hWW, hWS, hWWf, hSW, hSS, hSWf,
           hMon, hInv', hWIn', hFr, hDecC, hIds, hSlot, hDealloc, hChkRet, hColdTr⟩
        have hChkArgs11 : checkArgsMatchV2
            [.ptr v, .scalar limitSv, .scalar stopSv, .scalar wx, .scalar wy]
            ((Captured.body_11.locals.drop 1).take Captured.body_11.argumentCount) = true := by
          change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true))))) = true
          rw [hChkV, hChkLim, hChkStop, hChkWx, hChkWy]; rfl
        refine ⟨wordSv, stopSv', failed, m',
          [.immediate (some (.tuple [.scalar wordSv, .scalar stopSv', .bool failed])),
           .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)),
           .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)),
           .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead], hWW, hWS, hWWf, hSW, hSS, hSWf,
          hMon, hInv', hWIn', hFr, hDecC hWxNe0 hWyNe0, hIds, rfl, rfl, hChkRet, ?_⟩
        s_live; s_copy hChkV; s_live; s_copy hChkLim; s_live; s_copy hChkStop
        s_live; s_copy hChkWx; s_live; s_copy hChkWy
        apply step_call_exec (callee := 11) (calleeBody := Captured.body_11)
          (endBlk := 30) (endStmt := 0) (retVal := .tuple [.scalar wordSv, .scalar stopSv', .bool failed])
          (vals := [.ptr v, .scalar limitSv, .scalar stopSv, .scalar wx, .scalar wy])
          (calleeEndLocals := coldLoc)
        · rfl
        · rfl
        · rfl
        · rfl
        · rfl
        · rfl
        · rfl
        · exact bodyCallAdmitted_11
        · rfl
        · rfl
        · rfl
        · rfl
        · rfl
        · exact hChkArgs11
        · rfl
        · rfl
        · rfl
        · rfl
        · rfl
        · rfl
        · rfl
        · rfl
        · rfl
        · rfl
        · exact callGuard_single rfl rfl rfl
            (by rw [safetyPre_body_11]; exact ⟨len, hLimLt, hInvCopy, hWxIn, hWyIn⟩)
        · exact hColdTr
        · rfl
        · rfl
        · rfl
        · rfl
        · rfl
        · exact hSlot
        · exact hDealloc
        · rfl
        · rfl
        · rfl
        · exact hChkRet
        · rfl
        · rfl
        -- bb13 -> bb14 -> bb15 -> bb16
        s_dead; s_dead; s_dead; s_dead; s_dead; s_goto
        apply step_dead; rfl; rfl; rfl; rfl; rfl; rfl; exact hD30 m'
        apply step_dead; rfl; rfl; rfl; rfl; rfl; rfl; exact hD28 m'
        apply step_dead; rfl; rfl; rfl; rfl; rfl; rfl; exact hD26 m'
        s_dead; s_dead; s_dead; s_dead; s_goto
        s_dead; s_goto; s_dead; exact .refl _
      -- Shared prefix bb0 -> bb4 (right before switchInt on m <= 16)
      have hPre4 : SafeTraceTo (prog entryId) Spec.safetyPre
          (stackStateV2 ({ frameV2 12 0 0 (initLocalsLoop Captured.body_12
            [.ptr v, .scalar limitSv, .scalar stopSv, .scalar wx, .scalar wy] 0 Captured.body_12.locals)
            with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
          (stackStateV2 ({ frameV2 12 4 37
            [.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)),
             .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)),
             .immediate (some (.scalar wy)), .immediate none, .dead, .dead, .dead,
             .immediate none, .dead, .dead, .dead,
             .immediate (some (.scalar mSv)), .dead, .dead,
             .immediate (some (.scalar nSv)), .dead, .dead,
             .immediate (some (.scalar stopSv)), .immediate (some (.scalar endSv)),
             .dead, .dead, .dead, .dead,
             .immediate (some (.bool (decide (mSv.bits.toNat ≤ 16)))), .immediate none,
             .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
             .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead]
            with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m) := by
        rw [hInitLoc]
        s_live; s_live; s_copy hChkWx
        apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hEqWx); exact (checkValV2_bool false); rfl; rfl; rfl
        apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
        s_dead; s_live; s_live; s_copy hChkWy
        apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hEqWy); exact (checkValV2_bool false); rfl; rfl; rfl
        apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
        -- bb4 (29 stmts)
        s_dead
        s_live; s_live; s_live; s_copy hChkWx
        apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_19]; rfl) hShrX); exact hChkM32; rfl; rfl; rfl
        s_dead; s_cast hCastM, hChkMSv; s_dead
        s_live; s_live; s_live; s_copy hChkWy
        apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_19]; rfl) hShrY); exact hChkN32; rfl; rfl; rfl
        s_dead; s_cast hCastN, hChkNSv; s_dead
        s_live; s_copy hChkStop
        s_live; s_live; s_live; s_copy hChkStop; s_live; s_copy hChkMSv
        s_binop hAddSM, hChkSm; s_dead; s_dead
        s_live; s_copy hChkNSv; s_binop hAddEnd, hChkEnd; s_dead; s_dead
        s_live; s_live; s_copy hChkMSv
        apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_16]; rfl) hLeM); exact (checkValV2_bool _); rfl; rfl; rfl
        exact .refl _
      cases hBrM : decide (mSv.bits.toNat ≤ 16) with
      | false =>
        rw [hBrM] at hPre4
        rcases hColdFrom12 (.immediate none) .dead .dead (fun _ => rfl) (fun _ => rfl) (fun _ => rfl) with
          ⟨w, st, f, m', rl, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15, hC⟩
        refine ⟨w, st, f, m', rl, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15,
          hPre4.trans ?_⟩
        apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
        s_dead; s_goto; exact hC
      | true =>
        rw [hBrM] at hPre4
        have hMxLe16 : wx.bits.toNat / Spec.flatSpace ≤ Spec.inlineLimit := by
          rw [hIL]; rw [hMNat] at hBrM; simpa using hBrM
        cases hBrN : decide (nSv.bits.toNat ≤ 16) with
        | false =>
          rw [hBrN] at hLeN
          rcases hColdFrom12 (.immediate none) (.immediate none) .dead (fun _ => rfl) (fun _ => rfl) (fun _ => rfl) with
            ⟨w, st, f, m', rl, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15, hC⟩
          refine ⟨w, st, f, m', rl, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15,
            hPre4.trans ?_⟩
          apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
          s_dead; s_live; s_live; s_copy hChkNSv
          apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_16]; rfl) hLeN); exact (checkValV2_bool false); rfl; rfl; rfl
          apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
          s_dead; s_goto; exact hC
        | true =>
          rw [hBrN] at hLeN
          have hMyLe16 : wy.bits.toNat / Spec.flatSpace ≤ Spec.inlineLimit := by
            rw [hIL]; rw [hNNat] at hBrN; simpa using hBrN
          cases hBrE : decide (endSv.bits.toNat ≤ limitSv.bits.toNat) with
          | false =>
            rw [hBrE] at hLeEnd
            rcases hColdFrom12 (.immediate none) (.immediate none) (.immediate none) (fun _ => rfl) (fun _ => rfl) (fun _ => rfl) with
              ⟨w, st, f, m', rl, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15, hC⟩
            refine ⟨w, st, f, m', rl, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15,
              hPre4.trans ?_⟩
            apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
            s_dead; s_live; s_live; s_copy hChkNSv
            apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_16]; rfl) hLeN); exact (checkValV2_bool true); rfl; rfl; rfl
            apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
            s_dead; s_live; s_live; s_copy hChkEnd; s_live; s_copy hChkLim
            s_binop hLeEnd, (checkValV2_bool false)
            apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
            s_dead; s_dead; s_goto; exact hC
          | true =>
            rw [hBrE] at hLeEnd
            -- Fast path! Discharge inline_join's CallSiteSafetyV2!
            have hEndLeLim : stopSv.bits.toNat + wx.bits.toNat / Spec.flatSpace +
                wy.bits.toNat / Spec.flatSpace ≤ limitSv.bits.toNat := by
              rw [hEndNat] at hBrE; dsimp only [endNat, smNat] at hBrE; simpa using hBrE
            have hPxLe : wx.bits.toNat % Spec.flatSpace ≤ limitSv.bits.toNat := by
              rcases hWxIn with hZ | ⟨hMod, _, _⟩
              · rw [hZ]; simp
              · exact hMod
            have hPyLe : wy.bits.toNat % Spec.flatSpace ≤ limitSv.bits.toNat := by
              rcases hWyIn with hZ | ⟨hMod, _, _⟩
              · rw [hZ]; simp
              · exact hMod
            rcases inline_join_exec (entryId := entryId) (callers := _)
                (retDst? := some ⟨35, []⟩) (retTarget? := some 8) (cm := cm) (m := m)
                hVW hStopW hStopS hStopWf hWxW hWxS hWxWf hWyW hWyS hWyWf
                hBound64 hLimLt hInvCopy hMxLe16 hMyLe16 hEndLeLim hPxLe hPyLe with
              ⟨wordSv, endSv', m2, ijLoc, hWW, hWS, hWWf, hEW, hES, hEWf, hMon, _,
               hInv2, hWIn2, hFr12, hDecIJ, hIds2, hSlotIJ, hDeallocIJ, hChkIJ, hTrIJ⟩
            have hChkArgs9 : checkArgsMatchV2
                [.ptr v, .scalar stopSv, .scalar wx, .scalar wy]
                ((Captured.body_9.locals.drop 1).take Captured.body_9.argumentCount) = true := by
              change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))) = true
              rw [hChkV, hChkStop, hChkWx, hChkWy]; rfl
            have hChkW := checkValV2_scalar_ok hWW hWS hWWf
            have hChkE := checkValV2_scalar_ok hEW hES hEWf
            have hChkRet := checkValV2_ty2 (b := false) hChkW hChkE
            refine ⟨wordSv, endSv', false, m2,
              [.immediate (some (.tuple [.scalar wordSv, .scalar endSv', .bool false])),
               .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)),
               .immediate (some (.scalar stopSv)), .immediate (some (.scalar wx)),
               .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead], hWW, hWS, hWWf, hEW, hES, hEWf,
              hMon, hInv2, hWIn2, hFr12, (fun _ => hDecIJ hWxNe0 hWyNe0), hIds2, rfl, rfl, hChkRet, hPre4.trans ?_⟩
            apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
            s_dead; s_live; s_live; s_copy hChkNSv
            apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_16]; rfl) hLeN); exact (checkValV2_bool true); rfl; rfl; rfl
            apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
            s_dead; s_live; s_live; s_copy hChkEnd; s_live; s_copy hChkLim
            s_binop hLeEnd, (checkValV2_bool true)
            apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
            -- bb7: call inline_join (body 9)
            s_dead; s_dead; s_live; s_live; s_copy hChkV
            s_live; s_copy hChkStop; s_live; s_copy hChkWx; s_live; s_copy hChkWy
            apply step_call_exec (callee := 9) (calleeBody := Captured.body_9)
              (endBlk := 8) (endStmt := 40) (retVal := .tuple [.scalar wordSv, .scalar endSv'])
              (vals := [.ptr v, .scalar stopSv, .scalar wx, .scalar wy])
              (calleeEndLocals := ijLoc)
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact bodyCallAdmitted_9
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact hChkArgs9
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact callGuard_single rfl rfl rfl
                (by rw [safetyPre_body_9]; exact ⟨len, limitSv.bits.toNat, hInvCopy, hMxLe16, hMyLe16, hEndLeLim, hPxLe, hPyLe⟩)
            · exact hTrIJ
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact hSlotIJ
            · exact hDeallocIJ
            · rfl
            · rfl
            · rfl
            · exact hChkIJ
            · rfl
            · rfl
            -- bb8: unpack tuple, pack ty_2, goto 14 -> 15 -> 16
            s_dead; s_dead; s_dead; s_dead; s_nop
            s_live; s_copy hChkW; s_live; s_copy hChkE; s_dead
            s_live; s_copy hChkW; s_live; s_copy hChkE
            apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct rfl rfl rfl hChkRet); exact hChkRet; rfl; rfl; rfl
            s_dead; s_dead; s_dead; s_dead; s_goto
            s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_goto
            s_dead; s_goto; s_dead; exact .refl _

theorem body12_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_12 q)
    (hSafe : Spec.tapeJoinSafety q) :
    match q.args with
    | [.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy] =>
      WellFormedV2 (prog 12) q ∧
      CallSiteSafetyV2 (prog 12) Spec.safetyPre q ∧
      ∀ len,
        limit.bits.toNat < Spec.flatSpace →
        Spec.TapeInv q.callerMem v len limit.bits.toNat stop.bits.toNat →
        Spec.WordInTape q.callerMem.allocations v limit.bits.toNat stop.bits.toNat wx.bits.toNat →
        Spec.WordInTape q.callerMem.allocations v limit.bits.toNat stop.bits.toNat wy.bits.toNat →
        ∃ (wordSv stopSv : ScalarVal) (failed : Bool) (cm' : CallerMemory),
          stop.bits.toNat ≤ stopSv.bits.toNat ∧
          Spec.TapeInv cm' v len limit.bits.toNat stopSv.bits.toNat ∧
          Spec.WordInTape cm'.allocations v limit.bits.toNat stopSv.bits.toNat wordSv.bits.toNat ∧
          Spec.TapeOnlyAfterStop q.callerMem.allocations cm'.allocations v stop.bits.toNat ∧
          BehaviorV2 (prog 12) q (.returned ⟨.tuple [.scalar wordSv, .scalar stopSv, .bool failed], cm'⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.tapeJoinSafety at hSafe; dsimp only at hSafe ⊢
  match args, hSafe with
  | [.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1
    unfold checkArgsMatchV2 at hChk
    have h1 := Bool.and_eq_true_iff.mp hChk
    have h2 := Bool.and_eq_true_iff.mp h1.2
    have h3 := Bool.and_eq_true_iff.mp h2.2
    have h4 := Bool.and_eq_true_iff.mp h3.2
    have h5 := Bool.and_eq_true_iff.mp h4.2
    have hVW := ptr_width_of_check_u8 h1.1
    rcases scalar_fields_of_check h2.1 with ⟨hLimW, hLimS, hLimWf⟩
    rcases scalar_fields_of_check h3.1 with ⟨hStopW, hStopS, hStopWf⟩
    rcases scalar_fields_of_check h4.1 with ⟨hWxW, hWxS, hWxWf⟩
    rcases scalar_fields_of_check h5.1 with ⟨hWyW, hWyS, hWyWf⟩
    have hRun : ∀ len,
        limit.bits.toNat < Spec.flatSpace →
        Spec.TapeInv cm v len limit.bits.toNat stop.bits.toNat →
        Spec.WordInTape cm.allocations v limit.bits.toNat stop.bits.toNat wx.bits.toNat →
        Spec.WordInTape cm.allocations v limit.bits.toNat stop.bits.toNat wy.bits.toNat →
        ∃ (wordSv stopSv : ScalarVal) (failed : Bool) (cm' : CallerMemory),
          stop.bits.toNat ≤ stopSv.bits.toNat ∧
          Spec.TapeInv cm' v len limit.bits.toNat stopSv.bits.toNat ∧
          Spec.WordInTape cm'.allocations v limit.bits.toNat stopSv.bits.toNat wordSv.bits.toNat ∧
          Spec.TapeOnlyAfterStop cm.allocations cm'.allocations v stop.bits.toNat ∧
          WellFormedV2 (prog 12) ⟨[.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy], cm⟩ ∧
          BehaviorV2 (prog 12) ⟨[.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy], cm⟩
            (.returned ⟨.tuple [.scalar wordSv, .scalar stopSv, .bool failed], cm'⟩) ∧
          CallSiteSafetyV2 (prog 12) Spec.safetyPre
            ⟨[.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy], cm⟩ := by
      intro len hLimLt hInv hWxIn hWyIn
      have hBound64 := tape_offset_bound64 hCM hInv
      have hInvOrig := hInv
      rcases hInv with ⟨_, _, _, hRest⟩
      cases hAid : v.allocId with
      | none => rw [hAid] at hRest; exact False.elim hRest
      | some aid =>
        rw [hAid] at hRest
        rcases hRest with ⟨a, hFind, _⟩
        have hEntryMem : entryMemoryForArgsV2 cm
            ((Captured.body_12.locals.drop 1).take Captured.body_12.argumentCount)
            [.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_tape_find (rest := [limit, stop, wx, wy]) hAid hFind
        have hInit : initStateV2 (prog 12) ⟨[.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy], cm⟩ =
            .ok (stateV2 (frameV2 12 0 0 (initLocalsLoop Captured.body_12
              [.ptr v, .scalar limit, .scalar stop, .scalar wx, .scalar wy] 0 Captured.body_12.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 12, Captured.body_12⟩ rfl
            (bodyStaticAdmittedV2_entryProg 12 body_adm_12) hValid
          rw [hEntryMem] at h; exact h
        have hInvM : Spec.TapeInv ⟨(entryMemoryWithCaller cm).allocations⟩ v len limit.bits.toNat stop.bits.toNat :=
          hInvOrig
        rcases join_word_exec (entryId := 12) (callers := []) (retDst? := none) (retTarget? := none)
            (cm := cm) (m := entryMemoryWithCaller cm)
            hVW hLimW hLimS hLimWf hStopW hStopS hStopWf hWxW hWxS hWxWf hWyW hWyS hWyWf
            hBound64 hLimLt hInvM hWxIn hWyIn with
          ⟨wordSv, stopSv', failed, m', retLocals, _, _, _, _, _, _, hMon, hInv', hWIn', hFr, _, hIds,
           hSlot, hDealloc, hChkRet, hTr⟩
        have hDone : evalStepV2 (prog 12) (stateV2 (frameV2 12 16 1 retLocals) cm m') =
            .done (.returned ⟨.tuple [.scalar wordSv, .scalar stopSv', .bool failed], extractCallerMemory cm m'⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl hSlot rfl rfl rfl rfl hIds rfl
        rcases (hTr.to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with
          ⟨hWF, hBeh, hCS⟩
        exact ⟨wordSv, stopSv', failed, extractCallerMemory cm m', hMon,
          tapeInv_extractCaller hInvOrig hInv', wordInTape_extractCaller hInvOrig hInv' hWIn',
          tapeOnlyAfterStop_extractCaller hInvOrig hInv' hFr, hWF, hBeh, hCS⟩
    rcases hSafe with ⟨len0, hLim0, hInv0, hWx0, hWy0⟩
    rcases hRun len0 hLim0 hInv0 hWx0 hWy0 with ⟨_, _, _, _, _, _, _, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun len hLimLt hInv hWx hWy =>
      let ⟨w, st, f, cm', hMon, hInv', hWIn', hFr, _, hBeh, _⟩ := hRun len hLimLt hInv hWx hWy
      ⟨w, st, f, cm', hMon, hInv', hWIn', hFr, hBeh⟩⟩

/-! ## Bodies 13–16: Arena Step Helpers (`step_same_node`, `step_aw_lt_bw`, `step_aw_gt_bw`, `step_aw_eq_bw`) -/

/-- Wrapping `u32` subtraction for release-mode MIR (`overflowChecks = false`), returning exact
`a - b` whenever `b ≤ a`. -/
theorem evalBinOp_u32_sub_wrap {a b : BitVec 128}
    (hAWf : ({ width := .i32, signed := false, bits := a } : ScalarVal).wf = true)
    (hBWf : ({ width := .i32, signed := false, bits := b } : ScalarVal).wf = true) :
    ∃ r : ScalarVal,
      r.width = .i32 ∧ r.signed = false ∧ r.wf = true ∧
      (b.toNat ≤ a.toNat → r.bits.toNat = a.toNat - b.toNat) ∧
      evalBinOp .sub (.scalar ⟨.i32, false, a⟩) (.scalar ⟨.i32, false, b⟩) = .ok (.scalar r) := by
  have hALt : a.toNat < Nat.pow 2 32 := scalar_u32_toNat_lt (sv := ⟨.i32, false, a⟩) rfl hAWf
  cases hLe : decide (b.toNat ≤ a.toNat) with
  | true =>
    have hBLe : b.toNat ≤ a.toNat := by simpa using hLe
    let r : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 (a.toNat - b.toNat)⟩
    have hRLt32 : a.toNat - b.toNat < Nat.pow 2 32 := by omega
    have hRWf : r.wf = true := scalar_wf_ofNat_lt (w := .i32) (by change _ < Nat.pow 2 32; exact hRLt32)
    have hRNat : r.bits.toNat = a.toNat - b.toNat :=
      toNat_bitvec128_of_lt64 (Nat.lt_trans hRLt32 (by decide))
    exact ⟨r, rfl, rfl, hRWf, fun _ => hRNat, evalBinOp_u32_sub hAWf hBWf hBLe hALt⟩
  | false =>
    have hNotLe : ¬ (b.toNat ≤ a.toNat) := by simpa using hLe
    let raw := truncateBits .i32 (bvOfInt 128 (Int.ofNat a.toNat - Int.ofNat b.toNat))
    let r : ScalarVal := ⟨.i32, false, raw⟩
    have hRWf : r.wf = true := by
      show (truncateBits .i32 raw == raw) = true
      have hIdem : truncateBits .i32 raw = raw := by
        have hEq : raw = BitVec.ofNat 128 (bvExtractLsb' 0 32 (bvOfInt 128 (Int.ofNat a.toNat - Int.ofNat b.toNat))).toNat := rfl
        rw [hEq]
        exact truncateBits_ofNat_of_lt .i32 (bvExtractLsb' 0 32 _).isLt
      rw [hIdem]; exact beq_self_eq_true _
    refine ⟨r, rfl, rfl, hRWf, fun h => False.elim (hNotLe h), ?_⟩
    unfold evalBinOp; dsimp only
    rw [ite_bool_false (show BinOp.sub.isShift = false from rfl),
        ite_bool_false (show (!(IntWidth.beq .i32 .i32 && (false == false))) = false from rfl)]
    rw [decodeScalar_unsigned hAWf, decodeScalar_unsigned hBWf]
    unfold evalArithOp truncateScalar
    simp only [BinOp.isUnchecked, BinOp.isOverflowing, Bool.and_false, Bool.false_and,
      Bool.false_eq_true, ↓reduceIte]
    rfl

theorem evalBinOp_u32_sub_wrap_sv {a b : ScalarVal}
    (hAW : a.width = .i32) (hAS : a.signed = false) (hAWf : a.wf = true)
    (hBW : b.width = .i32) (hBS : b.signed = false) (hBWf : b.wf = true) :
    ∃ r : ScalarVal,
      r.width = .i32 ∧ r.signed = false ∧ r.wf = true ∧
      (b.bits.toNat ≤ a.bits.toNat → r.bits.toNat = a.bits.toNat - b.bits.toNat) ∧
      evalBinOp .sub (.scalar a) (.scalar b) = .ok (.scalar r) := by
  cases a with | mk w1 s1 b1 =>
  cases b with | mk w2 s2 b2 =>
  dsimp only at hAW hAS hAWf hBW hBS hBWf
  subst hAW hAS hBW hBS
  exact evalBinOp_u32_sub_wrap hAWf hBWf

theorem evalBinOp_u32_eq_zero_sv {a : ScalarVal}
    (hAW : a.width = .i32) (hAS : a.signed = false) (hAWf : a.wf = true) :
    evalBinOp .eq (.scalar a) (.scalar ⟨.i32, false, BitVec.ofNat 128 0⟩) =
      .ok (.bool (decide (a.bits.toNat = 0))) := by
  cases a with | mk w s b =>
  dsimp only at hAW hAS hAWf; subst hAW hAS
  exact evalBinOp_unsigned_eq (w := .i32) hAWf u32_const_wf_0

theorem evalBinOp_u32_ne_zero_sv {a : ScalarVal}
    (hAW : a.width = .i32) (hAS : a.signed = false) (hAWf : a.wf = true) :
    evalBinOp .ne (.scalar a) (.scalar ⟨.i32, false, BitVec.ofNat 128 0⟩) =
      .ok (.bool (decide (a.bits.toNat ≠ 0))) := by
  cases a with | mk w s b =>
  dsimp only at hAW hAS hAWf; subst hAW hAS
  exact evalBinOp_unsigned_ne (w := .i32) hAWf u32_const_wf_0

local macro "s_call" cid:term "," cbody:term "," eb:term "," es:term "," rv:term ","
    vs:term "," cel:term "," hAdm:term "," hEval:term "," hChkA:term ","
    hG:term "," hTr:term "," hSlot:term "," hDe:term "," hChkR:term : tactic =>
  `(tactic| apply step_call_exec (callee := $cid) (calleeBody := $cbody)
      (endBlk := $eb) (endStmt := $es) (retVal := $rv) (vals := $vs) (calleeEndLocals := $cel)
      rfl rfl rfl rfl rfl rfl rfl $hAdm rfl rfl $hEval rfl rfl $hChkA
      rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl $hG $hTr
      rfl rfl rfl rfl rfl $hSlot $hDe rfl rfl rfl $hChkR rfl rfl)

theorem checkArgsMatch_arena_u32_isize {ptr : PtrVal} {id side : ScalarVal}
    (h1 : checkValV2 (.tuple [.ptr ptr]) Captured.ty_0 = true)
    (h2 : checkValV2 (.scalar id) (.int .i32 false) = true)
    (h3 : checkValV2 (.scalar side) (.int .isize false) = true) :
    checkArgsMatchV2 [.tuple [.ptr ptr], .scalar id, .scalar side]
      [Captured.ty_0, .int .i32 false, .int .isize false] = true := by
  change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true))) = true
  rw [h1, h2, h3]; rfl

theorem checkArgsMatch_arena_u32_isize_u32 {ptr : PtrVal} {id side to : ScalarVal}
    (h1 : checkValV2 (.tuple [.ptr ptr]) Captured.ty_0 = true)
    (h2 : checkValV2 (.scalar id) (.int .i32 false) = true)
    (h3 : checkValV2 (.scalar side) (.int .isize false) = true)
    (h4 : checkValV2 (.scalar to) (.int .i32 false) = true) :
    checkArgsMatchV2 [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to]
      [Captured.ty_0, .int .i32 false, .int .isize false, .int .i32 false] = true := by
  change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))) = true
  rw [h1, h2, h3, h4]; rfl

theorem checkArgsMatch_arena_u32 {ptr : PtrVal} {id : ScalarVal}
    (h1 : checkValV2 (.tuple [.ptr ptr]) Captured.ty_0 = true)
    (h2 : checkValV2 (.scalar id) (.int .i32 false) = true) :
    checkArgsMatchV2 [.tuple [.ptr ptr], .scalar id]
      [Captured.ty_0, .int .i32 false] = true := by
  change (checkValV2 _ _ && (checkValV2 _ _ && true)) = true
  rw [h1, h2]; rfl

theorem checkArgsMatch_arena_u32_u32 {ptr : PtrVal} {id v : ScalarVal}
    (h1 : checkValV2 (.tuple [.ptr ptr]) Captured.ty_0 = true)
    (h2 : checkValV2 (.scalar id) (.int .i32 false) = true)
    (h3 : checkValV2 (.scalar v) (.int .i32 false) = true) :
    checkArgsMatchV2 [.tuple [.ptr ptr], .scalar id, .scalar v]
      [Captured.ty_0, .int .i32 false, .int .i32 false] = true := by
  change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true))) = true
  rw [h1, h2, h3]; rfl

/-! ### Body 13: `step_same_node` -/

theorem step_same_node_exec {entryId : DefId} {callers : List FrameState}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    {cm : CallerMemory} {m0 : MemoryState}
    {ptr : PtrVal} {x : ScalarVal} {nodes limit : Nat}
    (hPtrW : ptr.width = .isize)
    (hXW : x.width = .i32) (hXS : x.signed = false) (hXWf : x.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv0 : Spec.NarrowArenaInv ⟨m0.allocations⟩ ptr nodes limit)
    (hXLt : x.bits.toNat < nodes) :
    ∃ (px py aw bw wx wy : ScalarVal) (m1 m2 : MemoryState) (retLocals : List LocalSlot),
      px.width = .i32 ∧ px.signed = false ∧ px.wf = true ∧ px.bits.toNat < nodes ∧
      py.width = .i32 ∧ py.signed = false ∧ py.wf = true ∧ py.bits.toNat < nodes ∧
      aw.width = .i32 ∧ aw.signed = false ∧ aw.wf = true ∧
      bw.width = .i32 ∧ bw.signed = false ∧ bw.wf = true ∧
      wx.width = .i32 ∧ wx.signed = false ∧ wx.wf = true ∧ Nat.mod wx.bits.toNat Spec.flatSpace ≤ limit ∧
      wy.width = .i32 ∧ wy.signed = false ∧ wy.wf = true ∧ Nat.mod wy.bits.toNat Spec.flatSpace ≤ limit ∧
      px.bits.toNat = Spec.arenaReadLink m0.allocations ptr x.bits.toNat 0 0 ∧
      py.bits.toNat = Spec.arenaReadLink m0.allocations ptr x.bits.toNat 1 0 ∧
      aw.bits.toNat = Spec.arenaReadWidth m2.allocations ptr px.bits.toNat ∧
      bw.bits.toNat = Spec.arenaReadWidth m2.allocations ptr py.bits.toNat ∧
      wx.bits.toNat = Spec.arenaReadWord m2.allocations ptr px.bits.toNat ∧
      wy.bits.toNat = Spec.arenaReadWord m2.allocations ptr py.bits.toNat ∧
      ArenaLinkUpdated m0.allocations m1.allocations ptr px.bits.toNat 0 1 0 ∧
      ArenaLinkUpdated m1.allocations m2.allocations ptr py.bits.toNat 1 1 0 ∧
      Spec.NarrowArenaInv ⟨m2.allocations⟩ ptr nodes limit ∧
      (∀ alloc, alloc ∈ m2.allocations → alloc.allocId ∈ allocIdsOf m0.allocations) ∧
      Trusted.MirSemantics.getElem? retLocals 0 =
        some (.immediate (some (.tuple [.scalar px, .scalar py, .scalar aw, .scalar bw, .scalar wx, .scalar wy]))) ∧
      deallocateFrameLocalsV2 m2 retLocals = .ok m2 ∧
      checkValV2 (.tuple [.scalar px, .scalar py, .scalar aw, .scalar bw, .scalar wx, .scalar wy]) Captured.ty_3 = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 13 0 0 (initLocalsLoop Captured.body_13
          [.tuple [.ptr ptr], .scalar x] 0 Captured.body_13.locals)
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m0)
        (stackStateV2 ({ frameV2 13 8 27 retLocals
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m2) := by
  have hInv0C := hInv0
  rcases hInv0 with ⟨hPos, _, _, _⟩
  let s0 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 0⟩
  let s1 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 1⟩
  let z32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 0⟩
  have hZLt : z32.bits.toNat < nodes := by rw [show z32.bits.toNat = 0 from rfl]; omega
  have hChkA := checkValV2_arena hPtrW
  have hChkX := checkValV2_scalar_ok hXW hXS hXWf
  rcases prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m0)
      (id := x) (side := s0) (retDst? := some ⟨3, []⟩) (retTarget? := some 1)
      hPtrW hXW hXS hXWf rfl rfl isize_const_wf_0 hBound64 hInv0C hXLt (by decide) with
    ⟨px, lPx, hPxW, hPxS, hPxWf, hPxLt, hPxRd, hPxSl, hPxDe, hChkPx, hPxTr⟩
  rcases prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m0)
      (id := x) (side := s1) (retDst? := some ⟨6, []⟩) (retTarget? := some 2)
      hPtrW hXW hXS hXWf rfl rfl isize_const_wf_1 hBound64 hInv0C hXLt (by decide) with
    ⟨py, lPy, hPyW, hPyS, hPyWf, hPyLt, hPyRd, hPySl, hPyDe, hChkPy, hPyTr⟩
  rcases set_next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m0)
      (id := px) (side := s0) (to := z32) (retDst? := some ⟨9, []⟩) (retTarget? := some 3)
      hPtrW hPxW hPxS hPxWf rfl rfl isize_const_wf_0 rfl rfl u32_const_wf_0
      hBound64 hInv0C hPxLt (by decide) hZLt with
    ⟨m1, lSn1, hSn1Sl, hSn1De, hIds1, hInv1, hUp1, hSn1Tr⟩
  rcases set_next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m1)
      (id := py) (side := s1) (to := z32) (retDst? := some ⟨12, []⟩) (retTarget? := some 4)
      hPtrW hPyW hPyS hPyWf rfl rfl isize_const_wf_1 rfl rfl u32_const_wf_0
      hBound64 hInv1 hPyLt (by decide) hZLt with
    ⟨m2, lSn2, hSn2Sl, hSn2De, hIds2, hInv2, hUp2, hSn2Tr⟩
  rcases width_exec (entryId := entryId) (callers := _) (cm := cm) (m := m2)
      (id := px) (retDst? := some ⟨15, []⟩) (retTarget? := some 5)
      hPtrW hPxW hPxS hPxWf hBound64 hInv2 hPxLt with
    ⟨aw, lAw, hAwW, hAwS, hAwWf, hAwRd, hAwSl, hAwDe, hChkAw, hAwTr⟩
  rcases width_exec (entryId := entryId) (callers := _) (cm := cm) (m := m2)
      (id := py) (retDst? := some ⟨18, []⟩) (retTarget? := some 6)
      hPtrW hPyW hPyS hPyWf hBound64 hInv2 hPyLt with
    ⟨bw, lBw, hBwW, hBwS, hBwWf, hBwRd, hBwSl, hBwDe, hChkBw, hBwTr⟩
  rcases word_exec (entryId := entryId) (callers := _) (cm := cm) (m := m2)
      (id := px) (retDst? := some ⟨21, []⟩) (retTarget? := some 7)
      hPtrW hPxW hPxS hPxWf hBound64 hInv2 hPxLt with
    ⟨wx, lWx, hWxW, hWxS, hWxWf, hWxMod, hWxRd, hWxSl, hWxDe, hChkWx, hWxTr⟩
  rcases word_exec (entryId := entryId) (callers := _) (cm := cm) (m := m2)
      (id := py) (retDst? := some ⟨24, []⟩) (retTarget? := some 8)
      hPtrW hPyW hPyS hPyWf hBound64 hInv2 hPyLt with
    ⟨wy, lWy, hWyW, hWyS, hWyWf, hWyMod, hWyRd, hWySl, hWyDe, hChkWy, hWyTr⟩
  have hChkRet := checkValV2_ty3 hChkPx hChkPy hChkAw hChkBw hChkWx hChkWy
  have hInitLoc : initLocalsLoop Captured.body_13
      [.tuple [.ptr ptr], .scalar x] 0 Captured.body_13.locals =
      [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := rfl
  refine ⟨px, py, aw, bw, wx, wy, m1, m2,
    [.immediate (some (.tuple [.scalar px, .scalar py, .scalar aw, .scalar bw, .scalar wx, .scalar wy])),
     .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead],
    hPxW, hPxS, hPxWf, hPxLt, hPyW, hPyS, hPyWf, hPyLt,
    hAwW, hAwS, hAwWf, hBwW, hBwS, hBwWf,
    hWxW, hWxS, hWxWf, hWxMod, hWyW, hWyS, hWyWf, hWyMod,
    hPxRd, hPyRd, hAwRd, hBwRd, hWxRd, hWyRd, hUp1, hUp2,
    hInv2, allocIds_trans hIds1 hIds2, rfl, rfl, hChkRet, ?_⟩
  rw [hInitLoc]
  -- bb0: prev(a, x, 0)
  s_live; s_live; s_copy hChkA; s_live; s_copy hChkX
  s_call 1, Captured.body_1, 1, 7, (.scalar px), [.tuple [.ptr ptr], .scalar x, .scalar s0], lPx,
    bodyCallAdmitted_1, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
    (checkArgsMatch_arena_u32_isize hChkA hChkX checkValV2_isize_0),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_1]; exact ⟨nodes, limit, hInv0C, hXLt, by decide⟩)),
    hPxTr, hPxSl, hPxDe, hChkPx
  -- bb1: prev(a, x, 1)
  s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX
  s_call 1, Captured.body_1, 1, 7, (.scalar py), [.tuple [.ptr ptr], .scalar x, .scalar s1], lPy,
    bodyCallAdmitted_1, (by dsimp only [s1]; rw [← truncateBits_isize_1]; rfl),
    (checkArgsMatch_arena_u32_isize hChkA hChkX checkValV2_isize_1),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_1]; exact ⟨nodes, limit, hInv0C, hXLt, by decide⟩)),
    hPyTr, hPySl, hPyDe, hChkPy
  -- bb2: set_next(a, px, 0, 0)
  s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPx
  s_call 4, Captured.body_4, 1, 7, .unit, [.tuple [.ptr ptr], .scalar px, .scalar s0, .scalar z32], lSn1,
    bodyCallAdmitted_4, (by dsimp only [s0, z32]; rw [← truncateBits_isize_0, ← truncateBits_u32_0]; rfl),
    (checkArgsMatch_arena_u32_isize_u32 hChkA hChkPx checkValV2_isize_0 checkValV2_u32_0),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_4]; exact ⟨nodes, limit, hInv0C, hPxLt, by decide, hZLt⟩)),
    hSn1Tr, hSn1Sl, hSn1De, rfl
  -- bb3: set_next(a, py, 1, 0)
  s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPy
  s_call 4, Captured.body_4, 1, 7, .unit, [.tuple [.ptr ptr], .scalar py, .scalar s1, .scalar z32], lSn2,
    bodyCallAdmitted_4, (by dsimp only [s1, z32]; rw [← truncateBits_isize_1, ← truncateBits_u32_0]; rfl),
    (checkArgsMatch_arena_u32_isize_u32 hChkA hChkPy checkValV2_isize_1 checkValV2_u32_0),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_4]; exact ⟨nodes, limit, hInv1, hPyLt, by decide, hZLt⟩)),
    hSn2Tr, hSn2Sl, hSn2De, rfl
  -- bb4: width(a, px)
  s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPx
  s_call 5, Captured.body_5, 1, 4, (.scalar aw), [.tuple [.ptr ptr], .scalar px], lAw,
    bodyCallAdmitted_5, rfl, (checkArgsMatch_arena_u32 hChkA hChkPx),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_5]; exact ⟨nodes, limit, hInv2, hPxLt⟩)),
    hAwTr, hAwSl, hAwDe, hChkAw
  -- bb5: width(a, py)
  s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPy
  s_call 5, Captured.body_5, 1, 4, (.scalar bw), [.tuple [.ptr ptr], .scalar py], lBw,
    bodyCallAdmitted_5, rfl, (checkArgsMatch_arena_u32 hChkA hChkPy),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_5]; exact ⟨nodes, limit, hInv2, hPyLt⟩)),
    hBwTr, hBwSl, hBwDe, hChkBw
  -- bb6: word(a, px)
  s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPx
  s_call 7, Captured.body_7, 1, 4, (.scalar wx), [.tuple [.ptr ptr], .scalar px], lWx,
    bodyCallAdmitted_7, rfl, (checkArgsMatch_arena_u32 hChkA hChkPx),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_7]; exact ⟨nodes, limit, hInv2, hPxLt⟩)),
    hWxTr, hWxSl, hWxDe, hChkWx
  -- bb7: word(a, py)
  s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPy
  s_call 7, Captured.body_7, 1, 4, (.scalar wy), [.tuple [.ptr ptr], .scalar py], lWy,
    bodyCallAdmitted_7, rfl, (checkArgsMatch_arena_u32 hChkA hChkPy),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_7]; exact ⟨nodes, limit, hInv2, hPyLt⟩)),
    hWyTr, hWySl, hWyDe, hChkWy
  -- bb8: pack ty_3 and return
  s_dead; s_dead
  s_live; s_copy hChkPx; s_live; s_copy hChkPy; s_live; s_copy hChkAw
  s_live; s_copy hChkBw; s_live; s_copy hChkWx; s_live; s_copy hChkWy
  apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct rfl rfl rfl hChkRet); exact hChkRet; rfl; rfl; rfl
  s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead
  exact .refl _

theorem body13_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_13 q)
    (hSafe : Spec.stepSameSafety q) :
    match q.args with
    | [.tuple [.ptr ptr], .scalar x] =>
      WellFormedV2 (prog 13) q ∧ CallSiteSafetyV2 (prog 13) Spec.safetyPre q ∧
      ∀ nodes limit,
        Spec.NarrowArenaInv q.callerMem ptr nodes limit → x.bits.toNat < nodes →
        ∃ (px py aw bw wx wy : ScalarVal) (cm' : CallerMemory),
          px.bits.toNat < nodes ∧ py.bits.toNat < nodes ∧
          Nat.mod wx.bits.toNat Spec.flatSpace ≤ limit ∧ Nat.mod wy.bits.toNat Spec.flatSpace ≤ limit ∧
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          BehaviorV2 (prog 13) q (.returned ⟨.tuple [.scalar px, .scalar py, .scalar aw, .scalar bw, .scalar wx, .scalar wy], cm'⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.stepSameSafety at hSafe; dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar x], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1; unfold checkArgsMatchV2 at hChk
    have h1 := Bool.and_eq_true_iff.mp hChk; have h2 := Bool.and_eq_true_iff.mp h1.2
    have hPtrW := ptr_width_of_check_arena h1.1
    rcases scalar_fields_of_check h2.1 with ⟨hXW, hXS, hXWf⟩
    have hRun : ∀ nodes limit, Spec.NarrowArenaInv cm ptr nodes limit → x.bits.toNat < nodes →
        ∃ (px py aw bw wx wy : ScalarVal) (cm' : CallerMemory),
          px.bits.toNat < nodes ∧ py.bits.toNat < nodes ∧
          Nat.mod wx.bits.toNat Spec.flatSpace ≤ limit ∧ Nat.mod wy.bits.toNat Spec.flatSpace ≤ limit ∧
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          WellFormedV2 (prog 13) ⟨[.tuple [.ptr ptr], .scalar x], cm⟩ ∧
          BehaviorV2 (prog 13) ⟨[.tuple [.ptr ptr], .scalar x], cm⟩
            (.returned ⟨.tuple [.scalar px, .scalar py, .scalar aw, .scalar bw, .scalar wx, .scalar wy], cm'⟩) ∧
          CallSiteSafetyV2 (prog 13) Spec.safetyPre ⟨[.tuple [.ptr ptr], .scalar x], cm⟩ := by
      intro nodes limit hInv hXLt
      have hBound64 := arena_offset_bound64 hCM hInv
      have hInvO := hInv; rcases hInv with ⟨_, _, _, hR⟩
      cases hAid : ptr.allocId with
      | none => rw [hAid] at hR; exact False.elim hR
      | some aid =>
        rw [hAid] at hR; rcases hR with ⟨a, hFind, _⟩
        have hEntryMem : entryMemoryForArgsV2 cm ((Captured.body_13.locals.drop 1).take Captured.body_13.argumentCount)
            [.tuple [.ptr ptr], .scalar x] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_arena_find (rest := [x]) hAid hFind
        have hInit : initStateV2 (prog 13) ⟨[.tuple [.ptr ptr], .scalar x], cm⟩ =
            .ok (stateV2 (frameV2 13 0 0 (initLocalsLoop Captured.body_13 [.tuple [.ptr ptr], .scalar x] 0 Captured.body_13.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 13, Captured.body_13⟩ rfl
            (bodyStaticAdmittedV2_entryProg 13 body_adm_13) hValid
          rw [hEntryMem] at h; exact h
        rcases step_same_node_exec (entryId := 13) (callers := []) (retDst? := none) (retTarget? := none)
            (cm := cm) (m0 := entryMemoryWithCaller cm) hPtrW hXW hXS hXWf hBound64 hInvO hXLt with
          ⟨px, py, aw, bw, wx, wy, _, m2, rl, _, _, _, hPxLt, _, _, _, hPyLt, _, _, _, _, _, _,
           _, _, _, hWxMod, _, _, _, hWyMod, _, _, _, _, _, _, _, _, hInv2, hIds, hSl, _, _, hTr⟩
        have hDone : evalStepV2 (prog 13) (stateV2 (frameV2 13 8 27 rl) cm m2) =
            .done (.returned ⟨.tuple [.scalar px, .scalar py, .scalar aw, .scalar bw, .scalar wx, .scalar wy], extractCallerMemory cm m2⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl hSl rfl rfl rfl rfl hIds rfl
        rcases (hTr.to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with ⟨hWF, hBeh, hCS⟩
        exact ⟨px, py, aw, bw, wx, wy, extractCallerMemory cm m2, hPxLt, hPyLt, hWxMod, hWyMod,
          narrowArenaInv_extractCaller hInvO hInv2, hWF, hBeh, hCS⟩
    rcases hSafe with ⟨n0, l0, hI0, hX0⟩
    rcases hRun n0 l0 hI0 hX0 with ⟨_, _, _, _, _, _, _, _, _, _, _, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun n l hI hX =>
      let ⟨px, py, aw, bw, wx, wy, cm', h1, h2, h3, h4, h5, _, hB, _⟩ := hRun n l hI hX
      ⟨px, py, aw, bw, wx, wy, cm', h1, h2, h3, h4, h5, hB⟩⟩

/-! ### Body 14: `step_aw_lt_bw` -/

theorem step_aw_lt_bw_exec {entryId : DefId} {callers : List FrameState}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    {cm : CallerMemory} {m0 : MemoryState}
    {ptr : PtrVal} {x y aw bw word : ScalarVal} {nodes limit : Nat}
    (hPtrW : ptr.width = .isize)
    (hXW : x.width = .i32) (hXS : x.signed = false) (hXWf : x.wf = true)
    (hYW : y.width = .i32) (hYS : y.signed = false) (hYWf : y.wf = true)
    (hAwW : aw.width = .i32) (hAwS : aw.signed = false) (hAwWf : aw.wf = true)
    (hBwW : bw.width = .i32) (hBwS : bw.signed = false) (hBwWf : bw.wf = true)
    (hWW : word.width = .i32) (hWS : word.signed = false) (hWWf : word.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv0 : Spec.NarrowArenaInv ⟨m0.allocations⟩ ptr nodes limit)
    (hXLt : x.bits.toNat < nodes) (hYLt : y.bits.toNat < nodes)
    (hWMod : Nat.mod word.bits.toNat Spec.flatSpace ≤ limit) :
    ∃ (nx naw nbw nwx : ScalarVal) (m1 m2 m3 m4 m5 m6 m7 : MemoryState) (retLocals : List LocalSlot),
      nx.width = .i32 ∧ nx.signed = false ∧ nx.wf = true ∧ nx.bits.toNat < nodes ∧
      naw.width = .i32 ∧ naw.signed = false ∧ naw.wf = true ∧
      nbw.width = .i32 ∧ nbw.signed = false ∧ nbw.wf = true ∧
      nwx.width = .i32 ∧ nwx.signed = false ∧ nwx.wf = true ∧ Nat.mod nwx.bits.toNat Spec.flatSpace ≤ limit ∧
      (aw.bits.toNat ≤ bw.bits.toNat → nbw.bits.toNat = bw.bits.toNat - aw.bits.toNat) ∧
      (let px := Spec.arenaReadLink m0.allocations ptr x.bits.toNat 0 0
       let ny := Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1
       nx.bits.toNat = (if ny = 0 then x.bits.toNat else px) ∧
       naw.bits.toNat = (if ny = 0 then aw.bits.toNat else Spec.arenaReadWidth m7.allocations ptr px) ∧
       nwx.bits.toNat = (if ny = 0 then word.bits.toNat else Spec.arenaReadWord m7.allocations ptr px) ∧
       ArenaLinkUpdated m0.allocations m1.allocations ptr px 0 1 0 ∧
       ArenaLinkUpdated m1.allocations m2.allocations ptr x.bits.toNat 0 0 y.bits.toNat ∧
       ArenaLinkUpdated m2.allocations m3.allocations ptr x.bits.toNat 0 1 ny ∧
       ArenaLinkUpdated m3.allocations m4.allocations ptr y.bits.toNat 0 1 x.bits.toNat ∧
       ((ny = 0 ∧ m5.allocations = m4.allocations) ∨
        (ny ≠ 0 ∧ ArenaLinkUpdated m4.allocations m5.allocations ptr ny 0 0 x.bits.toNat)) ∧
       ArenaU32Updated m5.allocations m6.allocations ptr x.bits.toNat 2 aw.bits.toNat ∧
       ArenaU32Updated m6.allocations m7.allocations ptr x.bits.toNat 3 word.bits.toNat) ∧
      Spec.NarrowArenaInv ⟨m7.allocations⟩ ptr nodes limit ∧
      (∀ alloc, alloc ∈ m7.allocations → alloc.allocId ∈ allocIdsOf m0.allocations) ∧
      Trusted.MirSemantics.getElem? retLocals 0 =
        some (.immediate (some (.tuple [.scalar nx, .scalar naw, .scalar nbw, .scalar nwx]))) ∧
      deallocateFrameLocalsV2 m7 retLocals = .ok m7 ∧
      checkValV2 (.tuple [.scalar nx, .scalar naw, .scalar nbw, .scalar nwx]) Captured.ty_4 = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 14 0 0 (initLocalsLoop Captured.body_14
          [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word] 0 Captured.body_14.locals)
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m0)
        (stackStateV2 ({ frameV2 14 17 4 retLocals
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m7) := by
  have hInv0C := hInv0; rcases hInv0 with ⟨hPos, _, _, _⟩
  let s0 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 0⟩
  let z32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 0⟩
  have hZLt : z32.bits.toNat < nodes := by rw [show z32.bits.toNat = 0 from rfl]; omega
  have hChkA := checkValV2_arena hPtrW
  have hChkX := checkValV2_scalar_ok hXW hXS hXWf
  have hChkY := checkValV2_scalar_ok hYW hYS hYWf
  have hChkAw := checkValV2_scalar_ok hAwW hAwS hAwWf
  have hChkBw := checkValV2_scalar_ok hBwW hBwS hBwWf
  have hChkW := checkValV2_scalar_ok hWW hWS hWWf
  rcases prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m0)
      (id := x) (side := s0) (retDst? := some ⟨7, []⟩) (retTarget? := some 1)
      hPtrW hXW hXS hXWf rfl rfl isize_const_wf_0 hBound64 hInv0C hXLt (by decide) with
    ⟨px, lPx, hPxW, hPxS, hPxWf, hPxLt, hPxRd, hPxSl, hPxDe, hChkPx, hPxTr⟩
  rcases set_next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m0)
      (id := px) (side := s0) (to := z32) (retDst? := some ⟨10, []⟩) (retTarget? := some 2)
      hPtrW hPxW hPxS hPxWf rfl rfl isize_const_wf_0 rfl rfl u32_const_wf_0
      hBound64 hInv0C hPxLt (by decide) hZLt with
    ⟨m1, l1, hSl1, hDe1, hIds1, hInv1, hUp1, hTr1⟩
  rcases next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m1)
      (id := y) (side := s0) (retDst? := some ⟨13, []⟩) (retTarget? := some 3)
      hPtrW hYW hYS hYWf rfl rfl isize_const_wf_0 hBound64 hInv1 hYLt (by decide) with
    ⟨ny, lNy, hNyW, hNyS, hNyWf, hNyLt, hNyRd, hNySl, hNyDe, hChkNy, hNyTr⟩
  rcases set_prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m1)
      (id := x) (side := s0) (to := y) (retDst? := some ⟨16, []⟩) (retTarget? := some 4)
      hPtrW hXW hXS hXWf rfl rfl isize_const_wf_0 hYW hYS hYWf
      hBound64 hInv1 hXLt (by decide) hYLt with
    ⟨m2, l2, hSl2, hDe2, hIds2, hInv2, hUp2, hTr2⟩
  rcases set_next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m2)
      (id := x) (side := s0) (to := ny) (retDst? := some ⟨20, []⟩) (retTarget? := some 5)
      hPtrW hXW hXS hXWf rfl rfl isize_const_wf_0 hNyW hNyS hNyWf
      hBound64 hInv2 hXLt (by decide) hNyLt with
    ⟨m3, l3, hSl3, hDe3, hIds3, hInv3, hUp3, hTr3⟩
  rcases set_next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m3)
      (id := y) (side := s0) (to := x) (retDst? := some ⟨24, []⟩) (retTarget? := some 6)
      hPtrW hYW hYS hYWf rfl rfl isize_const_wf_0 hXW hXS hXWf
      hBound64 hInv3 hYLt (by decide) hXLt with
    ⟨m4, l4, hSl4, hDe4, hIds4, hInv4, hUp4, hTr4⟩
  have hNeNy : evalBinOp .ne (.scalar ny) (.scalar z32) = .ok (.bool (decide (ny.bits.toNat ≠ 0))) :=
    evalBinOp_u32_ne_zero_sv hNyW hNyS hNyWf
  have hEqNy : evalBinOp .eq (.scalar ny) (.scalar z32) = .ok (.bool (decide (ny.bits.toNat = 0))) :=
    evalBinOp_u32_eq_zero_sv hNyW hNyS hNyWf
  rcases evalBinOp_u32_sub_wrap_sv hBwW hBwS hBwWf hAwW hAwS hAwWf with ⟨nbw, hNbwW, hNbwS, hNbwWf, hNbwSub, hOpSub⟩
  have hChkNbw := checkValV2_scalar_ok hNbwW hNbwS hNbwWf
  have hInitLoc : initLocalsLoop Captured.body_14
      [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word] 0 Captured.body_14.locals =
      [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
       .immediate (some (.scalar y)), .immediate (some (.scalar aw)),
       .immediate (some (.scalar bw)), .immediate (some (.scalar word)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := rfl
  -- Shared prefix bb0 -> bb6 (right before switchInt on ny != 0)
  have hPre6 : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 ({ frameV2 14 0 0 (initLocalsLoop Captured.body_14
        [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word] 0 Captured.body_14.locals)
        with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m0)
      (stackStateV2 ({ frameV2 14 6 9
        [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
         .immediate (some (.scalar y)), .immediate (some (.scalar aw)),
         .immediate (some (.scalar bw)), .immediate (some (.scalar word)),
         .immediate (some (.scalar px)), .dead, .dead, .dead, .dead, .dead,
         .immediate (some (.scalar ny)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead,
         .immediate (some .unit), .immediate (some (.bool (decide (ny.bits.toNat ≠ 0)))), .immediate none,
         LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]
        with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m4) := by
    rw [hInitLoc]
    s_live; s_live; s_copy hChkA; s_live; s_copy hChkX
    s_call 1, Captured.body_1, 1, 7, (.scalar px), [.tuple [.ptr ptr], .scalar x, .scalar s0], lPx,
      bodyCallAdmitted_1, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
      (checkArgsMatch_arena_u32_isize hChkA hChkX checkValV2_isize_0),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_1]; exact ⟨nodes, limit, hInv0C, hXLt, by decide⟩)),
      hPxTr, hPxSl, hPxDe, hChkPx
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPx
    s_call 4, Captured.body_4, 1, 7, .unit, [.tuple [.ptr ptr], .scalar px, .scalar s0, .scalar z32], l1,
      bodyCallAdmitted_4, (by dsimp only [s0, z32]; rw [← truncateBits_isize_0, ← truncateBits_u32_0]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkPx checkValV2_isize_0 checkValV2_u32_0),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_4]; exact ⟨nodes, limit, hInv0C, hPxLt, by decide, hZLt⟩)),
      hTr1, hSl1, hDe1, rfl
    s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkY
    s_call 2, Captured.body_2, 1, 7, (.scalar ny), [.tuple [.ptr ptr], .scalar y, .scalar s0], lNy,
      bodyCallAdmitted_2, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
      (checkArgsMatch_arena_u32_isize hChkA hChkY checkValV2_isize_0),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_2]; exact ⟨nodes, limit, hInv1, hYLt, by decide⟩)),
      hNyTr, hNySl, hNyDe, hChkNy
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkY
    s_call 3, Captured.body_3, 1, 7, .unit, [.tuple [.ptr ptr], .scalar x, .scalar s0, .scalar y], l2,
      bodyCallAdmitted_3, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkX checkValV2_isize_0 hChkY),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInv1, hXLt, by decide, hYLt⟩)),
      hTr2, hSl2, hDe2, rfl
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkNy
    s_call 4, Captured.body_4, 1, 7, .unit, [.tuple [.ptr ptr], .scalar x, .scalar s0, .scalar ny], l3,
      bodyCallAdmitted_4, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkX checkValV2_isize_0 hChkNy),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_4]; exact ⟨nodes, limit, hInv2, hXLt, by decide, hNyLt⟩)),
      hTr3, hSl3, hDe3, rfl
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkY; s_live; s_copy hChkX
    s_call 4, Captured.body_4, 1, 7, .unit, [.tuple [.ptr ptr], .scalar y, .scalar s0, .scalar x], l4,
      bodyCallAdmitted_4, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkY checkValV2_isize_0 hChkX),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_4]; exact ⟨nodes, limit, hInv3, hYLt, by decide, hXLt⟩)),
      hTr4, hSl4, hDe4, rfl
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_live; s_copy hChkNy
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hNeNy); exact (checkValV2_bool _); rfl; rfl; rfl
    exact .refl _
  have hIds04 := allocIds_trans (allocIds_trans hIds1 hIds2) (allocIds_trans hIds3 hIds4)
  cases hNyZ : decide (ny.bits.toNat = 0) with
  | true =>
    have hNy0 : ny.bits.toNat = 0 := by simpa using hNyZ
    have hNeF : decide (ny.bits.toNat ≠ 0) = false := by simp [hNy0]
    rw [hNeF] at hPre6; rw [hNyZ] at hEqNy
    rcases set_width_exec (entryId := entryId) (callers := _) (cm := cm) (m := m4)
        (id := x) (v := aw) (retDst? := some ⟨35, []⟩) (retTarget? := some 11)
        hPtrW hXW hXS hXWf hAwW hAwS hAwWf hBound64 hInv4 hXLt with
      ⟨m6, l6, hSl6, hDe6, hIds6, hInv6, hUp6, hTr6⟩
    rcases set_word_exec (entryId := entryId) (callers := _) (cm := cm) (m := m6)
        (id := x) (w := word) (retDst? := some ⟨39, []⟩) (retTarget? := some 12)
        hPtrW hXW hXS hXWf hWW hWS hWWf hBound64 hInv6 hXLt hWMod with
      ⟨m7, l7, hSl7, hDe7, hIds7, hInv7, hUp7, hTr7⟩
    have hChkRet := checkValV2_ty4 hChkX hChkAw hChkNbw hChkW
    refine ⟨x, aw, nbw, word, m1, m2, m3, m4, m4, m6, m7,
      [.immediate (some (.tuple [.scalar x, .scalar aw, .scalar nbw, .scalar word])),
       .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
       .immediate (some (.scalar y)), .immediate (some (.scalar aw)),
       .immediate (some (.scalar bw)), .immediate (some (.scalar word)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead],
      hXW, hXS, hXWf, hXLt, hAwW, hAwS, hAwWf, hNbwW, hNbwS, hNbwWf,
      hWW, hWS, hWWf, hWMod, hNbwSub,
      ⟨by have hN : ny.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNyRd; rw [← hN, hNy0]; rfl,
       by have hN : ny.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNyRd; rw [← hN, hNy0]; rfl,
       by have hN : ny.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNyRd; rw [← hN, hNy0]; rfl,
       by have hP : px.bits.toNat = Spec.arenaReadLink m0.allocations ptr x.bits.toNat 0 0 := hPxRd; rw [← hP]; exact hUp1,
       hUp2,
       by have hN : ny.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNyRd; rw [← hN]; exact hUp3,
       hUp4,
       .inl ⟨by have hN : ny.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNyRd; rw [← hN]; exact hNy0, rfl⟩,
       hUp6, hUp7⟩,
      hInv7, allocIds_trans hIds04 (allocIds_trans hIds6 hIds7), rfl, rfl, hChkRet, hPre6.trans ?_⟩
    apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
    s_dead; s_copy rfl; s_goto
    -- bb10: set_width(a, x, aw)
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkAw
    s_call 6, Captured.body_6, 1, 6, .unit, [.tuple [.ptr ptr], .scalar x, .scalar aw], l6,
      bodyCallAdmitted_6, rfl, (checkArgsMatch_arena_u32_u32 hChkA hChkX hChkAw),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_6]; exact ⟨nodes, limit, hInv4, hXLt⟩)),
      hTr6, hSl6, hDe6, rfl
    -- bb11: set_word(a, x, word)
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkW
    s_call 8, Captured.body_8, 1, 6, .unit, [.tuple [.ptr ptr], .scalar x, .scalar word], l7,
      bodyCallAdmitted_8, rfl, (checkArgsMatch_arena_u32_u32 hChkA hChkX hChkW),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_8]; exact ⟨nodes, limit, hInv6, hXLt, hWMod⟩)),
      hTr7, hSl7, hDe7, rfl
    -- bb12: bw - aw, ny == 0 (true) -> bb13 -> bb17
    s_dead; s_dead; s_dead; s_dead
    s_live; s_live; s_copy hChkBw; s_live; s_copy hChkAw
    s_binop hOpSub, hChkNbw; s_dead; s_dead
    s_live; s_live; s_copy hChkNy
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hEqNy); exact (checkValV2_bool true); rfl; rfl; rfl
    apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
    s_dead; s_live; s_copy hChkX; s_live; s_copy hChkAw; s_live; s_copy hChkNbw; s_live; s_copy hChkW
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct rfl rfl rfl hChkRet); exact hChkRet; rfl; rfl; rfl
    s_dead; s_dead; s_dead; s_dead; s_goto
    s_dead; s_dead; s_dead; s_dead; exact .refl _
  | false =>
    have hNyNe : ny.bits.toNat ≠ 0 := by simpa using hNyZ
    have hNeT : decide (ny.bits.toNat ≠ 0) = true := by simp [hNyNe]
    rw [hNeT] at hPre6; rw [hNyZ] at hEqNy
    rcases set_prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m4)
        (id := ny) (side := s0) (to := x) (retDst? := some ⟨31, []⟩) (retTarget? := some 8)
        hPtrW hNyW hNyS hNyWf rfl rfl isize_const_wf_0 hXW hXS hXWf
        hBound64 hInv4 hNyLt (by decide) hXLt with
      ⟨m5, l5, hSl5, hDe5, hIds5, hInv5, hUp5, hTr5⟩
    rcases set_width_exec (entryId := entryId) (callers := _) (cm := cm) (m := m5)
        (id := x) (v := aw) (retDst? := some ⟨35, []⟩) (retTarget? := some 11)
        hPtrW hXW hXS hXWf hAwW hAwS hAwWf hBound64 hInv5 hXLt with
      ⟨m6, l6, hSl6, hDe6, hIds6, hInv6, hUp6, hTr6⟩
    rcases set_word_exec (entryId := entryId) (callers := _) (cm := cm) (m := m6)
        (id := x) (w := word) (retDst? := some ⟨39, []⟩) (retTarget? := some 12)
        hPtrW hXW hXS hXWf hWW hWS hWWf hBound64 hInv6 hXLt hWMod with
      ⟨m7, l7, hSl7, hDe7, hIds7, hInv7, hUp7, hTr7⟩
    rcases width_exec (entryId := entryId) (callers := _) (cm := cm) (m := m7)
        (id := px) (retDst? := some ⟨52, []⟩) (retTarget? := some 15)
        hPtrW hPxW hPxS hPxWf hBound64 hInv7 hPxLt with
      ⟨naw, lNaw, hNawW, hNawS, hNawWf, hNawRd, hNawSl, hNawDe, hChkNaw, hNawTr⟩
    rcases word_exec (entryId := entryId) (callers := _) (cm := cm) (m := m7)
        (id := px) (retDst? := some ⟨55, []⟩) (retTarget? := some 16)
        hPtrW hPxW hPxS hPxWf hBound64 hInv7 hPxLt with
      ⟨nwx, lNwx, hNwxW, hNwxS, hNwxWf, hNwxMod, hNwxRd, hNwxSl, hNwxDe, hChkNwx, hNwxTr⟩
    have hChkRet := checkValV2_ty4 hChkPx hChkNaw hChkNbw hChkNwx
    refine ⟨px, naw, nbw, nwx, m1, m2, m3, m4, m5, m6, m7,
      [.immediate (some (.tuple [.scalar px, .scalar naw, .scalar nbw, .scalar nwx])),
       .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
       .immediate (some (.scalar y)), .immediate (some (.scalar aw)),
       .immediate (some (.scalar bw)), .immediate (some (.scalar word)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead],
      hPxW, hPxS, hPxWf, hPxLt, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
      hNwxW, hNwxS, hNwxWf, hNwxMod, hNbwSub,
      ⟨by have hN : ny.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNyRd; have hP : px.bits.toNat = Spec.arenaReadLink m0.allocations ptr x.bits.toNat 0 0 := hPxRd; rw [← hN, ← hP]; simp [hNyNe],
       by have hN : ny.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNyRd; have hP : px.bits.toNat = Spec.arenaReadLink m0.allocations ptr x.bits.toNat 0 0 := hPxRd; rw [← hN, ← hP]; simp [hNyNe, hNawRd],
       by have hN : ny.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNyRd; have hP : px.bits.toNat = Spec.arenaReadLink m0.allocations ptr x.bits.toNat 0 0 := hPxRd; rw [← hN, ← hP]; simp [hNyNe, hNwxRd],
       by have hP : px.bits.toNat = Spec.arenaReadLink m0.allocations ptr x.bits.toNat 0 0 := hPxRd; rw [← hP]; exact hUp1,
       hUp2,
       by have hN : ny.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNyRd; rw [← hN]; exact hUp3,
       hUp4,
       .inr ⟨by have hN : ny.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNyRd; rw [← hN]; exact hNyNe,
             by have hN : ny.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNyRd; rw [← hN]; exact hUp5⟩,
       hUp6, hUp7⟩,
      hInv7, allocIds_trans hIds04 (allocIds_trans hIds5 (allocIds_trans hIds6 hIds7)), rfl, rfl, hChkRet, hPre6.trans ?_⟩
    apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
    -- bb7: set_prev(a, ny, 0, x)
    s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkNy; s_live; s_copy hChkX
    s_call 3, Captured.body_3, 1, 7, .unit, [.tuple [.ptr ptr], .scalar ny, .scalar s0, .scalar x], l5,
      bodyCallAdmitted_3, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkNy checkValV2_isize_0 hChkX),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInv4, hNyLt, by decide, hXLt⟩)),
      hTr5, hSl5, hDe5, rfl
    s_dead; s_dead; s_dead; s_dead; s_copy rfl; s_goto
    -- bb10: set_width(a, x, aw)
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkAw
    s_call 6, Captured.body_6, 1, 6, .unit, [.tuple [.ptr ptr], .scalar x, .scalar aw], l6,
      bodyCallAdmitted_6, rfl, (checkArgsMatch_arena_u32_u32 hChkA hChkX hChkAw),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_6]; exact ⟨nodes, limit, hInv5, hXLt⟩)),
      hTr6, hSl6, hDe6, rfl
    -- bb11: set_word(a, x, word)
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkW
    s_call 8, Captured.body_8, 1, 6, .unit, [.tuple [.ptr ptr], .scalar x, .scalar word], l7,
      bodyCallAdmitted_8, rfl, (checkArgsMatch_arena_u32_u32 hChkA hChkX hChkW),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_8]; exact ⟨nodes, limit, hInv6, hXLt, hWMod⟩)),
      hTr7, hSl7, hDe7, rfl
    -- bb12: bw - aw, ny == 0 (false) -> bb14 -> bb15 -> bb16 -> bb17
    s_dead; s_dead; s_dead; s_dead
    s_live; s_live; s_copy hChkBw; s_live; s_copy hChkAw
    s_binop hOpSub, hChkNbw; s_dead; s_dead
    s_live; s_live; s_copy hChkNy
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hEqNy); exact (checkValV2_bool false); rfl; rfl; rfl
    apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
    -- bb14: width(a, px)
    s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPx
    s_call 5, Captured.body_5, 1, 4, (.scalar naw), [.tuple [.ptr ptr], .scalar px], lNaw,
      bodyCallAdmitted_5, rfl, (checkArgsMatch_arena_u32 hChkA hChkPx),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_5]; exact ⟨nodes, limit, hInv7, hPxLt⟩)),
      hNawTr, hNawSl, hNawDe, hChkNaw
    -- bb15: word(a, px)
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPx
    s_call 7, Captured.body_7, 1, 4, (.scalar nwx), [.tuple [.ptr ptr], .scalar px], lNwx,
      bodyCallAdmitted_7, rfl, (checkArgsMatch_arena_u32 hChkA hChkPx),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_7]; exact ⟨nodes, limit, hInv7, hPxLt⟩)),
      hNwxTr, hNwxSl, hNwxDe, hChkNwx
    -- bb16 -> bb17
    s_dead; s_dead; s_live; s_copy hChkPx; s_live; s_copy hChkNaw; s_live; s_copy hChkNbw; s_live; s_copy hChkNwx
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct rfl rfl rfl hChkRet); exact hChkRet; rfl; rfl; rfl
    s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_goto
    s_dead; s_dead; s_dead; s_dead; exact .refl _

theorem body14_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_14 q)
    (hSafe : Spec.stepLtGtSafety q) :
    match q.args with
    | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar _, .scalar _, .scalar word] =>
      WellFormedV2 (prog 14) q ∧ CallSiteSafetyV2 (prog 14) Spec.safetyPre q ∧
      ∀ nodes limit,
        Spec.NarrowArenaInv q.callerMem ptr nodes limit →
        x.bits.toNat < nodes → y.bits.toNat < nodes → Nat.mod word.bits.toNat Spec.flatSpace ≤ limit →
        ∃ (nId naw nbw nw : ScalarVal) (cm' : CallerMemory),
          nId.bits.toNat < nodes ∧ Nat.mod nw.bits.toNat Spec.flatSpace ≤ limit ∧
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          BehaviorV2 (prog 14) q (.returned ⟨.tuple [.scalar nId, .scalar naw, .scalar nbw, .scalar nw], cm'⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.stepLtGtSafety at hSafe; dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1; unfold checkArgsMatchV2 at hChk
    have h1 := Bool.and_eq_true_iff.mp hChk; have h2 := Bool.and_eq_true_iff.mp h1.2
    have h3 := Bool.and_eq_true_iff.mp h2.2; have h4 := Bool.and_eq_true_iff.mp h3.2
    have h5 := Bool.and_eq_true_iff.mp h4.2; have h6 := Bool.and_eq_true_iff.mp h5.2
    have hPtrW := ptr_width_of_check_arena h1.1
    rcases scalar_fields_of_check h2.1 with ⟨hXW, hXS, hXWf⟩
    rcases scalar_fields_of_check h3.1 with ⟨hYW, hYS, hYWf⟩
    rcases scalar_fields_of_check h4.1 with ⟨hAwW, hAwS, hAwWf⟩
    rcases scalar_fields_of_check h5.1 with ⟨hBwW, hBwS, hBwWf⟩
    rcases scalar_fields_of_check h6.1 with ⟨hWW, hWS, hWWf⟩
    have hRun : ∀ nodes limit, Spec.NarrowArenaInv cm ptr nodes limit →
        x.bits.toNat < nodes → y.bits.toNat < nodes → Nat.mod word.bits.toNat Spec.flatSpace ≤ limit →
        ∃ (nId naw nbw nw : ScalarVal) (cm' : CallerMemory),
          nId.bits.toNat < nodes ∧ Nat.mod nw.bits.toNat Spec.flatSpace ≤ limit ∧
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          WellFormedV2 (prog 14) ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word], cm⟩ ∧
          BehaviorV2 (prog 14) ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word], cm⟩
            (.returned ⟨.tuple [.scalar nId, .scalar naw, .scalar nbw, .scalar nw], cm'⟩) ∧
          CallSiteSafetyV2 (prog 14) Spec.safetyPre ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word], cm⟩ := by
      intro nodes limit hInv hXLt hYLt hWMod
      have hBound64 := arena_offset_bound64 hCM hInv
      have hInvO := hInv; rcases hInv with ⟨_, _, _, hR⟩
      cases hAid : ptr.allocId with
      | none => rw [hAid] at hR; exact False.elim hR
      | some aid =>
        rw [hAid] at hR; rcases hR with ⟨a, hFind, _⟩
        have hEntryMem : entryMemoryForArgsV2 cm ((Captured.body_14.locals.drop 1).take Captured.body_14.argumentCount)
            [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_arena_find (rest := [x, y, aw, bw, word]) hAid hFind
        have hInit : initStateV2 (prog 14) ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word], cm⟩ =
            .ok (stateV2 (frameV2 14 0 0 (initLocalsLoop Captured.body_14
              [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word] 0 Captured.body_14.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 14, Captured.body_14⟩ rfl
            (bodyStaticAdmittedV2_entryProg 14 body_adm_14) hValid
          rw [hEntryMem] at h; exact h
        rcases step_aw_lt_bw_exec (entryId := 14) (callers := []) (retDst? := none) (retTarget? := none)
            (cm := cm) (m0 := entryMemoryWithCaller cm) hPtrW hXW hXS hXWf hYW hYS hYWf
            hAwW hAwS hAwWf hBwW hBwS hBwWf hWW hWS hWWf hBound64 hInvO hXLt hYLt hWMod with
          ⟨nx, naw, nbw, nwx, _, _, _, _, _, _, m7, rl, _, _, _, hNxLt, _, _, _, _, _, _,
           _, _, _, hNwxMod, _, _, hInv7, hIds, hSl, _, _, hTr⟩
        have hDone : evalStepV2 (prog 14) (stateV2 (frameV2 14 17 4 rl) cm m7) =
            .done (.returned ⟨.tuple [.scalar nx, .scalar naw, .scalar nbw, .scalar nwx], extractCallerMemory cm m7⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl hSl rfl rfl rfl rfl hIds rfl
        rcases (hTr.to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with ⟨hWF, hBeh, hCS⟩
        exact ⟨nx, naw, nbw, nwx, extractCallerMemory cm m7, hNxLt, hNwxMod,
          narrowArenaInv_extractCaller hInvO hInv7, hWF, hBeh, hCS⟩
    rcases hSafe with ⟨n0, l0, hI0, hX0, hY0, hW0⟩
    rcases hRun n0 l0 hI0 hX0 hY0 hW0 with ⟨_, _, _, _, _, _, _, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun n l hI hX hY hW =>
      let ⟨nx, naw, nbw, nw, cm', h1, h2, h3, _, hB, _⟩ := hRun n l hI hX hY hW
      ⟨nx, naw, nbw, nw, cm', h1, h2, h3, hB⟩⟩

/-! ### Body 15: `step_aw_gt_bw` -/

theorem step_aw_gt_bw_exec {entryId : DefId} {callers : List FrameState}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    {cm : CallerMemory} {m0 : MemoryState}
    {ptr : PtrVal} {x y aw bw word : ScalarVal} {nodes limit : Nat}
    (hPtrW : ptr.width = .isize)
    (hXW : x.width = .i32) (hXS : x.signed = false) (hXWf : x.wf = true)
    (hYW : y.width = .i32) (hYS : y.signed = false) (hYWf : y.wf = true)
    (hAwW : aw.width = .i32) (hAwS : aw.signed = false) (hAwWf : aw.wf = true)
    (hBwW : bw.width = .i32) (hBwS : bw.signed = false) (hBwWf : bw.wf = true)
    (hWW : word.width = .i32) (hWS : word.signed = false) (hWWf : word.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv0 : Spec.NarrowArenaInv ⟨m0.allocations⟩ ptr nodes limit)
    (hXLt : x.bits.toNat < nodes) (hYLt : y.bits.toNat < nodes)
    (hWMod : Nat.mod word.bits.toNat Spec.flatSpace ≤ limit) :
    ∃ (ny naw nbw nwy : ScalarVal) (m1 m2 m3 m4 m5 m6 m7 : MemoryState) (retLocals : List LocalSlot),
      ny.width = .i32 ∧ ny.signed = false ∧ ny.wf = true ∧ ny.bits.toNat < nodes ∧
      naw.width = .i32 ∧ naw.signed = false ∧ naw.wf = true ∧
      nbw.width = .i32 ∧ nbw.signed = false ∧ nbw.wf = true ∧
      nwy.width = .i32 ∧ nwy.signed = false ∧ nwy.wf = true ∧ Nat.mod nwy.bits.toNat Spec.flatSpace ≤ limit ∧
      (bw.bits.toNat ≤ aw.bits.toNat → naw.bits.toNat = aw.bits.toNat - bw.bits.toNat) ∧
      (let py := Spec.arenaReadLink m0.allocations ptr y.bits.toNat 1 0
       let nx := Spec.arenaReadLink m1.allocations ptr x.bits.toNat 1 1
       ny.bits.toNat = (if nx = 0 then y.bits.toNat else py) ∧
       nbw.bits.toNat = (if nx = 0 then bw.bits.toNat else Spec.arenaReadWidth m7.allocations ptr py) ∧
       nwy.bits.toNat = (if nx = 0 then word.bits.toNat else Spec.arenaReadWord m7.allocations ptr py) ∧
       ArenaLinkUpdated m0.allocations m1.allocations ptr py 1 1 0 ∧
       ArenaLinkUpdated m1.allocations m2.allocations ptr y.bits.toNat 1 0 x.bits.toNat ∧
       ArenaLinkUpdated m2.allocations m3.allocations ptr y.bits.toNat 1 1 nx ∧
       ArenaLinkUpdated m3.allocations m4.allocations ptr x.bits.toNat 1 1 y.bits.toNat ∧
       ((nx = 0 ∧ m5.allocations = m4.allocations) ∨
        (nx ≠ 0 ∧ ArenaLinkUpdated m4.allocations m5.allocations ptr nx 1 0 y.bits.toNat)) ∧
       ArenaU32Updated m5.allocations m6.allocations ptr y.bits.toNat 2 bw.bits.toNat ∧
       ArenaU32Updated m6.allocations m7.allocations ptr y.bits.toNat 3 word.bits.toNat) ∧
      Spec.NarrowArenaInv ⟨m7.allocations⟩ ptr nodes limit ∧
      (∀ alloc, alloc ∈ m7.allocations → alloc.allocId ∈ allocIdsOf m0.allocations) ∧
      Trusted.MirSemantics.getElem? retLocals 0 =
        some (.immediate (some (.tuple [.scalar ny, .scalar naw, .scalar nbw, .scalar nwy]))) ∧
      deallocateFrameLocalsV2 m7 retLocals = .ok m7 ∧
      checkValV2 (.tuple [.scalar ny, .scalar naw, .scalar nbw, .scalar nwy]) Captured.ty_4 = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 15 0 0 (initLocalsLoop Captured.body_15
          [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word] 0 Captured.body_15.locals)
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m0)
        (stackStateV2 ({ frameV2 15 17 4 retLocals
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m7) := by
  have hInv0C := hInv0; rcases hInv0 with ⟨hPos, _, _, _⟩
  let s1 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 1⟩
  let z32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 0⟩
  have hZLt : z32.bits.toNat < nodes := by rw [show z32.bits.toNat = 0 from rfl]; omega
  have hChkA := checkValV2_arena hPtrW
  have hChkX := checkValV2_scalar_ok hXW hXS hXWf
  have hChkY := checkValV2_scalar_ok hYW hYS hYWf
  have hChkAw := checkValV2_scalar_ok hAwW hAwS hAwWf
  have hChkBw := checkValV2_scalar_ok hBwW hBwS hBwWf
  have hChkW := checkValV2_scalar_ok hWW hWS hWWf
  rcases prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m0)
      (id := y) (side := s1) (retDst? := some ⟨7, []⟩) (retTarget? := some 1)
      hPtrW hYW hYS hYWf rfl rfl isize_const_wf_1 hBound64 hInv0C hYLt (by decide) with
    ⟨py, lPy, hPyW, hPyS, hPyWf, hPyLt, hPyRd, hPySl, hPyDe, hChkPy, hPyTr⟩
  rcases set_next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m0)
      (id := py) (side := s1) (to := z32) (retDst? := some ⟨10, []⟩) (retTarget? := some 2)
      hPtrW hPyW hPyS hPyWf rfl rfl isize_const_wf_1 rfl rfl u32_const_wf_0
      hBound64 hInv0C hPyLt (by decide) hZLt with
    ⟨m1, l1, hSl1, hDe1, hIds1, hInv1, hUp1, hTr1⟩
  rcases next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m1)
      (id := x) (side := s1) (retDst? := some ⟨13, []⟩) (retTarget? := some 3)
      hPtrW hXW hXS hXWf rfl rfl isize_const_wf_1 hBound64 hInv1 hXLt (by decide) with
    ⟨nx, lNx, hNxW, hNxS, hNxWf, hNxLt, hNxRd, hNxSl, hNxDe, hChkNx, hNxTr⟩
  rcases set_prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m1)
      (id := y) (side := s1) (to := x) (retDst? := some ⟨16, []⟩) (retTarget? := some 4)
      hPtrW hYW hYS hYWf rfl rfl isize_const_wf_1 hXW hXS hXWf
      hBound64 hInv1 hYLt (by decide) hXLt with
    ⟨m2, l2, hSl2, hDe2, hIds2, hInv2, hUp2, hTr2⟩
  rcases set_next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m2)
      (id := y) (side := s1) (to := nx) (retDst? := some ⟨20, []⟩) (retTarget? := some 5)
      hPtrW hYW hYS hYWf rfl rfl isize_const_wf_1 hNxW hNxS hNxWf
      hBound64 hInv2 hYLt (by decide) hNxLt with
    ⟨m3, l3, hSl3, hDe3, hIds3, hInv3, hUp3, hTr3⟩
  rcases set_next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m3)
      (id := x) (side := s1) (to := y) (retDst? := some ⟨24, []⟩) (retTarget? := some 6)
      hPtrW hXW hXS hXWf rfl rfl isize_const_wf_1 hYW hYS hYWf
      hBound64 hInv3 hXLt (by decide) hYLt with
    ⟨m4, l4, hSl4, hDe4, hIds4, hInv4, hUp4, hTr4⟩
  have hNeNx : evalBinOp .ne (.scalar nx) (.scalar z32) = .ok (.bool (decide (nx.bits.toNat ≠ 0))) :=
    evalBinOp_u32_ne_zero_sv hNxW hNxS hNxWf
  have hEqNx : evalBinOp .eq (.scalar nx) (.scalar z32) = .ok (.bool (decide (nx.bits.toNat = 0))) :=
    evalBinOp_u32_eq_zero_sv hNxW hNxS hNxWf
  rcases evalBinOp_u32_sub_wrap_sv hAwW hAwS hAwWf hBwW hBwS hBwWf with ⟨naw, hNawW, hNawS, hNawWf, hNawSub, hOpSub⟩
  have hChkNaw := checkValV2_scalar_ok hNawW hNawS hNawWf
  have hInitLoc : initLocalsLoop Captured.body_15
      [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word] 0 Captured.body_15.locals =
      [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
       .immediate (some (.scalar y)), .immediate (some (.scalar aw)),
       .immediate (some (.scalar bw)), .immediate (some (.scalar word)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := rfl
  have hPre6 : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 ({ frameV2 15 0 0 (initLocalsLoop Captured.body_15
        [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word] 0 Captured.body_15.locals)
        with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m0)
      (stackStateV2 ({ frameV2 15 6 9
        [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
         .immediate (some (.scalar y)), .immediate (some (.scalar aw)),
         .immediate (some (.scalar bw)), .immediate (some (.scalar word)),
         .immediate (some (.scalar py)), .dead, .dead, .dead, .dead, .dead,
         .immediate (some (.scalar nx)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead,
         .immediate (some .unit), .immediate (some (.bool (decide (nx.bits.toNat ≠ 0)))), .immediate none,
         LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]
        with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m4) := by
    rw [hInitLoc]
    s_live; s_live; s_copy hChkA; s_live; s_copy hChkY
    s_call 1, Captured.body_1, 1, 7, (.scalar py), [.tuple [.ptr ptr], .scalar y, .scalar s1], lPy,
      bodyCallAdmitted_1, (by dsimp only [s1]; rw [← truncateBits_isize_1]; rfl),
      (checkArgsMatch_arena_u32_isize hChkA hChkY checkValV2_isize_1),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_1]; exact ⟨nodes, limit, hInv0C, hYLt, by decide⟩)),
      hPyTr, hPySl, hPyDe, hChkPy
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPy
    s_call 4, Captured.body_4, 1, 7, .unit, [.tuple [.ptr ptr], .scalar py, .scalar s1, .scalar z32], l1,
      bodyCallAdmitted_4, (by dsimp only [s1, z32]; rw [← truncateBits_isize_1, ← truncateBits_u32_0]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkPy checkValV2_isize_1 checkValV2_u32_0),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_4]; exact ⟨nodes, limit, hInv0C, hPyLt, by decide, hZLt⟩)),
      hTr1, hSl1, hDe1, rfl
    s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX
    s_call 2, Captured.body_2, 1, 7, (.scalar nx), [.tuple [.ptr ptr], .scalar x, .scalar s1], lNx,
      bodyCallAdmitted_2, (by dsimp only [s1]; rw [← truncateBits_isize_1]; rfl),
      (checkArgsMatch_arena_u32_isize hChkA hChkX checkValV2_isize_1),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_2]; exact ⟨nodes, limit, hInv1, hXLt, by decide⟩)),
      hNxTr, hNxSl, hNxDe, hChkNx
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkY; s_live; s_copy hChkX
    s_call 3, Captured.body_3, 1, 7, .unit, [.tuple [.ptr ptr], .scalar y, .scalar s1, .scalar x], l2,
      bodyCallAdmitted_3, (by dsimp only [s1]; rw [← truncateBits_isize_1]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkY checkValV2_isize_1 hChkX),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInv1, hYLt, by decide, hXLt⟩)),
      hTr2, hSl2, hDe2, rfl
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkY; s_live; s_copy hChkNx
    s_call 4, Captured.body_4, 1, 7, .unit, [.tuple [.ptr ptr], .scalar y, .scalar s1, .scalar nx], l3,
      bodyCallAdmitted_4, (by dsimp only [s1]; rw [← truncateBits_isize_1]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkY checkValV2_isize_1 hChkNx),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_4]; exact ⟨nodes, limit, hInv2, hYLt, by decide, hNxLt⟩)),
      hTr3, hSl3, hDe3, rfl
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkY
    s_call 4, Captured.body_4, 1, 7, .unit, [.tuple [.ptr ptr], .scalar x, .scalar s1, .scalar y], l4,
      bodyCallAdmitted_4, (by dsimp only [s1]; rw [← truncateBits_isize_1]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkX checkValV2_isize_1 hChkY),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_4]; exact ⟨nodes, limit, hInv3, hXLt, by decide, hYLt⟩)),
      hTr4, hSl4, hDe4, rfl
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_live; s_copy hChkNx
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hNeNx); exact (checkValV2_bool _); rfl; rfl; rfl
    exact .refl _
  have hIds04 := allocIds_trans (allocIds_trans hIds1 hIds2) (allocIds_trans hIds3 hIds4)
  cases hNxZ : decide (nx.bits.toNat = 0) with
  | true =>
    have hNx0 : nx.bits.toNat = 0 := by simpa using hNxZ
    have hNeF : decide (nx.bits.toNat ≠ 0) = false := by simp [hNx0]
    rw [hNeF] at hPre6; rw [hNxZ] at hEqNx
    rcases set_width_exec (entryId := entryId) (callers := _) (cm := cm) (m := m4)
        (id := y) (v := bw) (retDst? := some ⟨35, []⟩) (retTarget? := some 11)
        hPtrW hYW hYS hYWf hBwW hBwS hBwWf hBound64 hInv4 hYLt with
      ⟨m6, l6, hSl6, hDe6, hIds6, hInv6, hUp6, hTr6⟩
    rcases set_word_exec (entryId := entryId) (callers := _) (cm := cm) (m := m6)
        (id := y) (w := word) (retDst? := some ⟨39, []⟩) (retTarget? := some 12)
        hPtrW hYW hYS hYWf hWW hWS hWWf hBound64 hInv6 hYLt hWMod with
      ⟨m7, l7, hSl7, hDe7, hIds7, hInv7, hUp7, hTr7⟩
    have hChkRet := checkValV2_ty4 hChkY hChkNaw hChkBw hChkW
    refine ⟨y, naw, bw, word, m1, m2, m3, m4, m4, m6, m7,
      [.immediate (some (.tuple [.scalar y, .scalar naw, .scalar bw, .scalar word])),
       .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
       .immediate (some (.scalar y)), .immediate (some (.scalar aw)),
       .immediate (some (.scalar bw)), .immediate (some (.scalar word)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead],
      hYW, hYS, hYWf, hYLt, hNawW, hNawS, hNawWf, hBwW, hBwS, hBwWf,
      hWW, hWS, hWWf, hWMod, hNawSub,
      ⟨by have hN : nx.bits.toNat = Spec.arenaReadLink m1.allocations ptr x.bits.toNat 1 1 := hNxRd; rw [← hN, hNx0]; rfl,
       by have hN : nx.bits.toNat = Spec.arenaReadLink m1.allocations ptr x.bits.toNat 1 1 := hNxRd; rw [← hN, hNx0]; rfl,
       by have hN : nx.bits.toNat = Spec.arenaReadLink m1.allocations ptr x.bits.toNat 1 1 := hNxRd; rw [← hN, hNx0]; rfl,
       by have hP : py.bits.toNat = Spec.arenaReadLink m0.allocations ptr y.bits.toNat 1 0 := hPyRd; rw [← hP]; exact hUp1,
       hUp2,
       by have hN : nx.bits.toNat = Spec.arenaReadLink m1.allocations ptr x.bits.toNat 1 1 := hNxRd; rw [← hN]; exact hUp3,
       hUp4,
       .inl ⟨by have hN : nx.bits.toNat = Spec.arenaReadLink m1.allocations ptr x.bits.toNat 1 1 := hNxRd; rw [← hN]; exact hNx0, rfl⟩,
       hUp6, hUp7⟩,
      hInv7, allocIds_trans hIds04 (allocIds_trans hIds6 hIds7), rfl, rfl, hChkRet, hPre6.trans ?_⟩
    apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
    s_dead; s_copy rfl; s_goto
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkY; s_live; s_copy hChkBw
    s_call 6, Captured.body_6, 1, 6, .unit, [.tuple [.ptr ptr], .scalar y, .scalar bw], l6,
      bodyCallAdmitted_6, rfl, (checkArgsMatch_arena_u32_u32 hChkA hChkY hChkBw),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_6]; exact ⟨nodes, limit, hInv4, hYLt⟩)),
      hTr6, hSl6, hDe6, rfl
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkY; s_live; s_copy hChkW
    s_call 8, Captured.body_8, 1, 6, .unit, [.tuple [.ptr ptr], .scalar y, .scalar word], l7,
      bodyCallAdmitted_8, rfl, (checkArgsMatch_arena_u32_u32 hChkA hChkY hChkW),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_8]; exact ⟨nodes, limit, hInv6, hYLt, hWMod⟩)),
      hTr7, hSl7, hDe7, rfl
    s_dead; s_dead; s_dead; s_dead
    s_live; s_live; s_copy hChkAw; s_live; s_copy hChkBw
    s_binop hOpSub, hChkNaw; s_dead; s_dead
    s_live; s_live; s_copy hChkNx
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hEqNx); exact (checkValV2_bool true); rfl; rfl; rfl
    apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
    s_dead; s_live; s_copy hChkY; s_live; s_copy hChkNaw; s_live; s_copy hChkBw; s_live; s_copy hChkW
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct rfl rfl rfl hChkRet); exact hChkRet; rfl; rfl; rfl
    s_dead; s_dead; s_dead; s_dead; s_goto
    s_dead; s_dead; s_dead; s_dead; exact .refl _
  | false =>
    have hNxNe : nx.bits.toNat ≠ 0 := by simpa using hNxZ
    have hNeT : decide (nx.bits.toNat ≠ 0) = true := by simp [hNxNe]
    rw [hNeT] at hPre6; rw [hNxZ] at hEqNx
    rcases set_prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m4)
        (id := nx) (side := s1) (to := y) (retDst? := some ⟨31, []⟩) (retTarget? := some 8)
        hPtrW hNxW hNxS hNxWf rfl rfl isize_const_wf_1 hYW hYS hYWf
        hBound64 hInv4 hNxLt (by decide) hYLt with
      ⟨m5, l5, hSl5, hDe5, hIds5, hInv5, hUp5, hTr5⟩
    rcases set_width_exec (entryId := entryId) (callers := _) (cm := cm) (m := m5)
        (id := y) (v := bw) (retDst? := some ⟨35, []⟩) (retTarget? := some 11)
        hPtrW hYW hYS hYWf hBwW hBwS hBwWf hBound64 hInv5 hYLt with
      ⟨m6, l6, hSl6, hDe6, hIds6, hInv6, hUp6, hTr6⟩
    rcases set_word_exec (entryId := entryId) (callers := _) (cm := cm) (m := m6)
        (id := y) (w := word) (retDst? := some ⟨39, []⟩) (retTarget? := some 12)
        hPtrW hYW hYS hYWf hWW hWS hWWf hBound64 hInv6 hYLt hWMod with
      ⟨m7, l7, hSl7, hDe7, hIds7, hInv7, hUp7, hTr7⟩
    rcases width_exec (entryId := entryId) (callers := _) (cm := cm) (m := m7)
        (id := py) (retDst? := some ⟨52, []⟩) (retTarget? := some 15)
        hPtrW hPyW hPyS hPyWf hBound64 hInv7 hPyLt with
      ⟨nbw, lNbw, hNbwW, hNbwS, hNbwWf, hNbwRd, hNbwSl, hNbwDe, hChkNbw, hNbwTr⟩
    rcases word_exec (entryId := entryId) (callers := _) (cm := cm) (m := m7)
        (id := py) (retDst? := some ⟨55, []⟩) (retTarget? := some 16)
        hPtrW hPyW hPyS hPyWf hBound64 hInv7 hPyLt with
      ⟨nwy, lNwy, hNwyW, hNwyS, hNwyWf, hNwyMod, hNwyRd, hNwySl, hNwyDe, hChkNwy, hNwyTr⟩
    have hChkRet := checkValV2_ty4 hChkPy hChkNaw hChkNbw hChkNwy
    refine ⟨py, naw, nbw, nwy, m1, m2, m3, m4, m5, m6, m7,
      [.immediate (some (.tuple [.scalar py, .scalar naw, .scalar nbw, .scalar nwy])),
       .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
       .immediate (some (.scalar y)), .immediate (some (.scalar aw)),
       .immediate (some (.scalar bw)), .immediate (some (.scalar word)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead],
      hPyW, hPyS, hPyWf, hPyLt, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
      hNwyW, hNwyS, hNwyWf, hNwyMod, hNawSub,
      ⟨by have hN : nx.bits.toNat = Spec.arenaReadLink m1.allocations ptr x.bits.toNat 1 1 := hNxRd; have hP : py.bits.toNat = Spec.arenaReadLink m0.allocations ptr y.bits.toNat 1 0 := hPyRd; rw [← hN, ← hP]; simp [hNxNe],
       by have hN : nx.bits.toNat = Spec.arenaReadLink m1.allocations ptr x.bits.toNat 1 1 := hNxRd; have hP : py.bits.toNat = Spec.arenaReadLink m0.allocations ptr y.bits.toNat 1 0 := hPyRd; rw [← hN, ← hP]; simp [hNxNe, hNbwRd],
       by have hN : nx.bits.toNat = Spec.arenaReadLink m1.allocations ptr x.bits.toNat 1 1 := hNxRd; have hP : py.bits.toNat = Spec.arenaReadLink m0.allocations ptr y.bits.toNat 1 0 := hPyRd; rw [← hN, ← hP]; simp [hNxNe, hNwyRd],
       by have hP : py.bits.toNat = Spec.arenaReadLink m0.allocations ptr y.bits.toNat 1 0 := hPyRd; rw [← hP]; exact hUp1,
       hUp2,
       by have hN : nx.bits.toNat = Spec.arenaReadLink m1.allocations ptr x.bits.toNat 1 1 := hNxRd; rw [← hN]; exact hUp3,
       hUp4,
       .inr ⟨by have hN : nx.bits.toNat = Spec.arenaReadLink m1.allocations ptr x.bits.toNat 1 1 := hNxRd; rw [← hN]; exact hNxNe,
             by have hN : nx.bits.toNat = Spec.arenaReadLink m1.allocations ptr x.bits.toNat 1 1 := hNxRd; rw [← hN]; exact hUp5⟩,
       hUp6, hUp7⟩,
      hInv7, allocIds_trans hIds04 (allocIds_trans hIds5 (allocIds_trans hIds6 hIds7)), rfl, rfl, hChkRet, hPre6.trans ?_⟩
    apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
    s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkNx; s_live; s_copy hChkY
    s_call 3, Captured.body_3, 1, 7, .unit, [.tuple [.ptr ptr], .scalar nx, .scalar s1, .scalar y], l5,
      bodyCallAdmitted_3, (by dsimp only [s1]; rw [← truncateBits_isize_1]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkNx checkValV2_isize_1 hChkY),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInv4, hNxLt, by decide, hYLt⟩)),
      hTr5, hSl5, hDe5, rfl
    s_dead; s_dead; s_dead; s_dead; s_copy rfl; s_goto
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkY; s_live; s_copy hChkBw
    s_call 6, Captured.body_6, 1, 6, .unit, [.tuple [.ptr ptr], .scalar y, .scalar bw], l6,
      bodyCallAdmitted_6, rfl, (checkArgsMatch_arena_u32_u32 hChkA hChkY hChkBw),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_6]; exact ⟨nodes, limit, hInv5, hYLt⟩)),
      hTr6, hSl6, hDe6, rfl
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkY; s_live; s_copy hChkW
    s_call 8, Captured.body_8, 1, 6, .unit, [.tuple [.ptr ptr], .scalar y, .scalar word], l7,
      bodyCallAdmitted_8, rfl, (checkArgsMatch_arena_u32_u32 hChkA hChkY hChkW),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_8]; exact ⟨nodes, limit, hInv6, hYLt, hWMod⟩)),
      hTr7, hSl7, hDe7, rfl
    s_dead; s_dead; s_dead; s_dead
    s_live; s_live; s_copy hChkAw; s_live; s_copy hChkBw
    s_binop hOpSub, hChkNaw; s_dead; s_dead
    s_live; s_live; s_copy hChkNx
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hEqNx); exact (checkValV2_bool false); rfl; rfl; rfl
    apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
    s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPy
    s_call 5, Captured.body_5, 1, 4, (.scalar nbw), [.tuple [.ptr ptr], .scalar py], lNbw,
      bodyCallAdmitted_5, rfl, (checkArgsMatch_arena_u32 hChkA hChkPy),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_5]; exact ⟨nodes, limit, hInv7, hPyLt⟩)),
      hNbwTr, hNbwSl, hNbwDe, hChkNbw
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPy
    s_call 7, Captured.body_7, 1, 4, (.scalar nwy), [.tuple [.ptr ptr], .scalar py], lNwy,
      bodyCallAdmitted_7, rfl, (checkArgsMatch_arena_u32 hChkA hChkPy),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_7]; exact ⟨nodes, limit, hInv7, hPyLt⟩)),
      hNwyTr, hNwySl, hNwyDe, hChkNwy
    s_dead; s_dead; s_live; s_copy hChkPy; s_live; s_copy hChkNaw; s_live; s_copy hChkNbw; s_live; s_copy hChkNwy
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct rfl rfl rfl hChkRet); exact hChkRet; rfl; rfl; rfl
    s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_goto
    s_dead; s_dead; s_dead; s_dead; exact .refl _

theorem body15_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_15 q)
    (hSafe : Spec.stepLtGtSafety q) :
    match q.args with
    | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar _, .scalar _, .scalar word] =>
      WellFormedV2 (prog 15) q ∧ CallSiteSafetyV2 (prog 15) Spec.safetyPre q ∧
      ∀ nodes limit,
        Spec.NarrowArenaInv q.callerMem ptr nodes limit →
        x.bits.toNat < nodes → y.bits.toNat < nodes → Nat.mod word.bits.toNat Spec.flatSpace ≤ limit →
        ∃ (nId naw nbw nw : ScalarVal) (cm' : CallerMemory),
          nId.bits.toNat < nodes ∧ Nat.mod nw.bits.toNat Spec.flatSpace ≤ limit ∧
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          BehaviorV2 (prog 15) q (.returned ⟨.tuple [.scalar nId, .scalar naw, .scalar nbw, .scalar nw], cm'⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.stepLtGtSafety at hSafe; dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1; unfold checkArgsMatchV2 at hChk
    have h1 := Bool.and_eq_true_iff.mp hChk; have h2 := Bool.and_eq_true_iff.mp h1.2
    have h3 := Bool.and_eq_true_iff.mp h2.2; have h4 := Bool.and_eq_true_iff.mp h3.2
    have h5 := Bool.and_eq_true_iff.mp h4.2; have h6 := Bool.and_eq_true_iff.mp h5.2
    have hPtrW := ptr_width_of_check_arena h1.1
    rcases scalar_fields_of_check h2.1 with ⟨hXW, hXS, hXWf⟩
    rcases scalar_fields_of_check h3.1 with ⟨hYW, hYS, hYWf⟩
    rcases scalar_fields_of_check h4.1 with ⟨hAwW, hAwS, hAwWf⟩
    rcases scalar_fields_of_check h5.1 with ⟨hBwW, hBwS, hBwWf⟩
    rcases scalar_fields_of_check h6.1 with ⟨hWW, hWS, hWWf⟩
    have hRun : ∀ nodes limit, Spec.NarrowArenaInv cm ptr nodes limit →
        x.bits.toNat < nodes → y.bits.toNat < nodes → Nat.mod word.bits.toNat Spec.flatSpace ≤ limit →
        ∃ (nId naw nbw nw : ScalarVal) (cm' : CallerMemory),
          nId.bits.toNat < nodes ∧ Nat.mod nw.bits.toNat Spec.flatSpace ≤ limit ∧
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          WellFormedV2 (prog 15) ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word], cm⟩ ∧
          BehaviorV2 (prog 15) ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word], cm⟩
            (.returned ⟨.tuple [.scalar nId, .scalar naw, .scalar nbw, .scalar nw], cm'⟩) ∧
          CallSiteSafetyV2 (prog 15) Spec.safetyPre ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word], cm⟩ := by
      intro nodes limit hInv hXLt hYLt hWMod
      have hBound64 := arena_offset_bound64 hCM hInv
      have hInvO := hInv; rcases hInv with ⟨_, _, _, hR⟩
      cases hAid : ptr.allocId with
      | none => rw [hAid] at hR; exact False.elim hR
      | some aid =>
        rw [hAid] at hR; rcases hR with ⟨a, hFind, _⟩
        have hEntryMem : entryMemoryForArgsV2 cm ((Captured.body_15.locals.drop 1).take Captured.body_15.argumentCount)
            [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_arena_find (rest := [x, y, aw, bw, word]) hAid hFind
        have hInit : initStateV2 (prog 15) ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word], cm⟩ =
            .ok (stateV2 (frameV2 15 0 0 (initLocalsLoop Captured.body_15
              [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar word] 0 Captured.body_15.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 15, Captured.body_15⟩ rfl
            (bodyStaticAdmittedV2_entryProg 15 body_adm_15) hValid
          rw [hEntryMem] at h; exact h
        rcases step_aw_gt_bw_exec (entryId := 15) (callers := []) (retDst? := none) (retTarget? := none)
            (cm := cm) (m0 := entryMemoryWithCaller cm) hPtrW hXW hXS hXWf hYW hYS hYWf
            hAwW hAwS hAwWf hBwW hBwS hBwWf hWW hWS hWWf hBound64 hInvO hXLt hYLt hWMod with
          ⟨ny, naw, nbw, nwy, _, _, _, _, _, _, m7, rl, _, _, _, hNyLt, _, _, _, _, _, _,
           _, _, _, hNwyMod, _, _, hInv7, hIds, hSl, _, _, hTr⟩
        have hDone : evalStepV2 (prog 15) (stateV2 (frameV2 15 17 4 rl) cm m7) =
            .done (.returned ⟨.tuple [.scalar ny, .scalar naw, .scalar nbw, .scalar nwy], extractCallerMemory cm m7⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl hSl rfl rfl rfl rfl hIds rfl
        rcases (hTr.to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with ⟨hWF, hBeh, hCS⟩
        exact ⟨ny, naw, nbw, nwy, extractCallerMemory cm m7, hNyLt, hNwyMod,
          narrowArenaInv_extractCaller hInvO hInv7, hWF, hBeh, hCS⟩
    rcases hSafe with ⟨n0, l0, hI0, hX0, hY0, hW0⟩
    rcases hRun n0 l0 hI0 hX0 hY0 hW0 with ⟨_, _, _, _, _, _, _, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun n l hI hX hY hW =>
      let ⟨ny, naw, nbw, nw, cm', h1, h2, h3, _, hB, _⟩ := hRun n l hI hX hY hW
      ⟨ny, naw, nbw, nw, cm', h1, h2, h3, hB⟩⟩

/-! ### Body 16: `step_aw_eq_bw` -/

/-- Second half of `step_aw_eq_bw` (`bb11 -> bb22`): pops `y` from side 1, updates `x`'s width
and word, and loads the next `(nx, ny, naw, nbw, nwx, nwy)`. -/
theorem step_aw_eq_bw_tail {entryId : DefId} {callers : List FrameState}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    {cm : CallerMemory} {m5 : MemoryState}
    {ptr : PtrVal} {x y aw word px py0 ny0 : ScalarVal} {nodes limit : Nat}
    (hPtrW : ptr.width = .isize)
    (hXW : x.width = .i32) (hXS : x.signed = false) (hXWf : x.wf = true)
    (hYW : y.width = .i32) (hYS : y.signed = false) (hYWf : y.wf = true)
    (hAwW : aw.width = .i32) (hAwS : aw.signed = false) (hAwWf : aw.wf = true)
    (hWW : word.width = .i32) (hWS : word.signed = false) (hWWf : word.wf = true)
    (hPxW : px.width = .i32) (hPxS : px.signed = false) (hPxWf : px.wf = true)
    (hNyW : ny0.width = .i32) (hNyS : ny0.signed = false) (hNyWf : ny0.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv5 : Spec.NarrowArenaInv ⟨m5.allocations⟩ ptr nodes limit)
    (hXLt : x.bits.toNat < nodes) (hYLt : y.bits.toNat < nodes) (hPxLt : px.bits.toNat < nodes)
    (hWMod : Nat.mod word.bits.toNat Spec.flatSpace ≤ limit) :
    ∃ (nx ny naw nbw nwx nwy : ScalarVal) (m6 m7 m8 : MemoryState) (retLocals : List LocalSlot),
      nx.width = .i32 ∧ nx.signed = false ∧ nx.wf = true ∧ nx.bits.toNat < nodes ∧
      ny.width = .i32 ∧ ny.signed = false ∧ ny.wf = true ∧ ny.bits.toNat < nodes ∧
      naw.width = .i32 ∧ naw.signed = false ∧ naw.wf = true ∧
      nbw.width = .i32 ∧ nbw.signed = false ∧ nbw.wf = true ∧
      nwx.width = .i32 ∧ nwx.signed = false ∧ nwx.wf = true ∧ Nat.mod nwx.bits.toNat Spec.flatSpace ≤ limit ∧
      nwy.width = .i32 ∧ nwy.signed = false ∧ nwy.wf = true ∧ Nat.mod nwy.bits.toNat Spec.flatSpace ≤ limit ∧
      (let py1 := Spec.arenaReadLink m5.allocations ptr y.bits.toNat 1 0
       nx.bits.toNat = (if ny0.bits.toNat = 0 then x.bits.toNat else px.bits.toNat) ∧
       ny.bits.toNat = py1 ∧
       naw.bits.toNat = (if ny0.bits.toNat = 0 then aw.bits.toNat else Spec.arenaReadWidth m8.allocations ptr px.bits.toNat) ∧
       nbw.bits.toNat = Spec.arenaReadWidth m8.allocations ptr py1 ∧
       nwx.bits.toNat = (if ny0.bits.toNat = 0 then word.bits.toNat else Spec.arenaReadWord m8.allocations ptr px.bits.toNat) ∧
       nwy.bits.toNat = Spec.arenaReadWord m8.allocations ptr py1 ∧
       ArenaLinkUpdated m5.allocations m6.allocations ptr py1 1 1 0 ∧
       ArenaU32Updated m6.allocations m7.allocations ptr x.bits.toNat 2 aw.bits.toNat ∧
       ArenaU32Updated m7.allocations m8.allocations ptr x.bits.toNat 3 word.bits.toNat) ∧
      Spec.NarrowArenaInv ⟨m8.allocations⟩ ptr nodes limit ∧
      (∀ alloc, alloc ∈ m8.allocations → alloc.allocId ∈ allocIdsOf m5.allocations) ∧
      Trusted.MirSemantics.getElem? retLocals 0 =
        some (.immediate (some (.tuple [.scalar nx, .scalar ny, .scalar naw, .scalar nbw, .scalar nwx, .scalar nwy]))) ∧
      deallocateFrameLocalsV2 m8 retLocals = .ok m8 ∧
      checkValV2 (.tuple [.scalar nx, .scalar ny, .scalar naw, .scalar nbw, .scalar nwx, .scalar nwy]) Captured.ty_3 = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 16 11 0
          [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
           .immediate (some (.scalar y)), .immediate (some (.scalar aw)), .immediate (some (.scalar word)),
           .immediate (some (.scalar px)), .dead, .dead, .dead, .dead, .dead,
           .immediate (some (.scalar py0)), .dead, .dead, .immediate (some (.scalar ny0)),
           LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m5)
        (stackStateV2 ({ frameV2 16 22 30 retLocals
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m8) := by
  have hInv5C := hInv5; rcases hInv5 with ⟨hPos, _, _, _⟩
  let s1 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 1⟩
  let z32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 0⟩
  have hZLt : z32.bits.toNat < nodes := by rw [show z32.bits.toNat = 0 from rfl]; omega
  have hChkA := checkValV2_arena hPtrW
  have hChkX := checkValV2_scalar_ok hXW hXS hXWf
  have hChkY := checkValV2_scalar_ok hYW hYS hYWf
  have hChkAw := checkValV2_scalar_ok hAwW hAwS hAwWf
  have hChkW := checkValV2_scalar_ok hWW hWS hWWf
  have hChkPx := checkValV2_scalar_ok hPxW hPxS hPxWf
  have hChkNy := checkValV2_scalar_ok hNyW hNyS hNyWf
  rcases prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m5)
      (id := y) (side := s1) (retDst? := some ⟨37, []⟩) (retTarget? := some 12)
      hPtrW hYW hYS hYWf rfl rfl isize_const_wf_1 hBound64 hInv5C hYLt (by decide) with
    ⟨py1, lPy1, hPy1W, hPy1S, hPy1Wf, hPy1Lt, hPy1Rd, hPy1Sl, hPy1De, hChkPy1, hPy1Tr⟩
  rcases set_next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m5)
      (id := py1) (side := s1) (to := z32) (retDst? := some ⟨40, []⟩) (retTarget? := some 13)
      hPtrW hPy1W hPy1S hPy1Wf rfl rfl isize_const_wf_1 rfl rfl u32_const_wf_0
      hBound64 hInv5C hPy1Lt (by decide) hZLt with
    ⟨m6, l6, hSl6, hDe6, hIds6, hInv6, hUp6, hTr6⟩
  rcases set_width_exec (entryId := entryId) (callers := _) (cm := cm) (m := m6)
      (id := x) (v := aw) (retDst? := some ⟨43, []⟩) (retTarget? := some 14)
      hPtrW hXW hXS hXWf hAwW hAwS hAwWf hBound64 hInv6 hXLt with
    ⟨m7, l7, hSl7, hDe7, hIds7, hInv7, hUp7, hTr7⟩
  rcases set_word_exec (entryId := entryId) (callers := _) (cm := cm) (m := m7)
      (id := x) (w := word) (retDst? := some ⟨47, []⟩) (retTarget? := some 15)
      hPtrW hXW hXS hXWf hWW hWS hWWf hBound64 hInv7 hXLt hWMod with
    ⟨m8, l8, hSl8, hDe8, hIds8, hInv8, hUp8, hTr8⟩

  have hEqNy : evalBinOp .eq (.scalar ny0) (.scalar z32) = .ok (.bool (decide (ny0.bits.toNat = 0))) :=
    evalBinOp_u32_eq_zero_sv hNyW hNyS hNyWf
  have hIds58 := allocIds_trans hIds6 (allocIds_trans hIds7 hIds8)
  -- Shared prefix bb11 -> bb15 (right before switchInt on ny0 == 0)
  have hPre15 : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 ({ frameV2 16 11 0
        [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
         .immediate (some (.scalar y)), .immediate (some (.scalar aw)), .immediate (some (.scalar word)),
         .immediate (some (.scalar px)), .dead, .dead, .dead, .dead, .dead,
         .immediate (some (.scalar py0)), .dead, .dead, .immediate (some (.scalar ny0)),
         LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]
        with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m5)
      (stackStateV2 ({ frameV2 16 15 9
        [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
         .immediate (some (.scalar y)), .immediate (some (.scalar aw)), .immediate (some (.scalar word)),
         .immediate (some (.scalar px)), .dead, .dead, .dead, .dead, .dead,
         .immediate (some (.scalar py0)), .dead, .dead, .immediate (some (.scalar ny0)),
         LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar py1)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead,
         .immediate none, .immediate (some (.bool (decide (ny0.bits.toNat = 0)))), .immediate none,
         LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]
        with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m8) := by
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkY
    s_call 1, Captured.body_1, 1, 7, (.scalar py1), [.tuple [.ptr ptr], .scalar y, .scalar s1], lPy1,
      bodyCallAdmitted_1, (by dsimp only [s1]; rw [← truncateBits_isize_1]; rfl),
      (checkArgsMatch_arena_u32_isize hChkA hChkY checkValV2_isize_1),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_1]; exact ⟨nodes, limit, hInv5C, hYLt, by decide⟩)),
      hPy1Tr, hPy1Sl, hPy1De, hChkPy1
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPy1
    s_call 4, Captured.body_4, 1, 7, .unit, [.tuple [.ptr ptr], .scalar py1, .scalar s1, .scalar z32], l6,
      bodyCallAdmitted_4, (by dsimp only [s1, z32]; rw [← truncateBits_isize_1, ← truncateBits_u32_0]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkPy1 checkValV2_isize_1 checkValV2_u32_0),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_4]; exact ⟨nodes, limit, hInv5C, hPy1Lt, by decide, hZLt⟩)),
      hTr6, hSl6, hDe6, rfl
    s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkAw
    s_call 6, Captured.body_6, 1, 6, .unit, [.tuple [.ptr ptr], .scalar x, .scalar aw], l7,
      bodyCallAdmitted_6, rfl, (checkArgsMatch_arena_u32_u32 hChkA hChkX hChkAw),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_6]; exact ⟨nodes, limit, hInv6, hXLt⟩)),
      hTr7, hSl7, hDe7, rfl
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkW
    s_call 8, Captured.body_8, 1, 6, .unit, [.tuple [.ptr ptr], .scalar x, .scalar word], l8,
      bodyCallAdmitted_8, rfl, (checkArgsMatch_arena_u32_u32 hChkA hChkX hChkW),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_8]; exact ⟨nodes, limit, hInv7, hXLt, hWMod⟩)),
      hTr8, hSl8, hDe8, rfl
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_live; s_copy hChkNy
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hEqNy); exact (checkValV2_bool _); rfl; rfl; rfl
    exact .refl _
  -- Shared tail bb20 -> bb22 for any (nx, naw, nwx) stored in _54
  have hTail20 : ∀ (nx naw nwx : ScalarVal)
      (h1 : checkValV2 (.scalar nx) (.int .i32 false) = true)
      (h2 : checkValV2 (.scalar naw) (.int .i32 false) = true)
      (h3 : checkValV2 (.scalar nwx) (.int .i32 false) = true),
      ∃ (nbw nwy : ScalarVal),
        nbw.width = .i32 ∧ nbw.signed = false ∧ nbw.wf = true ∧
        nwy.width = .i32 ∧ nwy.signed = false ∧ nwy.wf = true ∧
        Nat.mod nwy.bits.toNat Spec.flatSpace ≤ limit ∧
        nbw.bits.toNat = Spec.arenaReadWidth m8.allocations ptr py1.bits.toNat ∧
        nwy.bits.toNat = Spec.arenaReadWord m8.allocations ptr py1.bits.toNat ∧
        checkValV2 (.tuple [.scalar nx, .scalar py1, .scalar naw, .scalar nbw, .scalar nwx, .scalar nwy]) Captured.ty_3 = true ∧
        SafeTraceTo (prog entryId) Spec.safetyPre
          (stackStateV2 ({ frameV2 16 20 0
            [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
             .immediate (some (.scalar y)), .immediate (some (.scalar aw)), .immediate (some (.scalar word)),
             .immediate (some (.scalar px)), .dead, .dead, .dead, .dead, .dead,
             .immediate (some (.scalar py0)), .dead, .dead, .immediate (some (.scalar ny0)),
             LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar py1)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead,
             .immediate (some (.tuple [.scalar nx, .scalar naw, .scalar nwx])), .immediate none,
             LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]
            with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m8)
          (stackStateV2 ({ frameV2 16 22 30
            [.immediate (some (.tuple [.scalar nx, .scalar py1, .scalar naw, .scalar nbw, .scalar nwx, .scalar nwy])),
             .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
             .immediate (some (.scalar y)), .immediate (some (.scalar aw)), .immediate (some (.scalar word)),
             LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]
            with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m8) := by
    intro nx naw nwx h1 h2 h3
    rcases width_exec (entryId := entryId) (callers := _) (cm := cm) (m := m8)
        (id := py1) (retDst? := some ⟨67, []⟩) (retTarget? := some 21)
        hPtrW hPy1W hPy1S hPy1Wf hBound64 hInv8 hPy1Lt with
      ⟨nbw, lNbw, hNbwW, hNbwS, hNbwWf, hNbwRd, hNbwSl, hNbwDe, hChkNbw, hNbwTr⟩
    rcases word_exec (entryId := entryId) (callers := _) (cm := cm) (m := m8)
        (id := py1) (retDst? := some ⟨70, []⟩) (retTarget? := some 22)
        hPtrW hPy1W hPy1S hPy1Wf hBound64 hInv8 hPy1Lt with
      ⟨nwy, lNwy, hNwyW, hNwyS, hNwyWf, hNwyMod, hNwyRd, hNwySl, hNwyDe, hChkNwy, hNwyTr⟩
    have hChkR := checkValV2_ty3 h1 hChkPy1 h2 hChkNbw h3 hChkNwy
    refine ⟨nbw, nwy, hNbwW, hNbwS, hNbwWf, hNwyW, hNwyS, hNwyWf, hNwyMod, hNbwRd, hNwyRd, hChkR, ?_⟩
    s_dead; s_nop
    s_live; s_copy h1; s_live; s_copy h2; s_live; s_copy h3; s_dead
    s_live; s_live; s_copy hChkA; s_live; s_copy hChkPy1
    s_call 5, Captured.body_5, 1, 4, (.scalar nbw), [.tuple [.ptr ptr], .scalar py1], lNbw,
      bodyCallAdmitted_5, rfl, (checkArgsMatch_arena_u32 hChkA hChkPy1),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_5]; exact ⟨nodes, limit, hInv8, hPy1Lt⟩)),
      hNbwTr, hNbwSl, hNbwDe, hChkNbw
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPy1
    s_call 7, Captured.body_7, 1, 4, (.scalar nwy), [.tuple [.ptr ptr], .scalar py1], lNwy,
      bodyCallAdmitted_7, rfl, (checkArgsMatch_arena_u32 hChkA hChkPy1),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_7]; exact ⟨nodes, limit, hInv8, hPy1Lt⟩)),
      hNwyTr, hNwySl, hNwyDe, hChkNwy
    s_dead; s_dead
    s_live; s_copy h1; s_live; s_copy hChkPy1; s_live; s_copy h2
    s_live; s_copy hChkNbw; s_live; s_copy h3; s_live; s_copy hChkNwy
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct rfl rfl rfl hChkR); exact hChkR; rfl; rfl; rfl
    s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead
    exact .refl _
  cases hNyZ : decide (ny0.bits.toNat = 0) with
  | true =>
    have hNy0 : ny0.bits.toNat = 0 := by simpa using hNyZ
    rw [hNyZ] at hPre15
    have hChkT5 := checkValV2_ty5 hChkX hChkAw hChkW
    rcases hTail20 x aw word hChkX hChkAw hChkW with
      ⟨nbw, nwy, hNbwW, hNbwS, hNbwWf, hNwyW, hNwyS, hNwyWf, hNwyMod, hNbwRd, hNwyRd, hChkR, hTr20⟩
    refine ⟨x, py1, aw, nbw, word, nwy, m6, m7, m8,
      [.immediate (some (.tuple [.scalar x, .scalar py1, .scalar aw, .scalar nbw, .scalar word, .scalar nwy])),
       .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
       .immediate (some (.scalar y)), .immediate (some (.scalar aw)), .immediate (some (.scalar word)),
       LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead],
      hXW, hXS, hXWf, hXLt, hPy1W, hPy1S, hPy1Wf, hPy1Lt,
      hAwW, hAwS, hAwWf, hNbwW, hNbwS, hNbwWf, hWW, hWS, hWWf, hWMod, hNwyW, hNwyS, hNwyWf, hNwyMod,
      ⟨by simp [hNy0], hPy1Rd, by simp [hNy0],
       by have hP : py1.bits.toNat = Spec.arenaReadLink m5.allocations ptr y.bits.toNat 1 0 := hPy1Rd; rw [← hP]; exact hNbwRd,
       by simp [hNy0],
       by have hP : py1.bits.toNat = Spec.arenaReadLink m5.allocations ptr y.bits.toNat 1 0 := hPy1Rd; rw [← hP]; exact hNwyRd,
       by have hP : py1.bits.toNat = Spec.arenaReadLink m5.allocations ptr y.bits.toNat 1 0 := hPy1Rd; rw [← hP]; exact hUp6,
       hUp7, hUp8⟩,
      hInv8, hIds58, rfl, rfl, hChkR, hPre15.trans ?_⟩
    apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
    s_dead; s_live; s_copy hChkX; s_live; s_copy hChkAw; s_live; s_copy hChkW
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct rfl rfl rfl hChkT5); exact hChkT5; rfl; rfl; rfl
    s_dead; s_dead; s_dead; s_goto
    exact hTr20
  | false =>
    have hNyNe : ny0.bits.toNat ≠ 0 := by simpa using hNyZ
    rw [hNyZ] at hPre15
    rcases width_exec (entryId := entryId) (callers := _) (cm := cm) (m := m8)
        (id := px) (retDst? := some ⟨61, []⟩) (retTarget? := some 18)
        hPtrW hPxW hPxS hPxWf hBound64 hInv8 hPxLt with
      ⟨naw, lNaw, hNawW, hNawS, hNawWf, hNawRd, hNawSl, hNawDe, hChkNaw, hNawTr⟩
    rcases word_exec (entryId := entryId) (callers := _) (cm := cm) (m := m8)
        (id := px) (retDst? := some ⟨64, []⟩) (retTarget? := some 19)
        hPtrW hPxW hPxS hPxWf hBound64 hInv8 hPxLt with
      ⟨nwx, lNwx, hNwxW, hNwxS, hNwxWf, hNwxMod, hNwxRd, hNwxSl, hNwxDe, hChkNwx, hNwxTr⟩
    have hChkT5 := checkValV2_ty5 hChkPx hChkNaw hChkNwx
    rcases hTail20 px naw nwx hChkPx hChkNaw hChkNwx with
      ⟨nbw, nwy, hNbwW, hNbwS, hNbwWf, hNwyW, hNwyS, hNwyWf, hNwyMod, hNbwRd, hNwyRd, hChkR, hTr20⟩
    refine ⟨px, py1, naw, nbw, nwx, nwy, m6, m7, m8,
      [.immediate (some (.tuple [.scalar px, .scalar py1, .scalar naw, .scalar nbw, .scalar nwx, .scalar nwy])),
       .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
       .immediate (some (.scalar y)), .immediate (some (.scalar aw)), .immediate (some (.scalar word)),
       LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead],
      hPxW, hPxS, hPxWf, hPxLt, hPy1W, hPy1S, hPy1Wf, hPy1Lt,
      hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf, hNwxW, hNwxS, hNwxWf, hNwxMod, hNwyW, hNwyS, hNwyWf, hNwyMod,
      ⟨by simp [hNyNe], hPy1Rd, by simp [hNyNe, hNawRd],
       by have hP : py1.bits.toNat = Spec.arenaReadLink m5.allocations ptr y.bits.toNat 1 0 := hPy1Rd; rw [← hP]; exact hNbwRd,
       by simp [hNyNe, hNwxRd],
       by have hP : py1.bits.toNat = Spec.arenaReadLink m5.allocations ptr y.bits.toNat 1 0 := hPy1Rd; rw [← hP]; exact hNwyRd,
       by have hP : py1.bits.toNat = Spec.arenaReadLink m5.allocations ptr y.bits.toNat 1 0 := hPy1Rd; rw [← hP]; exact hUp6,
       hUp7, hUp8⟩,
      hInv8, hIds58, rfl, rfl, hChkR, hPre15.trans ?_⟩
    apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
    s_dead; s_live; s_copy hChkPx; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPx
    s_call 5, Captured.body_5, 1, 4, (.scalar naw), [.tuple [.ptr ptr], .scalar px], lNaw,
      bodyCallAdmitted_5, rfl, (checkArgsMatch_arena_u32 hChkA hChkPx),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_5]; exact ⟨nodes, limit, hInv8, hPxLt⟩)),
      hNawTr, hNawSl, hNawDe, hChkNaw
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPx
    s_call 7, Captured.body_7, 1, 4, (.scalar nwx), [.tuple [.ptr ptr], .scalar px], lNwx,
      bodyCallAdmitted_7, rfl, (checkArgsMatch_arena_u32 hChkA hChkPx),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_7]; exact ⟨nodes, limit, hInv8, hPxLt⟩)),
      hNwxTr, hNwxSl, hNwxDe, hChkNwx
    s_dead; s_dead
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct rfl rfl rfl hChkT5); exact hChkT5; rfl; rfl; rfl
    s_dead; s_dead; s_dead; s_goto
    exact hTr20

theorem step_aw_eq_bw_exec {entryId : DefId} {callers : List FrameState}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    {cm : CallerMemory} {m0 : MemoryState}
    {ptr : PtrVal} {x y aw word : ScalarVal} {nodes limit : Nat}
    (hPtrW : ptr.width = .isize)
    (hXW : x.width = .i32) (hXS : x.signed = false) (hXWf : x.wf = true)
    (hYW : y.width = .i32) (hYS : y.signed = false) (hYWf : y.wf = true)
    (hAwW : aw.width = .i32) (hAwS : aw.signed = false) (hAwWf : aw.wf = true)
    (hWW : word.width = .i32) (hWS : word.signed = false) (hWWf : word.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv0 : Spec.NarrowArenaInv ⟨m0.allocations⟩ ptr nodes limit)
    (hXLt : x.bits.toNat < nodes) (hYLt : y.bits.toNat < nodes)
    (hWMod : Nat.mod word.bits.toNat Spec.flatSpace ≤ limit) :
    ∃ (nx ny naw nbw nwx nwy : ScalarVal) (m1 m2 m3 m4 m5 m6 m7 m8 : MemoryState) (retLocals : List LocalSlot),
      nx.width = .i32 ∧ nx.signed = false ∧ nx.wf = true ∧ nx.bits.toNat < nodes ∧
      ny.width = .i32 ∧ ny.signed = false ∧ ny.wf = true ∧ ny.bits.toNat < nodes ∧
      naw.width = .i32 ∧ naw.signed = false ∧ naw.wf = true ∧
      nbw.width = .i32 ∧ nbw.signed = false ∧ nbw.wf = true ∧
      nwx.width = .i32 ∧ nwx.signed = false ∧ nwx.wf = true ∧ Nat.mod nwx.bits.toNat Spec.flatSpace ≤ limit ∧
      nwy.width = .i32 ∧ nwy.signed = false ∧ nwy.wf = true ∧ Nat.mod nwy.bits.toNat Spec.flatSpace ≤ limit ∧
      (let px := Spec.arenaReadLink m0.allocations ptr x.bits.toNat 0 0
       let py0 := Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 0
       let ny0 := Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1
       let py1 := Spec.arenaReadLink m5.allocations ptr y.bits.toNat 1 0
       nx.bits.toNat = (if ny0 = 0 then x.bits.toNat else px) ∧
       ny.bits.toNat = py1 ∧
       naw.bits.toNat = (if ny0 = 0 then aw.bits.toNat else Spec.arenaReadWidth m8.allocations ptr px) ∧
       nbw.bits.toNat = Spec.arenaReadWidth m8.allocations ptr py1 ∧
       nwx.bits.toNat = (if ny0 = 0 then word.bits.toNat else Spec.arenaReadWord m8.allocations ptr px) ∧
       nwy.bits.toNat = Spec.arenaReadWord m8.allocations ptr py1 ∧
       ArenaLinkUpdated m0.allocations m1.allocations ptr px 0 1 0 ∧
       ArenaLinkUpdated m1.allocations m2.allocations ptr x.bits.toNat 0 0 py0 ∧
       ArenaLinkUpdated m2.allocations m3.allocations ptr x.bits.toNat 0 1 ny0 ∧
       ArenaLinkUpdated m3.allocations m4.allocations ptr py0 0 1 x.bits.toNat ∧
       ((ny0 = 0 ∧ m5.allocations = m4.allocations) ∨
        (ny0 ≠ 0 ∧ ArenaLinkUpdated m4.allocations m5.allocations ptr ny0 0 0 x.bits.toNat)) ∧
       ArenaLinkUpdated m5.allocations m6.allocations ptr py1 1 1 0 ∧
       ArenaU32Updated m6.allocations m7.allocations ptr x.bits.toNat 2 aw.bits.toNat ∧
       ArenaU32Updated m7.allocations m8.allocations ptr x.bits.toNat 3 word.bits.toNat) ∧
      Spec.NarrowArenaInv ⟨m8.allocations⟩ ptr nodes limit ∧
      (∀ alloc, alloc ∈ m8.allocations → alloc.allocId ∈ allocIdsOf m0.allocations) ∧
      Trusted.MirSemantics.getElem? retLocals 0 =
        some (.immediate (some (.tuple [.scalar nx, .scalar ny, .scalar naw, .scalar nbw, .scalar nwx, .scalar nwy]))) ∧
      deallocateFrameLocalsV2 m8 retLocals = .ok m8 ∧
      checkValV2 (.tuple [.scalar nx, .scalar ny, .scalar naw, .scalar nbw, .scalar nwx, .scalar nwy]) Captured.ty_3 = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 16 0 0 (initLocalsLoop Captured.body_16
          [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar word] 0 Captured.body_16.locals)
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m0)
        (stackStateV2 ({ frameV2 16 22 30 retLocals
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m8) := by
  have hInv0C := hInv0; rcases hInv0 with ⟨hPos, _, _, _⟩
  let s0 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 0⟩
  let z32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 0⟩
  have hZLt : z32.bits.toNat < nodes := by rw [show z32.bits.toNat = 0 from rfl]; omega
  have hChkA := checkValV2_arena hPtrW
  have hChkX := checkValV2_scalar_ok hXW hXS hXWf
  have hChkY := checkValV2_scalar_ok hYW hYS hYWf
  rcases prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m0)
      (id := x) (side := s0) (retDst? := some ⟨6, []⟩) (retTarget? := some 1)
      hPtrW hXW hXS hXWf rfl rfl isize_const_wf_0 hBound64 hInv0C hXLt (by decide) with
    ⟨px, lPx, hPxW, hPxS, hPxWf, hPxLt, hPxRd, hPxSl, hPxDe, hChkPx, hPxTr⟩
  rcases set_next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m0)
      (id := px) (side := s0) (to := z32) (retDst? := some ⟨9, []⟩) (retTarget? := some 2)
      hPtrW hPxW hPxS hPxWf rfl rfl isize_const_wf_0 rfl rfl u32_const_wf_0
      hBound64 hInv0C hPxLt (by decide) hZLt with
    ⟨m1, l1, hSl1, hDe1, hIds1, hInv1, hUp1, hTr1⟩
  rcases prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m1)
      (id := y) (side := s0) (retDst? := some ⟨12, []⟩) (retTarget? := some 3)
      hPtrW hYW hYS hYWf rfl rfl isize_const_wf_0 hBound64 hInv1 hYLt (by decide) with
    ⟨py0, lPy0, hPy0W, hPy0S, hPy0Wf, hPy0Lt, hPy0Rd, hPy0Sl, hPy0De, hChkPy0, hPy0Tr⟩
  rcases next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m1)
      (id := y) (side := s0) (retDst? := some ⟨15, []⟩) (retTarget? := some 4)
      hPtrW hYW hYS hYWf rfl rfl isize_const_wf_0 hBound64 hInv1 hYLt (by decide) with
    ⟨ny0, lNy0, hNy0W, hNy0S, hNy0Wf, hNy0Lt, hNy0Rd, hNy0Sl, hNy0De, hChkNy0, hNy0Tr⟩
  rcases set_prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m1)
      (id := x) (side := s0) (to := py0) (retDst? := some ⟨18, []⟩) (retTarget? := some 5)
      hPtrW hXW hXS hXWf rfl rfl isize_const_wf_0 hPy0W hPy0S hPy0Wf
      hBound64 hInv1 hXLt (by decide) hPy0Lt with
    ⟨m2, l2, hSl2, hDe2, hIds2, hInv2, hUp2, hTr2⟩
  rcases set_next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m2)
      (id := x) (side := s0) (to := ny0) (retDst? := some ⟨22, []⟩) (retTarget? := some 6)
      hPtrW hXW hXS hXWf rfl rfl isize_const_wf_0 hNy0W hNy0S hNy0Wf
      hBound64 hInv2 hXLt (by decide) hNy0Lt with
    ⟨m3, l3, hSl3, hDe3, hIds3, hInv3, hUp3, hTr3⟩
  rcases set_next_exec (entryId := entryId) (callers := _) (cm := cm) (m := m3)
      (id := py0) (side := s0) (to := x) (retDst? := some ⟨26, []⟩) (retTarget? := some 7)
      hPtrW hPy0W hPy0S hPy0Wf rfl rfl isize_const_wf_0 hXW hXS hXWf
      hBound64 hInv3 hPy0Lt (by decide) hXLt with
    ⟨m4, l4, hSl4, hDe4, hIds4, hInv4, hUp4, hTr4⟩
  have hNeNy : evalBinOp .ne (.scalar ny0) (.scalar z32) = .ok (.bool (decide (ny0.bits.toNat ≠ 0))) :=
    evalBinOp_u32_ne_zero_sv hNy0W hNy0S hNy0Wf
  have hInitLoc : initLocalsLoop Captured.body_16
      [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar word] 0 Captured.body_16.locals =
      [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
       .immediate (some (.scalar y)), .immediate (some (.scalar aw)), .immediate (some (.scalar word)),
       LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := rfl
  have hPre7 : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 ({ frameV2 16 0 0 (initLocalsLoop Captured.body_16
        [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar word] 0 Captured.body_16.locals)
        with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m0)
      (stackStateV2 ({ frameV2 16 7 9
        [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
         .immediate (some (.scalar y)), .immediate (some (.scalar aw)), .immediate (some (.scalar word)),
         .immediate (some (.scalar px)), .dead, .dead, .dead, .dead, .dead,
         .immediate (some (.scalar py0)), .dead, .dead, .immediate (some (.scalar ny0)),
         LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some (.bool (decide (ny0.bits.toNat ≠ 0)))),
         .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]
        with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m4) := by
    rw [hInitLoc]
    s_live; s_live; s_copy hChkA; s_live; s_copy hChkX
    s_call 1, Captured.body_1, 1, 7, (.scalar px), [.tuple [.ptr ptr], .scalar x, .scalar s0], lPx,
      bodyCallAdmitted_1, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
      (checkArgsMatch_arena_u32_isize hChkA hChkX checkValV2_isize_0),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_1]; exact ⟨nodes, limit, hInv0C, hXLt, by decide⟩)),
      hPxTr, hPxSl, hPxDe, hChkPx
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPx
    s_call 4, Captured.body_4, 1, 7, .unit, [.tuple [.ptr ptr], .scalar px, .scalar s0, .scalar z32], l1,
      bodyCallAdmitted_4, (by dsimp only [s0, z32]; rw [← truncateBits_isize_0, ← truncateBits_u32_0]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkPx checkValV2_isize_0 checkValV2_u32_0),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_4]; exact ⟨nodes, limit, hInv0C, hPxLt, by decide, hZLt⟩)),
      hTr1, hSl1, hDe1, rfl
    s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkY
    s_call 1, Captured.body_1, 1, 7, (.scalar py0), [.tuple [.ptr ptr], .scalar y, .scalar s0], lPy0,
      bodyCallAdmitted_1, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
      (checkArgsMatch_arena_u32_isize hChkA hChkY checkValV2_isize_0),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_1]; exact ⟨nodes, limit, hInv1, hYLt, by decide⟩)),
      hPy0Tr, hPy0Sl, hPy0De, hChkPy0
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkY
    s_call 2, Captured.body_2, 1, 7, (.scalar ny0), [.tuple [.ptr ptr], .scalar y, .scalar s0], lNy0,
      bodyCallAdmitted_2, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
      (checkArgsMatch_arena_u32_isize hChkA hChkY checkValV2_isize_0),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_2]; exact ⟨nodes, limit, hInv1, hYLt, by decide⟩)),
      hNy0Tr, hNy0Sl, hNy0De, hChkNy0
    s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkPy0
    s_call 3, Captured.body_3, 1, 7, .unit, [.tuple [.ptr ptr], .scalar x, .scalar s0, .scalar py0], l2,
      bodyCallAdmitted_3, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkX checkValV2_isize_0 hChkPy0),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInv1, hXLt, by decide, hPy0Lt⟩)),
      hTr2, hSl2, hDe2, rfl
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkNy0
    s_call 4, Captured.body_4, 1, 7, .unit, [.tuple [.ptr ptr], .scalar x, .scalar s0, .scalar ny0], l3,
      bodyCallAdmitted_4, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkX checkValV2_isize_0 hChkNy0),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_4]; exact ⟨nodes, limit, hInv2, hXLt, by decide, hNy0Lt⟩)),
      hTr3, hSl3, hDe3, rfl
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkPy0; s_live; s_copy hChkX
    s_call 4, Captured.body_4, 1, 7, .unit, [.tuple [.ptr ptr], .scalar py0, .scalar s0, .scalar x], l4,
      bodyCallAdmitted_4, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
      (checkArgsMatch_arena_u32_isize_u32 hChkA hChkPy0 checkValV2_isize_0 hChkX),
      (callGuard_single rfl rfl rfl (by rw [safetyPre_body_4]; exact ⟨nodes, limit, hInv3, hPy0Lt, by decide, hXLt⟩)),
      hTr4, hSl4, hDe4, rfl
    s_dead; s_dead; s_dead; s_dead; s_live; s_live; s_live; s_copy hChkNy0
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hNeNy); exact (checkValV2_bool _); rfl; rfl; rfl
    exact .refl _
  have hIds04 := allocIds_trans (allocIds_trans hIds1 hIds2) (allocIds_trans hIds3 hIds4)
  have hMid : ∃ m5 : MemoryState,
      (∀ alloc, alloc ∈ m5.allocations → alloc.allocId ∈ allocIdsOf m4.allocations) ∧
      Spec.NarrowArenaInv ⟨m5.allocations⟩ ptr nodes limit ∧
      ((ny0.bits.toNat = 0 ∧ m5.allocations = m4.allocations) ∨
       (ny0.bits.toNat ≠ 0 ∧ ArenaLinkUpdated m4.allocations m5.allocations ptr ny0.bits.toNat 0 0 x.bits.toNat)) ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 16 7 9
          [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
           .immediate (some (.scalar y)), .immediate (some (.scalar aw)), .immediate (some (.scalar word)),
           .immediate (some (.scalar px)), .dead, .dead, .dead, .dead, .dead,
           .immediate (some (.scalar py0)), .dead, .dead, .immediate (some (.scalar ny0)),
           LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some (.bool (decide (ny0.bits.toNat ≠ 0)))),
           .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m4)
        (stackStateV2 ({ frameV2 16 11 0
          [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar x)),
           .immediate (some (.scalar y)), .immediate (some (.scalar aw)), .immediate (some (.scalar word)),
           .immediate (some (.scalar px)), .dead, .dead, .dead, .dead, .dead,
           .immediate (some (.scalar py0)), .dead, .dead, .immediate (some (.scalar ny0)),
           LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m5) := by
    cases hBr : decide (ny0.bits.toNat ≠ 0) with
    | false =>
      have hZ : ny0.bits.toNat = 0 := by simpa using hBr
      refine ⟨m4, fun _ hm => mem_allocIdsOf hm, hInv4, .inl ⟨hZ, rfl⟩, ?_⟩
      apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
      s_dead; s_copy rfl; s_goto; exact .refl _
    | true =>
      have hNe : ny0.bits.toNat ≠ 0 := by simpa using hBr
      rcases set_prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m4)
          (id := ny0) (side := s0) (to := x) (retDst? := some ⟨33, []⟩) (retTarget? := some 9)
          hPtrW hNy0W hNy0S hNy0Wf rfl rfl isize_const_wf_0 hXW hXS hXWf
          hBound64 hInv4 hNy0Lt (by decide) hXLt with
        ⟨m5, l5, hSl5, hDe5, hIds5, hInv5, hUp5, hTr5⟩
      refine ⟨m5, hIds5, hInv5, .inr ⟨hNe, hUp5⟩, ?_⟩
      apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
      s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkNy0; s_live; s_copy hChkX
      s_call 3, Captured.body_3, 1, 7, .unit, [.tuple [.ptr ptr], .scalar ny0, .scalar s0, .scalar x], l5,
        bodyCallAdmitted_3, (by dsimp only [s0]; rw [← truncateBits_isize_0]; rfl),
        (checkArgsMatch_arena_u32_isize_u32 hChkA hChkNy0 checkValV2_isize_0 hChkX),
        (callGuard_single rfl rfl rfl (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInv4, hNy0Lt, by decide, hXLt⟩)),
        hTr5, hSl5, hDe5, rfl
      s_dead; s_dead; s_dead; s_dead; s_copy rfl; s_goto; exact .refl _
  rcases hMid with ⟨m5, hIds5, hInv5, hUp5, hT7_11⟩
  rcases step_aw_eq_bw_tail (entryId := entryId) (callers := callers)
      (retDst? := retDst?) (retTarget? := retTarget?) (cm := cm) (m5 := m5) (py0 := py0)
      hPtrW hXW hXS hXWf hYW hYS hYWf hAwW hAwS hAwWf hWW hWS hWWf
      hPxW hPxS hPxWf hNy0W hNy0S hNy0Wf hBound64 hInv5 hXLt hYLt hPxLt hWMod with
    ⟨nx, ny, naw, nbw, nwx, nwy, m6, m7, m8, rl,
     h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14,
     h15, h16, h17, h18, h19, h20, h21, h22, hTData, hInv8, hIds58, hSl, hDe, hChkR, hT11_22⟩
  rcases hTData with ⟨hNxE, hNyE, hNawE, hNbwE, hNwxE, hNwyE, hUp6, hUp7, hUp8⟩
  refine ⟨nx, ny, naw, nbw, nwx, nwy, m1, m2, m3, m4, m5, m6, m7, m8, rl,
    h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14,
    h15, h16, h17, h18, h19, h20, h21, h22,
    ⟨by have hN : ny0.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNy0Rd; have hP : px.bits.toNat = Spec.arenaReadLink m0.allocations ptr x.bits.toNat 0 0 := hPxRd; rw [← hN, ← hP]; exact hNxE,
     hNyE,
     by have hN : ny0.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNy0Rd; have hP : px.bits.toNat = Spec.arenaReadLink m0.allocations ptr x.bits.toNat 0 0 := hPxRd; rw [← hN, ← hP]; exact hNawE,
     hNbwE,
     by have hN : ny0.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNy0Rd; have hP : px.bits.toNat = Spec.arenaReadLink m0.allocations ptr x.bits.toNat 0 0 := hPxRd; rw [← hN, ← hP]; exact hNwxE,
     hNwyE,
     by have hP : px.bits.toNat = Spec.arenaReadLink m0.allocations ptr x.bits.toNat 0 0 := hPxRd; rw [← hP]; exact hUp1,
     by have hP0 : py0.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 0 := hPy0Rd; rw [← hP0]; exact hUp2,
     by have hN : ny0.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNy0Rd; rw [← hN]; exact hUp3,
     by have hP0 : py0.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 0 := hPy0Rd; rw [← hP0]; exact hUp4,
     by have hN : ny0.bits.toNat = Spec.arenaReadLink m1.allocations ptr y.bits.toNat 0 1 := hNy0Rd; rw [← hN]; exact hUp5,
     hUp6, hUp7, hUp8⟩,
    hInv8, allocIds_trans (allocIds_trans hIds04 hIds5) hIds58, hSl, hDe, hChkR,
    (hPre7.trans hT7_11).trans hT11_22⟩

theorem body16_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_16 q)
    (hSafe : Spec.stepEqSafety q) :
    match q.args with
    | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar _, .scalar word] =>
      WellFormedV2 (prog 16) q ∧ CallSiteSafetyV2 (prog 16) Spec.safetyPre q ∧
      ∀ nodes limit,
        Spec.NarrowArenaInv q.callerMem ptr nodes limit →
        x.bits.toNat < nodes → y.bits.toNat < nodes → Nat.mod word.bits.toNat Spec.flatSpace ≤ limit →
        ∃ (nx ny naw nbw nwx nwy : ScalarVal) (cm' : CallerMemory),
          nx.bits.toNat < nodes ∧ ny.bits.toNat < nodes ∧
          Nat.mod nwx.bits.toNat Spec.flatSpace ≤ limit ∧ Nat.mod nwy.bits.toNat Spec.flatSpace ≤ limit ∧
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          BehaviorV2 (prog 16) q (.returned ⟨.tuple [.scalar nx, .scalar ny, .scalar naw, .scalar nbw, .scalar nwx, .scalar nwy], cm'⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.stepEqSafety at hSafe; dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar word], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1; unfold checkArgsMatchV2 at hChk
    have h1 := Bool.and_eq_true_iff.mp hChk; have h2 := Bool.and_eq_true_iff.mp h1.2
    have h3 := Bool.and_eq_true_iff.mp h2.2; have h4 := Bool.and_eq_true_iff.mp h3.2
    have h5 := Bool.and_eq_true_iff.mp h4.2
    have hPtrW := ptr_width_of_check_arena h1.1
    rcases scalar_fields_of_check h2.1 with ⟨hXW, hXS, hXWf⟩
    rcases scalar_fields_of_check h3.1 with ⟨hYW, hYS, hYWf⟩
    rcases scalar_fields_of_check h4.1 with ⟨hAwW, hAwS, hAwWf⟩
    rcases scalar_fields_of_check h5.1 with ⟨hWW, hWS, hWWf⟩
    have hRun : ∀ nodes limit, Spec.NarrowArenaInv cm ptr nodes limit →
        x.bits.toNat < nodes → y.bits.toNat < nodes → Nat.mod word.bits.toNat Spec.flatSpace ≤ limit →
        ∃ (nx ny naw nbw nwx nwy : ScalarVal) (cm' : CallerMemory),
          nx.bits.toNat < nodes ∧ ny.bits.toNat < nodes ∧
          Nat.mod nwx.bits.toNat Spec.flatSpace ≤ limit ∧ Nat.mod nwy.bits.toNat Spec.flatSpace ≤ limit ∧
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          WellFormedV2 (prog 16) ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar word], cm⟩ ∧
          BehaviorV2 (prog 16) ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar word], cm⟩
            (.returned ⟨.tuple [.scalar nx, .scalar ny, .scalar naw, .scalar nbw, .scalar nwx, .scalar nwy], cm'⟩) ∧
          CallSiteSafetyV2 (prog 16) Spec.safetyPre ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar word], cm⟩ := by
      intro nodes limit hInv hXLt hYLt hWMod
      have hBound64 := arena_offset_bound64 hCM hInv
      have hInvO := hInv; rcases hInv with ⟨_, _, _, hR⟩
      cases hAid : ptr.allocId with
      | none => rw [hAid] at hR; exact False.elim hR
      | some aid =>
        rw [hAid] at hR; rcases hR with ⟨a, hFind, _⟩
        have hEntryMem : entryMemoryForArgsV2 cm ((Captured.body_16.locals.drop 1).take Captured.body_16.argumentCount)
            [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar word] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_arena_find (rest := [x, y, aw, word]) hAid hFind
        have hInit : initStateV2 (prog 16) ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar word], cm⟩ =
            .ok (stateV2 (frameV2 16 0 0 (initLocalsLoop Captured.body_16
              [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar aw, .scalar word] 0 Captured.body_16.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 16, Captured.body_16⟩ rfl
            (bodyStaticAdmittedV2_entryProg 16 body_adm_16) hValid
          rw [hEntryMem] at h; exact h
        rcases step_aw_eq_bw_exec (entryId := 16) (callers := []) (retDst? := none) (retTarget? := none)
            (cm := cm) (m0 := entryMemoryWithCaller cm) hPtrW hXW hXS hXWf hYW hYS hYWf
            hAwW hAwS hAwWf hWW hWS hWWf hBound64 hInvO hXLt hYLt hWMod with
          ⟨nx, ny, naw, nbw, nwx, nwy, _, _, _, _, _, _, _, m8, rl, _, _, _, hNxLt, _, _, _, hNyLt,
           _, _, _, _, _, _, _, _, _, hNwxMod, _, _, _, hNwyMod, _, hInv8, hIds, hSl, _, _, hTr⟩
        have hDone : evalStepV2 (prog 16) (stateV2 (frameV2 16 22 30 rl) cm m8) =
            .done (.returned ⟨.tuple [.scalar nx, .scalar ny, .scalar naw, .scalar nbw, .scalar nwx, .scalar nwy], extractCallerMemory cm m8⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl hSl rfl rfl rfl rfl hIds rfl
        rcases (hTr.to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with ⟨hWF, hBeh, hCS⟩
        exact ⟨nx, ny, naw, nbw, nwx, nwy, extractCallerMemory cm m8, hNxLt, hNyLt, hNwxMod, hNwyMod,
          narrowArenaInv_extractCaller hInvO hInv8, hWF, hBeh, hCS⟩
    rcases hSafe with ⟨n0, l0, hI0, hX0, hY0, hW0⟩
    rcases hRun n0 l0 hI0 hX0 hY0 hW0 with ⟨_, _, _, _, _, _, _, _, _, _, _, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun n l hI hX hY hW =>
      let ⟨nx, ny, naw, nbw, nwx, nwy, cm', h1, h2, h3, h4, h5, _, hB, _⟩ := hRun n l hI hX hY hW
      ⟨nx, ny, naw, nbw, nwx, nwy, cm', h1, h2, h3, h4, h5, hB⟩⟩

end ElimSteps

end



