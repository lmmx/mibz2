module
prelude
public import Init.Data.BitVec.Lemmas
public import Init.Data.Nat.Lemmas
public import Init.Omega
public import Spec
public import ElimCore
public import ElimLoop
public import Anneal.MirWp.V2StepShield
public import Anneal.MirWp.V2ReturnMem
public import Anneal.CallSummaryV2
public import Expected

set_option maxHeartbeats 200000

public section

namespace ElimHelpers

open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp Anneal.CallSummaryV2 ElimCore ElimLoop

/-! ## Common Stepping & Validation Helpers -/

noncomputable abbrev prog (entryId : DefId) : Program := entryProgForBody Captured.program entryId

theorem step_live {entryId defId : DefId} {blk i : Nat}
    {body : Body} {bb : BasicBlock} {locals l1 : List LocalSlot}
    {sys : Option SysrootNumOp} {rd : Option Place} {rt : Option BasicBlockId}
    {callers : List FrameState} {cm : CallerMemory} {m : MemoryState}
    {lid : LocalId} {ty : MirTy} {old : LocalSlot} {s₂ : State}
    (hBody : activeFrameBody (prog entryId) ⟨defId, blk, i, locals, sys, rd, rt⟩ = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks blk = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = some (.storageLive lid))
    (hTy : Trusted.MirSemantics.getElem? body.locals lid = some ty)
    (hOld : Trusted.MirSemantics.getElem? locals lid = some old)
    (hSet : setElem? locals lid (liveUninitSlot ty) = some l1)
    (hDealloc : deallocateLocal m old = .ok m)
    (hRest : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i + 1, l1, sys, rd, rt⟩ :: callers) cm m) s₂) :
    SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i, locals, sys, rd, rt⟩ :: callers) cm m) s₂ := by
  have hEv : evalStatementV2 body ⟨defId, blk, i, locals, sys, rd, rt⟩ m cm (.storageLive lid) =
      .step (stateV2 ⟨defId, blk, i + 1, l1, sys, rd, rt⟩ cm m) := by
    unfold evalStatementV2; dsimp only
    rw [hTy, hOld]; dsimp only; rw [hSet]; dsimp only; rw [hDealloc]
  exact SafeTraceTo.same_depth (evalStepV2_stmt_callers hBody hBB hStmt hEv) (Nat.le_refl _) hRest

theorem step_dead {entryId defId : DefId} {blk i : Nat}
    {body : Body} {bb : BasicBlock} {locals l1 : List LocalSlot}
    {sys : Option SysrootNumOp} {rd : Option Place} {rt : Option BasicBlockId}
    {callers : List FrameState} {cm : CallerMemory} {m : MemoryState}
    {lid : LocalId} {old : LocalSlot} {s₂ : State}
    (hBody : activeFrameBody (prog entryId) ⟨defId, blk, i, locals, sys, rd, rt⟩ = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks blk = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = some (.storageDead lid))
    (hNz : Nat.beq lid 0 = false)
    (hOld : Trusted.MirSemantics.getElem? locals lid = some old)
    (hSet : setElem? locals lid .dead = some l1)
    (hDealloc : deallocateLocal m old = .ok m)
    (hRest : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i + 1, l1, sys, rd, rt⟩ :: callers) cm m) s₂) :
    SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i, locals, sys, rd, rt⟩ :: callers) cm m) s₂ := by
  have hEv : evalStatementV2 body ⟨defId, blk, i, locals, sys, rd, rt⟩ m cm (.storageDead lid) =
      .step (stateV2 ⟨defId, blk, i + 1, l1, sys, rd, rt⟩ cm m) := by
    unfold evalStatementV2; dsimp only
    rw [hNz]; simp only [Bool.false_eq_true, ↓reduceIte]
    rw [hOld]; dsimp only; rw [hSet]; dsimp only; rw [hDealloc]
  exact SafeTraceTo.same_depth (evalStepV2_stmt_callers hBody hBB hStmt hEv) (Nat.le_refl _) hRest

theorem writePlaceDestV2_imm_ok {locals locals' : List LocalSlot} {m : MemoryState}
    {lid : LocalId} {ty : MirTy} {v : Val} {old : Option Val}
    (hChk : checkValV2 v ty = true)
    (hSlot : Trusted.MirSemantics.getElem? locals lid = some (.immediate old))
    (hSet : Trusted.MirSemantics.setElem? locals lid (.immediate (some v)) = some locals') :
    writePlaceDestV2 locals m (.local lid) ty v = .ok (locals', m) := by
  unfold writePlaceDestV2
  rw [hChk]
  simp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte]
  rw [hSlot]
  dsimp only
  rw [hSet]

theorem writePlaceV2_imm_ok {bodyLocals : List MirTy} {locals locals' : List LocalSlot}
    {m : MemoryState} {lid : LocalId} {ty : MirTy} {v : Val} {old : Option Val}
    (hChk : checkValV2 v ty = true)
    (hSlot : Trusted.MirSemantics.getElem? locals lid = some (.immediate old))
    (hSet : Trusted.MirSemantics.setElem? locals lid (.immediate (some v)) = some locals') :
    writePlaceV2 bodyLocals locals m ⟨lid, []⟩ ty v = .ok (locals', m) := by
  unfold writePlaceV2
  change (match Except.ok (PlaceDestV2.local lid) with
    | Except.error k => Except.error k
    | Except.ok dest => writePlaceDestV2 locals m dest ty v) = _
  exact writePlaceDestV2_imm_ok hChk hSlot hSet

theorem step_assign {entryId defId : DefId} {blk i : Nat}
    {body : Body} {bb : BasicBlock} {locals l1 l2 : List LocalSlot}
    {sys : Option SysrootNumOp} {rd : Option Place} {rt : Option BasicBlockId}
    {callers : List FrameState} {cm : CallerMemory} {m m1 : MemoryState}
    {lid : LocalId} {rv : Rvalue} {ty : MirTy} {v : Val} {old : Option Val} {s₂ : State}
    (hBody : activeFrameBody (prog entryId) ⟨defId, blk, i, locals, sys, rd, rt⟩ = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks blk = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = some (.assign ⟨lid, []⟩ rv))
    (hTy : placeStaticTyV2 body.locals ⟨lid, []⟩ = some ty)
    (hRv : evalRvalueV2 body.locals locals m ty rv body.vtables = .ok (v, l1, m1))
    (hChk : checkValV2 v ty = true)
    (hSlot : Trusted.MirSemantics.getElem? l1 lid = some (.immediate old))
    (hSet : Trusted.MirSemantics.setElem? l1 lid (.immediate (some v)) = some l2)
    (hHaz : checkAssignCopyHazardV2 body.locals locals m (.local lid) ty rv = .ok ())
    (hRest : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i + 1, l2, sys, rd, rt⟩ :: callers) cm m1) s₂) :
    SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i, locals, sys, rd, rt⟩ :: callers) cm m) s₂ :=
  SafeTraceTo.same_depth
    (evalStepV2_assign_local_callers hBody hBB hStmt hTy hRv
      (writePlaceDestV2_imm_ok hChk hSlot hSet) hHaz)
    (Nat.le_refl _) hRest

theorem step_core_ok {entryId defId : DefId} {blk i : Nat}
    {body : Body} {bb : BasicBlock} {locals locals1 locals2 : List LocalSlot}
    {sys : Option SysrootNumOp} {rd : Option Place} {rt : Option BasicBlockId}
    {callers : List FrameState} {cm : CallerMemory} {m m1 m2 : MemoryState}
    {op : CoreCallOp} {args : List Operand} {dst : Place} {target : BasicBlockId}
    {uw : UnwindAction} {dstTy : MirTy} {typedArgs : List (MirTy × Val)}
    {resVal : Val} {old : Option Val} {s₂ : State}
    (hBody : activeFrameBody (prog entryId) ⟨defId, blk, i, locals, sys, rd, rt⟩ = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks blk = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = none)
    (hLen : Nat.beq i bb.statements.length = true)
    (hTerm : bb.terminator = .coreCall op args dst (some target) uw)
    (hEmp : dst.projection.isEmpty = true)
    (hDstTy : Trusted.MirSemantics.getElem? body.locals dst.localId = some dstTy)
    (hArgs : evalArgOperandsV2 body.locals locals m args = .ok (typedArgs, locals1, m1))
    (hCall : execCoreCallWithMemOutcome m1 op typedArgs dstTy = .ok resVal m2)
    (hChk : checkValV2 resVal dstTy = true)
    (hSlot : Trusted.MirSemantics.getElem? locals1 dst.localId = some (.immediate old))
    (hSet : Trusted.MirSemantics.setElem? locals1 dst.localId (.immediate (some resVal)) = some locals2)
    (hAllocNone : execAllocCoreCallOutcome m1 op typedArgs dstTy = none)
    (hAdm : coreCallOperandsAdmittedV2 locals op args dst = true)
    (hVTab : execCoreCallOpWithVTablesOutcome body.vtables m1 op typedArgs dstTy =
      execCoreCallOpWithMemOutcome m1 op typedArgs dstTy)
    (hRest : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, target, 0, locals2, sys, rd, rt⟩ :: callers) cm m2) s₂) :
    SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i, locals, sys, rd, rt⟩ :: callers) cm m) s₂ := by
  have hWr : writePlaceV2 body.locals locals1 m2 dst dstTy resVal = .ok (locals2, m2) := by
    cases dst with
    | mk lid projs =>
      cases projs with
      | nil => exact writePlaceV2_imm_ok hChk hSlot hSet
      | cons _ _ => cases hEmp
  exact SafeTraceTo.same_depth
    (evalStepV2_coreCall_contract_ok hBody hBB hStmt hLen hTerm hEmp hDstTy hArgs hCall hWr
      hAllocNone hAdm hVTab)
    (Nat.le_refl _) hRest

theorem evalRvalueV2_cast_move {bodyLocals : List MirTy} {locals l1 : List LocalSlot}
    {m : MemoryState} {srcLid : LocalId} {srcTy dstTy : MirTy} {srcV resV : Val}
    {vtables : List VTableDesc}
    (hOp : evalOperandToSlotV2 bodyLocals locals m (.move ⟨srcLid, []⟩) = .ok (srcTy, some srcV, l1, m))
    (hInt : isIntLikeTy srcTy = true)
    (hTyEq : MirTy.beq dstTy dstTy = true)
    (hCast : evalIntToIntCast srcV dstTy = .ok resV) :
    evalRvalueV2 bodyLocals locals m dstTy (.cast .intToInt (.move ⟨srcLid, []⟩) dstTy) vtables =
      .ok (resV, l1, m) := by
  unfold evalRvalueV2
  dsimp only
  rw [hOp]
  dsimp only
  rw [hInt, hTyEq]
  simp only [Bool.not_true, Bool.or_self, Bool.false_eq_true, ↓reduceIte]
  rw [hCast]

theorem evalRvalueV2_binop_ok {bodyLocals : List MirTy} {locals l1 l2 : List LocalSlot}
    {m : MemoryState} {op : BinOp} {op1 op2 : Operand} {dstTy : MirTy} {v1 v2 resV : Val}
    {vtables : List VTableDesc}
    (hNe : op ≠ .offset)
    (h1 : evalPrimitiveOperandV2 bodyLocals locals m op1 = .ok (v1, l1, m))
    (h2 : evalPrimitiveOperandV2 bodyLocals l1 m op2 = .ok (v2, l2, m))
    (hBin : evalBinOp op v1 v2 = .ok resV) :
    evalRvalueV2 bodyLocals locals m dstTy (.binaryOp op op1 op2) vtables = .ok (resV, l2, m) := by
  cases op with
  | offset => exact False.elim (hNe rfl)
  | _ => unfold evalRvalueV2; dsimp only; rw [h1]; dsimp only; rw [h2]; dsimp only; rw [hBin]

theorem evalRvalueV2_deref_load {bodyLocals : List MirTy} {locals : List LocalSlot}
    {m : MemoryState} {ptrLid : LocalId} {w : IntWidth} {lay : LayoutData}
    {pv : PtrVal} {aid : AllocId} {v : Val} {vtables : List VTableDesc}
    (hPtrTy : Trusted.MirSemantics.getElem? bodyLocals ptrLid = some (.rawPtr .mut (.int w false)))
    (hPtrSlot : Trusted.MirSemantics.getElem? locals ptrLid = some (.immediate (some (.ptr pv))))
    (hLay : layoutOfTyV2 (.int w false) = some lay)
    (hAid : pv.allocId = some aid)
    (hLoad : loadIndirectV2 m (.int w false) ⟨aid, pv.offsetBytes.toNat⟩ = .ok (some v)) :
    evalRvalueV2 bodyLocals locals m (.int w false) (.use (.copy ⟨ptrLid, [.deref]⟩)) vtables =
      .ok (v, locals, m) := by
  unfold evalRvalueV2 evalOperandToSlotV2 readPlaceV2
  dsimp only
  rw [hPtrTy, hPtrSlot]
  dsimp only
  have hUnsized : isUnsizedTy (.int w false) = false := by cases w <;> rfl
  have hTyEq : MirTy.beq (.int w false) (.int w false) = true := by cases w <;> rfl
  rw [hUnsized]
  rw [hLay]; dsimp only
  rw [hAid]; dsimp only
  rw [hLoad]; dsimp only
  simp only [List.isEmpty, Bool.not_true, Bool.false_eq_true, ↓reduceIte]
  rw [hTyEq]; rfl

theorem step_deref_store {entryId defId : DefId} {blk i : Nat}
    {body : Body} {bb : BasicBlock} {locals l1 : List LocalSlot}
    {sys : Option SysrootNumOp} {rd : Option Place} {rt : Option BasicBlockId}
    {callers : List FrameState} {cm : CallerMemory} {m m1 : MemoryState}
    {ptrLid : LocalId} {rv : Rvalue} {w : IntWidth} {lay : LayoutData}
    {pv : PtrVal} {aid : AllocId} {a : Allocation} {v : Val} {s₂ : State}
    (hBody : activeFrameBody (prog entryId) ⟨defId, blk, i, locals, sys, rd, rt⟩ = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks blk = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = some (.assign ⟨ptrLid, [.deref]⟩ rv))
    (hTy : placeStaticTyV2 body.locals ⟨ptrLid, [.deref]⟩ = some (.int w false))
    (hPtrTy : Trusted.MirSemantics.getElem? body.locals ptrLid = some (.rawPtr .mut (.int w false)))
    (hPtrSlot : Trusted.MirSemantics.getElem? locals ptrLid = some (.immediate (some (.ptr pv))))
    (hLay : layoutOfTyV2 (.int w false) = some lay)
    (hRv : evalRvalueV2 body.locals locals m (.int w false) rv body.vtables = .ok (v, l1, m))
    (hChk : checkValV2 v (.int w false) = true)
    (hAid : pv.allocId = some aid)
    (hFind : findAllocation aid m.allocations = some a)
    (hLive : a.live = true) (hMut : a.mutability = .mut)
    (hStore : storeIndirectV2 m (.int w false) ⟨aid, pv.offsetBytes.toNat⟩ v = .ok m1)
    (hHaz : checkAssignCopyHazardV2 body.locals locals m (.deref (.int w false) lay pv) (.int w false) rv = .ok ())
    (hRest : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i + 1, l1, sys, rd, rt⟩ :: callers) cm m1) s₂) :
    SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i, locals, sys, rd, rt⟩ :: callers) cm m) s₂ := by
  have hRes : resolvePlaceDestV2 body.locals locals m ⟨ptrLid, [.deref]⟩ (.int w false) =
      .ok (.deref (.int w false) lay pv) := by
    unfold resolvePlaceDestV2 resolveIndexProjsV2
    dsimp only
    rw [hPtrTy, hPtrSlot]; dsimp only
    have hG : (isUnsizedTy (.int w false) || !MirTy.beq (.int w false) (.int w false)) = false := by
      cases w <;> rfl
    rw [hG]; simp only [Bool.false_eq_true, ↓reduceIte]
    rw [hLay]; rfl
  have hWr : writePlaceDestV2 l1 m (.deref (.int w false) lay pv) (.int w false) v = .ok (l1, m1) := by
    unfold writePlaceDestV2
    rw [hChk]; simp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte]
    rw [hAid]; dsimp only
    rw [hFind]; dsimp only
    rw [hLive, hMut]
    have hM : (Nat.blt 0 lay.size && (!true || !Mutability.beq .mut .mut)) = false := by
      cases Nat.blt 0 lay.size <;> rfl
    rw [hM]; simp only [Bool.false_eq_true, ↓reduceIte]
    rw [hStore]
  have hEv : evalStatementV2 body ⟨defId, blk, i, locals, sys, rd, rt⟩ m cm (.assign ⟨ptrLid, [.deref]⟩ rv) =
      .step (stateV2 ⟨defId, blk, i + 1, l1, sys, rd, rt⟩ cm m1) := by
    unfold evalStatementV2; dsimp only
    rw [hTy]; dsimp only; rw [hRes]; dsimp only; rw [hRv]; dsimp only
    rw [hWr]; dsimp only; rw [hHaz]
  exact SafeTraceTo.same_depth (evalStepV2_stmt_callers hBody hBB hStmt hEv) (Nat.le_refl _) hRest

theorem evalRvalueV2_agg_struct2 {bodyLocals : List MirTy} {locals l1 : List LocalSlot}
    {m : MemoryState} {lid1 lid2 : LocalId} {v1 v2 : Val} {vtables : List VTableDesc}
    (hArgs : evalArgOperandsV2 bodyLocals locals m [.move ⟨lid1, []⟩, .move ⟨lid2, []⟩] =
      .ok ([(.int .i32 false, v1), (.int .isize false, v2)], l1, m))
    (hChk1 : checkValV2 v1 (.int .i32 false) = true)
    (hChk2 : checkValV2 v2 (.int .isize false) = true) :
    evalRvalueV2 bodyLocals locals m Captured.ty_1
      (.aggregateStruct Captured.ty_1 [.move ⟨lid1, []⟩, .move ⟨lid2, []⟩]) vtables =
      .ok (.tuple [v1, v2], l1, m) := by
  unfold evalRvalueV2
  dsimp only
  rw [show (!MirTy.beq Captured.ty_1 Captured.ty_1) = false from rfl]
  simp only [Bool.false_eq_true, ↓reduceIte]
  rw [hArgs]; dsimp only
  have hChkL : checkValV2List [v1, v2] [.int .i32 false, .int .isize false] = true := by
    change (checkValV2 v1 (.int .i32 false) && (checkValV2 v2 (.int .isize false) && true)) = true
    rw [hChk1, hChk2]; rfl
  have hTM : typedArgsMatchV2 [(.int .i32 false, v1), (.int .isize false, v2)]
      [.int .i32 false, .int .isize false] = true := rfl
  change (if (!typedArgsMatchV2 [(.int .i32 false, v1), (.int .isize false, v2)]
        [.int .i32 false, .int .isize false] ||
      !checkValV2List [v1, v2] [.int .i32 false, .int .isize false]) = true then
    Except.error FaultKind.unsupported else Except.ok (Val.tuple [v1, v2], l1, m)) = _
  rw [hTM, hChkL]; rfl

theorem step_goto {entryId defId : DefId} {blk i : Nat}
    {body : Body} {bb : BasicBlock} {locals : List LocalSlot}
    {sys : Option SysrootNumOp} {rd : Option Place} {rt : Option BasicBlockId}
    {callers : List FrameState} {cm : CallerMemory} {m : MemoryState}
    {target : BasicBlockId} {s₂ : State}
    (hBody : activeFrameBody (prog entryId) ⟨defId, blk, i, locals, sys, rd, rt⟩ = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks blk = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = none)
    (hLen : Nat.beq i bb.statements.length = true)
    (hTerm : bb.terminator = .goto target)
    (hRest : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, target, 0, locals, sys, rd, rt⟩ :: callers) cm m) s₂) :
    SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i, locals, sys, rd, rt⟩ :: callers) cm m) s₂ := by
  have hEv : evalTerminatorV2 body bb ⟨defId, blk, i, locals, sys, rd, rt⟩ m cm
      (prog entryId).panicStrategy (prog entryId).hasLocalPanicHandler (prog entryId).overflowChecks =
      .step (stateV2 ⟨defId, target, 0, locals, sys, rd, rt⟩ cm m) := by
    unfold evalTerminatorV2; rw [hTerm]; rfl
  exact SafeTraceTo.same_depth
    (evalStepV2_term_callers hBody hBB hStmt hLen (.inl ⟨target, hTerm⟩) hEv)
    (Nat.le_refl _) hRest

theorem step_switch_bool {entryId defId : DefId} {blk i : Nat}
    {body : Body} {bb : BasicBlock} {locals l1 : List LocalSlot}
    {sys : Option SysrootNumOp} {rd : Option Place} {rt : Option BasicBlockId}
    {callers : List FrameState} {cm : CallerMemory} {m : MemoryState}
    {lid : LocalId} {b : Bool} {falseBlk trueBlk : BasicBlockId} {s₂ : State}
    (hBody : activeFrameBody (prog entryId) ⟨defId, blk, i, locals, sys, rd, rt⟩ = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks blk = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = none)
    (hLen : Nat.beq i bb.statements.length = true)
    (hTerm : bb.terminator = .switchInt (.move ⟨lid, []⟩) ⟨[(BitVec.ofNat 128 0, falseBlk)], trueBlk⟩)
    (hOp : evalPrimitiveOperandV2 body.locals locals m (.move ⟨lid, []⟩) = .ok (.bool b, l1, m))
    (hRest : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, if b then trueBlk else falseBlk, 0, l1, sys, rd, rt⟩ :: callers) cm m) s₂) :
    SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i, locals, sys, rd, rt⟩ :: callers) cm m) s₂ := by
  have hEv : evalTerminatorV2 body bb ⟨defId, blk, i, locals, sys, rd, rt⟩ m cm
      (prog entryId).panicStrategy (prog entryId).hasLocalPanicHandler (prog entryId).overflowChecks =
      .step (stateV2 ⟨defId, if b then trueBlk else falseBlk, 0, l1, sys, rd, rt⟩ cm m) := by
    unfold evalTerminatorV2; rw [hTerm]; dsimp only
    rw [hOp]; dsimp only
    cases b <;> rfl
  exact SafeTraceTo.same_depth
    (evalStepV2_term_callers hBody hBB hStmt hLen (.inr ⟨_, _, hTerm⟩) hEv)
    (Nat.le_refl _) hRest

theorem step_call_exec {entryId callee : DefId} {body calleeBody : Body}
    {bb calleeEndBb : BasicBlock} {f : FrameState} {callers : List FrameState}
    {cm : CallerMemory} {m m1 : MemoryState}
    {args : List Operand} {dst : Place} {target : BasicBlockId} {uw : UnwindAction}
    {dstTy retTy : MirTy} {typedArgs : List (MirTy × Val)} {vals : List Val}
    {locals1 calleeLocals calleeEndLocals locals2 : List LocalSlot}
    {old : Option Val} {retVal : Val} {endBlk endStmt : Nat} {s₂ : State}
    (hBody : activeFrameBody (prog entryId) f = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks f.blockIdx = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements f.stmtIdx = none)
    (hLen : Nat.beq f.stmtIdx bb.statements.length = true)
    (hTerm : bb.terminator = .call callee args dst (some target) uw)
    (hDst : Trusted.MirSemantics.getElem? body.locals dst.localId = some dstTy)
    (hCallee : Trusted.MirSemantics.getElem? (prog entryId).bodies callee = some calleeBody)
    (hAdm : bodyCallAdmittedV2 calleeBody = true)
    (hRetTy : Trusted.MirSemantics.getElem? calleeBody.locals 0 = some retTy)
    (hBeq : MirTy.beq retTy dstTy = true)
    (hEval : evalArgOperandsV2 body.locals f.locals m args = .ok (typedArgs, locals1, m))
    (hVals : argValues typedArgs = vals)
    (hTyped : typedArgsMatchV2 typedArgs ((calleeBody.locals.drop 1).take calleeBody.argumentCount) = true)
    (hChkArgs : checkArgsMatchV2 vals ((calleeBody.locals.drop 1).take calleeBody.argumentCount) = true)
    (hRefsArgs : refsValidInMemList m ((calleeBody.locals.drop 1).take calleeBody.argumentCount) vals = true)
    (hDisjArgs : spansPairwiseDisjoint (valueAccessSpansList m ((calleeBody.locals.drop 1).take calleeBody.argumentCount) vals) = true)
    (hLocs : initLocalsLoop calleeBody vals 0 calleeBody.locals = calleeLocals)
    (hU : (fun | .cleanup _ => false | .continue_ | .unreachable | .terminate => true) uw = true)
    (hMv : moveDefinitelyDisjoint args dst = true)
    (hLive : Trusted.MirSemantics.getElem? locals1 dst.localId = some (.immediate old))
    (hInPlace : callInPlaceArgsV2 f.locals args = false)
    (hDstMem : localIsIndirectV2 f.locals dst.localId = false)
    (hNoDynArgs : tyListHasDynV2 ((calleeBody.locals.drop 1).take calleeBody.argumentCount) = false)
    (hVt : (((prog entryId).vtables.isEmpty && calleeBody.vtables.isEmpty) ||
      vtableDescListBeq calleeBody.vtables (prog entryId).vtables) = true)
    (hGuard : CallGuard (prog entryId) Spec.safetyPre
      (stackStateV2 ({ frameV2 callee 0 0 calleeLocals with
        retDst? := some dst, retTarget? := some target } :: { f with locals := locals1 } :: callers) cm m))
    (hCalleeTrace : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 ({ frameV2 callee 0 0 calleeLocals with
        retDst? := some dst, retTarget? := some target } :: { f with locals := locals1 } :: callers) cm m)
      (stackStateV2 ({ frameV2 callee endBlk endStmt calleeEndLocals with
        retDst? := some dst, retTarget? := some target } :: { f with locals := locals1 } :: callers) cm m1))
    (hEndBB : Trusted.MirSemantics.getElem? calleeBody.basicBlocks endBlk = some calleeEndBb)
    (hEndStmt : Trusted.MirSemantics.getElem? calleeEndBb.statements endStmt = none)
    (hEndLen : Nat.beq endStmt calleeEndBb.statements.length = true)
    (hEndTerm : calleeEndBb.terminator = .return_)
    (hEndClean : calleeEndBb.cleanup = false)
    (hRetSlot : Trusted.MirSemantics.getElem? calleeEndLocals 0 = some (.immediate (some retVal)))
    (hDealloc : deallocateFrameLocalsV2 m1 calleeEndLocals = .ok m1)
    (hRetRefs : refsValidInMem m1 retTy retVal = true)
    (hRetDisj : spansPairwiseDisjoint (valueAccessSpans m1 retTy retVal) = true)
    (hDstEmp : dst.projection.isEmpty = true)
    (hRetChk : checkValV2 retVal dstTy = true)
    (hSetRet : Trusted.MirSemantics.setElem? locals1 dst.localId (.immediate (some retVal)) = some locals2)
    (hNoDynRet : tyHasDynV2 retTy = false)
    (hRest : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 ({ f with blockIdx := target, stmtIdx := 0, locals := locals2 } :: callers) cm m1) s₂) :
    SafeTraceTo (prog entryId) Spec.safetyPre (stackStateV2 (f :: callers) cm m) s₂ := by
  have hPush := evalStepV2_call_ok_imm (callers := callers) (cm := cm)
    hBody hBB hStmt hLen hTerm hDst hCallee hAdm hRetTy hBeq
    hEval hVals hTyped hChkArgs hRefsArgs hDisjArgs hLocs hU hMv hLive hInPlace hDstMem hNoDynArgs hVt
  have hWr : writePlaceV2 body.locals locals1 m1 dst dstTy retVal = .ok (locals2, m1) := by
    cases dst with
    | mk lid projs =>
      cases projs with
      | nil => exact writePlaceV2_imm_ok hRetChk hLive hSetRet
      | cons _ _ => cases hDstEmp
  have hRetStep := evalStepV2_return_call_ok (p := prog entryId)
    (body := calleeBody) (callerBody := body) (bb := calleeEndBb) (callerBb := bb)
    (f := { frameV2 callee endBlk endStmt calleeEndLocals with retDst? := some dst, retTarget? := some target })
    (caller := { f with locals := locals1 }) (rest := callers) (cm := cm)
    hCallee hEndBB hEndStmt hEndLen hEndTerm hEndClean hRetTy hRetSlot hDealloc
    hRetRefs hRetDisj rfl rfl hBody hBB hTerm hDst hLen hDstEmp hWr hNoDynRet
  exact SafeTraceTo.step hPush (fun _ => hGuard)
    (hCalleeTrace.trans (SafeTraceTo.same_depth hRetStep (by dsimp only [stackStateV2, List.length]; omega) hRest))

local macro "s_live" : tactic =>
  `(tactic| (apply step_live; rfl; rfl; rfl; rfl; rfl; rfl; rfl))
local macro "s_dead" : tactic =>
  `(tactic| (apply step_dead; rfl; rfl; rfl; rfl; rfl; rfl; rfl))
local macro "s_copy" chk:term : tactic =>
  `(tactic| (apply step_assign; rfl; rfl; rfl; rfl; rfl; exact ($chk); rfl; rfl; rfl))
local macro "s_cast" hc:term "," chk:term : tactic =>
  `(tactic| (apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_cast_move rfl rfl rfl ($hc)); exact ($chk); rfl; rfl; rfl))
local macro "s_binop" hb:term "," chk:term : tactic =>
  `(tactic| (apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_ok (fun h => by cases h) rfl rfl ($hb)); exact ($chk); rfl; rfl; rfl))
local macro "s_core" call:term "," chk:term : tactic =>
  `(tactic| (apply step_core_ok; rfl; rfl; rfl; rfl; rfl; rfl; rfl; rfl; exact ($call); exact ($chk); rfl; rfl; rfl; rfl; rfl))
local macro "s_dload" hAid:term "," hLoad:term "," chk:term : tactic =>
  `(tactic| (apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_deref_load rfl rfl rfl ($hAid) ($hLoad)); exact ($chk); rfl; rfl; rfl))
local macro "s_goto" : tactic =>
  `(tactic| (apply step_goto; rfl; rfl; rfl; rfl; rfl))

theorem checkValV2_ptr_mut_u32 {p : PtrVal} (hW : p.width = .isize) :
    checkValV2 (.ptr p) (.rawPtr .mut (.int .i32 false)) = true := by
  unfold checkValV2; dsimp only [isUnsizedTy]; rw [hW]; rfl

theorem checkValV2_ptr_mut_u16 {p : PtrVal} (hW : p.width = .isize) :
    checkValV2 (.ptr p) (.rawPtr .mut (.int .i16 false)) = true := by
  unfold checkValV2; dsimp only [isUnsizedTy]; rw [hW]; rfl

theorem checkValV2_ptr_mut_u8 {p : PtrVal} (hW : p.width = .isize) :
    checkValV2 (.ptr p) (.rawPtr .mut (.int .i8 false)) = true := by
  unfold checkValV2; dsimp only [isUnsizedTy]; rw [hW]; rfl

theorem checkValV2_ptr_mut_arr16 {p : PtrVal} (hW : p.width = .isize) :
    checkValV2 (.ptr p) (.rawPtr .mut (.array (.int .i8 false) 16)) = true := by
  unfold checkValV2; dsimp only [isUnsizedTy]; rw [hW]; rfl

theorem checkValV2_ptr_shared_arr16 {p : PtrVal} (hW : p.width = .isize) :
    checkValV2 (.ptr p) (.rawPtr .shared (.array (.int .i8 false) 16)) = true := by
  unfold checkValV2; dsimp only [isUnsizedTy]; rw [hW]; rfl

theorem checkValV2_arena {p : PtrVal} (hW : p.width = .isize) :
    checkValV2 (.tuple [.ptr p]) Captured.ty_0 = true := by
  unfold checkValV2
  change checkValV2 (.ptr p) (.rawPtr .mut (.int .i32 false)) && true = true
  rw [checkValV2_ptr_mut_u32 hW]; rfl

theorem ptr_width_of_check_arena {p : PtrVal}
    (h : checkValV2 (.tuple [.ptr p]) Captured.ty_0 = true) : p.width = .isize := by
  change (IntWidth.beq p.width .isize && true) = true at h
  cases hW : p.width <;> rw [hW] at h <;> cases h <;> rfl

theorem ptr_width_of_check_u8 {p : PtrVal}
    (h : checkValV2 (.ptr p) (.rawPtr .mut (.int .i8 false)) = true) : p.width = .isize := by
  change IntWidth.beq p.width .isize = true at h
  cases hW : p.width <;> rw [hW] at h <;> cases h <;> rfl

theorem scalar_fields_of_check {sv : ScalarVal} {w : IntWidth} {s : Bool}
    (h : checkValV2 (.scalar sv) (.int w s) = true) :
    sv.width = w ∧ sv.signed = s ∧ sv.wf = true := by
  cases sv with
  | mk w' s' bits =>
    unfold checkValV2 checkVal Val.ty? at h
    dsimp only at h
    cases hWf : ({ width := w', signed := s', bits := bits } : ScalarVal).wf with
    | false => rw [hWf] at h; cases h
    | true =>
      rw [hWf] at h
      unfold MirTy.beq at h
      have h1 := Bool.and_eq_true_iff.mp h
      exact ⟨by cases w' <;> cases w <;> cases h1.1 <;> rfl,
             by cases s' <;> cases s <;> cases h1.2 <;> rfl, rfl⟩

theorem scalar_wf_ofNat_lt {w : IntWidth} {n : Nat} (hLt : n < intWidthModulus w) :
    ({ width := w, signed := false, bits := BitVec.ofNat 128 n } : ScalarVal).wf = true := by
  show (truncateBits w (BitVec.ofNat 128 n) == BitVec.ofNat 128 n) = true
  rw [truncateBits_ofNat_of_lt w hLt]
  exact beq_self_eq_true _

