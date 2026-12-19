module

prelude
public import Init.Data.BitVec.Lemmas
public import Init.Data.Nat.Lemmas
public import Init.Omega
public import Spec
public import Expected
import ElimCore
import ElimLoop
import ElimHelpers
import ElimSteps
import Anneal.MirWp.V2StepShield
import Anneal.MirWp.V2ReturnMem
import Anneal.CallSummaryV2

/-!
  Anneal Profile v2 end-to-end safety and coupled-invariant proof for `elim_narrow_anneal`
  (all 18 captured bodies):

  - `ElimHelpers`: `body_0..body_10` (`NarrowArena` helpers, `inline_join`, `flush_exit`).
  - `ElimSteps`: `body_11..body_16` (`put_cold_raw`, `join_word`, `step_same_node`,
    `step_aw_lt_bw`, `step_aw_gt_bw`, `step_aw_eq_bw`).
  - `Proof` (this file): `body_17` (`eliminate_narrow_raw`, Plan A coupled loop invariant,
    list-width `0 < w <= left` / `step_out_of_range()` unreachability theorem, termination by
    strong induction on `left`), `all_bodies_verified`, `spec_property_ok`, and `Proof.verify`.
-/

set_option maxHeartbeats 200000

open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp Anneal.CallSummaryV2
open ElimCore ElimLoop ElimHelpers ElimSteps

namespace Proof

/-! ## Section 1: Stepping Macros, Sysroot `wrapping_sub`, and Helper Lemmas -/

local macro "s_live" : tactic =>
  `(tactic| (apply step_live; rfl; rfl; rfl; rfl; rfl; rfl; rfl))
local macro "s_dead" : tactic =>
  `(tactic| (apply step_dead; rfl; rfl; rfl; rfl; rfl; rfl; rfl))
local macro "s_nop" : tactic =>
  `(tactic| (apply step_nop; rfl; rfl; rfl))
local macro "s_copy" hChk:term : tactic =>
  `(tactic| (apply step_assign; rfl; rfl; rfl; rfl; rfl; exact ($hChk); rfl; rfl; rfl))
local macro "s_binop" hOp:term "," hChk:term : tactic =>
  `(tactic| (apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_ok (fun h => by cases h) rfl rfl ($hOp)); exact ($hChk); rfl; rfl; rfl))
local macro "s_goto" : tactic =>
  `(tactic| (apply step_goto; rfl; rfl; rfl; rfl; rfl))
