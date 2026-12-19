module
prelude
public import Init.Data.BitVec.Lemmas
public import Init.Data.Nat.Lemmas
public import Init.Data.Nat.Bitwise.Lemmas
public import Init.Data.List.Lemmas
public import Init.Omega
public import Spec
public import Anneal.InitLemmas
public import Anneal.MirWp.V2Memory
public import Anneal.MirWp.V2ReturnMem
public import Anneal.MirWp.V2StepShield
public import Anneal.CallSummaryV2
public import Anneal.MirSymExec.V2.MemLawsBytes
public import Anneal.MirSymExec.V2.MemLawsCodec

set_option maxHeartbeats 200000

public section

namespace ElimCore

open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp Anneal.CallSummaryV2 Anneal.MirSymExec.V2

/-! ## Section 1: Unified Execution + Call-Site Safety Trace (`SafeTraceV2`) -/

/-- Call-site safety predicate on a state `s'` that just pushed a callee frame. -/
def CallGuard (p : Program) (safetyFn : String → Query → Prop) (s' : State) : Prop :=
  ∀ calleeFrame rest,
    s'.frames = calleeFrame :: rest →
    ∀ calleeBody,
      Trusted.MirSemantics.getElem? p.bodies calleeFrame.defId = some calleeBody →
      calleeBody.isUnsafe = true →
      match extractImmediateArgs
          ((calleeFrame.locals.drop 1).take calleeBody.argumentCount) with
      | some argVals =>
        safetyFn calleeBody.identity
          { args := argVals, callerMem := ⟨s'.mem.allocations⟩ }
      | none => False

theorem callGuard_single {p : Program} {safetyFn : String → Query → Prop}
    {callee : DefId} {calleeBody : Body}
    {f : FrameState} {rest : List FrameState} {cm : CallerMemory} {m : MemoryState}
    {argVals : List Val}
    (hDef : f.defId = callee)
    (hBody : Trusted.MirSemantics.getElem? p.bodies callee = some calleeBody)
    (hArgs : extractImmediateArgs ((f.locals.drop 1).take calleeBody.argumentCount) = some argVals)
    (hPre : safetyFn calleeBody.identity ⟨argVals, ⟨m.allocations⟩⟩) :
    CallGuard p safetyFn (stackStateV2 (f :: rest) cm m) := by
  intro cf cr hEq cb hCB _
  injection hEq with hF _
  subst hF
  rw [hDef] at hCB
  rw [hBody] at hCB
  injection hCB with hCbEq
  subst hCbEq
  rw [hArgs]
  exact hPre

/-- Inductive finite deterministic trace from `s` that terminates with an outcome
satisfying `post` and satisfies `CallGuard` at every frame-pushing call step. -/
inductive SafeTraceV2 (p : Program) (safetyFn : String → Query → Prop)
    (post : TerminalOut → Prop) : State → Prop where
  | done {s out} (hStep : evalStepV2 p s = .done out) (hPost : post out) :
      SafeTraceV2 p safetyFn post s
  | step {s s'} (hStep : evalStepV2 p s = .step s')
      (hCall : Nat.blt s.frames.length s'.frames.length = true → CallGuard p safetyFn s')
      (hNext : SafeTraceV2 p safetyFn post s') :
      SafeTraceV2 p safetyFn post s

/-- Non-call (same-depth or returning) step constructor: discharges `hCall` automatically. -/
theorem SafeTraceV2.same_depth {p : Program} {safetyFn : String → Query → Prop}
    {post : TerminalOut → Prop} {s s' : State}
    (hStep : evalStepV2 p s = .step s')
    (hLen : s'.frames.length ≤ s.frames.length)
    (hNext : SafeTraceV2 p safetyFn post s') :
    SafeTraceV2 p safetyFn post s :=
  .step hStep (fun hLt => by
    have h : s.frames.length < s'.frames.length := lt_of_blt_true hLt
    omega) hNext

theorem SafeTraceV2.to_runsV2 {p : Program} {safetyFn : String → Query → Prop}
    {post : TerminalOut → Prop} {s : State}
    (h : SafeTraceV2 p safetyFn post s) : RunsV2 p post s := by
  induction h with
  | done hStep hPost => exact runsV2_done hStep hPost
  | step hStep _ _ ih => exact runsV2_step hStep ih

private theorem stepV2_of_eval_done {p : Program} {s : State} {out : TerminalOut}
    {res : StepResult State TerminalOut}
    (hDone : evalStepV2 p s = .done out) (hStep : StepV2 p s res) :
    res = .done out := by
  rcases hStep with ⟨_, _, hEval⟩
  unfold evalStepV2Choice at hEval
  rw [hDone] at hEval
  exact hEval.symm

private theorem stepV2_of_eval_step {p : Program} {s s' : State}
    {res : StepResult State TerminalOut}
    (hSt : evalStepV2 p s = .step s') (hStep : StepV2 p s res) :
    res = .step s' := by
  rcases hStep with ⟨_, _, hEval⟩
  unfold evalStepV2Choice at hEval
  rw [hSt] at hEval
  exact hEval.symm

theorem SafeTraceV2.reaches_preserve {p : Program} {safetyFn : String → Query → Prop}
    {post : TerminalOut → Prop} {s₀ s : State}
    (hTr : SafeTraceV2 p safetyFn post s₀)
    (hReach : ReachesV2 p s₀ s) :
    SafeTraceV2 p safetyFn post s := by
  induction hReach with
  | refl => exact hTr
  | tail _ hStep ih =>
    cases ih with
    | done hD _ =>
      have hEq := stepV2_of_eval_done hD hStep
      cases hEq
    | step hS _ hNext =>
      have hEq := stepV2_of_eval_step hS hStep
      injection hEq with hSt
      subst hSt
      exact hNext

theorem SafeTraceV2.to_summary {p : Program} {safetyFn : String → Query → Prop}
    {q : Query} {s₀ : State} {out : TerminalOut}
    (hInit : initStateV2 p q = .ok s₀)
    (hTr : SafeTraceV2 p safetyFn (fun o => o = out) s₀) :
    WellFormedV2 p q ∧ BehaviorV2 p q out ∧ CallSiteSafetyV2 p safetyFn q := by
  have hWB := wellFormed_and_behaviorV2_of_runsV2 hInit hTr.to_runsV2
  refine ⟨hWB.1, hWB.2, ?_⟩
  intro s₀' s s' hInit' hReach hStep hLt
  rw [hInit] at hInit'
  injection hInit' with hEq0
  subst hEq0
  have hS := hTr.reaches_preserve hReach
  cases hS with
  | done hD _ =>
    have hEq := stepV2_of_eval_done hD hStep
    cases hEq
  | step hSt hCall _ =>
    have hEq := stepV2_of_eval_step hSt hStep
    injection hEq with hEq'
    subst hEq'
    exact hCall hLt

/-! ## Section 2: Allocation, Alignment, and Byte-Slice Helpers -/

theorem alloc_len_lt_isizeMax_aux :
    ∀ (seen : List AllocId) (allocs : List Allocation) (aid : AllocId) (a : Allocation),
      allocIdsValid seen allocs = true →
      findAllocation aid allocs = some a →
      a.bytes.length < isizeMaxBytes
  | _, [], _, _, _, hFind => by cases hFind
  | seen, x :: rest, aid, a, hValid, hFind => by
    unfold allocIdsValid at hValid
    have h1 := Bool.and_eq_true_iff.mp hValid
    have h2 := Bool.and_eq_true_iff.mp h1.1
    have h3 := Bool.and_eq_true_iff.mp h2.1
    unfold findAllocation at hFind
    cases hEq : Nat.beq x.allocId aid with
    | true =>
      rw [hEq] at hFind
      injection hFind with hx
      subst hx
      exact lt_of_blt_true h3.2
    | false =>
      rw [hEq] at hFind
      exact alloc_len_lt_isizeMax_aux (x.allocId :: seen) rest aid a h1.2 hFind

theorem alloc_len_lt_isizeMax {cm : CallerMemory} {aid : AllocId} {a : Allocation}
    (hValid : validCallerMemory cm = true)
    (hFind : findAllocation aid cm.allocations = some a) :
    a.bytes.length < isizeMaxBytes :=
  alloc_len_lt_isizeMax_aux [] cm.allocations aid a hValid hFind

theorem alloc_len_lt_u64 {cm : CallerMemory} {aid : AllocId} {a : Allocation}
    (hValid : validCallerMemory cm = true)
    (hFind : findAllocation aid cm.allocations = some a) :
    a.bytes.length < Nat.pow 2 64 :=
  Nat.lt_trans (alloc_len_lt_isizeMax hValid hFind) (by decide)

private theorem len_take_of_le {α : Type} :
    ∀ (xs : List α) (n : Nat), n ≤ xs.length → (xs.take n).length = n
  | _, 0, _ => rfl
  | [], _ + 1, h => False.elim (Nat.not_succ_le_zero _ h)
  | _ :: xs, k + 1, h => congrArg Nat.succ (len_take_of_le xs k (Nat.le_of_succ_le_succ h))

private theorem len_drop {α : Type} :
    ∀ (xs : List α) (n : Nat), (xs.drop n).length = xs.length - n
  | [], 0 => rfl
  | [], k + 1 => (Nat.zero_sub (k + 1)).symm
  | _ :: _, 0 => rfl
  | _ :: xs, k + 1 => by
    change (xs.drop k).length = (xs.length + 1) - (k + 1)
    rw [len_drop xs k, Nat.succ_sub_succ]

private theorem drop_drop_eq {α : Type} :
    ∀ (m k : Nat) (xs : List α), (xs.drop m).drop k = xs.drop (m + k)
  | 0, _, _ => by rw [Nat.zero_add]; rfl
  | _ + 1, _, [] => by simp
  | m + 1, k, _ :: xs => by rw [Nat.succ_add]; exact drop_drop_eq m k xs

private theorem drop_take_eq {α : Type} :
    ∀ (xs : List α) (k n : Nat), (xs.take n).drop k = (xs.drop k).take (n - k)
  | _, 0, n => by rw [Nat.sub_zero]; rfl
  | [], _ + 1, _ => by simp
  | _ :: _, _ + 1, 0 => by simp
  | _ :: xs, k + 1, n + 1 => by
    change (xs.take n).drop k = (xs.drop k).take ((n + 1) - (k + 1))
    rw [Nat.succ_sub_succ]
    exact drop_take_eq xs k n

private theorem take_take_le {α : Type} :
    ∀ {a b : Nat} (xs : List α), a ≤ b → (xs.take b).take a = xs.take a
  | 0, _, _, _ => rfl
  | _ + 1, 0, _, h => False.elim (Nat.not_succ_le_zero _ h)
  | _ + 1, _ + 1, [], _ => rfl
  | _ + 1, _ + 1, x :: xs, h =>
    congrArg (x :: ·) (take_take_le xs (Nat.le_of_succ_le_succ h))

private theorem drop_append_le {α : Type} :
    ∀ (xs ys : List α) (n : Nat), n ≤ xs.length → (xs ++ ys).drop n = xs.drop n ++ ys
  | _, _, 0, _ => rfl
  | [], _, _ + 1, h => False.elim (Nat.not_succ_le_zero _ h)
  | _ :: xs, ys, k + 1, h => drop_append_le xs ys k (Nat.le_of_succ_le_succ h)

private theorem take_append_ge {α : Type} :
    ∀ (xs ys : List α) (n : Nat), xs.length ≤ n →
      (xs ++ ys).take n = xs ++ ys.take (n - xs.length)
  | [], ys, n, _ => by change ys.take n = ys.take (n - 0); rw [Nat.sub_zero]
  | _ :: _, _, 0, h => False.elim (Nat.not_succ_le_zero _ h)
  | x :: xs, ys, k + 1, h => by
    change x :: (xs ++ ys).take k = x :: (xs ++ ys.take ((k + 1) - (xs.length + 1)))
    rw [Nat.succ_sub_succ]
    exact congrArg (x :: ·) (take_append_ge xs ys k (Nat.le_of_succ_le_succ h))

theorem isSliceAllInit_append {xs ys : List AllocByte}
    (hx : isSliceAllInit xs = true) (hy : isSliceAllInit ys = true) :
    isSliceAllInit (xs ++ ys) = true := by
  induction xs with
  | nil => exact hy
  | cons b rest ih =>
    cases b with
    | uninit => cases hx
    | init _ _ => exact ih hx

theorem isSliceAllInit_take_of_init :
    ∀ (xs : List AllocByte) (n : Nat),
      isSliceAllInit xs = true → isSliceAllInit (xs.take n) = true
  | _, 0, _ => rfl
  | [], _ + 1, _ => rfl
  | .uninit :: _, _ + 1, h => by cases h
  | .init _ _ :: rest, k + 1, h => isSliceAllInit_take_of_init rest k h

theorem isSliceAllInit_drop_of_init :
    ∀ (xs : List AllocByte) (n : Nat),
      isSliceAllInit xs = true → isSliceAllInit (xs.drop n) = true
  | xs, 0, h => h
  | [], _ + 1, _ => rfl
  | .uninit :: _, _ + 1, h => by cases h
  | .init _ _ :: rest, k + 1, h => isSliceAllInit_drop_of_init rest k h

theorem slice_sub_init {bs : List AllocByte} {off n k m : Nat}
    (hInit : isSliceAllInit ((bs.drop off).take n) = true)
    (hLe : k + m ≤ n) :
    isSliceAllInit ((bs.drop (off + k)).take m) = true := by
  have hEq : (bs.drop (off + k)).take m = (((bs.drop off).take n).drop k).take m := by
    rw [drop_take_eq, drop_drop_eq, take_take_le _ (by omega)]
  rw [hEq]
  exact isSliceAllInit_take_of_init _ _ (isSliceAllInit_drop_of_init _ _ hInit)

theorem anyByteHasProv_append {xs ys : List AllocByte}
    (hx : anyByteHasProv xs = false) (hy : anyByteHasProv ys = false) :
    anyByteHasProv (xs ++ ys) = false := by
  induction xs with
  | nil => exact hy
  | cons b rest ih =>
    cases b with
    | uninit => exact ih hx
    | init _ prov =>
      cases prov with
      | none => exact ih hx
      | some _ => cases hx

theorem anyByteHasProv_take_of_false :
    ∀ (xs : List AllocByte) (n : Nat),
      anyByteHasProv xs = false → anyByteHasProv (xs.take n) = false
  | _, 0, _ => rfl
  | [], _ + 1, _ => rfl
  | .uninit :: rest, k + 1, h => anyByteHasProv_take_of_false rest k h
  | .init _ none :: rest, k + 1, h => anyByteHasProv_take_of_false rest k h
  | .init _ (some _) :: _, _ + 1, h => by cases h

theorem anyByteHasProv_drop_of_false :
    ∀ (xs : List AllocByte) (n : Nat),
      anyByteHasProv xs = false → anyByteHasProv (xs.drop n) = false
  | xs, 0, h => h
  | [], _ + 1, _ => rfl
  | .uninit :: rest, k + 1, h => anyByteHasProv_drop_of_false rest k h
  | .init _ none :: rest, k + 1, h => anyByteHasProv_drop_of_false rest k h
  | .init _ (some _) :: _, _ + 1, h => by cases h

theorem slice_sub_noProv {bs : List AllocByte} {off n k m : Nat}
    (hNoP : anyByteHasProv ((bs.drop off).take n) = false)
    (hLe : k + m ≤ n) :
    anyByteHasProv ((bs.drop (off + k)).take m) = false := by
  have hEq : (bs.drop (off + k)).take m = (((bs.drop off).take n).drop k).take m := by
    rw [drop_take_eq, drop_drop_eq, take_take_le _ (by omega)]
  rw [hEq]
  exact anyByteHasProv_take_of_false _ _ (anyByteHasProv_drop_of_false _ _ hNoP)

theorem isSliceAllInit_take_two :
    ∀ (xs : List AllocByte),
      xs.length = 2 →
      isSliceAllInit xs = true →
      ∃ b0 b1 p0 p1, xs = [.init b0 p0, .init b1 p1]
  | [.init b0 p0, .init b1 p1], _, _ => ⟨b0, b1, p0, p1, rfl⟩
  | [.uninit, _], _, h => by cases h
  | [.init _ _, .uninit], _, h => by cases h
  | [], hLen, _ => by cases hLen
  | [_], hLen, _ => by cases hLen
  | _ :: _ :: _ :: _, hLen, _ => by cases hLen

theorem splice_sub_init {xs bs : List AllocByte} {off n wOff : Nat}
    (hInit : isSliceAllInit ((xs.drop off).take n) = true)
    (hBs : isSliceAllInit bs = true)
    (hW1 : off ≤ wOff) (hW2 : wOff + bs.length ≤ off + n)
    (hBound : off + n ≤ xs.length) :
    isSliceAllInit (((xs.take wOff ++ bs ++ xs.drop (wOff + bs.length)).drop off).take n) = true := by
  have hPreLen : (xs.take wOff).length = wOff := len_take_of_le xs wOff (by omega)
  have hDrop1 : (xs.take wOff ++ bs ++ xs.drop (wOff + bs.length)).drop off =
      ((xs.take wOff).drop off ++ bs) ++ xs.drop (wOff + bs.length) := by
    rw [List.append_assoc, drop_append_le (xs.take wOff) _ off (by omega), List.append_assoc]
  rw [hDrop1]
  have hLenA : ((xs.take wOff).drop off).length = wOff - off := by
    rw [len_drop, hPreLen]
  have hLenAB : ((xs.take wOff).drop off ++ bs).length = wOff - off + bs.length := by
    rw [List.length_append, hLenA]
  rw [take_append_ge _ _ n (by omega), hLenAB]
  refine isSliceAllInit_append (isSliceAllInit_append ?_ hBs) ?_
  · rw [drop_take_eq]
    have hSub : (xs.drop off).take (wOff - off) = ((xs.drop off).take n).take (wOff - off) :=
      (take_take_le _ (by omega)).symm
    rw [hSub]
    exact isSliceAllInit_take_of_init _ _ hInit
  · have hEq : xs.drop (wOff + bs.length) = xs.drop (off + (wOff - off + bs.length)) := by
      congr 1; omega
    rw [hEq]
    exact slice_sub_init hInit (by omega)

theorem splice_sub_noProv {xs bs : List AllocByte} {off n wOff : Nat}
    (hNoP : anyByteHasProv ((xs.drop off).take n) = false)
    (hBs : anyByteHasProv bs = false)
    (hW1 : off ≤ wOff) (hW2 : wOff + bs.length ≤ off + n)
    (hBound : off + n ≤ xs.length) :
    anyByteHasProv (((xs.take wOff ++ bs ++ xs.drop (wOff + bs.length)).drop off).take n) = false := by
  have hPreLen : (xs.take wOff).length = wOff := len_take_of_le xs wOff (by omega)
  have hDrop1 : (xs.take wOff ++ bs ++ xs.drop (wOff + bs.length)).drop off =
      ((xs.take wOff).drop off ++ bs) ++ xs.drop (wOff + bs.length) := by
    rw [List.append_assoc, drop_append_le (xs.take wOff) _ off (by omega), List.append_assoc]
  rw [hDrop1]
  have hLenA : ((xs.take wOff).drop off).length = wOff - off := by
    rw [len_drop, hPreLen]
  have hLenAB : ((xs.take wOff).drop off ++ bs).length = wOff - off + bs.length := by
    rw [List.length_append, hLenA]
  rw [take_append_ge _ _ n (by omega), hLenAB]
  refine anyByteHasProv_append (anyByteHasProv_append ?_ hBs) ?_
  · rw [drop_take_eq]
    have hSub : (xs.drop off).take (wOff - off) = ((xs.drop off).take n).take (wOff - off) :=
      (take_take_le _ (by omega)).symm
    rw [hSub]
    exact anyByteHasProv_take_of_false _ _ hNoP
  · have hEq : xs.drop (wOff + bs.length) = xs.drop (off + (wOff - off + bs.length)) := by
      congr 1; omega
    rw [hEq]
    exact slice_sub_noProv hNoP (by omega)

theorem splice_read_disjoint {xs bs : List AllocByte} {wOff rOff rLen : Nat}
    (hW : wOff + bs.length ≤ xs.length)
    (hDisj : rOff + rLen ≤ wOff ∨ wOff + bs.length ≤ rOff) :
    ((xs.take wOff ++ bs ++ xs.drop (wOff + bs.length)).drop rOff).take rLen =
      (xs.drop rOff).take rLen := by
  cases hDisj with
  | inl hLeft => exact listSplice_read_disjoint_left hLeft hW
  | inr hRight => exact listSplice_read_disjoint_right hRight hW

theorem isAligned_add_mul4 {a : Allocation} {off k : Nat}
    (hAl : isAligned a off 2 = true) :
    isAligned a (off + 4 * k) 2 = true := by
  unfold isAligned at hAl ⊢
  have h := Bool.and_eq_true_iff.mp hAl
  have hMod : off % 4 = 0 := Nat.eq_of_beq_eq_true h.2
  have hMod' : (off + 4 * k) % 4 = 0 := by omega
  refine Bool.and_eq_true_iff.mpr ⟨h.1, ?_⟩
  change Nat.beq ((off + 4 * k) % 4) 0 = true
  rw [hMod']; rfl

theorem isAligned_add_mul2 {a : Allocation} {off k : Nat}
    (hAl : isAligned a off 2 = true) :
    isAligned a (off + 2 * k) 1 = true := by
  unfold isAligned at hAl ⊢
  have h := Bool.and_eq_true_iff.mp hAl
  have hLog : 2 ≤ a.alignLog2 := Nat.le_of_ble_eq_true h.1
  have hMod : off % 4 = 0 := Nat.eq_of_beq_eq_true h.2
  have hMod' : (off + 2 * k) % 2 = 0 := by omega
  refine Bool.and_eq_true_iff.mpr ⟨Nat.ble_eq_true_of_le (by omega), ?_⟩
  change Nat.beq ((off + 2 * k) % 2) 0 = true
  rw [hMod']; rfl

theorem isAligned_zero (a : Allocation) (off : Nat) :
    isAligned a off 0 = true := by
  unfold isAligned
  have h1 : Nat.ble 0 a.alignLog2 = true := Nat.ble_eq_true_of_le (Nat.zero_le _)
  have h2 : Nat.beq (Nat.mod off (Nat.pow 2 0)) 0 = true := by
    change Nat.beq (off % 1) 0 = true
    rw [Nat.mod_one]; rfl
  rw [h1, h2]; rfl

theorem isInBounds_sub {a : Allocation} {off n k m : Nat}
    (hB : isInBounds a off n = true) (hLe : k + m ≤ n) :
    isInBounds a (off + k) m = true := by
  unfold isInBounds at hB ⊢
  have h := Nat.le_of_ble_eq_true hB
  exact Nat.ble_eq_true_of_le (by omega)

theorem ptrAddInMem_ok_of_alloc {m : MemoryState} {elemSize count : Nat}
    {p : PtrVal} {aid : AllocId} {a : Allocation}
    (hAid : p.allocId = some aid)
    (hFind : findAllocation aid m.allocations = some a)
    (hLive : a.live = true)
    (hDelta : count * elemSize < isizeMaxBytes)
    (hBound : p.offsetBytes.toNat + count * elemSize ≤ a.bytes.length) :
    ptrAddInMem m elemSize p count =
      .ok { p with offsetBytes := UInt64.ofNat (p.offsetBytes.toNat + count * elemSize) } := by
  unfold ptrAddInMem
  have hBlt : Nat.blt (count * elemSize) isizeMaxBytes = true := blt_true_of_lt hDelta
  have hBle : Nat.ble (p.offsetBytes.toNat + count * elemSize) a.bytes.length = true :=
    Nat.ble_eq_true_of_le hBound
  simp [hBlt, hAid, hFind, hLive, hBle]

theorem writeBytes_ok_of_alloc {m : MemoryState} {aid off alignLog2 : AllocId}
    {a : Allocation} {bs : List AllocByte}
    (hFind : findAllocation aid m.allocations = some a)
    (hLive : a.live = true)
    (hMut : a.mutability = .mut)
    (hNe : bs.length ≠ 0)
    (hBounds : isInBounds a off bs.length = true)
    (hAlign : isAligned a off alignLog2 = true) :
    writeBytes m ⟨aid, off⟩ alignLog2 bs =
      .ok { m with
        allocations := replaceAllocation
          { a with bytes := a.bytes.take off ++ bs ++ a.bytes.drop (off + bs.length) }
          m.allocations } := by
  unfold writeBytes
  have hBeq : Nat.beq bs.length 0 = false := by
    cases h : bs.length with
    | zero => exact False.elim (hNe h)
    | succ _ => rfl
  simp [hFind, hBeq, hLive, hBounds, hAlign, hMut]

/-! ## Section 3: `NarrowArenaInv` Operational & Preservation Lemmas -/

theorem decodeUInt_little_two_lt (b0 b1 : UInt8) :
    decodeUInt .little [b0, b1] < Nat.pow 2 16 := by
  change b0.toNat + 256 * (b1.toNat + 256 * 0) < 65536
  have h0 : b0.toNat < 256 := b0.toBitVec.isLt
  have h1 : b1.toNat < 256 := b1.toBitVec.isLt
  omega

theorem decodeUInt_little_encode_two {v : Nat} (hLt : v < 65536) :
    decodeUInt .little [UInt8.ofNat (v % 256), UInt8.ofNat ((v / 256) % 256)] = v := by
  change (UInt8.ofNat (v % 256)).toNat + 256 * ((UInt8.ofNat ((v / 256) % 256)).toNat + 256 * 0) = v
  have h0 : (UInt8.ofNat (v % 256)).toNat = v % 256 := Nat.mod_eq_of_lt (Nat.mod_lt _ (by decide))
  have h1 : (UInt8.ofNat ((v / 256) % 256)).toNat = (v / 256) % 256 :=
    Nat.mod_eq_of_lt (Nat.mod_lt _ (by decide))
  rw [h0, h1]
  omega

theorem decodeUInt_little_encode_four {v : Nat} (hLt : v < Nat.pow 2 32) :
    decodeUInt .little
      [UInt8.ofNat (v % 256),
       UInt8.ofNat ((v / 256) % 256),
       UInt8.ofNat ((v / 65536) % 256),
       UInt8.ofNat ((v / 16777216) % 256)] = v := by
  change (UInt8.ofNat (v % 256)).toNat +
    256 * ((UInt8.ofNat ((v / 256) % 256)).toNat +
      256 * ((UInt8.ofNat ((v / 65536) % 256)).toNat +
        256 * ((UInt8.ofNat ((v / 16777216) % 256)).toNat + 256 * 0))) = v
  have h0 : (UInt8.ofNat (v % 256)).toNat = v % 256 := Nat.mod_eq_of_lt (Nat.mod_lt _ (by decide))
  have h1 : (UInt8.ofNat ((v / 256) % 256)).toNat = (v / 256) % 256 :=
    Nat.mod_eq_of_lt (Nat.mod_lt _ (by decide))
  have h2 : (UInt8.ofNat ((v / 65536) % 256)).toNat = (v / 65536) % 256 :=
    Nat.mod_eq_of_lt (Nat.mod_lt _ (by decide))
  have h3 : (UInt8.ofNat ((v / 16777216) % 256)).toNat = (v / 16777216) % 256 :=
    Nat.mod_eq_of_lt (Nat.mod_lt _ (by decide))
  rw [h0, h1, h2, h3]
  have hPow : Nat.pow 2 32 = 4294967296 := by decide
  rw [hPow] at hLt
  omega

theorem scalar_u32_toNat_lt {sv : ScalarVal} (hW : sv.width = .i32) (hWf : sv.wf = true) :
    sv.bits.toNat < Nat.pow 2 32 := by
  cases sv with
  | mk w s bits =>
    dsimp only at hW hWf
    subst hW
    have hEq : truncateBits .i32 bits = bits := eq_of_beq hWf
    have hLt : (truncateBits .i32 bits).toNat < Nat.pow 2 32 := by
      unfold truncateBits bvZeroExtend bvExtractLsb
      have hExt : (bits.extractLsb 31 0).toNat < 2 ^ 32 := (bits.extractLsb 31 0).isLt
      have hMod : (BitVec.ofNat 128 (bits.extractLsb 31 0).toNat).toNat = (bits.extractLsb 31 0).toNat :=
        Nat.mod_eq_of_lt (Nat.lt_trans hExt (by decide))
      change (BitVec.ofNat 128 (bits.extractLsb 31 0).toNat).toNat < 2 ^ 32
      rw [hMod]; exact hExt
    rw [← hEq]; exact hLt

theorem checkValV2_scalar_ok {sv : ScalarVal} {w : IntWidth} {s : Bool}
    (hW : sv.width = w) (hS : sv.signed = s) (hWf : sv.wf = true) :
    checkValV2 (.scalar sv) (.int w s) = true := by
  cases sv with
  | mk w' s' bits =>
    dsimp only at hW hS hWf
    subst hW; subst hS
    unfold checkValV2 checkVal Val.ty?
    dsimp only
    rw [hWf]
    cases w' <;> cases s' <;> rfl

private theorem ite_bool_false {α : Type} {b : Bool} {t f : α}
    (h : b = false) : (if b = true then t else f) = f := by
  rw [h]; rfl

theorem encodeValV2_u16 (sv : ScalarVal) (hW : sv.width = .i16) (hS : sv.signed = false)
    (hWf : sv.wf = true) :
    let v := sv.bits.toNat
    encodeValV2 .little (.int .i16 false) (.scalar sv) =
      .ok [.init (UInt8.ofNat (v % 256)) none,
           .init (UInt8.ofNat ((v / 256) % 256)) none] := by
  have hChk := checkValV2_scalar_ok hW hS hWf
  cases sv with
  | mk w s bits =>
    dsimp only at hW hS hWf hChk
    subst hW; subst hS
    unfold encodeValV2
    rw [hChk]
    change encodeVal .little (.int .i16 false) (.scalar ⟨.i16, false, bits⟩) = _
    unfold encodeVal
    have hCV : checkVal (.scalar ⟨.i16, false, bits⟩) (.int .i16 false) = true := hChk
    rw [hCV]
    dsimp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte]
    unfold encodeUInt
    rw [show IntWidth.i16.byteSize = 2 from rfl]
    simp only [leBytesOfNat, List.map]
    rfl

theorem encodeValV2_u32 (sv : ScalarVal) (hW : sv.width = .i32) (hS : sv.signed = false)
    (hWf : sv.wf = true) :
    let v := sv.bits.toNat
    encodeValV2 .little (.int .i32 false) (.scalar sv) =
      .ok [.init (UInt8.ofNat (v % 256)) none,
           .init (UInt8.ofNat ((v / 256) % 256)) none,
           .init (UInt8.ofNat ((v / 65536) % 256)) none,
           .init (UInt8.ofNat ((v / 16777216) % 256)) none] := by
  have hChk := checkValV2_scalar_ok hW hS hWf
  cases sv with
  | mk w s bits =>
    dsimp only at hW hS hWf hChk
    subst hW; subst hS
    unfold encodeValV2
    rw [hChk]
    change encodeVal .little (.int .i32 false) (.scalar ⟨.i32, false, bits⟩) = _
    unfold encodeVal
    have hCV : checkVal (.scalar ⟨.i32, false, bits⟩) (.int .i32 false) = true := hChk
    rw [hCV]
    dsimp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte]
    unfold encodeUInt
    rw [show IntWidth.i32.byteSize = 4 from rfl]
    simp only [leBytesOfNat, List.map]
    have h2 : bits.toNat / 256 / 256 = bits.toNat / 65536 := Nat.div_div_eq_div_mul _ 256 256
    have h3 : bits.toNat / 65536 / 256 = bits.toNat / 16777216 := Nat.div_div_eq_div_mul _ 65536 256
    change Except.ok [AllocByte.init (UInt8.ofNat (bits.toNat % 256)) none,
                      AllocByte.init (UInt8.ofNat ((bits.toNat / 256) % 256)) none,
                      AllocByte.init (UInt8.ofNat ((bits.toNat / 256 / 256) % 256)) none,
                      AllocByte.init (UInt8.ofNat ((bits.toNat / 256 / 256 / 256) % 256)) none] = _
    rw [h2, h3]

/-- Exact effect of a single 16-bit link write on arena memory and disjoint allocations. -/
@[expose] def ArenaLinkUpdated (allocs allocs' : List Allocation) (ptr : PtrVal)
    (id side high val : Nat) : Prop :=
  (∀ aid, some aid ≠ ptr.allocId → findAllocation aid allocs' = findAllocation aid allocs) ∧
  (∀ id' side' high', side' < 2 → high' < 2 →
    Spec.arenaReadLink allocs' ptr id' side' high' =
      if id' = id ∧ side' = side ∧ high' = high then val
      else Spec.arenaReadLink allocs ptr id' side' high') ∧
  (∀ id',
    Spec.arenaReadWidth allocs' ptr id' = Spec.arenaReadWidth allocs ptr id' ∧
    Spec.arenaReadWord allocs' ptr id' = Spec.arenaReadWord allocs ptr id')

/-- Exact effect of a single 32-bit width (`lane = 2`) or word (`lane = 3`) write on arena memory
and disjoint allocations. -/
@[expose] def ArenaU32Updated (allocs allocs' : List Allocation) (ptr : PtrVal)
    (id lane val : Nat) : Prop :=
  (∀ aid, some aid ≠ ptr.allocId → findAllocation aid allocs' = findAllocation aid allocs) ∧
  (∀ id' side' high', side' < 2 → high' < 2 →
    Spec.arenaReadLink allocs' ptr id' side' high' = Spec.arenaReadLink allocs ptr id' side' high') ∧
  (∀ id' lane', (lane' = 2 ∨ lane' = 3) →
    Spec.readU32At allocs' ptr (16 * id' + 4 * lane') =
      if id' = id ∧ lane' = lane then val
      else Spec.readU32At allocs ptr (16 * id' + 4 * lane'))

/-- Loading a `u16` link half from a valid `NarrowArena` succeeds and returns `arenaReadLink < nodes`. -/
theorem arena_load_u16_ok {m : MemoryState} {ptr : PtrVal} {nodes limit id side high : Nat}
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hId : id < nodes) (hSide : side < 2) (hHigh : high < 2) :
    ∃ (aid : AllocId) (sv : ScalarVal),
      ptr.allocId = some aid ∧
      sv.width = .i16 ∧ sv.signed = false ∧ sv.wf = true ∧
      sv.bits.toNat < nodes ∧
      sv.bits.toNat = Spec.arenaReadLink m.allocations ptr id side high ∧
      loadIndirectV2 m (.int .i16 false)
        ⟨aid, ptr.offsetBytes.toNat + 16 * id + 4 * side + 2 * high⟩ = .ok (some (.scalar sv)) ∧
      checkValV2 (.scalar sv) (.int .i16 false) = true := by
  rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, hMut, hBounds, hAlign, hInit, hLinks, _⟩
    have hOff : ptr.offsetBytes.toNat + 16 * id + 4 * side + 2 * high =
        ptr.offsetBytes.toNat + (16 * id + 4 * side + 2 * high) := by omega
    have hSubB : isInBounds a (ptr.offsetBytes.toNat + 16 * id + 4 * side + 2 * high) 2 = true := by
      rw [hOff]; exact isInBounds_sub hBounds (by omega)
    have hSubAl : isAligned a (ptr.offsetBytes.toNat + 16 * id + 4 * side + 2 * high) 1 = true := by
      have hEq : ptr.offsetBytes.toNat + 16 * id + 4 * side + 2 * high =
          ptr.offsetBytes.toNat + 2 * (8 * id + 2 * side + high) := by omega
      rw [hEq]; exact isAligned_add_mul2 hAlign
    have hSubInit :
        isSliceAllInit ((a.bytes.drop (ptr.offsetBytes.toNat + 16 * id + 4 * side + 2 * high)).take 2) = true := by
      rw [hOff]; exact slice_sub_init hInit (by omega)
    have hRead : readBytes m ⟨aid, ptr.offsetBytes.toNat + 16 * id + 4 * side + 2 * high⟩ 2 1 =
        .ok ((a.bytes.drop (ptr.offsetBytes.toNat + 16 * id + 4 * side + 2 * high)).take 2) :=
      readBytes_ok_of_alloc hFind hLive hSubB hSubAl
    have hLen2 : ((a.bytes.drop (ptr.offsetBytes.toNat + 16 * id + 4 * side + 2 * high)).take 2).length = 2 := by
      have hLe := Nat.le_of_ble_eq_true hSubB
      exact len_take_of_le _ 2 (by rw [len_drop]; omega)
    rcases isSliceAllInit_take_two _ hLen2 hSubInit with ⟨b0, b1, p0, p1, hBytes⟩
    have hValLt : decodeUInt .little [b0, b1] < nodes :=
      hLinks id side high b0 b1 p0 p1 hId hSide hHigh hBytes
    have hLt16 : decodeUInt .little [b0, b1] < Nat.pow 2 16 := decodeUInt_little_two_lt b0 b1
    have hTrunc : truncateBits .i16 (BitVec.ofNat 128 (decodeUInt .little [b0, b1])) =
        BitVec.ofNat 128 (decodeUInt .little [b0, b1]) :=
      truncateBits_ofNat_of_lt .i16 hLt16
    let sv : ScalarVal := ⟨.i16, false, BitVec.ofNat 128 (decodeUInt .little [b0, b1])⟩
    have hToNat : sv.bits.toNat = decodeUInt .little [b0, b1] :=
      toNat_bvOfNat_128 (Nat.lt_trans hLt16 (by decide))
    have hReadLinkEq : Spec.arenaReadLink m.allocations ptr id side high =
        decodeUInt .little [b0, b1] := by
      unfold Spec.arenaReadLink Spec.readU16At
      rw [hAid]; dsimp only; rw [hFind]; dsimp only; rw [← hOff, hBytes]
    have hWfSv : sv.wf = true := by
      show (truncateBits .i16 _ == _) = true; rw [hTrunc]; exact beq_self_eq_true _
    have hBne : (truncateBits .i16 (BitVec.ofNat 128 (decodeUInt .little [b0, b1])) !=
        BitVec.ofNat 128 (decodeUInt .little [b0, b1])) = false := by
      rw [hTrunc]; exact bne_self_eq_false _
    refine ⟨aid, sv, rfl, rfl, rfl, hWfSv, by rw [hToNat]; exact hValLt,
      by rw [hToNat, hReadLinkEq], ?_, checkValV2_scalar_ok rfl rfl hWfSv⟩
    unfold loadIndirectV2
    rw [show layoutOfTyV2 (.int .i16 false) = some ⟨2, 1⟩ from rfl]
    dsimp only
    rw [hRead, hBytes]
    change (match (if (truncateBits .i16 (BitVec.ofNat 128 (decodeUInt .little [b0, b1])) !=
          BitVec.ofNat 128 (decodeUInt .little [b0, b1])) = true then
          Except.error FaultKind.unsupported
        else
          Except.ok (Val.scalar ⟨.i16, false,
            truncateBits .i16 (BitVec.ofNat 128 (decodeUInt .little [b0, b1]))⟩)) with
      | Except.ok v => Except.ok (some v)
      | Except.error k => Except.error k) = _
    rw [ite_bool_false hBne, hTrunc]

/-- Loading a `u32` (lane 2 = width, lane 3 = word) from a valid `NarrowArena` succeeds. -/
theorem arena_load_u32_ok {m : MemoryState} {ptr : PtrVal} {nodes limit id lane : Nat}
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hId : id < nodes) (hLane : lane = 2 ∨ lane = 3) :
    ∃ (aid : AllocId) (sv : ScalarVal),
      ptr.allocId = some aid ∧
      sv.width = .i32 ∧ sv.signed = false ∧ sv.wf = true ∧
      (lane = 3 → Nat.mod sv.bits.toNat Spec.flatSpace ≤ limit) ∧
      sv.bits.toNat = Spec.readU32At m.allocations ptr (16 * id + 4 * lane) ∧
      loadIndirectV2 m (.int .i32 false)
        ⟨aid, ptr.offsetBytes.toNat + 16 * id + 4 * lane⟩ = .ok (some (.scalar sv)) ∧
      checkValV2 (.scalar sv) (.int .i32 false) = true := by
  rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, hMut, hBounds, hAlign, hInit, _, hWords⟩
    have hOff : ptr.offsetBytes.toNat + 16 * id + 4 * lane =
        ptr.offsetBytes.toNat + (16 * id + 4 * lane) := by omega
    have hSubB : isInBounds a (ptr.offsetBytes.toNat + 16 * id + 4 * lane) 4 = true := by
      rw [hOff]; exact isInBounds_sub hBounds (by omega)
    have hSubAl : isAligned a (ptr.offsetBytes.toNat + 16 * id + 4 * lane) 2 = true := by
      have hEq : ptr.offsetBytes.toNat + 16 * id + 4 * lane =
          ptr.offsetBytes.toNat + 4 * (4 * id + lane) := by omega
      rw [hEq]; exact isAligned_add_mul4 hAlign
    have hSubInit :
        isSliceAllInit ((a.bytes.drop (ptr.offsetBytes.toNat + 16 * id + 4 * lane)).take 4) = true := by
      rw [hOff]; exact slice_sub_init hInit (by omega)
    have hRead : readBytes m ⟨aid, ptr.offsetBytes.toNat + 16 * id + 4 * lane⟩ 4 2 =
        .ok ((a.bytes.drop (ptr.offsetBytes.toNat + 16 * id + 4 * lane)).take 4) :=
      readBytes_ok_of_alloc hFind hLive hSubB hSubAl
    have hLen4 : ((a.bytes.drop (ptr.offsetBytes.toNat + 16 * id + 4 * lane)).take 4).length = 4 := by
      have hLe := Nat.le_of_ble_eq_true hSubB
      exact len_take_of_le _ 4 (by rw [len_drop]; omega)
    rcases isSliceAllInit_take_four _ hLen4 hSubInit with ⟨b0, b1, b2, b3, p0, p1, p2, p3, hBytes⟩
    have hLt32 : decodeUInt .little [b0, b1, b2, b3] < Nat.pow 2 32 :=
      decodeUInt_little_four_lt b0 b1 b2 b3
    have hTrunc : truncateBits .i32 (BitVec.ofNat 128 (decodeUInt .little [b0, b1, b2, b3])) =
        BitVec.ofNat 128 (decodeUInt .little [b0, b1, b2, b3]) :=
      truncateBits_i32_of_lt hLt32
    let sv : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 (decodeUInt .little [b0, b1, b2, b3])⟩
    have hToNat : sv.bits.toNat = decodeUInt .little [b0, b1, b2, b3] :=
      toNat_bvOfNat_128 (Nat.lt_trans hLt32 (by decide))
    have hReadU32Eq : Spec.readU32At m.allocations ptr (16 * id + 4 * lane) =
        decodeUInt .little [b0, b1, b2, b3] := by
      unfold Spec.readU32At
      rw [hAid]; dsimp only; rw [hFind]; dsimp only; rw [← hOff, hBytes]
    have hWfSv : sv.wf = true := by
      show (truncateBits .i32 _ == _) = true; rw [hTrunc]; exact beq_self_eq_true _
    have hBne : (truncateBits .i32 (BitVec.ofNat 128 (decodeUInt .little [b0, b1, b2, b3])) !=
        BitVec.ofNat 128 (decodeUInt .little [b0, b1, b2, b3])) = false := by
      rw [hTrunc]; exact bne_self_eq_false _
    refine ⟨aid, sv, rfl, rfl, rfl, hWfSv, ?_, by rw [hToNat, hReadU32Eq], ?_,
      checkValV2_scalar_ok rfl rfl hWfSv⟩
    · intro hL3
      subst hL3
      rw [hToNat]
      exact hWords id b0 b1 b2 b3 p0 p1 p2 p3 hId hBytes
    · unfold loadIndirectV2
      rw [show layoutOfTyV2 (.int .i32 false) = some ⟨4, 2⟩ from rfl]
      dsimp only
      rw [hRead, hBytes]
      change (match (if (truncateBits .i32 (BitVec.ofNat 128 (decodeUInt .little [b0, b1, b2, b3])) !=
            BitVec.ofNat 128 (decodeUInt .little [b0, b1, b2, b3])) = true then
            Except.error FaultKind.unsupported
          else
            Except.ok (Val.scalar ⟨.i32, false,
              truncateBits .i32 (BitVec.ofNat 128 (decodeUInt .little [b0, b1, b2, b3]))⟩)) with
        | Except.ok v => Except.ok (some v)
        | Except.error k => Except.error k) = _
      rw [ite_bool_false hBne, hTrunc]

/-- Storing a `u16` link half `< nodes` succeeds, preserves `NarrowArenaInv`, and satisfies
`ArenaLinkUpdated`. -/
theorem arena_store_u16_preserves {m : MemoryState} {ptr : PtrVal}
    {nodes limit id side high : Nat} {sv : ScalarVal}
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hId : id < nodes) (hSide : side < 2) (hHigh : high < 2)
    (hW : sv.width = .i16) (hS : sv.signed = false) (hWf : sv.wf = true)
    (hTo : sv.bits.toNat < nodes) :
    ∃ (aid : AllocId) (m' : MemoryState),
      ptr.allocId = some aid ∧
      storeIndirectV2 m (.int .i16 false)
        ⟨aid, ptr.offsetBytes.toNat + 16 * id + 4 * side + 2 * high⟩ (.scalar sv) = .ok m' ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Spec.NarrowArenaInv ⟨m'.allocations⟩ ptr nodes limit ∧
      ArenaLinkUpdated m.allocations m'.allocations ptr id side high sv.bits.toNat := by
  rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, hMut, hBounds, hAlign, hInit, hLinks, hWords⟩
    have hAidEq : a.allocId = aid := findAllocation_allocId hFind
    let wOff := ptr.offsetBytes.toNat + 16 * id + 4 * side + 2 * high
    have hOffEq : wOff = ptr.offsetBytes.toNat + (16 * id + 4 * side + 2 * high) := by omega
    have hSubB : isInBounds a wOff 2 = true := by
      rw [hOffEq]; exact isInBounds_sub hBounds (by omega)
    have hSubAl : isAligned a wOff 1 = true := by
      have hEq : wOff = ptr.offsetBytes.toNat + 2 * (8 * id + 2 * side + high) := by omega
      rw [hEq]; exact isAligned_add_mul2 hAlign
    let bs : List AllocByte :=
      [.init (UInt8.ofNat (sv.bits.toNat % 256)) none,
       .init (UInt8.ofNat ((sv.bits.toNat / 256) % 256)) none]
    have hEnc : encodeValV2 .little (.int .i16 false) (.scalar sv) = .ok bs :=
      encodeValV2_u16 sv hW hS hWf
    have hWB : writeBytes m ⟨aid, wOff⟩ 1 bs =
        .ok { m with
          allocations := replaceAllocation
            { a with bytes := a.bytes.take wOff ++ bs ++ a.bytes.drop (wOff + 2) }
            m.allocations } :=
      writeBytes_ok_of_alloc hFind hLive hMut (Nat.succ_ne_zero 1) hSubB hSubAl
    let a' : Allocation :=
      { a with bytes := a.bytes.take wOff ++ bs ++ a.bytes.drop (wOff + 2) }
    let m' : MemoryState := { m with allocations := replaceAllocation a' m.allocations }
    have hAllocIds : ∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations :=
      writeBytes_allocIds hWB (fun _ hb => mem_allocIdsOf hb)
    have hStore : storeIndirectV2 m (.int .i16 false) ⟨aid, wOff⟩ (.scalar sv) = .ok m' := by
      unfold storeIndirectV2 profileV2TargetEndian
      rw [show layoutOfTyV2 (.int .i16 false) = some ⟨2, 1⟩ from rfl]
      dsimp only
      rw [hEnc]; dsimp only; exact hWB
    have hFind' : findAllocation aid m'.allocations = some a' := by
      have h := findAllocation_replaceAllocation_same m.allocations a a' (by simpa [a', hAidEq] using hFind)
      simpa [m', a', hAidEq] using h
    have hLenA : a'.bytes.length = a.bytes.length :=
      listSplice_length (Nat.le_of_ble_eq_true hSubB)
    have hBounds' : isInBounds a' ptr.offsetBytes.toNat (16 * nodes) = true := by
      unfold isInBounds at hBounds ⊢; rw [hLenA]; exact hBounds
    have hInit' : isSliceAllInit ((a'.bytes.drop ptr.offsetBytes.toNat).take (16 * nodes)) = true :=
      splice_sub_init hInit rfl (by omega) (by dsimp [bs]; omega) (Nat.le_of_ble_eq_true hBounds)
    have hSameBytes : (a'.bytes.drop wOff).take 2 = bs :=
      listSplice_read_same (bs := bs) (by have h := Nat.le_of_ble_eq_true hSubB; omega)
    have hToLt16 : sv.bits.toNat < 65536 := by unfold Spec.narrowNodes at hNodes; omega
    refine ⟨aid, m', rfl, hStore, hAllocIds, ⟨hPos, hNodes, hLim, ?_⟩, ?_, ?_, ?_⟩
    · rw [hAid]
      refine ⟨a', hFind', hLive, hMut, hBounds', hAlign, hInit', ?_, ?_⟩
      · intro id' side' high' b0 b1 p0 p1 hId' hSide' hHigh' hRead'
        let rOff := ptr.offsetBytes.toNat + 16 * id' + 4 * side' + 2 * high'
        cases Nat.decEq rOff wOff with
        | isTrue hEqOff =>
          rw [show ptr.offsetBytes.toNat + 16 * id' + 4 * side' + 2 * high' = wOff from hEqOff] at hRead'
          rw [hSameBytes] at hRead'
          injection hRead' with h0 h1
          injection h0 with hb0 _
          injection h1 with h1' _
          injection h1' with hb1 _
          subst hb0; subst hb1
          rw [decodeUInt_little_encode_two hToLt16]; exact hTo
        | isFalse hNeOff =>
          have hDisj : rOff + 2 ≤ wOff ∨ wOff + 2 ≤ rOff := by omega
          have hOld : (a'.bytes.drop rOff).take 2 = (a.bytes.drop rOff).take 2 :=
            splice_read_disjoint (bs := bs) (Nat.le_of_ble_eq_true hSubB) hDisj
          rw [show ptr.offsetBytes.toNat + 16 * id' + 4 * side' + 2 * high' = rOff from rfl] at hRead'
          rw [hOld] at hRead'
          exact hLinks id' side' high' b0 b1 p0 p1 hId' hSide' hHigh' hRead'
      · intro id' b0 b1 b2 b3 p0 p1 p2 p3 hId' hRead'
        let rOff := ptr.offsetBytes.toNat + 16 * id' + 12
        have hDisj : rOff + 4 ≤ wOff ∨ wOff + 2 ≤ rOff := by omega
        have hOld : (a'.bytes.drop rOff).take 4 = (a.bytes.drop rOff).take 4 :=
          splice_read_disjoint (bs := bs) (Nat.le_of_ble_eq_true hSubB) hDisj
        rw [show ptr.offsetBytes.toNat + 16 * id' + 12 = rOff from rfl] at hRead'
        rw [hOld] at hRead'
        exact hWords id' b0 b1 b2 b3 p0 p1 p2 p3 hId' hRead'
    · intro otherAid hNe
      have hNeAid : a'.allocId ≠ otherAid := by
        intro hEq; apply hNe; rw [← hEq, hAid]; exact congrArg some hAidEq
      exact findAllocation_replaceAllocation_ne otherAid a' hNeAid m.allocations
    · intro id' side' high' hSide' hHigh'
      unfold Spec.arenaReadLink Spec.readU16At
      rw [hAid]; dsimp only; rw [hFind', hFind]; dsimp only
      let rOff := ptr.offsetBytes.toNat + (16 * id' + 4 * side' + 2 * high')
      cases Nat.decEq rOff wOff with
      | isTrue hEqOff =>
        have hEq3 : id' = id ∧ side' = side ∧ high' = high := by omega
        rw [ite_eq_left hEq3, show ptr.offsetBytes.toNat + (16 * id' + 4 * side' + 2 * high') = wOff from hEqOff,
            hSameBytes]
        exact decodeUInt_little_encode_two hToLt16
      | isFalse hNeOff =>
        have hNe3 : ¬(id' = id ∧ side' = side ∧ high' = high) := by omega
        rw [ite_eq_right hNe3]
        have hDisj : rOff + 2 ≤ wOff ∨ wOff + 2 ≤ rOff := by omega
        have hOld : (a'.bytes.drop rOff).take 2 = (a.bytes.drop rOff).take 2 :=
          splice_read_disjoint (bs := bs) (Nat.le_of_ble_eq_true hSubB) hDisj
        rw [show ptr.offsetBytes.toNat + (16 * id' + 4 * side' + 2 * high') = rOff from rfl, hOld]
    · intro id'
      constructor
      · unfold Spec.arenaReadWidth Spec.readU32At
        rw [hAid]; dsimp only; rw [hFind', hFind]; dsimp only
        let rOff := ptr.offsetBytes.toNat + (16 * id' + 8)
        have hDisj : rOff + 4 ≤ wOff ∨ wOff + 2 ≤ rOff := by omega
        have hOld : (a'.bytes.drop rOff).take 4 = (a.bytes.drop rOff).take 4 :=
          splice_read_disjoint (bs := bs) (Nat.le_of_ble_eq_true hSubB) hDisj
        rw [show ptr.offsetBytes.toNat + (16 * id' + 8) = rOff from rfl, hOld]
      · unfold Spec.arenaReadWord Spec.readU32At
        rw [hAid]; dsimp only; rw [hFind', hFind]; dsimp only
        let rOff := ptr.offsetBytes.toNat + (16 * id' + 12)
        have hDisj : rOff + 4 ≤ wOff ∨ wOff + 2 ≤ rOff := by omega
        have hOld : (a'.bytes.drop rOff).take 4 = (a.bytes.drop rOff).take 4 :=
          splice_read_disjoint (bs := bs) (Nat.le_of_ble_eq_true hSubB) hDisj
        rw [show ptr.offsetBytes.toNat + (16 * id' + 12) = rOff from rfl, hOld]

/-- Storing a `u32` into lane 2 (`width`) or lane 3 (`word`, with `mod flatSpace ≤ limit`)
succeeds, preserves `NarrowArenaInv`, and satisfies `ArenaU32Updated`. -/
theorem arena_store_u32_preserves {m : MemoryState} {ptr : PtrVal}
    {nodes limit id lane : Nat} {sv : ScalarVal}
    (hInv : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit)
    (hId : id < nodes) (hLane : lane = 2 ∨ lane = 3)
    (hW : sv.width = .i32) (hS : sv.signed = false) (hWf : sv.wf = true)
    (hWord : lane = 3 → Nat.mod sv.bits.toNat Spec.flatSpace ≤ limit) :
    ∃ (aid : AllocId) (m' : MemoryState),
      ptr.allocId = some aid ∧
      storeIndirectV2 m (.int .i32 false)
        ⟨aid, ptr.offsetBytes.toNat + 16 * id + 4 * lane⟩ (.scalar sv) = .ok m' ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Spec.NarrowArenaInv ⟨m'.allocations⟩ ptr nodes limit ∧
      ArenaU32Updated m.allocations m'.allocations ptr id lane sv.bits.toNat := by
  rcases hInv with ⟨hPos, hNodes, hLim, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, hMut, hBounds, hAlign, hInit, hLinks, hWords⟩
    have hAidEq : a.allocId = aid := findAllocation_allocId hFind
    let wOff := ptr.offsetBytes.toNat + 16 * id + 4 * lane
    have hOffEq : wOff = ptr.offsetBytes.toNat + (16 * id + 4 * lane) := by omega
    have hSubB : isInBounds a wOff 4 = true := by
      rw [hOffEq]; exact isInBounds_sub hBounds (by omega)
    have hSubAl : isAligned a wOff 2 = true := by
      have hEq : wOff = ptr.offsetBytes.toNat + 4 * (4 * id + lane) := by omega
      rw [hEq]; exact isAligned_add_mul4 hAlign
    have hVLt : sv.bits.toNat < Nat.pow 2 32 := scalar_u32_toNat_lt hW hWf
    let v := sv.bits.toNat
    let bs : List AllocByte :=
      [.init (UInt8.ofNat (v % 256)) none,
       .init (UInt8.ofNat ((v / 256) % 256)) none,
       .init (UInt8.ofNat ((v / 65536) % 256)) none,
       .init (UInt8.ofNat ((v / 16777216) % 256)) none]
    have hEnc : encodeValV2 .little (.int .i32 false) (.scalar sv) = .ok bs :=
      encodeValV2_u32 sv hW hS hWf
    have hWB : writeBytes m ⟨aid, wOff⟩ 2 bs =
        .ok { m with
          allocations := replaceAllocation
            { a with bytes := a.bytes.take wOff ++ bs ++ a.bytes.drop (wOff + 4) }
            m.allocations } :=
      writeBytes_ok_of_alloc hFind hLive hMut (Nat.succ_ne_zero 3) hSubB hSubAl
    let a' : Allocation :=
      { a with bytes := a.bytes.take wOff ++ bs ++ a.bytes.drop (wOff + 4) }
    let m' : MemoryState := { m with allocations := replaceAllocation a' m.allocations }
    have hAllocIds : ∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations :=
      writeBytes_allocIds hWB (fun _ hb => mem_allocIdsOf hb)
    have hStore : storeIndirectV2 m (.int .i32 false) ⟨aid, wOff⟩ (.scalar sv) = .ok m' := by
      unfold storeIndirectV2 profileV2TargetEndian
      rw [show layoutOfTyV2 (.int .i32 false) = some ⟨4, 2⟩ from rfl]
      dsimp only
      rw [hEnc]; dsimp only; exact hWB
    have hFind' : findAllocation aid m'.allocations = some a' := by
      have h := findAllocation_replaceAllocation_same m.allocations a a' (by simpa [a', hAidEq] using hFind)
      simpa [m', a', hAidEq] using h
    have hLenA : a'.bytes.length = a.bytes.length :=
      listSplice_length (Nat.le_of_ble_eq_true hSubB)
    have hBounds' : isInBounds a' ptr.offsetBytes.toNat (16 * nodes) = true := by
      unfold isInBounds at hBounds ⊢; rw [hLenA]; exact hBounds
    have hInit' : isSliceAllInit ((a'.bytes.drop ptr.offsetBytes.toNat).take (16 * nodes)) = true :=
      splice_sub_init hInit rfl (by omega) (by dsimp [bs]; omega) (Nat.le_of_ble_eq_true hBounds)
    have hSameBytes : (a'.bytes.drop wOff).take 4 = bs :=
      listSplice_read_same (bs := bs) (by have h := Nat.le_of_ble_eq_true hSubB; omega)
    refine ⟨aid, m', rfl, hStore, hAllocIds, ⟨hPos, hNodes, hLim, ?_⟩, ?_, ?_, ?_⟩
    · rw [hAid]
      refine ⟨a', hFind', hLive, hMut, hBounds', hAlign, hInit', ?_, ?_⟩
      · intro id' side' high' b0 b1 p0 p1 hId' hSide' hHigh' hRead'
        let rOff := ptr.offsetBytes.toNat + 16 * id' + 4 * side' + 2 * high'
        have hDisj : rOff + 2 ≤ wOff ∨ wOff + 4 ≤ rOff := by omega
        have hOld : (a'.bytes.drop rOff).take 2 = (a.bytes.drop rOff).take 2 :=
          splice_read_disjoint (bs := bs) (Nat.le_of_ble_eq_true hSubB) hDisj
        rw [show ptr.offsetBytes.toNat + 16 * id' + 4 * side' + 2 * high' = rOff from rfl] at hRead'
        rw [hOld] at hRead'
        exact hLinks id' side' high' b0 b1 p0 p1 hId' hSide' hHigh' hRead'
      · intro id' b0 b1 b2 b3 p0 p1 p2 p3 hId' hRead'
        let rOff := ptr.offsetBytes.toNat + 16 * id' + 12
        cases Nat.decEq rOff wOff with
        | isTrue hEqOff =>
          have hL3 : lane = 3 := by omega
          rw [show ptr.offsetBytes.toNat + 16 * id' + 12 = wOff from hEqOff] at hRead'
          rw [hSameBytes] at hRead'
          injection hRead' with h0 h1
          injection h0 with hb0 _
          injection h1 with h1' h2
          injection h1' with hb1 _
          injection h2 with h2' h3
          injection h2' with hb2 _
          injection h3 with h3' _
          injection h3' with hb3 _
          subst hb0; subst hb1; subst hb2; subst hb3
          rw [decodeUInt_little_encode_four hVLt]
          exact hWord hL3
        | isFalse hNeOff =>
          have hDisj : rOff + 4 ≤ wOff ∨ wOff + 4 ≤ rOff := by omega
          have hOld : (a'.bytes.drop rOff).take 4 = (a.bytes.drop rOff).take 4 :=
            splice_read_disjoint (bs := bs) (Nat.le_of_ble_eq_true hSubB) hDisj
          rw [show ptr.offsetBytes.toNat + 16 * id' + 12 = rOff from rfl] at hRead'
          rw [hOld] at hRead'
          exact hWords id' b0 b1 b2 b3 p0 p1 p2 p3 hId' hRead'
    · intro otherAid hNe
      have hNeAid : a'.allocId ≠ otherAid := by
        intro hEq; apply hNe; rw [← hEq, hAid]; exact congrArg some hAidEq
      exact findAllocation_replaceAllocation_ne otherAid a' hNeAid m.allocations
    · intro id' side' high' hSide' hHigh'
      unfold Spec.arenaReadLink Spec.readU16At
      rw [hAid]; dsimp only; rw [hFind', hFind]; dsimp only
      let rOff := ptr.offsetBytes.toNat + (16 * id' + 4 * side' + 2 * high')
      have hDisj : rOff + 2 ≤ wOff ∨ wOff + 4 ≤ rOff := by omega
      have hOld : (a'.bytes.drop rOff).take 2 = (a.bytes.drop rOff).take 2 :=
        splice_read_disjoint (bs := bs) (Nat.le_of_ble_eq_true hSubB) hDisj
      rw [show ptr.offsetBytes.toNat + (16 * id' + 4 * side' + 2 * high') = rOff from rfl, hOld]
    · intro id' lane' hLane'
      unfold Spec.readU32At
      rw [hAid]; dsimp only; rw [hFind', hFind]; dsimp only
      let rOff := ptr.offsetBytes.toNat + (16 * id' + 4 * lane')
      cases Nat.decEq rOff wOff with
      | isTrue hEqOff =>
        have hEq2 : id' = id ∧ lane' = lane := by omega
        rw [ite_eq_left hEq2, show ptr.offsetBytes.toNat + (16 * id' + 4 * lane') = wOff from hEqOff,
            hSameBytes]
        exact decodeUInt_little_encode_four hVLt
      | isFalse hNeOff =>
        have hNe2 : ¬(id' = id ∧ lane' = lane) := by omega
        rw [ite_eq_right hNe2]
        have hDisj : rOff + 4 ≤ wOff ∨ wOff + 4 ≤ rOff := by omega
        have hOld : (a'.bytes.drop rOff).take 4 = (a.bytes.drop rOff).take 4 :=
          splice_read_disjoint (bs := bs) (Nat.le_of_ble_eq_true hSubB) hDisj
        rw [show ptr.offsetBytes.toNat + (16 * id' + 4 * lane') = rOff from rfl, hOld]

/-! ## Section 4: Tape 16-Byte Unaligned Load/Store Lemmas (`inline_join`) -/

private theorem uint8_ofNat_toNat (b : UInt8) : UInt8.ofNat b.toNat = b := by
  cases b with
  | ofBitVec bv =>
    have hNat : (BitVec.ofNat 8 bv.toNat).toNat = bv.toNat := Nat.mod_eq_of_lt bv.isLt
    exact congrArg UInt8.ofBitVec (bitVec_eq_of_toNat_eq hNat)

private theorem decode_encode_u8_byte (b : UInt8) (p : Option AllocId) :
    let sv : ScalarVal := ⟨.i8, false, BitVec.ofNat 128 b.toNat⟩
    decodeValV2 .little (.int .i8 false) [.init b p] = .ok (some (.scalar sv)) ∧
    checkValV2 (.scalar sv) (.int .i8 false) = true ∧
    encodeValV2 .little (.int .i8 false) (.scalar sv) = .ok [.init b none] := by
  have hLt : b.toNat < Nat.pow 2 8 := b.toBitVec.isLt
  have hTrunc : truncateBits .i8 (BitVec.ofNat 128 b.toNat) = BitVec.ofNat 128 b.toNat :=
    truncateBits_ofNat_of_lt .i8 hLt
  have hToNat : (BitVec.ofNat 128 b.toNat).toNat = b.toNat :=
    toNat_bvOfNat_128 (Nat.lt_trans hLt (by decide))
  have hDecU : decodeUInt .little [b] = b.toNat := by
    change b.toNat + 256 * 0 = b.toNat; omega
  have hWf : (⟨.i8, false, BitVec.ofNat 128 b.toNat⟩ : ScalarVal).wf = true := by
    show (truncateBits .i8 _ == _) = true; rw [hTrunc]; exact beq_self_eq_true _
  have hChk : checkValV2 (.scalar ⟨.i8, false, BitVec.ofNat 128 b.toNat⟩) (.int .i8 false) = true :=
    checkValV2_scalar_ok rfl rfl hWf
  have hBne : (truncateBits .i8 (BitVec.ofNat 128 b.toNat) != BitVec.ofNat 128 b.toNat) = false := by
    rw [hTrunc]; exact bne_self_eq_false _
  refine ⟨?_, hChk, ?_⟩
  · change (match (if (truncateBits .i8 (BitVec.ofNat 128 (decodeUInt .little [b])) !=
          BitVec.ofNat 128 (decodeUInt .little [b])) = true then
          Except.error FaultKind.unsupported
        else
          Except.ok (Val.scalar ⟨.i8, false,
            truncateBits .i8 (BitVec.ofNat 128 (decodeUInt .little [b]))⟩)) with
      | Except.ok v => Except.ok (some v)
      | Except.error k => Except.error k) = _
    rw [hDecU, ite_bool_false hBne, hTrunc]
  · unfold encodeValV2
    rw [hChk]
    change encodeVal .little (.int .i8 false) (.scalar ⟨.i8, false, BitVec.ofNat 128 b.toNat⟩) = _
    unfold encodeVal
    have hCV : checkVal (.scalar ⟨.i8, false, BitVec.ofNat 128 b.toNat⟩) (.int .i8 false) = true := hChk
    rw [hCV]
    dsimp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte]
    rw [hToNat]
    unfold encodeUInt leBytesOfNat
    have hOf : UInt8.ofNat (b.toNat % 256) = b := by
      rw [Nat.mod_eq_of_lt hLt]; exact uint8_ofNat_toNat b
    change Except.ok [AllocByte.init (UInt8.ofNat (b.toNat % 256)) none] = _
    rw [hOf]

theorem take_drop_splice {α : Type} {xs bs : List α} {wOff : Nat}
    (hWLe : wOff ≤ xs.length) :
    ((xs.take wOff ++ bs ++ xs.drop (wOff + bs.length)).drop wOff).take bs.length = bs := by
  have hDropApp : ∀ (l1 l2 : List α), (l1 ++ l2).drop l1.length = l2 := by
    intro l1; induction l1 with
    | nil => intro _; rfl
    | cons _ t ih => intro l2; exact ih l2
  have hTakeApp : ∀ (l1 l2 : List α), (l1 ++ l2).take l1.length = l1 := by
    intro l1; induction l1 with
    | nil => intro _; rfl
    | cons x t ih => intro l2; exact congrArg (x :: ·) (ih l2)
  have hTkLen : (xs.take wOff).length = wOff := len_take_of_le xs wOff hWLe
  rw [List.append_assoc]
  have hD := hDropApp (xs.take wOff) (bs ++ xs.drop (wOff + bs.length))
  rw [hTkLen] at hD
  rw [hD, hTakeApp]

theorem decode_encode_u8_chunks :
    ∀ (k : Nat) (bs : List AllocByte),
      bs.length = k →
      isSliceAllInit bs = true →
      ∃ vs : List Val,
        vs.length = k ∧
        decodeFixedChunks 1 (decodeValV2 .little (.int .i8 false)) k bs = .ok (some vs) ∧
        checkValUniformV2 (fun v => checkValV2 v (.int .i8 false)) vs = true ∧
        ∃ bs' : List AllocByte,
          bs'.length = k ∧
          isSliceAllInit bs' = true ∧
          anyByteHasProv bs' = false ∧
          Spec.extractInitBytes bs' = Spec.extractInitBytes bs ∧
          encodeValListWith (encodeValV2 .little (.int .i8 false)) vs = .ok bs'
  | 0, [], _, _ => ⟨[], rfl, rfl, rfl, [], rfl, rfl, rfl, rfl, rfl⟩
  | 0, _ :: _, hLen, _ => by cases hLen
  | _ + 1, [], hLen, _ => by cases hLen
  | k + 1, .uninit :: _, _, hInit => by cases hInit
  | k + 1, .init b p :: rest, hLen, hInit => by
    have hRestLen : rest.length = k := Nat.succ.inj hLen
    rcases decode_encode_u8_chunks k rest hRestLen hInit with
      ⟨vs, hVsLen, hDecRest, hChkRest, bs', hBs'Len, hBs'Init, hBs'NoP, hBs'Ext, hEncRest⟩
    rcases decode_encode_u8_byte b p with ⟨hDec1, hChk1, hEnc1⟩
    let v0 : Val := .scalar ⟨.i8, false, BitVec.ofNat 128 b.toNat⟩
    refine ⟨v0 :: vs, congrArg Nat.succ hVsLen, ?_, ?_, .init b none :: bs',
      congrArg Nat.succ hBs'Len, hBs'Init, hBs'NoP, congrArg (b :: ·) hBs'Ext, ?_⟩
    · unfold decodeFixedChunks
      change (match decodeValV2 .little (.int .i8 false) [.init b p],
          decodeFixedChunks 1 (decodeValV2 .little (.int .i8 false)) k rest with
        | Except.error k, _ => Except.error k
        | _, Except.error k => Except.error k
        | Except.ok none, _ => Except.ok none
        | _, Except.ok none => Except.ok none
        | Except.ok (some v), Except.ok (some vs) => Except.ok (some (v :: vs))) = _
      rw [hDec1, hDecRest]
    · unfold checkValUniformV2
      rw [show checkValV2 v0 (.int .i8 false) = true from hChk1, hChkRest]; rfl
    · unfold encodeValListWith
      rw [show encodeValV2 .little (.int .i8 false) v0 = .ok [.init b none] from hEnc1, hEncRest]
      rfl

/-- Unaligned 16-byte array read from a valid tape allocation succeeds and returns a valid
`[u8; 16]` value whose re-encoding is 16 initialized provenance-free bytes matching the tape. -/
theorem tape_read16_ok {m : MemoryState} {v : PtrVal} {len limit stop p : Nat}
    (hW : v.width = .isize)
    (hBound64 : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hInv : Spec.TapeInv ⟨m.allocations⟩ v len limit stop)
    (hIn : p + 16 ≤ len) :
    ∃ (aid : AllocId) (arrVal : Val) (encBytes : List AllocByte),
      v.allocId = some aid ∧
      checkValV2 arrVal (.array (.int .i8 false) 16) = true ∧
      encBytes.length = 16 ∧
      isSliceAllInit encBytes = true ∧
      anyByteHasProv encBytes = false ∧
      Spec.extractInitBytes encBytes = Spec.readTapeSlice m.allocations v p 16 ∧
      encodeValV2 .little (.array (.int .i8 false) 16) arrVal = .ok encBytes ∧
      execCoreCallOp m (.ptrReadUnaligned .shared (.array (.int .i8 false) 16))
        [(.rawPtr .shared (.array (.int .i8 false) 16),
          .ptr { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + p) })]
        (.array (.int .i8 false) 16) = .ok arrVal := by
  rcases hInv with ⟨hLim, hStop, hLen, hRest⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, hMut, hBounds, hInit, hNoP⟩
    have hOffToNat : (UInt64.ofNat (v.offsetBytes.toNat + p)).toNat = v.offsetBytes.toNat + p :=
      toNat_uint64_ofNat_lt (by omega)
    have hSubB : isInBounds a (v.offsetBytes.toNat + p) 16 = true :=
      isInBounds_sub hBounds hIn
    have hSubInit : isSliceAllInit ((a.bytes.drop (v.offsetBytes.toNat + p)).take 16) = true :=
      slice_sub_init hInit hIn
    have hSubNoP : anyByteHasProv ((a.bytes.drop (v.offsetBytes.toNat + p)).take 16) = false :=
      slice_sub_noProv hNoP hIn
    have hSliceLen : ((a.bytes.drop (v.offsetBytes.toNat + p)).take 16).length = 16 := by
      have hLe := Nat.le_of_ble_eq_true hSubB
      exact len_take_of_le _ 16 (by rw [len_drop]; omega)
    rcases decode_encode_u8_chunks 16 _ hSliceLen hSubInit with
      ⟨vs, hVsLen, hDecChunks, hChkAll, encBytes, hEncLen, hEncInit, hEncNoP, hEncExt, hEncList⟩
    have hChkArr : checkValV2 (.array vs) (.array (.int .i8 false) 16) = true := by
      unfold checkValV2
      simp [hVsLen, hChkAll]
    have hEncArr : encodeValV2 .little (.array (.int .i8 false) 16) (.array vs) = .ok encBytes := by
      unfold encodeValV2
      rw [hChkArr]
      dsimp only [Bool.not_true, Bool.false_eq_true, ↓reduceIte]
      have hLay : (layoutOfTyV2 (.int .i8 false)).isSome = true := rfl
      have hBeq : Nat.beq vs.length 16 = true := by rw [hVsLen]; rfl
      simp [hLay, hBeq, hEncList]
    have hRead : readBytes m ⟨aid, v.offsetBytes.toNat + p⟩ 16 0 =
        .ok ((a.bytes.drop (v.offsetBytes.toNat + p)).take 16) :=
      readBytes_ok_of_alloc hFind hLive hSubB (isAligned_zero a _)
    have hExtSlice : Spec.extractInitBytes encBytes = Spec.readTapeSlice m.allocations v p 16 := by
      unfold Spec.readTapeSlice; rw [hAid]; dsimp only; rw [hFind]; exact hEncExt
    refine ⟨aid, .array vs, encBytes, rfl, hChkArr, hEncLen, hEncInit, hEncNoP, hExtSlice, hEncArr, ?_⟩
    unfold execCoreCallOp
    dsimp only
    rw [hW]
    have hGuard :
        (!Mutability.beq .shared .shared ||
          !MirTy.beq (.array (.int .i8 false) 16) (.array (.int .i8 false) 16) ||
          !MirTy.beq (.array (.int .i8 false) 16) (.array (.int .i8 false) 16) ||
          isUnsizedTy (.array (.int .i8 false) 16) ||
          !isSupportedV2PointeeTy (.array (.int .i8 false) 16) ||
          !IntWidth.beq .isize .isize) = false := by decide
    rw [ite_bool_false hGuard]
    rw [show layoutOfTyV2 (.array (.int .i8 false) 16) = some ⟨16, 0⟩ from rfl]
    dsimp only
    rw [hOffToNat]
    rw [ite_bool_false (show Nat.beq 16 0 = false from rfl)]
    rw [hRead]
    dsimp only
    rw [ite_bool_false hSubNoP]
    unfold decodeValV2 profileV2TargetEndian
    rw [show layoutOfTyV2 (.int .i8 false) = some ⟨1, 0⟩ from rfl]
    dsimp only
    have hBeqLen : (!Nat.beq ((a.bytes.drop (v.offsetBytes.toNat + p)).take 16).length (16 * 1)) = false := by
      rw [hSliceLen]; rfl
    rw [ite_bool_false hBeqLen, hDecChunks]

theorem getElem_splice_lt {α : Type} {xs bs : List α} {wOff idx : Nat}
    (hWLe : wOff ≤ xs.length) (hLt : idx < wOff) :
    Trusted.MirSemantics.getElem? (xs.take wOff ++ bs ++ xs.drop (wOff + bs.length)) idx =
      Trusted.MirSemantics.getElem? xs idx := by
  have h1 : ∀ (l1 l2 : List α) (i : Nat), i < l1.length →
      Trusted.MirSemantics.getElem? (l1 ++ l2) i = Trusted.MirSemantics.getElem? l1 i := by
    intro l1; induction l1 with
    | nil => intro _ i h; cases h
    | cons x t ih =>
      intro l2 i h
      cases i with
      | zero => rfl
      | succ k => exact ih l2 k (Nat.lt_of_succ_lt_succ h)
  have h2 : ∀ (l : List α) (n i : Nat), i < n →
      Trusted.MirSemantics.getElem? (l.take n) i = Trusted.MirSemantics.getElem? l i := by
    intro l; induction l with
    | nil => intro n i _; cases n <;> cases i <;> rfl
    | cons x t ih =>
      intro n i h
      cases n with
      | zero => cases h
      | succ m =>
        cases i with
        | zero => rfl
        | succ k => exact ih m k (Nat.lt_of_succ_lt_succ h)
  have hTk : (xs.take wOff).length = wOff := len_take_of_le xs wOff hWLe
  rw [List.append_assoc, h1 (xs.take wOff) (bs ++ xs.drop (wOff + bs.length)) idx (by omega)]
  exact h2 xs wOff idx hLt

/-- Unaligned 16-byte array write into a valid tape allocation succeeds, preserves `TapeInv`
(at any `stop' ≤ limit`), only touches bytes at offsets `≥ p`, and writes `encBytes` at `p`. -/
theorem tape_write16_preserves {m : MemoryState} {v : PtrVal}
    {len limit stop stop' p : Nat} {arrVal : Val} {encBytes : List AllocByte}
    (hW : v.width = .isize)
    (hBound64 : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hInv : Spec.TapeInv ⟨m.allocations⟩ v len limit stop)
    (hStop' : stop' ≤ limit)
    (hIn : p + 16 ≤ len)
    (hChk : checkValV2 arrVal (.array (.int .i8 false) 16) = true)
    (hEncLen : encBytes.length = 16)
    (hEncInit : isSliceAllInit encBytes = true)
    (hEncNoP : anyByteHasProv encBytes = false)
    (hEnc : encodeValV2 .little (.array (.int .i8 false) 16) arrVal = .ok encBytes) :
    ∃ (aid : AllocId) (m' : MemoryState),
      v.allocId = some aid ∧
      execCoreContractOpInfallible m (.ptrWriteUnaligned (.array (.int .i8 false) 16))
        [(.rawPtr .mut (.array (.int .i8 false) 16),
          .ptr { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + p) }),
         (.array (.int .i8 false) 16, arrVal)]
        .unit = .ok (.unit, m') ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Spec.TapeInv ⟨m'.allocations⟩ v len limit stop' ∧
      Spec.TapeOnlyAfterStop m.allocations m'.allocations v p ∧
      Spec.readTapeSlice m'.allocations v p 16 = Spec.extractInitBytes encBytes := by
  rcases hInv with ⟨hLim, hStop, hLen, hRest⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, hMut, hBounds, hInit, hNoP⟩
    have hAidEq : a.allocId = aid := findAllocation_allocId hFind
    have hOffToNat : (UInt64.ofNat (v.offsetBytes.toNat + p)).toNat = v.offsetBytes.toNat + p :=
      toNat_uint64_ofNat_lt (by omega)
    let wOff := v.offsetBytes.toNat + p
    have hSubB : isInBounds a wOff encBytes.length = true := by
      rw [hEncLen]; exact isInBounds_sub hBounds hIn
    have hWB : writeBytes m ⟨aid, wOff⟩ 0 encBytes =
        .ok { m with
          allocations := replaceAllocation
            { a with bytes := a.bytes.take wOff ++ encBytes ++ a.bytes.drop (wOff + encBytes.length) }
            m.allocations } :=
      writeBytes_ok_of_alloc hFind hLive hMut (by omega) hSubB (isAligned_zero a _)
    let a' : Allocation :=
      { a with bytes := a.bytes.take wOff ++ encBytes ++ a.bytes.drop (wOff + encBytes.length) }
    let m' : MemoryState := { m with allocations := replaceAllocation a' m.allocations }
    have hAllocIds : ∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations :=
      writeBytes_allocIds hWB (fun _ hb => mem_allocIdsOf hb)
    have hFind' : findAllocation aid m'.allocations = some a' := by
      have h := findAllocation_replaceAllocation_same m.allocations a a' (by simpa [a', hAidEq] using hFind)
      simpa [m', a', hAidEq] using h
    have hLenA : a'.bytes.length = a.bytes.length :=
      listSplice_length (Nat.le_of_ble_eq_true hSubB)
    have hBounds' : isInBounds a' v.offsetBytes.toNat len = true := by
      unfold isInBounds at hBounds ⊢; rw [hLenA]; exact hBounds
    have hInit' : isSliceAllInit ((a'.bytes.drop v.offsetBytes.toNat).take len) = true :=
      splice_sub_init hInit hEncInit (by omega) (by omega) (Nat.le_of_ble_eq_true hBounds)
    have hNoP' : anyByteHasProv ((a'.bytes.drop v.offsetBytes.toNat).take len) = false :=
      splice_sub_noProv hNoP hEncNoP (by omega) (by omega) (Nat.le_of_ble_eq_true hBounds)
    have hWritten : Spec.readTapeSlice m'.allocations v p 16 = Spec.extractInitBytes encBytes := by
      unfold Spec.readTapeSlice; rw [hAid]; dsimp only; rw [hFind']
      have hWLe : wOff ≤ a.bytes.length := by have hB := Nat.le_of_ble_eq_true hSubB; omega
      change Spec.extractInitBytes (((a.bytes.take wOff ++ encBytes ++ a.bytes.drop (wOff + encBytes.length)).drop wOff).take 16) = _
      rw [← hEncLen, take_drop_splice hWLe]
    refine ⟨aid, m', rfl, ?_, hAllocIds, ⟨hLim, hStop', hLen, ?_⟩, ⟨?_, ?_⟩, hWritten⟩
    · unfold execCoreContractOpInfallible
      dsimp only
      rw [hW, hChk]
      have hGuard :
          (!Mutability.beq .mut .mut ||
            !MirTy.beq (.array (.int .i8 false) 16) (.array (.int .i8 false) 16) ||
            !MirTy.beq (.array (.int .i8 false) 16) (.array (.int .i8 false) 16) ||
            !MirTy.beq .unit .unit ||
            isUnsizedTy (.array (.int .i8 false) 16) ||
            !isSupportedV2PointeeTy (.array (.int .i8 false) 16) ||
            !IntWidth.beq .isize .isize ||
            !true) = false := by decide
      rw [ite_bool_false hGuard]
      rw [show layoutOfTyV2 (.array (.int .i8 false) 16) = some ⟨16, 0⟩ from rfl]
      dsimp only
      unfold profileV2TargetEndian
      rw [hEnc]; dsimp only
      rw [hOffToNat]
      rw [ite_bool_false (show Nat.beq 16 0 = false from rfl)]
      rw [hWB]
    · rw [hAid]; exact ⟨a', hFind', hLive, hMut, hBounds', hInit', hNoP'⟩
    · intro otherAid hNe
      have hNeAid : a'.allocId ≠ otherAid := by
        intro hEq; apply hNe; rw [← hEq, hAid]; exact congrArg some hAidEq
      exact findAllocation_replaceAllocation_ne otherAid a' hNeAid m.allocations
    · intro aid' a0 a1 hAid' hF0 hF1 j hJ
      rw [hAid] at hAid'; injection hAid' with hEq; subst hEq
      rw [hFind] at hF0; injection hF0 with h0; subst h0
      rw [hFind'] at hF1; injection hF1 with h1; subst h1
      have hWLe : wOff ≤ a.bytes.length := by
        have hB := Nat.le_of_ble_eq_true hSubB; omega
      exact getElem_splice_lt hWLe (by omega)

/-! ## Section 5: Multi-Step Trace, Caller-Memory Extraction, and Arithmetic Helpers -/

/-- Multi-step deterministic trace from `s₁` to `s₂` verifying `CallGuard` at every call step. -/
inductive SafeTraceTo (p : Program) (safetyFn : String → Query → Prop) : State → State → Prop where
  | refl (s : State) : SafeTraceTo p safetyFn s s
  | step {s s' s₂}
      (hStep : evalStepV2 p s = .step s')
      (hCall : Nat.blt s.frames.length s'.frames.length = true → CallGuard p safetyFn s')
      (hRest : SafeTraceTo p safetyFn s' s₂) :
      SafeTraceTo p safetyFn s s₂

theorem SafeTraceTo.same_depth {p : Program} {safetyFn : String → Query → Prop}
    {s s' s₂ : State}
    (hStep : evalStepV2 p s = .step s')
    (hLen : s'.frames.length ≤ s.frames.length)
    (hRest : SafeTraceTo p safetyFn s' s₂) :
    SafeTraceTo p safetyFn s s₂ :=
  .step hStep (fun hLt => by
    have h : s.frames.length < s'.frames.length := lt_of_blt_true hLt
    omega) hRest

theorem SafeTraceTo.trans {p : Program} {safetyFn : String → Query → Prop}
    {s₁ s₂ s₃ : State}
    (h₁ : SafeTraceTo p safetyFn s₁ s₂)
    (h₂ : SafeTraceTo p safetyFn s₂ s₃) :
    SafeTraceTo p safetyFn s₁ s₃ := by
  induction h₁ with
  | refl _ => exact h₂
  | step hStep hCall _ ih => exact .step hStep hCall (ih h₂)

theorem SafeTraceTo.to_safeTraceV2 {p : Program} {safetyFn : String → Query → Prop}
    {post : TerminalOut → Prop} {s₁ s₂ : State}
    (hTo : SafeTraceTo p safetyFn s₁ s₂)
    (hEnd : SafeTraceV2 p safetyFn post s₂) :
    SafeTraceV2 p safetyFn post s₁ := by
  induction hTo with
  | refl _ => exact hEnd
  | step hStep hCall _ ih => exact .step hStep hCall (ih hEnd)

/-- Lookups in `extractCallerAllocations` agree with `m.allocations` on any caller allocation id. -/
theorem findAllocation_extractCallerAllocations (m : MemoryState) (aid : AllocId) :
    ∀ (xs : List Allocation) (a a' : Allocation),
      findAllocation aid xs = some a →
      findAllocation aid m.allocations = some a' →
      findAllocation aid (extractCallerAllocations m xs) = some a'
  | [], _, _, hFind, _ => by cases hFind
  | x :: rest, a, a', hFind, hFindM => by
    unfold findAllocation at hFind
    let y : Allocation := (findAllocation x.allocId m.allocations).getD x
    have hYid : y.allocId = x.allocId := by
      dsimp only [y]
      cases hX : findAllocation x.allocId m.allocations with
      | none => rfl
      | some z => exact findAllocation_allocId_eq hX
    change (if Nat.beq y.allocId aid then some y
      else findAllocation aid (extractCallerAllocations m rest)) = some a'
    rw [hYid]
    cases hEq : Nat.beq x.allocId aid with
    | true =>
      have hIdEq : x.allocId = aid := Nat.eq_of_beq_eq_true hEq
      dsimp only [y]
      rw [hIdEq, hFindM]
      rfl
    | false =>
      rw [hEq] at hFind
      exact findAllocation_extractCallerAllocations m aid rest a a' hFind hFindM

theorem narrowArenaInv_extractCaller {cm : CallerMemory} {m : MemoryState}
    {ptr : PtrVal} {nodes limit : Nat}
    (hOld : Spec.NarrowArenaInv cm ptr nodes limit)
    (hNew : Spec.NarrowArenaInv ⟨m.allocations⟩ ptr nodes limit) :
    Spec.NarrowArenaInv (extractCallerMemory cm m) ptr nodes limit := by
  rcases hOld with ⟨_, _, _, hOldR⟩
  rcases hNew with ⟨hPos, hNodes, hLim, hNewR⟩
  refine ⟨hPos, hNodes, hLim, ?_⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hNewR; exact False.elim hNewR
  | some aid =>
    rw [hAid] at hOldR hNewR
    rcases hOldR with ⟨aOld, hFindOld, _⟩
    rcases hNewR with ⟨aNew, hFindNew, hLive, hMut, hB, hAl, hInit, hLinks, hWords⟩
    exact ⟨aNew,
      findAllocation_extractCallerAllocations m aid cm.allocations aOld aNew hFindOld hFindNew,
      hLive, hMut, hB, hAl, hInit, hLinks, hWords⟩

theorem tapeInv_extractCaller {cm : CallerMemory} {m : MemoryState}
    {v : PtrVal} {len limit stop stop' : Nat}
    (hOld : Spec.TapeInv cm v len limit stop)
    (hNew : Spec.TapeInv ⟨m.allocations⟩ v len limit stop') :
    Spec.TapeInv (extractCallerMemory cm m) v len limit stop' := by
  rcases hOld with ⟨_, _, _, hOldR⟩
  rcases hNew with ⟨hLim, hStop', hLen, hNewR⟩
  refine ⟨hLim, hStop', hLen, ?_⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hNewR; exact False.elim hNewR
  | some aid =>
    rw [hAid] at hOldR hNewR
    rcases hOldR with ⟨aOld, hFindOld, _⟩
    rcases hNewR with ⟨aNew, hFindNew, hLive, hMut, hB, hInit, hNoP⟩
    exact ⟨aNew,
      findAllocation_extractCallerAllocations m aid cm.allocations aOld aNew hFindOld hFindNew,
      hLive, hMut, hB, hInit, hNoP⟩

theorem arena_offset_bound64 {cm : CallerMemory} {ptr : PtrVal} {nodes limit : Nat}
    (hValid : validCallerMemory cm = true)
    (hInv : Spec.NarrowArenaInv cm ptr nodes limit) :
    ptr.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64 := by
  rcases hInv with ⟨_, _, _, hRest⟩
  cases hAid : ptr.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, _, _, hB, _⟩
    have hLe := Nat.le_of_ble_eq_true hB
    have hLt := alloc_len_lt_u64 hValid hFind
    omega

theorem tape_offset_bound64 {cm : CallerMemory} {v : PtrVal} {len limit stop : Nat}
    (hValid : validCallerMemory cm = true)
    (hInv : Spec.TapeInv cm v len limit stop) :
    v.offsetBytes.toNat + len < Nat.pow 2 64 := by
  rcases hInv with ⟨_, _, _, hRest⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, _, _, hB, _⟩
    have hLe := Nat.le_of_ble_eq_true hB
    have hLt := alloc_len_lt_u64 hValid hFind
    omega

theorem maxValPtrAllocIdList_scalars :
    ∀ (svs : List ScalarVal), maxValPtrAllocIdList (svs.map Val.scalar) = 0
  | [] => rfl
  | _ :: rest => by
    change Nat.max 0 (maxValPtrAllocIdList (rest.map Val.scalar)) = 0
    rw [maxValPtrAllocIdList_scalars rest]; rfl

theorem entryMemoryForArgsV2_of_arena_find {cm : CallerMemory} {paramTys : List MirTy}
    {ptr : PtrVal} {aid : AllocId} {a : Allocation} {rest : List ScalarVal}
    (hAid : ptr.allocId = some aid)
    (hFind : findAllocation aid cm.allocations = some a) :
    entryMemoryForArgsV2 cm paramTys (.tuple [.ptr ptr] :: rest.map Val.scalar) =
      entryMemoryWithCaller cm := by
  apply entryMemoryForArgsV2_eq_entryMemoryWithCaller
  have hGe := entryMemoryWithCaller_nextAllocId_ge_succ hFind
  have hMax : maxValPtrAllocIdList (.tuple [.ptr ptr] :: rest.map Val.scalar) = aid := by
    change Nat.max (Nat.max (ptr.allocId.getD 0) 0)
      (maxValPtrAllocIdList (rest.map Val.scalar)) = aid
    rw [hAid, maxValPtrAllocIdList_scalars rest]
    change Nat.max (Nat.max aid 0) 0 = aid
    have h0 : Nat.max aid 0 = aid := by cases aid <;> rfl
    rw [h0, h0]
  rw [hMax]; exact hGe

theorem entryMemoryForArgsV2_of_tape_find {cm : CallerMemory} {paramTys : List MirTy}
    {v : PtrVal} {aid : AllocId} {a : Allocation} {rest : List ScalarVal}
    (hAid : v.allocId = some aid)
    (hFind : findAllocation aid cm.allocations = some a) :
    entryMemoryForArgsV2 cm paramTys (.ptr v :: rest.map Val.scalar) =
      entryMemoryWithCaller cm := by
  apply entryMemoryForArgsV2_eq_entryMemoryWithCaller
  have hGe := entryMemoryWithCaller_nextAllocId_ge_succ hFind
  have hMax : maxValPtrAllocIdList (.ptr v :: rest.map Val.scalar) = aid := by
    change Nat.max (v.allocId.getD 0)
      (maxValPtrAllocIdList (rest.map Val.scalar)) = aid
    rw [hAid, maxValPtrAllocIdList_scalars rest]
    change Nat.max aid 0 = aid
    simp [Nat.max_def]; omega
  rw [hMax]; exact hGe

/-- Generic checked `ptr::add` evaluation for mutable scalar pointee (`u8`, `u16`, `u32`). -/
theorem execCoreCall_ptrAdd_ok {m : MemoryState} {w : IntWidth} {lay : LayoutData}
    {p : PtrVal} {aid : AllocId} {a : Allocation} {countSv : ScalarVal}
    (hLay : layoutOfTyV2 (.int w false) = some lay)
    (hAid : p.allocId = some aid)
    (hFind : findAllocation aid m.allocations = some a)
    (hLive : a.live = true)
    (hDelta : countSv.bits.toNat * lay.size < isizeMaxBytes)
    (hIn : p.offsetBytes.toNat + countSv.bits.toNat * lay.size ≤ a.bytes.length) :
    execCoreCallWithMemOutcome m (.ptrAdd .mut (.int w false))
      [(.rawPtr .mut (.int w false), .ptr p),
       (.int .isize false, .scalar countSv)]
      (.rawPtr .mut (.int w false)) =
    .ok (.ptr { p with offsetBytes := UInt64.ofNat (p.offsetBytes.toNat + countSv.bits.toNat * lay.size) }) m := by
  have hCore : execCoreCallOp m (.ptrAdd .mut (.int w false))
      [(.rawPtr .mut (.int w false), .ptr p),
       (.int .isize false, .scalar countSv)]
      (.rawPtr .mut (.int w false)) =
      .ok (.ptr { p with offsetBytes := UInt64.ofNat (p.offsetBytes.toNat + countSv.bits.toNat * lay.size) }) := by
    unfold execCoreCallOp
    dsimp only
    have hGuard :
        (!Mutability.beq .mut .mut || !MirTy.beq (.int w false) (.int w false) ||
          !MirTy.beq (.rawPtr .mut (.int w false)) (.rawPtr .mut (.int w false)) ||
          isUnsizedTy (.int w false)) = false := by
      cases w <;> decide
    rw [ite_bool_false hGuard, hLay]
    dsimp only
    unfold ptrAddInMem
    have hBlt : (!Nat.blt (countSv.bits.toNat * lay.size) isizeMaxBytes) = false := by
      rw [blt_true_of_lt hDelta]; rfl
    rw [ite_bool_false hBlt, hAid]
    dsimp only
    rw [hFind]
    dsimp only
    have hBle : Nat.ble (p.offsetBytes.toNat + countSv.bits.toNat * lay.size) a.bytes.length = true :=
      Nat.ble_eq_true_of_le hIn
    rw [hLive, hBle]
    rfl
  unfold execCoreCallWithMemOutcome
  rw [hCore]

/-- Pure Nat arithmetic for `inline_join` word bit-packing:
`(((mn << 19) % 2^32) ||| (p % 2^32)) % 2^19 = p % 2^19`. -/
theorem bitvec_pack_mod_flatSpace {mn p : Nat} (hMn : mn ≤ 32) (hP : p ≤ Spec.flatSpace) :
    let hi := (mn * Spec.flatSpace) % Nat.pow 2 32
    let lo := p % Nat.pow 2 32
    Nat.mod (hi ||| lo) Spec.flatSpace ≤ p ∧
    (p < Spec.flatSpace → Nat.mod (hi ||| lo) Spec.flatSpace = p) := by
  have hPow32 : Nat.pow 2 32 = 4294967296 := rfl
  have hHiMod : (mn * Spec.flatSpace) % Nat.pow 2 32 = mn * Spec.flatSpace :=
    Nat.mod_eq_of_lt (by rw [hPow32]; unfold Spec.flatSpace at *; omega)
  have hLoMod : p % Nat.pow 2 32 = p :=
    Nat.mod_eq_of_lt (by rw [hPow32]; unfold Spec.flatSpace at *; omega)
  dsimp only
  rw [hHiMod, hLoMod]
  have hShift : mn * Spec.flatSpace = mn <<< 19 := by
    rw [Nat.shiftLeft_eq]; rfl
  have hModOr : ((mn <<< 19) ||| p) % (2 ^ 19) = p % (2 ^ 19) := by
    rw [← Nat.and_two_pow_sub_one_eq_mod, ← Nat.and_two_pow_sub_one_eq_mod]
    apply Nat.eq_of_testBit_eq
    intro i
    simp only [Nat.testBit_and, Nat.testBit_or, Nat.testBit_shiftLeft, Nat.testBit_two_pow_sub_one]
    cases hLt : decide (i < 19) with
    | false => simp
    | true =>
      have hGe : decide (i ≥ 19) = false := decide_eq_false (by
        have hi : i < 19 := of_decide_eq_true hLt; omega)
      simp [hGe]
  change ((mn * Spec.flatSpace) ||| p) % (2 ^ 19) ≤ p ∧
    (p < Spec.flatSpace → ((mn * Spec.flatSpace) ||| p) % (2 ^ 19) = p)
  rw [hShift, hModOr]
  refine ⟨Nat.mod_le p (2 ^ 19), fun hLt => Nat.mod_eq_of_lt hLt⟩

/-! ## Section 6: Unsigned Scalar Cast and Binary Operator Evaluation -/

theorem bvOfInt_ofNat_lt128 {n : Nat} (h : n < Nat.pow 2 128) :
    bvOfInt 128 (Int.ofNat n) = BitVec.ofNat 128 n := by
  unfold bvOfInt intEmod
  change BitVec.ofNat 128 (n % Nat.pow 2 128) = BitVec.ofNat 128 n
  rw [Nat.mod_eq_of_lt h]

theorem decodeScalar_unsigned {w : IntWidth} {bits : BitVec 128}
    (hWf : ({ width := w, signed := false, bits := bits } : ScalarVal).wf = true) :
    decodeScalar ⟨w, false, bits⟩ = Int.ofNat bits.toNat := by
  unfold decodeScalar
  have hEq : truncateBits w bits = bits := eq_of_beq hWf
  rw [hEq]; rfl

theorem bv128_ofNat_toNat (bits : BitVec 128) : BitVec.ofNat 128 bits.toNat = bits :=
  BitVec.toNat_eq.mpr (Nat.mod_eq_of_lt bits.isLt)

theorem evalIntToIntCast_unsigned {w1 w2 : IntWidth} {bits : BitVec 128}
    (hWf : ({ width := w1, signed := false, bits := bits } : ScalarVal).wf = true)
    (hLt : bits.toNat < intWidthModulus w2) :
    evalIntToIntCast (.scalar ⟨w1, false, bits⟩) (.int w2 false) =
      .ok (.scalar ⟨w2, false, bits⟩) := by
  unfold evalIntToIntCast intLikeBits
  simp only [Bool.false_eq_true, ↓reduceIte]
  have hEq : truncateBits w1 bits = bits := eq_of_beq hWf
  rw [hEq, truncateBits_ofNat_of_lt w2 hLt, bv128_ofNat_toNat]

theorem evalIntToIntCast_u32_to_u16 {bits : BitVec 128}
    (hWf : ({ width := .i32, signed := false, bits := bits } : ScalarVal).wf = true)
    (hLt : bits.toNat < 65536) :
    evalIntToIntCast (.scalar ⟨.i32, false, bits⟩) (.int .i16 false) =
      .ok (.scalar ⟨.i16, false, bits⟩) :=
  evalIntToIntCast_unsigned (w1 := .i32) (w2 := .i16) hWf hLt

theorem evalBinOp_usize_mul {a b : BitVec 128}
    (hAWf : ({ width := .isize, signed := false, bits := a } : ScalarVal).wf = true)
    (hBWf : ({ width := .isize, signed := false, bits := b } : ScalarVal).wf = true)
    (hLt : a.toNat * b.toNat < Nat.pow 2 64) :
    evalBinOp .mul (.scalar ⟨.isize, false, a⟩) (.scalar ⟨.isize, false, b⟩) =
      .ok (.scalar ⟨.isize, false, BitVec.ofNat 128 (a.toNat * b.toNat)⟩) := by
  unfold evalBinOp
  dsimp only
  rw [ite_bool_false (show BinOp.mul.isShift = false from rfl),
      ite_bool_false (show (!(IntWidth.beq .isize .isize && (false == false))) = false from rfl)]
  rw [decodeScalar_unsigned hAWf, decodeScalar_unsigned hBWf]
  unfold evalArithOp truncateScalar
  simp only [BinOp.isUnchecked, BinOp.isOverflowing, Bool.and_false, Bool.false_and,
    Bool.false_eq_true, ↓reduceIte]
  have hLt128 : a.toNat * b.toNat < Nat.pow 2 128 := Nat.lt_trans hLt (by decide)
  change Except.ok (Val.scalar ⟨.isize, false,
    truncateBits .isize (bvOfInt 128 (Int.ofNat (a.toNat * b.toNat)))⟩) = _
  rw [bvOfInt_ofNat_lt128 hLt128, truncateBits_ofNat_of_lt .isize hLt]

theorem evalBinOp_usize_add {a b : BitVec 128}
    (hAWf : ({ width := .isize, signed := false, bits := a } : ScalarVal).wf = true)
    (hBWf : ({ width := .isize, signed := false, bits := b } : ScalarVal).wf = true)
    (hLt : a.toNat + b.toNat < Nat.pow 2 64) :
    evalBinOp .add (.scalar ⟨.isize, false, a⟩) (.scalar ⟨.isize, false, b⟩) =
      .ok (.scalar ⟨.isize, false, BitVec.ofNat 128 (a.toNat + b.toNat)⟩) := by
  unfold evalBinOp
  dsimp only
  rw [ite_bool_false (show BinOp.add.isShift = false from rfl),
      ite_bool_false (show (!(IntWidth.beq .isize .isize && (false == false))) = false from rfl)]
  rw [decodeScalar_unsigned hAWf, decodeScalar_unsigned hBWf]
  unfold evalArithOp truncateScalar
  simp only [BinOp.isUnchecked, BinOp.isOverflowing, Bool.and_false, Bool.false_and,
    Bool.false_eq_true, ↓reduceIte]
  have hLt128 : a.toNat + b.toNat < Nat.pow 2 128 := Nat.lt_trans hLt (by decide)
  change Except.ok (Val.scalar ⟨.isize, false,
    truncateBits .isize (bvOfInt 128 (Int.ofNat (a.toNat + b.toNat)))⟩) = _
  rw [bvOfInt_ofNat_lt128 hLt128, truncateBits_ofNat_of_lt .isize hLt]

theorem evalBinOp_u32_shr19 {a : BitVec 128}
    (hAWf : ({ width := .i32, signed := false, bits := a } : ScalarVal).wf = true)
    (hLt : a.toNat < Nat.pow 2 32) :
    evalBinOp .shr (.scalar ⟨.i32, false, a⟩) (.scalar ⟨.i32, true, BitVec.ofNat 128 19⟩) =
      .ok (.scalar ⟨.i32, false, BitVec.ofNat 128 (a.toNat / Spec.flatSpace)⟩) := by
  unfold evalBinOp
  dsimp only
  rw [show BinOp.shr.isShift = true from rfl]
  simp only [↓reduceIte]
  rw [decodeScalar_unsigned hAWf]
  have hR : decodeScalar ⟨.i32, true, BitVec.ofNat 128 19⟩ = Int.ofNat 19 := by decide
  rw [hR]
  unfold evalShiftOp intShiftRight truncateScalar
  simp only [BinOp.isUnchecked, Bool.and_false, Bool.false_eq_true, ↓reduceIte]
  have hAmt : (intEmod (Int.ofNat 19) (Int.ofNat IntWidth.i32.bitWidth)).toNat = 19 := by decide
  rw [hAmt]
  have hShr : Nat.shiftRight a.toNat 19 = a.toNat / Spec.flatSpace := by
    change a.toNat >>> 19 = _; rw [Nat.shiftRight_eq_div_pow]; rfl
  rw [hShr]
  have hDivLt : a.toNat / Spec.flatSpace < Nat.pow 2 32 := by
    have hPow32 : Nat.pow 2 32 = 4294967296 := rfl
    rw [hPow32] at hLt ⊢; unfold Spec.flatSpace; omega
  have hLt128 : a.toNat / Spec.flatSpace < Nat.pow 2 128 := Nat.lt_trans hDivLt (by decide)
  change Except.ok (Val.scalar ⟨.i32, false,
    truncateBits .i32 (bvOfInt 128 (Int.ofNat (a.toNat / Spec.flatSpace)))⟩) = _
  rw [bvOfInt_ofNat_lt128 hLt128, truncateBits_ofNat_of_lt .i32 hDivLt]

theorem evalBinOp_u32_shl19 {a : BitVec 128}
    (hAWf : ({ width := .i32, signed := false, bits := a } : ScalarVal).wf = true)
    (hLt : a.toNat * Spec.flatSpace < Nat.pow 2 32) :
    evalBinOp .shl (.scalar ⟨.i32, false, a⟩) (.scalar ⟨.i32, true, BitVec.ofNat 128 19⟩) =
      .ok (.scalar ⟨.i32, false, BitVec.ofNat 128 (a.toNat * Spec.flatSpace)⟩) := by
  unfold evalBinOp
  dsimp only
  rw [show BinOp.shl.isShift = true from rfl]
  simp only [↓reduceIte]
  rw [decodeScalar_unsigned hAWf]
  have hR : decodeScalar ⟨.i32, true, BitVec.ofNat 128 19⟩ = Int.ofNat 19 := by decide
  rw [hR]
  unfold evalShiftOp intShiftLeft truncateScalar
  simp only [BinOp.isUnchecked, Bool.and_false, Bool.false_eq_true, ↓reduceIte]
  have hAmt : (intEmod (Int.ofNat 19) (Int.ofNat IntWidth.i32.bitWidth)).toNat = 19 := by decide
  rw [hAmt]
  have hShl : Nat.shiftLeft a.toNat 19 = a.toNat * Spec.flatSpace := by
    change a.toNat <<< 19 = _; rw [Nat.shiftLeft_eq]; rfl
  rw [hShl]
  have hLt128 : a.toNat * Spec.flatSpace < Nat.pow 2 128 := Nat.lt_trans hLt (by decide)
  change Except.ok (Val.scalar ⟨.i32, false,
    truncateBits .i32 (bvOfInt 128 (Int.ofNat (a.toNat * Spec.flatSpace)))⟩) = _
  rw [bvOfInt_ofNat_lt128 hLt128, truncateBits_ofNat_of_lt .i32 hLt]

theorem evalBinOp_u32_and_flatMask {a : BitVec 128}
    (hAWf : ({ width := .i32, signed := false, bits := a } : ScalarVal).wf = true) :
    evalBinOp .bitAnd (.scalar ⟨.i32, false, a⟩) (.scalar ⟨.i32, false, BitVec.ofNat 128 524287⟩) =
      .ok (.scalar ⟨.i32, false, BitVec.ofNat 128 (a.toNat % Spec.flatSpace)⟩) := by
  unfold evalBinOp
  dsimp only
  rw [ite_bool_false (show BinOp.bitAnd.isShift = false from rfl),
      ite_bool_false (show (!(IntWidth.beq .i32 .i32 && (false == false))) = false from rfl)]
  have hEq : truncateBits .i32 a = a := eq_of_beq hAWf
  have hMaskTr : truncateBits .i32 (BitVec.ofNat 128 524287) = BitVec.ofNat 128 524287 := by decide
  rw [hEq, hMaskTr]
  have hBv : bvAnd a (BitVec.ofNat 128 524287) = BitVec.ofNat 128 (a.toNat % Spec.flatSpace) := by
    unfold bvAnd
    apply congrArg (BitVec.ofNat 128)
    rw [show (BitVec.ofNat 128 524287).toNat = 524287 from by decide]
    exact Nat.and_two_pow_sub_one_eq_mod a.toNat 19
  rw [hBv, truncateBits_ofNat_of_lt .i32 (Nat.lt_trans (Nat.mod_lt _ (by decide)) (by decide))]

theorem evalBinOp_u32_or {a b : BitVec 128}
    (hAWf : ({ width := .i32, signed := false, bits := a } : ScalarVal).wf = true)
    (hBWf : ({ width := .i32, signed := false, bits := b } : ScalarVal).wf = true)
    (hALt : a.toNat < Nat.pow 2 32) (hBLt : b.toNat < Nat.pow 2 32) :
    evalBinOp .bitOr (.scalar ⟨.i32, false, a⟩) (.scalar ⟨.i32, false, b⟩) =
      .ok (.scalar ⟨.i32, false, BitVec.ofNat 128 (a.toNat ||| b.toNat)⟩) := by
  unfold evalBinOp
  dsimp only
  rw [ite_bool_false (show BinOp.bitOr.isShift = false from rfl),
      ite_bool_false (show (!(IntWidth.beq .i32 .i32 && (false == false))) = false from rfl)]
  have hEqA : truncateBits .i32 a = a := eq_of_beq hAWf
  have hEqB : truncateBits .i32 b = b := eq_of_beq hBWf
  rw [hEqA, hEqB]
  have hOrLt : (a.toNat ||| b.toNat) < Nat.pow 2 32 := Nat.or_lt_two_pow hALt hBLt
  have hBv : bvOr a b = BitVec.ofNat 128 (a.toNat ||| b.toNat) := rfl
  rw [hBv, truncateBits_ofNat_of_lt .i32 hOrLt]

theorem evalBinOp_u32_ne_zero {a : BitVec 128}
    (hAWf : ({ width := .i32, signed := false, bits := a } : ScalarVal).wf = true) :
    evalBinOp .ne (.scalar ⟨.i32, false, a⟩) (.scalar ⟨.i32, false, BitVec.ofNat 128 0⟩) =
      .ok (.bool (a.toNat != 0)) := by
  unfold evalBinOp
  dsimp only
  rw [ite_bool_false (show BinOp.ne.isShift = false from rfl),
      ite_bool_false (show (!(IntWidth.beq .i32 .i32 && (false == false))) = false from rfl)]
  rw [decodeScalar_unsigned hAWf]
  have hZ : decodeScalar ⟨.i32, false, BitVec.ofNat 128 0⟩ = Int.ofNat 0 := by decide
  rw [hZ]
  cases h : a.toNat with
  | zero => rfl
  | succ _ => rfl

theorem execCoreCall_ptrReadUnaligned16_ok {m : MemoryState} {args : List (MirTy × Val)} {v : Val}
    (h : execCoreCallOp m (.ptrReadUnaligned .shared (.array (.int .i8 false) 16))
      args (.array (.int .i8 false) 16) = .ok v) :
    execCoreCallWithMemOutcome m (.ptrReadUnaligned .shared (.array (.int .i8 false) 16))
      args (.array (.int .i8 false) 16) = .ok v m := by
  unfold execCoreCallWithMemOutcome
  rw [h]

theorem execCoreCall_ptrWriteUnaligned16_ok {m m' : MemoryState} {args : List (MirTy × Val)}
    (h : execCoreContractOpInfallible m (.ptrWriteUnaligned (.array (.int .i8 false) 16))
      args .unit = .ok (.unit, m')) :
    execCoreCallWithMemOutcome m (.ptrWriteUnaligned (.array (.int .i8 false) 16))
      args .unit = .ok .unit m' := by
  unfold execCoreCallWithMemOutcome execCoreContractOpOutcome
  rw [h]; rfl

/-! ## Section 6: Tape `u32` / `ptr::copy` Lemmas and Unsigned Arithmetic/Comparison Helpers -/

/-- Unaligned `u32` read from a valid tape allocation succeeds and returns `Spec.readU32At`. -/
theorem tape_read_u32_ok {m : MemoryState} {v : PtrVal}
    {len limit stop relOff : Nat}
    (hW : v.width = .isize)
    (hBound64 : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hInv : Spec.TapeInv ⟨m.allocations⟩ v len limit stop)
    (hIn : relOff + 4 ≤ len) :
    ∃ (sv : ScalarVal),
      sv.width = .i32 ∧ sv.signed = false ∧ sv.wf = true ∧
      sv.bits.toNat = Spec.readU32At m.allocations v relOff ∧
      execCoreCallWithMemOutcome m (.ptrReadUnaligned .shared (.int .i32 false))
        [(.rawPtr .shared (.int .i32 false),
          .ptr { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + relOff) })]
        (.int .i32 false) = .ok (.scalar sv) m ∧
      checkValV2 (.scalar sv) (.int .i32 false) = true := by
  rcases hInv with ⟨hLim, hStop, hLen, hRest⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, hMut, hBounds, hInit, hNoP⟩
    have hOffToNat : (UInt64.ofNat (v.offsetBytes.toNat + relOff)).toNat =
        v.offsetBytes.toNat + relOff := toNat_uint64_ofNat_lt (by omega)
    have hSubB : isInBounds a (v.offsetBytes.toNat + relOff) 4 = true :=
      isInBounds_sub hBounds hIn
    have hSubInit : isSliceAllInit ((a.bytes.drop (v.offsetBytes.toNat + relOff)).take 4) = true :=
      slice_sub_init hInit hIn
    have hSubNoP : anyByteHasProv ((a.bytes.drop (v.offsetBytes.toNat + relOff)).take 4) = false :=
      slice_sub_noProv hNoP hIn
    have hRead : readBytes m ⟨aid, v.offsetBytes.toNat + relOff⟩ 4 0 =
        .ok ((a.bytes.drop (v.offsetBytes.toNat + relOff)).take 4) :=
      readBytes_ok_of_alloc hFind hLive hSubB (isAligned_zero a _)
    have hLen4 : ((a.bytes.drop (v.offsetBytes.toNat + relOff)).take 4).length = 4 := by
      have hLe := Nat.le_of_ble_eq_true hSubB
      exact len_take_of_le _ 4 (by rw [len_drop]; omega)
    rcases isSliceAllInit_take_four _ hLen4 hSubInit with ⟨b0, b1, b2, b3, p0, p1, p2, p3, hBytes⟩
    have hLt32 : decodeUInt .little [b0, b1, b2, b3] < Nat.pow 2 32 :=
      decodeUInt_little_four_lt b0 b1 b2 b3
    have hTrunc : truncateBits .i32 (BitVec.ofNat 128 (decodeUInt .little [b0, b1, b2, b3])) =
        BitVec.ofNat 128 (decodeUInt .little [b0, b1, b2, b3]) :=
      truncateBits_i32_of_lt hLt32
    let sv : ScalarVal := ⟨.i32, false, BitVec.ofNat 128 (decodeUInt .little [b0, b1, b2, b3])⟩
    have hToNat : sv.bits.toNat = decodeUInt .little [b0, b1, b2, b3] :=
      toNat_bvOfNat_128 (Nat.lt_trans hLt32 (by decide))
    have hReadEq : Spec.readU32At m.allocations v relOff = decodeUInt .little [b0, b1, b2, b3] := by
      unfold Spec.readU32At; rw [hAid]; dsimp only; rw [hFind]; dsimp only; rw [hBytes]
    have hWfSv : sv.wf = true := by
      show (truncateBits .i32 _ == _) = true; rw [hTrunc]; exact beq_self_eq_true _
    have hBne : (truncateBits .i32 (BitVec.ofNat 128 (decodeUInt .little [b0, b1, b2, b3])) !=
        BitVec.ofNat 128 (decodeUInt .little [b0, b1, b2, b3])) = false := by
      rw [hTrunc]; exact bne_self_eq_false _
    refine ⟨sv, rfl, rfl, hWfSv, by rw [hToNat, hReadEq], ?_, checkValV2_scalar_ok rfl rfl hWfSv⟩
    unfold execCoreCallWithMemOutcome execCoreCallOp
    dsimp only
    rw [hW]
    have hGuard :
        (!Mutability.beq .shared .shared ||
          !MirTy.beq (.int .i32 false) (.int .i32 false) ||
          !MirTy.beq (.int .i32 false) (.int .i32 false) ||
          isUnsizedTy (.int .i32 false) ||
          !isSupportedV2PointeeTy (.int .i32 false) ||
          !IntWidth.beq .isize .isize) = false := by decide
    rw [ite_bool_false hGuard]
    rw [show layoutOfTyV2 (.int .i32 false) = some ⟨4, 2⟩ from rfl]
    dsimp only
    rw [ite_bool_false (show Nat.beq 4 0 = false from rfl)]
    rw [hOffToNat, hRead]; dsimp only
    rw [ite_bool_false hSubNoP, hBytes]
    unfold profileV2TargetEndian decodeValV2 decodeVal
    rw [show layoutOfTy (.int .i32 false) = some ⟨4, 2⟩ from rfl]
    dsimp only [List.length]
    rw [ite_bool_false (show (!Nat.beq 4 4) = false from rfl),
        ite_bool_false (show Nat.beq 4 0 = false from rfl)]
    rw [show initBytes? [AllocByte.init b0 p0, AllocByte.init b1 p1,
        AllocByte.init b2 p2, AllocByte.init b3 p3] = some [b0, b1, b2, b3] from rfl]
    unfold evalConstLit
    dsimp only
    rw [ite_bool_false hBne, hTrunc]

/-- Unaligned `u32` write into a valid tape allocation succeeds, preserves `TapeInv`, only
modifies offsets `≥ relOff`, and makes `Spec.readU32At` at `relOff` equal `sv.bits.toNat`. -/
theorem tape_write_u32_preserves {m : MemoryState} {v : PtrVal}
    {len limit stop relOff : Nat} {sv : ScalarVal}
    (hW : v.width = .isize)
    (hBound64 : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hInv : Spec.TapeInv ⟨m.allocations⟩ v len limit stop)
    (hIn : relOff + 4 ≤ len)
    (hSvW : sv.width = .i32) (hSvS : sv.signed = false) (hSvWf : sv.wf = true) :
    ∃ (m' : MemoryState),
      execCoreCallWithMemOutcome m (.ptrWriteUnaligned (.int .i32 false))
        [(.rawPtr .mut (.int .i32 false),
          .ptr { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + relOff) }),
         (.int .i32 false, .scalar sv)]
        .unit = .ok .unit m' ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Spec.TapeInv ⟨m'.allocations⟩ v len limit stop ∧
      Spec.TapeOnlyAfterStop m.allocations m'.allocations v relOff ∧
      Spec.readU32At m'.allocations v relOff = sv.bits.toNat := by
  rcases hInv with ⟨hLim, hStop, hLen, hRest⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, hMut, hBounds, hInit, hNoP⟩
    have hAidEq : a.allocId = aid := findAllocation_allocId hFind
    have hOffToNat : (UInt64.ofNat (v.offsetBytes.toNat + relOff)).toNat =
        v.offsetBytes.toNat + relOff := toNat_uint64_ofNat_lt (by omega)
    have hVLt : sv.bits.toNat < Nat.pow 2 32 := scalar_u32_toNat_lt hSvW hSvWf
    let val := sv.bits.toNat
    let bs : List AllocByte :=
      [.init (UInt8.ofNat (val % 256)) none,
       .init (UInt8.ofNat ((val / 256) % 256)) none,
       .init (UInt8.ofNat ((val / 65536) % 256)) none,
       .init (UInt8.ofNat ((val / 16777216) % 256)) none]
    have hEnc : encodeValV2 .little (.int .i32 false) (.scalar sv) = .ok bs :=
      encodeValV2_u32 sv hSvW hSvS hSvWf
    have hChk : checkValV2 (.scalar sv) (.int .i32 false) = true :=
      checkValV2_scalar_ok hSvW hSvS hSvWf
    let wOff := v.offsetBytes.toNat + relOff
    have hSubB : isInBounds a wOff 4 = true := isInBounds_sub hBounds hIn
    have hWB : writeBytes m ⟨aid, wOff⟩ 0 bs =
        .ok { m with
          allocations := replaceAllocation
            { a with bytes := a.bytes.take wOff ++ bs ++ a.bytes.drop (wOff + 4) }
            m.allocations } :=
      writeBytes_ok_of_alloc hFind hLive hMut (Nat.succ_ne_zero 3) hSubB (isAligned_zero a _)
    let a' : Allocation := { a with bytes := a.bytes.take wOff ++ bs ++ a.bytes.drop (wOff + 4) }
    let m' : MemoryState := { m with allocations := replaceAllocation a' m.allocations }
    have hAllocIds : ∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations :=
      writeBytes_allocIds hWB (fun _ hb => mem_allocIdsOf hb)
    have hFind' : findAllocation aid m'.allocations = some a' := by
      have h := findAllocation_replaceAllocation_same m.allocations a a' (by simpa [a', hAidEq] using hFind)
      simpa [m', a', hAidEq] using h
    have hLenA : a'.bytes.length = a.bytes.length :=
      listSplice_length (Nat.le_of_ble_eq_true hSubB)
    have hBounds' : isInBounds a' v.offsetBytes.toNat len = true := by
      unfold isInBounds at hBounds ⊢; rw [hLenA]; exact hBounds
    have hInit' : isSliceAllInit ((a'.bytes.drop v.offsetBytes.toNat).take len) = true :=
      splice_sub_init hInit rfl (by omega) (by dsimp [bs]; omega) (Nat.le_of_ble_eq_true hBounds)
    have hNoP' : anyByteHasProv ((a'.bytes.drop v.offsetBytes.toNat).take len) = false :=
      splice_sub_noProv hNoP rfl (by omega) (by dsimp [bs]; omega) (Nat.le_of_ble_eq_true hBounds)
    refine ⟨m', ?_, hAllocIds, ⟨hLim, hStop, hLen, ?_⟩, ⟨?_, ?_⟩, ?_⟩
    · unfold execCoreCallWithMemOutcome execCoreContractOpOutcome execCoreContractOpInfallible
      dsimp only
      rw [hW, hChk]
      have hGuard :
          (!Mutability.beq .mut .mut ||
            !MirTy.beq (.int .i32 false) (.int .i32 false) ||
            !MirTy.beq (.int .i32 false) (.int .i32 false) ||
            !MirTy.beq .unit .unit ||
            isUnsizedTy (.int .i32 false) ||
            !isSupportedV2PointeeTy (.int .i32 false) ||
            !IntWidth.beq .isize .isize ||
            !true) = false := by decide
      rw [ite_bool_false hGuard]
      rw [show layoutOfTyV2 (.int .i32 false) = some ⟨4, 2⟩ from rfl]
      dsimp only
      unfold profileV2TargetEndian
      rw [hEnc]; dsimp only
      rw [hOffToNat, ite_bool_false (show Nat.beq 4 0 = false from rfl), hWB]
      rfl
    · rw [hAid]; exact ⟨a', hFind', hLive, hMut, hBounds', hInit', hNoP'⟩
    · intro otherAid hNe
      have hNeAid : a'.allocId ≠ otherAid := by
        intro hEq; apply hNe; rw [← hEq, hAid]; exact congrArg some hAidEq
      exact findAllocation_replaceAllocation_ne otherAid a' hNeAid m.allocations
    · intro aid' a0 a1 hAid' hF0 hF1 j hJ
      rw [hAid] at hAid'; injection hAid' with hEq; subst hEq
      rw [hFind] at hF0; injection hF0 with h0; subst h0
      rw [hFind'] at hF1; injection hF1 with h1; subst h1
      have hWLe : wOff ≤ a.bytes.length := by
        have hB := Nat.le_of_ble_eq_true hSubB; omega
      exact getElem_splice_lt hWLe (by omega)
    · unfold Spec.readU32At
      rw [hAid]; dsimp only; rw [hFind']; dsimp only
      have hSame : (a'.bytes.drop wOff).take 4 = bs :=
        listSplice_read_same (bs := bs) (by have h := Nat.le_of_ble_eq_true hSubB; omega)
      rw [show v.offsetBytes.toNat + relOff = wOff from rfl, hSame]
      exact decodeUInt_little_encode_four hVLt

/-- `core::ptr::copy::<u8>` inside a valid tape allocation succeeds, preserves `TapeInv`
(at any `stop' ≤ limit`), only touches bytes at offsets `≥ dstOff`, and copies the `count`
bytes from `srcOff` to `dstOff`. -/
theorem tape_copy_u8_preserves {m : MemoryState} {v : PtrVal}
    {len limit stop stop' srcOff dstOff : Nat} {countSv : ScalarVal}
    (hW : v.width = .isize)
    (hBound64 : v.offsetBytes.toNat + len < Nat.pow 2 64)
    (hInv : Spec.TapeInv ⟨m.allocations⟩ v len limit stop)
    (hStop' : stop' ≤ limit)
    (hCntW : countSv.width = .isize) (hCntS : countSv.signed = false) (hCntWf : countSv.wf = true)
    (hSrcIn : srcOff + countSv.bits.toNat ≤ len)
    (hDstIn : dstOff + countSv.bits.toNat ≤ len)
    (hCntLt : countSv.bits.toNat < isizeMaxBytes) :
    ∃ (m' : MemoryState),
      execCoreCallWithMemOutcome m (.ptrCopy .shared (.int .i8 false))
        [(.rawPtr .shared (.int .i8 false),
          .ptr { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + srcOff) }),
         (.rawPtr .mut (.int .i8 false),
          .ptr { v with offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + dstOff) }),
         (.int .isize false, .scalar countSv)]
        .unit = .ok .unit m' ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations) ∧
      Spec.TapeInv ⟨m'.allocations⟩ v len limit stop' ∧
      Spec.TapeOnlyAfterStop m.allocations m'.allocations v dstOff ∧
      Spec.readTapeSlice m'.allocations v dstOff countSv.bits.toNat =
        Spec.readTapeSlice m.allocations v srcOff countSv.bits.toNat := by
  rcases hInv with ⟨hLim, hStop, hLen, hRest⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hRest; exact False.elim hRest
  | some aid =>
    rw [hAid] at hRest
    rcases hRest with ⟨a, hFind, hLive, hMut, hBounds, hInit, hNoP⟩
    have hAidEq : a.allocId = aid := findAllocation_allocId hFind
    have hSrcToNat : (UInt64.ofNat (v.offsetBytes.toNat + srcOff)).toNat =
        v.offsetBytes.toNat + srcOff := toNat_uint64_ofNat_lt (by omega)
    have hDstToNat : (UInt64.ofNat (v.offsetBytes.toNat + dstOff)).toNat =
        v.offsetBytes.toNat + dstOff := toNat_uint64_ofNat_lt (by omega)
    have hTruncCnt : (truncateBits .isize countSv.bits).toNat = countSv.bits.toNat := by
      have hEq : truncateBits .isize countSv.bits = countSv.bits := by
        cases countSv with | mk w s b =>
        dsimp only at hCntW hCntWf; subst hCntW; exact eq_of_beq hCntWf
      rw [hEq]
    have hTotalEq : (truncateBits .isize countSv.bits).toNat * 1 = countSv.bits.toNat := by
      rw [hTruncCnt, Nat.mul_one]
    have hGuard :
        (!Mutability.beq .shared .shared ||
          !Mutability.beq .mut .mut ||
          !MirTy.beq (.int .i8 false) (.int .i8 false) ||
          !MirTy.beq (.int .i8 false) (.int .i8 false) ||
          !MirTy.beq .unit .unit ||
          false || !true || !IntWidth.beq .isize .isize) = false := by decide
    have hGuard2 :
        (isUnsizedTy (.int .i8 false) || !isSupportedV2PointeeTy (.int .i8 false) ||
          !IntWidth.beq .isize .isize || !IntWidth.beq .isize .isize) = false := by decide
    have hBlt : (!Nat.blt countSv.bits.toNat isizeMaxBytes) = false := by
      rw [Nat.blt_eq.mpr hCntLt]; rfl
    cases hCnt : countSv.bits.toNat with
    | zero =>
      refine ⟨m, ?_, fun _ hm => mem_allocIdsOf hm, ⟨hLim, hStop', hLen, ?_⟩,
        ⟨fun _ _ => rfl, fun _ _ _ _ hF0 hF1 _ _ => by rw [hF0] at hF1; injection hF1 with h; rw [h]⟩, ?_⟩
      · unfold execCoreCallWithMemOutcome execCoreContractOpOutcome execCoreContractOpInfallible
        dsimp only
        rw [hCntS, hCntWf, hCntW, ite_bool_false hGuard]
        unfold execPtrCopy
        rw [hW, ite_bool_false hGuard2]
        rw [show layoutOfTyV2 (.int .i8 false) = some ⟨1, 0⟩ from rfl]
        dsimp only
        rw [hTotalEq, hCnt]
        rw [ite_bool_false (show (!Nat.blt 0 isizeMaxBytes) = false from by decide)]
        rw [show Nat.beq 0 0 = true from rfl]
        have hZSrc : checkZeroByteCopyPtr m false 0
            { allocId := some aid, offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + srcOff), width := .isize } = .ok () := by
          unfold checkZeroByteCopyPtr
          dsimp only; rw [hFind]; dsimp only
          rw [hSrcToNat]
          have hInZ : isInBounds a (v.offsetBytes.toNat + srcOff) 0 = true :=
            isInBounds_sub hBounds (by omega)
          have hBle : (!(v.offsetBytes.toNat + srcOff).ble a.bytes.length) = false := by
            rw [Nat.ble_eq.mpr (by have := Nat.le_of_ble_eq_true hBounds; omega)]; rfl
          rw [ite_bool_false hBle, ite_bool_false rfl]
          rw [readBytes_ok_of_alloc hFind hLive hInZ (isAligned_zero a _)]
        have hZDst : checkZeroByteCopyPtr m true 0
            { allocId := some aid, offsetBytes := UInt64.ofNat (v.offsetBytes.toNat + dstOff), width := .isize } = .ok () := by
          unfold checkZeroByteCopyPtr
          dsimp only; rw [hFind]; dsimp only
          rw [hDstToNat]
          have hInZ : isInBounds a (v.offsetBytes.toNat + dstOff) 0 = true :=
            isInBounds_sub hBounds (by omega)
          have hBle : (!(v.offsetBytes.toNat + dstOff).ble a.bytes.length) = false := by
            rw [Nat.ble_eq.mpr (by have := Nat.le_of_ble_eq_true hBounds; omega)]; rfl
          rw [ite_bool_false hBle, ite_bool_true rfl]
          have hW0 : writeBytes m ⟨aid, v.offsetBytes.toNat + dstOff⟩ 0 [] = .ok m := by
            unfold writeBytes; rw [hFind]; dsimp only
            rw [ite_bool_true (show [].length.beq 0 = true from rfl), isAligned_zero a _]; rfl
          rw [hW0]
        rw [hZSrc, hZDst]; rfl
      · rw [hAid]; exact ⟨a, hFind, hLive, hMut, hBounds, hInit, hNoP⟩
      · unfold Spec.readTapeSlice; rw [hAid]; dsimp only; rw [hFind]; simp
    | succ k =>
      let cnt := k + 1
      have hSrcB : isInBounds a (v.offsetBytes.toNat + srcOff) cnt = true :=
        isInBounds_sub hBounds (by omega)
      have hRead : readBytes m ⟨aid, v.offsetBytes.toNat + srcOff⟩ cnt 0 =
          .ok ((a.bytes.drop (v.offsetBytes.toNat + srcOff)).take cnt) :=
        readBytes_ok_of_alloc hFind hLive hSrcB (isAligned_zero a _)
      let bs := (a.bytes.drop (v.offsetBytes.toNat + srcOff)).take cnt
      have hBsLen : bs.length = cnt := by
        have hLe := Nat.le_of_ble_eq_true hSrcB
        exact len_take_of_le _ cnt (by rw [len_drop]; omega)
      have hBsInit : isSliceAllInit bs = true := slice_sub_init hInit (by omega)
      have hBsNoP : anyByteHasProv bs = false := slice_sub_noProv hNoP (by omega)
      let wOff := v.offsetBytes.toNat + dstOff
      have hDstB : isInBounds a wOff bs.length = true := by
        rw [hBsLen]; exact isInBounds_sub hBounds (by omega)
      have hWB : writeBytes m ⟨aid, wOff⟩ 0 bs =
          .ok { m with
            allocations := replaceAllocation
              { a with bytes := a.bytes.take wOff ++ bs ++ a.bytes.drop (wOff + bs.length) }
              m.allocations } :=
        writeBytes_ok_of_alloc hFind hLive hMut (by omega) hDstB (isAligned_zero a _)
      let a' : Allocation := { a with bytes := a.bytes.take wOff ++ bs ++ a.bytes.drop (wOff + bs.length) }
      let m' : MemoryState := { m with allocations := replaceAllocation a' m.allocations }
      have hAllocIds : ∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m.allocations :=
        writeBytes_allocIds hWB (fun _ hb => mem_allocIdsOf hb)
      have hFind' : findAllocation aid m'.allocations = some a' := by
        have h := findAllocation_replaceAllocation_same m.allocations a a' (by simpa [a', hAidEq] using hFind)
        simpa [m', a', hAidEq] using h
      have hLenA : a'.bytes.length = a.bytes.length :=
        listSplice_length (Nat.le_of_ble_eq_true hDstB)
      have hBounds' : isInBounds a' v.offsetBytes.toNat len = true := by
        unfold isInBounds at hBounds ⊢; rw [hLenA]; exact hBounds
      have hInit' : isSliceAllInit ((a'.bytes.drop v.offsetBytes.toNat).take len) = true :=
        splice_sub_init hInit hBsInit (by omega) (by omega) (Nat.le_of_ble_eq_true hBounds)
      have hNoP' : anyByteHasProv ((a'.bytes.drop v.offsetBytes.toNat).take len) = false :=
        splice_sub_noProv hNoP hBsNoP (by omega) (by omega) (Nat.le_of_ble_eq_true hBounds)
      have hCopied : Spec.readTapeSlice m'.allocations v dstOff cnt =
          Spec.readTapeSlice m.allocations v srcOff cnt := by
        unfold Spec.readTapeSlice; rw [hAid]; dsimp only; rw [hFind', hFind]
        have hWLe : wOff ≤ a.bytes.length := by have hB := Nat.le_of_ble_eq_true hDstB; omega
        change Spec.extractInitBytes (((a.bytes.take wOff ++ bs ++ a.bytes.drop (wOff + bs.length)).drop wOff).take cnt) =
          Spec.extractInitBytes bs
        rw [← hBsLen, take_drop_splice hWLe]
      refine ⟨m', ?_, hAllocIds, ⟨hLim, hStop', hLen, ?_⟩, ⟨?_, ?_⟩, hCopied⟩
      · unfold execCoreCallWithMemOutcome execCoreContractOpOutcome execCoreContractOpInfallible
        dsimp only
        rw [hCntS, hCntWf, hCntW, ite_bool_false hGuard]
        unfold execPtrCopy
        rw [hW, ite_bool_false hGuard2]
        rw [show layoutOfTyV2 (.int .i8 false) = some ⟨1, 0⟩ from rfl]
        dsimp only
        rw [hTotalEq]
        rw [ite_bool_false hBlt, hCnt]
        rw [ite_bool_false (show Nat.beq (k + 1) 0 = false from rfl)]
        rw [hSrcToNat, hDstToNat, hRead]
        dsimp only
        rw [ite_bool_false hBsNoP, hWB]; rfl
      · rw [hAid]; exact ⟨a', hFind', hLive, hMut, hBounds', hInit', hNoP'⟩
      · intro otherAid hNe
        have hNeAid : a'.allocId ≠ otherAid := by
          intro hEq; apply hNe; rw [← hEq, hAid]; exact congrArg some hAidEq
        exact findAllocation_replaceAllocation_ne otherAid a' hNeAid m.allocations
      · intro aid' a0 a1 hAid' hF0 hF1 j hJ
        rw [hAid] at hAid'; injection hAid' with hEq; subst hEq
        rw [hFind] at hF0; injection hF0 with h0; subst h0
        rw [hFind'] at hF1; injection hF1 with h1; subst h1
        have hWLe : wOff ≤ a.bytes.length := by
          have hB := Nat.le_of_ble_eq_true hDstB; omega
        exact getElem_splice_lt hWLe (by omega)

theorem evalBinOp_u32_sub {a b : BitVec 128}
    (hAWf : ({ width := .i32, signed := false, bits := a } : ScalarVal).wf = true)
    (hBWf : ({ width := .i32, signed := false, bits := b } : ScalarVal).wf = true)
    (hLe : b.toNat ≤ a.toNat)
    (hALt : a.toNat < Nat.pow 2 32) :
    evalBinOp .sub (.scalar ⟨.i32, false, a⟩) (.scalar ⟨.i32, false, b⟩) =
      .ok (.scalar ⟨.i32, false, BitVec.ofNat 128 (a.toNat - b.toNat)⟩) := by
  unfold evalBinOp; dsimp only
  rw [ite_bool_false (show BinOp.sub.isShift = false from rfl),
      ite_bool_false (show (!(IntWidth.beq .i32 .i32 && (false == false))) = false from rfl)]
  rw [decodeScalar_unsigned hAWf, decodeScalar_unsigned hBWf]
  unfold evalArithOp truncateScalar
  simp only [BinOp.isUnchecked, BinOp.isOverflowing, Bool.and_false, Bool.false_and,
    Bool.false_eq_true, ↓reduceIte]
  have hSub : Int.ofNat a.toNat - Int.ofNat b.toNat = Int.ofNat (a.toNat - b.toNat) :=
    (Int.ofNat_sub hLe).symm
  rw [hSub]
  have hLt : a.toNat - b.toNat < Nat.pow 2 32 := by omega
  have hLt128 : a.toNat - b.toNat < Nat.pow 2 128 := Nat.lt_trans hLt (by decide)
  change Except.ok (Val.scalar ⟨.i32, false,
    truncateBits .i32 (bvOfInt 128 (Int.ofNat (a.toNat - b.toNat)))⟩) = _
  rw [bvOfInt_ofNat_lt128 hLt128, truncateBits_ofNat_of_lt .i32 hLt]

theorem evalBinOp_usize_sub {a b : BitVec 128}
    (hAWf : ({ width := .isize, signed := false, bits := a } : ScalarVal).wf = true)
    (hBWf : ({ width := .isize, signed := false, bits := b } : ScalarVal).wf = true)
    (hLe : b.toNat ≤ a.toNat)
    (hALt : a.toNat < Nat.pow 2 64) :
    evalBinOp .sub (.scalar ⟨.isize, false, a⟩) (.scalar ⟨.isize, false, b⟩) =
      .ok (.scalar ⟨.isize, false, BitVec.ofNat 128 (a.toNat - b.toNat)⟩) := by
  unfold evalBinOp; dsimp only
  rw [ite_bool_false (show BinOp.sub.isShift = false from rfl),
      ite_bool_false (show (!(IntWidth.beq .isize .isize && (false == false))) = false from rfl)]
  rw [decodeScalar_unsigned hAWf, decodeScalar_unsigned hBWf]
  unfold evalArithOp truncateScalar
  simp only [BinOp.isUnchecked, BinOp.isOverflowing, Bool.and_false, Bool.false_and,
    Bool.false_eq_true, ↓reduceIte]
  have hSub : Int.ofNat a.toNat - Int.ofNat b.toNat = Int.ofNat (a.toNat - b.toNat) :=
    (Int.ofNat_sub hLe).symm
  rw [hSub]
  have hLt : a.toNat - b.toNat < Nat.pow 2 64 := by omega
  have hLt128 : a.toNat - b.toNat < Nat.pow 2 128 := Nat.lt_trans hLt (by decide)
  change Except.ok (Val.scalar ⟨.isize, false,
    truncateBits .isize (bvOfInt 128 (Int.ofNat (a.toNat - b.toNat)))⟩) = _
  rw [bvOfInt_ofNat_lt128 hLt128, truncateBits_ofNat_of_lt .isize hLt]

theorem evalBinOp_unsigned_eq {w : IntWidth} {a b : BitVec 128}
    (hAWf : ({ width := w, signed := false, bits := a } : ScalarVal).wf = true)
    (hBWf : ({ width := w, signed := false, bits := b } : ScalarVal).wf = true) :
    evalBinOp .eq (.scalar ⟨w, false, a⟩) (.scalar ⟨w, false, b⟩) =
      .ok (.bool (a.toNat == b.toNat)) := by
  unfold evalBinOp; dsimp only
  rw [ite_bool_false (show BinOp.eq.isShift = false from rfl)]
  have hSame : (!(IntWidth.beq w w && (false == false))) = false := by cases w <;> rfl
  rw [ite_bool_false hSame, decodeScalar_unsigned hAWf, decodeScalar_unsigned hBWf]
  cases Nat.decEq a.toNat b.toNat with
  | isTrue h => simp [h]
  | isFalse h =>
    have hNeI : Int.ofNat a.toNat ≠ Int.ofNat b.toNat := fun hI => h (Int.ofNat.inj hI)
    have h1 : (Int.ofNat a.toNat == Int.ofNat b.toNat) = false := beq_false_of_ne hNeI
    have h2 : (a.toNat == b.toNat) = false := beq_false_of_ne h
    rw [h1, h2]

theorem evalBinOp_unsigned_ne {w : IntWidth} {a b : BitVec 128}
    (hAWf : ({ width := w, signed := false, bits := a } : ScalarVal).wf = true)
    (hBWf : ({ width := w, signed := false, bits := b } : ScalarVal).wf = true) :
    evalBinOp .ne (.scalar ⟨w, false, a⟩) (.scalar ⟨w, false, b⟩) =
      .ok (.bool (a.toNat != b.toNat)) := by
  unfold evalBinOp; dsimp only
  rw [ite_bool_false (show BinOp.ne.isShift = false from rfl)]
  have hSame : (!(IntWidth.beq w w && (false == false))) = false := by cases w <;> rfl
  rw [ite_bool_false hSame, decodeScalar_unsigned hAWf, decodeScalar_unsigned hBWf]
  cases Nat.decEq a.toNat b.toNat with
  | isTrue h => simp [h]
  | isFalse h =>
    have hNeI : Int.ofNat a.toNat ≠ Int.ofNat b.toNat := fun hI => h (Int.ofNat.inj hI)
    have h1 : (Int.ofNat a.toNat != Int.ofNat b.toNat) = true := bne_iff_ne.mpr hNeI
    have h2 : (a.toNat != b.toNat) = true := bne_iff_ne.mpr h
    rw [h1, h2]

theorem evalBinOp_unsigned_lt {w : IntWidth} {a b : BitVec 128}
    (hAWf : ({ width := w, signed := false, bits := a } : ScalarVal).wf = true)
    (hBWf : ({ width := w, signed := false, bits := b } : ScalarVal).wf = true) :
    evalBinOp .lt (.scalar ⟨w, false, a⟩) (.scalar ⟨w, false, b⟩) =
      .ok (.bool (decide (a.toNat < b.toNat))) := by
  unfold evalBinOp; dsimp only
  rw [ite_bool_false (show BinOp.lt.isShift = false from rfl)]
  have hSame : (!(IntWidth.beq w w && (false == false))) = false := by cases w <;> rfl
  rw [ite_bool_false hSame, decodeScalar_unsigned hAWf, decodeScalar_unsigned hBWf]
  cases Nat.decLt a.toNat b.toNat with
  | isTrue h => simp [h]
  | isFalse h => simp [h]

theorem evalBinOp_unsigned_le {w : IntWidth} {a b : BitVec 128}
    (hAWf : ({ width := w, signed := false, bits := a } : ScalarVal).wf = true)
    (hBWf : ({ width := w, signed := false, bits := b } : ScalarVal).wf = true) :
    evalBinOp .le (.scalar ⟨w, false, a⟩) (.scalar ⟨w, false, b⟩) =
      .ok (.bool (decide (a.toNat ≤ b.toNat))) := by
  unfold evalBinOp; dsimp only
  rw [ite_bool_false (show BinOp.le.isShift = false from rfl)]
  have hSame : (!(IntWidth.beq w w && (false == false))) = false := by cases w <;> rfl
  rw [ite_bool_false hSame, decodeScalar_unsigned hAWf, decodeScalar_unsigned hBWf]
  cases Nat.decLe a.toNat b.toNat with
  | isTrue h => simp [h]
  | isFalse h => simp [h]

theorem evalBinOp_unsigned_gt {w : IntWidth} {a b : BitVec 128}
    (hAWf : ({ width := w, signed := false, bits := a } : ScalarVal).wf = true)
    (hBWf : ({ width := w, signed := false, bits := b } : ScalarVal).wf = true) :
    evalBinOp .gt (.scalar ⟨w, false, a⟩) (.scalar ⟨w, false, b⟩) =
      .ok (.bool (decide (b.toNat < a.toNat))) := by
  unfold evalBinOp; dsimp only
  rw [ite_bool_false (show BinOp.gt.isShift = false from rfl)]
  have hSame : (!(IntWidth.beq w w && (false == false))) = false := by cases w <;> rfl
  rw [ite_bool_false hSame, decodeScalar_unsigned hAWf, decodeScalar_unsigned hBWf]
  cases Nat.decLt b.toNat a.toNat with
  | isTrue h => simp [h]
  | isFalse h => simp [h]

theorem evalBinOp_unsigned_ge {w : IntWidth} {a b : BitVec 128}
    (hAWf : ({ width := w, signed := false, bits := a } : ScalarVal).wf = true)
    (hBWf : ({ width := w, signed := false, bits := b } : ScalarVal).wf = true) :
    evalBinOp .ge (.scalar ⟨w, false, a⟩) (.scalar ⟨w, false, b⟩) =
      .ok (.bool (decide (b.toNat ≤ a.toNat))) := by
  unfold evalBinOp; dsimp only
  rw [ite_bool_false (show BinOp.ge.isShift = false from rfl)]
  have hSame : (!(IntWidth.beq w w && (false == false))) = false := by cases w <;> rfl
  rw [ite_bool_false hSame, decodeScalar_unsigned hAWf, decodeScalar_unsigned hBWf]
  cases Nat.decLe b.toNat a.toNat with
  | isTrue h => simp [h]
  | isFalse h => simp [h]

theorem evalBinOp_usize_add_wrap {a b : BitVec 128}
    (hAWf : ({ width := .isize, signed := false, bits := a } : ScalarVal).wf = true)
    (hBWf : ({ width := .isize, signed := false, bits := b } : ScalarVal).wf = true)
    (hALt : a.toNat < Nat.pow 2 64) (hBLt : b.toNat < Nat.pow 2 64) :
    ∃ r : BitVec 128,
      ({ width := .isize, signed := false, bits := r } : ScalarVal).wf = true ∧
      r.toNat < Nat.pow 2 64 ∧
      evalBinOp .add (.scalar ⟨.isize, false, a⟩) (.scalar ⟨.isize, false, b⟩) =
        .ok (.scalar ⟨.isize, false, r⟩) := by
  let s := (a.toNat + b.toNat) % Nat.pow 2 64
  have hSLt : s < Nat.pow 2 64 := Nat.mod_lt _ (by decide)
  have hSLt128 : s < Nat.pow 2 128 := Nat.lt_trans hSLt (by decide)
  let r := BitVec.ofNat 128 s
  have hRToNat : r.toNat = s := toNat_bvOfNat_128 hSLt128
  have hTruncR : truncateBits .isize r = r := truncateBits_ofNat_of_lt .isize hSLt
  have hRWf : ({ width := .isize, signed := false, bits := r } : ScalarVal).wf = true := by
    show (truncateBits .isize r == r) = true; rw [hTruncR]; exact beq_self_eq_true _
  refine ⟨r, hRWf, by rw [hRToNat]; exact hSLt, ?_⟩
  unfold evalBinOp; dsimp only
  rw [ite_bool_false (show BinOp.add.isShift = false from rfl),
      ite_bool_false (show (!(IntWidth.beq .isize .isize && (false == false))) = false from rfl)]
  rw [decodeScalar_unsigned hAWf, decodeScalar_unsigned hBWf]
  unfold evalArithOp truncateScalar
  simp only [BinOp.isUnchecked, BinOp.isOverflowing, Bool.and_false, Bool.false_and,
    Bool.false_eq_true, ↓reduceIte]
  have hSumLt128 : a.toNat + b.toNat < Nat.pow 2 128 :=
    Nat.lt_trans (Nat.add_lt_add hALt hBLt) (by decide)
  change Except.ok (Val.scalar ⟨.isize, false,
    truncateBits .isize (bvOfInt 128 (Int.ofNat (a.toNat + b.toNat)))⟩) = _
  rw [bvOfInt_ofNat_lt128 hSumLt128]
  apply congrArg Except.ok
  apply congrArg Val.scalar
  apply congrArg (ScalarVal.mk .isize false)
  apply BitVec.eq_of_toFin_eq
  apply Fin.ext
  change (truncateBits .isize (BitVec.ofNat 128 (a.toNat + b.toNat))).toNat = r.toNat
  rw [hRToNat]
  unfold truncateBits bvZeroExtend bvExtractLsb
  have hExt : ((BitVec.ofNat 128 (a.toNat + b.toNat)).extractLsb 63 0).toNat = s := by
    unfold BitVec.extractLsb BitVec.extractLsb'
    change ((BitVec.ofNat 128 (a.toNat + b.toNat)).toNat >>> 0) % 2 ^ 64 = s
    rw [toNat_bvOfNat_128 hSumLt128, Nat.shiftRight_zero]
  change (BitVec.ofNat 128 ((BitVec.ofNat 128 (a.toNat + b.toNat)).extractLsb 63 0).toNat).toNat = s
  rw [hExt, toNat_bvOfNat_128 hSLt128]

/-! ## Tape-Slice Algebra and Frame Lemmas -/

theorem extractInitBytes_append (xs ys : List AllocByte) :
    Spec.extractInitBytes (xs ++ ys) = Spec.extractInitBytes xs ++ Spec.extractInitBytes ys := by
  induction xs with
  | nil => rfl
  | cons b rest ih =>
    cases b with
    | init u p => exact congrArg (u :: ·) ih
    | uninit => exact congrArg (0 :: ·) ih

theorem extractInitBytes_take : ∀ (n : Nat) (xs : List AllocByte),
    Spec.extractInitBytes (xs.take n) = (Spec.extractInitBytes xs).take n
  | 0, _ => rfl
  | _ + 1, [] => rfl
  | n + 1, .init u _ :: rest => congrArg (u :: ·) (extractInitBytes_take n rest)
  | n + 1, .uninit :: rest => congrArg (0 :: ·) (extractInitBytes_take n rest)

theorem take_add_list {α : Type} : ∀ (m n : Nat) (xs : List α),
    xs.take (m + n) = xs.take m ++ (xs.drop m).take n
  | 0, _, _ => by simp
  | _ + 1, _, [] => by simp
  | m + 1, n, x :: rest => by
    have h1 : m + 1 + n = (m + n) + 1 := by omega
    rw [h1]
    exact congrArg (x :: ·) (take_add_list m n rest)

theorem drop_add_list {α : Type} : ∀ (a b : Nat) (xs : List α),
    xs.drop (a + b) = (xs.drop a).drop b
  | 0, _, _ => by simp
  | _ + 1, _, [] => by simp
  | a + 1, b, _ :: rest => by
    have h1 : a + 1 + b = (a + b) + 1 := by omega
    rw [h1]
    exact drop_add_list a b rest

theorem take_take_le_list {α : Type} : ∀ (m k : Nat) (xs : List α),
    m ≤ k → (xs.take k).take m = xs.take m
  | 0, _, _, _ => rfl
  | _ + 1, 0, _, h => by omega
  | _ + 1, _ + 1, [], _ => rfl
  | m + 1, k + 1, x :: rest, h => congrArg (x :: ·) (take_take_le_list m k rest (by omega))

theorem readTapeSlice_add (allocs : List Allocation) (v : PtrVal) (p m n : Nat) :
    Spec.readTapeSlice allocs v p (m + n) =
      Spec.readTapeSlice allocs v p m ++ Spec.readTapeSlice allocs v (p + m) n := by
  unfold Spec.readTapeSlice
  cases v.allocId with
  | none => rfl
  | some aid =>
    dsimp only
    cases findAllocation aid allocs with
    | none => rfl
    | some a =>
      dsimp only
      rw [take_add_list, extractInitBytes_append, ← drop_add_list, Nat.add_assoc]

theorem readTapeSlice_take (allocs : List Allocation) (v : PtrVal) (p m k : Nat) (hLe : m ≤ k) :
    (Spec.readTapeSlice allocs v p k).take m = Spec.readTapeSlice allocs v p m := by
  unfold Spec.readTapeSlice
  cases v.allocId with
  | none => simp
  | some aid =>
    dsimp only
    cases findAllocation aid allocs with
    | none => simp
    | some a =>
      dsimp only
      rw [← extractInitBytes_take, take_take_le_list m k _ hLe]

theorem take_eq_of_getElem?_eq {α : Type} :
    ∀ (n : Nat) (xs ys : List α),
      (∀ i, i < n → Trusted.MirSemantics.getElem? xs i = Trusted.MirSemantics.getElem? ys i) →
      xs.take n = ys.take n
  | 0, _, _, _ => rfl
  | n + 1, [], [], _ => rfl
  | n + 1, [], y :: _, h => by
    have h0 := h 0 (Nat.zero_lt_succ n); cases h0
  | n + 1, x :: _, [], h => by
    have h0 := h 0 (Nat.zero_lt_succ n); cases h0
  | n + 1, x :: xs, y :: ys, h => by
    have h0 := h 0 (Nat.zero_lt_succ n)
    have hxy : x = y := Option.some.inj h0
    subst hxy
    exact congrArg (x :: ·) (take_eq_of_getElem?_eq n xs ys fun i hi => h (i + 1) (Nat.succ_lt_succ hi))

theorem getElem?_drop_core {α : Type} :
    ∀ (k : Nat) (xs : List α) (i : Nat),
      Trusted.MirSemantics.getElem? (xs.drop k) i = Trusted.MirSemantics.getElem? xs (k + i)
  | 0, xs, i => by simp
  | _ + 1, [], i => by
    have h : ∀ j, Trusted.MirSemantics.getElem? ([] : List α) j = none := fun j => by cases j <;> rfl
    simp [h]
  | k + 1, _ :: xs, i => by
    have h1 : k + 1 + i = (k + i) + 1 := by omega
    rw [h1]
    exact getElem?_drop_core k xs i

theorem tapeOnlyAfterStop_preserves_readTapeSlice {allocs allocs' : List Allocation} {v : PtrVal}
    {len limit stop stop' p n : Nat}
    (hT0 : Spec.TapeInv ⟨allocs⟩ v len limit stop)
    (hT1 : Spec.TapeInv ⟨allocs'⟩ v len limit stop')
    (hFr : Spec.TapeOnlyAfterStop allocs allocs' v stop)
    (hLe : p + n ≤ stop) :
    Spec.readTapeSlice allocs' v p n = Spec.readTapeSlice allocs v p n := by
  rcases hT0 with ⟨_, _, _, hR0⟩
  rcases hT1 with ⟨_, _, _, hR1⟩
  unfold Spec.readTapeSlice
  cases hAid : v.allocId with
  | none => rfl
  | some aid =>
    rw [hAid] at hR0 hR1
    rcases hR0 with ⟨a0, hF0, _⟩
    rcases hR1 with ⟨a1, hF1, _⟩
    dsimp only; rw [hF0, hF1]; dsimp only
    apply congrArg Spec.extractInitBytes
    apply take_eq_of_getElem?_eq
    intro i hi
    rw [getElem?_drop_core, getElem?_drop_core, Nat.add_assoc]
    exact hFr.2 aid a0 a1 hAid hF0 hF1 (p + i) (by omega)

theorem tapeOnlyAfterStop_preserves_decodeTapeWord {allocs allocs' : List Allocation} {v : PtrVal}
    {len limit stop stop' w : Nat}
    (hT0 : Spec.TapeInv ⟨allocs⟩ v len limit stop)
    (hT1 : Spec.TapeInv ⟨allocs'⟩ v len limit stop')
    (hFr : Spec.TapeOnlyAfterStop allocs allocs' v stop)
    (hW : Spec.WordInTape allocs v limit stop w) :
    Spec.decodeTapeWord allocs' v w = Spec.decodeTapeWord allocs v w := by
  rcases hW with hZ | ⟨_, hInl, hCold⟩
  · subst hZ; unfold Spec.decodeTapeWord; simp
  · unfold Spec.decodeTapeWord
    split
    · rfl
    · dsimp only
      split
      · rename_i hLt
        exact tapeOnlyAfterStop_preserves_readTapeSlice hT0 hT1 hFr (hInl hLt)
      · rename_i hNotLt
        have hGe : Spec.flatEsc ≤ Nat.div w Spec.flatSpace := by omega
        rcases hCold hGe with ⟨hGe4, hEnd⟩
        have hRdEq : Spec.readU32At allocs' v (Nat.mod w Spec.flatSpace - 4) =
            Spec.readU32At allocs v (Nat.mod w Spec.flatSpace - 4) := by
          rcases hT0 with ⟨_, _, _, hR0⟩
          rcases hT1 with ⟨_, _, _, hR1⟩
          unfold Spec.readU32At
          cases hAid : v.allocId with
          | none => rfl
          | some aid =>
            rw [hAid] at hR0 hR1
            rcases hR0 with ⟨a0, hF0, _⟩
            rcases hR1 with ⟨a1, hF1, _⟩
            dsimp only; rw [hF0, hF1]; dsimp only
            have hTk4 : (a1.bytes.drop (v.offsetBytes.toNat + (Nat.mod w Spec.flatSpace - 4))).take 4 =
                (a0.bytes.drop (v.offsetBytes.toNat + (Nat.mod w Spec.flatSpace - 4))).take 4 := by
              apply take_eq_of_getElem?_eq
              intro i hi
              rw [getElem?_drop_core, getElem?_drop_core, Nat.add_assoc]
              exact hFr.2 aid a0 a1 hAid hF0 hF1 ((Nat.mod w Spec.flatSpace - 4) + i) (by omega)
            rw [hTk4]
        rw [hRdEq]
        exact tapeOnlyAfterStop_preserves_readTapeSlice hT0 hT1 hFr hEnd

end ElimCore

end