theorem toNat_bitvec128_of_lt64 {n : Nat} (h : n < Nat.pow 2 64) :
    (BitVec.ofNat 128 n).toNat = n :=
  Nat.mod_eq_of_lt (Nat.lt_trans h (Nat.pow_lt_pow_right (by decide) (by decide)))

theorem eval_arena_idx {id : ScalarVal} {lane : Nat}
    (hIdW : id.width = .i32) (hIdS : id.signed = false) (hIdWf : id.wf = true)
    (hIdLt : id.bits.toNat < 65536) (hLaneLt : lane < 4) :
    let idUsize : ScalarVal := ⟨.isize, false, id.bits⟩
    let mul4 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (id.bits.toNat * 4)⟩
    let sum : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (id.bits.toNat * 4 + lane)⟩
    evalIntToIntCast (.scalar id) (.int .isize false) = .ok (.scalar idUsize) ∧
    evalBinOp .mul (.scalar idUsize) (.scalar ⟨.isize, false, BitVec.ofNat 128 4⟩) = .ok (.scalar mul4) ∧
    evalBinOp .add (.scalar mul4) (.scalar ⟨.isize, false, BitVec.ofNat 128 lane⟩) = .ok (.scalar sum) ∧
    checkValV2 (.scalar idUsize) (.int .isize false) = true ∧
    checkValV2 (.scalar mul4) (.int .isize false) = true ∧
    checkValV2 (.scalar sum) (.int .isize false) = true ∧
    sum.bits.toNat = id.bits.toNat * 4 + lane := by
  have hPow64 : Nat.pow 2 64 = 18446744073709551616 := rfl
  have hModIsize : intWidthModulus .isize = Nat.pow 2 64 := rfl
  cases id with | mk idW idS idB =>
  dsimp only at hIdW hIdS hIdWf hIdLt
  subst hIdW; subst hIdS
  have hIdLt64 : idB.toNat < Nat.pow 2 64 := by rw [hPow64]; omega
  have hMul4Lt : idB.toNat * 4 < Nat.pow 2 64 := by rw [hPow64]; omega
  have hLaneLt64 : lane < Nat.pow 2 64 := by rw [hPow64]; omega
  have hSumLt : idB.toNat * 4 + lane < Nat.pow 2 64 := by rw [hPow64]; omega
  have hIdUsizeWf : ({ width := .isize, signed := false, bits := idB } : ScalarVal).wf = true := by
    rw [← bv128_ofNat_toNat idB]
    exact scalar_wf_ofNat_lt (w := .isize) (by rw [hModIsize]; exact hIdLt64)
  have hMul4Wf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (idB.toNat * 4) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .isize) (by rw [hModIsize]; exact hMul4Lt)
  have hSumWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (idB.toNat * 4 + lane) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .isize) (by rw [hModIsize]; exact hSumLt)
  have hFourWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 4 } : ScalarVal).wf = true := by decide
  have hLaneWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 lane } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .isize) (by rw [hModIsize]; exact hLaneLt64)
  have h4Nat : (BitVec.ofNat 128 4).toNat = 4 := by decide
  have hMul4Nat : (BitVec.ofNat 128 (idB.toNat * 4)).toNat = idB.toNat * 4 := toNat_bitvec128_of_lt64 hMul4Lt
  have hLaneNat : (BitVec.ofNat 128 lane).toNat = lane := toNat_bitvec128_of_lt64 hLaneLt64
  refine ⟨evalIntToIntCast_unsigned (w1 := .i32) (w2 := .isize) hIdWf (by rw [hModIsize]; exact hIdLt64),
    ?_, ?_,
    checkValV2_scalar_ok rfl rfl hIdUsizeWf,
    checkValV2_scalar_ok rfl rfl hMul4Wf,
    checkValV2_scalar_ok rfl rfl hSumWf,
    toNat_bitvec128_of_lt64 hSumLt⟩
  · have h := evalBinOp_usize_mul hIdUsizeWf hFourWf (by rw [h4Nat]; exact hMul4Lt)
    rw [h4Nat] at h; exact h
  · have h := evalBinOp_usize_add hMul4Wf hLaneWf (by rw [hMul4Nat, hLaneNat]; exact hSumLt)
    rw [hMul4Nat, hLaneNat] at h; exact h

/-! ## Body 0: `NarrowArena::half` -/

/-- Stack-polymorphic execution of `body_0` (`NarrowArena::half`) up to its `return_` terminator. -/
theorem half_exec {entryId : DefId} {callers : List FrameState}
    {cm : CallerMemory} {m : MemoryState}
    {ptr : PtrVal} {id side high : ScalarVal} {nodes limit : Nat}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    (hPtrW : ptr.width = .isize)
    (hIdW : id.width = .i32) (hIdS : id.signed = false) (hIdWf : id.wf = true)
    (hSideW : side.width = .isize) (hSideS : side.signed = false) (hSideWf : side.wf = true)
    (hHighW : high.width = .isize) (hHighS : high.signed = false) (hHighWf : high.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hIdLt : id.bits.toNat < nodes) (hSideLt : side.bits.toNat < 2) (hHighLt : high.bits.toNat < 2) :
    let expected : PtrVal :=
      { ptr with
        offsetBytes := UInt64.ofNat
          (ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * high.bits.toNat) }
    ∃ retLocals : List LocalSlot,
      Trusted.MirSemantics.getElem? retLocals 0 = some (.immediate (some (.ptr expected))) ∧
      deallocateFrameLocalsV2 m retLocals = .ok m ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2
          ({ frameV2 0 0 0 (initLocalsLoop Captured.body_0
              [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high] 0 Captured.body_0.locals) with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2
          ({ frameV2 0 2 2 retLocals with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m) := by
  rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, _, hBounds, _, _, _, _⟩
    have hLenGe : ptr.offsetBytes.toNat + 16 * nodes ≤ a.bytes.length := Nat.le_of_ble_eq_true hBounds
    have hIdLt65 : id.bits.toNat < 65536 := by unfold Spec.narrowNodes at hNodes; omega
    have hSideEq : side = ⟨.isize, false, BitVec.ofNat 128 side.bits.toNat⟩ := by
      cases side with | mk w s b =>
      dsimp only at hSideW hSideS; subst hSideW; subst hSideS
      rw [bv128_ofNat_toNat]
    rcases eval_arena_idx hIdW hIdS hIdWf hIdLt65 (by omega : side.bits.toNat < 4) with
      ⟨hCast, hMul, hAdd0, hChkU, hChkM, hChkS, hSumNat⟩
    have hAdd : evalBinOp .add (.scalar ⟨.isize, false, BitVec.ofNat 128 (id.bits.toNat * 4)⟩)
        (.scalar side) = .ok (.scalar ⟨.isize, false, BitVec.ofNat 128 (id.bits.toNat * 4 + side.bits.toNat)⟩) := by
      have h := hAdd0; rw [← hSideEq] at h; exact h
    have hChkPtr32 := checkValV2_ptr_mut_u32 hPtrW
    have hChkId := checkValV2_scalar_ok hIdW hIdS hIdWf
    have hChkSide := checkValV2_scalar_ok hSideW hSideS hSideWf
    have hChkHigh := checkValV2_scalar_ok hHighW hHighS hHighWf
    let sum : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (id.bits.toNat * 4 + side.bits.toNat)⟩
    let p1 : PtrVal := { ptr with offsetBytes := UInt64.ofNat (ptr.offsetBytes.toNat + sum.bits.toNat * 4) }
    have hChkP1_32 := checkValV2_ptr_mut_u32 (p := p1) hPtrW
    have hChkP1_16 := checkValV2_ptr_mut_u16 (p := p1) hPtrW
    have hP1Off : p1.offsetBytes.toNat = ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat := by
      dsimp only [p1]; rw [hSumNat]
      have hEq := toNat_uint64_ofNat_lt (n := ptr.offsetBytes.toNat + (id.bits.toNat * 4 + side.bits.toNat) * 4) (by omega)
      omega
    let expected : PtrVal :=
      { ptr with
        offsetBytes := UInt64.ofNat
          (ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * high.bits.toNat) }
    have hP2Eq : { p1 with offsetBytes := UInt64.ofNat (p1.offsetBytes.toNat + high.bits.toNat * 2) } = expected := by
      dsimp only [p1, expected]; rw [hP1Off]
      have hArith : ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + high.bits.toNat * 2 =
          ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * high.bits.toNat := by omega
      rw [hArith]
    have hChkExp := checkValV2_ptr_mut_u16 (p := expected) hPtrW
    have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
    refine ⟨[.immediate (some (.ptr expected)), .immediate (some (.tuple [.ptr ptr])),
      .immediate (some (.scalar id)), .immediate (some (.scalar side)), .immediate (some (.scalar high)),
      .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead],
      by dsimp only [expected]; rw [hAid]; rfl, rfl, ?_⟩
    -- Reduce initLocalsLoop to a flat 14-element list once
    have hInitLoc : initLocalsLoop Captured.body_0
        [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high] 0 Captured.body_0.locals =
        [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar id)),
         .immediate (some (.scalar side)), .immediate (some (.scalar high)),
         .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead] := rfl
    rw [hInitLoc]
    -- bb0 (18 stmts + ptrAdd u32)
    s_live; s_live; s_live
    s_copy hChkPtr32
    s_live; s_live; s_live; s_live
    s_copy hChkId
    s_cast hCast, hChkU
    s_dead
    s_binop hMul, hChkM
    s_dead; s_live
    s_copy hChkSide
    s_binop hAdd, hChkS
    s_dead; s_dead
    s_core (execCoreCall_ptrAdd_ok (w := .i32) (lay := ⟨4, 2⟩) rfl hAid hFind hLive
        (by dsimp only; rw [hSumNat, hIsizeMax]; omega)
        (by dsimp only; rw [hSumNat]; omega)), hChkP1_32
    -- bb1 (6 stmts + ptrAdd u16)
    s_dead; s_dead
    s_copy hChkP1_16
    s_dead; s_live
    s_copy hChkHigh
    s_core (by
        have h := execCoreCall_ptrAdd_ok (w := .i16) (lay := ⟨2, 1⟩) (p := p1) (countSv := high) rfl hAid hFind hLive
          (by dsimp only; rw [hIsizeMax]; omega)
          (by dsimp only; rw [hP1Off]; omega)
        dsimp only at h; rw [hP2Eq] at h; exact h), hChkExp
    -- bb2 (2 storageDeads)
    s_dead; s_dead
    exact .refl _

theorem body0_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_0 q)
    (hSafe : Spec.halfSafety q) :
    match q.args with
    | [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high] =>
      let expected : PtrVal :=
        { ptr with
          offsetBytes := UInt64.ofNat
            (ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * high.bits.toNat) }
      WellFormedV2 (prog 0) q ∧
      BehaviorV2 (prog 0) q (.returned ⟨.ptr expected, q.callerMem⟩) ∧
      CallSiteSafetyV2 (prog 0) Spec.safetyPre q
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.halfSafety at hSafe
  dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high], hSafe =>
    rcases hSafe with ⟨nodes, limit, hInv, hIdLt, hSideLt, hHighLt⟩
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1
    unfold checkArgsMatchV2 at hChk
    have hA := Bool.and_eq_true_iff.mp hChk
    have hB := Bool.and_eq_true_iff.mp hA.2
    have hC := Bool.and_eq_true_iff.mp hB.2
    have hD := Bool.and_eq_true_iff.mp hC.2
    have hPtrW := ptr_width_of_check_arena hA.1
    rcases scalar_fields_of_check hB.1 with ⟨hIdW, hIdS, hIdWf⟩
    rcases scalar_fields_of_check hC.1 with ⟨hSideW, hSideS, hSideWf⟩
    rcases scalar_fields_of_check hD.1 with ⟨hHighW, hHighS, hHighWf⟩
    have hBound64 := arena_offset_bound64 hCM hInv
    rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
    cases hAid : ptr.allocId with
    | none => rw [hAid] at hRest; exact False.elim hRest
    | some aid =>
      rw [hAid] at hRest
      rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
      have hInvFull : Spec.NarrowArenaInv ⟨(entryMemoryWithCaller cm).allocations⟩ ptr nodes limit := by
        refine ⟨hPos, hNodes, hLim, ?_⟩
        rw [hAid]; exact ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
      have hEntryMem : entryMemoryForArgsV2 cm
          ((Captured.body_0.locals.drop 1).take Captured.body_0.argumentCount)
          [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high] = entryMemoryWithCaller cm :=
        entryMemoryForArgsV2_of_arena_find (rest := [id, side, high]) hAid hFind
      have hInit : initStateV2 (prog 0) ⟨[.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high], cm⟩ =
          .ok (stateV2 (frameV2 0 0 0 (initLocalsLoop Captured.body_0
            [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high] 0 Captured.body_0.locals))
            cm (entryMemoryWithCaller cm)) := by
        have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 0, Captured.body_0⟩ rfl
          body_adm_0 hValid
        rw [hEntryMem] at h; exact h
      rcases half_exec (entryId := 0) (callers := []) (cm := cm) (m := entryMemoryWithCaller cm)
          (retDst? := none) (retTarget? := none)
          hPtrW hIdW hIdS hIdWf hSideW hSideS hSideWf hHighW hHighS hHighWf
          hBound64 hInvFull hIdLt hSideLt hHighLt with ⟨retLocals, hRetSlot, _, hTrace⟩
      let expected : PtrVal :=
        { ptr with
          offsetBytes := UInt64.ofNat
            (ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * high.bits.toNat) }
      have hNoRodata : hasEscapingRodataPtr cm (entryMemoryWithCaller cm)
          (.rawPtr .mut (.int .i16 false)) (.ptr expected) = false := by
        unfold hasEscapingRodataPtr ptrOrRefAllocIds
        dsimp only [expected]
        rw [hAid]
        unfold anyRodataAllocId isRodataAllocId
        rw [hFind]; rfl
      have hDone0 : evalStepV2 (prog 0) (stateV2 (frameV2 0 2 2 retLocals) cm (entryMemoryWithCaller cm)) =
          .done (.returned ⟨.ptr expected, extractReturnMemoryV2 cm (entryMemoryWithCaller cm) retLocals⟩) :=
        evalStepV2_return_ok_of_noRodata rfl rfl rfl rfl rfl rfl rfl hRetSlot hNoRodata rfl rfl rfl
      rw [extractReturnMemoryV2_entry_eq retLocals hCM] at hDone0
      exact (hTrace.to_safeTraceV2 (.done (post := fun o => o = _) hDone0 rfl)).to_summary hInit

/-! ## Shared Call-Guard & Return Helpers -/

theorem return_sub_done {entryId : DefId} {body : Body} {bb : BasicBlock}
    {b i : Nat} {l : List LocalSlot} {cm : CallerMemory} {m : MemoryState}
    {retTy : MirTy} {retVal : Val}
    (hBody : Trusted.MirSemantics.getElem? (prog entryId).bodies entryId = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks b = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = none)
    (hEnd : Nat.beq i bb.statements.length = true)
    (hTerm : bb.terminator = .return_)
    (hClean : bb.cleanup = false)
    (hRetTy : Trusted.MirSemantics.getElem? body.locals 0 = some retTy)
    (hRetSlot : Trusted.MirSemantics.getElem? l 0 = some (.immediate (some retVal)))
    (hNoRodata : hasEscapingRodataPtr cm m retTy retVal = false)
    (hStay : refsStayInCallerMem cm retTy retVal = true)
    (hValid : refsValidInMem m retTy retVal = true)
    (hDisj : spansPairwiseDisjoint (valueAccessSpans m retTy retVal) = true)
    (hIds : ∀ a, a ∈ m.allocations → a.allocId ∈ allocIdsOf cm.allocations)
    (hNoDyn : tyHasDynV2 retTy = false) :
    evalStepV2 (prog entryId) (stateV2 (frameV2 entryId b i l) cm m) =
      .done (.returned ⟨retVal, extractCallerMemory cm m⟩) :=
  (evalStepV2_term hBody hBB hStmt hEnd (by rw [hTerm]; rfl)).trans
    (evalTerminatorV2_return_ok_of_sub hTerm hClean hRetTy hRetSlot hNoRodata
      hStay hValid hDisj hIds hNoDyn)

theorem bodyCallAdmitted_0 : bodyCallAdmittedV2 Captured.body_0 = true := rfl
theorem bodyCallAdmitted_3 : bodyCallAdmittedV2 Captured.body_3 = true := rfl
theorem bodyCallAdmitted_6 : bodyCallAdmittedV2 Captured.body_6 = true := rfl

theorem truncateBits_isize_0 :
    truncateBits .isize (BitVec.ofNat 128 0) = BitVec.ofNat 128 0 :=
  truncateBits_ofNat_of_lt .isize (by decide)
theorem truncateBits_isize_1 :
    truncateBits .isize (BitVec.ofNat 128 1) = BitVec.ofNat 128 1 :=
  truncateBits_ofNat_of_lt .isize (by decide)
theorem truncateBits_u32_0 :
    truncateBits .i32 (BitVec.ofNat 128 0) = BitVec.ofNat 128 0 :=
  truncateBits_ofNat_of_lt .i32 (by decide)

theorem isize_const_wf_0 :
    ({ width := .isize, signed := false, bits := BitVec.ofNat 128 0 } : ScalarVal).wf = true :=
  scalar_wf_ofNat_lt (w := .isize) (by decide)
theorem isize_const_wf_1 :
    ({ width := .isize, signed := false, bits := BitVec.ofNat 128 1 } : ScalarVal).wf = true :=
  scalar_wf_ofNat_lt (w := .isize) (by decide)
theorem u32_const_wf_0 :
    ({ width := .i32, signed := false, bits := BitVec.ofNat 128 0 } : ScalarVal).wf = true :=
  scalar_wf_ofNat_lt (w := .i32) (by decide)

theorem checkValV2_isize_0 :
    checkValV2 (.scalar ⟨.isize, false, BitVec.ofNat 128 0⟩) (.int .isize false) = true :=
  checkValV2_scalar_ok rfl rfl isize_const_wf_0
theorem checkValV2_isize_1 :
    checkValV2 (.scalar ⟨.isize, false, BitVec.ofNat 128 1⟩) (.int .isize false) = true :=
  checkValV2_scalar_ok rfl rfl isize_const_wf_1
theorem checkValV2_u32_0 :
    checkValV2 (.scalar ⟨.i32, false, BitVec.ofNat 128 0⟩) (.int .i32 false) = true :=
  checkValV2_scalar_ok rfl rfl u32_const_wf_0

theorem safetyPre_body_0 (q : Query) :
    Spec.safetyPre Captured.body_0.identity q = Spec.halfSafety q := by
  unfold Spec.safetyPre
  rw [show Captured.body_0.identity = Spec.halfId from rfl]
  simp only [↓reduceIte]

theorem safetyPre_body_3 (q : Query) :
    Spec.safetyPre Captured.body_3.identity q = Spec.linkWriteSafety q := by
  unfold Spec.safetyPre
  rw [show Captured.body_3.identity = Spec.setPrevId from rfl]
  have h0 : Spec.setPrevId ≠ Spec.halfId := by decide
  have h1 : Spec.setPrevId ≠ Spec.prevId := by decide
  have h2 : Spec.setPrevId ≠ Spec.nextId := by decide
  simp only [h0, h1, h2, ↓reduceIte]

theorem safetyPre_body_6 (q : Query) :
    Spec.safetyPre Captured.body_6.identity q = Spec.setWidthSafety q := by
  unfold Spec.safetyPre
  rw [show Captured.body_6.identity = Spec.setWidthId from rfl]
  have h0 : Spec.setWidthId ≠ Spec.halfId := by decide
  have h1 : Spec.setWidthId ≠ Spec.prevId := by decide
  have h2 : Spec.setWidthId ≠ Spec.nextId := by decide
  have h3 : Spec.setWidthId ≠ Spec.setPrevId := by decide
  have h4 : Spec.setWidthId ≠ Spec.setNextId := by decide
  have h5 : Spec.setWidthId ≠ Spec.widthId := by decide
  simp only [h0, h1, h2, h3, h4, h5, ↓reduceIte]

theorem checkValV2_u16_to_u32 {sv : ScalarVal}
    (hW : sv.width = .i16) (hS : sv.signed = false) (hWf : sv.wf = true) :
    evalIntToIntCast (.scalar sv) (.int .i32 false) = .ok (.scalar ⟨.i32, false, sv.bits⟩) ∧
    checkValV2 (.scalar ⟨.i32, false, sv.bits⟩) (.int .i32 false) = true := by
  cases sv with | mk w s b =>
  dsimp only at hW hS hWf; subst hW; subst hS
  have hLt16 : b.toNat < Nat.pow 2 16 := by
    have hEq : truncateBits .i16 b = b := eq_of_beq hWf
    have hLt : (truncateBits .i16 b).toNat < Nat.pow 2 16 := by
      unfold truncateBits bvZeroExtend bvExtractLsb
      have hExt : (b.extractLsb 15 0).toNat < 2 ^ 16 := (b.extractLsb 15 0).isLt
      have hMod : (BitVec.ofNat 128 (b.extractLsb 15 0).toNat).toNat = (b.extractLsb 15 0).toNat :=
        Nat.mod_eq_of_lt (Nat.lt_trans hExt (Nat.pow_lt_pow_right (by decide) (by decide)))
      change (BitVec.ofNat 128 (b.extractLsb 15 0).toNat).toNat < 2 ^ 16
      rw [hMod]; exact hExt
    rw [← hEq]; exact hLt
  have hLt32 : b.toNat < intWidthModulus .i32 := by
    change b.toNat < Nat.pow 2 32
    exact Nat.lt_trans hLt16 (by decide)
  have hWf32 : ({ width := .i32, signed := false, bits := b } : ScalarVal).wf = true := by
    rw [← bv128_ofNat_toNat b]
    exact scalar_wf_ofNat_lt (w := .i32) hLt32
  exact ⟨evalIntToIntCast_unsigned (w1 := .i16) (w2 := .i32) hWf hLt32,
         checkValV2_scalar_ok rfl rfl hWf32⟩

/-! ## Bodies 1 & 2: `NarrowArena::prev` and `NarrowArena::next` -/

theorem body1_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_1 q)
    (hSafe : Spec.linkReadSafety q) :
    match q.args with
    | [.tuple [.ptr ptr], .scalar id, .scalar side] =>
      WellFormedV2 (prog 1) q ∧
      CallSiteSafetyV2 (prog 1) Spec.safetyPre q ∧
      ∀ nodes limit,
        Spec.NarrowArenaInv q.callerMem ptr nodes limit →
        id.bits.toNat < nodes → side.bits.toNat < 2 →
        ∃ sv : ScalarVal,
          sv.bits.toNat < nodes ∧
          BehaviorV2 (prog 1) q (.returned ⟨.scalar sv, q.callerMem⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.linkReadSafety at hSafe
  dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar id, .scalar side], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1
    unfold checkArgsMatchV2 at hChk
    have hA := Bool.and_eq_true_iff.mp hChk
    have hB := Bool.and_eq_true_iff.mp hA.2
    have hC := Bool.and_eq_true_iff.mp hB.2
    have hPtrW := ptr_width_of_check_arena hA.1
    rcases scalar_fields_of_check hB.1 with ⟨hIdW, hIdS, hIdWf⟩
    rcases scalar_fields_of_check hC.1 with ⟨hSideW, hSideS, hSideWf⟩
    have hChkArena := checkValV2_arena hPtrW
    have hChkId := checkValV2_scalar_ok hIdW hIdS hIdWf
    have hChkSide := checkValV2_scalar_ok hSideW hSideS hSideWf
    have hRun : ∀ nodes limit,
        Spec.NarrowArenaInv cm ptr nodes limit →
        id.bits.toNat < nodes → side.bits.toNat < 2 →
        ∃ sv : ScalarVal,
          sv.bits.toNat < nodes ∧
          WellFormedV2 (prog 1) ⟨[.tuple [.ptr ptr], .scalar id, .scalar side], cm⟩ ∧
          BehaviorV2 (prog 1) ⟨[.tuple [.ptr ptr], .scalar id, .scalar side], cm⟩
            (.returned ⟨.scalar sv, cm⟩) ∧
          CallSiteSafetyV2 (prog 1) Spec.safetyPre
            ⟨[.tuple [.ptr ptr], .scalar id, .scalar side], cm⟩ := by
      intro nodes limit hInv hIdLt hSideLt
      have hBound64 := arena_offset_bound64 hCM hInv
      rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
      cases hAid : ptr.allocId with
      | none => rw [hAid] at hRest; exact False.elim hRest
      | some aid =>
        rw [hAid] at hRest
        rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hInvM : Spec.NarrowArenaInv ⟨(entryMemoryWithCaller cm).allocations⟩ ptr nodes limit := by
          refine ⟨hPos, hNodes, hLim, ?_⟩
          rw [hAid]; exact ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hEntryMem : entryMemoryForArgsV2 cm
            ((Captured.body_1.locals.drop 1).take Captured.body_1.argumentCount)
            [.tuple [.ptr ptr], .scalar id, .scalar side] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_arena_find (rest := [id, side]) hAid hFind
        have hInit : initStateV2 (prog 1) ⟨[.tuple [.ptr ptr], .scalar id, .scalar side], cm⟩ =
            .ok (stateV2 (frameV2 1 0 0 (initLocalsLoop Captured.body_1
              [.tuple [.ptr ptr], .scalar id, .scalar side] 0 Captured.body_1.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 1, Captured.body_1⟩ rfl body_adm_1 hValid
          rw [hEntryMem] at h; exact h
        let high0 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 0⟩
        rcases half_exec (entryId := 1) (callers := _) (cm := cm) (m := entryMemoryWithCaller cm)
            (high := high0) (retDst? := some ⟨5, []⟩) (retTarget? := some 1)
            hPtrW hIdW hIdS hIdWf hSideW hSideS hSideWf rfl rfl isize_const_wf_0
            hBound64 hInvM hIdLt hSideLt (by decide) with ⟨halfRetLoc, hHalfRetSlot, hHalfDealloc, hHalfTrace⟩
        let pHalf : PtrVal :=
          { ptr with
            offsetBytes := UInt64.ofNat
              (ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 0) }
        have hPHalfOff : pHalf.offsetBytes.toNat =
            ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 0 :=
          toNat_uint64_ofNat_lt (by omega)
        rcases arena_load_u16_ok hInvM hIdLt hSideLt (by decide : 0 < 2) with
          ⟨aid', sv16, hAid', hSv16W, hSv16S, hSv16Wf, hSv16Lt, _, hLoad16, hChkSv16⟩
        have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
        subst aid'
        have hLoadP : loadIndirectV2 (entryMemoryWithCaller cm) (.int .i16 false)
            ⟨aid, pHalf.offsetBytes.toNat⟩ = .ok (some (.scalar sv16)) := by
          rw [hPHalfOff]; exact hLoad16
        rcases checkValV2_u16_to_u32 hSv16W hSv16S hSv16Wf with ⟨hCast32, hChkSv32⟩
        let sv32 : ScalarVal := ⟨.i32, false, sv16.bits⟩
        have hChkArgsHalf : checkArgsMatchV2
            [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high0]
            ((Captured.body_0.locals.drop 1).take Captured.body_0.argumentCount) = true := by
          change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))) = true
          rw [hChkArena, hChkId, hChkSide, checkValV2_isize_0]; rfl
        have hTrace : SafeTraceV2 (prog 1) Spec.safetyPre
            (fun o => o = .returned ⟨.scalar sv32, cm⟩)
            (stateV2 (frameV2 1 0 0 (initLocalsLoop Captured.body_1
              [.tuple [.ptr ptr], .scalar id, .scalar side] 0 Captured.body_1.locals))
              cm (entryMemoryWithCaller cm)) := by
          have hTo : SafeTraceTo (prog 1) Spec.safetyPre
              (stateV2 (frameV2 1 0 0 (initLocalsLoop Captured.body_1
                [.tuple [.ptr ptr], .scalar id, .scalar side] 0 Captured.body_1.locals))
                cm (entryMemoryWithCaller cm))
              (stateV2 (frameV2 1 1 7
                [.immediate (some (.scalar sv32)), .immediate (some (.tuple [.ptr ptr])),
                 .immediate (some (.scalar id)), .immediate (some (.scalar side)),
                 .dead, .dead, .dead, .dead, .dead]) cm (entryMemoryWithCaller cm)) := by
            have hInitLoc : initLocalsLoop Captured.body_1
                [.tuple [.ptr ptr], .scalar id, .scalar side] 0 Captured.body_1.locals =
                [.immediate none, .immediate (some (.tuple [.ptr ptr])),
                 .immediate (some (.scalar id)), .immediate (some (.scalar side)),
                 .dead, .dead, .dead, .dead, .dead] := rfl
            rw [hInitLoc]
            -- bb0 (8 stmts + call half)
            s_live; s_live; s_live
            s_copy hChkArena
            s_live; s_copy hChkId
            s_live; s_copy hChkSide
            apply step_call_exec (callee := 0) (calleeBody := Captured.body_0)
              (endBlk := 2) (endStmt := 2) (retVal := .ptr pHalf)
              (vals := [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high0])
              (calleeEndLocals := halfRetLoc)
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact bodyCallAdmitted_0
            · rfl
            · rfl
            · dsimp only [high0]; rw [← truncateBits_isize_0]; rfl
            · rfl
            · rfl
            · exact hChkArgsHalf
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
                (by rw [safetyPre_body_0]; exact ⟨nodes, limit, hInvM, hIdLt, hSideLt, by decide⟩)
            · exact hHalfTrace
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact hHalfRetSlot
            · exact hHalfDealloc
            · rfl
            · rfl
            · rfl
            · exact checkValV2_ptr_mut_u16 hPtrW
            · rfl
            · rfl
            -- bb1 (7 stmts)
            s_dead; s_dead; s_dead
            s_dload hAid, hLoadP, hChkSv16
            s_cast hCast32, hChkSv32
            s_dead; s_dead
            exact .refl _
          have hDone : evalStepV2 (prog 1)
              (stateV2 (frameV2 1 1 7
                [.immediate (some (.scalar sv32)), .immediate (some (.tuple [.ptr ptr])),
                 .immediate (some (.scalar id)), .immediate (some (.scalar side)),
                 .dead, .dead, .dead, .dead, .dead]) cm (entryMemoryWithCaller cm)) =
              .done (.returned ⟨.scalar sv32, cm⟩) :=
            evalStepV2_return_entry_ok hCM rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
          exact hTo.to_safeTraceV2 (.done hDone rfl)
        rcases hTrace.to_summary hInit with ⟨hWF, hBeh, hCS⟩
        exact ⟨sv32, hSv16Lt, hWF, hBeh, hCS⟩
    rcases hSafe with ⟨nodes0, limit0, hInv0, hId0, hSide0⟩
    rcases hRun nodes0 limit0 hInv0 hId0 hSide0 with ⟨_, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun nodes limit hInv hId hSide =>
      let ⟨sv, hLt, _, hBeh, _⟩ := hRun nodes limit hInv hId hSide
      ⟨sv, hLt, hBeh⟩⟩