local macro "s_call" cid:term "," cbody:term "," eb:term "," es:term "," rv:term ","
    vs:term "," cel:term "," hAdm:term "," hEval:term "," hChkA:term ","
    hG:term "," hTr:term "," hSlot:term "," hDe:term "," hChkR:term : tactic =>
  `(tactic| apply step_call_exec (callee := $cid) (calleeBody := $cbody)
      (endBlk := $eb) (endStmt := $es) (retVal := $rv) (vals := $vs) (calleeEndLocals := $cel)
      rfl rfl rfl rfl rfl rfl rfl $hAdm rfl rfl $hEval rfl rfl $hChkA
      rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl $hG $hTr
      rfl rfl rfl rfl rfl $hSlot $hDe rfl rfl rfl $hChkR rfl rfl)

/-- Atomic Profile v2 step for `.sysrootCall` (used by `u32::wrapping_sub` in `body_17` `bb12`). -/
theorem evalStepV2_sysroot_callers {p : Program} {f f' : FrameState}
    {callers : List FrameState} {cm cm' : CallerMemory} {m m' : MemoryState}
    {body : Body} {bb : BasicBlock}
    {op : SysrootNumOp} {args : List Operand} {dst : Place}
    {target : BasicBlockId} {unwind : UnwindAction}
    (hBody : activeFrameBody p f = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks f.blockIdx = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements f.stmtIdx = none)
    (hLen : Nat.beq f.stmtIdx bb.statements.length = true)
    (hT : bb.terminator = .sysrootCall op args dst (some target) unwind)
    (hEval : evalTerminatorV2 body bb f m cm p.panicStrategy
      p.hasLocalPanicHandler p.overflowChecks = .step (stateV2 f' cm' m')) :
    evalStepV2 p (stackStateV2 (f :: callers) cm m) =
      .step (stackStateV2 (f' :: callers) cm' m') := by
  unfold evalStepV2
  dsimp only
  rw [hBody]; dsimp only; rw [hBB]; dsimp only; rw [hStmt]; dsimp only
  rw [ite_bool_true hLen, hT]; dsimp only; rw [hEval]
  cases callers with
  | nil => rfl
  | cons _ _ => rfl

theorem step_sysroot_wrappingSub_u32 {entryId defId : DefId} {blk i target : Nat}
    {body : Body} {bb : BasicBlock} {locals l1 l2 : List LocalSlot}
    {args : List Operand} {dst : Place} {unwind : UnwindAction}
    {sys : Option SysrootNumOp} {rd : Option Place} {rt : Option BasicBlockId}
    {callers : List FrameState} {cm : CallerMemory} {m : MemoryState} {s₂ : State}
    {v1 v2 resV : Val}
    (hBody : activeFrameBody (prog entryId) ⟨defId, blk, i, locals, sys, rd, rt⟩ = some body)
    (hBB : Trusted.MirSemantics.getElem? body.basicBlocks blk = some bb)
    (hStmt : Trusted.MirSemantics.getElem? bb.statements i = none)
    (hLen : Nat.beq i bb.statements.length = true)
    (hT : bb.terminator = .sysrootCall ⟨.wrappingSub, .i32, false⟩ args dst (some target) unwind)
    (hAdm : sysrootCallTargetAdmittedV2 body (sysrootNumBody ⟨.wrappingSub, .i32, false⟩)
      args dst (some target) unwind (prog entryId).panicStrategy = true)
    (hArgs : evalArgOperandsV2 body.locals locals m args = .ok ([(.int .i32 false, v1), (.int .i32 false, v2)], l1, m))
    (hBin : evalBinOp .sub v1 v2 = .ok resV)
    (hWrite : writePlaceV2 body.locals l1 m dst (.int .i32 false) resV = .ok (l2, m))
    (hRest : SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, target, 0, l2, sys, rd, rt⟩ :: callers) cm m) s₂) :
    SafeTraceTo (prog entryId) Spec.safetyPre
      (stackStateV2 (⟨defId, blk, i, locals, sys, rd, rt⟩ :: callers) cm m) s₂ := by
  have hEv : evalTerminatorV2 body bb ⟨defId, blk, i, locals, sys, rd, rt⟩ m cm
      (prog entryId).panicStrategy (prog entryId).hasLocalPanicHandler (prog entryId).overflowChecks =
      .step (stateV2 ⟨defId, target, 0, l2, sys, rd, rt⟩ cm m) := by
    unfold evalTerminatorV2
    rw [hT]; dsimp only
    rw [ite_bool_false (by rw [hAdm]; rfl), hArgs]; dsimp only
    change (match evalBinOp .sub v1 v2 with
      | .error k => StepResult.fault k
      | .ok r => match writePlaceV2 body.locals l1 m dst (.int .i32 false) r with
        | .error k => StepResult.fault k
        | .ok (ls, m2) => jumpToBlock ⟨defId, blk, i, ls, sys, rd, rt⟩ m2 cm target) = _
    rw [hBin]; dsimp only; rw [hWrite]; rfl
  exact SafeTraceTo.same_depth
    (evalStepV2_sysroot_callers hBody hBB hStmt hLen hT hEv) (Nat.le_refl _) hRest

theorem evalBinOp_u32_eq_sv {a b : ScalarVal}
    (hAW : a.width = .i32) (hAS : a.signed = false) (hAWf : a.wf = true)
    (hBW : b.width = .i32) (hBS : b.signed = false) (hBWf : b.wf = true) :
    evalBinOp .eq (.scalar a) (.scalar b) = .ok (.bool (decide (a.bits.toNat = b.bits.toNat))) := by
  cases a with | mk w1 s1 b1 => cases b with | mk w2 s2 b2 =>
  dsimp only at hAW hAS hAWf hBW hBS hBWf; subst hAW hAS hBW hBS
  exact evalBinOp_unsigned_eq (w := .i32) hAWf hBWf

theorem evalBinOp_u32_lt_sv {a b : ScalarVal}
    (hAW : a.width = .i32) (hAS : a.signed = false) (hAWf : a.wf = true)
    (hBW : b.width = .i32) (hBS : b.signed = false) (hBWf : b.wf = true) :
    evalBinOp .lt (.scalar a) (.scalar b) = .ok (.bool (decide (a.bits.toNat < b.bits.toNat))) := by
  cases a with | mk w1 s1 b1 => cases b with | mk w2 s2 b2 =>
  dsimp only at hAW hAS hAWf hBW hBS hBWf; subst hAW hAS hBW hBS
  exact evalBinOp_unsigned_lt (w := .i32) hAWf hBWf

theorem evalBinOp_u32_gt_sv {a b : ScalarVal}
    (hAW : a.width = .i32) (hAS : a.signed = false) (hAWf : a.wf = true)
    (hBW : b.width = .i32) (hBS : b.signed = false) (hBWf : b.wf = true) :
    evalBinOp .gt (.scalar a) (.scalar b) = .ok (.bool (decide (b.bits.toNat < a.bits.toNat))) := by
  cases a with | mk w1 s1 b1 => cases b with | mk w2 s2 b2 =>
  dsimp only at hAW hAS hAWf hBW hBS hBWf; subst hAW hAS hBW hBS
  exact evalBinOp_unsigned_gt (w := .i32) hAWf hBWf

theorem evalBinOp_u32_ge_sv {a b : ScalarVal}
    (hAW : a.width = .i32) (hAS : a.signed = false) (hAWf : a.wf = true)
    (hBW : b.width = .i32) (hBS : b.signed = false) (hBWf : b.wf = true) :
    evalBinOp .ge (.scalar a) (.scalar b) = .ok (.bool (decide (b.bits.toNat ≤ a.bits.toNat))) := by
  cases a with | mk w1 s1 b1 => cases b with | mk w2 s2 b2 =>
  dsimp only at hAW hAS hAWf hBW hBS hBWf; subst hAW hAS hBW hBS
  exact evalBinOp_unsigned_ge (w := .i32) hAWf hBWf

theorem evalBinOp_u32_sub_exact_sv {a b : ScalarVal}
    (hAW : a.width = .i32) (hAS : a.signed = false) (hAWf : a.wf = true)
    (hBW : b.width = .i32) (hBS : b.signed = false) (hBWf : b.wf = true)
    (hLe : b.bits.toNat ≤ a.bits.toNat) :
    ∃ r : ScalarVal,
      r.width = .i32 ∧ r.signed = false ∧ r.wf = true ∧
      r.bits.toNat = a.bits.toNat - b.bits.toNat ∧
      evalBinOp .sub (.scalar a) (.scalar b) = .ok (.scalar r) := by
  cases a with | mk w1 s1 b1 => cases b with | mk w2 s2 b2 =>
  dsimp only at hAW hAS hAWf hBW hBS hBWf hLe; subst hAW hAS hBW hBS
  have hALt : b1.toNat < Nat.pow 2 32 := scalar_u32_toNat_lt (sv := ⟨.i32, false, b1⟩) rfl hAWf
  have hRLt : b1.toNat - b2.toNat < Nat.pow 2 32 := by omega
  exact ⟨⟨.i32, false, BitVec.ofNat 128 (b1.toNat - b2.toNat)⟩, rfl, rfl,
    scalar_wf_ofNat_lt (w := .i32) (by change _ < Nat.pow 2 32; exact hRLt),
    toNat_bitvec128_of_lt64 (Nat.lt_trans hRLt (by decide)),
    evalBinOp_u32_sub hAWf hBWf hLe hALt⟩

theorem scalar_isize_toNat_lt {sv : ScalarVal} (hW : sv.width = .isize) (hWf : sv.wf = true) :
    sv.bits.toNat < Nat.pow 2 64 := by
  cases sv with | mk w s bits =>
  dsimp only at hW hWf; subst hW
  have hEq : truncateBits .isize bits = bits := eq_of_beq hWf
  have hLt : (truncateBits .isize bits).toNat < Nat.pow 2 64 := by
    unfold truncateBits bvZeroExtend bvExtractLsb
    have hExt : (bits.extractLsb 63 0).toNat < 2 ^ 64 := (bits.extractLsb 63 0).isLt
    have hMod : (BitVec.ofNat 128 (bits.extractLsb 63 0).toNat).toNat = (bits.extractLsb 63 0).toNat :=
      Nat.mod_eq_of_lt (Nat.lt_trans hExt (by decide))
    change (BitVec.ofNat 128 (bits.extractLsb 63 0).toNat).toNat < 2 ^ 64
    rw [hMod]; exact hExt
  rw [← hEq]; exact hLt

theorem evalBinOp_usize_add_1_sv {a : ScalarVal}
    (hAW : a.width = .isize) (hAS : a.signed = false) (hAWf : a.wf = true) :
    ∃ r : ScalarVal,
      r.width = .isize ∧ r.signed = false ∧ r.wf = true ∧
      evalBinOp .add (.scalar a) (.scalar ⟨.isize, false, BitVec.ofNat 128 1⟩) = .ok (.scalar r) := by
  cases a with | mk w s b =>
  dsimp only at hAW hAS hAWf; subst hAW hAS
  have hALt : b.toNat < Nat.pow 2 64 := scalar_isize_toNat_lt (sv := ⟨.isize, false, b⟩) rfl hAWf
  rcases evalBinOp_usize_add_wrap hAWf isize_const_wf_1 hALt (by decide) with ⟨r, hRWf, _, hOp⟩
  exact ⟨⟨.isize, false, r⟩, rfl, rfl, hRWf, hOp⟩

theorem checkArgsMatch_b12 {v : PtrVal} {lim st wx wy : ScalarVal}
    (h1 : checkValV2 (.ptr v) (.rawPtr .mut (.int .i8 false)) = true)
    (h2 : checkValV2 (.scalar lim) (.int .isize false) = true)
    (h3 : checkValV2 (.scalar st) (.int .isize false) = true)
    (h4 : checkValV2 (.scalar wx) (.int .i32 false) = true)
    (h5 : checkValV2 (.scalar wy) (.int .i32 false) = true) :
    checkArgsMatchV2 [.ptr v, .scalar lim, .scalar st, .scalar wx, .scalar wy]
      [.rawPtr .mut (.int .i8 false), .int .isize false, .int .isize false,
       .int .i32 false, .int .i32 false] = true := by
  change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ &&
    (checkValV2 _ _ && (checkValV2 _ _ && true))))) = true
  rw [h1, h2, h3, h4, h5]; rfl

theorem checkArgsMatch_b14 {a : PtrVal} {x y aw bw w : ScalarVal}
    (h1 : checkValV2 (.tuple [.ptr a]) Captured.ty_0 = true)
    (h2 : checkValV2 (.scalar x) (.int .i32 false) = true)
    (h3 : checkValV2 (.scalar y) (.int .i32 false) = true)
    (h4 : checkValV2 (.scalar aw) (.int .i32 false) = true)
    (h5 : checkValV2 (.scalar bw) (.int .i32 false) = true)
    (h6 : checkValV2 (.scalar w) (.int .i32 false) = true) :
    checkArgsMatchV2 [.tuple [.ptr a], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar w]
      [Captured.ty_0, .int .i32 false, .int .i32 false, .int .i32 false,
       .int .i32 false, .int .i32 false] = true := by
  change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ &&
    (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ && true)))))) = true
  rw [h1, h2, h3, h4, h5, h6]; rfl

theorem checkArgsMatch_b16 {a : PtrVal} {x y aw w : ScalarVal}
    (h1 : checkValV2 (.tuple [.ptr a]) Captured.ty_0 = true)
    (h2 : checkValV2 (.scalar x) (.int .i32 false) = true)
    (h3 : checkValV2 (.scalar y) (.int .i32 false) = true)
    (h4 : checkValV2 (.scalar aw) (.int .i32 false) = true)
    (h5 : checkValV2 (.scalar w) (.int .i32 false) = true) :
    checkArgsMatchV2 [.tuple [.ptr a], .scalar x, .scalar y, .scalar aw, .scalar w]
      [Captured.ty_0, .int .i32 false, .int .i32 false, .int .i32 false, .int .i32 false] = true := by
  change (checkValV2 _ _ && (checkValV2 _ _ && (checkValV2 _ _ &&
    (checkValV2 _ _ && (checkValV2 _ _ && true))))) = true
  rw [h1, h2, h3, h4, h5]; rfl

theorem entryMemoryForArgsV2_of_b17 {cm : CallerMemory} {paramTys : List MirTy}
    {a v : PtrVal} {aid vid : AllocId} {aa av : Allocation}
    {lim st left taken : ScalarVal} {failed : Bool}
    (hAid : a.allocId = some aid) (hFindA : findAllocation aid cm.allocations = some aa)
    (hVid : v.allocId = some vid) (hFindV : findAllocation vid cm.allocations = some av) :
    entryMemoryForArgsV2 cm paramTys
      [.tuple [.ptr a], .ptr v, .scalar lim, .scalar st, .bool failed, .scalar left, .scalar taken] =
      entryMemoryWithCaller cm := by
  apply entryMemoryForArgsV2_eq_entryMemoryWithCaller
  have hGeA := entryMemoryWithCaller_nextAllocId_ge_succ hFindA
  have hGeV := entryMemoryWithCaller_nextAllocId_ge_succ hFindV
  have hMax : maxValPtrAllocIdList
      [.tuple [.ptr a], .ptr v, .scalar lim, .scalar st, .bool failed, .scalar left, .scalar taken] =
      Nat.max aid vid := by
    change Nat.max (Nat.max (a.allocId.getD 0) 0)
      (Nat.max (v.allocId.getD 0) (Nat.max 0 (Nat.max 0 (Nat.max 0 (Nat.max 0 (Nat.max 0 0)))))) = _
    rw [hAid, hVid]
    change Nat.max (Nat.max aid 0) (Nat.max vid 0) = Nat.max aid vid
    have h0 : ∀ n, Nat.max n 0 = n := fun n => by cases n <;> rfl
    rw [h0, h0]
  rw [hMax]
  change (if aid ≤ vid then vid else aid) < _
  split
  · exact hGeV
  · exact hGeA

theorem arenaWordsValid_extractCaller {cm : CallerMemory} {m : MemoryState}
    {a v : PtrVal} {nodes len limit stop stop' : Nat}
    (hOldA : Spec.NarrowArenaInv cm a nodes limit)
    (hOldV : Spec.TapeInv cm v len limit stop)
    (hNewA : Spec.NarrowArenaInv ⟨m.allocations⟩ a nodes limit)
    (hNewV : Spec.TapeInv ⟨m.allocations⟩ v len limit stop')
    (hAW : Spec.ArenaWordsValid m.allocations a v nodes limit stop') :
    Spec.ArenaWordsValid (extractCallerMemory cm m).allocations a v nodes limit stop' := by
  rcases hOldA with ⟨_, _, _, hRA0⟩; rcases hNewA with ⟨_, _, _, hRA1⟩
  rcases hOldV with ⟨_, _, _, hRV0⟩; rcases hNewV with ⟨_, _, _, hRV1⟩
  cases hAid : a.allocId with
  | none => rw [hAid] at hRA0; exact False.elim hRA0
  | some aid =>
    cases hVid : v.allocId with
    | none => rw [hVid] at hRV0; exact False.elim hRV0
    | some vid =>
      rw [hAid] at hRA0 hRA1; rw [hVid] at hRV0 hRV1
      rcases hRA0 with ⟨aa0, hFA0, _⟩; rcases hRA1 with ⟨aa1, hFA1, _⟩
      rcases hRV0 with ⟨av0, hFV0, _⟩; rcases hRV1 with ⟨av1, hFV1, _⟩
      have hFA := findAllocation_extractCallerAllocations m aid cm.allocations aa0 aa1 hFA0 hFA1
      have hFV := findAllocation_extractCallerAllocations m vid cm.allocations av0 av1 hFV0 hFV1
      have hRdA : ∀ id, Spec.arenaReadWord (extractCallerMemory cm m).allocations a id =
          Spec.arenaReadWord m.allocations a id := by
        intro id; unfold Spec.arenaReadWord Spec.readU32At extractCallerMemory
        rw [hAid]; dsimp only; rw [hFA, hFA1]
      have hRdV : ∀ off, Spec.readU32At (extractCallerMemory cm m).allocations v off =
          Spec.readU32At m.allocations v off := by
        intro off; unfold Spec.readU32At extractCallerMemory
        rw [hVid]; dsimp only; rw [hFV, hFV1]
      intro id hId
      rw [hRdA id]
      rcases hAW id hId with h0 | ⟨hP, hI, hC⟩
      · exact .inl h0
      · refine .inr ⟨hP, hI, fun hGe => ?_⟩
        rw [hRdV]; exact hC hGe

theorem wordInTape_mod_le {allocs : List Allocation} {v : PtrVal} {limit stop w : Nat}
    (hW : Spec.WordInTape allocs v limit stop w) :
    Nat.mod w Spec.flatSpace ≤ limit := by
  rcases hW with h0 | ⟨hLe, _, _⟩
  · rw [h0]; exact Nat.zero_le _
  · exact hLe

theorem wordInTape_of_arena_read {allocs : List Allocation} {a v : PtrVal}
    {nodes limit stop id : Nat}
    (hAW : Spec.ArenaWordsValid allocs a v nodes limit stop) (hId : id < nodes) :
    Spec.WordInTape allocs v limit stop (Spec.arenaReadWord allocs a id) :=
  hAW id hId

/-! ## Section 2: Named Coupled-Invariant Preservation Lemmas (Plan A) -/

/-- Branch 1 (`x = y`): `step_same_node`'s two link writes preserve `CoupledInv` with `left - aw`. -/
theorem coupled_preserve_same_node {a0 a1 a2 : List Allocation} {a v : PtrVal}
    {nodes len limit stop x aw bw wx wy m left : Nat}
    (hC : Spec.CoupledInv ⟨a0⟩ a v nodes len limit stop x x aw bw wx wy m left)
    (hLeftPos : 0 < left)
    (hInv2 : Spec.NarrowArenaInv ⟨a2⟩ a nodes limit)
    (hUp1 : ArenaLinkUpdated a0 a1 a (Spec.arenaReadLink a0 a x 0 0) 0 1 0)
    (hUp2 : ArenaLinkUpdated a1 a2 a (Spec.arenaReadLink a0 a x 1 0) 1 1 0)
    (hPxLt : Spec.arenaReadLink a0 a x 0 0 < nodes)
    (hPyLt : Spec.arenaReadLink a0 a x 1 0 < nodes) :
    let px := Spec.arenaReadLink a0 a x 0 0
    let py := Spec.arenaReadLink a0 a x 1 0
    Spec.CoupledInv ⟨a2⟩ a v nodes len limit stop px py
      (Spec.arenaReadWidth a2 a px) (Spec.arenaReadWidth a2 a py)
      (Spec.arenaReadWord a2 a px) (Spec.arenaReadWord a2 a py) m (left - aw) := by
  rcases hC with ⟨hDisj, hLimLt, _, hT0, hAW0, _, _, _, _, hEL0⟩
  have hT2 := arenaLinkUpdated_preserves_TapeInv hDisj hUp2
    (arenaLinkUpdated_preserves_TapeInv hDisj hUp1 hT0)
  have hAW2 := arenaLinkUpdated_preserves_ArenaWordsValid hDisj hUp2
    (arenaLinkUpdated_preserves_ArenaWordsValid hDisj hUp1 hAW0)
  have hEL2 := elimLists_preserve_same_node hEL0 hLeftPos hUp1 hUp2
  exact ⟨hDisj, hLimLt, hInv2, hT2, hAW2, hAW2 _ hPxLt, hAW2 _ hPyLt, hPxLt, hPyLt, hEL2⟩

/-- Framing `CoupledInv` across `join_word` (which writes only to `v[stop..]`). -/
theorem coupled_frame_join_word {a0 a1 : List Allocation} {a v : PtrVal}
    {nodes len limit stop stop' x y aw bw wx wy word m left : Nat}
    (hC : Spec.CoupledInv ⟨a0⟩ a v nodes len limit stop x y aw bw wx wy m left)
    (hLe : stop ≤ stop')
    (hT1 : Spec.TapeInv ⟨a1⟩ v len limit stop')
    (hFrame : Spec.TapeOnlyAfterStop a0 a1 v stop)
    (hWord : Spec.WordInTape a1 v limit stop' word) :
    Spec.CoupledInv ⟨a1⟩ a v nodes len limit stop' x y aw bw wx wy m left ∧
    Spec.WordInTape a1 v limit stop' word := by
  rcases hC with ⟨hDisj, hLimLt, hA0, hT0, hAW0, hWx0, hWy0, hXLt, hYLt, hEL0⟩
  exact ⟨⟨hDisj, hLimLt,
    tapeOnlyAfterStop_preserves_NarrowArenaInv hDisj hFrame hA0,
    hT1,
    tapeOnlyAfterStop_preserves_ArenaWordsValid hDisj hT0 hT1 hLe hFrame hAW0,
    tapeOnlyAfterStop_preserves_WordInTape hT0 hT1 hLe hFrame hWx0,
    tapeOnlyAfterStop_preserves_WordInTape hT0 hT1 hLe hFrame hWy0,
    hXLt, hYLt,
    tapeOnlyAfterStop_preserves_ElimListsInv hDisj hFrame hEL0⟩, hWord⟩

/-- Branch 2 (`x ≠ y`, `aw < bw`): `step_aw_lt_bw` preserves `CoupledInv` with `left - aw`. -/
theorem coupled_preserve_aw_lt_bw {a0 a1 a2 a3 a4 a5 a6 a7 : List Allocation} {a v : PtrVal}
    {nodes len limit stop x y aw bw wx wy word m left : Nat}
    (hC : Spec.CoupledInv ⟨a0⟩ a v nodes len limit stop x y aw bw wx wy m left)
    (hWord : Spec.WordInTape a0 v limit stop word)
    (hLeftPos : 0 < left) (hNe : x ≠ y) (hLt : aw < bw)
    (hInv7 : Spec.NarrowArenaInv ⟨a7⟩ a nodes limit)
    (hPxLt : Spec.arenaReadLink a0 a x 0 0 < nodes)
    (hW0 : ArenaLinkUpdated a0 a1 a (Spec.arenaReadLink a0 a x 0 0) 0 1 0)
    (hW1 : ArenaLinkUpdated a1 a2 a x 0 0 y)
    (hW2 : ArenaLinkUpdated a2 a3 a x 0 1 (Spec.arenaReadLink a1 a y 0 1))
    (hW3 : ArenaLinkUpdated a3 a4 a y 0 1 x)
    (hW4 : (Spec.arenaReadLink a1 a y 0 1 = 0 ∧ a5 = a4) ∨
           (Spec.arenaReadLink a1 a y 0 1 ≠ 0 ∧ ArenaLinkUpdated a4 a5 a (Spec.arenaReadLink a1 a y 0 1) 0 0 x))
    (hW5 : ArenaU32Updated a5 a6 a x 2 aw)
    (hW6 : ArenaU32Updated a6 a7 a x 3 word) :
    let px := Spec.arenaReadLink a0 a x 0 0
    let ny := Spec.arenaReadLink a1 a y 0 1
    let nx := if ny = 0 then x else px
    let naw := if ny = 0 then aw else Spec.arenaReadWidth a7 a px
    let nwx := if ny = 0 then word else Spec.arenaReadWord a7 a px
    Spec.CoupledInv ⟨a7⟩ a v nodes len limit stop nx y naw (bw - aw) nwx wy m (left - aw) := by
  rcases hC with ⟨hDisj, hLimLt, _, hT0, hAW0, _, hWy0, hXLt, hYLt, hEL0⟩
  have hT4 := arenaLinkUpdated_preserves_TapeInv hDisj hW3
    (arenaLinkUpdated_preserves_TapeInv hDisj hW2
      (arenaLinkUpdated_preserves_TapeInv hDisj hW1
        (arenaLinkUpdated_preserves_TapeInv hDisj hW0 hT0)))
  have hAW4 := arenaLinkUpdated_preserves_ArenaWordsValid hDisj hW3
    (arenaLinkUpdated_preserves_ArenaWordsValid hDisj hW2
      (arenaLinkUpdated_preserves_ArenaWordsValid hDisj hW1
        (arenaLinkUpdated_preserves_ArenaWordsValid hDisj hW0 hAW0)))
  have hWrd4 := arenaLinkUpdated_preserves_WordInTape hDisj hW3
    (arenaLinkUpdated_preserves_WordInTape hDisj hW2
      (arenaLinkUpdated_preserves_WordInTape hDisj hW1
        (arenaLinkUpdated_preserves_WordInTape hDisj hW0 hWord)))
  have hWy4 := arenaLinkUpdated_preserves_WordInTape hDisj hW3
    (arenaLinkUpdated_preserves_WordInTape hDisj hW2
      (arenaLinkUpdated_preserves_WordInTape hDisj hW1
        (arenaLinkUpdated_preserves_WordInTape hDisj hW0 hWy0)))
  have ⟨hT5, hAW5, hWrd5, hWy5⟩ :
      Spec.TapeInv ⟨a5⟩ v len limit stop ∧ Spec.ArenaWordsValid a5 a v nodes limit stop ∧
      Spec.WordInTape a5 v limit stop word ∧ Spec.WordInTape a5 v limit stop wy := by
    rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
    · exact ⟨hT4, hAW4, hWrd4, hWy4⟩
    · exact ⟨arenaLinkUpdated_preserves_TapeInv hDisj hUp hT4,
             arenaLinkUpdated_preserves_ArenaWordsValid hDisj hUp hAW4,
             arenaLinkUpdated_preserves_WordInTape hDisj hUp hWrd4,
             arenaLinkUpdated_preserves_WordInTape hDisj hUp hWy4⟩
  have hT7 := arenaU32Updated_preserves_TapeInv hDisj hW6
    (arenaU32Updated_preserves_TapeInv hDisj hW5 hT5)
  have hWrd6 := arenaU32Updated_preserves_WordInTape hDisj hW5 hWrd5
  have hAW7 := arenaU32Updated_word_preserves_ArenaWordsValid hDisj hW6 hWrd6
    (arenaU32Updated_width_preserves_ArenaWordsValid hDisj hW5 hAW5)
  have hWrd7 := arenaU32Updated_preserves_WordInTape hDisj hW6 hWrd6
  have hWy7 := arenaU32Updated_preserves_WordInTape hDisj hW6
    (arenaU32Updated_preserves_WordInTape hDisj hW5 hWy5)
  have hEL7 := elimLists_preserve_aw_lt_bw hEL0 hLeftPos hNe hLt hW0 hW1 hW2 hW3 hW4 hW5 hW6
  dsimp only
  refine ⟨hDisj, hLimLt, hInv7, hT7, hAW7, ?_, hWy7, ?_, hYLt, hEL7⟩
  · split
    · exact hWrd7
    · exact hAW7 _ hPxLt
  · split
    · exact hXLt
    · exact hPxLt

/-- Branch 3 (`x ≠ y`, `bw < aw`): `step_aw_gt_bw` preserves `CoupledInv` with `left - bw`. -/
theorem coupled_preserve_aw_gt_bw {a0 a1 a2 a3 a4 a5 a6 a7 : List Allocation} {a v : PtrVal}
    {nodes len limit stop x y aw bw wx wy word m left : Nat}
    (hC : Spec.CoupledInv ⟨a0⟩ a v nodes len limit stop x y aw bw wx wy m left)
    (hWord : Spec.WordInTape a0 v limit stop word)
    (hLeftPos : 0 < left) (hNe : x ≠ y) (hGt : bw < aw)
    (hInv7 : Spec.NarrowArenaInv ⟨a7⟩ a nodes limit)
    (hPyLt : Spec.arenaReadLink a0 a y 1 0 < nodes)
    (hW0 : ArenaLinkUpdated a0 a1 a (Spec.arenaReadLink a0 a y 1 0) 1 1 0)
    (hW1 : ArenaLinkUpdated a1 a2 a y 1 0 x)
    (hW2 : ArenaLinkUpdated a2 a3 a y 1 1 (Spec.arenaReadLink a1 a x 1 1))
    (hW3 : ArenaLinkUpdated a3 a4 a x 1 1 y)
    (hW4 : (Spec.arenaReadLink a1 a x 1 1 = 0 ∧ a5 = a4) ∨
           (Spec.arenaReadLink a1 a x 1 1 ≠ 0 ∧ ArenaLinkUpdated a4 a5 a (Spec.arenaReadLink a1 a x 1 1) 1 0 y))
    (hW5 : ArenaU32Updated a5 a6 a y 2 bw)
    (hW6 : ArenaU32Updated a6 a7 a y 3 word) :
    let py := Spec.arenaReadLink a0 a y 1 0
    let nx := Spec.arenaReadLink a1 a x 1 1
    let ny := if nx = 0 then y else py
    let nbw := if nx = 0 then bw else Spec.arenaReadWidth a7 a py
    let nwy := if nx = 0 then word else Spec.arenaReadWord a7 a py
    Spec.CoupledInv ⟨a7⟩ a v nodes len limit stop x ny (aw - bw) nbw wx nwy m (left - bw) := by
  rcases hC with ⟨hDisj, hLimLt, _, hT0, hAW0, hWx0, _, hXLt, hYLt, hEL0⟩
  have hT4 := arenaLinkUpdated_preserves_TapeInv hDisj hW3
    (arenaLinkUpdated_preserves_TapeInv hDisj hW2
      (arenaLinkUpdated_preserves_TapeInv hDisj hW1
        (arenaLinkUpdated_preserves_TapeInv hDisj hW0 hT0)))
  have hAW4 := arenaLinkUpdated_preserves_ArenaWordsValid hDisj hW3
    (arenaLinkUpdated_preserves_ArenaWordsValid hDisj hW2
      (arenaLinkUpdated_preserves_ArenaWordsValid hDisj hW1
        (arenaLinkUpdated_preserves_ArenaWordsValid hDisj hW0 hAW0)))
  have hWrd4 := arenaLinkUpdated_preserves_WordInTape hDisj hW3
    (arenaLinkUpdated_preserves_WordInTape hDisj hW2
      (arenaLinkUpdated_preserves_WordInTape hDisj hW1
        (arenaLinkUpdated_preserves_WordInTape hDisj hW0 hWord)))
  have hWx4 := arenaLinkUpdated_preserves_WordInTape hDisj hW3
    (arenaLinkUpdated_preserves_WordInTape hDisj hW2
      (arenaLinkUpdated_preserves_WordInTape hDisj hW1
        (arenaLinkUpdated_preserves_WordInTape hDisj hW0 hWx0)))
  have ⟨hT5, hAW5, hWrd5, hWx5⟩ :
      Spec.TapeInv ⟨a5⟩ v len limit stop ∧ Spec.ArenaWordsValid a5 a v nodes limit stop ∧
      Spec.WordInTape a5 v limit stop word ∧ Spec.WordInTape a5 v limit stop wx := by
    rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
    · exact ⟨hT4, hAW4, hWrd4, hWx4⟩
    · exact ⟨arenaLinkUpdated_preserves_TapeInv hDisj hUp hT4,
             arenaLinkUpdated_preserves_ArenaWordsValid hDisj hUp hAW4,
             arenaLinkUpdated_preserves_WordInTape hDisj hUp hWrd4,
             arenaLinkUpdated_preserves_WordInTape hDisj hUp hWx4⟩
  have hT7 := arenaU32Updated_preserves_TapeInv hDisj hW6
    (arenaU32Updated_preserves_TapeInv hDisj hW5 hT5)
  have hWrd6 := arenaU32Updated_preserves_WordInTape hDisj hW5 hWrd5
  have hAW7 := arenaU32Updated_word_preserves_ArenaWordsValid hDisj hW6 hWrd6
    (arenaU32Updated_width_preserves_ArenaWordsValid hDisj hW5 hAW5)
  have hWrd7 := arenaU32Updated_preserves_WordInTape hDisj hW6 hWrd6
  have hWx7 := arenaU32Updated_preserves_WordInTape hDisj hW6
    (arenaU32Updated_preserves_WordInTape hDisj hW5 hWx5)
  have hEL7 := elimLists_preserve_aw_gt_bw hEL0 hLeftPos hNe hGt hW0 hW1 hW2 hW3 hW4 hW5 hW6
  dsimp only
  refine ⟨hDisj, hLimLt, hInv7, hT7, hAW7, hWx7, ?_, hXLt, ?_, hEL7⟩
  · split
    · exact hWrd7
    · exact hAW7 _ hPyLt
  · split
    · exact hYLt
    · exact hPyLt

/-- Branch 4 (`x ≠ y`, `aw = bw`): `step_aw_eq_bw` preserves `CoupledInv` with `left - aw`. -/
theorem coupled_preserve_aw_eq_bw {a0 a1 a2 a3 a4 a5 a6 a7 a8 : List Allocation} {a v : PtrVal}
    {nodes len limit stop x y aw bw wx wy word m left : Nat}
    (hC : Spec.CoupledInv ⟨a0⟩ a v nodes len limit stop x y aw bw wx wy m left)
    (hWord : Spec.WordInTape a0 v limit stop word)
    (hLeftPos : 0 < left) (hNe : x ≠ y) (hEq : aw = bw)
    (hInv8 : Spec.NarrowArenaInv ⟨a8⟩ a nodes limit)
    (hPxLt : Spec.arenaReadLink a0 a x 0 0 < nodes)
    (hPy1Lt : Spec.arenaReadLink a5 a y 1 0 < nodes)
    (hW0 : ArenaLinkUpdated a0 a1 a (Spec.arenaReadLink a0 a x 0 0) 0 1 0)
    (hW1 : ArenaLinkUpdated a1 a2 a x 0 0 (Spec.arenaReadLink a1 a y 0 0))
    (hW2 : ArenaLinkUpdated a2 a3 a x 0 1 (Spec.arenaReadLink a1 a y 0 1))
    (hW3 : ArenaLinkUpdated a3 a4 a (Spec.arenaReadLink a1 a y 0 0) 0 1 x)
    (hW4 : (Spec.arenaReadLink a1 a y 0 1 = 0 ∧ a5 = a4) ∨
           (Spec.arenaReadLink a1 a y 0 1 ≠ 0 ∧ ArenaLinkUpdated a4 a5 a (Spec.arenaReadLink a1 a y 0 1) 0 0 x))
    (hW5 : ArenaLinkUpdated a5 a6 a (Spec.arenaReadLink a5 a y 1 0) 1 1 0)
    (hW6 : ArenaU32Updated a6 a7 a x 2 aw)
    (hW7 : ArenaU32Updated a7 a8 a x 3 word) :
    let px := Spec.arenaReadLink a0 a x 0 0
    let ny0 := Spec.arenaReadLink a1 a y 0 1
    let py1 := Spec.arenaReadLink a5 a y 1 0
    let nx := if ny0 = 0 then x else px
    let naw := if ny0 = 0 then aw else Spec.arenaReadWidth a8 a px
    let nbw := Spec.arenaReadWidth a8 a py1
    let nwx := if ny0 = 0 then word else Spec.arenaReadWord a8 a px
    let nwy := Spec.arenaReadWord a8 a py1
    Spec.CoupledInv ⟨a8⟩ a v nodes len limit stop nx py1 naw nbw nwx nwy m (left - aw) := by
  rcases hC with ⟨hDisj, hLimLt, _, hT0, hAW0, _, _, hXLt, _, hEL0⟩
  have hT4 := arenaLinkUpdated_preserves_TapeInv hDisj hW3
    (arenaLinkUpdated_preserves_TapeInv hDisj hW2
      (arenaLinkUpdated_preserves_TapeInv hDisj hW1
        (arenaLinkUpdated_preserves_TapeInv hDisj hW0 hT0)))
  have hAW4 := arenaLinkUpdated_preserves_ArenaWordsValid hDisj hW3
    (arenaLinkUpdated_preserves_ArenaWordsValid hDisj hW2
      (arenaLinkUpdated_preserves_ArenaWordsValid hDisj hW1
        (arenaLinkUpdated_preserves_ArenaWordsValid hDisj hW0 hAW0)))
  have hWrd4 := arenaLinkUpdated_preserves_WordInTape hDisj hW3
    (arenaLinkUpdated_preserves_WordInTape hDisj hW2
      (arenaLinkUpdated_preserves_WordInTape hDisj hW1
        (arenaLinkUpdated_preserves_WordInTape hDisj hW0 hWord)))
  have ⟨hT5, hAW5, hWrd5⟩ :
      Spec.TapeInv ⟨a5⟩ v len limit stop ∧ Spec.ArenaWordsValid a5 a v nodes limit stop ∧
      Spec.WordInTape a5 v limit stop word := by
    rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
    · exact ⟨hT4, hAW4, hWrd4⟩
    · exact ⟨arenaLinkUpdated_preserves_TapeInv hDisj hUp hT4,
             arenaLinkUpdated_preserves_ArenaWordsValid hDisj hUp hAW4,
             arenaLinkUpdated_preserves_WordInTape hDisj hUp hWrd4⟩
  have hT6 := arenaLinkUpdated_preserves_TapeInv hDisj hW5 hT5
  have hAW6 := arenaLinkUpdated_preserves_ArenaWordsValid hDisj hW5 hAW5
  have hWrd6 := arenaLinkUpdated_preserves_WordInTape hDisj hW5 hWrd5
  have hT8 := arenaU32Updated_preserves_TapeInv hDisj hW7
    (arenaU32Updated_preserves_TapeInv hDisj hW6 hT6)
  have hWrd7 := arenaU32Updated_preserves_WordInTape hDisj hW6 hWrd6
  have hAW8 := arenaU32Updated_word_preserves_ArenaWordsValid hDisj hW7 hWrd7
    (arenaU32Updated_width_preserves_ArenaWordsValid hDisj hW6 hAW6)
  have hWrd8 := arenaU32Updated_preserves_WordInTape hDisj hW7 hWrd7
  have hEL8 := elimLists_preserve_aw_eq_bw hEL0 hLeftPos hNe hEq hW0 hW1 hW2 hW3 hW4 hW5 hW6 hW7
  dsimp only
  refine ⟨hDisj, hLimLt, hInv8, hT8, hAW8, ?_, hAW8 _ hPy1Lt, ?_, hPy1Lt, hEL8⟩
  · split
    · exact hWrd8
    · exact hAW8 _ hPxLt
  · split
    · exact hXLt
    · exact hPxLt

/-! ## Section 3: Factored MIR Execution of `body_17` (`eliminate_narrow_raw`) -/

/-- Loop-body prefix `bb7 → bb15` (stmt 17, before `switchInt` on `x == y`):
uses `elimLists_step_bounds` to prove `0 < w ∧ w ≤ left ∧ w - 1 < left` so the
`w.wrapping_sub(1) >= left` break guard (`bb13 → bb14`) NEVER trips! -/
theorem b17_iter_prefix {cm : CallerMemory} {m0 : MemoryState}
    {a v : PtrVal} {limitSv stopSv leftSv takenSv x y aw bw wx wy : ScalarVal}
    {nodes m : Nat}
    (hLeftW : leftSv.width = .i32) (hLeftS : leftSv.signed = false) (hLeftWf : leftSv.wf = true)
    (hTakW : takenSv.width = .isize) (hTakS : takenSv.signed = false) (hTakWf : takenSv.wf = true)
    (hXW : x.width = .i32) (hXS : x.signed = false) (hXWf : x.wf = true)
    (hYW : y.width = .i32) (hYS : y.signed = false) (hYWf : y.wf = true)
    (hAwW : aw.width = .i32) (hAwS : aw.signed = false) (hAwWf : aw.wf = true)
    (hBwW : bw.width = .i32) (hBwS : bw.signed = false) (hBwWf : bw.wf = true)
    (hLeftPos : 0 < leftSv.bits.toNat)
    (hEL : Spec.ElimListsInv m0.allocations a nodes x.bits.toNat y.bits.toNat
      aw.bits.toNat bw.bits.toNat m leftSv.bits.toNat) :
    ∃ (wSv left' taken' : ScalarVal),
      wSv.width = .i32 ∧ wSv.signed = false ∧ wSv.wf = true ∧
      wSv.bits.toNat = (if aw.bits.toNat < bw.bits.toNat then aw.bits.toNat else bw.bits.toNat) ∧
      0 < wSv.bits.toNat ∧ wSv.bits.toNat ≤ leftSv.bits.toNat ∧
      left'.width = .i32 ∧ left'.signed = false ∧ left'.wf = true ∧
      left'.bits.toNat = leftSv.bits.toNat - wSv.bits.toNat ∧
      left'.bits.toNat < leftSv.bits.toNat ∧
      taken'.width = .isize ∧ taken'.signed = false ∧ taken'.wf = true ∧
      SafeTraceTo (prog 17) Spec.safetyPre
        (stateV2 (frameV2 17 7 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.bool false)), .immediate (some (.scalar leftSv)), .immediate (some (.scalar takenSv)), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m0)
        (stateV2 (frameV2 17 15 17 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.bool false)), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), .immediate none, LocalSlot.dead, .immediate none, .immediate (some (.scalar wSv)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate (some .unit), .immediate (some (.bool (decide (x.bits.toNat = y.bits.toNat)))), .immediate none, .immediate none, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m0) := by
  have hBnd := elimLists_step_bounds hEL hLeftPos
  rcases hBnd with ⟨_, _, _, _, hAwPos, hAwLe, hBwPos, hBwLe, hWPos, hWLe, hWm1Lt⟩
  have hChkLeft := checkValV2_scalar_ok hLeftW hLeftS hLeftWf
  have hChkX := checkValV2_scalar_ok hXW hXS hXWf
  have hChkY := checkValV2_scalar_ok hYW hYS hYWf
  have hChkAw := checkValV2_scalar_ok hAwW hAwS hAwWf
  have hChkBw := checkValV2_scalar_ok hBwW hBwS hBwWf
  have hNe0 : evalBinOp .ne (.scalar leftSv) (.scalar ⟨.i32, false, BitVec.ofNat 128 0⟩) = .ok (.bool true) := by
    rw [evalBinOp_u32_ne_zero_sv hLeftW hLeftS hLeftWf]
    have : decide (leftSv.bits.toNat ≠ 0) = true := decide_eq_true (by omega)
    rw [this]
  have hLtAB := evalBinOp_u32_lt_sv hAwW hAwS hAwWf hBwW hBwS hBwWf
  have hEqXY := evalBinOp_u32_eq_sv hXW hXS hXWf hYW hYS hYWf
  rcases evalBinOp_usize_add_1_sv hTakW hTakS hTakWf with ⟨taken', hTakW', hTakS', hTakWf', hOpTak⟩
  have hChkTak' := checkValV2_scalar_ok hTakW' hTakS' hTakWf'
  let wSv : ScalarVal := if aw.bits.toNat < bw.bits.toNat then aw else bw
  have hWW : wSv.width = .i32 := by dsimp only [wSv]; split <;> assumption
  have hWS : wSv.signed = false := by dsimp only [wSv]; split <;> assumption
  have hWWf : wSv.wf = true := by dsimp only [wSv]; split <;> assumption
  have hWNat : wSv.bits.toNat = (if aw.bits.toNat < bw.bits.toNat then aw.bits.toNat else bw.bits.toNat) := by
    dsimp only [wSv]; split <;> rfl
  have hChkW := checkValV2_scalar_ok hWW hWS hWWf
  have hWPos' : 0 < wSv.bits.toNat := by rw [hWNat]; exact hWPos
  have hWLe' : wSv.bits.toNat ≤ leftSv.bits.toNat := by rw [hWNat]; exact hWLe
  have hWm1Lt' : wSv.bits.toNat - 1 < leftSv.bits.toNat := by rw [hWNat]; exact hWm1Lt
  -- bb7 -> bb12 (computes w = min(aw, bw) into _29)
  have hTo12 : SafeTraceTo (prog 17) Spec.safetyPre
      (stateV2 (frameV2 17 7 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.bool false)), .immediate (some (.scalar leftSv)), .immediate (some (.scalar takenSv)), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m0)
      (stateV2 (frameV2 17 12 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.bool false)), .immediate (some (.scalar leftSv)), .immediate (some (.scalar takenSv)), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), .immediate none, LocalSlot.dead, .immediate none, .immediate (some (.scalar wSv)), .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m0) := by
    s_live; s_live; s_copy hChkLeft
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hNe0); exact (checkValV2_bool true); rfl; rfl; rfl
    apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
    s_dead; s_live; s_copy rfl
    apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
    s_live; s_live; s_live; s_copy hChkAw; s_live; s_copy hChkBw
    s_binop hLtAB, (checkValV2_bool _)
    cases hCmp : decide (aw.bits.toNat < bw.bits.toNat) with
    | true =>
      have hLt : aw.bits.toNat < bw.bits.toNat := by simpa using hCmp
      have hWEq : wSv = aw := by dsimp only [wSv]; rw [ite_eq_left hLt]
      rw [hWEq]
      apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
      s_dead; s_dead; s_copy hChkAw; s_goto; exact .refl _
    | false =>
      have hGe : ¬(aw.bits.toNat < bw.bits.toNat) := by simpa using hCmp
      have hWEq : wSv = bw := by dsimp only [wSv]; rw [ite_eq_right hGe]
      rw [hWEq]
      apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
      s_dead; s_dead; s_copy hChkBw; s_goto; exact .refl _
  -- bb12 -> bb13 -> bb15 (wrapping_sub(w, 1) < left -> branch to bb15, never bb14!)
  rcases evalBinOp_u32_sub_exact_sv hWW hWS hWWf (b := ⟨.i32, false, BitVec.ofNat 128 1⟩) rfl rfl u32_const_wf_1 (by change 1 ≤ _; omega) with
    ⟨wm1, hM1W, hM1S, hM1Wf, hM1Nat, hOpM1⟩
  have hM1Nat' : wm1.bits.toNat = wSv.bits.toNat - 1 := hM1Nat
  have hGeFalse : evalBinOp .ge (.scalar wm1) (.scalar leftSv) = .ok (.bool false) := by
    rw [evalBinOp_u32_ge_sv hM1W hM1S hM1Wf hLeftW hLeftS hLeftWf, hM1Nat']
    have : decide (leftSv.bits.toNat ≤ wSv.bits.toNat - 1) = false := decide_eq_false (by omega)
    rw [this]
  rcases evalBinOp_u32_sub_exact_sv hLeftW hLeftS hLeftWf hWW hWS hWWf hWLe' with
    ⟨left', hLW', hLS', hLWf', hLNat', hOpL⟩
  have hChkLeft' := checkValV2_scalar_ok hLW' hLS' hLWf'
  have hChkM1 := checkValV2_scalar_ok hM1W hM1S hM1Wf
  refine ⟨wSv, left', taken', hWW, hWS, hWWf, hWNat, hWPos', hWLe',
    hLW', hLS', hLWf', hLNat', by omega, hTakW', hTakS', hTakWf', hTo12.trans ?_⟩
  -- bb12
  s_dead; s_live; s_live; s_live; s_live; s_copy hChkW
  apply step_sysroot_wrappingSub_u32 (v1 := .scalar wSv) (v2 := .scalar ⟨.i32, false, BitVec.ofNat 128 1⟩)
    (resV := .scalar wm1) rfl rfl rfl rfl rfl rfl
    (by rw [← truncateBits_u32_1]; rfl) hOpM1 (by unfold writePlaceV2 writePlaceDestV2; dsimp only; rw [hChkM1]; rfl)
  -- bb13 (ge is false -> bb15!)
  s_dead; s_live; s_copy hChkLeft
  s_binop hGeFalse, (checkValV2_bool false)
  apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
  -- bb15 (17 statements)
  s_dead; s_dead; s_copy rfl; s_dead; s_dead
  s_live; s_copy hChkW
  s_binop hOpL, hChkLeft'
  s_dead
  apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_isize_1]; rfl) hOpTak); exact hChkTak'; rfl; rfl; rfl
  s_live; s_live; s_live; s_copy hChkX; s_live; s_copy hChkY
  s_binop hEqXY, (checkValV2_bool _)
  exact .refl _

/-- Branch `x == y` (`bb16 → bb18 → bb7`): invokes `step_same_node_exec` and preserves `CoupledInv`. -/
theorem b17_branch_same {cm : CallerMemory} {m0 : MemoryState}
    {a v : PtrVal} {limitSv stopSv left' taken' x aw bw wx wy wSv : ScalarVal}
    {nodes len m left0 : Nat}
    (hAW : a.width = .isize)
    (hXW : x.width = .i32) (hXS : x.signed = false) (hXWf : x.wf = true)
    (hBoundA : a.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hLeftPos : 0 < left0)
    (hLeftEq : left'.bits.toNat = left0 - aw.bits.toNat)
    (hC0 : Spec.CoupledInv ⟨m0.allocations⟩ a v nodes len limitSv.bits.toNat stopSv.bits.toNat
      x.bits.toNat x.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat m left0) :
    ∃ (m2 : MemoryState) (nx ny naw nbw nwx nwy : ScalarVal),
      nx.width = .i32 ∧ nx.signed = false ∧ nx.wf = true ∧
      ny.width = .i32 ∧ ny.signed = false ∧ ny.wf = true ∧
      naw.width = .i32 ∧ naw.signed = false ∧ naw.wf = true ∧
      nbw.width = .i32 ∧ nbw.signed = false ∧ nbw.wf = true ∧
      nwx.width = .i32 ∧ nwx.signed = false ∧ nwx.wf = true ∧
      nwy.width = .i32 ∧ nwy.signed = false ∧ nwy.wf = true ∧
      Spec.CoupledInv ⟨m2.allocations⟩ a v nodes len limitSv.bits.toNat stopSv.bits.toNat
        nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
        m left'.bits.toNat ∧
      (∀ alloc, alloc ∈ m2.allocations → alloc.allocId ∈ allocIdsOf m0.allocations) ∧
      SafeTraceTo (prog 17) Spec.safetyPre
        (stateV2 (frameV2 17 16 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.bool false)), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), .immediate none, LocalSlot.dead, .immediate none, .immediate (some (.scalar wSv)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate (some .unit), .immediate none, .immediate none, .immediate none, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m0)
        (stateV2 (frameV2 17 7 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.bool false)), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar nx)), LocalSlot.dead, .immediate (some (.scalar ny)), LocalSlot.dead, .immediate (some (.scalar naw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nbw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nwx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nwy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m2) := by
  have hC0C := hC0
  rcases hC0 with ⟨_, _, hInv0, _, _, _, _, hXLt, _, _⟩
  have hChkA := checkValV2_arena hAW
  have hChkX := checkValV2_scalar_ok hXW hXS hXWf
  rcases step_same_node_exec (entryId := 17) (callers := _) (retDst? := some ⟨51, []⟩) (retTarget? := some 18)
      (cm := cm) (m0 := m0) hAW hXW hXS hXWf hBoundA hInv0 hXLt with
    ⟨nx, ny, naw, nbw, nwx, nwy, m1, m2, l13,
     hNxW, hNxS, hNxWf, hNxLt, hNyW, hNyS, hNyWf, hNyLt,
     hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
     hNwxW, hNwxS, hNwxWf, _, hNwyW, hNwyS, hNwyWf, _,
     hPxRd, hPyRd, hAwRd, hBwRd, hWxRd, hWyRd, hUp1, hUp2, hInv2, hIds, hSl, hDe, hChkR, hTr13⟩
  have hChkNx := checkValV2_scalar_ok hNxW hNxS hNxWf
  have hChkNy := checkValV2_scalar_ok hNyW hNyS hNyWf
  have hChkNaw := checkValV2_scalar_ok hNawW hNawS hNawWf
  have hChkNbw := checkValV2_scalar_ok hNbwW hNbwS hNbwWf
  have hChkNwx := checkValV2_scalar_ok hNwxW hNwxS hNwxWf
  have hChkNwy := checkValV2_scalar_ok hNwyW hNwyS hNwyWf
  have hC2 : Spec.CoupledInv ⟨m2.allocations⟩ a v nodes len limitSv.bits.toNat stopSv.bits.toNat
      nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
      m left'.bits.toNat := by
    rw [hLeftEq, hAwRd, hBwRd, hWxRd, hWyRd, hPxRd, hPyRd]
    exact coupled_preserve_same_node hC0C hLeftPos hInv2
      (by rw [← hPxRd]; exact hUp1) (by rw [← hPyRd]; exact hUp2)
      (by rw [← hPxRd]; exact hNxLt) (by rw [← hPyRd]; exact hNyLt)
  refine ⟨m2, nx, ny, naw, nbw, nwx, nwy,
    hNxW, hNxS, hNxWf, hNyW, hNyS, hNyWf, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
    hNwxW, hNwxS, hNwxWf, hNwyW, hNwyS, hNwyWf, hC2, hIds, ?_⟩
  -- bb16
  s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX
  s_call 13, Captured.body_13, 8, 27,
    (.tuple [.scalar nx, .scalar ny, .scalar naw, .scalar nbw, .scalar nwx, .scalar nwy]),
    [.tuple [.ptr a], .scalar x], l13,
    bodyCallAdmitted_13, rfl, (checkArgsMatch_arena_u32 hChkA hChkX),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_13]; exact ⟨nodes, limitSv.bits.toNat, hInv0, hXLt⟩)),
    hTr13, hSl, hDe, hChkR
  -- bb18 -> bb7
  s_dead; s_dead; s_nop
  s_live; s_copy hChkNx; s_live; s_copy hChkNy; s_live; s_copy hChkNaw
  s_live; s_copy hChkNbw; s_live; s_copy hChkNwx; s_live; s_copy hChkNwy; s_dead
  s_live; s_copy hChkNx; s_copy hChkNx; s_dead
  s_live; s_copy hChkNy; s_copy hChkNy; s_dead
  s_live; s_copy hChkNaw; s_copy hChkNaw; s_dead
  s_live; s_copy hChkNbw; s_copy hChkNbw; s_dead
  s_live; s_copy hChkNwx; s_copy hChkNwx; s_dead
  s_live; s_copy hChkNwy; s_copy hChkNwy; s_dead
  s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead
  s_goto; exact .refl _

/-- Branch `x ≠ y`, `aw < bw` (`bb20 → bb21 → bb28 → bb7`). -/
theorem b17_branch_lt {cm : CallerMemory} {m1 : MemoryState}
    {a v : PtrVal} {limitSv stop' left' taken' x y aw bw wx wy wSv wordSv : ScalarVal}
    {failed' : Bool} {nodes len m left0 : Nat}
    (hAW : a.width = .isize)
    (hXW : x.width = .i32) (hXS : x.signed = false) (hXWf : x.wf = true)
    (hYW : y.width = .i32) (hYS : y.signed = false) (hYWf : y.wf = true)
    (hAwW : aw.width = .i32) (hAwS : aw.signed = false) (hAwWf : aw.wf = true)
    (hBwW : bw.width = .i32) (hBwS : bw.signed = false) (hBwWf : bw.wf = true)
    (hWrdW : wordSv.width = .i32) (hWrdS : wordSv.signed = false) (hWrdWf : wordSv.wf = true)
    (hBoundA : a.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hLeftPos : 0 < left0) (hNe : x.bits.toNat ≠ y.bits.toNat) (hLt : aw.bits.toNat < bw.bits.toNat)
    (hLeftEq : left'.bits.toNat = left0 - aw.bits.toNat)
    (hC1 : Spec.CoupledInv ⟨m1.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
      x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat m left0)
    (hWord : Spec.WordInTape m1.allocations v limitSv.bits.toNat stop'.bits.toNat wordSv.bits.toNat) :
    ∃ (m2 : MemoryState) (nx naw nbw nwx : ScalarVal),
      nx.width = .i32 ∧ nx.signed = false ∧ nx.wf = true ∧
      naw.width = .i32 ∧ naw.signed = false ∧ naw.wf = true ∧
      nbw.width = .i32 ∧ nbw.signed = false ∧ nbw.wf = true ∧
      nwx.width = .i32 ∧ nwx.signed = false ∧ nwx.wf = true ∧
      Spec.CoupledInv ⟨m2.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
        nx.bits.toNat y.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat wy.bits.toNat
        m left'.bits.toNat ∧
      (∀ alloc, alloc ∈ m2.allocations → alloc.allocId ∈ allocIdsOf m1.allocations) ∧
      SafeTraceTo (prog 17) Spec.safetyPre
        (stateV2 (frameV2 17 20 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), .immediate none, LocalSlot.dead, .immediate none, .immediate (some (.scalar wSv)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wordSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m1)
        (stateV2 (frameV2 17 7 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar nx)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar naw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nbw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nwx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m2) := by
  have hC1C := hC1
  rcases hC1 with ⟨_, _, hInv1, _, _, _, _, hXLt, hYLt, _⟩
  have hWMod := wordInTape_mod_le hWord
  have hChkA := checkValV2_arena hAW
  have hChkX := checkValV2_scalar_ok hXW hXS hXWf
  have hChkY := checkValV2_scalar_ok hYW hYS hYWf
  have hChkAw := checkValV2_scalar_ok hAwW hAwS hAwWf
  have hChkBw := checkValV2_scalar_ok hBwW hBwS hBwWf
  have hChkWrd := checkValV2_scalar_ok hWrdW hWrdS hWrdWf
  rcases step_aw_lt_bw_exec (entryId := 17) (callers := _) (retDst? := some ⟨78, []⟩) (retTarget? := some 21)
      (cm := cm) (m0 := m1) hAW hXW hXS hXWf hYW hYS hYWf hAwW hAwS hAwWf hBwW hBwS hBwWf
      hWrdW hWrdS hWrdWf hBoundA hInv1 hXLt hYLt hWMod with
    ⟨nx, naw, nbw, nwx, _, _, _, _, _, _, m2, l14,
     hNxW, hNxS, hNxWf, hNxLt, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
     hNwxW, hNwxS, hNwxWf, _, hNbwSub, hData, hInv2, hIds, hSl, hDe, hChkR, hTr14⟩
  rcases hData with ⟨hNxE, hNawE, hNwxE, hW0, hW1, hW2, hW3, hW4, hW5, hW6⟩
  have hPxLt : Spec.arenaReadLink m1.allocations a x.bits.toNat 0 0 < nodes := by
    rcases prev_exec (entryId := 17) (callers := []) (cm := cm) (m := m1)
        (id := x) (side := ⟨.isize, false, BitVec.ofNat 128 0⟩) (retDst? := none) (retTarget? := none)
        hAW hXW hXS hXWf rfl rfl isize_const_wf_0 hBoundA hInv1 hXLt (by decide) with
      ⟨p, _, _, _, _, hLt, hRd, _⟩
    exact (show p.bits.toNat = Spec.arenaReadLink m1.allocations a x.bits.toNat 0 0 from hRd) ▸ hLt
  have hC2 : Spec.CoupledInv ⟨m2.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
      nx.bits.toNat y.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat wy.bits.toNat
      m left'.bits.toNat := by
    rw [hLeftEq, hNxE, hNawE, hNwxE, hNbwSub (by omega)]
    exact coupled_preserve_aw_lt_bw hC1C hWord hLeftPos hNe hLt hInv2 hPxLt hW0 hW1 hW2 hW3 hW4 hW5 hW6
  have hChkNx := checkValV2_scalar_ok hNxW hNxS hNxWf
  have hChkNaw := checkValV2_scalar_ok hNawW hNawS hNawWf
  have hChkNbw := checkValV2_scalar_ok hNbwW hNbwS hNbwWf
  have hChkNwx := checkValV2_scalar_ok hNwxW hNwxS hNwxWf
  refine ⟨m2, nx, naw, nbw, nwx, hNxW, hNxS, hNxWf, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
    hNwxW, hNwxS, hNwxWf, hC2, hIds, ?_⟩
  -- bb20
  s_dead; s_dead; s_live
  s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkY
  s_live; s_copy hChkAw; s_live; s_copy hChkBw; s_live; s_copy hChkWrd
  s_call 14, Captured.body_14, 17, 4,
    (.tuple [.scalar nx, .scalar naw, .scalar nbw, .scalar nwx]),
    [.tuple [.ptr a], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar wordSv], l14,
    bodyCallAdmitted_14, rfl, (checkArgsMatch_b14 hChkA hChkX hChkY hChkAw hChkBw hChkWrd),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_14]; exact ⟨nodes, limitSv.bits.toNat, hInv1, hXLt, hYLt, hWMod⟩)),
    hTr14, hSl, hDe, hChkR
  -- bb21 -> bb28 -> bb7
  s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_nop
  s_live; s_copy hChkNx; s_live; s_copy hChkNaw; s_live; s_copy hChkNbw; s_live; s_copy hChkNwx; s_dead
  s_live; s_copy hChkNx; s_copy hChkNx; s_dead
  s_live; s_copy hChkNaw; s_copy hChkNaw; s_dead
  s_live; s_copy hChkNbw; s_copy hChkNbw; s_dead
  s_live; s_copy hChkNwx; s_copy hChkNwx; s_dead
  s_copy rfl
  s_dead; s_dead; s_dead; s_dead; s_goto
  s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_goto
  exact .refl _

/-- Branch `x ≠ y`, `aw > bw` (`bb23 → bb24 → bb27 → bb28 → bb7`). -/
theorem b17_branch_gt {cm : CallerMemory} {m1 : MemoryState}
    {a v : PtrVal} {limitSv stop' left' taken' x y aw bw wx wy wSv wordSv : ScalarVal}
    {failed' : Bool} {nodes len m left0 : Nat}
    (hAW : a.width = .isize)
    (hXW : x.width = .i32) (hXS : x.signed = false) (hXWf : x.wf = true)
    (hYW : y.width = .i32) (hYS : y.signed = false) (hYWf : y.wf = true)
    (hAwW : aw.width = .i32) (hAwS : aw.signed = false) (hAwWf : aw.wf = true)
    (hBwW : bw.width = .i32) (hBwS : bw.signed = false) (hBwWf : bw.wf = true)
    (hWrdW : wordSv.width = .i32) (hWrdS : wordSv.signed = false) (hWrdWf : wordSv.wf = true)
    (hBoundA : a.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hLeftPos : 0 < left0) (hNe : x.bits.toNat ≠ y.bits.toNat) (hGt : bw.bits.toNat < aw.bits.toNat)
    (hLeftEq : left'.bits.toNat = left0 - bw.bits.toNat)
    (hC1 : Spec.CoupledInv ⟨m1.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
      x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat m left0)
    (hWord : Spec.WordInTape m1.allocations v limitSv.bits.toNat stop'.bits.toNat wordSv.bits.toNat) :
    ∃ (m2 : MemoryState) (ny naw nbw nwy : ScalarVal),
      ny.width = .i32 ∧ ny.signed = false ∧ ny.wf = true ∧
      naw.width = .i32 ∧ naw.signed = false ∧ naw.wf = true ∧
      nbw.width = .i32 ∧ nbw.signed = false ∧ nbw.wf = true ∧
      nwy.width = .i32 ∧ nwy.signed = false ∧ nwy.wf = true ∧
      Spec.CoupledInv ⟨m2.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
        x.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat wx.bits.toNat nwy.bits.toNat
        m left'.bits.toNat ∧
      (∀ alloc, alloc ∈ m2.allocations → alloc.allocId ∈ allocIdsOf m1.allocations) ∧
      SafeTraceTo (prog 17) Spec.safetyPre
        (stateV2 (frameV2 17 23 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), .immediate none, LocalSlot.dead, .immediate none, .immediate (some (.scalar wSv)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wordSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m1)
        (stateV2 (frameV2 17 7 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar ny)), LocalSlot.dead, .immediate (some (.scalar naw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nbw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nwy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m2) := by
  have hC1C := hC1
  rcases hC1 with ⟨_, _, hInv1, _, _, _, _, hXLt, hYLt, _⟩
  have hWMod := wordInTape_mod_le hWord
  have hChkA := checkValV2_arena hAW
  have hChkX := checkValV2_scalar_ok hXW hXS hXWf
  have hChkY := checkValV2_scalar_ok hYW hYS hYWf
  have hChkAw := checkValV2_scalar_ok hAwW hAwS hAwWf
  have hChkBw := checkValV2_scalar_ok hBwW hBwS hBwWf
  have hChkWrd := checkValV2_scalar_ok hWrdW hWrdS hWrdWf
  rcases step_aw_gt_bw_exec (entryId := 17) (callers := _) (retDst? := some ⟨96, []⟩) (retTarget? := some 24)
      (cm := cm) (m0 := m1) hAW hXW hXS hXWf hYW hYS hYWf hAwW hAwS hAwWf hBwW hBwS hBwWf
      hWrdW hWrdS hWrdWf hBoundA hInv1 hXLt hYLt hWMod with
    ⟨ny, naw, nbw, nwy, _, _, _, _, _, _, m2, l15,
     hNyW, hNyS, hNyWf, hNyLt, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
     hNwyW, hNwyS, hNwyWf, _, hNawSub, hData, hInv2, hIds, hSl, hDe, hChkR, hTr15⟩
  rcases hData with ⟨hNyE, hNbwE, hNwyE, hW0, hW1, hW2, hW3, hW4, hW5, hW6⟩
  have hPyLt : Spec.arenaReadLink m1.allocations a y.bits.toNat 1 0 < nodes := by
    rcases prev_exec (entryId := 17) (callers := []) (cm := cm) (m := m1)
        (id := y) (side := ⟨.isize, false, BitVec.ofNat 128 1⟩) (retDst? := none) (retTarget? := none)
        hAW hYW hYS hYWf rfl rfl isize_const_wf_1 hBoundA hInv1 hYLt (by decide) with
      ⟨p, _, _, _, _, hLt, hRd, _⟩
    exact (show p.bits.toNat = Spec.arenaReadLink m1.allocations a y.bits.toNat 1 0 from hRd) ▸ hLt
  have hC2 : Spec.CoupledInv ⟨m2.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
      x.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat wx.bits.toNat nwy.bits.toNat
      m left'.bits.toNat := by
    rw [hLeftEq, hNyE, hNbwE, hNwyE, hNawSub (by omega)]
    exact coupled_preserve_aw_gt_bw hC1C hWord hLeftPos hNe hGt hInv2 hPyLt hW0 hW1 hW2 hW3 hW4 hW5 hW6
  have hChkNy := checkValV2_scalar_ok hNyW hNyS hNyWf
  have hChkNaw := checkValV2_scalar_ok hNawW hNawS hNawWf
  have hChkNbw := checkValV2_scalar_ok hNbwW hNbwS hNbwWf
  have hChkNwy := checkValV2_scalar_ok hNwyW hNwyS hNwyWf
  refine ⟨m2, ny, naw, nbw, nwy, hNyW, hNyS, hNyWf, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
    hNwyW, hNwyS, hNwyWf, hC2, hIds, ?_⟩
  -- bb23
  s_dead; s_dead; s_live
  s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkY
  s_live; s_copy hChkAw; s_live; s_copy hChkBw; s_live; s_copy hChkWrd
  s_call 15, Captured.body_15, 17, 4,
    (.tuple [.scalar ny, .scalar naw, .scalar nbw, .scalar nwy]),
    [.tuple [.ptr a], .scalar x, .scalar y, .scalar aw, .scalar bw, .scalar wordSv], l15,
    bodyCallAdmitted_15, rfl, (checkArgsMatch_b14 hChkA hChkX hChkY hChkAw hChkBw hChkWrd),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_15]; exact ⟨nodes, limitSv.bits.toNat, hInv1, hXLt, hYLt, hWMod⟩)),
    hTr15, hSl, hDe, hChkR
  -- bb24 -> bb27 -> bb28 -> bb7
  s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_nop
  s_live; s_copy hChkNy; s_live; s_copy hChkNaw; s_live; s_copy hChkNbw; s_live; s_copy hChkNwy; s_dead
  s_live; s_copy hChkNy; s_copy hChkNy; s_dead
  s_live; s_copy hChkNaw; s_copy hChkNaw; s_dead
  s_live; s_copy hChkNbw; s_copy hChkNbw; s_dead
  s_live; s_copy hChkNwy; s_copy hChkNwy; s_dead
  s_copy rfl
  s_dead; s_dead; s_dead; s_dead; s_goto
  s_dead; s_goto
  s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_goto
  exact .refl _

/-- Branch `x ≠ y`, `aw == bw` (`bb25 → bb26 → bb27 → bb28 → bb7`). -/
theorem b17_branch_eq {cm : CallerMemory} {m1 : MemoryState}
    {a v : PtrVal} {limitSv stop' left' taken' x y aw bw wx wy wSv wordSv : ScalarVal}
    {failed' : Bool} {nodes len m left0 : Nat}
    (hAW : a.width = .isize)
    (hXW : x.width = .i32) (hXS : x.signed = false) (hXWf : x.wf = true)
    (hYW : y.width = .i32) (hYS : y.signed = false) (hYWf : y.wf = true)
    (hAwW : aw.width = .i32) (hAwS : aw.signed = false) (hAwWf : aw.wf = true)
    (hWrdW : wordSv.width = .i32) (hWrdS : wordSv.signed = false) (hWrdWf : wordSv.wf = true)
    (hBoundA : a.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hLeftPos : 0 < left0) (hNe : x.bits.toNat ≠ y.bits.toNat) (hEq : aw.bits.toNat = bw.bits.toNat)
    (hLeftEq : left'.bits.toNat = left0 - aw.bits.toNat)
    (hC1 : Spec.CoupledInv ⟨m1.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
      x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat m left0)
    (hWord : Spec.WordInTape m1.allocations v limitSv.bits.toNat stop'.bits.toNat wordSv.bits.toNat) :
    ∃ (m2 : MemoryState) (nx ny naw nbw nwx nwy : ScalarVal),
      nx.width = .i32 ∧ nx.signed = false ∧ nx.wf = true ∧
      ny.width = .i32 ∧ ny.signed = false ∧ ny.wf = true ∧
      naw.width = .i32 ∧ naw.signed = false ∧ naw.wf = true ∧
      nbw.width = .i32 ∧ nbw.signed = false ∧ nbw.wf = true ∧
      nwx.width = .i32 ∧ nwx.signed = false ∧ nwx.wf = true ∧
      nwy.width = .i32 ∧ nwy.signed = false ∧ nwy.wf = true ∧
      Spec.CoupledInv ⟨m2.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
        nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
        m left'.bits.toNat ∧
      (∀ alloc, alloc ∈ m2.allocations → alloc.allocId ∈ allocIdsOf m1.allocations) ∧
      SafeTraceTo (prog 17) Spec.safetyPre
        (stateV2 (frameV2 17 25 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), .immediate none, LocalSlot.dead, .immediate none, .immediate (some (.scalar wSv)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wordSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m1)
        (stateV2 (frameV2 17 7 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar nx)), LocalSlot.dead, .immediate (some (.scalar ny)), LocalSlot.dead, .immediate (some (.scalar naw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nbw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nwx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nwy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m2) := by
  have hC1C := hC1
  rcases hC1 with ⟨_, _, hInv1, _, _, _, _, hXLt, hYLt, _⟩
  have hWMod := wordInTape_mod_le hWord
  have hChkA := checkValV2_arena hAW
  have hChkX := checkValV2_scalar_ok hXW hXS hXWf
  have hChkY := checkValV2_scalar_ok hYW hYS hYWf
  have hChkAw := checkValV2_scalar_ok hAwW hAwS hAwWf
  have hChkWrd := checkValV2_scalar_ok hWrdW hWrdS hWrdWf
  rcases step_aw_eq_bw_exec (entryId := 17) (callers := _) (retDst? := some ⟨113, []⟩) (retTarget? := some 26)
      (cm := cm) (m0 := m1) hAW hXW hXS hXWf hYW hYS hYWf hAwW hAwS hAwWf
      hWrdW hWrdS hWrdWf hBoundA hInv1 hXLt hYLt hWMod with
    ⟨nx, ny, naw, nbw, nwx, nwy, _, _, _, _, _, _, _, m2, l16,
     hNxW, hNxS, hNxWf, hNxLt, hNyW, hNyS, hNyWf, hNyLt,
     hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
     hNwxW, hNwxS, hNwxWf, _, hNwyW, hNwyS, hNwyWf, _,
     hData, hInv2, hIds, hSl, hDe, hChkR, hTr16⟩
  rcases hData with ⟨hNxE, hNyE, hNawE, hNbwE, hNwxE, hNwyE, hW0, hW1, hW2, hW3, hW4, hW5, hW6, hW7⟩
  have hPxLt : Spec.arenaReadLink m1.allocations a x.bits.toNat 0 0 < nodes := by
    rcases prev_exec (entryId := 17) (callers := []) (cm := cm) (m := m1)
        (id := x) (side := ⟨.isize, false, BitVec.ofNat 128 0⟩) (retDst? := none) (retTarget? := none)
        hAW hXW hXS hXWf rfl rfl isize_const_wf_0 hBoundA hInv1 hXLt (by decide) with
      ⟨p, _, _, _, _, hLt, hRd, _⟩
    exact (show p.bits.toNat = Spec.arenaReadLink m1.allocations a x.bits.toNat 0 0 from hRd) ▸ hLt
  have hC2 : Spec.CoupledInv ⟨m2.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
      nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
      m left'.bits.toNat := by
    rw [hLeftEq, hNxE, hNyE, hNawE, hNbwE, hNwxE, hNwyE]
    exact coupled_preserve_aw_eq_bw hC1C hWord hLeftPos hNe hEq hInv2 hPxLt (by rw [← hNyE]; exact hNyLt)
      hW0 hW1 hW2 hW3 hW4 hW5 hW6 hW7
  have hChkNx := checkValV2_scalar_ok hNxW hNxS hNxWf
  have hChkNy := checkValV2_scalar_ok hNyW hNyS hNyWf
  have hChkNaw := checkValV2_scalar_ok hNawW hNawS hNawWf
  have hChkNbw := checkValV2_scalar_ok hNbwW hNbwS hNbwWf
  have hChkNwx := checkValV2_scalar_ok hNwxW hNwxS hNwxWf
  have hChkNwy := checkValV2_scalar_ok hNwyW hNwyS hNwyWf
  refine ⟨m2, nx, ny, naw, nbw, nwx, nwy,
    hNxW, hNxS, hNxWf, hNyW, hNyS, hNyWf, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
    hNwxW, hNwxS, hNwxWf, hNwyW, hNwyS, hNwyWf, hC2, hIds, ?_⟩
  -- bb25
  s_dead; s_dead; s_live
  s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkY
  s_live; s_copy hChkAw; s_live; s_copy hChkWrd
  s_call 16, Captured.body_16, 22, 30,
    (.tuple [.scalar nx, .scalar ny, .scalar naw, .scalar nbw, .scalar nwx, .scalar nwy]),
    [.tuple [.ptr a], .scalar x, .scalar y, .scalar aw, .scalar wordSv], l16,
    bodyCallAdmitted_16, rfl, (checkArgsMatch_b16 hChkA hChkX hChkY hChkAw hChkWrd),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_16]; exact ⟨nodes, limitSv.bits.toNat, hInv1, hXLt, hYLt, hWMod⟩)),
    hTr16, hSl, hDe, hChkR
  -- bb26 -> bb27 -> bb28 -> bb7
  s_dead; s_dead; s_dead; s_dead; s_dead; s_nop
  s_live; s_copy hChkNx; s_live; s_copy hChkNy; s_live; s_copy hChkNaw
  s_live; s_copy hChkNbw; s_live; s_copy hChkNwx; s_live; s_copy hChkNwy; s_dead
  s_live; s_copy hChkNx; s_copy hChkNx; s_dead
  s_live; s_copy hChkNy; s_copy hChkNy; s_dead
  s_live; s_copy hChkNaw; s_copy hChkNaw; s_dead
  s_live; s_copy hChkNbw; s_copy hChkNbw; s_dead
  s_live; s_copy hChkNwx; s_copy hChkNwx; s_dead
  s_live; s_copy hChkNwy; s_copy hChkNwy; s_dead
  s_copy rfl
  s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_goto
  s_dead; s_goto
  s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_dead; s_goto
  exact .refl _

/-- One full iteration of `eliminate_narrow_raw` (`bb7 → bb7`) under `left > 0`, `failed = false`,
and `CoupledInv`: strictly decreases `left`, monotonically advances `stop`, and preserves `CoupledInv`. -/
theorem elim_loop_iter {cm : CallerMemory} {m0 : MemoryState}
    {a v : PtrVal} {limitSv stopSv leftSv takenSv x y aw bw wx wy : ScalarVal}
    {nodes len m : Nat}
    (hAW : a.width = .isize) (hVW : v.width = .isize)
    (hLimW : limitSv.width = .isize) (hLimS : limitSv.signed = false) (hLimWf : limitSv.wf = true)
    (hStopW : stopSv.width = .isize) (hStopS : stopSv.signed = false) (hStopWf : stopSv.wf = true)
    (hLeftW : leftSv.width = .i32) (hLeftS : leftSv.signed = false) (hLeftWf : leftSv.wf = true)
    (hTakW : takenSv.width = .isize) (hTakS : takenSv.signed = false) (hTakWf : takenSv.wf = true)
    (hXW : x.width = .i32) (hXS : x.signed = false) (hXWf : x.wf = true)
    (hYW : y.width = .i32) (hYS : y.signed = false) (hYWf : y.wf = true)
    (hAwW : aw.width = .i32) (hAwS : aw.signed = false) (hAwWf : aw.wf = true)
    (hBwW : bw.width = .i32) (hBwS : bw.signed = false) (hBwWf : bw.wf = true)
    (hWxW : wx.width = .i32) (hWxS : wx.signed = false) (hWxWf : wx.wf = true)
    (hWyW : wy.width = .i32) (hWyS : wy.signed = false) (hWyWf : wy.wf = true)
    (hBoundA : a.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hBoundV : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hLeftPos : 0 < leftSv.bits.toNat)
    (hC0 : Spec.CoupledInv ⟨m0.allocations⟩ a v nodes len limitSv.bits.toNat stopSv.bits.toNat
      x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
      m leftSv.bits.toNat) :
    ∃ (m' : MemoryState) (stop' left' taken' nx ny naw nbw nwx nwy : ScalarVal) (failed' : Bool),
      stop'.width = .isize ∧ stop'.signed = false ∧ stop'.wf = true ∧
      left'.width = .i32 ∧ left'.signed = false ∧ left'.wf = true ∧
      taken'.width = .isize ∧ taken'.signed = false ∧ taken'.wf = true ∧
      nx.width = .i32 ∧ nx.signed = false ∧ nx.wf = true ∧
      ny.width = .i32 ∧ ny.signed = false ∧ ny.wf = true ∧
      naw.width = .i32 ∧ naw.signed = false ∧ naw.wf = true ∧
      nbw.width = .i32 ∧ nbw.signed = false ∧ nbw.wf = true ∧
      nwx.width = .i32 ∧ nwx.signed = false ∧ nwx.wf = true ∧
      nwy.width = .i32 ∧ nwy.signed = false ∧ nwy.wf = true ∧
      stopSv.bits.toNat ≤ stop'.bits.toNat ∧
      left'.bits.toNat < leftSv.bits.toNat ∧
      Spec.CoupledInv ⟨m'.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
        nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
        m left'.bits.toNat ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m0.allocations) ∧
      SafeTraceTo (prog 17) Spec.safetyPre
        (stateV2 (frameV2 17 7 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.bool false)), .immediate (some (.scalar leftSv)), .immediate (some (.scalar takenSv)), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m0)
        (stateV2 (frameV2 17 7 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar nx)), LocalSlot.dead, .immediate (some (.scalar ny)), LocalSlot.dead, .immediate (some (.scalar naw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nbw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nwx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nwy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m') := by
  have hC0C := hC0
  rcases hC0 with ⟨_, hLimLt, _, hT0, _, hWxIn, hWyIn, _, _, hEL0⟩
  rcases b17_iter_prefix hLeftW hLeftS hLeftWf hTakW hTakS hTakWf hXW hXS hXWf hYW hYS hYWf
      hAwW hAwS hAwWf hBwW hBwS hBwWf hLeftPos hEL0 with
    ⟨wSv, left', taken', _, _, _, hWNat, _, _, hLW', hLS', hLWf', hLNat', hLLt,
     hTakW', hTakS', hTakWf', hPre⟩
  cases hXY : decide (x.bits.toNat = y.bits.toNat) with
  | true =>
    have hEqXY : x.bits.toNat = y.bits.toNat := by simpa using hXY
    have hXEqY : x = y := by
      cases x with | mk w1 s1 b1 => cases y with | mk w2 s2 b2 =>
      dsimp only at hXW hXS hYW hYS hEqXY; subst hXW hXS hYW hYS
      congr 1; apply BitVec.eq_of_toFin_eq; exact Fin.ext hEqXY
    subst hXEqY
    rw [hXY] at hPre
    have hAB : aw.bits.toNat = bw.bits.toNat := by
      rcases hEL0 with ⟨_, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, hEq⟩; exact hEq rfl
    have hWEq : wSv.bits.toNat = aw.bits.toNat := by rw [hWNat, ite_eq_right (by omega)]; exact hAB.symm
    rcases b17_branch_same hAW hXW hXS hXWf hBoundA hLeftPos (by rw [hLNat', hWEq]) hC0C with
      ⟨m2, nx, ny, naw, nbw, nwx, nwy, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12,
       h13, h14, h15, h16, h17, h18, hC2, hIds, hBr⟩
    refine ⟨m2, stopSv, left', taken', nx, ny, naw, nbw, nwx, nwy, false,
      hStopW, hStopS, hStopWf, hLW', hLS', hLWf', hTakW', hTakS', hTakWf',
      h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15, h16, h17, h18,
      Nat.le_refl _, hLLt, hC2, hIds, hPre.trans ?_⟩
    apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
    exact hBr
  | false =>
    have hNeXY : x.bits.toNat ≠ y.bits.toNat := by simpa using hXY
    rw [hXY] at hPre
    have hChkV := checkValV2_ptr_mut_u8 hVW
    have hChkLim := checkValV2_scalar_ok hLimW hLimS hLimWf
    have hChkStop := checkValV2_scalar_ok hStopW hStopS hStopWf
    have hChkWx := checkValV2_scalar_ok hWxW hWxS hWxWf
    have hChkWy := checkValV2_scalar_ok hWyW hWyS hWyWf
    have hChkAw := checkValV2_scalar_ok hAwW hAwS hAwWf
    have hChkBw := checkValV2_scalar_ok hBwW hBwS hBwWf
    rcases join_word_exec (entryId := 17) (callers := _) (retDst? := some ⟨63, []⟩) (retTarget? := some 19)
        (cm := cm) (m := m0) hVW hLimW hLimS hLimWf hStopW hStopS hStopWf
        hWxW hWxS hWxWf hWyW hWyS hWyWf hBoundV hLimLt hT0 hWxIn hWyIn with
      ⟨wordSv, stop', failed', m1, l12, hWrdW, hWrdS, hWrdWf, hStW', hStS', hStWf',
       hStLe, hT1, hWord1, hFrame, hIds01, hSl12, hDe12, hChkJ, hTr12⟩
    have ⟨hC1, hWord1'⟩ := coupled_frame_join_word hC0C hStLe hT1 hFrame hWord1
    have hChkWrd := checkValV2_scalar_ok hWrdW hWrdS hWrdWf
    have hChkSt' := checkValV2_scalar_ok hStW' hStS' hStWf'
    have hLtAB := evalBinOp_u32_lt_sv hAwW hAwS hAwWf hBwW hBwS hBwWf
    have hGtAB := evalBinOp_u32_gt_sv hAwW hAwS hAwWf hBwW hBwS hBwWf
    -- bb15(switch false) -> bb17 -> join_word -> bb19 (before switchInt on aw < bw)
    have hTo19 : SafeTraceTo (prog 17) Spec.safetyPre
        (stateV2 (frameV2 17 15 17 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.bool false)), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), .immediate none, LocalSlot.dead, .immediate none, .immediate (some (.scalar wSv)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate (some .unit), .immediate (some (.bool false)), .immediate none, .immediate none, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m0)
        (stateV2 (frameV2 17 19 27 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), .immediate none, LocalSlot.dead, .immediate none, .immediate (some (.scalar wSv)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wordSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some (.bool (decide (aw.bits.toNat < bw.bits.toNat)))), .immediate none, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m1) := by
      apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
      -- bb17
      s_dead; s_dead; s_copy rfl; s_dead; s_dead
      s_live; s_live; s_copy hChkV; s_live; s_copy hChkLim; s_live; s_copy hChkStop
      s_live; s_copy hChkWx; s_live; s_copy hChkWy
      s_call 12, Captured.body_12, 16, 1,
        (.tuple [.scalar wordSv, .scalar stop', .bool failed']),
        [.ptr v, .scalar limitSv, .scalar stopSv, .scalar wx, .scalar wy], l12,
        bodyCallAdmitted_12, rfl, (checkArgsMatch_b12 hChkV hChkLim hChkStop hChkWx hChkWy),
        (callGuard_single rfl rfl rfl (by rw [safetyPre_body_12]; exact ⟨len, hLimLt, hT0, hWxIn, hWyIn⟩)),
        hTr12, hSl12, hDe12, hChkJ
      -- bb19
      s_dead; s_dead; s_dead; s_dead; s_dead; s_nop
      s_live; s_copy hChkWrd; s_live; s_copy hChkSt'; s_live; s_copy (checkValV2_bool failed'); s_dead
      s_live; s_copy hChkSt'; s_copy hChkSt'; s_dead
      s_live; s_copy (checkValV2_bool failed'); s_copy (checkValV2_bool failed'); s_dead
      s_live; s_live; s_copy hChkAw; s_live; s_copy hChkBw
      s_binop hLtAB, (checkValV2_bool _)
      exact .refl _
    cases hCmpLt : decide (aw.bits.toNat < bw.bits.toNat) with
    | true =>
      have hLt : aw.bits.toNat < bw.bits.toNat := by simpa using hCmpLt
      rw [hCmpLt] at hTo19
      have hWEq : wSv.bits.toNat = aw.bits.toNat := by rw [hWNat, ite_eq_left hLt]
      rcases b17_branch_lt hAW hXW hXS hXWf hYW hYS hYWf hAwW hAwS hAwWf hBwW hBwS hBwWf
          hWrdW hWrdS hWrdWf hBoundA hLeftPos hNeXY hLt (by rw [hLNat', hWEq]) hC1 hWord1' with
        ⟨m2, nx, naw, nbw, nwx, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, hC2, hIds12, hBr⟩
      refine ⟨m2, stop', left', taken', nx, y, naw, nbw, nwx, wy, failed',
        hStW', hStS', hStWf', hLW', hLS', hLWf', hTakW', hTakS', hTakWf',
        h1, h2, h3, hYW, hYS, hYWf, h4, h5, h6, h7, h8, h9, h10, h11, h12, hWyW, hWyS, hWyWf,
        hStLe, hLLt, hC2, allocIds_trans hIds01 hIds12, (hPre.trans hTo19).trans ?_⟩
      apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
      exact hBr
    | false =>
      have hNotLt : ¬(aw.bits.toNat < bw.bits.toNat) := by simpa using hCmpLt
      rw [hCmpLt] at hTo19
      have hWEq : wSv.bits.toNat = bw.bits.toNat := by rw [hWNat, ite_eq_right hNotLt]
      cases hCmpGt : decide (bw.bits.toNat < aw.bits.toNat) with
      | true =>
        have hGt : bw.bits.toNat < aw.bits.toNat := by simpa using hCmpGt
        rw [hCmpGt] at hGtAB
        rcases b17_branch_gt hAW hXW hXS hXWf hYW hYS hYWf hAwW hAwS hAwWf hBwW hBwS hBwWf
            hWrdW hWrdS hWrdWf hBoundA hLeftPos hNeXY hGt (by rw [hLNat', hWEq]) hC1 hWord1' with
          ⟨m2, ny, naw, nbw, nwy, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, hC2, hIds12, hBr⟩
        refine ⟨m2, stop', left', taken', x, ny, naw, nbw, wx, nwy, failed',
          hStW', hStS', hStWf', hLW', hLS', hLWf', hTakW', hTakS', hTakWf',
          hXW, hXS, hXWf, h1, h2, h3, h4, h5, h6, h7, h8, h9, hWxW, hWxS, hWxWf, h10, h11, h12,
          hStLe, hLLt, hC2, allocIds_trans hIds01 hIds12, (hPre.trans hTo19).trans ?_⟩
        apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
        s_dead; s_dead; s_live; s_live; s_copy hChkAw; s_live; s_copy hChkBw
        s_binop hGtAB, (checkValV2_bool true)
        apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
        exact hBr
      | false =>
        have hNotGt : ¬(bw.bits.toNat < aw.bits.toNat) := by simpa using hCmpGt
        have hEqAB : aw.bits.toNat = bw.bits.toNat := by omega
        rw [hCmpGt] at hGtAB
        rcases b17_branch_eq hAW hXW hXS hXWf hYW hYS hYWf hAwW hAwS hAwWf
            hWrdW hWrdS hWrdWf hBoundA hLeftPos hNeXY hEqAB (by rw [hLNat', hWEq, hEqAB]) hC1 hWord1' with
          ⟨m2, nx, ny, naw, nbw, nwx, nwy, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12,
           h13, h14, h15, h16, h17, h18, hC2, hIds12, hBr⟩
        refine ⟨m2, stop', left', taken', nx, ny, naw, nbw, nwx, nwy, failed',
          hStW', hStS', hStWf', hLW', hLS', hLWf', hTakW', hTakS', hTakWf',
          h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15, h16, h17, h18,
          hStLe, hLLt, hC2, allocIds_trans hIds01 hIds12, (hPre.trans hTo19).trans ?_⟩
        apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
        s_dead; s_dead; s_live; s_live; s_copy hChkAw; s_live; s_copy hChkBw
        s_binop hGtAB, (checkValV2_bool false)
        apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
        exact hBr

/-- Termination of the `while left != 0 && !failed` loop (`bb7 → bb31`, stmt 3) by strong
induction on `left : Nat`, guaranteeing `left' = 0 ∨ failed' = true` at loop exit! -/
theorem elim_loop_run (fuel : Nat) :
    ∀ (cm : CallerMemory) (m0 : MemoryState)
      (a v : PtrVal) (limitSv stopSv leftSv takenSv x y aw bw wx wy : ScalarVal)
      (failed : Bool) (nodes len m : Nat),
      leftSv.bits.toNat = fuel →
      a.width = .isize → v.width = .isize →
      limitSv.width = .isize → limitSv.signed = false → limitSv.wf = true →
      stopSv.width = .isize → stopSv.signed = false → stopSv.wf = true →
      leftSv.width = .i32 → leftSv.signed = false → leftSv.wf = true →
      takenSv.width = .isize → takenSv.signed = false → takenSv.wf = true →
      x.width = .i32 → x.signed = false → x.wf = true →
      y.width = .i32 → y.signed = false → y.wf = true →
      aw.width = .i32 → aw.signed = false → aw.wf = true →
      bw.width = .i32 → bw.signed = false → bw.wf = true →
      wx.width = .i32 → wx.signed = false → wx.wf = true →
      wy.width = .i32 → wy.signed = false → wy.wf = true →
      a.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64 →
      v.offsetBytes.toNat + len < Nat.pow 2 64 →
      Spec.CoupledInv ⟨m0.allocations⟩ a v nodes len limitSv.bits.toNat stopSv.bits.toNat
        x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
        m leftSv.bits.toNat →
      ∃ (m' : MemoryState) (stop' left' taken' nx ny naw nbw nwx nwy : ScalarVal) (failed' : Bool),
        stop'.width = .isize ∧ stop'.signed = false ∧ stop'.wf = true ∧
        left'.width = .i32 ∧ left'.signed = false ∧ left'.wf = true ∧
        taken'.width = .isize ∧ taken'.signed = false ∧ taken'.wf = true ∧
        nx.width = .i32 ∧ nx.signed = false ∧ nx.wf = true ∧
        ny.width = .i32 ∧ ny.signed = false ∧ ny.wf = true ∧
        naw.width = .i32 ∧ naw.signed = false ∧ naw.wf = true ∧
        nbw.width = .i32 ∧ nbw.signed = false ∧ nbw.wf = true ∧
        stopSv.bits.toNat ≤ stop'.bits.toNat ∧
        (left'.bits.toNat = 0 ∨ failed' = true) ∧
        Spec.CoupledInv ⟨m'.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
          nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
          m left'.bits.toNat ∧
        (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m0.allocations) ∧
        SafeTraceTo (prog 17) Spec.safetyPre
          (stateV2 (frameV2 17 7 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.bool failed)), .immediate (some (.scalar leftSv)), .immediate (some (.scalar takenSv)), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m0)
          (stateV2 (frameV2 17 31 3 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar nx)), LocalSlot.dead, .immediate (some (.scalar ny)), LocalSlot.dead, .immediate (some (.scalar naw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nbw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nwx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nwy)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m') := by
  refine Nat.strongRecOn fuel ?_
  intro n ih cm m0 a v limitSv stopSv leftSv takenSv x y aw bw wx wy failed nodes len m
    hFuel hAW hVW hLimW hLimS hLimWf hStopW hStopS hStopWf hLeftW hLeftS hLeftWf
    hTakW hTakS hTakWf hXW hXS hXWf hYW hYS hYWf hAwW hAwS hAwWf hBwW hBwS hBwWf
    hWxW hWxS hWxWf hWyW hWyS hWyWf hBoundA hBoundV hC0
  have hChkLeft := checkValV2_scalar_ok hLeftW hLeftS hLeftWf
  cases n with
  | zero =>
    have hNeF : evalBinOp .ne (.scalar leftSv) (.scalar ⟨.i32, false, BitVec.ofNat 128 0⟩) = .ok (.bool false) := by
      rw [evalBinOp_u32_ne_zero_sv hLeftW hLeftS hLeftWf, hFuel]; rfl
    refine ⟨m0, stopSv, leftSv, takenSv, x, y, aw, bw, wx, wy, failed,
      hStopW, hStopS, hStopWf, hLeftW, hLeftS, hLeftWf, hTakW, hTakS, hTakWf,
      hXW, hXS, hXWf, hYW, hYS, hYWf, hAwW, hAwS, hAwWf, hBwW, hBwS, hBwWf,
      Nat.le_refl _, .inl hFuel, hC0, fun _ hm => mem_allocIdsOf hm, ?_⟩
    -- bb7 -> bb29 -> bb30 -> bb31 (stmt 3)
    s_live; s_live; s_copy hChkLeft
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hNeF); exact (checkValV2_bool false); rfl; rfl; rfl
    apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
    s_dead; s_goto
    s_live; s_copy rfl; s_dead; s_goto
    s_dead; s_dead; s_dead; exact .refl _
  | succ k =>
    cases failed with
    | true =>
      have hNeT : evalBinOp .ne (.scalar leftSv) (.scalar ⟨.i32, false, BitVec.ofNat 128 0⟩) = .ok (.bool true) := by
        rw [evalBinOp_u32_ne_zero_sv hLeftW hLeftS hLeftWf, hFuel]; rfl
      refine ⟨m0, stopSv, leftSv, takenSv, x, y, aw, bw, wx, wy, true,
        hStopW, hStopS, hStopWf, hLeftW, hLeftS, hLeftWf, hTakW, hTakS, hTakWf,
        hXW, hXS, hXWf, hYW, hYS, hYWf, hAwW, hAwS, hAwWf, hBwW, hBwS, hBwWf,
        Nat.le_refl _, .inr rfl, hC0, fun _ hm => mem_allocIdsOf hm, ?_⟩
      -- bb7 -> bb8 -> bb30 -> bb31 (stmt 3)
      s_live; s_live; s_copy hChkLeft
      apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hNeT); exact (checkValV2_bool true); rfl; rfl; rfl
      apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
      s_dead; s_live; s_copy rfl
      apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
      s_live; s_copy rfl; s_dead; s_goto
      s_dead; s_dead; s_dead; exact .refl _
    | false =>
      rcases elim_loop_iter hAW hVW hLimW hLimS hLimWf hStopW hStopS hStopWf
          hLeftW hLeftS hLeftWf hTakW hTakS hTakWf hXW hXS hXWf hYW hYS hYWf
          hAwW hAwS hAwWf hBwW hBwS hBwWf hWxW hWxS hWxWf hWyW hWyS hWyWf
          hBoundA hBoundV (by omega) hC0 with
        ⟨m1, st1, l1, t1, x1, y1, aw1, bw1, wx1, wy1, f1,
         hSt1W, hSt1S, hSt1Wf, hL1W, hL1S, hL1Wf, hT1W, hT1S, hT1Wf,
         hX1W, hX1S, hX1Wf, hY1W, hY1S, hY1Wf, hAw1W, hAw1S, hAw1Wf, hBw1W, hBw1S, hBw1Wf,
         hWx1W, hWx1S, hWx1Wf, hWy1W, hWy1S, hWy1Wf, hStLe1, hL1Lt, hC1, hIds01, hStep1⟩
      rcases ih l1.bits.toNat (by omega) cm m1 a v limitSv st1 l1 t1 x1 y1 aw1 bw1 wx1 wy1 f1 nodes len m
          rfl hAW hVW hLimW hLimS hLimWf hSt1W hSt1S hSt1Wf
          hL1W hL1S hL1Wf hT1W hT1S hT1Wf hX1W hX1S hX1Wf hY1W hY1S hY1Wf
          hAw1W hAw1S hAw1Wf hBw1W hBw1S hBw1Wf hWx1W hWx1S hWx1Wf hWy1W hWy1S hWy1Wf
          hBoundA hBoundV hC1 with
        ⟨m2, st2, l2, t2, x2, y2, aw2, bw2, wx2, wy2, f2,
         h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15, h16, h17, h18,
         h19, h20, h21, hStLe2, hExit, hC2, hIds12, hRest⟩
      exact ⟨m2, st2, l2, t2, x2, y2, aw2, bw2, wx2, wy2, f2,
        h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15, h16, h17, h18,
        h19, h20, h21, Nat.le_trans hStLe1 hStLe2, hExit, hC2,
        allocIds_trans hIds01 hIds12, hStep1.trans hRest⟩

/-- Post-loop exit (`bb31` stmt 3 → `bb37` stmt 23): invokes `flush_exit_exec`, proves `bb34`/`bb35`
(`panicAbort` / `step_out_of_range()`) UNREACHABLE from `left' = 0 ∨ failed' = true`, and packs the
4-tuple return value while preserving `NarrowArenaInv`, `TapeInv`, and `ArenaWordsValid`. -/
theorem elim_loop_exit {cm : CallerMemory} {m1 : MemoryState}
    {a v : PtrVal} {limitSv stop' left' taken' x y aw bw wx wy : ScalarVal}
    {failed' : Bool} {nodes len m : Nat}
    (hAW : a.width = .isize)
    (hStopW : stop'.width = .isize) (hStopS : stop'.signed = false) (hStopWf : stop'.wf = true)
    (hLeftW : left'.width = .i32) (hLeftS : left'.signed = false) (hLeftWf : left'.wf = true)
    (hTakW : taken'.width = .isize) (hTakS : taken'.signed = false) (hTakWf : taken'.wf = true)
    (hXW : x.width = .i32) (hXS : x.signed = false) (hXWf : x.wf = true)
    (hYW : y.width = .i32) (hYS : y.signed = false) (hYWf : y.wf = true)
    (hAwW : aw.width = .i32) (hAwS : aw.signed = false) (hAwWf : aw.wf = true)
    (hBwW : bw.width = .i32) (hBwS : bw.signed = false) (hBwWf : bw.wf = true)
    (hBoundA : a.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hExit : left'.bits.toNat = 0 ∨ failed' = true)
    (hC1 : Spec.CoupledInv ⟨m1.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
      x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
      m left'.bits.toNat) :
    ∃ (m2 : MemoryState),
      Spec.NarrowArenaInv ⟨m2.allocations⟩ a nodes limitSv.bits.toNat ∧
      Spec.TapeInv ⟨m2.allocations⟩ v len limitSv.bits.toNat stop'.bits.toNat ∧
      Spec.ArenaWordsValid m2.allocations a v nodes limitSv.bits.toNat stop'.bits.toNat ∧
      (∀ alloc, alloc ∈ m2.allocations → alloc.allocId ∈ allocIdsOf m1.allocations) ∧
      SafeTraceTo (prog 17) Spec.safetyPre
        (stateV2 (frameV2 17 31 3 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m1)
        (stateV2 (frameV2 17 37 23 [.immediate (some (.tuple [.scalar stop', .bool failed', .scalar left', .scalar taken'])), .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m2) := by
  rcases hC1 with ⟨hDisj, _, hInv1, hT1, hAW1, _, _, hXLt, hYLt, _⟩
  have hChkA := checkValV2_arena hAW
  have hChkX := checkValV2_scalar_ok hXW hXS hXWf
  have hChkY := checkValV2_scalar_ok hYW hYS hYWf
  have hChkAw := checkValV2_scalar_ok hAwW hAwS hAwWf
  have hChkBw := checkValV2_scalar_ok hBwW hBwS hBwWf
  have hChkSt := checkValV2_scalar_ok hStopW hStopS hStopWf
  have hChkL := checkValV2_scalar_ok hLeftW hLeftS hLeftWf
  have hChkT := checkValV2_scalar_ok hTakW hTakS hTakWf
  have hChkRet := checkValV2_ty6 hChkSt hChkL hChkT (b := failed')
  rcases flush_exit_exec (entryId := 17) (callers := _) (cm := cm) (m := m1)
      (retDst? := some ⟨128, []⟩) (retTarget? := some 32)
      hAW hXW hXS hXWf hYW hYS hYWf hAwW hAwS hAwWf hBwW hBwS hBwWf hBoundA hInv1 hXLt hYLt with
    ⟨m2, l10, hSl10, hDe10, hIds12, hInv2, hOther, hWords, hTr10⟩
  have hT2 : Spec.TapeInv ⟨m2.allocations⟩ v len limitSv.bits.toNat stop'.bits.toNat := by
    rcases hT1 with ⟨h1, h2, h3, hR⟩
    refine ⟨h1, h2, h3, ?_⟩
    cases hVid : v.allocId with
    | none => rw [hVid] at hR; exact False.elim hR
    | some vid =>
      rw [hVid] at hR; dsimp only at hR ⊢
      rw [hOther vid (by rw [← hVid]; exact Ne.symm hDisj)]; exact hR
  have hAW2 : Spec.ArenaWordsValid m2.allocations a v nodes limitSv.bits.toNat stop'.bits.toNat := by
    intro id hId
    rw [hWords id hId]
    have hRdV : ∀ off, Spec.readU32At m2.allocations v off = Spec.readU32At m1.allocations v off := by
      intro off; unfold Spec.readU32At
      cases hVid : v.allocId with
      | none => rfl
      | some vid => dsimp only; rw [hOther vid (by rw [← hVid]; exact Ne.symm hDisj)]
    rcases hAW1 id hId with h0 | ⟨hP, hI, hC⟩
    · exact .inl h0
    · refine .inr ⟨hP, hI, fun hGe => ?_⟩
      rw [hRdV]; exact hC hGe
  -- Shared epilogue bb37 stmt 2 -> stmt 23
  have hEnd37 : SafeTraceTo (prog 17) Spec.safetyPre
      (stateV2 (frameV2 17 37 2 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate none, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m2)
      (stateV2 (frameV2 17 37 23 [.immediate (some (.tuple [.scalar stop', .bool failed', .scalar left', .scalar taken'])), .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m2) := by
    s_dead; s_dead
    s_live; s_copy hChkSt; s_live; s_copy (checkValV2_bool failed')
    s_live; s_copy hChkL; s_live; s_copy hChkT
    apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_agg_struct rfl rfl rfl hChkRet); exact hChkRet; rfl; rfl; rfl
    s_dead; s_dead; s_dead; s_dead
    s_dead; s_dead; s_dead; s_dead; s_dead; s_dead
    exact .refl _
  refine ⟨m2, hInv2, hT2, hAW2, hIds12, ?_⟩
  -- bb31 (stmt 3): call flush_exit
  s_live; s_live; s_copy hChkA; s_live; s_copy hChkX; s_live; s_copy hChkY
  s_live; s_copy hChkAw; s_live; s_copy hChkBw
  s_call 10, Captured.body_10, 10, 1, .unit,
    [.tuple [.ptr a], .scalar x, .scalar y, .scalar aw, .scalar bw], l10,
    bodyCallAdmitted_10, rfl, (checkArgsMatch_b16 hChkA hChkX hChkY hChkAw hChkBw),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_10]; exact ⟨nodes, limitSv.bits.toNat, hInv1, hXLt, hYLt⟩)),
    hTr10, hSl10, hDe10, rfl
  -- bb32: check left' != 0
  s_dead; s_dead; s_dead; s_dead; s_dead; s_dead
  s_live; s_live; s_live; s_copy hChkL
  have hNe0 := evalBinOp_u32_ne_zero_sv hLeftW hLeftS hLeftWf
  apply step_assign; rfl; rfl; rfl; rfl; exact (evalRvalueV2_binop_const_ok (fun h => by cases h) rfl (by rw [← truncateBits_u32_0]; rfl) hNe0); exact (checkValV2_bool _); rfl; rfl; rfl
  cases hLZ : decide (left'.bits.toNat ≠ 0) with
  | false =>
    -- left' == 0 -> bb36 -> bb37 (never touches bb33/bb34/bb35!)
    apply step_switch_bool (b := false) rfl rfl rfl rfl rfl rfl
    s_dead; s_goto
    s_copy rfl; s_dead
    exact hEnd37
  | true =>
    -- left' != 0 -> hExit forces failed' = true -> bb33 -> bb37 (never touches bb34/bb35!)
    have hLNe : left'.bits.toNat ≠ 0 := by simpa using hLZ
    have hFT : failed' = true := by rcases hExit with h0 | hT; exact False.elim (hLNe h0); exact hT
    subst hFT
    apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
    s_dead; s_live; s_copy rfl
    apply step_switch_bool (b := true) rfl rfl rfl rfl rfl rfl
    s_copy rfl; s_dead
    exact hEnd37


theorem initLocalsLoop_append (body : Body) (args : List Val) (idx : Nat) (xs ys : List MirTy) :
    initLocalsLoop body args idx (List.append xs ys) =
      initLocalsLoop body args idx xs ++ initLocalsLoop body args (idx + xs.length) ys := by
  induction xs generalizing idx with
  | nil => simp [initLocalsLoop]
  | cons t ts ih =>
    simp only [List.append_eq, List.cons_append, initLocalsLoop]
    have hih := ih (idx + 1)
    simp only [List.append_eq] at hih
    rw [hih, List.length_cons, Nat.add_right_comm, Nat.add_assoc]

theorem b17_init_c0 (a v : PtrVal) (limitSv stopSv leftSv takenSv : ScalarVal) (failed : Bool) :
    initLocalsLoop Captured.body_17
      [.tuple [.ptr a], .ptr v, .scalar limitSv, .scalar stopSv, .bool failed, .scalar leftSv, .scalar takenSv]
      0 ([Captured.ty_6,
            Captured.ty_0,
            (Trusted.MirAst.MirTy.rawPtr Trusted.MirAst.Mutability.mut (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i8 false)),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false)]) = [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.bool failed)), .immediate (some (.scalar leftSv)), .immediate (some (.scalar takenSv)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := rfl

theorem b17_init_c1 (args : List Val) :
    initLocalsLoop Captured.body_17 args 16 ([Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.unit,
            Trusted.MirAst.MirTy.unit,
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false)]) = [LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := rfl

theorem b17_init_c2 (args : List Val) :
    initLocalsLoop Captured.body_17 args 32 ([(Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.unit,
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.never,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.unit,
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.never,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false)]) = [LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := rfl

theorem b17_init_c3 (args : List Val) :
    initLocalsLoop Captured.body_17 args 48 ([(Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              Captured.ty_3,
              Captured.ty_0,
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
              Trusted.MirAst.MirTy.bool,
              Captured.ty_2]) = [LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := rfl

theorem b17_init_c4 (args : List Val) :
    initLocalsLoop Captured.body_17 args 64 ([(Trusted.MirAst.MirTy.rawPtr Trusted.MirAst.Mutability.mut (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i8 false)),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
              Trusted.MirAst.MirTy.bool,
              Trusted.MirAst.MirTy.bool,
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              Captured.ty_4,
              Captured.ty_0]) = [LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := rfl

theorem b17_init_c5 (args : List Val) :
    initLocalsLoop Captured.body_17 args 80 ([(Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false)]) = [LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := rfl

theorem b17_init_c6 (args : List Val) :
    initLocalsLoop Captured.body_17 args 96 ([Captured.ty_4,
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false)]) = [LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := rfl

theorem b17_init_c7 (args : List Val) :
    initLocalsLoop Captured.body_17 args 112 ([(Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Captured.ty_3,
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.never,
            Trusted.MirAst.MirTy.unit,
            Trusted.MirAst.MirTy.never]) = [LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none] := rfl

theorem b17_init_c8 (args : List Val) :
    initLocalsLoop Captured.body_17 args 128 ([Trusted.MirAst.MirTy.unit,
              Captured.ty_0,
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              Trusted.MirAst.MirTy.unit,
              Trusted.MirAst.MirTy.bool,
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              Trusted.MirAst.MirTy.bool,
              Trusted.MirAst.MirTy.never,
              Trusted.MirAst.MirTy.never,
              Trusted.MirAst.MirTy.never,
              Trusted.MirAst.MirTy.unit,
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
              Trusted.MirAst.MirTy.bool]) = [LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead] := rfl

theorem b17_init_c9 (args : List Val) :
    initLocalsLoop Captured.body_17 args 144 ([(Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false)]) = [LocalSlot.dead, LocalSlot.dead] := rfl

theorem b17_locals_eq : Captured.body_17.locals = (_root_.List.append (_root_.List.append (_root_.List.append [
            Captured.ty_6,
            Captured.ty_0,
            (Trusted.MirAst.MirTy.rawPtr Trusted.MirAst.Mutability.mut (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i8 false)),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false)
          ]
          [
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.unit,
            Trusted.MirAst.MirTy.unit,
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false)
          ])
        (_root_.List.append [
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.unit,
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.never,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.unit,
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.never,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false)
          ]
          (_root_.List.append [
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              Captured.ty_3,
              Captured.ty_0,
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
              Trusted.MirAst.MirTy.bool,
              Captured.ty_2
            ]
            [
              (Trusted.MirAst.MirTy.rawPtr Trusted.MirAst.Mutability.mut (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i8 false)),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
              Trusted.MirAst.MirTy.bool,
              Trusted.MirAst.MirTy.bool,
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              Captured.ty_4,
              Captured.ty_0
            ])))
      (_root_.List.append (_root_.List.append [
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.bool,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false)
          ]
          [
            Captured.ty_4,
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false)
          ])
        (_root_.List.append [
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Captured.ty_3,
            Captured.ty_0,
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
            Trusted.MirAst.MirTy.never,
            Trusted.MirAst.MirTy.unit,
            Trusted.MirAst.MirTy.never
          ]
          (_root_.List.append [
              Trusted.MirAst.MirTy.unit,
              Captured.ty_0,
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              Trusted.MirAst.MirTy.unit,
              Trusted.MirAst.MirTy.bool,
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              Trusted.MirAst.MirTy.bool,
              Trusted.MirAst.MirTy.never,
              Trusted.MirAst.MirTy.never,
              Trusted.MirAst.MirTy.never,
              Trusted.MirAst.MirTy.unit,
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false),
              Trusted.MirAst.MirTy.bool
            ]
            [
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.i32 false),
              (Trusted.MirAst.MirTy.int Trusted.MirAst.IntWidth.isize false)
            ])))) := rfl

theorem b17_initLoc (a v : PtrVal) (limitSv stopSv leftSv takenSv : ScalarVal) (failed : Bool) :
    initLocalsLoop Captured.body_17
      [.tuple [.ptr a], .ptr v, .scalar limitSv, .scalar stopSv, .bool failed, .scalar leftSv, .scalar takenSv]
      0 Captured.body_17.locals = [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.bool failed)), .immediate (some (.scalar leftSv)), .immediate (some (.scalar takenSv)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead] := by
  rw [b17_locals_eq]
  repeat rw [initLocalsLoop_append]
  change ((((initLocalsLoop Captured.body_17 _ 0 _ ++ initLocalsLoop Captured.body_17 _ 16 _) ++
      (initLocalsLoop Captured.body_17 _ 32 _ ++ (initLocalsLoop Captured.body_17 _ 48 _ ++ initLocalsLoop Captured.body_17 _ 64 _))) ++
    ((initLocalsLoop Captured.body_17 _ 80 _ ++ initLocalsLoop Captured.body_17 _ 96 _) ++
      (initLocalsLoop Captured.body_17 _ 112 _ ++ (initLocalsLoop Captured.body_17 _ 128 _ ++ initLocalsLoop Captured.body_17 _ 144 _))))) = _
  rw [b17_init_c0, b17_init_c1, b17_init_c2, b17_init_c3, b17_init_c4,
      b17_init_c5, b17_init_c6, b17_init_c7, b17_init_c8, b17_init_c9]
  rfl

/-- Prologue `bb0 → bb7` of `eliminate_narrow_raw`: loads initial `(x, y, aw, bw, wx, wy)` and
establishes `CoupledInv` from `elimEntryListsInv`. -/
theorem b17_prologue {cm : CallerMemory} {m0 : MemoryState}
    {a v : PtrVal} {limitSv stopSv leftSv takenSv : ScalarVal} {failed : Bool}
    {nodes len m : Nat}
    (hAW : a.width = .isize)
    (hBoundA : a.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64)
    (hDisj : a.allocId ≠ v.allocId) (hLimLt : limitSv.bits.toNat < Spec.flatSpace)
    (hInvA : Spec.NarrowArenaInv ⟨m0.allocations⟩ a nodes limitSv.bits.toNat)
    (hInvV : Spec.TapeInv ⟨m0.allocations⟩ v len limitSv.bits.toNat stopSv.bits.toNat)
    (hAW0 : Spec.ArenaWordsValid m0.allocations a v nodes limitSv.bits.toNat stopSv.bits.toNat)
    (hEntry : Spec.elimEntryListsInv m0.allocations a nodes m leftSv.bits.toNat) :
    ∃ (x y aw bw wx wy : ScalarVal),
      x.width = .i32 ∧ x.signed = false ∧ x.wf = true ∧
      y.width = .i32 ∧ y.signed = false ∧ y.wf = true ∧
      aw.width = .i32 ∧ aw.signed = false ∧ aw.wf = true ∧
      bw.width = .i32 ∧ bw.signed = false ∧ bw.wf = true ∧
      wx.width = .i32 ∧ wx.signed = false ∧ wx.wf = true ∧
      wy.width = .i32 ∧ wy.signed = false ∧ wy.wf = true ∧
      Spec.CoupledInv ⟨m0.allocations⟩ a v nodes len limitSv.bits.toNat stopSv.bits.toNat
        x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
        m leftSv.bits.toNat ∧
      SafeTraceTo (prog 17) Spec.safetyPre
        (stateV2 (frameV2 17 0 0 (initLocalsLoop Captured.body_17
          [.tuple [.ptr a], .ptr v, .scalar limitSv, .scalar stopSv, .bool failed, .scalar leftSv, .scalar takenSv]
          0 Captured.body_17.locals)) cm m0)
        (stateV2 (frameV2 17 7 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.bool failed)), .immediate (some (.scalar leftSv)), .immediate (some (.scalar takenSv)), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m0) := by
  have hInvAO := hInvA; rcases hInvA with ⟨hPos, _, _, _⟩
  have hChkA := checkValV2_arena hAW
  let z32 : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 0⟩
  let s0 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 0⟩
  let s1 : ScalarVal := ⟨.isize, false, BitVec.ofNat 128 1⟩
  have hZLt : z32.bits.toNat < nodes := by change 0 < nodes; omega
  rcases prev_exec (entryId := 17) (callers := _) (cm := cm) (m := m0)
      (id := z32) (side := s0) (retDst? := some ⟨8, []⟩) (retTarget? := some 1)
      hAW rfl rfl u32_const_wf_0 rfl rfl isize_const_wf_0 hBoundA hInvAO hZLt (by decide) with
    ⟨x, lX, hXW, hXS, hXWf, hXLt, hXRd, hXSl, hXDe, hChkX, hXTr⟩
  rcases prev_exec (entryId := 17) (callers := _) (cm := cm) (m := m0)
      (id := z32) (side := s1) (retDst? := some ⟨10, []⟩) (retTarget? := some 2)
      hAW rfl rfl u32_const_wf_0 rfl rfl isize_const_wf_1 hBoundA hInvAO hZLt (by decide) with
    ⟨y, lY, hYW, hYS, hYWf, hYLt, hYRd, hYSl, hYDe, hChkY, hYTr⟩
  rcases width_exec (entryId := 17) (callers := _) (cm := cm) (m := m0)
      (id := x) (retDst? := some ⟨12, []⟩) (retTarget? := some 3)
      hAW hXW hXS hXWf hBoundA hInvAO hXLt with
    ⟨aw, lAw, hAwW, hAwS, hAwWf, hAwRd, hAwSl, hAwDe, hChkAw, hAwTr⟩
  rcases width_exec (entryId := 17) (callers := _) (cm := cm) (m := m0)
      (id := y) (retDst? := some ⟨15, []⟩) (retTarget? := some 4)
      hAW hYW hYS hYWf hBoundA hInvAO hYLt with
    ⟨bw, lBw, hBwW, hBwS, hBwWf, hBwRd, hBwSl, hBwDe, hChkBw, hBwTr⟩
  rcases word_exec (entryId := 17) (callers := _) (cm := cm) (m := m0)
      (id := x) (retDst? := some ⟨18, []⟩) (retTarget? := some 5)
      hAW hXW hXS hXWf hBoundA hInvAO hXLt with
    ⟨wx, lWx, hWxW, hWxS, hWxWf, _, hWxRd, hWxSl, hWxDe, hChkWx, hWxTr⟩
  rcases word_exec (entryId := 17) (callers := _) (cm := cm) (m := m0)
      (id := y) (retDst? := some ⟨21, []⟩) (retTarget? := some 6)
      hAW hYW hYS hYWf hBoundA hInvAO hYLt with
    ⟨wy, lWy, hWyW, hWyS, hWyWf, _, hWyRd, hWySl, hWyDe, hChkWy, hWyTr⟩
  have hC0 : Spec.CoupledInv ⟨m0.allocations⟩ a v nodes len limitSv.bits.toNat stopSv.bits.toNat
      x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
      m leftSv.bits.toNat := by
    have hX0 : x.bits.toNat = Spec.arenaReadLink m0.allocations a 0 0 0 := hXRd
    have hY0 : y.bits.toNat = Spec.arenaReadLink m0.allocations a 0 1 0 := hYRd
    refine ⟨hDisj, hLimLt, hInvAO, hInvV, hAW0, ?_, ?_, hXLt, hYLt, ?_⟩
    · rw [hWxRd]; exact hAW0 _ hXLt
    · rw [hWyRd]; exact hAW0 _ hYLt
    · rw [hAwRd, hBwRd, hX0, hY0]; exact hEntry
  have hInitLoc := b17_initLoc a v limitSv stopSv leftSv takenSv failed
  refine ⟨x, y, aw, bw, wx, wy, hXW, hXS, hXWf, hYW, hYS, hYWf, hAwW, hAwS, hAwWf,
    hBwW, hBwS, hBwWf, hWxW, hWxS, hWxWf, hWyW, hWyS, hWyWf, hC0, ?_⟩
  rw [hInitLoc]
  s_live; s_live; s_copy hChkA
  s_call 1, Captured.body_1, 1, 7, (.scalar x), [.tuple [.ptr a], .scalar z32, .scalar s0], lX,
    bodyCallAdmitted_1, (by dsimp only [z32, s0]; rw [← truncateBits_u32_0, ← truncateBits_isize_0]; rfl),
    (checkArgsMatch_arena_u32_isize hChkA checkValV2_u32_0 checkValV2_isize_0),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_1]; exact ⟨nodes, limitSv.bits.toNat, hInvAO, hZLt, by decide⟩)),
    hXTr, hXSl, hXDe, hChkX
  s_dead; s_live; s_live; s_copy hChkA
  s_call 1, Captured.body_1, 1, 7, (.scalar y), [.tuple [.ptr a], .scalar z32, .scalar s1], lY,
    bodyCallAdmitted_1, (by dsimp only [z32, s1]; rw [← truncateBits_u32_0, ← truncateBits_isize_1]; rfl),
    (checkArgsMatch_arena_u32_isize hChkA checkValV2_u32_0 checkValV2_isize_1),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_1]; exact ⟨nodes, limitSv.bits.toNat, hInvAO, hZLt, by decide⟩)),
    hYTr, hYSl, hYDe, hChkY
  s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX
  s_call 5, Captured.body_5, 1, 4, (.scalar aw), [.tuple [.ptr a], .scalar x], lAw,
    bodyCallAdmitted_5, rfl, (checkArgsMatch_arena_u32 hChkA hChkX),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_5]; exact ⟨nodes, limitSv.bits.toNat, hInvAO, hXLt⟩)),
    hAwTr, hAwSl, hAwDe, hChkAw
  s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkY
  s_call 5, Captured.body_5, 1, 4, (.scalar bw), [.tuple [.ptr a], .scalar y], lBw,
    bodyCallAdmitted_5, rfl, (checkArgsMatch_arena_u32 hChkA hChkY),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_5]; exact ⟨nodes, limitSv.bits.toNat, hInvAO, hYLt⟩)),
    hBwTr, hBwSl, hBwDe, hChkBw
  s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkX
  s_call 7, Captured.body_7, 1, 4, (.scalar wx), [.tuple [.ptr a], .scalar x], lWx,
    bodyCallAdmitted_7, rfl, (checkArgsMatch_arena_u32 hChkA hChkX),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_7]; exact ⟨nodes, limitSv.bits.toNat, hInvAO, hXLt⟩)),
    hWxTr, hWxSl, hWxDe, hChkWx
  s_dead; s_dead; s_live; s_live; s_copy hChkA; s_live; s_copy hChkY
  s_call 7, Captured.body_7, 1, 4, (.scalar wy), [.tuple [.ptr a], .scalar y], lWy,
    bodyCallAdmitted_7, rfl, (checkArgsMatch_arena_u32 hChkA hChkY),
    (callGuard_single rfl rfl rfl (by rw [safetyPre_body_7]; exact ⟨nodes, limitSv.bits.toNat, hInvAO, hYLt⟩)),
    hWyTr, hWySl, hWyDe, hChkWy
  s_dead; s_dead; s_live; s_goto; exact .refl _

/-- End-to-end summary for `body_17` (`eliminate_narrow_raw`, Plan A). -/
theorem body17_summary (q : Query) (hValid : ValidEntryArgsV2 Captured.body_17 q)
    (hSafe : Spec.elimLoopSafety q) :
    match q.args with
    | [.tuple [.ptr a], .ptr v, .scalar limitSv, .scalar stopSv, .bool _, .scalar leftSv, .scalar _] =>
      WellFormedV2 (prog 17) q ∧ CallSiteSafetyV2 (prog 17) Spec.safetyPre q ∧
      ∀ nodes len m,
        a.allocId ≠ v.allocId →
        limitSv.bits.toNat < Spec.flatSpace →
        Spec.NarrowArenaInv q.callerMem a nodes limitSv.bits.toNat →
        Spec.TapeInv q.callerMem v len limitSv.bits.toNat stopSv.bits.toNat →
        Spec.ArenaWordsValid q.callerMem.allocations a v nodes limitSv.bits.toNat stopSv.bits.toNat →
        Spec.elimEntryListsInv q.callerMem.allocations a nodes m leftSv.bits.toNat →
        ∃ (stop' left' taken' : ScalarVal) (failed' : Bool) (cm' : CallerMemory),
          stopSv.bits.toNat ≤ stop'.bits.toNat ∧
          (left'.bits.toNat = 0 ∨ failed' = true) ∧
          Spec.NarrowArenaInv cm' a nodes limitSv.bits.toNat ∧
          Spec.TapeInv cm' v len limitSv.bits.toNat stop'.bits.toNat ∧
          Spec.ArenaWordsValid cm'.allocations a v nodes limitSv.bits.toNat stop'.bits.toNat ∧
          BehaviorV2 (prog 17) q
            (.returned ⟨.tuple [.scalar stop', .bool failed', .scalar left', .scalar taken'], cm'⟩)
    | _ => False := by
  rcases q with ⟨args, cm⟩
  rcases args_shape_elim_loop hValid.2.1 with ⟨a, v, limitSv, stopSv, failed, leftSv, takenSv, rfl⟩
  unfold Spec.elimLoopSafety at hSafe; dsimp only at hSafe ⊢
  have hCM : validCallerMemory cm = true := hValid.1
  have hChk := hValid.2.1; unfold checkArgsMatchV2 at hChk
  have h1 := Bool.and_eq_true_iff.mp hChk; have h2 := Bool.and_eq_true_iff.mp h1.2
  have h3 := Bool.and_eq_true_iff.mp h2.2; have h4 := Bool.and_eq_true_iff.mp h3.2
  have h5 := Bool.and_eq_true_iff.mp h4.2; have h6 := Bool.and_eq_true_iff.mp h5.2
  have h7 := Bool.and_eq_true_iff.mp h6.2
  have hAW := ptr_width_of_check_arena h1.1
  have hVW := ptr_width_of_check_u8 h2.1
  rcases scalar_fields_of_check h3.1 with ⟨hLimW, hLimS, hLimWf⟩
  rcases scalar_fields_of_check h4.1 with ⟨hStopW, hStopS, hStopWf⟩
  rcases scalar_fields_of_check h6.1 with ⟨hLeftW, hLeftS, hLeftWf⟩
  rcases scalar_fields_of_check h7.1 with ⟨hTakW, hTakS, hTakWf⟩
  have hRun : ∀ nodes len m,
      a.allocId ≠ v.allocId →
      limitSv.bits.toNat < Spec.flatSpace →
      Spec.NarrowArenaInv cm a nodes limitSv.bits.toNat →
      Spec.TapeInv cm v len limitSv.bits.toNat stopSv.bits.toNat →
      Spec.ArenaWordsValid cm.allocations a v nodes limitSv.bits.toNat stopSv.bits.toNat →
      Spec.elimEntryListsInv cm.allocations a nodes m leftSv.bits.toNat →
      ∃ (stop' left' taken' : ScalarVal) (failed' : Bool) (cm' : CallerMemory),
        stopSv.bits.toNat ≤ stop'.bits.toNat ∧
        (left'.bits.toNat = 0 ∨ failed' = true) ∧
        Spec.NarrowArenaInv cm' a nodes limitSv.bits.toNat ∧
        Spec.TapeInv cm' v len limitSv.bits.toNat stop'.bits.toNat ∧
        Spec.ArenaWordsValid cm'.allocations a v nodes limitSv.bits.toNat stop'.bits.toNat ∧
        WellFormedV2 (prog 17) ⟨[.tuple [.ptr a], .ptr v, .scalar limitSv, .scalar stopSv, .bool failed, .scalar leftSv, .scalar takenSv], cm⟩ ∧
        BehaviorV2 (prog 17) ⟨[.tuple [.ptr a], .ptr v, .scalar limitSv, .scalar stopSv, .bool failed, .scalar leftSv, .scalar takenSv], cm⟩
          (.returned ⟨.tuple [.scalar stop', .bool failed', .scalar left', .scalar taken'], cm'⟩) ∧
        CallSiteSafetyV2 (prog 17) Spec.safetyPre ⟨[.tuple [.ptr a], .ptr v, .scalar limitSv, .scalar stopSv, .bool failed, .scalar leftSv, .scalar takenSv], cm⟩ := by
    intro nodes len m hDisj hLimLt hInvA hInvV hAW0 hEntry
    have hBoundA := arena_offset_bound64 hCM hInvA
    have hBoundV := tape_offset_bound64 hCM hInvV
    have hInvAO := hInvA; have hInvVO := hInvV
    rcases hInvA with ⟨hPos, _, _, hRA⟩; rcases hInvV with ⟨_, _, _, hRV⟩
    cases hAid : a.allocId with
    | none => rw [hAid] at hRA; exact False.elim hRA
    | some aid =>
      cases hVid : v.allocId with
      | none => rw [hVid] at hRV; exact False.elim hRV
      | some vid =>
        rw [hAid] at hRA; rw [hVid] at hRV
        rcases hRA with ⟨aa, hFA, _⟩; rcases hRV with ⟨av, hFV, _⟩
        have hEntryMem : entryMemoryForArgsV2 cm
            ((Captured.body_17.locals.drop 1).take Captured.body_17.argumentCount)
            [.tuple [.ptr a], .ptr v, .scalar limitSv, .scalar stopSv, .bool failed, .scalar leftSv, .scalar takenSv] =
            entryMemoryWithCaller cm :=
          entryMemoryForArgsV2_of_b17 hAid hFA hVid hFV
        have hInit : initStateV2 (prog 17)
            ⟨[.tuple [.ptr a], .ptr v, .scalar limitSv, .scalar stopSv, .bool failed, .scalar leftSv, .scalar takenSv], cm⟩ =
            .ok (stateV2 (frameV2 17 0 0 (initLocalsLoop Captured.body_17
              [.tuple [.ptr a], .ptr v, .scalar limitSv, .scalar stopSv, .bool failed, .scalar leftSv, .scalar takenSv]
              0 Captured.body_17.locals)) cm (entryMemoryWithCaller cm)) := by
          have h := BodyCtx.initStateV2_ok_frameV2_forArgs ⟨Captured.program, 17, Captured.body_17⟩ rfl
            (bodyStaticAdmittedV2_entryProg 17 body_adm_17) hValid
          rw [hEntryMem] at h; exact h
        let m0 := entryMemoryWithCaller cm
        rcases b17_prologue (cm := cm) (m0 := m0) (a := a) (v := v)
            (limitSv := limitSv) (stopSv := stopSv) (leftSv := leftSv) (takenSv := takenSv) (failed := failed)
            hAW hBoundA hDisj hLimLt hInvAO hInvVO hAW0 hEntry with
          ⟨x, y, aw, bw, wx, wy, hXW, hXS, hXWf, hYW, hYS, hYWf, hAwW, hAwS, hAwWf,
           hBwW, hBwS, hBwWf, hWxW, hWxS, hWxWf, hWyW, hWyS, hWyWf, hC0, hTo7⟩
        -- Loop bb7 -> bb31 (stmt 3)
        rcases elim_loop_run leftSv.bits.toNat cm m0 a v limitSv stopSv leftSv takenSv x y aw bw wx wy failed nodes len m
            rfl hAW hVW hLimW hLimS hLimWf hStopW hStopS hStopWf
            hLeftW hLeftS hLeftWf hTakW hTakS hTakWf hXW hXS hXWf hYW hYS hYWf
            hAwW hAwS hAwWf hBwW hBwS hBwWf hWxW hWxS hWxWf hWyW hWyS hWyWf
            hBoundA hBoundV hC0 with
          ⟨m1, stop', left', taken', nx, ny, naw, nbw, nwx, nwy, failed',
           hStW', hStS', hStWf', hLW', hLS', hLWf', hTW', hTS', hTWf',
           hNxW, hNxS, hNxWf, hNyW, hNyS, hNyWf, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
           hStLe, hExit, hC1, hIds01, hLoop⟩
        -- Exit bb31 (stmt 3) -> bb37 (stmt 23)
        rcases elim_loop_exit hAW hStW' hStS' hStWf' hLW' hLS' hLWf' hTW' hTS' hTWf'
            hNxW hNxS hNxWf hNyW hNyS hNyWf hNawW hNawS hNawWf hNbwW hNbwS hNbwWf
            hBoundA hExit hC1 with
          ⟨m2, hInvA2, hInvV2, hAW2, hIds12, hOut⟩
        have hDone : evalStepV2 (prog 17) (stateV2 (frameV2 17 37 23 [.immediate (some (.tuple [.scalar stop', .bool failed', .scalar left', .scalar taken'])), .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m2) =
            .done (.returned ⟨.tuple [.scalar stop', .bool failed', .scalar left', .scalar taken'], extractCallerMemory cm m2⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl (allocIds_trans hIds01 hIds12) rfl
        rcases (((hTo7.trans hLoop).trans hOut).to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with
          ⟨hWF, hBeh, hCS⟩
        exact ⟨stop', left', taken', failed', extractCallerMemory cm m2, hStLe, hExit,
          narrowArenaInv_extractCaller hInvAO hInvA2,
          tapeInv_extractCaller hInvVO hInvV2,
          arenaWordsValid_extractCaller hInvAO hInvVO hInvA2 hInvV2 hAW2,
          hWF, hBeh, hCS⟩
  rcases hSafe with ⟨n0, l0, m0, hD0, hL0, hA0, hV0, hW0, hE0⟩
  rcases hRun n0 l0 m0 hD0 hL0 hA0 hV0 hW0 hE0 with ⟨_, _, _, _, _, _, _, _, _, _, hWF, _, hCS⟩
  exact ⟨hWF, hCS, fun n l m hD hL hA hV hW hE =>
    let ⟨st', l', t', f', cm', h1, h2, h3, h4, h5, _, hB, _⟩ := hRun n l m hD hL hA hV hW hE
    ⟨st', l', t', f', cm', h1, h2, h3, h4, h5, hB⟩⟩

/-! ## Section 4: Top-Level `UnitTheoremV2` Verification (`Proof.verify`) -/

theorem prog_has_unsafe_call : programHasUnsafeCallV2 Captured.program = true := by
  unfold programHasUnsafeCallV2 Captured.program
  dsimp only
  change bodiesCallUnsafeV2 Captured.program (Captured.bodies_chunk_0 ++ Captured.bodies_chunk_1) = true
  unfold Captured.bodies_chunk_0
  dsimp only [List.cons_append]
  unfold bodiesCallUnsafeV2
  have h1 : bbsCallUnsafeV2 Captured.program Captured.body_1.basicBlocks = true := rfl
  rw [Bool.or_eq_true]
  right
  unfold bodiesCallUnsafeV2
  rw [h1]; rfl

theorem mk_body_verified {defId : DefId} {body : Body}
    (hAt : Trusted.MirSemantics.getElem? Captured.program.bodies defId = some body)
    (hAdm : BodyStaticAdmittedV2 Captured.program body = true)
    (hRun : ∀ q : Query, ValidEntryArgsV2 body q → Spec.safetyPre body.identity q →
      WellFormedV2 (prog defId) q ∧ CallSiteSafetyV2 (prog defId) Spec.safetyPre q)
    (hUnsafe : body.isUnsafe = true) :
    BodyVerifiedWithCallSafetyV2 Captured.program defId body Spec.specs := by
  unfold BodyVerifiedWithCallSafetyV2
  rw [prog_has_unsafe_call]
  refine ⟨⟨hAt, hAdm, fun q hV hS => (hRun q hV (hS hUnsafe)).1⟩,
    fun q hV hS => (hRun q hV (hS hUnsafe)).2⟩

theorem body_at_0  : Trusted.MirSemantics.getElem? Captured.program.bodies 0  = some Captured.body_0  := rfl
theorem body_at_1  : Trusted.MirSemantics.getElem? Captured.program.bodies 1  = some Captured.body_1  := rfl
theorem body_at_2  : Trusted.MirSemantics.getElem? Captured.program.bodies 2  = some Captured.body_2  := rfl
theorem body_at_3  : Trusted.MirSemantics.getElem? Captured.program.bodies 3  = some Captured.body_3  := rfl
theorem body_at_4  : Trusted.MirSemantics.getElem? Captured.program.bodies 4  = some Captured.body_4  := rfl
theorem body_at_5  : Trusted.MirSemantics.getElem? Captured.program.bodies 5  = some Captured.body_5  := rfl
theorem body_at_6  : Trusted.MirSemantics.getElem? Captured.program.bodies 6  = some Captured.body_6  := rfl
theorem body_at_7  : Trusted.MirSemantics.getElem? Captured.program.bodies 7  = some Captured.body_7  := rfl
theorem body_at_8  : Trusted.MirSemantics.getElem? Captured.program.bodies 8  = some Captured.body_8  := rfl
theorem body_at_9  : Trusted.MirSemantics.getElem? Captured.program.bodies 9  = some Captured.body_9  := rfl
theorem body_at_10 : Trusted.MirSemantics.getElem? Captured.program.bodies 10 = some Captured.body_10 := rfl
theorem body_at_11 : Trusted.MirSemantics.getElem? Captured.program.bodies 11 = some Captured.body_11 := rfl
theorem body_at_12 : Trusted.MirSemantics.getElem? Captured.program.bodies 12 = some Captured.body_12 := rfl
theorem body_at_13 : Trusted.MirSemantics.getElem? Captured.program.bodies 13 = some Captured.body_13 := rfl
theorem body_at_14 : Trusted.MirSemantics.getElem? Captured.program.bodies 14 = some Captured.body_14 := rfl
theorem body_at_15 : Trusted.MirSemantics.getElem? Captured.program.bodies 15 = some Captured.body_15 := rfl
theorem body_at_16 : Trusted.MirSemantics.getElem? Captured.program.bodies 16 = some Captured.body_16 := rfl
theorem body_at_17 : Trusted.MirSemantics.getElem? Captured.program.bodies 17 = some Captured.body_17 := rfl

theorem body_verified_0 : BodyVerifiedWithCallSafetyV2 Captured.program 0 Captured.body_0 Spec.specs := by
  refine mk_body_verified body_at_0 body_adm_0 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_arena3 hV.2.1 with ⟨_, _, _, _, rfl⟩
  rw [safetyPre_body_0] at hS; have hM := body0_summary _ hV hS; exact ⟨hM.1, hM.2.2⟩

theorem body_verified_1 : BodyVerifiedWithCallSafetyV2 Captured.program 1 Captured.body_1 Spec.specs := by
  refine mk_body_verified body_at_1 body_adm_1 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_arena2 hV.2.1 with ⟨_, _, _, rfl⟩
  rw [safetyPre_body_1] at hS; have hM := body1_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_2 : BodyVerifiedWithCallSafetyV2 Captured.program 2 Captured.body_2 Spec.specs := by
  refine mk_body_verified body_at_2 body_adm_2 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_arena2 hV.2.1 with ⟨_, _, _, rfl⟩
  rw [safetyPre_body_2] at hS; have hM := body2_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_3 : BodyVerifiedWithCallSafetyV2 Captured.program 3 Captured.body_3 Spec.specs := by
  refine mk_body_verified body_at_3 body_adm_3 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_arena3 hV.2.1 with ⟨_, _, _, _, rfl⟩
  rw [safetyPre_body_3] at hS; have hM := body3_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_4 : BodyVerifiedWithCallSafetyV2 Captured.program 4 Captured.body_4 Spec.specs := by
  refine mk_body_verified body_at_4 body_adm_4 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_arena3 hV.2.1 with ⟨_, _, _, _, rfl⟩
  rw [safetyPre_body_4] at hS; have hM := body4_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_5 : BodyVerifiedWithCallSafetyV2 Captured.program 5 Captured.body_5 Spec.specs := by
  refine mk_body_verified body_at_5 body_adm_5 (fun q hV hS => ?_) rfl
  rw [safetyPre_body_5] at hS; have hM := body5_summary q hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_6 : BodyVerifiedWithCallSafetyV2 Captured.program 6 Captured.body_6 Spec.specs := by
  refine mk_body_verified body_at_6 body_adm_6 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_arena2 hV.2.1 with ⟨_, _, _, rfl⟩
  rw [safetyPre_body_6] at hS; have hM := body6_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_7 : BodyVerifiedWithCallSafetyV2 Captured.program 7 Captured.body_7 Spec.specs := by
  refine mk_body_verified body_at_7 body_adm_7 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_arena1 hV.2.1 with ⟨_, _, rfl⟩
  rw [safetyPre_body_7] at hS; have hM := body7_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_8 : BodyVerifiedWithCallSafetyV2 Captured.program 8 Captured.body_8 Spec.specs := by
  refine mk_body_verified body_at_8 body_adm_8 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_arena2 hV.2.1 with ⟨_, _, _, rfl⟩
  rw [safetyPre_body_8] at hS; have hM := body8_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_9 : BodyVerifiedWithCallSafetyV2 Captured.program 9 Captured.body_9 Spec.specs := by
  refine mk_body_verified body_at_9 body_adm_9 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_tape3 hV.2.1 with ⟨_, _, _, _, rfl⟩
  rw [safetyPre_body_9] at hS; have hM := body9_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_10 : BodyVerifiedWithCallSafetyV2 Captured.program 10 Captured.body_10 Spec.specs := by
  refine mk_body_verified body_at_10 body_adm_10 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_arena4 hV.2.1 with ⟨_, _, _, _, _, rfl⟩
  rw [safetyPre_body_10] at hS; have hM := body10_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_11 : BodyVerifiedWithCallSafetyV2 Captured.program 11 Captured.body_11 Spec.specs := by
  refine mk_body_verified body_at_11 body_adm_11 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_tape4 hV.2.1 with ⟨_, _, _, _, _, rfl⟩
  rw [safetyPre_body_11] at hS; have hM := body11_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_12 : BodyVerifiedWithCallSafetyV2 Captured.program 12 Captured.body_12 Spec.specs := by
  refine mk_body_verified body_at_12 body_adm_12 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_tape4 hV.2.1 with ⟨_, _, _, _, _, rfl⟩
  rw [safetyPre_body_12] at hS; have hM := body12_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_13 : BodyVerifiedWithCallSafetyV2 Captured.program 13 Captured.body_13 Spec.specs := by
  refine mk_body_verified body_at_13 body_adm_13 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_arena1 hV.2.1 with ⟨_, _, rfl⟩
  rw [safetyPre_body_13] at hS; have hM := body13_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_14 : BodyVerifiedWithCallSafetyV2 Captured.program 14 Captured.body_14 Spec.specs := by
  refine mk_body_verified body_at_14 body_adm_14 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_arena5 hV.2.1 with ⟨_, _, _, _, _, _, rfl⟩
  rw [safetyPre_body_14] at hS; have hM := body14_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_15 : BodyVerifiedWithCallSafetyV2 Captured.program 15 Captured.body_15 Spec.specs := by
  refine mk_body_verified body_at_15 body_adm_15 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_arena5 hV.2.1 with ⟨_, _, _, _, _, _, rfl⟩
  rw [safetyPre_body_15] at hS; have hM := body15_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_16 : BodyVerifiedWithCallSafetyV2 Captured.program 16 Captured.body_16 Spec.specs := by
  refine mk_body_verified body_at_16 body_adm_16 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_arena4 hV.2.1 with ⟨_, _, _, _, _, rfl⟩
  rw [safetyPre_body_16] at hS; have hM := body16_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem body_verified_17 : BodyVerifiedWithCallSafetyV2 Captured.program 17 Captured.body_17 Spec.specs := by
  refine mk_body_verified body_at_17 body_adm_17 (fun q hV hS => ?_) rfl
  rcases q with ⟨args, cm⟩; rcases args_shape_elim_loop hV.2.1 with ⟨_, _, _, _, _, _, _, rfl⟩
  rw [safetyPre_body_17] at hS; have hM := body17_summary _ hV hS; exact ⟨hM.1, hM.2.1⟩

theorem all_bodies_verified :
    ∀ defId body,
      Trusted.MirSemantics.getElem? Captured.program.bodies defId = some body →
      BodyVerifiedWithCallSafetyV2 Captured.program defId body Spec.specs
  | 0,  _, h => by rw [body_at_0]  at h; injection h with e; subst e; exact body_verified_0
  | 1,  _, h => by rw [body_at_1]  at h; injection h with e; subst e; exact body_verified_1
  | 2,  _, h => by rw [body_at_2]  at h; injection h with e; subst e; exact body_verified_2
  | 3,  _, h => by rw [body_at_3]  at h; injection h with e; subst e; exact body_verified_3
  | 4,  _, h => by rw [body_at_4]  at h; injection h with e; subst e; exact body_verified_4
  | 5,  _, h => by rw [body_at_5]  at h; injection h with e; subst e; exact body_verified_5
  | 6,  _, h => by rw [body_at_6]  at h; injection h with e; subst e; exact body_verified_6
  | 7,  _, h => by rw [body_at_7]  at h; injection h with e; subst e; exact body_verified_7
  | 8,  _, h => by rw [body_at_8]  at h; injection h with e; subst e; exact body_verified_8
  | 9,  _, h => by rw [body_at_9]  at h; injection h with e; subst e; exact body_verified_9
  | 10, _, h => by rw [body_at_10] at h; injection h with e; subst e; exact body_verified_10
  | 11, _, h => by rw [body_at_11] at h; injection h with e; subst e; exact body_verified_11
  | 12, _, h => by rw [body_at_12] at h; injection h with e; subst e; exact body_verified_12
  | 13, _, h => by rw [body_at_13] at h; injection h with e; subst e; exact body_verified_13
  | 14, _, h => by rw [body_at_14] at h; injection h with e; subst e; exact body_verified_14
  | 15, _, h => by rw [body_at_15] at h; injection h with e; subst e; exact body_verified_15
  | 16, _, h => by rw [body_at_16] at h; injection h with e; subst e; exact body_verified_16
  | 17, _, h => by rw [body_at_17] at h; injection h with e; subst e; exact body_verified_17
  | k + 18, _, h => by
    have hNone : Trusted.MirSemantics.getElem? Captured.program.bodies (k + 18) = none := by
      change Trusted.MirSemantics.getElem? (Captured.bodies_chunk_0 ++ Captured.bodies_chunk_1) (k + 18) = none
      rw [getElem?_append_right (by change 16 ≤ k + 18; omega)]
      have hLen : Captured.bodies_chunk_0.length = 16 := rfl
      have hSub : k + 18 - 16 = k + 2 := by omega
      rw [hLen, hSub]; rfl
    rw [hNone] at h; cases h

theorem post_0_10 :
    Spec.halfPost Captured.program ∧ Spec.linkReadPost Captured.program 1 ∧
    Spec.linkReadPost Captured.program 2 ∧ Spec.linkWritePost Captured.program 3 ∧
    Spec.linkWritePost Captured.program 4 ∧ Spec.widthPost Captured.program ∧
    Spec.setWidthPost Captured.program ∧ Spec.wordPost Captured.program ∧
    Spec.setWordPost Captured.program ∧ Spec.inlineJoinPost Captured.program ∧
    Spec.flushExitPost Captured.program := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩
  · unfold Spec.halfPost; rw [body_at_0]; dsimp only
    intro q hV hS; rcases q with ⟨args, cm⟩; rcases args_shape_arena3 hV.2.1 with ⟨_, _, _, _, rfl⟩
    exact (body0_summary _ hV hS).2.1
  · unfold Spec.linkReadPost; rw [body_at_1]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_arena2 hV.2.1 with ⟨_, _, _, rfl⟩
    dsimp only; intro n l hI hId hS
    exact (body1_summary _ hV ⟨n, l, hI, hId, hS⟩).2.2 n l hI hId hS
  · unfold Spec.linkReadPost; rw [body_at_2]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_arena2 hV.2.1 with ⟨_, _, _, rfl⟩
    dsimp only; intro n l hI hId hS
    exact (body2_summary _ hV ⟨n, l, hI, hId, hS⟩).2.2 n l hI hId hS
  · unfold Spec.linkWritePost; rw [body_at_3]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_arena3 hV.2.1 with ⟨_, _, _, _, rfl⟩
    dsimp only; intro n l hI hId hS hT
    exact (body3_summary _ hV ⟨n, l, hI, hId, hS, hT⟩).2.2 n l hI hId hS hT
  · unfold Spec.linkWritePost; rw [body_at_4]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_arena3 hV.2.1 with ⟨_, _, _, _, rfl⟩
    dsimp only; intro n l hI hId hS hT
    exact (body4_summary _ hV ⟨n, l, hI, hId, hS, hT⟩).2.2 n l hI hId hS hT
  · unfold Spec.widthPost; rw [body_at_5]; dsimp only
    intro q hV hS; exact (body5_summary q hV hS).2.2
  · unfold Spec.setWidthPost; rw [body_at_6]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_arena2 hV.2.1 with ⟨_, _, _, rfl⟩
    dsimp only; intro n l hI hId
    exact (body6_summary _ hV ⟨n, l, hI, hId⟩).2.2 n l hI hId
  · unfold Spec.wordPost; rw [body_at_7]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_arena1 hV.2.1 with ⟨_, _, rfl⟩
    dsimp only; intro n l hI hId
    exact (body7_summary _ hV ⟨n, l, hI, hId⟩).2.2 n l hI hId
  · unfold Spec.setWordPost; rw [body_at_8]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_arena2 hV.2.1 with ⟨_, _, _, rfl⟩
    dsimp only; intro n l hI hId hW
    exact (body8_summary _ hV ⟨n, l, hI, hId, hW⟩).2.2 n l hI hId hW
  · unfold Spec.inlineJoinPost; rw [body_at_9]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_tape3 hV.2.1 with ⟨_, _, _, _, rfl⟩
    dsimp only; intro len lim hT h1 h2 h3 h4 h5
    exact (body9_summary _ hV ⟨len, lim, hT, h1, h2, h3, h4, h5⟩).2.2 len lim hT h1 h2 h3 h4 h5
  · unfold Spec.flushExitPost; rw [body_at_10]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_arena4 hV.2.1 with ⟨_, _, _, _, _, rfl⟩
    dsimp only; intro n l hI hX hY
    exact (body10_summary _ hV ⟨n, l, hI, hX, hY⟩).2.2 n l hI hX hY

theorem post_11_17 :
    Spec.tapeJoinPost Captured.program 11 ∧ Spec.tapeJoinPost Captured.program 12 ∧
    Spec.stepSamePost Captured.program ∧ Spec.stepLtGtPost Captured.program 14 ∧
    Spec.stepLtGtPost Captured.program 15 ∧ Spec.stepEqPost Captured.program ∧
    Spec.elimLoopPost Captured.program := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_⟩
  · unfold Spec.tapeJoinPost; rw [body_at_11]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_tape4 hV.2.1 with ⟨_, _, _, _, _, rfl⟩
    dsimp only; intro len hL hT hX hY
    exact (body11_summary _ hV ⟨len, hL, hT, hX, hY⟩).2.2 len hL hT hX hY
  · unfold Spec.tapeJoinPost; rw [body_at_12]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_tape4 hV.2.1 with ⟨_, _, _, _, _, rfl⟩
    dsimp only; intro len hL hT hX hY
    exact (body12_summary _ hV ⟨len, hL, hT, hX, hY⟩).2.2 len hL hT hX hY
  · unfold Spec.stepSamePost; rw [body_at_13]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_arena1 hV.2.1 with ⟨_, _, rfl⟩
    dsimp only; intro n l hI hX
    exact (body13_summary _ hV ⟨n, l, hI, hX⟩).2.2 n l hI hX
  · unfold Spec.stepLtGtPost; rw [body_at_14]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_arena5 hV.2.1 with ⟨_, _, _, _, _, _, rfl⟩
    dsimp only; intro n l hI hX hY hW
    exact (body14_summary _ hV ⟨n, l, hI, hX, hY, hW⟩).2.2 n l hI hX hY hW
  · unfold Spec.stepLtGtPost; rw [body_at_15]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_arena5 hV.2.1 with ⟨_, _, _, _, _, _, rfl⟩
    dsimp only; intro n l hI hX hY hW
    exact (body15_summary _ hV ⟨n, l, hI, hX, hY, hW⟩).2.2 n l hI hX hY hW
  · unfold Spec.stepEqPost; rw [body_at_16]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_arena4 hV.2.1 with ⟨_, _, _, _, _, rfl⟩
    dsimp only; intro n l hI hX hY hW
    exact (body16_summary _ hV ⟨n, l, hI, hX, hY, hW⟩).2.2 n l hI hX hY hW
  · unfold Spec.elimLoopPost; rw [body_at_17]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_elim_loop hV.2.1 with ⟨_, _, _, _, _, _, _, rfl⟩
    dsimp only; intro n l m hD hL hA hV' hW hE
    exact (body17_summary _ hV ⟨n, l, m, hD, hL, hA, hV', hW, hE⟩).2.2 n l m hD hL hA hV' hW hE

theorem spec_property_ok : Spec.property Captured.program := by
  rcases post_0_10 with ⟨h0, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10⟩
  rcases post_11_17 with ⟨h11, h12, h13, h14, h15, h16, h17⟩
  exact ⟨h0, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15, h16, h17⟩

/-- Top-level Anneal Profile v2 verification theorem covering all 18 captured bodies (`body_0..body_17`). -/
public theorem verify : Expected.claim :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, all_bodies_verified, spec_property_ok⟩

end Proof