theorem body2_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_2 q)
    (hSafe : Spec.linkReadSafety q) :
    match q.args with
    | [.tuple [.ptr ptr], .scalar id, .scalar side] =>
      WellFormedV2 (prog 2) q ∧
      CallSiteSafetyV2 (prog 2) Spec.safetyPre q ∧
      ∀ nodes limit,
        Spec.NarrowArenaInv q.callerMem ptr nodes limit →
        id.bits.toNat < nodes → side.bits.toNat < 2 →
        ∃ sv : ScalarVal,
          sv.bits.toNat < nodes ∧
          BehaviorV2 (prog 2) q (.returned ⟨.scalar sv, q.callerMem⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.linkReadSafety at hSafe
  dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar id, .scalar side], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1
    unfold checkArgsMatchV2 at hChk
    have hA := Bool.and_eq_true_iff.mp hChk
    have hB := Bool.and_eq_true_iff.mp hA.2
    have hC := Bool.and_eq_true_iff.mp hB.2
    have hPtrW := ptr_width_of_check_arena hA.1
    rcases scalar_fields_of_check hB.1 with ⟨hIdW, hIdS, hIdWf⟩
    rcases scalar_fields_of_check hC.1 with ⟨hSideW, hSideS, hSideWf⟩
    have hChkArena := checkValV2_arena hPtrW
    have hChkId := checkValV2_scalar_ok hIdW hIdS hIdWf
    have hChkSide := checkValV2_scalar_ok hSideW hSideS hSideWf
    have hRun : ∀ nodes limit,
        Spec.NarrowArenaInv cm ptr nodes limit →
        id.bits.toNat < nodes → side.bits.toNat < 2 →
        ∃ sv : ScalarVal,
          sv.bits.toNat < nodes ∧
          WellFormedV2 (prog 2) ⟨[.tuple [.ptr ptr], .scalar id, .scalar side], cm⟩ ∧
          BehaviorV2 (prog 2) ⟨[.tuple [.ptr ptr], .scalar id, .scalar side], cm⟩
            (.returned ⟨.scalar sv, cm⟩) ∧
          CallSiteSafetyV2 (prog 2) Spec.safetyPre
            ⟨[.tuple [.ptr ptr], .scalar id, .scalar side], cm⟩ := by
      intro nodes limit hInv hIdLt hSideLt
      have hBound64 := arena_offset_bound64 hCM hInv
      rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
      cases hAid : ptr.allocId with
      | none => rw [hAid] at hRest; exact False.elim hRest
      | some aid =>
        rw [hAid] at hRest
        rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hInvM : Spec.NarrowArenaInv ⟨(entryMemoryWithCaller cm).allocations⟩ ptr nodes limit := by
          refine ⟨hPos, hNodes, hLim, ?_⟩
          rw [hAid]; exact ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hEntryMem : entryMemoryForArgsV2 cm
            ((Captured.body_2.locals.drop 1).take Captured.body_2.argumentCount)
            [.tuple [.ptr ptr], .scalar id, .scalar side] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_arena_find (rest := [id, side]) hAid hFind
        have hInit : initStateV2 (prog 2) ⟨[.tuple [.ptr ptr], .scalar id, .scalar side], cm⟩ =
            .ok (stateV2 (frameV2 2 0 0 (initLocalsLoop Captured.body_2
              [.tuple [.ptr ptr], .scalar id, .scalar side] 0 Captured.body_2.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 2, Captured.body_2⟩ rfl body_adm_2 hValid
          rw [hEntryMem] at h; exact h
        let high1 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 1⟩
        rcases half_exec (entryId := 2) (callers := _) (cm := cm) (m := entryMemoryWithCaller cm)
            (high := high1) (retDst? := some ⟨5, []⟩) (retTarget? := some 1)
            hPtrW hIdW hIdS hIdWf hSideW hSideS hSideWf rfl rfl isize_const_wf_1
            hBound64 hInvM hIdLt hSideLt (by decide) with ⟨halfRetLoc, hHalfRetSlot, hHalfDealloc, hHalfTrace⟩
        let pHalf : PtrVal :=
          { ptr with
            offsetBytes := UInt64.ofNat
              (ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 1) }
        have hPHalfOff : pHalf.offsetBytes.toNat =
            ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 1 :=
          toNat_uint64_ofNat_lt (by omega)
        rcases arena_load_u16_ok hInvM hIdLt hSideLt (by decide : 1 < 2) with
          ⟨aid', sv16, hAid', hSv16W, hSv16S, hSv16Wf, hSv16Lt, _, hLoad16, hChkSv16⟩
        have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
        subst aid'
        have hLoadP : loadIndirectV2 (entryMemoryWithCaller cm) (.int .i16 false)
            ⟨aid, pHalf.offsetBytes.toNat⟩ = .ok (some (.scalar sv16)) := by
          rw [hPHalfOff]; exact hLoad16
        rcases checkValV2_u16_to_u32 hSv16W hSv16S hSv16Wf with ⟨hCast32, hChkSv32⟩
        let sv32 : ScalarVal := ⟨.i32, false, sv16.bits⟩
        have hChkArgsHalf : checkArgsMatchV2
            [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high1]
            ((Captured.body_0.locals.drop 1).take Captured.body_0.argumentCount) = true := by
          change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))) = true
          rw [hChkArena, hChkId, hChkSide, checkValV2_isize_1]; rfl
        have hTrace : SafeTraceV2 (prog 2) Spec.safetyPre
            (fun o => o = .returned ⟨.scalar sv32, cm⟩)
            (stateV2 (frameV2 2 0 0 (initLocalsLoop Captured.body_2
              [.tuple [.ptr ptr], .scalar id, .scalar side] 0 Captured.body_2.locals))
              cm (entryMemoryWithCaller cm)) := by
          have hTo : SafeTraceTo (prog 2) Spec.safetyPre
              (stateV2 (frameV2 2 0 0 (initLocalsLoop Captured.body_2
                [.tuple [.ptr ptr], .scalar id, .scalar side] 0 Captured.body_2.locals))
                cm (entryMemoryWithCaller cm))
              (stateV2 (frameV2 2 1 7
                [.immediate (some (.scalar sv32)), .immediate (some (.tuple [.ptr ptr])),
                 .immediate (some (.scalar id)), .immediate (some (.scalar side)),
                 .dead, .dead, .dead, .dead, .dead]) cm (entryMemoryWithCaller cm)) := by
            have hInitLoc : initLocalsLoop Captured.body_2
                [.tuple [.ptr ptr], .scalar id, .scalar side] 0 Captured.body_2.locals =
                [.immediate none, .immediate (some (.tuple [.ptr ptr])),
                 .immediate (some (.scalar id)), .immediate (some (.scalar side)),
                 .dead, .dead, .dead, .dead, .dead] := rfl
            rw [hInitLoc]
            s_live; s_live; s_live
            s_copy hChkArena
            s_live; s_copy hChkId
            s_live; s_copy hChkSide
            apply step_call_exec (callee := 0) (calleeBody := Captured.body_0)
              (endBlk := 2) (endStmt := 2) (retVal := .ptr pHalf)
              (vals := [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high1])
              (calleeEndLocals := halfRetLoc)
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact bodyCallAdmitted_0
            · rfl
            · rfl
            · dsimp only [high1]; rw [← truncateBits_isize_1]; rfl
            · rfl
            · rfl
            · exact hChkArgsHalf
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
                (by rw [safetyPre_body_0]; exact ⟨nodes, limit, hInvM, hIdLt, hSideLt, by decide⟩)
            · exact hHalfTrace
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact hHalfRetSlot
            · exact hHalfDealloc
            · rfl
            · rfl
            · rfl
            · exact checkValV2_ptr_mut_u16 hPtrW
            · rfl
            · rfl
            s_dead; s_dead; s_dead
            s_dload hAid, hLoadP, hChkSv16
            s_cast hCast32, hChkSv32
            s_dead; s_dead
            exact .refl _
          have hDone : evalStepV2 (prog 2)
              (stateV2 (frameV2 2 1 7
                [.immediate (some (.scalar sv32)), .immediate (some (.tuple [.ptr ptr])),
                 .immediate (some (.scalar id)), .immediate (some (.scalar side)),
                 .dead, .dead, .dead, .dead, .dead]) cm (entryMemoryWithCaller cm)) =
              .done (.returned ⟨.scalar sv32, cm⟩) :=
            evalStepV2_return_entry_ok hCM rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
          exact hTo.to_safeTraceV2 (.done hDone rfl)
        rcases hTrace.to_summary hInit with ⟨hWF, hBeh, hCS⟩
        exact ⟨sv32, hSv16Lt, hWF, hBeh, hCS⟩
    rcases hSafe with ⟨nodes0, limit0, hInv0, hId0, hSide0⟩
    rcases hRun nodes0 limit0 hInv0 hId0 hSide0 with ⟨_, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun nodes limit hInv hId hSide =>
      let ⟨sv, hLt, _, hBeh, _⟩ := hRun nodes limit hInv hId hSide
      ⟨sv, hLt, hBeh⟩⟩

/-! ## Bodies 3 & 4: `NarrowArena::set_prev` and `NarrowArena::set_next` -/

/-- Stack-polymorphic execution of `body_3` (`NarrowArena::set_prev`), reused by `body_10`. -/
theorem set_prev_exec {entryId : DefId} {callers : List FrameState}
    {cm : CallerMemory} {m : MemoryState}
    {ptr : PtrVal} {id side to : ScalarVal} {nodes limit : Nat}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    (hPtrW : ptr.width = .isize)
    (hIdW : id.width = .i32) (hIdS : id.signed = false) (hIdWf : id.wf = true)
    (hSideW : side.width = .isize) (hSideS : side.signed = false) (hSideWf : side.wf = true)
    (hToW : to.width = .i32) (hToS : to.signed = false) (hToWf : to.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hIdLt : id.bits.toNat < nodes) (hSideLt : side.bits.toNat < 2) (hToLt : to.bits.toNat < nodes) :
    ∃ (m' : MemoryState) (retLocals : List LocalSlot),
      Trusted.MirSemantics.getElem? retLocals 0 = some (.immediate (some .unit)) ∧
      deallocateFrameLocalsV2 m' retLocals = .ok m' ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Spec.NarrowArenaInv ⟨m'.allocations⟩ ptr nodes limit ∧
      ArenaLinkUpdated m.allocations m'.allocations ptr id.bits.toNat side.bits.toNat 0 to.bits.toNat ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2
          ({ frameV2 3 0 0 (initLocalsLoop Captured.body_3
              [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] 0 Captured.body_3.locals) with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2
          ({ frameV2 3 1 7 retLocals with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m') := by
  have hInvCopy := hInv
  rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, _, _, _, _⟩
    have hToLt16 : to.bits.toNat < 65536 := by unfold Spec.narrowNodes at hNodes; omega
    have hChkArena := checkValV2_arena hPtrW
    have hChkId := checkValV2_scalar_ok hIdW hIdS hIdWf
    have hChkSide := checkValV2_scalar_ok hSideW hSideS hSideWf
    have hChkTo := checkValV2_scalar_ok hToW hToS hToWf
    let high0 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 0⟩
    have hChkArgsHalf : checkArgsMatchV2
        [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high0]
        ((Captured.body_0.locals.drop 1).take Captured.body_0.argumentCount) = true := by
      change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))) = true
      rw [hChkArena, hChkId, hChkSide, checkValV2_isize_0]; rfl
    let to16 : ScalarVal := ⟨.i16, false, to.bits⟩
    have hTo16Wf : to16.wf = true := by
      dsimp only [to16]
      rw [← bv128_ofNat_toNat to.bits]
      exact scalar_wf_ofNat_lt (w := .i16) hToLt16
    have hCast16 : evalIntToIntCast (.scalar to) (.int .i16 false) = .ok (.scalar to16) := by
      cases to with | mk w s b =>
      dsimp only at hToW hToS hToWf hToLt16; subst hToW; subst hToS
      exact evalIntToIntCast_u32_to_u16 hToWf hToLt16
    have hChkTo16 : checkValV2 (.scalar to16) (.int .i16 false) = true :=
      checkValV2_scalar_ok rfl rfl hTo16Wf
    rcases arena_store_u16_preserves hInvCopy hIdLt hSideLt (by decide : 0 < 2)
        rfl rfl hTo16Wf hToLt with ⟨aid', m', hAid', hStore, hAllocIds, hInv', hUp⟩
    have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
    subst aid'
    let pHalf : PtrVal :=
      { ptr with
        offsetBytes := UInt64.ofNat
          (ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 0) }
    have hPHalfOff : pHalf.offsetBytes.toNat =
        ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 0 :=
      toNat_uint64_ofNat_lt (by omega)
    have hStoreP : storeIndirectV2 m (.int .i16 false) ⟨aid, pHalf.offsetBytes.toNat⟩ (.scalar to16) = .ok m' := by
      rw [hPHalfOff]; exact hStore
    rcases half_exec (entryId := entryId) (callers := _) (cm := cm) (m := m)
        (high := high0) (retDst? := some ⟨6, []⟩) (retTarget? := some 1)
        hPtrW hIdW hIdS hIdWf hSideW hSideS hSideWf rfl rfl isize_const_wf_0
        hBound64 hInvCopy hIdLt hSideLt (by decide) with ⟨halfRetLoc, hHalfRetSlot, hHalfDealloc, hHalfTrace⟩
    refine ⟨m',
      [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
       .immediate (some (.scalar id)), .immediate (some (.scalar side)),
       .immediate (some (.scalar to)), .dead, .dead, .dead, .dead, .dead],
      rfl, rfl, hAllocIds, hInv', hUp, ?_⟩
    have hInitLoc : initLocalsLoop Captured.body_3
        [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] 0 Captured.body_3.locals =
        [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
         .immediate (some (.scalar id)), .immediate (some (.scalar side)),
         .immediate (some (.scalar to)), .dead, .dead, .dead, .dead, .dead] := rfl
    rw [hInitLoc]
    -- bb0 (9 stmts + call half)
    s_live; s_copy hChkTo
    s_live; s_live; s_copy hChkArena
    s_live; s_copy hChkId
    s_live; s_copy hChkSide
    apply step_call_exec (callee := 0) (calleeBody := Captured.body_0)
      (endBlk := 2) (endStmt := 2) (retVal := .ptr pHalf)
      (vals := [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high0])
      (calleeEndLocals := halfRetLoc)
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · exact bodyCallAdmitted_0
    · rfl
    · rfl
    · dsimp only [high0]; rw [← truncateBits_isize_0]; rfl
    · rfl
    · rfl
    · exact hChkArgsHalf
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
        (by rw [safetyPre_body_0]; exact ⟨nodes, limit, hInvCopy, hIdLt, hSideLt, by decide⟩)
    · exact hHalfTrace
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · exact hHalfRetSlot
    · exact hHalfDealloc
    · rfl
    · rfl
    · rfl
    · exact checkValV2_ptr_mut_u16 hPtrW
    · rfl
    · rfl
    -- bb1 (7 stmts)
    s_dead; s_dead; s_dead
    apply step_deref_store (lay := ⟨2, 1⟩) (pv := pHalf) (aid := aid) (a := a)
      rfl rfl rfl rfl rfl rfl rfl
      (evalRvalueV2_cast_move rfl rfl rfl hCast16)
      hChkTo16 hAid hFind hLive hMut hStoreP rfl
    s_dead; s_dead
    s_copy rfl
    exact .refl _

theorem body3_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_3 q)
    (hSafe : Spec.linkWriteSafety q) :
    match q.args with
    | [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] =>
      WellFormedV2 (prog 3) q ∧
      CallSiteSafetyV2 (prog 3) Spec.safetyPre q ∧
      ∀ nodes limit,
        Spec.NarrowArenaInv q.callerMem ptr nodes limit →
        id.bits.toNat < nodes → side.bits.toNat < 2 → to.bits.toNat < nodes →
        ∃ cm' : CallerMemory,
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          BehaviorV2 (prog 3) q (.returned ⟨.unit, cm'⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.linkWriteSafety at hSafe
  dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1
    unfold checkArgsMatchV2 at hChk
    have hA := Bool.and_eq_true_iff.mp hChk
    have hB := Bool.and_eq_true_iff.mp hA.2
    have hC := Bool.and_eq_true_iff.mp hB.2
    have hD := Bool.and_eq_true_iff.mp hC.2
    have hPtrW := ptr_width_of_check_arena hA.1
    rcases scalar_fields_of_check hB.1 with ⟨hIdW, hIdS, hIdWf⟩
    rcases scalar_fields_of_check hC.1 with ⟨hSideW, hSideS, hSideWf⟩
    rcases scalar_fields_of_check hD.1 with ⟨hToW, hToS, hToWf⟩
    have hRun : ∀ nodes limit,
        Spec.NarrowArenaInv cm ptr nodes limit →
        id.bits.toNat < nodes → side.bits.toNat < 2 → to.bits.toNat < nodes →
        ∃ cm' : CallerMemory,
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          WellFormedV2 (prog 3) ⟨[.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to], cm⟩ ∧
          BehaviorV2 (prog 3) ⟨[.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to], cm⟩
            (.returned ⟨.unit, cm'⟩) ∧
          CallSiteSafetyV2 (prog 3) Spec.safetyPre
            ⟨[.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to], cm⟩ := by
      intro nodes limit hInv hIdLt hSideLt hToLt
      have hBound64 := arena_offset_bound64 hCM hInv
      have hInvOrig := hInv
      rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
      cases hAid : ptr.allocId with
      | none => rw [hAid] at hRest; exact False.elim hRest
      | some aid =>
        rw [hAid] at hRest
        rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hInvM : Spec.NarrowArenaInv ⟨(entryMemoryWithCaller cm).allocations⟩ ptr nodes limit := by
          refine ⟨hPos, hNodes, hLim, ?_⟩
          rw [hAid]; exact ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hEntryMem : entryMemoryForArgsV2 cm
            ((Captured.body_3.locals.drop 1).take Captured.body_3.argumentCount)
            [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_arena_find (rest := [id, side, to]) hAid hFind
        have hInit : initStateV2 (prog 3) ⟨[.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to], cm⟩ =
            .ok (stateV2 (frameV2 3 0 0 (initLocalsLoop Captured.body_3
              [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] 0 Captured.body_3.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 3, Captured.body_3⟩ rfl body_adm_3 hValid
          rw [hEntryMem] at h; exact h
        rcases set_prev_exec (entryId := 3) (callers := []) (cm := cm) (m := entryMemoryWithCaller cm)
            (retDst? := none) (retTarget? := none)
            hPtrW hIdW hIdS hIdWf hSideW hSideS hSideWf hToW hToS hToWf
            hBound64 hInvM hIdLt hSideLt hToLt with ⟨m', retLoc, hRetSlot, _, hAllocIds, hInv', _, hTo⟩
        have hDone : evalStepV2 (prog 3) (stateV2 (frameV2 3 1 7 retLoc) cm m') =
            .done (.returned ⟨.unit, extractCallerMemory cm m'⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl hRetSlot rfl rfl rfl rfl hAllocIds rfl
        rcases (hTo.to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with
          ⟨hWF, hBeh, hCS⟩
        exact ⟨extractCallerMemory cm m', narrowArenaInv_extractCaller hInvOrig hInv', hWF, hBeh, hCS⟩
    rcases hSafe with ⟨nodes0, limit0, hInv0, hId0, hSide0, hTo0⟩
    rcases hRun nodes0 limit0 hInv0 hId0 hSide0 hTo0 with ⟨_, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun nodes limit hInv hId hSide hTo =>
      let ⟨cm', hInv', _, hBeh, _⟩ := hRun nodes limit hInv hId hSide hTo
      ⟨cm', hInv', hBeh⟩⟩

theorem body4_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_4 q)
    (hSafe : Spec.linkWriteSafety q) :
    match q.args with
    | [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] =>
      WellFormedV2 (prog 4) q ∧
      CallSiteSafetyV2 (prog 4) Spec.safetyPre q ∧
      ∀ nodes limit,
        Spec.NarrowArenaInv q.callerMem ptr nodes limit →
        id.bits.toNat < nodes → side.bits.toNat < 2 → to.bits.toNat < nodes →
        ∃ cm' : CallerMemory,
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          BehaviorV2 (prog 4) q (.returned ⟨.unit, cm'⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.linkWriteSafety at hSafe
  dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1
    unfold checkArgsMatchV2 at hChk
    have hA := Bool.and_eq_true_iff.mp hChk
    have hB := Bool.and_eq_true_iff.mp hA.2
    have hC := Bool.and_eq_true_iff.mp hB.2
    have hD := Bool.and_eq_true_iff.mp hC.2
    have hPtrW := ptr_width_of_check_arena hA.1
    rcases scalar_fields_of_check hB.1 with ⟨hIdW, hIdS, hIdWf⟩
    rcases scalar_fields_of_check hC.1 with ⟨hSideW, hSideS, hSideWf⟩
    rcases scalar_fields_of_check hD.1 with ⟨hToW, hToS, hToWf⟩
    have hChkArena := checkValV2_arena hPtrW
    have hChkId := checkValV2_scalar_ok hIdW hIdS hIdWf
    have hChkSide := checkValV2_scalar_ok hSideW hSideS hSideWf
    have hChkTo := checkValV2_scalar_ok hToW hToS hToWf
    have hRun : ∀ nodes limit,
        Spec.NarrowArenaInv cm ptr nodes limit →
        id.bits.toNat < nodes → side.bits.toNat < 2 → to.bits.toNat < nodes →
        ∃ cm' : CallerMemory,
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          WellFormedV2 (prog 4) ⟨[.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to], cm⟩ ∧
          BehaviorV2 (prog 4) ⟨[.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to], cm⟩
            (.returned ⟨.unit, cm'⟩) ∧
          CallSiteSafetyV2 (prog 4) Spec.safetyPre
            ⟨[.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to], cm⟩ := by
      intro nodes limit hInv hIdLt hSideLt hToLt
      have hBound64 := arena_offset_bound64 hCM hInv
      have hInvOrig := hInv
      rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
      cases hAid : ptr.allocId with
      | none => rw [hAid] at hRest; exact False.elim hRest
      | some aid =>
        rw [hAid] at hRest
        rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hInvM : Spec.NarrowArenaInv ⟨(entryMemoryWithCaller cm).allocations⟩ ptr nodes limit := by
          refine ⟨hPos, hNodes, hLim, ?_⟩
          rw [hAid]; exact ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hEntryMem : entryMemoryForArgsV2 cm
            ((Captured.body_4.locals.drop 1).take Captured.body_4.argumentCount)
            [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_arena_find (rest := [id, side, to]) hAid hFind
        have hInit : initStateV2 (prog 4) ⟨[.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to], cm⟩ =
            .ok (stateV2 (frameV2 4 0 0 (initLocalsLoop Captured.body_4
              [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] 0 Captured.body_4.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 4, Captured.body_4⟩ rfl body_adm_4 hValid
          rw [hEntryMem] at h; exact h
        have hToLt16 : to.bits.toNat < 65536 := by unfold Spec.narrowNodes at hNodes; omega
        let high1 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 1⟩
        have hChkArgsHalf : checkArgsMatchV2
            [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high1]
            ((Captured.body_0.locals.drop 1).take Captured.body_0.argumentCount) = true := by
          change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))) = true
          rw [hChkArena, hChkId, hChkSide, checkValV2_isize_1]; rfl
        let to16 : ScalarVal := ⟨.i16, false, to.bits⟩
        have hTo16Wf : to16.wf = true := by
          dsimp only [to16]; rw [← bv128_ofNat_toNat to.bits]
          exact scalar_wf_ofNat_lt (w := .i16) hToLt16
        have hCast16 : evalIntToIntCast (.scalar to) (.int .i16 false) = .ok (.scalar to16) := by
          cases to with | mk w s b =>
          dsimp only at hToW hToS hToWf hToLt16; subst hToW; subst hToS
          exact evalIntToIntCast_u32_to_u16 hToWf hToLt16
        have hChkTo16 : checkValV2 (.scalar to16) (.int .i16 false) = true :=
          checkValV2_scalar_ok rfl rfl hTo16Wf
        rcases arena_store_u16_preserves hInvM hIdLt hSideLt (by decide : 1 < 2)
            rfl rfl hTo16Wf hToLt with ⟨aid', m', hAid', hStore, hAllocIds, hInv', hUp⟩
        have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
        subst aid'
        let pHalf : PtrVal :=
          { ptr with
            offsetBytes := UInt64.ofNat
              (ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 1) }
        have hPHalfOff : pHalf.offsetBytes.toNat =
            ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 1 :=
          toNat_uint64_ofNat_lt (by omega)
        have hStoreP : storeIndirectV2 (entryMemoryWithCaller cm) (.int .i16 false)
            ⟨aid, pHalf.offsetBytes.toNat⟩ (.scalar to16) = .ok m' := by
          rw [hPHalfOff]; exact hStore
        rcases half_exec (entryId := 4) (callers := _) (cm := cm) (m := entryMemoryWithCaller cm)
            (high := high1) (retDst? := some ⟨6, []⟩) (retTarget? := some 1)
            hPtrW hIdW hIdS hIdWf hSideW hSideS hSideWf rfl rfl isize_const_wf_1
            hBound64 hInvM hIdLt hSideLt (by decide) with ⟨halfRetLoc, hHalfRetSlot, hHalfDealloc, hHalfTrace⟩
        have hTo : SafeTraceTo (prog 4) Spec.safetyPre
            (stateV2 (frameV2 4 0 0 (initLocalsLoop Captured.body_4
              [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] 0 Captured.body_4.locals))
              cm (entryMemoryWithCaller cm))
            (stateV2 (frameV2 4 1 7
              [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
               .immediate (some (.scalar id)), .immediate (some (.scalar side)),
               .immediate (some (.scalar to)), .dead, .dead, .dead, .dead, .dead]) cm m') := by
          have hInitLoc : initLocalsLoop Captured.body_4
              [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] 0 Captured.body_4.locals =
              [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
               .immediate (some (.scalar id)), .immediate (some (.scalar side)),
               .immediate (some (.scalar to)), .dead, .dead, .dead, .dead, .dead] := rfl
          rw [hInitLoc]
          s_live; s_copy hChkTo
          s_live; s_live; s_copy hChkArena
          s_live; s_copy hChkId
          s_live; s_copy hChkSide
          apply step_call_exec (callee := 0) (calleeBody := Captured.body_0)
            (endBlk := 2) (endStmt := 2) (retVal := .ptr pHalf)
            (vals := [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high1])
            (calleeEndLocals := halfRetLoc)
          · rfl
          · rfl
          · rfl
          · rfl
          · rfl
          · rfl
          · rfl
          · exact bodyCallAdmitted_0
          · rfl
          · rfl
          · dsimp only [high1]; rw [← truncateBits_isize_1]; rfl
          · rfl
          · rfl
          · exact hChkArgsHalf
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
              (by rw [safetyPre_body_0]; exact ⟨nodes, limit, hInvM, hIdLt, hSideLt, by decide⟩)
          · exact hHalfTrace
          · rfl
          · rfl
          · rfl
          · rfl
          · rfl
          · exact hHalfRetSlot
          · exact hHalfDealloc
          · rfl
          · rfl
          · rfl
          · exact checkValV2_ptr_mut_u16 hPtrW
          · rfl
          · rfl
          s_dead; s_dead; s_dead
          apply step_deref_store (lay := ⟨2, 1⟩) (pv := pHalf) (aid := aid) (a := a)
            rfl rfl rfl rfl rfl rfl rfl
            (evalRvalueV2_cast_move rfl rfl rfl hCast16)
            hChkTo16 hAid hFind hLive hMut hStoreP rfl
          s_dead; s_dead
          s_copy rfl
          exact .refl _
        have hDone : evalStepV2 (prog 4) (stateV2 (frameV2 4 1 7
            [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
             .immediate (some (.scalar id)), .immediate (some (.scalar side)),
             .immediate (some (.scalar to)), .dead, .dead, .dead, .dead, .dead]) cm m') =
            .done (.returned ⟨.unit, extractCallerMemory cm m'⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl hAllocIds rfl
        rcases (hTo.to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with
          ⟨hWF, hBeh, hCS⟩
        exact ⟨extractCallerMemory cm m', narrowArenaInv_extractCaller hInvOrig hInv', hWF, hBeh, hCS⟩
    rcases hSafe with ⟨nodes0, limit0, hInv0, hId0, hSide0, hTo0⟩
    rcases hRun nodes0 limit0 hInv0 hId0 hSide0 hTo0 with ⟨_, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun nodes limit hInv hId hSide hTo =>
      let ⟨cm', hInv', _, hBeh, _⟩ := hRun nodes limit hInv hId hSide hTo
      ⟨cm', hInv', hBeh⟩⟩

/-! ## Bodies 5 & 7: `NarrowArena::width` and `NarrowArena::word` -/

theorem body5_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_5 q)
    (hSafe : Spec.nodeReadSafety q) :
    WellFormedV2 (prog 5) q ∧
    CallSiteSafetyV2 (prog 5) Spec.safetyPre q ∧
    ∃ sv : ScalarVal,
      BehaviorV2 (prog 5) q (.returned ⟨.scalar sv, q.callerMem⟩) := by
  rcases q with ⟨args, cm⟩
  unfold Spec.nodeReadSafety at hSafe
  dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar id], hSafe =>
    rcases hSafe with ⟨nodes, limit, hInv, hIdLt⟩
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1
    unfold checkArgsMatchV2 at hChk
    have hA := Bool.and_eq_true_iff.mp hChk
    have hB := Bool.and_eq_true_iff.mp hA.2
    have hPtrW := ptr_width_of_check_arena hA.1
    rcases scalar_fields_of_check hB.1 with ⟨hIdW, hIdS, hIdWf⟩
    have hBound64 := arena_offset_bound64 hCM hInv
    rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
    cases hAid : ptr.allocId with
    | none => rw [hAid] at hRest; exact False.elim hRest
    | some aid =>
      rw [hAid] at hRest
      rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
      have hLenGe : ptr.offsetBytes.toNat + 16 * nodes ≤ a.bytes.length := Nat.le_of_ble_eq_true hBnd
      have hInvM : Spec.NarrowArenaInv ⟨(entryMemoryWithCaller cm).allocations⟩ ptr nodes limit := by
        refine ⟨hPos, hNodes, hLim, ?_⟩
        rw [hAid]; exact ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
      have hEntryMem : entryMemoryForArgsV2 cm
          ((Captured.body_5.locals.drop 1).take Captured.body_5.argumentCount)
          [.tuple [.ptr ptr], .scalar id] = entryMemoryWithCaller cm :=
        entryMemoryForArgsV2_of_arena_find (rest := [id]) hAid hFind
      have hInit : initStateV2 (prog 5) ⟨[.tuple [.ptr ptr], .scalar id], cm⟩ =
          .ok (stateV2 (frameV2 5 0 0 (initLocalsLoop Captured.body_5
            [.tuple [.ptr ptr], .scalar id] 0 Captured.body_5.locals))
            cm (entryMemoryWithCaller cm)) := by
        have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 5, Captured.body_5⟩ rfl body_adm_5 hValid
        rw [hEntryMem] at h; exact h
      have hIdLt65 : id.bits.toNat < 65536 := by unfold Spec.narrowNodes at hNodes; omega
      rcases eval_arena_idx (lane := 2) hIdW hIdS hIdWf hIdLt65 (by decide) with
        ⟨hCast, hMul, hAdd, hChkU, hChkM, hChkS, hSumNat⟩
      let sum : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (id.bits.toNat * 4 + 2)⟩
      let pW : PtrVal := { ptr with offsetBytes := UInt64.ofNat (ptr.offsetBytes.toNat + sum.bits.toNat * 4) }
      have hPWOff : pW.offsetBytes.toNat = ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * 2 := by
        dsimp only [pW]; rw [hSumNat]
        have hEq := toNat_uint64_ofNat_lt (n := ptr.offsetBytes.toNat + (id.bits.toNat * 4 + 2) * 4) (by omega)
        omega
      rcases arena_load_u32_ok (lane := 2) hInvM hIdLt (.inl rfl) with
        ⟨aid', sv, hAid', _, _, _, _, _, hLoad, hChkSv⟩
      have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
      subst aid'
      have hLoadP : loadIndirectV2 (entryMemoryWithCaller cm) (.int .i32 false)
          ⟨aid, pW.offsetBytes.toNat⟩ = .ok (some (.scalar sv)) := by
        rw [hPWOff]; exact hLoad
      have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
      have hTo : SafeTraceTo (prog 5) Spec.safetyPre
          (stateV2 (frameV2 5 0 0 (initLocalsLoop Captured.body_5
            [.tuple [.ptr ptr], .scalar id] 0 Captured.body_5.locals)) cm (entryMemoryWithCaller cm))
          (stateV2 (frameV2 5 1 4
            [.immediate (some (.scalar sv)), .immediate (some (.tuple [.ptr ptr])),
             .immediate (some (.scalar id)), .dead, .dead, .dead, .dead, .dead, .dead])
            cm (entryMemoryWithCaller cm)) := by
        have hInitLoc : initLocalsLoop Captured.body_5
            [.tuple [.ptr ptr], .scalar id] 0 Captured.body_5.locals =
            [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar id)),
             .dead, .dead, .dead, .dead, .dead, .dead] := rfl
        rw [hInitLoc]
        s_live; s_live
        s_copy (checkValV2_ptr_mut_u32 hPtrW)
        s_live; s_live; s_live; s_live
        s_copy (checkValV2_scalar_ok hIdW hIdS hIdWf)
        s_cast hCast, hChkU
        s_dead
        s_binop hMul, hChkM
        s_dead
        s_binop hAdd, hChkS
        s_dead
        s_core (execCoreCall_ptrAdd_ok (w := .i32) (lay := ⟨4, 2⟩) rfl hAid hFind hLive
            (by dsimp only; rw [hSumNat, hIsizeMax]; omega)
            (by dsimp only; rw [hSumNat]; omega)), (checkValV2_ptr_mut_u32 hPtrW)
        s_dead; s_dead
        s_dload hAid, hLoadP, hChkSv
        s_dead
        exact .refl _
      have hDone : evalStepV2 (prog 5)
          (stateV2 (frameV2 5 1 4
            [.immediate (some (.scalar sv)), .immediate (some (.tuple [.ptr ptr])),
             .immediate (some (.scalar id)), .dead, .dead, .dead, .dead, .dead, .dead])
            cm (entryMemoryWithCaller cm)) = .done (.returned ⟨.scalar sv, cm⟩) :=
        evalStepV2_return_entry_ok hCM rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
      rcases (hTo.to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with
        ⟨hWF, hBeh, hCS⟩
      exact ⟨hWF, hCS, sv, hBeh⟩

theorem body7_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_7 q)
    (hSafe : Spec.nodeReadSafety q) :
    match q.args with
    | [.tuple [.ptr ptr], .scalar id] =>
      WellFormedV2 (prog 7) q ∧
      CallSiteSafetyV2 (prog 7) Spec.safetyPre q ∧
      ∀ nodes limit,
        Spec.NarrowArenaInv q.callerMem ptr nodes limit →
        id.bits.toNat < nodes →
        ∃ sv : ScalarVal,
          Nat.mod sv.bits.toNat Spec.flatSpace ≤ limit ∧
          BehaviorV2 (prog 7) q (.returned ⟨.scalar sv, q.callerMem⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.nodeReadSafety at hSafe
  dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar id], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1
    unfold checkArgsMatchV2 at hChk
    have hA := Bool.and_eq_true_iff.mp hChk
    have hB := Bool.and_eq_true_iff.mp hA.2
    have hPtrW := ptr_width_of_check_arena hA.1
    rcases scalar_fields_of_check hB.1 with ⟨hIdW, hIdS, hIdWf⟩
    have hRun : ∀ nodes limit,
        Spec.NarrowArenaInv cm ptr nodes limit →
        id.bits.toNat < nodes →
        ∃ sv : ScalarVal,
          Nat.mod sv.bits.toNat Spec.flatSpace ≤ limit ∧
          WellFormedV2 (prog 7) ⟨[.tuple [.ptr ptr], .scalar id], cm⟩ ∧
          BehaviorV2 (prog 7) ⟨[.tuple [.ptr ptr], .scalar id], cm⟩ (.returned ⟨.scalar sv, cm⟩) ∧
          CallSiteSafetyV2 (prog 7) Spec.safetyPre ⟨[.tuple [.ptr ptr], .scalar id], cm⟩ := by
      intro nodes limit hInv hIdLt
      have hBound64 := arena_offset_bound64 hCM hInv
      rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
      cases hAid : ptr.allocId with
      | none => rw [hAid] at hRest; exact False.elim hRest
      | some aid =>
        rw [hAid] at hRest
        rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hLenGe : ptr.offsetBytes.toNat + 16 * nodes ≤ a.bytes.length := Nat.le_of_ble_eq_true hBnd
        have hInvM : Spec.NarrowArenaInv ⟨(entryMemoryWithCaller cm).allocations⟩ ptr nodes limit := by
          refine ⟨hPos, hNodes, hLim, ?_⟩
          rw [hAid]; exact ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hEntryMem : entryMemoryForArgsV2 cm
            ((Captured.body_7.locals.drop 1).take Captured.body_7.argumentCount)
            [.tuple [.ptr ptr], .scalar id] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_arena_find (rest := [id]) hAid hFind
        have hInit : initStateV2 (prog 7) ⟨[.tuple [.ptr ptr], .scalar id], cm⟩ =
            .ok (stateV2 (frameV2 7 0 0 (initLocalsLoop Captured.body_7
              [.tuple [.ptr ptr], .scalar id] 0 Captured.body_7.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 7, Captured.body_7⟩ rfl body_adm_7 hValid
          rw [hEntryMem] at h; exact h
        have hIdLt65 : id.bits.toNat < 65536 := by unfold Spec.narrowNodes at hNodes; omega
        rcases eval_arena_idx (lane := 3) hIdW hIdS hIdWf hIdLt65 (by decide) with
          ⟨hCast, hMul, hAdd, hChkU, hChkM, hChkS, hSumNat⟩
        let sum : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (id.bits.toNat * 4 + 3)⟩
        let pW : PtrVal := { ptr with offsetBytes := UInt64.ofNat (ptr.offsetBytes.toNat + sum.bits.toNat * 4) }
        have hPWOff : pW.offsetBytes.toNat = ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * 3 := by
          dsimp only [pW]; rw [hSumNat]
          have hEq := toNat_uint64_ofNat_lt (n := ptr.offsetBytes.toNat + (id.bits.toNat * 4 + 3) * 4) (by omega)
          omega
        rcases arena_load_u32_ok (lane := 3) hInvM hIdLt (.inr rfl) with
          ⟨aid', sv, hAid', _, _, _, hModLe, _, hLoad, hChkSv⟩
        have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
        subst aid'
        have hLoadP : loadIndirectV2 (entryMemoryWithCaller cm) (.int .i32 false)
            ⟨aid, pW.offsetBytes.toNat⟩ = .ok (some (.scalar sv)) := by
          rw [hPWOff]; exact hLoad
        have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
        have hTo : SafeTraceTo (prog 7) Spec.safetyPre
            (stateV2 (frameV2 7 0 0 (initLocalsLoop Captured.body_7
              [.tuple [.ptr ptr], .scalar id] 0 Captured.body_7.locals)) cm (entryMemoryWithCaller cm))
            (stateV2 (frameV2 7 1 4
              [.immediate (some (.scalar sv)), .immediate (some (.tuple [.ptr ptr])),
               .immediate (some (.scalar id)), .dead, .dead, .dead, .dead, .dead, .dead])
              cm (entryMemoryWithCaller cm)) := by
          have hInitLoc : initLocalsLoop Captured.body_7
              [.tuple [.ptr ptr], .scalar id] 0 Captured.body_7.locals =
              [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar id)),
               .dead, .dead, .dead, .dead, .dead, .dead] := rfl
          rw [hInitLoc]
          s_live; s_live
          s_copy (checkValV2_ptr_mut_u32 hPtrW)
          s_live; s_live; s_live; s_live
          s_copy (checkValV2_scalar_ok hIdW hIdS hIdWf)
          s_cast hCast, hChkU
          s_dead
          s_binop hMul, hChkM
          s_dead
          s_binop hAdd, hChkS
          s_dead
          s_core (execCoreCall_ptrAdd_ok (w := .i32) (lay := ⟨4, 2⟩) rfl hAid hFind hLive
              (by dsimp only; rw [hSumNat, hIsizeMax]; omega)
              (by dsimp only; rw [hSumNat]; omega)), (checkValV2_ptr_mut_u32 hPtrW)
          s_dead; s_dead
          s_dload hAid, hLoadP, hChkSv
          s_dead
          exact .refl _
        have hDone : evalStepV2 (prog 7)
            (stateV2 (frameV2 7 1 4
              [.immediate (some (.scalar sv)), .immediate (some (.tuple [.ptr ptr])),
               .immediate (some (.scalar id)), .dead, .dead, .dead, .dead, .dead, .dead])
              cm (entryMemoryWithCaller cm)) = .done (.returned ⟨.scalar sv, cm⟩) :=
          evalStepV2_return_entry_ok hCM rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
        rcases (hTo.to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with
          ⟨hWF, hBeh, hCS⟩
        exact ⟨sv, hModLe rfl, hWF, hBeh, hCS⟩
    rcases hSafe with ⟨nodes0, limit0, hInv0, hId0⟩
    rcases hRun nodes0 limit0 hInv0 hId0 with ⟨_, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun nodes limit hInv hId =>
      let ⟨sv, hMod, _, hBeh, _⟩ := hRun nodes limit hInv hId
      ⟨sv, hMod, hBeh⟩⟩

/-! ## Bodies 6 & 8: `NarrowArena::set_width` and `NarrowArena::set_word` -/

/-- Stack-polymorphic execution of `body_6` (`NarrowArena::set_width`), reused by `body_10`. -/
theorem set_width_exec {entryId : DefId} {callers : List FrameState}
    {cm : CallerMemory} {m : MemoryState}
    {ptr : PtrVal} {id v : ScalarVal} {nodes limit : Nat}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    (hPtrW : ptr.width = .isize)
    (hIdW : id.width = .i32) (hIdS : id.signed = false) (hIdWf : id.wf = true)
    (hVW : v.width = .i32) (hVS : v.signed = false) (hVWf : v.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hIdLt : id.bits.toNat < nodes) :
    ∃ (m' : MemoryState) (retLocals : List LocalSlot),
      Trusted.MirSemantics.getElem? retLocals 0 = some (.immediate (some .unit)) ∧
      deallocateFrameLocalsV2 m' retLocals = .ok m' ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Spec.NarrowArenaInv ⟨m'.allocations⟩ ptr nodes limit ∧
      ArenaU32Updated m.allocations m'.allocations ptr id.bits.toNat 2 v.bits.toNat ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2
          ({ frameV2 6 0 0 (initLocalsLoop Captured.body_6
              [.tuple [.ptr ptr], .scalar id, .scalar v] 0 Captured.body_6.locals) with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2
          ({ frameV2 6 1 6 retLocals with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m') := by
  have hInvCopy := hInv
  rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, _, _, _, _⟩
    have hLenGe : ptr.offsetBytes.toNat + 16 * nodes ≤ a.bytes.length := Nat.le_of_ble_eq_true hBnd
    have hIdLt65 : id.bits.toNat < 65536 := by unfold Spec.narrowNodes at hNodes; omega
    rcases eval_arena_idx (lane := 2) hIdW hIdS hIdWf hIdLt65 (by decide) with
      ⟨hCast, hMul, hAdd, hChkU, hChkM, hChkS, hSumNat⟩
    let sum : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (id.bits.toNat * 4 + 2)⟩
    let pW : PtrVal := { ptr with offsetBytes := UInt64.ofNat (ptr.offsetBytes.toNat + sum.bits.toNat * 4) }
    have hPWOff : pW.offsetBytes.toNat = ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * 2 := by
      dsimp only [pW]; rw [hSumNat]
      have hEq := toNat_uint64_ofNat_lt (n := ptr.offsetBytes.toNat + (id.bits.toNat * 4 + 2) * 4) (by omega)
      omega
    rcases arena_store_u32_preserves (lane := 2) hInvCopy hIdLt (.inl rfl)
        hVW hVS hVWf (fun h => by cases h) with ⟨aid', m', hAid', hStore, hAllocIds, hInv', hUp⟩
    have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
    subst aid'
    have hStoreP : storeIndirectV2 m (.int .i32 false) ⟨aid, pW.offsetBytes.toNat⟩ (.scalar v) = .ok m' := by
      rw [hPWOff]; exact hStore
    have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
    refine ⟨m',
      [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
       .immediate (some (.scalar id)), .immediate (some (.scalar v)),
       .dead, .dead, .dead, .dead, .dead, .dead, .dead],
      rfl, rfl, hAllocIds, hInv', hUp, ?_⟩
    have hInitLoc : initLocalsLoop Captured.body_6
        [.tuple [.ptr ptr], .scalar id, .scalar v] 0 Captured.body_6.locals =
        [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
         .immediate (some (.scalar id)), .immediate (some (.scalar v)),
         .dead, .dead, .dead, .dead, .dead, .dead, .dead] := rfl
    rw [hInitLoc]
    s_live; s_copy (checkValV2_scalar_ok hVW hVS hVWf)
    s_live; s_live
    s_copy (checkValV2_ptr_mut_u32 hPtrW)
    s_live; s_live; s_live; s_live
    s_copy (checkValV2_scalar_ok hIdW hIdS hIdWf)
    s_cast hCast, hChkU
    s_dead
    s_binop hMul, hChkM
    s_dead
    s_binop hAdd, hChkS
    s_dead
    s_core (execCoreCall_ptrAdd_ok (w := .i32) (lay := ⟨4, 2⟩) rfl hAid hFind hLive
        (by dsimp only; rw [hSumNat, hIsizeMax]; omega)
        (by dsimp only; rw [hSumNat]; omega)), (checkValV2_ptr_mut_u32 hPtrW)
    s_dead; s_dead
    apply step_deref_store (lay := ⟨4, 2⟩) (pv := pW) (aid := aid) (a := a)
      rfl rfl rfl rfl rfl rfl rfl rfl
      (checkValV2_scalar_ok hVW hVS hVWf) hAid hFind hLive hMut hStoreP rfl
    s_dead; s_dead
    s_copy rfl
    exact .refl _

theorem body6_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_6 q)
    (hSafe : Spec.setWidthSafety q) :
    match q.args with
    | [.tuple [.ptr ptr], .scalar id, .scalar _] =>
      WellFormedV2 (prog 6) q ∧
      CallSiteSafetyV2 (prog 6) Spec.safetyPre q ∧
      ∀ nodes limit,
        Spec.NarrowArenaInv q.callerMem ptr nodes limit →
        id.bits.toNat < nodes →
        ∃ cm' : CallerMemory,
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          BehaviorV2 (prog 6) q (.returned ⟨.unit, cm'⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.setWidthSafety at hSafe
  dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar id, .scalar v], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1
    unfold checkArgsMatchV2 at hChk
    have hA := Bool.and_eq_true_iff.mp hChk
    have hB := Bool.and_eq_true_iff.mp hA.2
    have hC := Bool.and_eq_true_iff.mp hB.2
    have hPtrW := ptr_width_of_check_arena hA.1
    rcases scalar_fields_of_check hB.1 with ⟨hIdW, hIdS, hIdWf⟩
    rcases scalar_fields_of_check hC.1 with ⟨hVW, hVS, hVWf⟩
    have hRun : ∀ nodes limit,
        Spec.NarrowArenaInv cm ptr nodes limit →
        id.bits.toNat < nodes →
        ∃ cm' : CallerMemory,
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          WellFormedV2 (prog 6) ⟨[.tuple [.ptr ptr], .scalar id, .scalar v], cm⟩ ∧
          BehaviorV2 (prog 6) ⟨[.tuple [.ptr ptr], .scalar id, .scalar v], cm⟩ (.returned ⟨.unit, cm'⟩) ∧
          CallSiteSafetyV2 (prog 6) Spec.safetyPre ⟨[.tuple [.ptr ptr], .scalar id, .scalar v], cm⟩ := by
      intro nodes limit hInv hIdLt
      have hBound64 := arena_offset_bound64 hCM hInv
      have hInvOrig := hInv
      rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
      cases hAid : ptr.allocId with
      | none => rw [hAid] at hRest; exact False.elim hRest
      | some aid =>
        rw [hAid] at hRest
        rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hInvM : Spec.NarrowArenaInv ⟨(entryMemoryWithCaller cm).allocations⟩ ptr nodes limit := by
          refine ⟨hPos, hNodes, hLim, ?_⟩
          rw [hAid]; exact ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hEntryMem : entryMemoryForArgsV2 cm
            ((Captured.body_6.locals.drop 1).take Captured.body_6.argumentCount)
            [.tuple [.ptr ptr], .scalar id, .scalar v] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_arena_find (rest := [id, v]) hAid hFind
        have hInit : initStateV2 (prog 6) ⟨[.tuple [.ptr ptr], .scalar id, .scalar v], cm⟩ =
            .ok (stateV2 (frameV2 6 0 0 (initLocalsLoop Captured.body_6
              [.tuple [.ptr ptr], .scalar id, .scalar v] 0 Captured.body_6.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 6, Captured.body_6⟩ rfl body_adm_6 hValid
          rw [hEntryMem] at h; exact h
        rcases set_width_exec (entryId := 6) (callers := []) (cm := cm) (m := entryMemoryWithCaller cm)
            (retDst? := none) (retTarget? := none)
            hPtrW hIdW hIdS hIdWf hVW hVS hVWf hBound64 hInvM hIdLt with
          ⟨m', retLoc, hRetSlot, _, hAllocIds, hInv', _, hTo⟩
        have hDone : evalStepV2 (prog 6) (stateV2 (frameV2 6 1 6 retLoc) cm m') =
            .done (.returned ⟨.unit, extractCallerMemory cm m'⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl hRetSlot rfl rfl rfl rfl hAllocIds rfl
        rcases (hTo.to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with
          ⟨hWF, hBeh, hCS⟩
        exact ⟨extractCallerMemory cm m', narrowArenaInv_extractCaller hInvOrig hInv', hWF, hBeh, hCS⟩
    rcases hSafe with ⟨nodes0, limit0, hInv0, hId0⟩
    rcases hRun nodes0 limit0 hInv0 hId0 with ⟨_, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun nodes limit hInv hId =>
      let ⟨cm', hInv', _, hBeh, _⟩ := hRun nodes limit hInv hId
      ⟨cm', hInv', hBeh⟩⟩

theorem body8_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_8 q)
    (hSafe : Spec.setWordSafety q) :
    match q.args with
    | [.tuple [.ptr ptr], .scalar id, .scalar w] =>
      WellFormedV2 (prog 8) q ∧
      CallSiteSafetyV2 (prog 8) Spec.safetyPre q ∧
      ∀ nodes limit,
        Spec.NarrowArenaInv q.callerMem ptr nodes limit →
        id.bits.toNat < nodes →
        Nat.mod w.bits.toNat Spec.flatSpace ≤ limit →
        ∃ cm' : CallerMemory,
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          BehaviorV2 (prog 8) q (.returned ⟨.unit, cm'⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.setWordSafety at hSafe
  dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar id, .scalar w], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1
    unfold checkArgsMatchV2 at hChk
    have hA := Bool.and_eq_true_iff.mp hChk
    have hB := Bool.and_eq_true_iff.mp hA.2
    have hC := Bool.and_eq_true_iff.mp hB.2
    have hPtrW := ptr_width_of_check_arena hA.1
    rcases scalar_fields_of_check hB.1 with ⟨hIdW, hIdS, hIdWf⟩
    rcases scalar_fields_of_check hC.1 with ⟨hWW, hWS, hWWf⟩
    have hRun : ∀ nodes limit,
        Spec.NarrowArenaInv cm ptr nodes limit →
        id.bits.toNat < nodes →
        Nat.mod w.bits.toNat Spec.flatSpace ≤ limit →
        ∃ cm' : CallerMemory,
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          WellFormedV2 (prog 8) ⟨[.tuple [.ptr ptr], .scalar id, .scalar w], cm⟩ ∧
          BehaviorV2 (prog 8) ⟨[.tuple [.ptr ptr], .scalar id, .scalar w], cm⟩ (.returned ⟨.unit, cm'⟩) ∧
          CallSiteSafetyV2 (prog 8) Spec.safetyPre ⟨[.tuple [.ptr ptr], .scalar id, .scalar w], cm⟩ := by
      intro nodes limit hInv hIdLt hWMod
      have hBound64 := arena_offset_bound64 hCM hInv
      have hInvOrig := hInv
      rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
      cases hAid : ptr.allocId with
      | none => rw [hAid] at hRest; exact False.elim hRest
      | some aid =>
        rw [hAid] at hRest
        rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hLenGe : ptr.offsetBytes.toNat + 16 * nodes ≤ a.bytes.length := Nat.le_of_ble_eq_true hBnd
        have hInvM : Spec.NarrowArenaInv ⟨(entryMemoryWithCaller cm).allocations⟩ ptr nodes limit := by
          refine ⟨hPos, hNodes, hLim, ?_⟩
          rw [hAid]; exact ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hEntryMem : entryMemoryForArgsV2 cm
            ((Captured.body_8.locals.drop 1).take Captured.body_8.argumentCount)
            [.tuple [.ptr ptr], .scalar id, .scalar w] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_arena_find (rest := [id, w]) hAid hFind
        have hInit : initStateV2 (prog 8) ⟨[.tuple [.ptr ptr], .scalar id, .scalar w], cm⟩ =
            .ok (stateV2 (frameV2 8 0 0 (initLocalsLoop Captured.body_8
              [.tuple [.ptr ptr], .scalar id, .scalar w] 0 Captured.body_8.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 8, Captured.body_8⟩ rfl body_adm_8 hValid
          rw [hEntryMem] at h; exact h
        have hIdLt65 : id.bits.toNat < 65536 := by unfold Spec.narrowNodes at hNodes; omega
        rcases eval_arena_idx (lane := 3) hIdW hIdS hIdWf hIdLt65 (by decide) with
          ⟨hCast, hMul, hAdd, hChkU, hChkM, hChkS, hSumNat⟩
        let sum : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (id.bits.toNat * 4 + 3)⟩
        let pW : PtrVal := { ptr with offsetBytes := UInt64.ofNat (ptr.offsetBytes.toNat + sum.bits.toNat * 4) }
        have hPWOff : pW.offsetBytes.toNat = ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * 3 := by
          dsimp only [pW]; rw [hSumNat]
          have hEq := toNat_uint64_ofNat_lt (n := ptr.offsetBytes.toNat + (id.bits.toNat * 4 + 3) * 4) (by omega)
          omega
        rcases arena_store_u32_preserves (lane := 3) hInvM hIdLt (.inr rfl)
            hWW hWS hWWf (fun _ => hWMod) with ⟨aid', m', hAid', hStore, hAllocIds, hInv', hUp⟩
        have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
        subst aid'
        have hStoreP : storeIndirectV2 (entryMemoryWithCaller cm) (.int .i32 false)
            ⟨aid, pW.offsetBytes.toNat⟩ (.scalar w) = .ok m' := by
          rw [hPWOff]; exact hStore
        have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
        have hTo : SafeTraceTo (prog 8) Spec.safetyPre
            (stateV2 (frameV2 8 0 0 (initLocalsLoop Captured.body_8
              [.tuple [.ptr ptr], .scalar id, .scalar w] 0 Captured.body_8.locals))
              cm (entryMemoryWithCaller cm))
            (stateV2 (frameV2 8 1 6
              [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
               .immediate (some (.scalar id)), .immediate (some (.scalar w)),
               .dead, .dead, .dead, .dead, .dead, .dead, .dead]) cm m') := by
          have hInitLoc : initLocalsLoop Captured.body_8
              [.tuple [.ptr ptr], .scalar id, .scalar w] 0 Captured.body_8.locals =
              [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
               .immediate (some (.scalar id)), .immediate (some (.scalar w)),
               .dead, .dead, .dead, .dead, .dead, .dead, .dead] := rfl
          rw [hInitLoc]
          s_live; s_copy (checkValV2_scalar_ok hWW hWS hWWf)
          s_live; s_live
          s_copy (checkValV2_ptr_mut_u32 hPtrW)
          s_live; s_live; s_live; s_live
          s_copy (checkValV2_scalar_ok hIdW hIdS hIdWf)
          s_cast hCast, hChkU
          s_dead
          s_binop hMul, hChkM
          s_dead
          s_binop hAdd, hChkS
          s_dead
          s_core (execCoreCall_ptrAdd_ok (w := .i32) (lay := ⟨4, 2⟩) rfl hAid hFind hLive
              (by dsimp only; rw [hSumNat, hIsizeMax]; omega)
              (by dsimp only; rw [hSumNat]; omega)), (checkValV2_ptr_mut_u32 hPtrW)
          s_dead; s_dead
          apply step_deref_store (lay := ⟨4, 2⟩) (pv := pW) (aid := aid) (a := a)
            rfl rfl rfl rfl rfl rfl rfl rfl
            (checkValV2_scalar_ok hWW hWS hWWf) hAid hFind hLive hMut hStoreP rfl
          s_dead; s_dead
          s_copy rfl
          exact .refl _
        have hDone : evalStepV2 (prog 8) (stateV2 (frameV2 8 1 6
            [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
             .immediate (some (.scalar id)), .immediate (some (.scalar w)),
             .dead, .dead, .dead, .dead, .dead, .dead, .dead]) cm m') =
            .done (.returned ⟨.unit, extractCallerMemory cm m'⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl hAllocIds rfl
        rcases (hTo.to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with
          ⟨hWF, hBeh, hCS⟩
        exact ⟨extractCallerMemory cm m', narrowArenaInv_extractCaller hInvOrig hInv', hWF, hBeh, hCS⟩
    rcases hSafe with ⟨nodes0, limit0, hInv0, hId0, hW0⟩
    rcases hRun nodes0 limit0 hInv0 hId0 hW0 with ⟨_, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun nodes limit hInv hId hWMod =>
      let ⟨cm', hInv', _, hBeh, _⟩ := hRun nodes limit hInv hId hWMod
      ⟨cm', hInv', hBeh⟩⟩

/-! ## Body 9: `inline_join` -/

theorem truncateBits_i32_19 :
    truncateBits .i32 (BitVec.ofNat 128 19) = BitVec.ofNat 128 19 :=
  truncateBits_ofNat_of_lt .i32 (by decide)

theorem truncateBits_i32_flatMask :
    truncateBits .i32 (BitVec.ofNat 128 524287) = BitVec.ofNat 128 524287 :=
  truncateBits_ofNat_of_lt .i32 (by decide)

theorem checkValV2_ty1 {v1 v2 : Val}
    (h1 : checkValV2 v1 (.int .i32 false) = true)
    (h2 : checkValV2 v2 (.int .isize false) = true) :
    checkValV2 (.tuple [v1, v2]) Captured.ty_1 = true := by
  change (checkValV2 v1 (.int .i32 false) && (checkValV2 v2 (.int .isize false) && true)) = true
  rw [h1, h2]; rfl

theorem evalRvalueV2_binop_const_ok {bodyLocals : List MirTy} {locals l1 : List LocalSlot}
    {m : MemoryState} {op : BinOp} {op1 : Operand} {cTy dstTy : MirTy} {cVal : BitVec 128}
    {v1 v2 resV : Val} {vtables : List VTableDesc}
    (hNe : op ≠ .offset)
    (h1 : evalPrimitiveOperandV2 bodyLocals locals m op1 = .ok (v1, l1, m))
    (h2 : evalPrimitiveOperandV2 bodyLocals l1 m (.constant ⟨cTy, .scalar cVal⟩) = .ok (v2, l1, m))
    (hBin : evalBinOp op v1 v2 = .ok resV) :
    evalRvalueV2 bodyLocals locals m dstTy (.binaryOp op op1 (.constant ⟨cTy, .scalar cVal⟩)) vtables =
      .ok (resV, l1, m) :=
  evalRvalueV2_binop_ok hNe h1 h2 hBin

theorem allocIds_trans {m0 m1 m2 : MemoryState}
    (h1 : ∀ a, a ∈ m1.allocations → a.allocId ∈ allocIdsOf m0.allocations)
    (h2 : ∀ a, a ∈ m2.allocations → a.allocId ∈ allocIdsOf m1.allocations) :
    ∀ a, a ∈ m2.allocations → a.allocId ∈ allocIdsOf m0.allocations := by
  intro a hMem
  have hIn1 := h2 a hMem
  have hSub : ∀ (xs : List Allocation), a.allocId ∈ allocIdsOf xs →
      (∀ y, y ∈ xs → y.allocId ∈ allocIdsOf m0.allocations) →
      a.allocId ∈ allocIdsOf m0.allocations := by
    intro xs hM hAll
    induction xs with
    | nil => cases hM
    | cons x rest ih =>
      change a.allocId ∈ x.allocId :: allocIdsOf rest at hM
      cases List.mem_cons.mp hM with
      | inl hEq => rw [hEq]; exact hAll x (.head _)
      | inr hT => exact ih hT (fun y hy => hAll y (.tail _ hy))
  exact hSub m1.allocations hIn1 h1

theorem inline_join_bb0 {entryId : DefId} {callers : List FrameState} {retDst? : Option Place} {retTarget? : Option BasicBlockId} {cm : CallerMemory} {m : MemoryState}
    {v : PtrVal} {stop wx wy : ScalarVal} {len limit : Nat} {aid : AllocId} {a : Allocation}
    (hVW : v.width = .isize)
    (hStopW : stop.width = .isize) (hStopS : stop.signed = false) (hStopWf : stop.wf = true)
    (hWxW : wx.width = .i32) (hWxS : wx.signed = false) (hWxWf : wx.wf = true)
    (hWyW : wy.width = .i32) (hWyS : wy.signed = false) (hWyWf : wy.wf = true)
    (hAid : v.allocId = some aid) (hFind : findAllocation aid m.allocations = some a)
    (hLive : a.live = true)
    (hLenGe : v.offsetBytes.toNat + len ≤ a.bytes.length)
    (hLim : limit ≤ Spec.flatSpace) (hLen : limit + 32 ≤ len)
    (hMx : wx.bits.toNat / Spec.flatSpace ≤ Spec.inlineLimit)
    (hMy : wy.bits.toNat / Spec.flatSpace ≤ Spec.inlineLimit)
    (hEndLe : stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace ≤ limit)
    (hPxLe : wx.bits.toNat % Spec.flatSpace ≤ limit)
    (hPyLe : wy.bits.toNat % Spec.flatSpace ≤ limit) :
    let mx : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace)⟩
    let my : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wy.bits.toNat / Spec.flatSpace)⟩
    let endSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128
      (stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace)⟩
    let px : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wx.bits.toNat % Spec.flatSpace)⟩
    let py : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wy.bits.toNat % Spec.flatSpace)⟩
    let vPx : PtrVal := { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + px.bits.toNat * 1) }
    SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 ({ frameV2 9 0 0 (initLocalsLoop Captured.body_9
        [.ptr v, .scalar stop, .scalar wx, .scalar wy] 0 Captured.body_9.locals) with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
      (stackStateV2 ({ frameV2 9 1 0
        [.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar stop)),
         .immediate (some (.scalar wx)), .immediate (some (.scalar wy)),
         .immediate (some (.scalar mx)), .dead, .dead,
         .immediate (some (.scalar my)), .dead, .dead,
         .immediate (some (.scalar stop)), .immediate (some (.scalar endSv)),
         .dead, .dead, .dead, .dead,
         .immediate (some (.scalar px)), .dead, .dead,
         .immediate (some (.scalar py)), .dead, .dead,
         .immediate none, .immediate none, .immediate none,
         .immediate (some (.ptr vPx)), .immediate none, .immediate none,
         .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
         .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
         .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead] with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m) := by
  have hPow64 : Nat.pow 2 64 = 18446744073709551616 := rfl
  have hPow32 : Nat.pow 2 32 = 4294967296 := rfl
  have hModIsize : intWidthModulus .isize = Nat.pow 2 64 := rfl
  have hModI32 : intWidthModulus .i32 = Nat.pow 2 32 := rfl
  have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
  cases wx with | mk wxW wxS wxB =>
  cases wy with | mk wyW wyS wyB =>
  cases stop with | mk stW stS stB =>
  dsimp only at hStopW hStopS hStopWf hWxW hWxS hWxWf hWyW hWyS hWyWf hMx hMy hEndLe hPxLe hPyLe ⊢
  subst hStopW; subst hStopS; subst hWxW; subst hWxS; subst hWyW; subst hWyS
  have hWxLt32 : wxB.toNat < Nat.pow 2 32 := scalar_u32_toNat_lt rfl hWxWf
  have hWyLt32 : wyB.toNat < Nat.pow 2 32 := scalar_u32_toNat_lt rfl hWyWf
  have hMxNat : (BitVec.ofNat 128 (wxB.toNat / Spec.flatSpace)).toNat = wxB.toNat / Spec.flatSpace :=
    toNat_bitvec128_of_lt64 (by unfold Spec.inlineLimit at *; rw [hPow64] at *; omega)
  have hMyNat : (BitVec.ofNat 128 (wyB.toNat / Spec.flatSpace)).toNat = wyB.toNat / Spec.flatSpace :=
    toNat_bitvec128_of_lt64 (by unfold Spec.inlineLimit at *; rw [hPow64] at *; omega)
  have hPxNat : (BitVec.ofNat 128 (wxB.toNat % Spec.flatSpace)).toNat = wxB.toNat % Spec.flatSpace :=
    toNat_bitvec128_of_lt64 (by unfold Spec.flatSpace at *; rw [hPow64] at *; omega)
  have hPyNat : (BitVec.ofNat 128 (wyB.toNat % Spec.flatSpace)).toNat = wyB.toNat % Spec.flatSpace :=
    toNat_bitvec128_of_lt64 (by unfold Spec.flatSpace at *; rw [hPow64] at *; omega)
  have hMx32Wf : ({ width := .i32, signed := false, bits := BitVec.ofNat 128 (wxB.toNat / Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .i32) (by unfold Spec.inlineLimit at *; rw [hModI32, hPow32] at *; omega)
  have hMy32Wf : ({ width := .i32, signed := false, bits := BitVec.ofNat 128 (wyB.toNat / Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .i32) (by unfold Spec.inlineLimit at *; rw [hModI32, hPow32] at *; omega)
  have hMxWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (wxB.toNat / Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .isize) (by unfold Spec.inlineLimit at *; rw [hModIsize, hPow64] at *; omega)
  have hMyWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (wyB.toNat / Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .isize) (by unfold Spec.inlineLimit at *; rw [hModIsize, hPow64] at *; omega)
  have hStMxLt64 : stB.toNat + wxB.toNat / Spec.flatSpace < Nat.pow 2 64 := by
    unfold Spec.flatSpace at *; rw [hPow64] at *; omega
  have hEndLt64 : stB.toNat + wxB.toNat / Spec.flatSpace + wyB.toNat / Spec.flatSpace < Nat.pow 2 64 := by
    unfold Spec.flatSpace at *; rw [hPow64] at *; omega
  have hStMxNat : (BitVec.ofNat 128 (stB.toNat + wxB.toNat / Spec.flatSpace)).toNat =
      stB.toNat + wxB.toNat / Spec.flatSpace := toNat_bitvec128_of_lt64 hStMxLt64
  have hStMxWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (stB.toNat + wxB.toNat / Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .isize) (by rw [hModIsize]; exact hStMxLt64)
  have hEndWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (stB.toNat + wxB.toNat / Spec.flatSpace + wyB.toNat / Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .isize) (by rw [hModIsize]; exact hEndLt64)
  have hPx32Wf : ({ width := .i32, signed := false, bits := BitVec.ofNat 128 (wxB.toNat % Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .i32) (by unfold Spec.flatSpace at *; rw [hModI32, hPow32] at *; omega)
  have hPy32Wf : ({ width := .i32, signed := false, bits := BitVec.ofNat 128 (wyB.toNat % Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .i32) (by unfold Spec.flatSpace at *; rw [hModI32, hPow32] at *; omega)
  have hPxWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (wxB.toNat % Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .isize) (by unfold Spec.flatSpace at *; rw [hModIsize, hPow64] at *; omega)
  have hPyWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (wyB.toNat % Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .isize) (by unfold Spec.flatSpace at *; rw [hModIsize, hPow64] at *; omega)
  have hShrX := evalBinOp_u32_shr19 hWxWf hWxLt32
  have hShrY := evalBinOp_u32_shr19 hWyWf hWyLt32
  have hCastMx := evalIntToIntCast_unsigned (w1 := .i32) (w2 := .isize) hMx32Wf
    (by unfold Spec.inlineLimit at *; rw [hModIsize, hPow64, hMxNat] at *; omega)
  have hCastMy := evalIntToIntCast_unsigned (w1 := .i32) (w2 := .isize) hMy32Wf
    (by unfold Spec.inlineLimit at *; rw [hModIsize, hPow64, hMyNat] at *; omega)
  have hAdd1 : evalBinOp .add (.scalar ⟨.isize, false, stB⟩)
      (.scalar ⟨.isize, false, BitVec.ofNat 128 (wxB.toNat / Spec.flatSpace)⟩) =
      .ok (.scalar ⟨.isize, false, BitVec.ofNat 128 (stB.toNat + wxB.toNat / Spec.flatSpace)⟩) := by
    have h := evalBinOp_usize_add hStopWf hMxWf (by rw [hMxNat]; exact hStMxLt64)
    rw [hMxNat] at h; exact h
  have hAdd2 : evalBinOp .add
      (.scalar ⟨.isize, false, BitVec.ofNat 128 (stB.toNat + wxB.toNat / Spec.flatSpace)⟩)
      (.scalar ⟨.isize, false, BitVec.ofNat 128 (wyB.toNat / Spec.flatSpace)⟩) =
      .ok (.scalar ⟨.isize, false, BitVec.ofNat 128 (stB.toNat + wxB.toNat / Spec.flatSpace + wyB.toNat / Spec.flatSpace)⟩) := by
    have h := evalBinOp_usize_add hStMxWf hMyWf (by rw [hStMxNat, hMyNat]; exact hEndLt64)
    rw [hStMxNat, hMyNat] at h; exact h
  have hAndX := evalBinOp_u32_and_flatMask hWxWf
  have hAndY := evalBinOp_u32_and_flatMask hWyWf
  have hCastPx := evalIntToIntCast_unsigned (w1 := .i32) (w2 := .isize) hPx32Wf
    (by unfold Spec.flatSpace at *; rw [hModIsize, hPow64, hPxNat] at *; omega)
  have hCastPy := evalIntToIntCast_unsigned (w1 := .i32) (w2 := .isize) hPy32Wf
    (by unfold Spec.flatSpace at *; rw [hModIsize, hPow64, hPyNat] at *; omega)
  have hChkV := checkValV2_ptr_mut_u8 hVW
  have hChkSt := checkValV2_scalar_ok (sv := ⟨.isize, false, stB⟩) rfl rfl hStopWf
  have hChkWx := checkValV2_scalar_ok (sv := ⟨.i32, false, wxB⟩) rfl rfl hWxWf
  have hChkWy := checkValV2_scalar_ok (sv := ⟨.i32, false, wyB⟩) rfl rfl hWyWf
  have hInitLoc : initLocalsLoop Captured.body_9
      [.ptr v, .scalar ⟨.isize, false, stB⟩, .scalar ⟨.i32, false, wxB⟩, .scalar ⟨.i32, false, wyB⟩]
      0 Captured.body_9.locals =
      [.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar ⟨.isize, false, stB⟩)),
       .immediate (some (.scalar ⟨.i32, false, wxB⟩)), .immediate (some (.scalar ⟨.i32, false, wyB⟩)),
       .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
       .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
       .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
       .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
       .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
       .dead, .dead, .dead, .dead, .dead] := rfl
  rw [hInitLoc]
  -- mx = (wx >> 19) as usize
  s_live; s_live; s_live; s_copy hChkWx
  apply step_assign; rfl; rfl; rfl; rfl
  · exact evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_19]; rfl) hShrX
  · exact checkValV2_scalar_ok rfl rfl hMx32Wf
  · rfl
  · rfl
  · rfl
  s_dead; s_cast hCastMx, (checkValV2_scalar_ok rfl rfl hMxWf); s_dead
  -- my = (wy >> 19) as usize
  s_live; s_live; s_live; s_copy hChkWy
  apply step_assign; rfl; rfl; rfl; rfl
  · exact evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_19]; rfl) hShrY
  · exact checkValV2_scalar_ok rfl rfl hMy32Wf
  · rfl
  · rfl
  · rfl
  s_dead; s_cast hCastMy, (checkValV2_scalar_ok rfl rfl hMyWf); s_dead
  -- p = stop; end = p + mx + my
  s_live; s_copy hChkSt
  s_live; s_live; s_live; s_copy hChkSt
  s_live; s_copy (checkValV2_scalar_ok rfl rfl hMxWf)
  s_binop hAdd1, (checkValV2_scalar_ok rfl rfl hStMxWf)
  s_dead; s_dead; s_live; s_copy (checkValV2_scalar_ok rfl rfl hMyWf)
  s_binop hAdd2, (checkValV2_scalar_ok rfl rfl hEndWf)
  s_dead; s_dead
  -- px = (wx & 524287) as usize
  s_live; s_live; s_live; s_copy hChkWx
  apply step_assign; rfl; rfl; rfl; rfl
  · exact evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_flatMask]; rfl) hAndX
  · exact checkValV2_scalar_ok rfl rfl hPx32Wf
  · rfl
  · rfl
  · rfl
  s_dead; s_cast hCastPx, (checkValV2_scalar_ok rfl rfl hPxWf); s_dead
  -- py = (wy & 524287) as usize
  s_live; s_live; s_live; s_copy hChkWy
  apply step_assign; rfl; rfl; rfl; rfl
  · exact evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_flatMask]; rfl) hAndY
  · exact checkValV2_scalar_ok rfl rfl hPy32Wf
  · rfl
  · rfl
  · rfl
  s_dead; s_cast hCastPy, (checkValV2_scalar_ok rfl rfl hPyWf); s_dead
  -- v.add(px)
  s_live; s_live; s_live; s_live; s_live; s_copy hChkV
  s_live; s_copy (checkValV2_scalar_ok rfl rfl hPxWf)
  s_core (execCoreCall_ptrAdd_ok (w := .i8) (lay := ⟨1, 0⟩) rfl hAid hFind hLive
      (by dsimp only; unfold Spec.flatSpace at *; rw [hPxNat, hIsizeMax] at *; omega)
      (by dsimp only; rw [hPxNat]; omega)), hChkV
  exact .refl _

theorem inline_join_bb1_bb7 {entryId : DefId} {callers : List FrameState} {retDst? : Option Place} {retTarget? : Option BasicBlockId} {cm : CallerMemory} {m : MemoryState}
    {v : PtrVal} {stop wx wy : ScalarVal} {len limit : Nat}
    (hVW : v.width = .isize)
    (hStopW : stop.width = .isize) (hStopS : stop.signed = false) (hStopWf : stop.wf = true)
    (hBound64 : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hInv : Spec.TapeInv ⟨m.allocations⟩ v len limit stop.bits.toNat)
    (hMx : wx.bits.toNat / Spec.flatSpace ≤ Spec.inlineLimit)
    (hMy : wy.bits.toNat / Spec.flatSpace ≤ Spec.inlineLimit)
    (hEndLe : stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace ≤ limit)
    (hPxLe : wx.bits.toNat % Spec.flatSpace ≤ limit)
    (hPyLe : wy.bits.toNat % Spec.flatSpace ≤ limit) :
    let mx : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace)⟩
    let my : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wy.bits.toNat / Spec.flatSpace)⟩
    let endSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128
      (stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace)⟩
    let px : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wx.bits.toNat % Spec.flatSpace)⟩
    let py : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wy.bits.toNat % Spec.flatSpace)⟩
    let vPx : PtrVal := { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + px.bits.toNat * 1) }
    ∃ (m2 : MemoryState) (arrX arrY : Val) (vStopMx : PtrVal),
      (∀ alloc, alloc ∈ m2.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Spec.TapeInv ⟨m2.allocations⟩ v len limit
        (stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace) ∧
      Spec.TapeOnlyAfterStop m.allocations m2.allocations v stop.bits.toNat ∧
      Spec.readTapeSlice m2.allocations v stop.bits.toNat
          (wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace) =
        Spec.readTapeSlice m.allocations v (wx.bits.toNat % Spec.flatSpace) (wx.bits.toNat / Spec.flatSpace) ++
        Spec.readTapeSlice m.allocations v (wy.bits.toNat % Spec.flatSpace) (wy.bits.toNat / Spec.flatSpace) ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 9 1 0
          [.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar stop)),
           .immediate (some (.scalar wx)), .immediate (some (.scalar wy)),
           .immediate (some (.scalar mx)), .dead, .dead,
           .immediate (some (.scalar my)), .dead, .dead,
           .immediate (some (.scalar stop)), .immediate (some (.scalar endSv)),
           .dead, .dead, .dead, .dead,
           .immediate (some (.scalar px)), .dead, .dead,
           .immediate (some (.scalar py)), .dead, .dead,
           .immediate none, .immediate none, .immediate none,
           .immediate (some (.ptr vPx)), .immediate none, .immediate none,
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead] with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2 ({ frameV2 9 8 0
          [.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar stop)),
           .immediate (some (.scalar wx)), .immediate (some (.scalar wy)),
           .immediate (some (.scalar mx)), .dead, .dead,
           .immediate (some (.scalar my)), .dead, .dead,
           .immediate (some (.scalar stop)), .immediate (some (.scalar endSv)),
           .dead, .dead, .dead, .dead,
           .immediate (some (.scalar px)), .dead, .dead,
           .immediate (some (.scalar py)), .dead, .dead,
           .immediate (some arrX), .dead, .dead, .dead, .dead, .dead,
           .immediate (some arrY), .dead, .dead, .dead, .dead, .dead, .dead,
           .dead, .dead, .dead, .dead, .dead, .dead,
           .immediate (some .unit), .immediate none, .immediate (some (.ptr vStopMx)),
           .dead, .dead, .dead, .dead, .dead, .immediate none,
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead] with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m2) := by
  have hPow64 : Nat.pow 2 64 = 18446744073709551616 := rfl
  have hModIsize : intWidthModulus .isize = Nat.pow 2 64 := rfl
  have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
  have hInvCopy := hInv
  rcases hInv with ⟨hLim, hStopLe, hLen, hRest⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, _, hBnd, _, _⟩
    have hLenGe : v.offsetBytes.toNat + len ≤ a.bytes.length := Nat.le_of_ble_eq_true hBnd
    have hMxNat : (BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace)).toNat = wx.bits.toNat / Spec.flatSpace :=
      toNat_bitvec128_of_lt64 (by unfold Spec.inlineLimit at *; rw [hPow64] at *; omega)
    have hPxNat : (BitVec.ofNat 128 (wx.bits.toNat % Spec.flatSpace)).toNat = wx.bits.toNat % Spec.flatSpace :=
      toNat_bitvec128_of_lt64 (by unfold Spec.flatSpace at *; rw [hPow64] at *; omega)
    have hPyNat : (BitVec.ofNat 128 (wy.bits.toNat % Spec.flatSpace)).toNat = wy.bits.toNat % Spec.flatSpace :=
      toNat_bitvec128_of_lt64 (by unfold Spec.flatSpace at *; rw [hPow64] at *; omega)
    have hStMxLt64 : stop.bits.toNat + wx.bits.toNat / Spec.flatSpace < Nat.pow 2 64 := by
      unfold Spec.flatSpace at *; rw [hPow64] at *; omega
    have hStMxNat : (BitVec.ofNat 128 (stop.bits.toNat + wx.bits.toNat / Spec.flatSpace)).toNat =
        stop.bits.toNat + wx.bits.toNat / Spec.flatSpace := toNat_bitvec128_of_lt64 hStMxLt64
    have hMxWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace) } : ScalarVal).wf = true :=
      scalar_wf_ofNat_lt (w := .isize) (by unfold Spec.inlineLimit at *; rw [hModIsize, hPow64] at *; omega)
    have hPyWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (wy.bits.toNat % Spec.flatSpace) } : ScalarVal).wf = true :=
      scalar_wf_ofNat_lt (w := .isize) (by unfold Spec.flatSpace at *; rw [hModIsize, hPow64] at *; omega)
    have hStMxWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (stop.bits.toNat + wx.bits.toNat / Spec.flatSpace) } : ScalarVal).wf = true :=
      scalar_wf_ofNat_lt (w := .isize) (by rw [hModIsize]; exact hStMxLt64)
    have hAddStMx : evalBinOp .add (.scalar stop)
        (.scalar ⟨.isize, false, BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace)⟩) =
        .ok (.scalar ⟨.isize, false, BitVec.ofNat 128 (stop.bits.toNat + wx.bits.toNat / Spec.flatSpace)⟩) := by
      cases stop with | mk sw ss sb =>
      dsimp only at hStopW hStopS hStopWf hStMxLt64; subst hStopW; subst hStopS
      have h := evalBinOp_usize_add hStopWf hMxWf (by rw [hMxNat]; exact hStMxLt64)
      rw [hMxNat] at h; exact h
    rcases tape_read16_ok hVW hBound64 hInvCopy (by omega : wx.bits.toNat % Spec.flatSpace + 16 ≤ len) with
      ⟨_, arrX, encX, _, hChkArrX, hEncXLen, hEncXInit, hEncXNoP, hExtX, hEncX, hReadX⟩
    rcases tape_read16_ok hVW hBound64 hInvCopy (by omega : wy.bits.toNat % Spec.flatSpace + 16 ≤ len) with
      ⟨_, arrY, encY, _, hChkArrY, hEncYLen, hEncYInit, hEncYNoP, hExtY, hEncY, hReadY⟩
    rcases tape_write16_preserves hVW hBound64 hInvCopy hStopLe
        (by omega : stop.bits.toNat + 16 ≤ len) hChkArrX hEncXLen hEncXInit hEncXNoP hEncX with
      ⟨_, m1, _, hWriteX, hIds1, hInv1, hFr1, hWrX⟩
    have hInv1Copy := hInv1
    rcases hInv1 with ⟨_, _, _, hRest1⟩
    rw [hAid] at hRest1
    rcases hRest1 with ⟨a1, hFind1, hLive1, _, hBnd1, _, _⟩
    have hLenGe1 : v.offsetBytes.toNat + len ≤ a1.bytes.length := Nat.le_of_ble_eq_true hBnd1
    have hStMx16 : stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + 16 ≤ len :=
      Nat.le_trans (Nat.add_le_add_right (Nat.le_trans (Nat.le_add_right _ _) hEndLe) 16) (by omega)
    rcases tape_write16_preserves hVW hBound64 hInv1Copy hEndLe hStMx16
        hChkArrY hEncYLen hEncYInit hEncYNoP hEncY with
      ⟨_, m2, _, hWriteY, hIds2, hInv2, hFr2, hWrY⟩
    have hIds12 := allocIds_trans hIds1 hIds2
    let stMx : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (stop.bits.toNat + wx.bits.toNat / Spec.flatSpace)⟩
    let vStopMx : PtrVal := { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + stMx.bits.toNat * 1) }
    have hChkV := checkValV2_ptr_mut_u8 hVW
    have hChkSt := checkValV2_scalar_ok hStopW hStopS hStopWf
    have hFr12 : Spec.TapeOnlyAfterStop m.allocations m2.allocations v stop.bits.toNat :=
      tapeOnlyAfterStop_trans hInv1Copy (Nat.le_refl _) hFr1 (tapeOnlyAfterStop_mono (Nat.le_add_right _ _) hFr2)
    have hConcat : Spec.readTapeSlice m2.allocations v stop.bits.toNat
          (wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace) =
        Spec.readTapeSlice m.allocations v (wx.bits.toNat % Spec.flatSpace) (wx.bits.toNat / Spec.flatSpace) ++
        Spec.readTapeSlice m.allocations v (wy.bits.toNat % Spec.flatSpace) (wy.bits.toNat / Spec.flatSpace) := by
      have hMx16 : wx.bits.toNat / Spec.flatSpace ≤ 16 := hMx
      have hMy16 : wy.bits.toNat / Spec.flatSpace ≤ 16 := hMy
      have hInv1StMx : Spec.TapeInv ⟨m1.allocations⟩ v len limit (stop.bits.toNat + wx.bits.toNat / Spec.flatSpace) := by
        rcases hInv1Copy with ⟨hA, _, hC, hD⟩
        exact ⟨hA, Nat.le_trans (Nat.le_add_right _ _) hEndLe, hC, hD⟩
      rw [readTapeSlice_add]
      have hPart1 : Spec.readTapeSlice m2.allocations v stop.bits.toNat (wx.bits.toNat / Spec.flatSpace) =
          Spec.readTapeSlice m.allocations v (wx.bits.toNat % Spec.flatSpace) (wx.bits.toNat / Spec.flatSpace) := by
        rw [tapeOnlyAfterStop_preserves_readTapeSlice hInv1StMx hInv2 hFr2 (Nat.le_refl _)]
        rw [← readTapeSlice_take m1.allocations v stop.bits.toNat _ 16 hMx16, hWrX, hExtX,
            readTapeSlice_take m.allocations v _ _ 16 hMx16]
      have hPart2 : Spec.readTapeSlice m2.allocations v (stop.bits.toNat + wx.bits.toNat / Spec.flatSpace)
          (wy.bits.toNat / Spec.flatSpace) =
          Spec.readTapeSlice m.allocations v (wy.bits.toNat % Spec.flatSpace) (wy.bits.toNat / Spec.flatSpace) := by
        rw [← readTapeSlice_take m2.allocations v _ _ 16 hMy16, hWrY, hExtY,
            readTapeSlice_take m.allocations v _ _ 16 hMy16]
      rw [hPart1, hPart2]
    refine ⟨m2, arrX, arrY, vStopMx, hIds12, hInv2, hFr12, hConcat, ?_⟩
    -- bb1: ptrReadUnaligned arrX
    s_dead; s_dead
    s_copy (checkValV2_ptr_shared_arr16 hVW)
    s_copy (checkValV2_ptr_shared_arr16 hVW)
    s_dead
    s_core (by
      have h := execCoreCall_ptrReadUnaligned16_ok hReadX
      have hEq : (BitVec.ofNat 128 (wx.bits.toNat % Spec.flatSpace)).toNat * 1 = wx.bits.toNat % Spec.flatSpace := by
        rw [hPxNat]; omega
      rw [hAid] at h; rw [hEq]; exact h), hChkArrX
    -- bb2: v.add(py)
    s_dead; s_dead
    s_live; s_live; s_live; s_live; s_live; s_copy hChkV
    s_live; s_copy (checkValV2_scalar_ok rfl rfl hPyWf)
    s_core (execCoreCall_ptrAdd_ok (w := .i8) (lay := ⟨1, 0⟩) rfl hAid hFind hLive
        (by dsimp only; unfold Spec.flatSpace at *; rw [hPyNat, hIsizeMax] at *; omega)
        (by dsimp only; rw [hPyNat]; omega)), hChkV
    -- bb3: ptrReadUnaligned arrY
    s_dead; s_dead
    s_copy (checkValV2_ptr_shared_arr16 hVW)
    s_copy (checkValV2_ptr_shared_arr16 hVW)
    s_dead
    s_core (by
      have h := execCoreCall_ptrReadUnaligned16_ok hReadY
      have hEq : (BitVec.ofNat 128 (wy.bits.toNat % Spec.flatSpace)).toNat * 1 = wy.bits.toNat % Spec.flatSpace := by
        rw [hPyNat]; omega
      rw [hEq]; exact h), hChkArrY
    -- bb4: v.add(p)
    s_dead; s_dead
    s_live; s_live; s_live; s_live; s_live; s_copy hChkV
    s_live; s_copy hChkSt
    s_core (execCoreCall_ptrAdd_ok (w := .i8) (lay := ⟨1, 0⟩) rfl hAid hFind hLive
        (by dsimp only; unfold Spec.flatSpace at *; rw [hIsizeMax] at *; omega)
        (by dsimp only; omega)), hChkV
    -- bb5: ptrWriteUnaligned arrX at v.add(p)
    s_dead; s_dead
    s_copy (checkValV2_ptr_mut_arr16 hVW)
    s_copy (checkValV2_ptr_mut_arr16 hVW)
    s_dead; s_live; s_copy hChkArrX
    s_core (by
      have h := execCoreCall_ptrWriteUnaligned16_ok hWriteX
      have hEq : stop.bits.toNat * 1 = stop.bits.toNat := by omega
      rw [hEq]; exact h), rfl
    -- bb6: v.add(p + mx)
    s_dead; s_dead; s_dead; s_dead
    s_live; s_live; s_live; s_live; s_live; s_copy hChkV
    s_live; s_live; s_copy hChkSt
    s_live; s_copy (checkValV2_scalar_ok rfl rfl hMxWf)
    s_binop hAddStMx, (checkValV2_scalar_ok rfl rfl hStMxWf)
    s_dead; s_dead
    s_core (execCoreCall_ptrAdd_ok (w := .i8) (lay := ⟨1, 0⟩) rfl hAid hFind1 hLive1
        (by dsimp only; unfold Spec.flatSpace at *; rw [hStMxNat, hIsizeMax] at *; omega)
        (by dsimp only; rw [hStMxNat]; omega)), hChkV
    -- bb7: ptrWriteUnaligned arrY at v.add(p + mx)
    s_dead; s_dead
    s_copy (checkValV2_ptr_mut_arr16 hVW)
    s_copy (checkValV2_ptr_mut_arr16 hVW)
    s_dead; s_live; s_copy hChkArrY
    s_core (by
      have h := execCoreCall_ptrWriteUnaligned16_ok hWriteY
      have hEq : stMx.bits.toNat * 1 = stop.bits.toNat + wx.bits.toNat / Spec.flatSpace := by
        dsimp only [stMx]; rw [hStMxNat]; omega
      rw [hEq]; exact h), rfl
    exact .refl _

theorem inline_join_bb8 {entryId : DefId} {callers : List FrameState} {retDst? : Option Place} {retTarget? : Option BasicBlockId} {cm : CallerMemory} {m2 : MemoryState}
    {v : PtrVal} {stop wx wy : ScalarVal} {arrX arrY : Val} {vStopMx : PtrVal} {limit : Nat}
    (hStopW : stop.width = .isize) (hStopS : stop.signed = false) (hStopWf : stop.wf = true)
    (hLim : limit ≤ Spec.flatSpace) (hStopLe : stop.bits.toNat ≤ limit)
    (hMx : wx.bits.toNat / Spec.flatSpace ≤ Spec.inlineLimit)
    (hMy : wy.bits.toNat / Spec.flatSpace ≤ Spec.inlineLimit)
    (hEndLe : stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace ≤ limit) :
    let mx : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace)⟩
    let my : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wy.bits.toNat / Spec.flatSpace)⟩
    let endSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128
      (stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace)⟩
    let px : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wx.bits.toNat % Spec.flatSpace)⟩
    let py : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (wy.bits.toNat % Spec.flatSpace)⟩
    let wordSv : ScalarVal := ⟨.i32, false, BitVec.ofNat 128
      (((wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace) * Spec.flatSpace) |||
        stop.bits.toNat)⟩
    Nat.mod wordSv.bits.toNat Spec.flatSpace ≤ limit ∧
    (stop.bits.toNat < Spec.flatSpace → Nat.mod wordSv.bits.toNat Spec.flatSpace = stop.bits.toNat) ∧
    SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 ({ frameV2 9 8 0
        [.immediate none, .immediate (some (.ptr v)), .immediate (some (.scalar stop)),
         .immediate (some (.scalar wx)), .immediate (some (.scalar wy)),
         .immediate (some (.scalar mx)), .dead, .dead,
         .immediate (some (.scalar my)), .dead, .dead,
         .immediate (some (.scalar stop)), .immediate (some (.scalar endSv)),
         .dead, .dead, .dead, .dead,
         .immediate (some (.scalar px)), .dead, .dead,
         .immediate (some (.scalar py)), .dead, .dead,
         .immediate (some arrX), .dead, .dead, .dead, .dead, .dead,
         .immediate (some arrY), .dead, .dead, .dead, .dead, .dead, .dead,
         .dead, .dead, .dead, .dead, .dead, .dead,
         .immediate (some .unit), .immediate none, .immediate (some (.ptr vStopMx)),
         .dead, .dead, .dead, .dead, .dead, .immediate none,
         .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead] with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m2)
      (stackStateV2 ({ frameV2 9 8 40
        [.immediate (some (.tuple [.scalar wordSv, .scalar endSv])),
         .immediate (some (.ptr v)), .immediate (some (.scalar stop)),
         .immediate (some (.scalar wx)), .immediate (some (.scalar wy)),
         .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
         .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
         .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
         .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
         .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
         .dead, .dead, .dead, .dead, .dead] with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m2) := by
  have hPow64 : Nat.pow 2 64 = 18446744073709551616 := rfl
  have hPow32 : Nat.pow 2 32 = 4294967296 := rfl
  have hModIsize : intWidthModulus .isize = Nat.pow 2 64 := rfl
  have hModI32 : intWidthModulus .i32 = Nat.pow 2 32 := rfl
  cases stop with | mk stW stS stB =>
  dsimp only at hStopW hStopS hStopWf hStopLe hEndLe ⊢
  subst hStopW; subst hStopS
  let mn := wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace
  have hMnLe : mn ≤ 32 := by dsimp only [mn]; unfold Spec.inlineLimit at *; omega
  have hMxNat : (BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace)).toNat = wx.bits.toNat / Spec.flatSpace :=
    toNat_bitvec128_of_lt64 (by unfold Spec.inlineLimit at *; rw [hPow64] at *; omega)
  have hMyNat : (BitVec.ofNat 128 (wy.bits.toNat / Spec.flatSpace)).toNat = wy.bits.toNat / Spec.flatSpace :=
    toNat_bitvec128_of_lt64 (by unfold Spec.inlineLimit at *; rw [hPow64] at *; omega)
  have hMnNat : (BitVec.ofNat 128 mn).toNat = mn :=
    toNat_bitvec128_of_lt64 (by rw [hPow64]; omega)
  have hShlLt32 : mn * Spec.flatSpace < Nat.pow 2 32 := by unfold Spec.flatSpace at *; rw [hPow32]; omega
  have hStLt32 : stB.toNat < Nat.pow 2 32 := by unfold Spec.flatSpace at *; rw [hPow32] at *; omega
  have hOrLt32 : (mn * Spec.flatSpace ||| stB.toNat) < Nat.pow 2 32 := Nat.or_lt_two_pow hShlLt32 hStLt32
  have hShlNat : (BitVec.ofNat 128 (mn * Spec.flatSpace)).toNat = mn * Spec.flatSpace :=
    toNat_bitvec128_of_lt64 (by rw [hPow64, hPow32] at *; omega)
  have hWordNat : (BitVec.ofNat 128 (mn * Spec.flatSpace ||| stB.toNat)).toNat =
      (mn * Spec.flatSpace ||| stB.toNat) :=
    toNat_bitvec128_of_lt64 (by rw [hPow64, hPow32] at *; omega)
  have hMxWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .isize) (by unfold Spec.inlineLimit at *; rw [hModIsize, hPow64] at *; omega)
  have hMyWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (wy.bits.toNat / Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .isize) (by unfold Spec.inlineLimit at *; rw [hModIsize, hPow64] at *; omega)
  have hMnWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 mn } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .isize) (by rw [hModIsize, hPow64]; omega)
  have hMn32Wf : ({ width := .i32, signed := false, bits := BitVec.ofNat 128 mn } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .i32) (by rw [hModI32, hPow32]; omega)
  have hShlWf : ({ width := .i32, signed := false, bits := BitVec.ofNat 128 (mn * Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .i32) (by rw [hModI32]; exact hShlLt32)
  have hSt32Wf : ({ width := .i32, signed := false, bits := stB } : ScalarVal).wf = true := by
    rw [← bv128_ofNat_toNat stB]
    exact scalar_wf_ofNat_lt (w := .i32) (by rw [hModI32]; exact hStLt32)
  have hWordWf : ({ width := .i32, signed := false, bits := BitVec.ofNat 128 (mn * Spec.flatSpace ||| stB.toNat) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .i32) (by rw [hModI32]; exact hOrLt32)
  have hEndWf : ({ width := .isize, signed := false, bits := BitVec.ofNat 128 (stB.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace) } : ScalarVal).wf = true :=
    scalar_wf_ofNat_lt (w := .isize) (by unfold Spec.flatSpace at *; rw [hModIsize, hPow64] at *; omega)
  have hAddMn : evalBinOp .add
      (.scalar ⟨.isize, false, BitVec.ofNat 128 (wx.bits.toNat / Spec.flatSpace)⟩)
      (.scalar ⟨.isize, false, BitVec.ofNat 128 (wy.bits.toNat / Spec.flatSpace)⟩) =
      .ok (.scalar ⟨.isize, false, BitVec.ofNat 128 mn⟩) := by
    have h := evalBinOp_usize_add hMxWf hMyWf (by rw [hMxNat, hMyNat, hPow64]; omega)
    rw [hMxNat, hMyNat] at h; exact h
  have hCastMn := evalIntToIntCast_unsigned (w1 := .isize) (w2 := .i32) hMnWf
    (by rw [hModI32, hPow32, hMnNat]; omega)
  have hShlMn : evalBinOp .shl (.scalar ⟨.i32, false, BitVec.ofNat 128 mn⟩)
      (.scalar ⟨.i32, true, BitVec.ofNat 128 19⟩) =
      .ok (.scalar ⟨.i32, false, BitVec.ofNat 128 (mn * Spec.flatSpace)⟩) := by
    have h := evalBinOp_u32_shl19 hMn32Wf (by rw [hMnNat]; exact hShlLt32)
    rw [hMnNat] at h; exact h
  have hCastSt := evalIntToIntCast_unsigned (w1 := .isize) (w2 := .i32) hStopWf
    (by rw [hModI32]; exact hStLt32)
  have hOrWord : evalBinOp .bitOr (.scalar ⟨.i32, false, BitVec.ofNat 128 (mn * Spec.flatSpace)⟩)
      (.scalar ⟨.i32, false, stB⟩) =
      .ok (.scalar ⟨.i32, false, BitVec.ofNat 128 (mn * Spec.flatSpace ||| stB.toNat)⟩) := by
    have h := evalBinOp_u32_or hShlWf hSt32Wf (by rw [hShlNat]; exact hShlLt32) hStLt32
    rw [hShlNat] at h; exact h
  have hPack := bitvec_pack_mod_flatSpace (mn := mn) (p := stB.toNat) hMnLe (by omega)
  have hHiMod : (mn * Spec.flatSpace) % Nat.pow 2 32 = mn * Spec.flatSpace := Nat.mod_eq_of_lt hShlLt32
  have hLoMod : stB.toNat % Nat.pow 2 32 = stB.toNat := Nat.mod_eq_of_lt hStLt32
  dsimp only at hPack
  rw [hHiMod, hLoMod] at hPack
  have hChkWord := checkValV2_scalar_ok (sv := ⟨.i32, false, BitVec.ofNat 128 (mn * Spec.flatSpace ||| stB.toNat)⟩) rfl rfl hWordWf
  have hChkEnd := checkValV2_scalar_ok (sv := ⟨.isize, false, BitVec.ofNat 128 (stB.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace)⟩) rfl rfl hEndWf
  refine ⟨by rw [hWordNat]; exact Nat.le_trans hPack.1 hStopLe,
    fun hLt => by rw [hWordNat]; exact hPack.2 hLt, ?_⟩
  s_dead; s_dead; s_dead; s_dead
  s_live; s_live; s_live; s_live; s_live
  s_copy (checkValV2_scalar_ok rfl rfl hMxWf)
  s_live; s_copy (checkValV2_scalar_ok rfl rfl hMyWf)
  s_binop hAddMn, (checkValV2_scalar_ok rfl rfl hMnWf)
  s_dead; s_dead
  s_cast hCastMn, (checkValV2_scalar_ok rfl rfl hMn32Wf)
  s_dead
  apply step_assign; rfl; rfl; rfl; rfl
  · exact evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_i32_19]; rfl) hShlMn
  · exact checkValV2_scalar_ok rfl rfl hShlWf
  · rfl
  · rfl
  · rfl
  s_dead
  s_live; s_live
  s_copy (checkValV2_scalar_ok rfl rfl hStopWf)
  s_cast hCastSt, (checkValV2_scalar_ok rfl rfl hSt32Wf)
  s_dead
  s_binop hOrWord, hChkWord
  s_dead; s_dead
  s_live; s_copy hChkEnd
  apply step_assign; rfl; rfl; rfl; rfl
  · exact evalRvalueV2_agg_struct2 rfl hChkWord hChkEnd
  · exact checkValV2_ty1 hChkWord hChkEnd
  · rfl
  · rfl
  · rfl
  s_dead; s_dead
  s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead
  exact .refl _

theorem body9_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_9 q)
    (hSafe : Spec.inlineJoinSafety q) :
    match q.args with
    | [.ptr v, .scalar stop, .scalar wx, .scalar wy] =>
      WellFormedV2 (prog 9) q ∧
      CallSiteSafetyV2 (prog 9) Spec.safetyPre q ∧
      ∀ len limit,
        Spec.TapeInv q.callerMem v len limit stop.bits.toNat →
        Nat.div wx.bits.toNat Spec.flatSpace ≤ Spec.inlineLimit →
        Nat.div wy.bits.toNat Spec.flatSpace ≤ Spec.inlineLimit →
        stop.bits.toNat + Nat.div wx.bits.toNat Spec.flatSpace +
          Nat.div wy.bits.toNat Spec.flatSpace ≤ limit →
        Nat.mod wx.bits.toNat Spec.flatSpace ≤ limit →
        Nat.mod wy.bits.toNat Spec.flatSpace ≤ limit →
        ∃ (wordSv endSv : ScalarVal) (cm' : CallerMemory),
          endSv.bits.toNat =
            stop.bits.toNat + Nat.div wx.bits.toNat Spec.flatSpace +
              Nat.div wy.bits.toNat Spec.flatSpace ∧
          Nat.mod wordSv.bits.toNat Spec.flatSpace ≤ limit ∧
          (stop.bits.toNat < Spec.flatSpace →
            Nat.mod wordSv.bits.toNat Spec.flatSpace = stop.bits.toNat) ∧
          Spec.TapeInv cm' v len limit endSv.bits.toNat ∧
          BehaviorV2 (prog 9) q (.returned ⟨.tuple [.scalar wordSv, .scalar endSv], cm'⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.inlineJoinSafety at hSafe
  dsimp only at hSafe ⊢
  match args, hSafe with
  | [.ptr v, .scalar stop, .scalar wx, .scalar wy], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1
    unfold checkArgsMatchV2 at hChk
    have hA := Bool.and_eq_true_iff.mp hChk
    have hB := Bool.and_eq_true_iff.mp hA.2
    have hC := Bool.and_eq_true_iff.mp hB.2
    have hD := Bool.and_eq_true_iff.mp hC.2
    have hVW := ptr_width_of_check_u8 hA.1
    rcases scalar_fields_of_check hB.1 with ⟨hStopW, hStopS, hStopWf⟩
    rcases scalar_fields_of_check hC.1 with ⟨hWxW, hWxS, hWxWf⟩
    rcases scalar_fields_of_check hD.1 with ⟨hWyW, hWyS, hWyWf⟩
    have hRun : ∀ len limit,
        Spec.TapeInv cm v len limit stop.bits.toNat →
        wx.bits.toNat / Spec.flatSpace ≤ Spec.inlineLimit →
        wy.bits.toNat / Spec.flatSpace ≤ Spec.inlineLimit →
        stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace ≤ limit →
        wx.bits.toNat % Spec.flatSpace ≤ limit →
        wy.bits.toNat % Spec.flatSpace ≤ limit →
        ∃ (wordSv endSv : ScalarVal) (cm' : CallerMemory),
          endSv.bits.toNat =
            stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace ∧
          Nat.mod wordSv.bits.toNat Spec.flatSpace ≤ limit ∧
          (stop.bits.toNat < Spec.flatSpace →
            Nat.mod wordSv.bits.toNat Spec.flatSpace = stop.bits.toNat) ∧
          Spec.TapeInv cm' v len limit endSv.bits.toNat ∧
          WellFormedV2 (prog 9) ⟨[.ptr v, .scalar stop, .scalar wx, .scalar wy], cm⟩ ∧
          BehaviorV2 (prog 9) ⟨[.ptr v, .scalar stop, .scalar wx, .scalar wy], cm⟩
            (.returned ⟨.tuple [.scalar wordSv, .scalar endSv], cm'⟩) ∧
          CallSiteSafetyV2 (prog 9) Spec.safetyPre
            ⟨[.ptr v, .scalar stop, .scalar wx, .scalar wy], cm⟩ := by
      intro len limit hInv hMx hMy hEndLe hPxLe hPyLe
      have hBound64 := tape_offset_bound64 hCM hInv
      have hInvOrig := hInv
      rcases hInv with ⟨hLim, hStopLe, hLen, hRest⟩
      cases hAid : v.allocId with
      | none => rw [hAid] at hRest; exact False.elim hRest
      | some aid =>
        rw [hAid] at hRest
        rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, hInitB, hNoP⟩
        have hLenGe : v.offsetBytes.toNat + len ≤ a.bytes.length := Nat.le_of_ble_eq_true hBnd
        have hInvM : Spec.TapeInv ⟨(entryMemoryWithCaller cm).allocations⟩ v len limit stop.bits.toNat := by
          refine ⟨hLim, hStopLe, hLen, ?_⟩
          rw [hAid]; exact ⟨a, hFind, hLive, hMut, hBnd, hInitB, hNoP⟩
        have hEntryMem : entryMemoryForArgsV2 cm
            ((Captured.body_9.locals.drop 1).take Captured.body_9.argumentCount)
            [.ptr v, .scalar stop, .scalar wx, .scalar wy] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_tape_find (rest := [stop, wx, wy]) hAid hFind
        have hInit : initStateV2 (prog 9) ⟨[.ptr v, .scalar stop, .scalar wx, .scalar wy], cm⟩ =
            .ok (stateV2 (frameV2 9 0 0 (initLocalsLoop Captured.body_9
              [.ptr v, .scalar stop, .scalar wx, .scalar wy] 0 Captured.body_9.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 9, Captured.body_9⟩ rfl body_adm_9 hValid
          rw [hEntryMem] at h; exact h
        have hT0 := inline_join_bb0 (entryId := 9) (callers := []) (retDst? := none) (retTarget? := none) (cm := cm) (m := entryMemoryWithCaller cm)
          hVW hStopW hStopS hStopWf hWxW hWxS hWxWf hWyW hWyS hWyWf
          hAid hFind hLive hLenGe hLim hLen hMx hMy hEndLe hPxLe hPyLe
        rcases inline_join_bb1_bb7 (entryId := 9) (callers := []) (retDst? := none) (retTarget? := none) (cm := cm) (m := entryMemoryWithCaller cm)
          hVW hStopW hStopS hStopWf hBound64 hInvM hMx hMy hEndLe hPxLe hPyLe with
          ⟨m2, arrX, arrY, vStopMx, hIds2, hInv2, _, _, hT17⟩
        rcases inline_join_bb8 (entryId := 9) (callers := []) (retDst? := none) (retTarget? := none) (cm := cm) (m2 := m2) (v := v) (arrX := arrX) (arrY := arrY)
          (vStopMx := vStopMx) hStopW hStopS hStopWf hLim hStopLe hMx hMy hEndLe with
          ⟨hWordLe, hWordEq, hT8⟩
        let endSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128
          (stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace)⟩
        let wordSv : ScalarVal := ⟨.i32, false, BitVec.ofNat 128
          (((wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace) * Spec.flatSpace) |||
            stop.bits.toNat)⟩
        have hEndEq : endSv.bits.toNat =
            stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace := by
          dsimp only [endSv]
          have hPow64 : Nat.pow 2 64 = 18446744073709551616 := rfl
          exact toNat_bitvec128_of_lt64 (by unfold Spec.flatSpace at *; rw [hPow64] at *; omega)
        have hDone : evalStepV2 (prog 9)
            (stateV2 (frameV2 9 8 40
              [.immediate (some (.tuple [.scalar wordSv, .scalar endSv])),
               .immediate (some (.ptr v)), .immediate (some (.scalar stop)),
               .immediate (some (.scalar wx)), .immediate (some (.scalar wy)),
               .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
               .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
               .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
               .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
               .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
               .dead, .dead, .dead, .dead, .dead]) cm m2) =
            .done (.returned ⟨.tuple [.scalar wordSv, .scalar endSv], extractCallerMemory cm m2⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl hIds2 rfl
        have hTrace := ((hT0.trans hT17).trans hT8).to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)
        rcases hTrace.to_summary hInit with ⟨hWF, hBeh, hCS⟩
        have hTapeOut : Spec.TapeInv (extractCallerMemory cm m2) v len limit endSv.bits.toNat := by
          rw [hEndEq]; exact tapeInv_extractCaller hInvOrig hInv2
        exact ⟨wordSv, endSv, extractCallerMemory cm m2, hEndEq, hWordLe, hWordEq, hTapeOut, hWF, hBeh, hCS⟩
    rcases hSafe with ⟨len0, limit0, hInv0, hMx0, hMy0, hEnd0, hPx0, hPy0⟩
    rcases hRun len0 limit0 hInv0 hMx0 hMy0 hEnd0 hPx0 hPy0 with ⟨_, _, _, _, _, _, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun len limit hInv hMx hMy hEnd hPx hPy =>
      let ⟨wSv, eSv, cm', hE, hWL, hWE, hT, _, hB, _⟩ := hRun len limit hInv hMx hMy hEnd hPx hPy
      ⟨wSv, eSv, cm', hE, hWL, hWE, hT, hB⟩⟩

/-! ## Body 10: `flush_exit` -/

theorem flush_exit_after_bb6 {entryId : DefId} {callers : List FrameState}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    {cm : CallerMemory} {m : MemoryState}
    {ptr : PtrVal} {x y wx wy : ScalarVal} {nodes limit : Nat}
    (hPtrW : ptr.width = .isize)
    (hYW : y.width = .i32) (hYS : y.signed = false) (hYWf : y.wf = true)
    (hWyW : wy.width = .i32) (hWyS : wy.signed = false) (hWyWf : wy.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hYLt : y.bits.toNat < nodes) :
    ∃ m' : MemoryState,
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Spec.NarrowArenaInv ⟨m'.allocations⟩ ptr nodes limit ∧
      (∀ aid, some aid ≠ ptr.allocId → findAllocation aid m'.allocations = findAllocation aid m.allocations) ∧
      (∀ id, id < nodes → Spec.arenaReadWord m'.allocations ptr id = Spec.arenaReadWord m.allocations ptr id) ∧
      (∀ id side high, id < nodes → side < 2 → high < 2 →
        Spec.arenaReadLink m'.allocations ptr id side high = Spec.arenaReadLink m.allocations ptr id side high) ∧
      (∀ id, 1 ≤ id → id < nodes →
        Spec.arenaReadWidth m'.allocations ptr id =
          if id = y.bits.toNat then wy.bits.toNat else Spec.arenaReadWidth m.allocations ptr id) ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 10 6 0
          [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
           .immediate (some (.scalar x)), .immediate (some (.scalar y)),
           .immediate (some (.scalar wx)), .immediate (some (.scalar wy)),
           .dead, .dead, .dead, .dead, .dead, .dead,
           .immediate (some .unit), .immediate none,
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead]
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2 ({ frameV2 10 10 1
          [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
           .immediate (some (.scalar x)), .immediate (some (.scalar y)),
           .immediate (some (.scalar wx)), .immediate (some (.scalar wy)),
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead]
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m') := by
  have hChkArena := checkValV2_arena hPtrW
  have hChkY := checkValV2_scalar_ok hYW hYS hYWf
  have hChkWy := checkValV2_scalar_ok hWyW hWyS hWyWf
  have hNeY : evalBinOp .ne (.scalar y) (.scalar ⟨.i32, false, BitVec.ofNat 128 0⟩) =
      .ok (.bool (y.bits.toNat != 0)) := by
    cases y with | mk w s b =>
    dsimp only at hYW hYS hYWf; subst hYW; subst hYS
    exact evalBinOp_u32_ne_zero hYWf
  cases hBY : (y.bits.toNat != 0) with
  | false =>
    rw [hBY] at hNeY
    have hY0 : y.bits.toNat = 0 := by simp [bne] at hBY; exact hBY
    refine ⟨m, fun _ hm => mem_allocIdsOf hm, hInv, fun _ _ => rfl, fun _ _ => rfl,
      fun _ _ _ _ _ _ => rfl,
      fun id hGe1 _ => by rw [hY0]; simp [show id ≠ 0 by omega], ?_⟩
    s_dead; s_dead; s_live; s_live; s_copy hChkY
    apply step_assign; rfl; rfl; rfl; rfl
    · exact evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hNeY
    · rfl
    · rfl
    · rfl
    · rfl
    apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
    s_dead; s_copy rfl; s_goto
    s_dead
    exact .refl _
  | true =>
    rw [hBY] at hNeY
    have hChkArgsSW : checkArgsMatchV2
        [.tuple [.ptr ptr], .scalar y, .scalar wy]
        ((Captured.body_6.locals.drop 1).take Captured.body_6.argumentCount) = true := by
      change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true))) = true
      rw [hChkArena, hChkY, hChkWy]; rfl
    rcases set_width_exec (entryId := entryId) (callers := _) (cm := cm) (m := m)
        (retDst? := some ⟨21, []⟩) (retTarget? := some 8)
        hPtrW hYW hYS hYWf hWyW hWyS hWyWf hBound64 hInv hYLt with
      ⟨m', swRetLoc, hSwRetSlot, hSwDealloc, hIds', hInv', hUpW, hSwTrace⟩
    refine ⟨m', hIds', hInv', hUpW.1,
      fun id _ => by have h := hUpW.2.2 id 3 (.inr rfl); simp only [show (3 : Nat) ≠ 2 by decide, and_false, ↓reduceIte] at h; exact h,
      fun id side high _ hSide hHigh => hUpW.2.1 id side high hSide hHigh,
      fun id _ _ => by
        have h := hUpW.2.2 id 2 (.inl rfl)
        change Spec.arenaReadWidth m'.allocations ptr id = _
        change Spec.readU32At m'.allocations ptr (16 * id + 4 * 2) = _ at h
        have h1 : 16 * id + 4 * 2 = 16 * id + 8 := by omega
        rw [h1] at h
        simp only [and_true] at h
        exact h, ?_⟩
    s_dead; s_dead; s_live; s_live; s_copy hChkY
    apply step_assign; rfl; rfl; rfl; rfl
    · exact evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hNeY
    · rfl
    · rfl
    · rfl
    · rfl
    apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
    s_dead; s_live; s_live; s_copy hChkArena
    s_live; s_copy hChkY; s_live; s_copy hChkWy
    apply step_call_exec (callee := 6) (calleeBody := Captured.body_6)
      (endBlk := 1) (endStmt := 6) (retVal := .unit)
      (vals := [.tuple [.ptr ptr], .scalar y, .scalar wy])
      (calleeEndLocals := swRetLoc)
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · exact bodyCallAdmitted_6
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · exact hChkArgsSW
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
        (by rw [safetyPre_body_6]; exact ⟨nodes, limit, hInv, hYLt⟩)
    · exact hSwTrace
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · exact hSwRetSlot
    · exact hSwDealloc
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    s_dead; s_dead; s_dead; s_dead; s_copy rfl; s_goto
    s_dead
    exact .refl _

theorem body10_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_10 q)
    (hSafe : Spec.flushExitSafety q) :
    match q.args with
    | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar _, .scalar _] =>
      WellFormedV2 (prog 10) q ∧
      CallSiteSafetyV2 (prog 10) Spec.safetyPre q ∧
      ∀ nodes limit,
        Spec.NarrowArenaInv q.callerMem ptr nodes limit →
        x.bits.toNat < nodes → y.bits.toNat < nodes →
        ∃ cm' : CallerMemory,
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          BehaviorV2 (prog 10) q (.returned ⟨.unit, cm'⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  unfold Spec.flushExitSafety at hSafe
  dsimp only at hSafe ⊢
  match args, hSafe with
  | [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar wx, .scalar wy], hSafe =>
    have hCM : validCallerMemory cm = true := hValid.1
    have hChk := hValid.2.1
    unfold checkArgsMatchV2 at hChk
    have hA := Bool.and_eq_true_iff.mp hChk
    have hB := Bool.and_eq_true_iff.mp hA.2
    have hC := Bool.and_eq_true_iff.mp hB.2
    have hD := Bool.and_eq_true_iff.mp hC.2
    have hE := Bool.and_eq_true_iff.mp hD.2
    have hPtrW := ptr_width_of_check_arena hA.1
    rcases scalar_fields_of_check hB.1 with ⟨hXW, hXS, hXWf⟩
    rcases scalar_fields_of_check hC.1 with ⟨hYW, hYS, hYWf⟩
    rcases scalar_fields_of_check hD.1 with ⟨hWxW, hWxS, hWxWf⟩
    rcases scalar_fields_of_check hE.1 with ⟨hWyW, hWyS, hWyWf⟩
    have hChkArena := checkValV2_arena hPtrW
    have hChkX := checkValV2_scalar_ok hXW hXS hXWf
    have hChkY := checkValV2_scalar_ok hYW hYS hYWf
    have hChkWx := checkValV2_scalar_ok hWxW hWxS hWxWf
    have hRun : ∀ nodes limit,
        Spec.NarrowArenaInv cm ptr nodes limit →
        x.bits.toNat < nodes → y.bits.toNat < nodes →
        ∃ cm' : CallerMemory,
          Spec.NarrowArenaInv cm' ptr nodes limit ∧
          WellFormedV2 (prog 10) ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar wx, .scalar wy], cm⟩ ∧
          BehaviorV2 (prog 10) ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar wx, .scalar wy], cm⟩
            (.returned ⟨.unit, cm'⟩) ∧
          CallSiteSafetyV2 (prog 10) Spec.safetyPre
            ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar wx, .scalar wy], cm⟩ := by
      intro nodes limit hInv hXLt hYLt
      have hBound64 := arena_offset_bound64 hCM hInv
      have hInvOrig := hInv
      rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
      cases hAid : ptr.allocId with
      | none => rw [hAid] at hRest; exact False.elim hRest
      | some aid =>
        rw [hAid] at hRest
        rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hInvM : Spec.NarrowArenaInv ⟨(entryMemoryWithCaller cm).allocations⟩ ptr nodes limit := by
          refine ⟨hPos, hNodes, hLim, ?_⟩
          rw [hAid]; exact ⟨a, hFind, hLive, hMut, hBnd, hAl, hInitB, hLinks, hWords⟩
        have hEntryMem : entryMemoryForArgsV2 cm
            ((Captured.body_10.locals.drop 1).take Captured.body_10.argumentCount)
            [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar wx, .scalar wy] = entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_arena_find (rest := [x, y, wx, wy]) hAid hFind
        have hInit : initStateV2 (prog 10)
            ⟨[.tuple [.ptr ptr], .scalar x, .scalar y, .scalar wx, .scalar wy], cm⟩ =
            .ok (stateV2 (frameV2 10 0 0 (initLocalsLoop Captured.body_10
              [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar wx, .scalar wy] 0 Captured.body_10.locals))
              cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 10, Captured.body_10⟩ rfl body_adm_10 hValid
          rw [hEntryMem] at h; exact h
        let z32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 0⟩
        let s0 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 0⟩
        let s1 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 1⟩
        have hZLt : z32.bits.toNat < nodes := by
          rw [show z32.bits.toNat = 0 from rfl]; omega
        have hChkArgsSP0 : checkArgsMatchV2
            [.tuple [.ptr ptr], .scalar z32, .scalar s0, .scalar x]
            ((Captured.body_3.locals.drop 1).take Captured.body_3.argumentCount) = true := by
          change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))) = true
          rw [hChkArena, checkValV2_u32_0, checkValV2_isize_0, hChkX]; rfl
        have hChkArgsSP1 : checkArgsMatchV2
            [.tuple [.ptr ptr], .scalar z32, .scalar s1, .scalar y]
            ((Captured.body_3.locals.drop 1).take Captured.body_3.argumentCount) = true := by
          change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))) = true
          rw [hChkArena, checkValV2_u32_0, checkValV2_isize_1, hChkY]; rfl
        rcases set_prev_exec (entryId := 10) (callers := _) (cm := cm) (m := entryMemoryWithCaller cm)
            (id := z32) (side := s0) (to := x) (retDst? := some ⟨6, []⟩) (retTarget? := some 1)
            hPtrW rfl rfl u32_const_wf_0 rfl rfl isize_const_wf_0 hXW hXS hXWf
            hBound64 hInvM hZLt (by decide) hXLt with ⟨m1, sp0Loc, hSp0Slot, hSp0Dealloc, hIds1, hInv1, _, hSp0Tr⟩
        rcases set_prev_exec (entryId := 10) (callers := _) (cm := cm) (m := m1)
            (id := z32) (side := s1) (to := y) (retDst? := some ⟨9, []⟩) (retTarget? := some 2)
            hPtrW rfl rfl u32_const_wf_0 rfl rfl isize_const_wf_1 hYW hYS hYWf
            hBound64 hInv1 hZLt (by decide) hYLt with ⟨m2, sp1Loc, hSp1Slot, hSp1Dealloc, hIds2, hInv2, _, hSp1Tr⟩
        have hIds12 := allocIds_trans hIds1 hIds2
        have hNeX : evalBinOp .ne (.scalar x) (.scalar ⟨.i32, false, BitVec.ofNat 128 0⟩) =
            .ok (.bool (x.bits.toNat != 0)) := by
          cases x with | mk w s b =>
          dsimp only at hXW hXS hXWf; subst hXW; subst hXS
          exact evalBinOp_u32_ne_zero hXWf
        have hInitLoc : initLocalsLoop Captured.body_10
            [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar wx, .scalar wy] 0 Captured.body_10.locals =
            [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
             .immediate (some (.scalar x)), .immediate (some (.scalar y)),
             .immediate (some (.scalar wx)), .immediate (some (.scalar wy)),
             .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
             .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead] := rfl
        have hPre6 : ∃ m3 : MemoryState,
            (∀ alloc, alloc ∈ m3.allocations → alloc.allocId ∈ allocIdsOf (entryMemoryWithCaller cm).allocations) ∧
            Spec.NarrowArenaInv ⟨m3.allocations⟩ ptr nodes limit ∧
            SafeTraceTo (prog 10) Spec.safetyPre
              (stateV2 (frameV2 10 0 0 (initLocalsLoop Captured.body_10
                [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar wx, .scalar wy] 0 Captured.body_10.locals))
                cm (entryMemoryWithCaller cm))
              (stateV2 (frameV2 10 6 0
                [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
                 .immediate (some (.scalar x)), .immediate (some (.scalar y)),
                 .immediate (some (.scalar wx)), .immediate (some (.scalar wy)),
                 .dead, .dead, .dead, .dead, .dead, .dead,
                 .immediate (some .unit), .immediate none,
                 .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead]) cm m3) := by
          cases hBX : (x.bits.toNat != 0) with
          | false =>
            rw [hBX] at hNeX
            refine ⟨m2, hIds12, hInv2, ?_⟩
            rw [hInitLoc]
            s_live; s_live; s_copy hChkArena; s_live; s_copy hChkX
            apply step_call_exec (callee := 3) (calleeBody := Captured.body_3)
              (endBlk := 1) (endStmt := 7) (retVal := .unit)
              (vals := [.tuple [.ptr ptr], .scalar z32, .scalar s0, .scalar x])
              (calleeEndLocals := sp0Loc)
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact bodyCallAdmitted_3
            · rfl
            · rfl
            · dsimp only [z32, s0]; rw [← truncateBits_u32_0, ← truncateBits_isize_0]; rfl
            · rfl
            · rfl
            · exact hChkArgsSP0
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
                (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInvM, hZLt, by decide, hXLt⟩)
            · exact hSp0Tr
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact hSp0Slot
            · exact hSp0Dealloc
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkArena; s_live; s_copy hChkY
            apply step_call_exec (callee := 3) (calleeBody := Captured.body_3)
              (endBlk := 1) (endStmt := 7) (retVal := .unit)
              (vals := [.tuple [.ptr ptr], .scalar z32, .scalar s1, .scalar y])
              (calleeEndLocals := sp1Loc)
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact bodyCallAdmitted_3
            · rfl
            · rfl
            · dsimp only [z32, s1]; rw [← truncateBits_u32_0, ← truncateBits_isize_1]; rfl
            · rfl
            · rfl
            · exact hChkArgsSP1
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
                (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInv1, hZLt, by decide, hYLt⟩)
            · exact hSp1Tr
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact hSp1Slot
            · exact hSp1Dealloc
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            s_dead; s_dead; s_dead; s_live; s_live; s_live; s_copy hChkX
            apply step_assign; rfl; rfl; rfl; rfl
            · exact evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hNeX
            · rfl
            · rfl
            · rfl
            · rfl
            apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
            s_dead; s_copy rfl; s_goto
            exact .refl _
          | true =>
            rw [hBX] at hNeX
            have hChkArgsSWX : checkArgsMatchV2
                [.tuple [.ptr ptr], .scalar x, .scalar wx]
                ((Captured.body_6.locals.drop 1).take Captured.body_6.argumentCount) = true := by
              change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true))) = true
              rw [hChkArena, hChkX, hChkWx]; rfl
            rcases set_width_exec (entryId := 10) (callers := _) (cm := cm) (m := m2)
                (retDst? := some ⟨15, []⟩) (retTarget? := some 4)
                hPtrW hXW hXS hXWf hWxW hWxS hWxWf hBound64 hInv2 hXLt with
              ⟨m3, swxLoc, hSwxSlot, hSwxDealloc, hIds3, hInv3, _, hSwxTr⟩
            refine ⟨m3, allocIds_trans hIds12 hIds3, hInv3, ?_⟩
            rw [hInitLoc]
            s_live; s_live; s_copy hChkArena; s_live; s_copy hChkX
            apply step_call_exec (callee := 3) (calleeBody := Captured.body_3)
              (endBlk := 1) (endStmt := 7) (retVal := .unit)
              (vals := [.tuple [.ptr ptr], .scalar z32, .scalar s0, .scalar x])
              (calleeEndLocals := sp0Loc)
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact bodyCallAdmitted_3
            · rfl
            · rfl
            · dsimp only [z32, s0]; rw [← truncateBits_u32_0, ← truncateBits_isize_0]; rfl
            · rfl
            · rfl
            · exact hChkArgsSP0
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
                (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInvM, hZLt, by decide, hXLt⟩)
            · exact hSp0Tr
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact hSp0Slot
            · exact hSp0Dealloc
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkArena; s_live; s_copy hChkY
            apply step_call_exec (callee := 3) (calleeBody := Captured.body_3)
              (endBlk := 1) (endStmt := 7) (retVal := .unit)
              (vals := [.tuple [.ptr ptr], .scalar z32, .scalar s1, .scalar y])
              (calleeEndLocals := sp1Loc)
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact bodyCallAdmitted_3
            · rfl
            · rfl
            · dsimp only [z32, s1]; rw [← truncateBits_u32_0, ← truncateBits_isize_1]; rfl
            · rfl
            · rfl
            · exact hChkArgsSP1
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
                (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInv1, hZLt, by decide, hYLt⟩)
            · exact hSp1Tr
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact hSp1Slot
            · exact hSp1Dealloc
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            s_dead; s_dead; s_dead; s_live; s_live; s_live; s_copy hChkX
            apply step_assign; rfl; rfl; rfl; rfl
            · exact evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hNeX
            · rfl
            · rfl
            · rfl
            · rfl
            apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
            s_dead; s_live; s_live; s_copy hChkArena; s_live; s_copy hChkX; s_live; s_copy hChkWx
            apply step_call_exec (callee := 6) (calleeBody := Captured.body_6)
              (endBlk := 1) (endStmt := 6) (retVal := .unit)
              (vals := [.tuple [.ptr ptr], .scalar x, .scalar wx])
              (calleeEndLocals := swxLoc)
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact bodyCallAdmitted_6
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact hChkArgsSWX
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
                (by rw [safetyPre_body_6]; exact ⟨nodes, limit, hInv2, hXLt⟩)
            · exact hSwxTr
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · exact hSwxSlot
            · exact hSwxDealloc
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            · rfl
            s_dead; s_dead; s_dead; s_dead; s_copy rfl; s_goto
            exact .refl _
        rcases hPre6 with ⟨m3, hIds3, hInv3, hTr06⟩
        rcases flush_exit_after_bb6 (entryId := 10) (callers := []) (retDst? := none) (retTarget? := none) (cm := cm) (m := m3) (x := x) (wx := wx)
            hPtrW hYW hYS hYWf hWyW hWyS hWyWf hBound64 hInv3 hYLt with ⟨m4, hIds4, hInv4, _, _, _, _, hTr610⟩
        have hIdsAll := allocIds_trans hIds3 hIds4
        have hDone : evalStepV2 (prog 10)
            (stateV2 (frameV2 10 10 1
              [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
               .immediate (some (.scalar x)), .immediate (some (.scalar y)),
               .immediate (some (.scalar wx)), .immediate (some (.scalar wy)),
               .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
               .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead]) cm m4) =
            .done (.returned ⟨.unit, extractCallerMemory cm m4⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl hIdsAll rfl
        rcases ((hTr06.trans hTr610).to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with
          ⟨hWF, hBeh, hCS⟩
        exact ⟨extractCallerMemory cm m4, narrowArenaInv_extractCaller hInvOrig hInv4, hWF, hBeh, hCS⟩
    rcases hSafe with ⟨nodes0, limit0, hInv0, hX0, hY0⟩
    rcases hRun nodes0 limit0 hInv0 hX0 hY0 with ⟨_, _, hWF, _, hCS⟩
    exact ⟨hWF, hCS, fun nodes limit hInv hX hY =>
      let ⟨cm', hInv', _, hBeh, _⟩ := hRun nodes limit hInv hX hY
      ⟨cm', hInv', hBeh⟩⟩

/-! ## Top-Level Unit Verification Theorem (`Proof.verify`) -/


theorem safetyPre_body_1 (q : Query) :
    Spec.safetyPre Captured.body_1.identity q = Spec.linkReadSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_1.identity = Spec.prevId from rfl]
  have h0 : Spec.prevId ≠ Spec.halfId := by decide
  simp only [h0, ↓reduceIte]

theorem safetyPre_body_2 (q : Query) :
    Spec.safetyPre Captured.body_2.identity q = Spec.linkReadSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_2.identity = Spec.nextId from rfl]
  have h0 : Spec.nextId ≠ Spec.halfId := by decide
  have h1 : Spec.nextId ≠ Spec.prevId := by decide
  simp only [h0, h1, ↓reduceIte]

theorem safetyPre_body_4 (q : Query) :
    Spec.safetyPre Captured.body_4.identity q = Spec.linkWriteSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_4.identity = Spec.setNextId from rfl]
  have h0 : Spec.setNextId ≠ Spec.halfId := by decide
  have h1 : Spec.setNextId ≠ Spec.prevId := by decide
  have h2 : Spec.setNextId ≠ Spec.nextId := by decide
  have h3 : Spec.setNextId ≠ Spec.setPrevId := by decide
  simp only [h0, h1, h2, h3, ↓reduceIte]

theorem safetyPre_body_5 (q : Query) :
    Spec.safetyPre Captured.body_5.identity q = Spec.nodeReadSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_5.identity = Spec.widthId from rfl]
  have h0 : Spec.widthId ≠ Spec.halfId := by decide
  have h1 : Spec.widthId ≠ Spec.prevId := by decide
  have h2 : Spec.widthId ≠ Spec.nextId := by decide
  have h3 : Spec.widthId ≠ Spec.setPrevId := by decide
  have h4 : Spec.widthId ≠ Spec.setNextId := by decide
  simp only [h0, h1, h2, h3, h4, ↓reduceIte]

theorem safetyPre_body_7 (q : Query) :
    Spec.safetyPre Captured.body_7.identity q = Spec.nodeReadSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_7.identity = Spec.wordId from rfl]
  have h0 : Spec.wordId ≠ Spec.halfId := by decide
  have h1 : Spec.wordId ≠ Spec.prevId := by decide
  have h2 : Spec.wordId ≠ Spec.nextId := by decide
  have h3 : Spec.wordId ≠ Spec.setPrevId := by decide
  have h4 : Spec.wordId ≠ Spec.setNextId := by decide
  have h5 : Spec.wordId ≠ Spec.widthId := by decide
  have h6 : Spec.wordId ≠ Spec.setWidthId := by decide
  simp only [h0, h1, h2, h3, h4, h5, h6, ↓reduceIte]

theorem safetyPre_body_8 (q : Query) :
    Spec.safetyPre Captured.body_8.identity q = Spec.setWordSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_8.identity = Spec.setWordId from rfl]
  have h0 : Spec.setWordId ≠ Spec.halfId := by decide
  have h1 : Spec.setWordId ≠ Spec.prevId := by decide
  have h2 : Spec.setWordId ≠ Spec.nextId := by decide
  have h3 : Spec.setWordId ≠ Spec.setPrevId := by decide
  have h4 : Spec.setWordId ≠ Spec.setNextId := by decide
  have h5 : Spec.setWordId ≠ Spec.widthId := by decide
  have h6 : Spec.setWordId ≠ Spec.setWidthId := by decide
  have h7 : Spec.setWordId ≠ Spec.wordId := by decide
  simp only [h0, h1, h2, h3, h4, h5, h6, h7, ↓reduceIte]

theorem safetyPre_body_9 (q : Query) :
    Spec.safetyPre Captured.body_9.identity q = Spec.inlineJoinSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_9.identity = Spec.inlineJoinId from rfl]
  have h0 : Spec.inlineJoinId ≠ Spec.halfId := by decide
  have h1 : Spec.inlineJoinId ≠ Spec.prevId := by decide
  have h2 : Spec.inlineJoinId ≠ Spec.nextId := by decide
  have h3 : Spec.inlineJoinId ≠ Spec.setPrevId := by decide
  have h4 : Spec.inlineJoinId ≠ Spec.setNextId := by decide
  have h5 : Spec.inlineJoinId ≠ Spec.widthId := by decide
  have h6 : Spec.inlineJoinId ≠ Spec.setWidthId := by decide
  have h7 : Spec.inlineJoinId ≠ Spec.wordId := by decide
  have h8 : Spec.inlineJoinId ≠ Spec.setWordId := by decide
  simp only [h0, h1, h2, h3, h4, h5, h6, h7, h8, ↓reduceIte]

theorem safetyPre_body_10 (q : Query) :
    Spec.safetyPre Captured.body_10.identity q = Spec.flushExitSafety q := by
  unfold Spec.safetyPre; rw [show Captured.body_10.identity = Spec.flushExitId from rfl]
  have h0 : Spec.flushExitId ≠ Spec.halfId := by decide
  have h1 : Spec.flushExitId ≠ Spec.prevId := by decide
  have h2 : Spec.flushExitId ≠ Spec.nextId := by decide
  have h3 : Spec.flushExitId ≠ Spec.setPrevId := by decide
  have h4 : Spec.flushExitId ≠ Spec.setNextId := by decide
  have h5 : Spec.flushExitId ≠ Spec.widthId := by decide
  have h6 : Spec.flushExitId ≠ Spec.setWidthId := by decide
  have h7 : Spec.flushExitId ≠ Spec.wordId := by decide
  have h8 : Spec.flushExitId ≠ Spec.setWordId := by decide
  have h9 : Spec.flushExitId ≠ Spec.inlineJoinId := by decide
  simp only [h0, h1, h2, h3, h4, h5, h6, h7, h8, h9, ↓reduceIte]

theorem checkValV2_arena_shape {v : Val} (h : checkValV2 v Captured.ty_0 = true) :
    ∃ p : PtrVal, v = .tuple [.ptr p] := by
  cases v with
  | tuple vs =>
    cases vs with
    | nil => simp [checkValV2, checkValV2List] at h
    | cons v0 vr =>
      cases vr with
      | cons _ _ =>
        have h0 := Bool.and_eq_true_iff.mp h
        simp [checkValV2List] at h0
      | nil =>
        have h0 := (Bool.and_eq_true_iff.mp h).1
        cases v0 with
        | ptr p => exact ⟨p, rfl⟩
        | boxPtr _ o => cases o <;> simp [checkValV2] at h0
        | optionVal o => cases o <;> simp [checkValV2] at h0
        | _ => simp [checkValV2] at h0
  | boxPtr _ o => cases o <;> simp [checkValV2] at h
  | optionVal o => cases o <;> simp [checkValV2] at h
  | _ => simp [checkValV2] at h

theorem checkValV2_u8ptr_shape {v : Val}
    (h : checkValV2 v (.rawPtr .mut (.int .i8 false)) = true) :
    ∃ p : PtrVal, v = .ptr p := by
  cases v with
  | ptr p => exact ⟨p, rfl⟩
  | boxPtr _ o => cases o <;> simp [checkValV2] at h
  | optionVal o => cases o <;> simp [checkValV2] at h
  | _ => simp [checkValV2] at h

theorem checkValV2_scalar_shape {v : Val} {w : IntWidth} {s : Bool}
    (h : checkValV2 v (.int w s) = true) :
    ∃ sv : ScalarVal, v = .scalar sv := by
  cases v with
  | scalar sv => exact ⟨sv, rfl⟩
  | boxPtr _ o => cases o <;> simp [checkValV2] at h
  | optionVal o => cases o <;> simp [checkValV2] at h
  | _ => simp [checkValV2] at h

theorem args_shape_arena2 {args : List Val} {t1 t2 : IntWidth}
    (h : checkArgsMatchV2 args [Captured.ty_0, .int t1 false, .int t2 false] = true) :
    ∃ ptr id side, args = [.tuple [.ptr ptr], .scalar id, .scalar side] := by
  cases args with | nil => cases h | cons a0 r0 =>
  have h0 := Bool.and_eq_true_iff.mp h
  cases r0 with | nil => cases h0.2 | cons a1 r1 =>
  have h1 := Bool.and_eq_true_iff.mp h0.2
  cases r1 with | nil => cases h1.2 | cons a2 r2 =>
  have h2 := Bool.and_eq_true_iff.mp h1.2
  cases r2 with | cons _ _ => cases h2.2 | nil =>
  rcases checkValV2_arena_shape h0.1 with ⟨p, rfl⟩
  rcases checkValV2_scalar_shape h1.1 with ⟨id, rfl⟩
  rcases checkValV2_scalar_shape h2.1 with ⟨side, rfl⟩
  exact ⟨p, id, side, rfl⟩

theorem args_shape_arena3 {args : List Val} {t1 t2 t3 : IntWidth}
    (h : checkArgsMatchV2 args [Captured.ty_0, .int t1 false, .int t2 false, .int t3 false] = true) :
    ∃ ptr id side to, args = [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] := by
  cases args with | nil => cases h | cons a0 r0 =>
  have h0 := Bool.and_eq_true_iff.mp h
  cases r0 with | nil => cases h0.2 | cons a1 r1 =>
  have h1 := Bool.and_eq_true_iff.mp h0.2
  cases r1 with | nil => cases h1.2 | cons a2 r2 =>
  have h2 := Bool.and_eq_true_iff.mp h1.2
  cases r2 with | nil => cases h2.2 | cons a3 r3 =>
  have h3 := Bool.and_eq_true_iff.mp h2.2
  cases r3 with | cons _ _ => cases h3.2 | nil =>
  rcases checkValV2_arena_shape h0.1 with ⟨p, rfl⟩
  rcases checkValV2_scalar_shape h1.1 with ⟨id, rfl⟩
  rcases checkValV2_scalar_shape h2.1 with ⟨side, rfl⟩
  rcases checkValV2_scalar_shape h3.1 with ⟨to, rfl⟩
  exact ⟨p, id, side, to, rfl⟩

theorem args_shape_arena1 {args : List Val} {t1 : IntWidth}
    (h : checkArgsMatchV2 args [Captured.ty_0, .int t1 false] = true) :
    ∃ ptr id, args = [.tuple [.ptr ptr], .scalar id] := by
  cases args with | nil => cases h | cons a0 r0 =>
  have h0 := Bool.and_eq_true_iff.mp h
  cases r0 with | nil => cases h0.2 | cons a1 r1 =>
  have h1 := Bool.and_eq_true_iff.mp h0.2
  cases r1 with | cons _ _ => cases h1.2 | nil =>
  rcases checkValV2_arena_shape h0.1 with ⟨p, rfl⟩
  rcases checkValV2_scalar_shape h1.1 with ⟨id, rfl⟩
  exact ⟨p, id, rfl⟩

theorem args_shape_tape3 {args : List Val}
    (h : checkArgsMatchV2 args
      [.rawPtr .mut (.int .i8 false), .int .isize false, .int .i32 false, .int .i32 false] = true) :
    ∃ v stop wx wy, args = [.ptr v, .scalar stop, .scalar wx, .scalar wy] := by
  cases args with | nil => cases h | cons a0 r0 =>
  have h0 := Bool.and_eq_true_iff.mp h
  cases r0 with | nil => cases h0.2 | cons a1 r1 =>
  have h1 := Bool.and_eq_true_iff.mp h0.2
  cases r1 with | nil => cases h1.2 | cons a2 r2 =>
  have h2 := Bool.and_eq_true_iff.mp h1.2
  cases r2 with | nil => cases h2.2 | cons a3 r3 =>
  have h3 := Bool.and_eq_true_iff.mp h2.2
  cases r3 with | cons _ _ => cases h3.2 | nil =>
  rcases checkValV2_u8ptr_shape h0.1 with ⟨v, rfl⟩
  rcases checkValV2_scalar_shape h1.1 with ⟨stop, rfl⟩
  rcases checkValV2_scalar_shape h2.1 with ⟨wx, rfl⟩
  rcases checkValV2_scalar_shape h3.1 with ⟨wy, rfl⟩
  exact ⟨v, stop, wx, wy, rfl⟩

theorem args_shape_arena4 {args : List Val}
    (h : checkArgsMatchV2 args
      [Captured.ty_0, .int .i32 false, .int .i32 false, .int .i32 false, .int .i32 false] = true) :
    ∃ ptr x y wx wy, args = [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar wx, .scalar wy] := by
  cases args with | nil => cases h | cons a0 r0 =>
  have h0 := Bool.and_eq_true_iff.mp h
  cases r0 with | nil => cases h0.2 | cons a1 r1 =>
  have h1 := Bool.and_eq_true_iff.mp h0.2
  cases r1 with | nil => cases h1.2 | cons a2 r2 =>
  have h2 := Bool.and_eq_true_iff.mp h1.2
  cases r2 with | nil => cases h2.2 | cons a3 r3 =>
  have h3 := Bool.and_eq_true_iff.mp h2.2
  cases r3 with | nil => cases h3.2 | cons a4 r4 =>
  have h4 := Bool.and_eq_true_iff.mp h3.2
  cases r4 with | cons _ _ => cases h4.2 | nil =>
  rcases checkValV2_arena_shape h0.1 with ⟨p, rfl⟩
  rcases checkValV2_scalar_shape h1.1 with ⟨x, rfl⟩
  rcases checkValV2_scalar_shape h2.1 with ⟨y, rfl⟩
  rcases checkValV2_scalar_shape h3.1 with ⟨wx, rfl⟩
  rcases checkValV2_scalar_shape h4.1 with ⟨wy, rfl⟩
  exact ⟨p, x, y, wx, wy, rfl⟩


/-! ## Stack-Polymorphic Execution Theorems for Bodies 1, 2, 4, 5, 7, 8, 9, 10 -/

theorem bodyCallAdmitted_1 : bodyCallAdmittedV2 Captured.body_1 = true := rfl
theorem bodyCallAdmitted_2 : bodyCallAdmittedV2 Captured.body_2 = true := rfl
theorem bodyCallAdmitted_4 : bodyCallAdmittedV2 Captured.body_4 = true := rfl
theorem bodyCallAdmitted_5 : bodyCallAdmittedV2 Captured.body_5 = true := rfl
theorem bodyCallAdmitted_7 : bodyCallAdmittedV2 Captured.body_7 = true := rfl
theorem bodyCallAdmitted_8 : bodyCallAdmittedV2 Captured.body_8 = true := rfl
theorem bodyCallAdmitted_9 : bodyCallAdmittedV2 Captured.body_9 = true := rfl
theorem bodyCallAdmitted_10 : bodyCallAdmittedV2 Captured.body_10 = true := rfl

theorem prev_exec {entryId : DefId} {callers : List FrameState}
    {cm : CallerMemory} {m : MemoryState}
    {ptr : PtrVal} {id side : ScalarVal} {nodes limit : Nat}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    (hPtrW : ptr.width = .isize)
    (hIdW : id.width = .i32) (hIdS : id.signed = false) (hIdWf : id.wf = true)
    (hSideW : side.width = .isize) (hSideS : side.signed = false) (hSideWf : side.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hIdLt : id.bits.toNat < nodes) (hSideLt : side.bits.toNat < 2) :
    ∃ (sv32 : ScalarVal) (retLocals : List LocalSlot),
      sv32.width = .i32 ∧ sv32.signed = false ∧ sv32.wf = true ∧
      sv32.bits.toNat < nodes ∧
      sv32.bits.toNat = Spec.arenaReadLink m.allocations ptr id.bits.toNat side.bits.toNat 0 ∧
      Trusted.MirSemantics.getElem? retLocals 0 = some (.immediate (some (.scalar sv32))) ∧
      deallocateFrameLocalsV2 m retLocals = .ok m ∧
      checkValV2 (.scalar sv32) (.int .i32 false) = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2
          ({ frameV2 1 0 0 (initLocalsLoop Captured.body_1
              [.tuple [.ptr ptr], .scalar id, .scalar side] 0 Captured.body_1.locals) with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2
          ({ frameV2 1 1 7 retLocals with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m) := by
  have hInvCopy := hInv
  rcases hInv with ⟨_, hNodes, _, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, _, _, _, _, _, _, _, _⟩
    let high0 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 0⟩
    let pHalf : PtrVal :=
      { ptr with
        offsetBytes := UInt64.ofNat
          (ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 0) }
    have hPHalfOff : pHalf.offsetBytes.toNat =
        ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 0 :=
      toNat_uint64_ofNat_lt (by omega)
    rcases arena_load_u16_ok hInvCopy hIdLt hSideLt (by decide : 0 < 2) with
      ⟨aid', sv16, hAid', hSv16W, hSv16S, hSv16Wf, hSv16Lt, hSv16Rd, hLoad16, hChkSv16⟩
    have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
    subst aid'
    have hLoadP : loadIndirectV2 m (.int .i16 false)
        ⟨aid, pHalf.offsetBytes.toNat⟩ = .ok (some (.scalar sv16)) := by
      rw [hPHalfOff]; exact hLoad16
    rcases checkValV2_u16_to_u32 hSv16W hSv16S hSv16Wf with ⟨hCast32, hChkSv32⟩
    let sv32 : ScalarVal := ⟨.i32, false, sv16.bits⟩
    have hSv32Wf : sv32.wf = true := (scalar_fields_of_check hChkSv32).2.2
    have hChkArena := checkValV2_arena hPtrW
    have hChkId := checkValV2_scalar_ok hIdW hIdS hIdWf
    have hChkSide := checkValV2_scalar_ok hSideW hSideS hSideWf
    have hChkArgsHalf : checkArgsMatchV2
        [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high0]
        ((Captured.body_0.locals.drop 1).take Captured.body_0.argumentCount) = true := by
      change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))) = true
      rw [hChkArena, hChkId, hChkSide, checkValV2_isize_0]; rfl
    rcases half_exec (entryId := entryId) (callers := _) (cm := cm) (m := m)
        (high := high0) (retDst? := some ⟨5, []⟩) (retTarget? := some 1)
        hPtrW hIdW hIdS hIdWf hSideW hSideS hSideWf rfl rfl isize_const_wf_0
        hBound64 hInvCopy hIdLt hSideLt (by decide) with ⟨halfRetLoc, hHalfRetSlot, hHalfDealloc, hHalfTrace⟩
    refine ⟨sv32,
      [.immediate (some (.scalar sv32)), .immediate (some (.tuple [.ptr ptr])),
       .immediate (some (.scalar id)), .immediate (some (.scalar side)),
       .dead, .dead, .dead, .dead, .dead],
      rfl, rfl, hSv32Wf, hSv16Lt, hSv16Rd, rfl, rfl, hChkSv32, ?_⟩
    have hInitLoc : initLocalsLoop Captured.body_1
        [.tuple [.ptr ptr], .scalar id, .scalar side] 0 Captured.body_1.locals =
        [.immediate none, .immediate (some (.tuple [.ptr ptr])),
         .immediate (some (.scalar id)), .immediate (some (.scalar side)),
         .dead, .dead, .dead, .dead, .dead] := rfl
    rw [hInitLoc]
    s_live; s_live; s_live
    s_copy hChkArena
    s_live; s_copy hChkId
    s_live; s_copy hChkSide
    apply step_call_exec (callee := 0) (calleeBody := Captured.body_0) (endBlk := 2) (endStmt := 2)
      (retVal := .ptr pHalf)
      (vals := [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high0])
      (calleeEndLocals := halfRetLoc)
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · exact bodyCallAdmitted_0
    · rfl
    · rfl
    · dsimp only [high0]; rw [← truncateBits_isize_0]; rfl
    · rfl
    · rfl
    · exact hChkArgsHalf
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
        (by rw [safetyPre_body_0]; exact ⟨nodes, limit, hInvCopy, hIdLt, hSideLt, by decide⟩)
    · exact hHalfTrace
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · exact hHalfRetSlot
    · exact hHalfDealloc
    · rfl
    · rfl
    · rfl
    · exact checkValV2_ptr_mut_u16 hPtrW
    · rfl
    · rfl
    s_dead; s_dead; s_dead
    s_dload hAid, hLoadP, hChkSv16
    s_cast hCast32, hChkSv32
    s_dead; s_dead
    exact .refl _

theorem next_exec {entryId : DefId} {callers : List FrameState}
    {cm : CallerMemory} {m : MemoryState}
    {ptr : PtrVal} {id side : ScalarVal} {nodes limit : Nat}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    (hPtrW : ptr.width = .isize)
    (hIdW : id.width = .i32) (hIdS : id.signed = false) (hIdWf : id.wf = true)
    (hSideW : side.width = .isize) (hSideS : side.signed = false) (hSideWf : side.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hIdLt : id.bits.toNat < nodes) (hSideLt : side.bits.toNat < 2) :
    ∃ (sv32 : ScalarVal) (retLocals : List LocalSlot),
      sv32.width = .i32 ∧ sv32.signed = false ∧ sv32.wf = true ∧
      sv32.bits.toNat < nodes ∧
      sv32.bits.toNat = Spec.arenaReadLink m.allocations ptr id.bits.toNat side.bits.toNat 1 ∧
      Trusted.MirSemantics.getElem? retLocals 0 = some (.immediate (some (.scalar sv32))) ∧
      deallocateFrameLocalsV2 m retLocals = .ok m ∧
      checkValV2 (.scalar sv32) (.int .i32 false) = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2
          ({ frameV2 2 0 0 (initLocalsLoop Captured.body_2
              [.tuple [.ptr ptr], .scalar id, .scalar side] 0 Captured.body_2.locals) with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2
          ({ frameV2 2 1 7 retLocals with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m) := by
  have hInvCopy := hInv
  rcases hInv with ⟨_, hNodes, _, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, _, _, _, _, _, _, _, _⟩
    let high1 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 1⟩
    let pHalf : PtrVal :=
      { ptr with
        offsetBytes := UInt64.ofNat
          (ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 1) }
    have hPHalfOff : pHalf.offsetBytes.toNat =
        ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 1 :=
      toNat_uint64_ofNat_lt (by omega)
    rcases arena_load_u16_ok hInvCopy hIdLt hSideLt (by decide : 1 < 2) with
      ⟨aid', sv16, hAid', hSv16W, hSv16S, hSv16Wf, hSv16Lt, hSv16Rd, hLoad16, hChkSv16⟩
    have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
    subst aid'
    have hLoadP : loadIndirectV2 m (.int .i16 false)
        ⟨aid, pHalf.offsetBytes.toNat⟩ = .ok (some (.scalar sv16)) := by
      rw [hPHalfOff]; exact hLoad16
    rcases checkValV2_u16_to_u32 hSv16W hSv16S hSv16Wf with ⟨hCast32, hChkSv32⟩
    let sv32 : ScalarVal := ⟨.i32, false, sv16.bits⟩
    have hSv32Wf : sv32.wf = true := (scalar_fields_of_check hChkSv32).2.2
    have hChkArena := checkValV2_arena hPtrW
    have hChkId := checkValV2_scalar_ok hIdW hIdS hIdWf
    have hChkSide := checkValV2_scalar_ok hSideW hSideS hSideWf
    have hChkArgsHalf : checkArgsMatchV2
        [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high1]
        ((Captured.body_0.locals.drop 1).take Captured.body_0.argumentCount) = true := by
      change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))) = true
      rw [hChkArena, hChkId, hChkSide, checkValV2_isize_1]; rfl
    rcases half_exec (entryId := entryId) (callers := _) (cm := cm) (m := m)
        (high := high1) (retDst? := some ⟨5, []⟩) (retTarget? := some 1)
        hPtrW hIdW hIdS hIdWf hSideW hSideS hSideWf rfl rfl isize_const_wf_1
        hBound64 hInvCopy hIdLt hSideLt (by decide) with ⟨halfRetLoc, hHalfRetSlot, hHalfDealloc, hHalfTrace⟩
    refine ⟨sv32,
      [.immediate (some (.scalar sv32)), .immediate (some (.tuple [.ptr ptr])),
       .immediate (some (.scalar id)), .immediate (some (.scalar side)),
       .dead, .dead, .dead, .dead, .dead],
      rfl, rfl, hSv32Wf, hSv16Lt, hSv16Rd, rfl, rfl, hChkSv32, ?_⟩
    have hInitLoc : initLocalsLoop Captured.body_2
        [.tuple [.ptr ptr], .scalar id, .scalar side] 0 Captured.body_2.locals =
        [.immediate none, .immediate (some (.tuple [.ptr ptr])),
         .immediate (some (.scalar id)), .immediate (some (.scalar side)),
         .dead, .dead, .dead, .dead, .dead] := rfl
    rw [hInitLoc]
    s_live; s_live; s_live
    s_copy hChkArena
    s_live; s_copy hChkId
    s_live; s_copy hChkSide
    apply step_call_exec (callee := 0) (calleeBody := Captured.body_0) (endBlk := 2) (endStmt := 2)
      (retVal := .ptr pHalf)
      (vals := [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high1])
      (calleeEndLocals := halfRetLoc)
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · exact bodyCallAdmitted_0
    · rfl
    · rfl
    · dsimp only [high1]; rw [← truncateBits_isize_1]; rfl
    · rfl
    · rfl
    · exact hChkArgsHalf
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
        (by rw [safetyPre_body_0]; exact ⟨nodes, limit, hInvCopy, hIdLt, hSideLt, by decide⟩)
    · exact hHalfTrace
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · exact hHalfRetSlot
    · exact hHalfDealloc
    · rfl
    · rfl
    · rfl
    · exact checkValV2_ptr_mut_u16 hPtrW
    · rfl
    · rfl
    s_dead; s_dead; s_dead
    s_dload hAid, hLoadP, hChkSv16
    s_cast hCast32, hChkSv32
    s_dead; s_dead
    exact .refl _

theorem set_next_exec {entryId : DefId} {callers : List FrameState}
    {cm : CallerMemory} {m : MemoryState}
    {ptr : PtrVal} {id side to : ScalarVal} {nodes limit : Nat}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    (hPtrW : ptr.width = .isize)
    (hIdW : id.width = .i32) (hIdS : id.signed = false) (hIdWf : id.wf = true)
    (hSideW : side.width = .isize) (hSideS : side.signed = false) (hSideWf : side.wf = true)
    (hToW : to.width = .i32) (hToS : to.signed = false) (hToWf : to.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hIdLt : id.bits.toNat < nodes) (hSideLt : side.bits.toNat < 2) (hToLt : to.bits.toNat < nodes) :
    ∃ (m' : MemoryState) (retLocals : List LocalSlot),
      Trusted.MirSemantics.getElem? retLocals 0 = some (.immediate (some .unit)) ∧
      deallocateFrameLocalsV2 m' retLocals = .ok m' ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Spec.NarrowArenaInv ⟨m'.allocations⟩ ptr nodes limit ∧
      ArenaLinkUpdated m.allocations m'.allocations ptr id.bits.toNat side.bits.toNat 1 to.bits.toNat ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2
          ({ frameV2 4 0 0 (initLocalsLoop Captured.body_4
              [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] 0 Captured.body_4.locals) with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2
          ({ frameV2 4 1 7 retLocals with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m') := by
  have hInvCopy := hInv
  rcases hInv with ⟨_, hNodes, _, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, hMut, _, _, _, _, _⟩
    have hToLt65 : to.bits.toNat < 65536 := by unfold Spec.narrowNodes at hNodes; omega
    let high1 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 1⟩
    let to16 : ScalarVal := ⟨.i16, false, to.bits⟩
    have hTo16Wf : to16.wf = true := by
      show (truncateBits .i16 to.bits == to.bits) = true
      have hT : truncateBits .i16 to.bits = to.bits := by
        have hEq := truncateBits_ofNat_of_lt .i16 (n := to.bits.toNat) (by
          show to.bits.toNat < intWidthModulus .i16; exact hToLt65)
        rw [bv128_ofNat_toNat] at hEq; exact hEq
      rw [hT]; exact beq_self_eq_true _
    have hCast16 : evalIntToIntCast (.scalar to) (.int .i16 false) = .ok (.scalar to16) := by
      cases to with | mk tw ts tb =>
      dsimp only at hToW hToS hToWf hToLt65; subst hToW; subst hToS
      exact evalIntToIntCast_u32_to_u16 hToWf hToLt65
    have hChkTo16 : checkValV2 (.scalar to16) (.int .i16 false) = true :=
      checkValV2_scalar_ok rfl rfl hTo16Wf
    rcases arena_store_u16_preserves hInvCopy hIdLt hSideLt (by decide : 1 < 2)
        rfl rfl hTo16Wf hToLt with ⟨aid', m', hAid', hStore, hAllocIds, hInv', hUp⟩
    have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
    subst aid'
    let pHalf : PtrVal :=
      { ptr with
        offsetBytes := UInt64.ofNat
          (ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 1) }
    have hPHalfOff : pHalf.offsetBytes.toNat =
        ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * side.bits.toNat + 2 * 1 :=
      toNat_uint64_ofNat_lt (by omega)
    have hStoreP : storeIndirectV2 m (.int .i16 false) ⟨aid, pHalf.offsetBytes.toNat⟩ (.scalar to16) = .ok m' := by
      rw [hPHalfOff]; exact hStore
    have hChkArena := checkValV2_arena hPtrW
    have hChkId := checkValV2_scalar_ok hIdW hIdS hIdWf
    have hChkSide := checkValV2_scalar_ok hSideW hSideS hSideWf
    have hChkTo := checkValV2_scalar_ok hToW hToS hToWf
    have hChkArgsHalf : checkArgsMatchV2
        [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high1]
        ((Captured.body_0.locals.drop 1).take Captured.body_0.argumentCount) = true := by
      change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))) = true
      rw [hChkArena, hChkId, hChkSide, checkValV2_isize_1]; rfl
    rcases half_exec (entryId := entryId) (callers := _) (cm := cm) (m := m)
        (high := high1) (retDst? := some ⟨6, []⟩) (retTarget? := some 1)
        hPtrW hIdW hIdS hIdWf hSideW hSideS hSideWf rfl rfl isize_const_wf_1
        hBound64 hInvCopy hIdLt hSideLt (by decide) with ⟨halfRetLoc, hHalfRetSlot, hHalfDealloc, hHalfTrace⟩
    refine ⟨m',
      [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
       .immediate (some (.scalar id)), .immediate (some (.scalar side)),
       .immediate (some (.scalar to)), .dead, .dead, .dead, .dead, .dead],
      rfl, rfl, hAllocIds, hInv', hUp, ?_⟩
    have hInitLoc : initLocalsLoop Captured.body_4
        [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar to] 0 Captured.body_4.locals =
        [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
         .immediate (some (.scalar id)), .immediate (some (.scalar side)),
         .immediate (some (.scalar to)), .dead, .dead, .dead, .dead, .dead] := rfl
    rw [hInitLoc]
    s_live; s_copy hChkTo
    s_live; s_live; s_copy hChkArena
    s_live; s_copy hChkId
    s_live; s_copy hChkSide
    apply step_call_exec (callee := 0) (calleeBody := Captured.body_0) (endBlk := 2) (endStmt := 2)
      (retVal := .ptr pHalf)
      (vals := [.tuple [.ptr ptr], .scalar id, .scalar side, .scalar high1])
      (calleeEndLocals := halfRetLoc)
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · exact bodyCallAdmitted_0
    · rfl
    · rfl
    · dsimp only [high1]; rw [← truncateBits_isize_1]; rfl
    · rfl
    · rfl
    · exact hChkArgsHalf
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
        (by rw [safetyPre_body_0]; exact ⟨nodes, limit, hInvCopy, hIdLt, hSideLt, by decide⟩)
    · exact hHalfTrace
    · rfl
    · rfl
    · rfl
    · rfl
    · rfl
    · exact hHalfRetSlot
    · exact hHalfDealloc
    · rfl
    · rfl
    · rfl
    · exact checkValV2_ptr_mut_u16 hPtrW
    · rfl
    · rfl
    s_dead; s_dead; s_dead
    apply step_deref_store (lay := ⟨2, 1⟩) (pv := pHalf) (aid := aid) (a := a)
      rfl rfl rfl rfl rfl rfl rfl
      (evalRvalueV2_cast_move rfl rfl rfl hCast16)
      hChkTo16 hAid hFind hLive hMut hStoreP rfl
    s_dead; s_dead; s_copy rfl
    exact .refl _

theorem width_exec {entryId : DefId} {callers : List FrameState}
    {cm : CallerMemory} {m : MemoryState}
    {ptr : PtrVal} {id : ScalarVal} {nodes limit : Nat}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    (hPtrW : ptr.width = .isize)
    (hIdW : id.width = .i32) (hIdS : id.signed = false) (hIdWf : id.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hIdLt : id.bits.toNat < nodes) :
    ∃ (sv : ScalarVal) (retLocals : List LocalSlot),
      sv.width = .i32 ∧ sv.signed = false ∧ sv.wf = true ∧
      sv.bits.toNat = Spec.arenaReadWidth m.allocations ptr id.bits.toNat ∧
      Trusted.MirSemantics.getElem? retLocals 0 = some (.immediate (some (.scalar sv))) ∧
      deallocateFrameLocalsV2 m retLocals = .ok m ∧
      checkValV2 (.scalar sv) (.int .i32 false) = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2
          ({ frameV2 5 0 0 (initLocalsLoop Captured.body_5
              [.tuple [.ptr ptr], .scalar id] 0 Captured.body_5.locals) with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2
          ({ frameV2 5 1 4 retLocals with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m) := by
  have hInvCopy := hInv
  rcases hInv with ⟨_, hNodes, _, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, _, hBnd, _, _, _, _⟩
    have hLenGe : ptr.offsetBytes.toNat + 16 * nodes ≤ a.bytes.length := Nat.le_of_ble_eq_true hBnd
    have hIdLt65 : id.bits.toNat < 65536 := by unfold Spec.narrowNodes at hNodes; omega
    rcases eval_arena_idx (lane := 2) hIdW hIdS hIdWf hIdLt65 (by decide) with
      ⟨hCast, hMul, hAdd, hChkU, hChkM, hChkS, hSumNat⟩
    let sum : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (id.bits.toNat * 4 + 2)⟩
    let pW : PtrVal := { ptr with offsetBytes := UInt64.ofNat (ptr.offsetBytes.toNat + sum.bits.toNat * 4) }
    have hPWOff : pW.offsetBytes.toNat = ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * 2 := by
      dsimp only [pW]; rw [hSumNat]
      have hEq := toNat_uint64_ofNat_lt (n := ptr.offsetBytes.toNat + (id.bits.toNat * 4 + 2) * 4) (by omega)
      omega
    rcases arena_load_u32_ok (lane := 2) hInvCopy hIdLt (.inl rfl) with
      ⟨aid', sv, hAid', hSvW, hSvS, hSvWf, _, hSvRd, hLoad, hChkSv⟩
    have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
    subst aid'
    have hLoadP : loadIndirectV2 m (.int .i32 false) ⟨aid, pW.offsetBytes.toNat⟩ = .ok (some (.scalar sv)) := by
      rw [hPWOff]; exact hLoad
    have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
    refine ⟨sv,
      [.immediate (some (.scalar sv)), .immediate (some (.tuple [.ptr ptr])),
       .immediate (some (.scalar id)), .dead, .dead, .dead, .dead, .dead, .dead],
      hSvW, hSvS, hSvWf, hSvRd, rfl, rfl, hChkSv, ?_⟩
    have hInitLoc : initLocalsLoop Captured.body_5
        [.tuple [.ptr ptr], .scalar id] 0 Captured.body_5.locals =
        [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar id)),
         .dead, .dead, .dead, .dead, .dead, .dead] := rfl
    rw [hInitLoc]
    s_live; s_live
    s_copy (checkValV2_ptr_mut_u32 hPtrW)
    s_live; s_live; s_live; s_live
    s_copy (checkValV2_scalar_ok hIdW hIdS hIdWf)
    s_cast hCast, hChkU
    s_dead
    s_binop hMul, hChkM
    s_dead
    s_binop hAdd, hChkS
    s_dead
    s_core (execCoreCall_ptrAdd_ok (w := .i32) (lay := ⟨4, 2⟩) rfl hAid hFind hLive
        (by dsimp only; rw [hSumNat, hIsizeMax]; omega)
        (by dsimp only; rw [hSumNat]; omega)), (checkValV2_ptr_mut_u32 hPtrW)
    s_dead; s_dead
    s_dload hAid, hLoadP, hChkSv
    s_dead
    exact .refl _

theorem word_exec {entryId : DefId} {callers : List FrameState}
    {cm : CallerMemory} {m : MemoryState}
    {ptr : PtrVal} {id : ScalarVal} {nodes limit : Nat}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    (hPtrW : ptr.width = .isize)
    (hIdW : id.width = .i32) (hIdS : id.signed = false) (hIdWf : id.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hIdLt : id.bits.toNat < nodes) :
    ∃ (sv : ScalarVal) (retLocals : List LocalSlot),
      sv.width = .i32 ∧ sv.signed = false ∧ sv.wf = true ∧
      Nat.mod sv.bits.toNat Spec.flatSpace ≤ limit ∧
      sv.bits.toNat = Spec.arenaReadWord m.allocations ptr id.bits.toNat ∧
      Trusted.MirSemantics.getElem? retLocals 0 = some (.immediate (some (.scalar sv))) ∧
      deallocateFrameLocalsV2 m retLocals = .ok m ∧
      checkValV2 (.scalar sv) (.int .i32 false) = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2
          ({ frameV2 7 0 0 (initLocalsLoop Captured.body_7
              [.tuple [.ptr ptr], .scalar id] 0 Captured.body_7.locals) with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2
          ({ frameV2 7 1 4 retLocals with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m) := by
  have hInvCopy := hInv
  rcases hInv with ⟨_, hNodes, _, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, _, hBnd, _, _, _, _⟩
    have hLenGe : ptr.offsetBytes.toNat + 16 * nodes ≤ a.bytes.length := Nat.le_of_ble_eq_true hBnd
    have hIdLt65 : id.bits.toNat < 65536 := by unfold Spec.narrowNodes at hNodes; omega
    rcases eval_arena_idx (lane := 3) hIdW hIdS hIdWf hIdLt65 (by decide) with
      ⟨hCast, hMul, hAdd, hChkU, hChkM, hChkS, hSumNat⟩
    let sum : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (id.bits.toNat * 4 + 3)⟩
    let pW : PtrVal := { ptr with offsetBytes := UInt64.ofNat (ptr.offsetBytes.toNat + sum.bits.toNat * 4) }
    have hPWOff : pW.offsetBytes.toNat = ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * 3 := by
      dsimp only [pW]; rw [hSumNat]
      have hEq := toNat_uint64_ofNat_lt (n := ptr.offsetBytes.toNat + (id.bits.toNat * 4 + 3) * 4) (by omega)
      omega
    rcases arena_load_u32_ok (lane := 3) hInvCopy hIdLt (.inr rfl) with
      ⟨aid', sv, hAid', hSvW, hSvS, hSvWf, hModLe, hSvRd, hLoad, hChkSv⟩
    have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
    subst aid'
    have hLoadP : loadIndirectV2 m (.int .i32 false) ⟨aid, pW.offsetBytes.toNat⟩ = .ok (some (.scalar sv)) := by
      rw [hPWOff]; exact hLoad
    have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
    refine ⟨sv,
      [.immediate (some (.scalar sv)), .immediate (some (.tuple [.ptr ptr])),
       .immediate (some (.scalar id)), .dead, .dead, .dead, .dead, .dead, .dead],
      hSvW, hSvS, hSvWf, hModLe rfl, hSvRd, rfl, rfl, hChkSv, ?_⟩
    have hInitLoc : initLocalsLoop Captured.body_7
        [.tuple [.ptr ptr], .scalar id] 0 Captured.body_7.locals =
        [.immediate none, .immediate (some (.tuple [.ptr ptr])), .immediate (some (.scalar id)),
         .dead, .dead, .dead, .dead, .dead, .dead] := rfl
    rw [hInitLoc]
    s_live; s_live
    s_copy (checkValV2_ptr_mut_u32 hPtrW)
    s_live; s_live; s_live; s_live
    s_copy (checkValV2_scalar_ok hIdW hIdS hIdWf)
    s_cast hCast, hChkU
    s_dead
    s_binop hMul, hChkM
    s_dead
    s_binop hAdd, hChkS
    s_dead
    s_core (execCoreCall_ptrAdd_ok (w := .i32) (lay := ⟨4, 2⟩) rfl hAid hFind hLive
        (by dsimp only; rw [hSumNat, hIsizeMax]; omega)
        (by dsimp only; rw [hSumNat]; omega)), (checkValV2_ptr_mut_u32 hPtrW)
    s_dead; s_dead
    s_dload hAid, hLoadP, hChkSv
    s_dead
    exact .refl _

theorem set_word_exec {entryId : DefId} {callers : List FrameState}
    {cm : CallerMemory} {m : MemoryState}
    {ptr : PtrVal} {id w : ScalarVal} {nodes limit : Nat}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    (hPtrW : ptr.width = .isize)
    (hIdW : id.width = .i32) (hIdS : id.signed = false) (hIdWf : id.wf = true)
    (hWW : w.width = .i32) (hWS : w.signed = false) (hWWf : w.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hIdLt : id.bits.toNat < nodes)
    (hWMod : Nat.mod w.bits.toNat Spec.flatSpace ≤ limit) :
    ∃ (m' : MemoryState) (retLocals : List LocalSlot),
      Trusted.MirSemantics.getElem? retLocals 0 = some (.immediate (some .unit)) ∧
      deallocateFrameLocalsV2 m' retLocals = .ok m' ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Spec.NarrowArenaInv ⟨m'.allocations⟩ ptr nodes limit ∧
      ArenaU32Updated m.allocations m'.allocations ptr id.bits.toNat 3 w.bits.toNat ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2
          ({ frameV2 8 0 0 (initLocalsLoop Captured.body_8
              [.tuple [.ptr ptr], .scalar id, .scalar w] 0 Captured.body_8.locals) with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2
          ({ frameV2 8 1 6 retLocals with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m') := by
  have hInvCopy := hInv
  rcases hInv with ⟨_, hNodes, _, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, hMut, hBnd, _, _, _, _⟩
    have hLenGe : ptr.offsetBytes.toNat + 16 * nodes ≤ a.bytes.length := Nat.le_of_ble_eq_true hBnd
    have hIdLt65 : id.bits.toNat < 65536 := by unfold Spec.narrowNodes at hNodes; omega
    rcases eval_arena_idx (lane := 3) hIdW hIdS hIdWf hIdLt65 (by decide) with
      ⟨hCast, hMul, hAdd, hChkU, hChkM, hChkS, hSumNat⟩
    let sum : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 (id.bits.toNat * 4 + 3)⟩
    let pW : PtrVal := { ptr with offsetBytes := UInt64.ofNat (ptr.offsetBytes.toNat + sum.bits.toNat * 4) }
    have hPWOff : pW.offsetBytes.toNat = ptr.offsetBytes.toNat + 16 * id.bits.toNat + 4 * 3 := by
      dsimp only [pW]; rw [hSumNat]
      have hEq := toNat_uint64_ofNat_lt (n := ptr.offsetBytes.toNat + (id.bits.toNat * 4 + 3) * 4) (by omega)
      omega
    rcases arena_store_u32_preserves (lane := 3) hInvCopy hIdLt (.inr rfl)
        hWW hWS hWWf (fun _ => hWMod) with ⟨aid', m', hAid', hStore, hAllocIds, hInv', hUp⟩
    have hAidEq : aid' = aid := by rw [hAid] at hAid'; injection hAid' with h; exact h.symm
    subst aid'
    have hStoreP : storeIndirectV2 m (.int .i32 false) ⟨aid, pW.offsetBytes.toNat⟩ (.scalar w) = .ok m' := by
      rw [hPWOff]; exact hStore
    have hIsizeMax : isizeMaxBytes = 9223372036854775808 := rfl
    refine ⟨m',
      [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
       .immediate (some (.scalar id)), .immediate (some (.scalar w)),
       .dead, .dead, .dead, .dead, .dead, .dead, .dead],
      rfl, rfl, hAllocIds, hInv', hUp, ?_⟩
    have hInitLoc : initLocalsLoop Captured.body_8
        [.tuple [.ptr ptr], .scalar id, .scalar w] 0 Captured.body_8.locals =
        [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
         .immediate (some (.scalar id)), .immediate (some (.scalar w)),
         .dead, .dead, .dead, .dead, .dead, .dead, .dead] := rfl
    rw [hInitLoc]
    s_live; s_copy (checkValV2_scalar_ok hWW hWS hWWf)
    s_live; s_live; s_copy (checkValV2_ptr_mut_u32 hPtrW)
    s_live; s_live; s_live; s_live
    s_copy (checkValV2_scalar_ok hIdW hIdS hIdWf)
    s_cast hCast, hChkU
    s_dead
    s_binop hMul, hChkM
    s_dead
    s_binop hAdd, hChkS
    s_dead
    s_core (execCoreCall_ptrAdd_ok (w := .i32) (lay := ⟨4, 2⟩) rfl hAid hFind hLive
        (by dsimp only; rw [hSumNat, hIsizeMax]; omega)
        (by dsimp only; rw [hSumNat]; omega)), (checkValV2_ptr_mut_u32 hPtrW)
    s_dead; s_dead
    apply step_deref_store (lay := ⟨4, 2⟩) (pv := pW) (aid := aid) (a := a)
      rfl rfl rfl rfl rfl rfl rfl rfl
      (checkValV2_scalar_ok hWW hWS hWWf) hAid hFind hLive hMut hStoreP rfl
    s_dead; s_dead; s_copy rfl
    exact .refl _

theorem inline_join_exec {entryId : DefId} {callers : List FrameState}
    {cm : CallerMemory} {m : MemoryState}
    {v : PtrVal} {stop wx wy : ScalarVal} {len limit : Nat}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    (hVW : v.width = .isize)
    (hStopW : stop.width = .isize) (hStopS : stop.signed = false) (hStopWf : stop.wf = true)
    (hWxW : wx.width = .i32) (hWxS : wx.signed = false) (hWxWf : wx.wf = true)
    (hWyW : wy.width = .i32) (hWyS : wy.signed = false) (hWyWf : wy.wf = true)
    (hBound64 : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hLimLt : limit < Spec.flatSpace)
    (hInv : Spec.TapeInv ⟨m.allocations⟩ v len limit stop.bits.toNat)
    (hMx : wx.bits.toNat / Spec.flatSpace ≤ Spec.inlineLimit)
    (hMy : wy.bits.toNat / Spec.flatSpace ≤ Spec.inlineLimit)
    (hEndLe : stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace ≤ limit)
    (hPxLe : wx.bits.toNat % Spec.flatSpace ≤ limit)
    (hPyLe : wy.bits.toNat % Spec.flatSpace ≤ limit) :
    ∃ (wordSv endSv : ScalarVal) (m2 : MemoryState) (retLocals : List LocalSlot),
      wordSv.width = .i32 ∧ wordSv.signed = false ∧ wordSv.wf = true ∧
      endSv.width = .isize ∧ endSv.signed = false ∧ endSv.wf = true ∧
      stop.bits.toNat ≤ endSv.bits.toNat ∧
      endSv.bits.toNat =
        stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace ∧
      Spec.TapeInv ⟨m2.allocations⟩ v len limit endSv.bits.toNat ∧
      Spec.WordInTape m2.allocations v limit endSv.bits.toNat wordSv.bits.toNat ∧
      Spec.TapeOnlyAfterStop m.allocations m2.allocations v stop.bits.toNat ∧
      (wx.bits.toNat ≠ 0 → wy.bits.toNat ≠ 0 →
        Spec.decodeTapeWord m2.allocations v wordSv.bits.toNat =
          Spec.decodeTapeWord m.allocations v wx.bits.toNat ++
          Spec.decodeTapeWord m.allocations v wy.bits.toNat) ∧
      (∀ alloc, alloc ∈ m2.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Trusted.MirSemantics.getElem? retLocals 0 =
        some (.immediate (some (.tuple [.scalar wordSv, .scalar endSv]))) ∧
      deallocateFrameLocalsV2 m2 retLocals = .ok m2 ∧
      checkValV2 (.tuple [.scalar wordSv, .scalar endSv]) Captured.ty_1 = true ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2
          ({ frameV2 9 0 0 (initLocalsLoop Captured.body_9
              [.ptr v, .scalar stop, .scalar wx, .scalar wy] 0 Captured.body_9.locals) with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2
          ({ frameV2 9 8 40 retLocals with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m2) := by
  have hInvCopy := hInv
  rcases hInv with ⟨hLim, hStopLe, hLen, hRest⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, _, hBnd, _, _⟩
    have hLenGe : v.offsetBytes.toNat + len ≤ a.bytes.length := Nat.le_of_ble_eq_true hBnd
    have hT0 := inline_join_bb0 (entryId := entryId) (callers := callers)
      (retDst? := retDst?) (retTarget? := retTarget?) (cm := cm)
      hVW hStopW hStopS hStopWf hWxW hWxS hWxWf hWyW hWyS hWyWf
      hAid hFind hLive hLenGe hLim hLen hMx hMy hEndLe hPxLe hPyLe
    rcases inline_join_bb1_bb7 (entryId := entryId) (callers := callers)
      (retDst? := retDst?) (retTarget? := retTarget?) (cm := cm) (m := m)
      hVW hStopW hStopS hStopWf hBound64 hInvCopy hMx hMy hEndLe hPxLe hPyLe with
      ⟨m2, arrX, arrY, vStopMx, hIds2, hInv2, hFr12, hConcat, hT17⟩
    rcases inline_join_bb8 (entryId := entryId) (callers := callers)
      (retDst? := retDst?) (retTarget? := retTarget?) (cm := cm) (m2 := m2) (v := v)
      (arrX := arrX) (arrY := arrY) (vStopMx := vStopMx)
      hStopW hStopS hStopWf hLim hStopLe hMx hMy hEndLe with ⟨_, _, hT8⟩
    let endNat := stop.bits.toNat + wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace
    let mnNat := wx.bits.toNat / Spec.flatSpace + wy.bits.toNat / Spec.flatSpace
    let endSv : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 endNat⟩
    let wordSv : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 ((mnNat * Spec.flatSpace) ||| stop.bits.toNat)⟩
    have hPow64 : Nat.pow 2 64 = 18446744073709551616 := rfl
    have hPow32 : Nat.pow 2 32 = 4294967296 := rfl
    have hFS : Spec.flatSpace = 524288 := rfl
    have hIL : Spec.inlineLimit = 16 := rfl
    have hFE : Spec.flatEsc = 8191 := rfl
    have hEndEq : endSv.bits.toNat = endNat :=
      toNat_bitvec128_of_lt64 (by dsimp only [endNat]; rw [hPow64]; rw [hFS] at hLimLt; omega)
    have hEndWf : endSv.wf = true :=
      scalar_wf_ofNat_lt (w := .isize) (by change endNat < Nat.pow 2 64; dsimp only [endNat]; rw [hPow64]; rw [hFS] at hLimLt; omega)
    have hStopLtFS : stop.bits.toNat < Spec.flatSpace := by omega
    have hPackEq : ((mnNat * Spec.flatSpace) ||| stop.bits.toNat) = mnNat * Spec.flatSpace + stop.bits.toNat :=
      nat_or_mul_flatSpace hStopLtFS
    have hWordLt32 : ((mnNat * Spec.flatSpace) ||| stop.bits.toNat) < Nat.pow 2 32 := by
      rw [hPackEq]; dsimp only [mnNat]; rw [hPow32, hFS]; rw [hFS, hIL] at hMx hMy; rw [hFS] at hStopLtFS; omega
    have hWordEq : wordSv.bits.toNat = ((mnNat * Spec.flatSpace) ||| stop.bits.toNat) :=
      toNat_bitvec128_of_lt64 (by rw [hPow64]; rw [hPow32] at hWordLt32; omega)
    have hWordWf : wordSv.wf = true :=
      scalar_wf_ofNat_lt (w := .i32) (by change _ < Nat.pow 2 32; exact hWordLt32)
    have hWordIn : Spec.WordInTape m2.allocations v limit endSv.bits.toNat wordSv.bits.toNat := by
      rw [hWordEq, hEndEq]
      exact wordInTape_of_pack_inline hStopLtFS hStopLe
        (by dsimp only [mnNat]; rw [hFE]; rw [hIL] at hMx hMy; omega)
        (by dsimp only [endNat, mnNat]; omega)
    have hDecEq : wx.bits.toNat ≠ 0 → wy.bits.toNat ≠ 0 →
        Spec.decodeTapeWord m2.allocations v wordSv.bits.toNat =
          Spec.decodeTapeWord m.allocations v wx.bits.toNat ++
          Spec.decodeTapeWord m.allocations v wy.bits.toNat := by
      intro hWxNe hWyNe
      have hMxLt : wx.bits.toNat / Spec.flatSpace < Spec.flatEsc := by rw [hFE]; rw [hIL] at hMx; omega
      have hMyLt : wy.bits.toNat / Spec.flatSpace < Spec.flatEsc := by rw [hFE]; rw [hIL] at hMy; omega
      have hMnLt : mnNat < Spec.flatEsc := by dsimp only [mnNat]; rw [hFE]; rw [hIL] at hMx hMy; omega
      have hDecWx : Spec.decodeTapeWord m.allocations v wx.bits.toNat =
          Spec.readTapeSlice m.allocations v (wx.bits.toNat % Spec.flatSpace) (wx.bits.toNat / Spec.flatSpace) := by
        unfold Spec.decodeTapeWord
        simp only [hWxNe, ↓reduceIte]
        have h1 : Nat.div wx.bits.toNat Spec.flatSpace < Spec.flatEsc := hMxLt
        simp only [h1, ↓reduceIte]; rfl
      have hDecWy : Spec.decodeTapeWord m.allocations v wy.bits.toNat =
          Spec.readTapeSlice m.allocations v (wy.bits.toNat % Spec.flatSpace) (wy.bits.toNat / Spec.flatSpace) := by
        unfold Spec.decodeTapeWord
        simp only [hWyNe, ↓reduceIte]
        have h1 : Nat.div wy.bits.toNat Spec.flatSpace < Spec.flatEsc := hMyLt
        simp only [h1, ↓reduceIte]; rfl
      rw [hDecWx, hDecWy, ← hConcat]
      unfold Spec.decodeTapeWord
      split
      · rename_i hW0
        rw [hWordEq, hPackEq] at hW0
        have hMn0 : mnNat = 0 :=
          (Nat.mul_eq_zero.mp (Nat.add_eq_zero_iff.mp hW0).1).resolve_right (by rw [hFS]; intro h; cases h)
        dsimp only [mnNat] at hMn0; rw [hMn0]
        unfold Spec.readTapeSlice; cases v.allocId with | none => rfl | some aid' => dsimp only; cases findAllocation aid' m2.allocations with | none => rfl | some a' => rfl
      · dsimp only
        have ⟨hDiv, hMod⟩ := packed_word_div_mod (hdr := mnNat) hStopLtFS
        rw [hWordEq, hDiv, hMod, ite_eq_left hMnLt]
    have hChkTuple : checkValV2 (.tuple [.scalar wordSv, .scalar endSv]) Captured.ty_1 = true :=
      checkValV2_ty1 (checkValV2_scalar_ok rfl rfl hWordWf) (checkValV2_scalar_ok rfl rfl hEndWf)
    refine ⟨wordSv, endSv, m2, _, rfl, rfl, hWordWf, rfl, rfl, hEndWf,
      by rw [hEndEq]; dsimp only [endNat]; exact Nat.le_trans (Nat.le_add_right _ _) (Nat.le_add_right _ _),
      hEndEq, by rw [hEndEq]; exact hInv2,
      hWordIn, hFr12, hDecEq, hIds2, rfl, rfl, hChkTuple, (hT0.trans hT17).trans hT8⟩

theorem flush_exit_exec {entryId : DefId} {callers : List FrameState}
    {cm : CallerMemory} {m : MemoryState}
    {ptr : PtrVal} {x y wx wy : ScalarVal} {nodes limit : Nat}
    {retDst? : Option Place} {retTarget? : Option BasicBlockId}
    (hPtrW : ptr.width = .isize)
    (hXW : x.width = .i32) (hXS : x.signed = false) (hXWf : x.wf = true)
    (hYW : y.width = .i32) (hYS : y.signed = false) (hYWf : y.wf = true)
    (hWxW : wx.width = .i32) (hWxS : wx.signed = false) (hWxWf : wx.wf = true)
    (hWyW : wy.width = .i32) (hWyS : wy.signed = false) (hWyWf : wy.wf = true)
    (hBound64 : ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hXLt : x.bits.toNat < nodes) (hYLt : y.bits.toNat < nodes) :
    ∃ (m' : MemoryState) (retLocals : List LocalSlot),
      Trusted.MirSemantics.getElem? retLocals 0 = some (.immediate (some .unit)) ∧
      deallocateFrameLocalsV2 m' retLocals = .ok m' ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Spec.NarrowArenaInv ⟨m'.allocations⟩ ptr nodes limit ∧
      (∀ aid, some aid ≠ ptr.allocId → findAllocation aid m'.allocations = findAllocation aid m.allocations) ∧
      (∀ id, id < nodes → Spec.arenaReadWord m'.allocations ptr id = Spec.arenaReadWord m.allocations ptr id) ∧
      Spec.arenaReadLink m'.allocations ptr 0 0 0 = x.bits.toNat ∧
      Spec.arenaReadLink m'.allocations ptr 0 1 0 = y.bits.toNat ∧
      (∀ id side high, 1 ≤ id → id < nodes → side < 2 → high < 2 →
        Spec.arenaReadLink m'.allocations ptr id side high = Spec.arenaReadLink m.allocations ptr id side high) ∧
      (∀ id, 1 ≤ id → id < nodes →
        Spec.arenaReadWidth m'.allocations ptr id =
          if id = y.bits.toNat then wy.bits.toNat
          else if id = x.bits.toNat then wx.bits.toNat
          else Spec.arenaReadWidth m.allocations ptr id) ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2
          ({ frameV2 10 0 0 (initLocalsLoop Captured.body_10
              [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar wx, .scalar wy] 0 Captured.body_10.locals) with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2
          ({ frameV2 10 10 1 retLocals with
             retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m') := by
  have hInvM := hInv
  rcases hInv with ⟨hPos, _, _, _⟩
  have hChkArena := checkValV2_arena hPtrW
  have hChkX := checkValV2_scalar_ok hXW hXS hXWf
  have hChkY := checkValV2_scalar_ok hYW hYS hYWf
  have hChkWx := checkValV2_scalar_ok hWxW hWxS hWxWf
  let z32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 0⟩
  let s0 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 0⟩
  let s1 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 1⟩
  have hZLt : z32.bits.toNat < nodes := by rw [show z32.bits.toNat = 0 from rfl]; omega
  have hChkArgsSP0 : checkArgsMatchV2
      [.tuple [.ptr ptr], .scalar z32, .scalar s0, .scalar x]
      ((Captured.body_3.locals.drop 1).take Captured.body_3.argumentCount) = true := by
    change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))) = true
    rw [hChkArena, checkValV2_u32_0, checkValV2_isize_0, hChkX]; rfl
  have hChkArgsSP1 : checkArgsMatchV2
      [.tuple [.ptr ptr], .scalar z32, .scalar s1, .scalar y]
      ((Captured.body_3.locals.drop 1).take Captured.body_3.argumentCount) = true := by
    change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))) = true
    rw [hChkArena, checkValV2_u32_0, checkValV2_isize_1, hChkY]; rfl
  rcases set_prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m)
      (id := z32) (side := s0) (to := x) (retDst? := some ⟨6, []⟩) (retTarget? := some 1)
      hPtrW rfl rfl u32_const_wf_0 rfl rfl isize_const_wf_0 hXW hXS hXWf
      hBound64 hInvM hZLt (by decide) hXLt with ⟨m1, sp0Loc, hSp0Slot, hSp0Dealloc, hIds1, hInv1, hUp1, hSp0Tr⟩
  rcases set_prev_exec (entryId := entryId) (callers := _) (cm := cm) (m := m1)
      (id := z32) (side := s1) (to := y) (retDst? := some ⟨9, []⟩) (retTarget? := some 2)
      hPtrW rfl rfl u32_const_wf_0 rfl rfl isize_const_wf_1 hYW hYS hYWf
      hBound64 hInv1 hZLt (by decide) hYLt with ⟨m2, sp1Loc, hSp1Slot, hSp1Dealloc, hIds2, hInv2, hUp2, hSp1Tr⟩
  have hIds12 := allocIds_trans hIds1 hIds2
  have hOth12 : ∀ aid, some aid ≠ ptr.allocId → findAllocation aid m2.allocations = findAllocation aid m.allocations :=
    fun aid hNe => (hUp2.1 aid hNe).trans (hUp1.1 aid hNe)
  have hWord12 : ∀ id, id < nodes → Spec.arenaReadWord m2.allocations ptr id = Spec.arenaReadWord m.allocations ptr id :=
    fun id _ => (hUp2.2.2 id).2.trans (hUp1.2.2 id).2
  have hLink00 : Spec.arenaReadLink m2.allocations ptr 0 0 0 = x.bits.toNat := by
    have h2 := hUp2.2.1 0 0 0 (by decide) (by decide)
    change Spec.arenaReadLink m2.allocations ptr 0 0 0 = _ at h2
    simp only [show s1.bits.toNat = 1 from rfl, show (0 : Nat) ≠ 1 by decide, and_false, false_and, ↓reduceIte] at h2
    have h1 := hUp1.2.1 0 0 0 (by decide) (by decide)
    change Spec.arenaReadLink m1.allocations ptr 0 0 0 = _ at h1
    simp only [show z32.bits.toNat = 0 from rfl, show s0.bits.toNat = 0 from rfl, and_self, ↓reduceIte] at h1
    exact h2.trans h1
  have hLink01 : Spec.arenaReadLink m2.allocations ptr 0 1 0 = y.bits.toNat := by
    have h2 := hUp2.2.1 0 1 0 (by decide) (by decide)
    change Spec.arenaReadLink m2.allocations ptr 0 1 0 = _ at h2
    simp only [show z32.bits.toNat = 0 from rfl, show s1.bits.toNat = 1 from rfl, and_self, ↓reduceIte] at h2
    exact h2
  have hLinks12 : ∀ id side high, 1 ≤ id → id < nodes → side < 2 → high < 2 →
      Spec.arenaReadLink m2.allocations ptr id side high = Spec.arenaReadLink m.allocations ptr id side high := by
    intro id side high hGe1 _ hSide hHigh
    have h2 := hUp2.2.1 id side high hSide hHigh
    have h1 := hUp1.2.1 id side high hSide hHigh
    have hNe : id ≠ z32.bits.toNat := by rw [show z32.bits.toNat = 0 from rfl]; omega
    simp only [hNe, false_and, ↓reduceIte] at h2 h1
    exact h2.trans h1
  have hWidths12 : ∀ id, 1 ≤ id → id < nodes →
      Spec.arenaReadWidth m2.allocations ptr id = Spec.arenaReadWidth m.allocations ptr id :=
    fun id _ _ => (hUp2.2.2 id).1.trans (hUp1.2.2 id).1
  have hNeX : evalBinOp .ne (.scalar x) (.scalar ⟨.i32, false, BitVec.ofNat 128 0⟩) =
      .ok (.bool (x.bits.toNat != 0)) := by
    cases x with | mk w s b =>
    dsimp only at hXW hXS hXWf; subst hXW; subst hXS
    exact evalBinOp_u32_ne_zero hXWf
  have hInitLoc : initLocalsLoop Captured.body_10
      [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar wx, .scalar wy] 0 Captured.body_10.locals =
      [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
       .immediate (some (.scalar x)), .immediate (some (.scalar y)),
       .immediate (some (.scalar wx)), .immediate (some (.scalar wy)),
       .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead,
       .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead] := rfl
  have hPre6 : ∃ m3 : MemoryState,
      (∀ alloc, alloc ∈ m3.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Spec.NarrowArenaInv ⟨m3.allocations⟩ ptr nodes limit ∧
      (∀ aid, some aid ≠ ptr.allocId → findAllocation aid m3.allocations = findAllocation aid m.allocations) ∧
      (∀ id, id < nodes → Spec.arenaReadWord m3.allocations ptr id = Spec.arenaReadWord m.allocations ptr id) ∧
      Spec.arenaReadLink m3.allocations ptr 0 0 0 = x.bits.toNat ∧
      Spec.arenaReadLink m3.allocations ptr 0 1 0 = y.bits.toNat ∧
      (∀ id side high, 1 ≤ id → id < nodes → side < 2 → high < 2 →
        Spec.arenaReadLink m3.allocations ptr id side high = Spec.arenaReadLink m.allocations ptr id side high) ∧
      (∀ id, 1 ≤ id → id < nodes →
        Spec.arenaReadWidth m3.allocations ptr id =
          if id = x.bits.toNat then wx.bits.toNat else Spec.arenaReadWidth m.allocations ptr id) ∧
      SafeTraceTo (prog entryId) Spec.safetyPre
        (stackStateV2 ({ frameV2 10 0 0 (initLocalsLoop Captured.body_10
          [.tuple [.ptr ptr], .scalar x, .scalar y, .scalar wx, .scalar wy] 0 Captured.body_10.locals)
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m)
        (stackStateV2 ({ frameV2 10 6 0
          [.immediate (some .unit), .immediate (some (.tuple [.ptr ptr])),
           .immediate (some (.scalar x)), .immediate (some (.scalar y)),
           .immediate (some (.scalar wx)), .immediate (some (.scalar wy)),
           .dead, .dead, .dead, .dead, .dead, .dead,
           .immediate (some .unit), .immediate none,
           .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead, .dead]
          with retDst? := retDst?, retTarget? := retTarget? } :: callers) cm m3) := by
    cases hBX : (x.bits.toNat != 0) with
    | false =>
      rw [hBX] at hNeX
      have hX0 : x.bits.toNat = 0 := by simp [bne] at hBX; exact hBX
      refine ⟨m2, hIds12, hInv2, hOth12, hWord12, hLink00, hLink01, hLinks12,
        fun id hGe1 hLt => by rw [hX0]; simp [show id ≠ 0 by omega]; exact hWidths12 id hGe1 hLt, ?_⟩
      rw [hInitLoc]
      s_live; s_live; s_copy hChkArena; s_live; s_copy hChkX
      apply step_call_exec (callee := 3) (calleeBody := Captured.body_3)
        (endBlk := 1) (endStmt := 7) (retVal := .unit)
        (vals := [.tuple [.ptr ptr], .scalar z32, .scalar s0, .scalar x])
        (calleeEndLocals := sp0Loc)
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · exact bodyCallAdmitted_3
      · rfl
      · rfl
      · dsimp only [z32, s0]; rw [← truncateBits_u32_0, ← truncateBits_isize_0]; rfl
      · rfl
      · rfl
      · exact hChkArgsSP0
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
          (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInvM, hZLt, by decide, hXLt⟩)
      · exact hSp0Tr
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · exact hSp0Slot
      · exact hSp0Dealloc
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkArena; s_live; s_copy hChkY
      apply step_call_exec (callee := 3) (calleeBody := Captured.body_3)
        (endBlk := 1) (endStmt := 7) (retVal := .unit)
        (vals := [.tuple [.ptr ptr], .scalar z32, .scalar s1, .scalar y])
        (calleeEndLocals := sp1Loc)
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · exact bodyCallAdmitted_3
      · rfl
      · rfl
      · dsimp only [z32, s1]; rw [← truncateBits_u32_0, ← truncateBits_isize_1]; rfl
      · rfl
      · rfl
      · exact hChkArgsSP1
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
          (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInv1, hZLt, by decide, hYLt⟩)
      · exact hSp1Tr
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · exact hSp1Slot
      · exact hSp1Dealloc
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      s_dead; s_dead; s_dead; s_live; s_live; s_live; s_copy hChkX
      apply step_assign; rfl; rfl; rfl; rfl
      · exact evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hNeX
      · rfl
      · rfl
      · rfl
      · rfl
      apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
      s_dead; s_copy rfl; s_goto
      exact .refl _
    | true =>
      rw [hBX] at hNeX
      have hChkArgsSWX : checkArgsMatchV2
          [.tuple [.ptr ptr], .scalar x, .scalar wx]
          ((Captured.body_6.locals.drop 1).take Captured.body_6.argumentCount) = true := by
        change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true))) = true
        rw [hChkArena, hChkX, hChkWx]; rfl
      rcases set_width_exec (entryId := entryId) (callers := _) (cm := cm) (m := m2)
          (retDst? := some ⟨15, []⟩) (retTarget? := some 4)
          hPtrW hXW hXS hXWf hWxW hWxS hWxWf hBound64 hInv2 hXLt with
        ⟨m3, swxLoc, hSwxSlot, hSwxDealloc, hIds3, hInv3, hUp3, hSwxTr⟩
      refine ⟨m3, allocIds_trans hIds12 hIds3, hInv3,
        fun aid hNe => (hUp3.1 aid hNe).trans (hOth12 aid hNe),
        fun id hId => by
          have h := hUp3.2.2 id 3 (.inr rfl)
          simp only [show (3 : Nat) ≠ 2 by decide, and_false, ↓reduceIte] at h
          exact h.trans (hWord12 id hId),
        (hUp3.2.1 0 0 0 (by decide) (by decide)).trans hLink00,
        (hUp3.2.1 0 1 0 (by decide) (by decide)).trans hLink01,
        fun id side high hGe1 hLt hSide hHigh =>
          (hUp3.2.1 id side high hSide hHigh).trans (hLinks12 id side high hGe1 hLt hSide hHigh),
        fun id hGe1 hLt => by
          have h := hUp3.2.2 id 2 (.inl rfl)
          change Spec.arenaReadWidth m3.allocations ptr id = _ at h
          have h1 : 16 * id + 4 * 2 = 16 * id + 8 := by omega
          simp only [h1, and_true] at h
          rw [h]; split
          · rfl
          · exact hWidths12 id hGe1 hLt, ?_⟩
      rw [hInitLoc]
      s_live; s_live; s_copy hChkArena; s_live; s_copy hChkX
      apply step_call_exec (callee := 3) (calleeBody := Captured.body_3)
        (endBlk := 1) (endStmt := 7) (retVal := .unit)
        (vals := [.tuple [.ptr ptr], .scalar z32, .scalar s0, .scalar x])
        (calleeEndLocals := sp0Loc)
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · exact bodyCallAdmitted_3
      · rfl
      · rfl
      · dsimp only [z32, s0]; rw [← truncateBits_u32_0, ← truncateBits_isize_0]; rfl
      · rfl
      · rfl
      · exact hChkArgsSP0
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
          (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInvM, hZLt, by decide, hXLt⟩)
      · exact hSp0Tr
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · exact hSp0Slot
      · exact hSp0Dealloc
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      s_dead; s_dead; s_dead; s_live; s_live; s_copy hChkArena; s_live; s_copy hChkY
      apply step_call_exec (callee := 3) (calleeBody := Captured.body_3)
        (endBlk := 1) (endStmt := 7) (retVal := .unit)
        (vals := [.tuple [.ptr ptr], .scalar z32, .scalar s1, .scalar y])
        (calleeEndLocals := sp1Loc)
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · exact bodyCallAdmitted_3
      · rfl
      · rfl
      · dsimp only [z32, s1]; rw [← truncateBits_u32_0, ← truncateBits_isize_1]; rfl
      · rfl
      · rfl
      · exact hChkArgsSP1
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
          (by rw [safetyPre_body_3]; exact ⟨nodes, limit, hInv1, hZLt, by decide, hYLt⟩)
      · exact hSp1Tr
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · exact hSp1Slot
      · exact hSp1Dealloc
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      s_dead; s_dead; s_dead; s_live; s_live; s_live; s_copy hChkX
      apply step_assign; rfl; rfl; rfl; rfl
      · exact evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hNeX
      · rfl
      · rfl
      · rfl
      · rfl
      apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
      s_dead; s_live; s_live; s_copy hChkArena; s_live; s_copy hChkX; s_live; s_copy hChkWx
      apply step_call_exec (callee := 6) (calleeBody := Captured.body_6)
        (endBlk := 1) (endStmt := 6) (retVal := .unit)
        (vals := [.tuple [.ptr ptr], .scalar x, .scalar wx])
        (calleeEndLocals := swxLoc)
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · exact bodyCallAdmitted_6
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · exact hChkArgsSWX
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
          (by rw [safetyPre_body_6]; exact ⟨nodes, limit, hInv2, hXLt⟩)
      · exact hSwxTr
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · exact hSwxSlot
      · exact hSwxDealloc
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      · rfl
      s_dead; s_dead; s_dead; s_dead; s_copy rfl; s_goto
      exact .refl _
  rcases hPre6 with ⟨m3, hIds3, hInv3, hOth3, hWord3, hL00_3, hL01_3, hLinks3, hWidths3, hTr06⟩
  rcases flush_exit_after_bb6 (entryId := entryId) (callers := callers)
      (retDst? := retDst?) (retTarget? := retTarget?) (cm := cm) (m := m3) (x := x) (wx := wx)
      hPtrW hYW hYS hYWf hWyW hWyS hWyWf hBound64 hInv3 hYLt with
    ⟨m4, hIds4, hInv4, hOth4, hWord4, hLinks4, hWidths4, hTr610⟩
  exact ⟨m4, _, rfl, rfl, allocIds_trans hIds3 hIds4, hInv4,
    fun aid hNe => (hOth4 aid hNe).trans (hOth3 aid hNe),
    fun id hId => (hWord4 id hId).trans (hWord3 id hId),
    (hLinks4 0 0 0 hPos (by decide) (by decide)).trans hL00_3,
    (hLinks4 0 1 0 hPos (by decide) (by decide)).trans hL01_3,
    fun id side high hGe1 hLt hSide hHigh =>
      (hLinks4 id side high hLt hSide hHigh).trans (hLinks3 id side high hGe1 hLt hSide hHigh),
    fun id hGe1 hLt => by
      rw [hWidths4 id hGe1 hLt]
      split
      · rfl
      · exact hWidths3 id hGe1 hLt,
    hTr06.trans hTr610⟩

end ElimHelpers
