module
prelude
public import Captured
public import Spec
public import ElimCore

@[expose] public section

namespace ElimLoop

open Trusted.MirAst Trusted.MirSemantics Spec ElimCore

set_option maxHeartbeats 200000

/-! # Section 1: Fast Static Admission for the 18-Body Program

Proves `programRecTysAdmittedV2 Captured.program = true` once by checking each body's local
types against a flat non-recursive type predicate, avoiding kernel recursion-depth blowup when
checking `BodyStaticAdmittedV2` across all 18 bodies. -/

theorem natTrie_find_leaf (fuel k : Nat) :
    NatTrieV2.find? (α := MirTy) fuel .leaf k = none := by
  induction fuel generalizing k with
  | zero =>
    unfold NatTrieV2.find?
    cases Nat.beq k 0 <;> rfl
  | succ f ih =>
    unfold NatTrieV2.find?
    cases Nat.beq k 0 with
    | true => rfl
    | false =>
      simp only [Bool.false_eq_true, ↓reduceIte]
      cases Nat.beq (Nat.mod k 2) 0 with
      | true => simp only [↓reduceIte]; exact ih _
      | false => simp only [Bool.false_eq_true, ↓reduceIte]; exact ih _

theorem natTrie_insert_some (fuel : Nat) (t : NatTrieV2 Unit) (k : Nat)
    (hK : k < 2 ^ fuel) :
    ∃ t', NatTrieV2.insert? fuel t k () = some t' := by
  induction fuel generalizing t k with
  | zero =>
    have h0 : k = 0 := by omega
    subst h0
    unfold NatTrieV2.insert?
    cases t with
    | leaf => exact ⟨_, rfl⟩
    | node r z o => exact ⟨_, rfl⟩
  | succ f ih =>
    unfold NatTrieV2.insert?
    cases hEq0 : Nat.beq k 0 with
    | true =>
      simp only [↓reduceIte]
      cases t with
      | leaf => exact ⟨_, rfl⟩
      | node r z o => exact ⟨_, rfl⟩
    | false =>
      have hDivLt : Nat.div k 2 < 2 ^ f := by
        have hK2 : k < 2 * (2 ^ f) := by
          rw [Nat.pow_succ, Nat.mul_comm] at hK; exact hK
        let n := 2 ^ f
        change k < 2 * n at hK2
        change k / 2 < n
        clear hK
        omega
      cases hMod : Nat.beq (Nat.mod k 2) 0 with
      | true =>
        simp only [Bool.false_eq_true, ↓reduceIte]
        cases t with
        | leaf =>
          rcases ih .leaf (Nat.div k 2) hDivLt with ⟨z', hz'⟩
          dsimp only [NatTrieV2.zero, NatTrieV2.one, NatTrieV2.root]
          rw [hz']; exact ⟨_, rfl⟩
        | node r z o =>
          rcases ih z (Nat.div k 2) hDivLt with ⟨z', hz'⟩
          dsimp only [NatTrieV2.zero, NatTrieV2.one, NatTrieV2.root]
          rw [hz']; exact ⟨_, rfl⟩
      | false =>
        simp only [Bool.false_eq_true, ↓reduceIte]
        cases t with
        | leaf =>
          rcases ih .leaf (Nat.div k 2) hDivLt with ⟨o', ho'⟩
          dsimp only [NatTrieV2.zero, NatTrieV2.one, NatTrieV2.root]
          rw [ho']; exact ⟨_, rfl⟩
        | node r z o =>
          rcases ih o (Nat.div k 2) hDivLt with ⟨o', ho'⟩
          dsimp only [NatTrieV2.zero, NatTrieV2.one, NatTrieV2.root]
          rw [ho']; exact ⟨_, rfl⟩

mutual
  def plainTyOk : MirTy → Bool
    | .bool => true
    | .int _ _ => true
    | .unit => true
    | .never => true
    | .rawPtr _ p => plainTyOk p
    | .array p _ => plainTyOk p
    | .tuple fs => plainTyListOk fs
    | .struct_ l fs => Nat.blt l.id (Nat.pow 2 64) && plainTyListOk fs
    | _ => false

  def plainTyListOk : List MirTy → Bool
    | [] => true
    | t :: ts => plainTyOk t && plainTyListOk ts
end

mutual
  theorem recAdmitWalkV2_of_plainTyOk (t : MirTy) (plain : NatTrieV2 Unit)
      (h : plainTyOk t = true) :
      ∃ plain', recAdmitWalkV2 none t (.leaf, plain) = some (.leaf, plain') := by
    cases t with
    | bool => exact ⟨plain, rfl⟩
    | int w s => exact ⟨plain, rfl⟩
    | unit => exact ⟨plain, rfl⟩
    | never => exact ⟨plain, rfl⟩
    | rawPtr m p =>
      exact recAdmitWalkV2_of_plainTyOk p plain h
    | array p n =>
      exact recAdmitWalkV2_of_plainTyOk p plain h
    | tuple fs =>
      exact recAdmitWalkListV2_of_plainTyListOk fs plain h
    | struct_ l fs =>
      unfold plainTyOk at h
      have hAnd := Bool.and_eq_true_iff.mp h
      have hIdLt : l.id < Nat.pow 2 64 := Nat.lt_of_succ_le (Nat.le_of_ble_eq_true hAnd.1)
      unfold recAdmitWalkV2
      rw [natTrie_find_leaf]
      cases hFind : plain.find? recKeyFuelV2 l.id with
      | some _ =>
        exact recAdmitWalkListV2_of_plainTyListOk fs plain hAnd.2
      | none =>
        rcases natTrie_insert_some recKeyFuelV2 plain l.id hIdLt with ⟨plain1, hIns⟩
        rw [hIns]
        exact recAdmitWalkListV2_of_plainTyListOk fs plain1 hAnd.2
    | ref _ _ | slice _ | vec _ | box _ | str | char | float _ | simd _ _ _
    | nonZero _ _ | ordering | enum _ | adtEnum _ _ | union_ _ _ | range _ | rangeTo _
    | rangeFrom _ | option _ | unsafeCell _ | atomic _ | fmtFormatter | fnDef _ | fnPtr _
    | dynTrait _ | dynMetadata _ | recAdt _ _ | recSelf _ | unsupported =>
      cases h

  theorem recAdmitWalkListV2_of_plainTyListOk (ts : List MirTy) (plain : NatTrieV2 Unit)
      (h : plainTyListOk ts = true) :
      ∃ plain', recAdmitWalkListV2 none ts (.leaf, plain) = some (.leaf, plain') := by
    cases ts with
    | nil => exact ⟨plain, rfl⟩
    | cons t rest =>
      unfold plainTyListOk at h
      have hAnd := Bool.and_eq_true_iff.mp h
      rcases recAdmitWalkV2_of_plainTyOk t plain hAnd.1 with ⟨plain1, h1⟩
      rcases recAdmitWalkListV2_of_plainTyListOk rest plain1 hAnd.2 with ⟨plain2, h2⟩
      unfold recAdmitWalkListV2
      rw [h1]
      exact ⟨plain2, h2⟩
end

theorem plainTyListOk_append {xs ys : List MirTy}
    (hx : plainTyListOk xs = true) (hy : plainTyListOk ys = true) :
    plainTyListOk (xs ++ ys) = true := by
  induction xs with
  | nil => exact hy
  | cons t ts ih =>
    unfold plainTyListOk at hx
    have hAnd := Bool.and_eq_true_iff.mp hx
    change (plainTyOk t && plainTyListOk (ts ++ ys)) = true
    rw [hAnd.1, ih hAnd.2]; rfl

theorem bodiesLocalTysV2_append (bs1 bs2 : List Body) :
    bodiesLocalTysV2 (bs1 ++ bs2) = bodiesLocalTysV2 bs1 ++ bodiesLocalTysV2 bs2 := by
  induction bs1 with
  | nil => rfl
  | cons b bs ih =>
    show b.locals ++ bodiesLocalTysV2 (bs ++ bs2) = (b.locals ++ bodiesLocalTysV2 bs) ++ bodiesLocalTysV2 bs2
    rw [ih, List.append_assoc]

theorem prog_locals_plainTyListOk :
    plainTyListOk (bodiesLocalTysV2 Captured.program.bodies) = true := by
  change plainTyListOk (bodiesLocalTysV2 (Captured.bodies_chunk_0 ++ Captured.bodies_chunk_1)) = true
  rw [bodiesLocalTysV2_append]
  apply plainTyListOk_append
  · change plainTyListOk
      (Captured.body_0.locals ++ (Captured.body_1.locals ++ (Captured.body_2.locals ++
      (Captured.body_3.locals ++ (Captured.body_4.locals ++ (Captured.body_5.locals ++
      (Captured.body_6.locals ++ (Captured.body_7.locals ++ (Captured.body_8.locals ++
      (Captured.body_9.locals ++ (Captured.body_10.locals ++ (Captured.body_11.locals ++
      (Captured.body_12.locals ++ (Captured.body_13.locals ++ (Captured.body_14.locals ++
      (Captured.body_15.locals ++ [])))))))))))))))) = true
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    rfl
  · change plainTyListOk (Captured.body_16.locals ++ (Captured.body_17.locals ++ [])) = true
    apply plainTyListOk_append (by rfl)
    apply plainTyListOk_append (by rfl)
    rfl

theorem prog_recTys_admitted :
    programRecTysAdmittedV2 Captured.program = true := by
  unfold programRecTysAdmittedV2
  rw [ite_eq_left (show Captured.program.vtables.isEmpty = true from rfl)]
  unfold recTysAdmittedV2
  rcases recAdmitWalkListV2_of_plainTyListOk _ .leaf prog_locals_plainTyListOk with ⟨p', hp'⟩
  rw [hp']

theorem bodyStaticAdmittedV2_of_recTys {b : Body}
    (h1 : (!stringIsEmpty b.identity) = true)
    (h2 : (!(b.isExternal || b.basicBlocks.isEmpty)) = true)
    (h3 : Nat.blt b.argumentCount b.locals.length = true)
    (h4 : storageAnnotationsInBounds b = true)
    (h5 : discriminantTypesValidV2 b = true)
    (h6 : castTypesValid b = true)
    (h7 : assertConditionTypesValid b = true)
    (h8 : (!bodyMixesRefsAndRawPtrsV2 b) = true)
    (h9 : bodyFakeAddressOfValidV2 b = true)
    (h10 : (!bodyHasNestedRefSignatureV2 b) = true)
    (h11 : b.locals.all isSupportedV2LocalTy = true)
    (h12 : programVTablesAdmittedV2 Captured.program b = true) :
    BodyStaticAdmittedV2 Captured.program b = true := by
  unfold BodyStaticAdmittedV2 programRecTysAndVTablesAdmittedV2
  rw [prog_recTys_admitted, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12]
  rfl

theorem bodyStaticAdmittedV2_entryProg (defId : DefId) {b : Body}
    (h : BodyStaticAdmittedV2 Captured.program b = true) :
    BodyStaticAdmittedV2 (entryProgForBody Captured.program defId) b = true := h

theorem body_adm_0 : BodyStaticAdmittedV2 Captured.program Captured.body_0 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_1 : BodyStaticAdmittedV2 Captured.program Captured.body_1 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_2 : BodyStaticAdmittedV2 Captured.program Captured.body_2 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_3 : BodyStaticAdmittedV2 Captured.program Captured.body_3 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_4 : BodyStaticAdmittedV2 Captured.program Captured.body_4 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_5 : BodyStaticAdmittedV2 Captured.program Captured.body_5 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_6 : BodyStaticAdmittedV2 Captured.program Captured.body_6 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_7 : BodyStaticAdmittedV2 Captured.program Captured.body_7 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_8 : BodyStaticAdmittedV2 Captured.program Captured.body_8 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_9 : BodyStaticAdmittedV2 Captured.program Captured.body_9 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_10 : BodyStaticAdmittedV2 Captured.program Captured.body_10 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_11 : BodyStaticAdmittedV2 Captured.program Captured.body_11 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_12 : BodyStaticAdmittedV2 Captured.program Captured.body_12 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_13 : BodyStaticAdmittedV2 Captured.program Captured.body_13 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_14 : BodyStaticAdmittedV2 Captured.program Captured.body_14 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_15 : BodyStaticAdmittedV2 Captured.program Captured.body_15 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem body_adm_16 : BodyStaticAdmittedV2 Captured.program Captured.body_16 = true :=
  bodyStaticAdmittedV2_of_recTys rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl
theorem list_all_append_true {α : Type} {p : α → Bool} {xs ys : List α}
    (hx : xs.all p = true) (hy : ys.all p = true) :
    (xs ++ ys).all p = true := by
  rw [List.all_append, hx, hy]; rfl

theorem list_any_append_false {α : Type} {p : α → Bool} {xs ys : List α}
    (hx : xs.any p = false) (hy : ys.any p = false) :
    (xs ++ ys).any p = false := by
  rw [List.any_append, hx, hy]; rfl

theorem list_all_cons_true {α : Type} {p : α → Bool} {x : α} {xs : List α}
    (hx : p x = true) (hxs : xs.all p = true) :
    (x :: xs).all p = true := by
  simp only [List.all_cons, hx, hxs, Bool.and_self]

macro "prove_list_all_rfl" : tactic =>
  `(tactic| (repeat' first | apply list_all_append_true | apply list_all_cons_true (by rfl) | rfl))

theorem body_17_locals_length : Captured.body_17.locals.length = 146 := by
  unfold Captured.body_17; dsimp only
  repeat rw [List.length_append]
  rfl

theorem body_adm_17 : BodyStaticAdmittedV2 Captured.program Captured.body_17 = true := by
  apply bodyStaticAdmittedV2_of_recTys rfl rfl (by
    change Nat.blt 7 Captured.body_17.locals.length = true
    rw [body_17_locals_length]; rfl)
  · unfold storageAnnotationsInBounds
    dsimp only
    rw [body_17_locals_length]
    change (Captured.body_17_blocks_c0 ++ (Captured.body_17_blocks_c1 ++ Captured.body_17_blocks_c2)).all _ = true
    apply list_all_append_true
    · unfold Captured.body_17_blocks_c0; prove_list_all_rfl
    · apply list_all_append_true
      · unfold Captured.body_17_blocks_c1; prove_list_all_rfl
      · unfold Captured.body_17_blocks_c2; prove_list_all_rfl
  · rfl
  · rfl
  · rfl
  · rfl
  · rfl
  · rfl
  · change Captured.body_17.locals.all isSupportedV2LocalTy = true
    unfold Captured.body_17; dsimp only
    repeat apply list_all_append_true
    all_goals rfl
  · unfold programVTablesAdmittedV2 bodyDynTraitIdsAdmittedV2
    have hLoc : tyListDynTraitIdsAdmittedV2 Captured.program.vtables Captured.body_17.locals = true := by
      unfold tyListDynTraitIdsAdmittedV2 Captured.body_17; dsimp only
      repeat apply list_all_append_true
      all_goals rfl
    have hBB : Captured.body_17.basicBlocks.all (bbDynTraitIdsAdmittedV2 Captured.program.vtables) = true := by
      change (Captured.body_17_blocks_c0 ++ (Captured.body_17_blocks_c1 ++ Captured.body_17_blocks_c2)).all _ = true
      apply list_all_append_true
      · unfold Captured.body_17_blocks_c0; prove_list_all_rfl
      · apply list_all_append_true
        · unfold Captured.body_17_blocks_c1; prove_list_all_rfl
        · unfold Captured.body_17_blocks_c2; prove_list_all_rfl
    rw [hLoc, hBB]; rfl

/-! # Section 2: Memory Framing & `WordInTape` Preservation -/

theorem tapeOnlyAfterStop_refl (allocs : List Allocation) (v : PtrVal) (stop : Nat) :
    TapeOnlyAfterStop allocs allocs v stop :=
  ⟨fun _ _ => rfl, fun _ _ _ _ h1 h2 _ _ => by rw [h1] at h2; cases h2; rfl⟩

theorem tapeOnlyAfterStop_mono {allocs allocs' : List Allocation} {v : PtrVal} {s1 s2 : Nat}
    (hLe : s1 ≤ s2) (h : TapeOnlyAfterStop allocs allocs' v s2) :
    TapeOnlyAfterStop allocs allocs' v s1 :=
  ⟨h.1, fun aid a a' hAid h1 h2 j hj => h.2 aid a a' hAid h1 h2 j (by omega)⟩

theorem tapeOnlyAfterStop_trans {a1 a2 a3 : List Allocation} {v : PtrVal} {s1 s2 : Nat}
    {len limit : Nat}
    (hMid : TapeInv ⟨a2⟩ v len limit s2)
    (hLe : s1 ≤ s2)
    (h12 : TapeOnlyAfterStop a1 a2 v s1)
    (h23 : TapeOnlyAfterStop a2 a3 v s2) :
    TapeOnlyAfterStop a1 a3 v s1 := by
  refine ⟨fun aid hNe => by rw [h23.1 aid hNe, h12.1 aid hNe], ?_⟩
  intro aid x1 x3 hAid hx1 hx3 j hj
  rcases hMid with ⟨_, _, _, hRest⟩
  rw [hAid] at hRest
  rcases hRest with ⟨x2, hx2, _⟩
  rw [h23.2 aid x2 x3 hAid hx2 hx3 j (by omega), h12.2 aid x1 x2 hAid hx1 hx2 j hj]

theorem getElem?_drop {α : Type} (xs : List α) (n i : Nat) :
    Trusted.MirSemantics.getElem? (xs.drop n) i = Trusted.MirSemantics.getElem? xs (n + i) := by
  induction n generalizing xs with
  | zero => simp [List.drop]
  | succ k ih =>
    cases xs with
    | nil =>
      simp only [List.drop]
      cases (k + 1 + i) <;> rfl
    | cons x rest =>
      change Trusted.MirSemantics.getElem? (rest.drop k) i =
        Trusted.MirSemantics.getElem? (x :: rest) (k + 1 + i)
      rw [ih]
      have hAdd : k + 1 + i = (k + i) + 1 := by omega
      rw [hAdd]; rfl

theorem take4_eq_of_getElem? {α : Type} {xs ys : List α}
    (h0 : Trusted.MirSemantics.getElem? xs 0 = Trusted.MirSemantics.getElem? ys 0)
    (h1 : Trusted.MirSemantics.getElem? xs 1 = Trusted.MirSemantics.getElem? ys 1)
    (h2 : Trusted.MirSemantics.getElem? xs 2 = Trusted.MirSemantics.getElem? ys 2)
    (h3 : Trusted.MirSemantics.getElem? xs 3 = Trusted.MirSemantics.getElem? ys 3) :
    xs.take 4 = ys.take 4 := by
  cases xs with
  | nil =>
    cases ys with
    | nil => rfl
    | cons _ _ => cases h0
  | cons x0 xs1 =>
    cases ys with
    | nil => cases h0
    | cons y0 ys1 =>
      have e0 : x0 = y0 := Option.some.inj h0
      subst e0
      cases xs1 with
      | nil =>
        cases ys1 with
        | nil => rfl
        | cons _ _ => cases h1
      | cons x1 xs2 =>
        cases ys1 with
        | nil => cases h1
        | cons y1 ys2 =>
          have e1 : x1 = y1 := Option.some.inj h1
          subst e1
          cases xs2 with
          | nil =>
            cases ys2 with
            | nil => rfl
            | cons _ _ => cases h2
          | cons x2 xs3 =>
            cases ys2 with
            | nil => cases h2
            | cons y2 ys3 =>
              have e2 : x2 = y2 := Option.some.inj h2
              subst e2
              cases xs3 with
              | nil =>
                cases ys3 with
                | nil => rfl
                | cons _ _ => cases h3
              | cons x3 xs4 =>
                cases ys3 with
                | nil => cases h3
                | cons y3 ys4 =>
                  have e3 : x3 = y3 := Option.some.inj h3
                  subst e3
                  rfl

theorem tapeOnlyAfterStop_readU32At_lt {allocs allocs' : List Allocation} {v : PtrVal}
    {len limit stop stop' relOff : Nat}
    (hInv : TapeInv ⟨allocs⟩ v len limit stop)
    (hInv' : TapeInv ⟨allocs'⟩ v len limit stop')
    (hFrame : TapeOnlyAfterStop allocs allocs' v stop)
    (hLt : relOff + 4 ≤ stop) :
    readU32At allocs' v relOff = readU32At allocs v relOff := by
  rcases hInv with ⟨_, _, _, hR⟩
  rcases hInv' with ⟨_, _, _, hR'⟩
  unfold readU32At
  cases hAid : v.allocId with
  | none => rfl
  | some aid =>
    dsimp only
    rw [hAid] at hR hR'
    rcases hR with ⟨a, hF, _⟩
    rcases hR' with ⟨a', hF', _⟩
    rw [hF, hF']; dsimp only
    have hEq4 : (a'.bytes.drop (v.offsetBytes.toNat + relOff)).take 4 =
        (a.bytes.drop (v.offsetBytes.toNat + relOff)).take 4 := by
      apply take4_eq_of_getElem?
      · rw [getElem?_drop, getElem?_drop, Nat.add_assoc]
        exact hFrame.2 aid a a' hAid hF hF' (relOff + 0) (by omega)
      · rw [getElem?_drop, getElem?_drop, Nat.add_assoc]
        exact hFrame.2 aid a a' hAid hF hF' (relOff + 1) (by omega)
      · rw [getElem?_drop, getElem?_drop, Nat.add_assoc]
        exact hFrame.2 aid a a' hAid hF hF' (relOff + 2) (by omega)
      · rw [getElem?_drop, getElem?_drop, Nat.add_assoc]
        exact hFrame.2 aid a a' hAid hF hF' (relOff + 3) (by omega)
    rw [hEq4]

theorem tapeOnlyAfterStop_preserves_WordInTape {allocs allocs' : List Allocation} {v : PtrVal}
    {len limit stop stop' w : Nat}
    (hInv : TapeInv ⟨allocs⟩ v len limit stop)
    (hInv' : TapeInv ⟨allocs'⟩ v len limit stop')
    (hLe : stop ≤ stop')
    (hFrame : TapeOnlyAfterStop allocs allocs' v stop)
    (hW : WordInTape allocs v limit stop w) :
    WordInTape allocs' v limit stop' w := by
  rcases hW with h0 | ⟨hpLim, hInl, hCold⟩
  · exact Or.inl h0
  · refine Or.inr ⟨hpLim, fun hLt => Nat.le_trans (hInl hLt) hLe, fun hGe => ?_⟩
    rcases hCold hGe with ⟨h4, hEnd⟩
    have hRd : readU32At allocs' v (Nat.mod w flatSpace - 4) =
        readU32At allocs v (Nat.mod w flatSpace - 4) :=
      tapeOnlyAfterStop_readU32At_lt hInv hInv' hFrame (by omega)
    rw [hRd]
    exact ⟨h4, Nat.le_trans hEnd hLe⟩

theorem tapeOnlyAfterStop_preserves_arenaFind {allocs allocs' : List Allocation} {a v : PtrVal}
    {stop : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hFrame : TapeOnlyAfterStop allocs allocs' v stop)
    {aid : AllocId} (hAid : a.allocId = some aid) :
    findAllocation aid allocs' = findAllocation aid allocs :=
  hFrame.1 aid (by rw [← hAid]; exact hDisj)

theorem tapeOnlyAfterStop_preserves_NarrowArenaInv {allocs allocs' : List Allocation}
    {a v : PtrVal} {nodes limit stop : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hFrame : TapeOnlyAfterStop allocs allocs' v stop)
    (hInv : NarrowArenaInv ⟨allocs⟩ a nodes limit) :
    NarrowArenaInv ⟨allocs'⟩ a nodes limit := by
  rcases hInv with ⟨hPos, hN, hL, hR⟩
  refine ⟨hPos, hN, hL, ?_⟩
  cases hAid : a.allocId with
  | none => rw [hAid] at hR; exact False.elim hR
  | some aid =>
    dsimp only
    rw [hAid] at hR
    dsimp only at hR
    rw [tapeOnlyAfterStop_preserves_arenaFind hDisj hFrame hAid]
    exact hR

theorem tapeOnlyAfterStop_preserves_readU16At {allocs allocs' : List Allocation}
    {a v : PtrVal} {stop off : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hFrame : TapeOnlyAfterStop allocs allocs' v stop) :
    readU16At allocs' a off = readU16At allocs a off := by
  unfold readU16At
  cases hAid : a.allocId with
  | none => rfl
  | some aid => dsimp only; rw [tapeOnlyAfterStop_preserves_arenaFind hDisj hFrame hAid]

theorem tapeOnlyAfterStop_preserves_readU32At_arena {allocs allocs' : List Allocation}
    {a v : PtrVal} {stop off : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hFrame : TapeOnlyAfterStop allocs allocs' v stop) :
    readU32At allocs' a off = readU32At allocs a off := by
  unfold readU32At
  cases hAid : a.allocId with
  | none => rfl
  | some aid => dsimp only; rw [tapeOnlyAfterStop_preserves_arenaFind hDisj hFrame hAid]

theorem tapeOnlyAfterStop_preserves_DoublyLinkedSide {allocs allocs' : List Allocation}
    {a v : PtrVal} {stop side : Nat} {L : List Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hFrame : TapeOnlyAfterStop allocs allocs' v stop)
    (hDL : DoublyLinkedSide allocs a side L) :
    DoublyLinkedSide allocs' a side L := by
  intro i u hAt
  rcases hDL i u hAt with ⟨h0, h1⟩
  unfold arenaReadLink at h0 h1 ⊢
  rw [tapeOnlyAfterStop_preserves_readU16At hDisj hFrame,
      tapeOnlyAfterStop_preserves_readU16At hDisj hFrame]
  exact ⟨h0, h1⟩

theorem tapeOnlyAfterStop_preserves_sumWidth {allocs allocs' : List Allocation}
    {a v : PtrVal} {stop x y aw bw : Nat} {L : List Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hFrame : TapeOnlyAfterStop allocs allocs' v stop) :
    sumWidth allocs' a x y aw bw L = sumWidth allocs a x y aw bw L := by
  induction L with
  | nil => rfl
  | cons u us ih =>
    unfold sumWidth logWidth arenaReadWidth
    rw [tapeOnlyAfterStop_preserves_readU32At_arena hDisj hFrame, ih]

theorem tapeOnlyAfterStop_preserves_ElimListsInv {allocs allocs' : List Allocation}
    {a v : PtrVal} {nodes x y aw bw m left stop : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hFrame : TapeOnlyAfterStop allocs allocs' v stop)
    (hEL : ElimListsInv allocs a nodes x y aw bw m left) :
    ElimListsInv allocs' a nodes x y aw bw m left := by
  rcases hEL with ⟨P0, Q0, P1, Q1, hND0, hND1, hSame, hRange, hPos, hT0, hT1,
    hDL0, hDL1, hSP0, hSQ0, hSP1, hSQ1, hEqW⟩
  refine ⟨P0, Q0, P1, Q1, hND0, hND1, hSame, hRange, ?_, hT0, hT1,
    tapeOnlyAfterStop_preserves_DoublyLinkedSide hDisj hFrame hDL0,
    tapeOnlyAfterStop_preserves_DoublyLinkedSide hDisj hFrame hDL1, ?_, ?_, ?_, ?_, hEqW⟩
  · intro u hu
    have hP := hPos u hu
    unfold logWidth arenaReadWidth at hP ⊢
    rw [tapeOnlyAfterStop_preserves_readU32At_arena hDisj hFrame]
    exact hP
  · rw [tapeOnlyAfterStop_preserves_sumWidth hDisj hFrame]; exact hSP0
  · rw [tapeOnlyAfterStop_preserves_sumWidth hDisj hFrame]; exact hSQ0
  · rw [tapeOnlyAfterStop_preserves_sumWidth hDisj hFrame]; exact hSP1
  · rw [tapeOnlyAfterStop_preserves_sumWidth hDisj hFrame]; exact hSQ1

theorem tapeOnlyAfterStop_preserves_ArenaWordsValid {allocs allocs' : List Allocation}
    {a v : PtrVal} {nodes len limit stop stop' : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hInv : TapeInv ⟨allocs⟩ v len limit stop)
    (hInv' : TapeInv ⟨allocs'⟩ v len limit stop')
    (hLe : stop ≤ stop')
    (hFrame : TapeOnlyAfterStop allocs allocs' v stop)
    (hAW : ArenaWordsValid allocs a v nodes limit stop) :
    ArenaWordsValid allocs' a v nodes limit stop' := by
  intro id hId
  unfold arenaReadWord
  rw [tapeOnlyAfterStop_preserves_readU32At_arena hDisj hFrame]
  exact tapeOnlyAfterStop_preserves_WordInTape hInv hInv' hLe hFrame (hAW id hId)

theorem arenaLinkUpdated_preserves_TapeInv {allocs allocs' : List Allocation}
    {a v : PtrVal} {id side high val len limit stop : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hUp : ArenaLinkUpdated allocs allocs' a id side high val)
    (hInv : TapeInv ⟨allocs⟩ v len limit stop) :
    TapeInv ⟨allocs'⟩ v len limit stop := by
  rcases hUp with ⟨hOther, _, _⟩
  rcases hInv with ⟨hL, hS, hLen, hR⟩
  refine ⟨hL, hS, hLen, ?_⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hR; exact False.elim hR
  | some aid =>
    dsimp only
    rw [hAid] at hR; dsimp only at hR
    rw [hOther aid (by rw [← hAid]; exact Ne.symm hDisj)]
    exact hR

theorem arenaLinkUpdated_preserves_WordInTape {allocs allocs' : List Allocation}
    {a v : PtrVal} {id side high val limit stop w : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hUp : ArenaLinkUpdated allocs allocs' a id side high val)
    (hW : WordInTape allocs v limit stop w) :
    WordInTape allocs' v limit stop w := by
  rcases hUp with ⟨hOther, _, _⟩
  have hRd : ∀ off, readU32At allocs' v off = readU32At allocs v off := by
    intro off; unfold readU32At
    cases hAid : v.allocId with
    | none => rfl
    | some aid => dsimp only; rw [hOther aid (by rw [← hAid]; exact Ne.symm hDisj)]
  rcases hW with h0 | ⟨hp, hI, hC⟩
  · exact Or.inl h0
  · refine Or.inr ⟨hp, hI, fun hGe => ?_⟩
    rw [hRd]; exact hC hGe

theorem arenaLinkUpdated_preserves_ArenaWordsValid {allocs allocs' : List Allocation}
    {a v : PtrVal} {id side high val nodes limit stop : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hUp : ArenaLinkUpdated allocs allocs' a id side high val)
    (hAW : ArenaWordsValid allocs a v nodes limit stop) :
    ArenaWordsValid allocs' a v nodes limit stop := by
  intro i hi
  rcases hUp with ⟨hOther, hL, hU⟩
  rw [(hU i).2]
  exact arenaLinkUpdated_preserves_WordInTape hDisj ⟨hOther, hL, hU⟩ (hAW i hi)

theorem arenaU32Updated_preserves_TapeInv {allocs allocs' : List Allocation}
    {a v : PtrVal} {id lane val len limit stop : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hUp : ArenaU32Updated allocs allocs' a id lane val)
    (hInv : TapeInv ⟨allocs⟩ v len limit stop) :
    TapeInv ⟨allocs'⟩ v len limit stop := by
  rcases hUp with ⟨hOther, _, _⟩
  rcases hInv with ⟨hL, hS, hLen, hR⟩
  refine ⟨hL, hS, hLen, ?_⟩
  cases hAid : v.allocId with
  | none => rw [hAid] at hR; exact False.elim hR
  | some aid =>
    dsimp only
    rw [hAid] at hR; dsimp only at hR
    rw [hOther aid (by rw [← hAid]; exact Ne.symm hDisj)]
    exact hR

theorem arenaU32Updated_preserves_WordInTape {allocs allocs' : List Allocation}
    {a v : PtrVal} {id lane val limit stop w : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hUp : ArenaU32Updated allocs allocs' a id lane val)
    (hW : WordInTape allocs v limit stop w) :
    WordInTape allocs' v limit stop w := by
  rcases hUp with ⟨hOther, _, _⟩
  have hRd : ∀ off, readU32At allocs' v off = readU32At allocs v off := by
    intro off; unfold readU32At
    cases hAid : v.allocId with
    | none => rfl
    | some aid => dsimp only; rw [hOther aid (by rw [← hAid]; exact Ne.symm hDisj)]
  rcases hW with h0 | ⟨hp, hI, hC⟩
  · exact Or.inl h0
  · refine Or.inr ⟨hp, hI, fun hGe => ?_⟩
    rw [hRd]; exact hC hGe

theorem arenaU32Updated_width_preserves_ArenaWordsValid {allocs allocs' : List Allocation}
    {a v : PtrVal} {id val nodes limit stop : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hUp : ArenaU32Updated allocs allocs' a id 2 val)
    (hAW : ArenaWordsValid allocs a v nodes limit stop) :
    ArenaWordsValid allocs' a v nodes limit stop := by
  intro i hi
  have hW : arenaReadWord allocs' a i = arenaReadWord allocs a i := by
    rcases hUp with ⟨_, _, hU⟩
    have h := hU i 3 (Or.inr rfl)
    have hNe : ¬(i = id ∧ (3 : Nat) = 2) := by omega
    rw [ite_eq_right hNe] at h
    exact h
  rw [hW]
  exact arenaU32Updated_preserves_WordInTape hDisj hUp (hAW i hi)

theorem arenaU32Updated_word_preserves_ArenaWordsValid {allocs allocs' : List Allocation}
    {a v : PtrVal} {id val nodes limit stop : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hUp : ArenaU32Updated allocs allocs' a id 3 val)
    (hVal : WordInTape allocs v limit stop val)
    (hAW : ArenaWordsValid allocs a v nodes limit stop) :
    ArenaWordsValid allocs' a v nodes limit stop := by
  intro i hi
  have h : arenaReadWord allocs' a i =
      if i = id ∧ (3 : Nat) = 3 then val else arenaReadWord allocs a i := by
    rcases hUp with ⟨_, _, hU⟩
    exact hU i 3 (Or.inr rfl)
  rw [h]
  cases Nat.decEq i id with
  | isTrue hEq =>
    rw [ite_eq_left ⟨hEq, rfl⟩]
    exact arenaU32Updated_preserves_WordInTape hDisj hUp hVal
  | isFalse hNe =>
    rw [ite_eq_right (fun hc => hNe hc.1)]
    exact arenaU32Updated_preserves_WordInTape hDisj hUp (hAW i hi)

/-- Exact arithmetic for packed flat tape words `((hdr << k) | p)` when `p < 2^k`. -/
theorem nat_or_mul_pow2 (k hdr p : Nat) (hP : p < 2 ^ k) :
    (hdr * 2 ^ k) ||| p = hdr * 2 ^ k + p := by
  have hEq : hdr * 2 ^ k = hdr <<< k := (Nat.shiftLeft_eq hdr k).symm
  rw [hEq]
  apply Nat.eq_of_testBit_eq
  intro i
  rw [Nat.testBit_or, Nat.testBit_shiftLeft, Nat.shiftLeft_eq]
  cases Nat.decLt i k with
  | isTrue hLt =>
    have hGe : ¬(k ≤ i) := by omega
    simp only [decide_eq_false hGe, Bool.false_and, Bool.false_or]
    have hSub : k = i + (k - i) := by omega
    have hPow : 2 ^ k = 2 ^ i * 2 ^ (k - i) := by rw [← Nat.pow_add, ← hSub]
    unfold Nat.testBit
    rw [Nat.shiftRight_eq_div_pow, Nat.shiftRight_eq_div_pow, Nat.add_comm (hdr * 2 ^ k) p]
    have hDiv : (p + hdr * 2 ^ k) / 2 ^ i = p / 2 ^ i + hdr * 2 ^ (k - i) := by
      rw [hPow, ← Nat.mul_assoc, Nat.mul_comm hdr (2 ^ i), Nat.mul_assoc,
          Nat.add_mul_div_left _ _ (Nat.two_pow_pos i)]
    rw [hDiv]
    have hSub1 : k - i = (k - i - 1) + 1 := by omega
    have hEven : (hdr * 2 ^ (k - i)) % 2 = 0 := by
      rw [hSub1, Nat.pow_succ, ← Nat.mul_assoc, Nat.mul_mod_left]
    have hModEq : (p / 2 ^ i + hdr * 2 ^ (k - i)) % 2 = (p / 2 ^ i) % 2 := by
      rw [Nat.add_mod, hEven, Nat.add_zero, Nat.mod_mod]
    have hAnd : (p / 2 ^ i + hdr * 2 ^ (k - i)) &&& 1 = (p / 2 ^ i) &&& 1 := by
      rw [Nat.and_one_is_mod, Nat.and_one_is_mod, hModEq]
    change ((1 &&& (p / 2 ^ i)) != 0) = ((1 &&& (p / 2 ^ i + hdr * 2 ^ (k - i))) != 0)
    rw [Nat.and_comm 1 (p / 2 ^ i), Nat.and_comm 1 (p / 2 ^ i + hdr * 2 ^ (k - i)), hAnd]
  | isFalse hNotLt =>
    have hGe : k ≤ i := by omega
    simp only [decide_eq_true hGe, Bool.true_and]
    have hP0 : p.testBit i = false := by
      unfold Nat.testBit
      rw [Nat.shiftRight_eq_div_pow]
      have hLtPow : p < 2 ^ i := Nat.lt_of_lt_of_le hP (Nat.pow_le_pow_right (by omega) hGe)
      rw [Nat.div_eq_of_lt hLtPow]; rfl
    rw [hP0, Bool.or_false]
    unfold Nat.testBit
    rw [Nat.shiftRight_eq_div_pow, Nat.shiftRight_eq_div_pow]
    have hSub : i = k + (i - k) := by omega
    have hPow : 2 ^ i = 2 ^ k * 2 ^ (i - k) := by rw [← Nat.pow_add, ← hSub]
    have hDiv1 : (hdr * 2 ^ k + p) / 2 ^ i = hdr / 2 ^ (i - k) := by
      rw [hPow, ← Nat.div_div_eq_div_mul, Nat.mul_comm hdr (2 ^ k),
          Nat.mul_add_div (Nat.two_pow_pos k), Nat.div_eq_of_lt hP, Nat.add_zero]
    rw [hDiv1]

theorem nat_or_mul_flatSpace {hdr p : Nat} (hP : p < flatSpace) :
    (hdr * flatSpace) ||| p = hdr * flatSpace + p :=
  nat_or_mul_pow2 19 hdr p hP

theorem packed_word_div_mod {hdr p : Nat} (hP : p < flatSpace) :
    Nat.mod ((hdr * flatSpace) ||| p) flatSpace = p ∧
    Nat.div ((hdr * flatSpace) ||| p) flatSpace = hdr := by
  rw [nat_or_mul_flatSpace hP]
  constructor
  · change (hdr * flatSpace + p) % flatSpace = p
    rw [Nat.mul_add_mod_self_right, Nat.mod_eq_of_lt hP]
  · change (hdr * flatSpace + p) / flatSpace = hdr
    rw [Nat.mul_comm hdr flatSpace, Nat.mul_add_div (by decide : 0 < flatSpace),
        Nat.div_eq_of_lt hP, Nat.add_zero]

theorem wordInTape_of_pack_inline {allocs : List Allocation} {v : PtrVal}
    {limit stop hdr p : Nat}
    (hPLt : p < flatSpace) (hPLim : p ≤ limit)
    (hHdr : hdr < flatEsc) (hEnd : p + hdr ≤ stop) :
    WordInTape allocs v limit stop ((hdr * flatSpace) ||| p) := by
  have ⟨hMod, hDiv⟩ := packed_word_div_mod (hdr := hdr) hPLt
  refine Or.inr ⟨by rw [hMod]; exact hPLim, fun _ => by rw [hMod, hDiv]; exact hEnd,
    fun hGe => by rw [hDiv] at hGe; omega⟩

theorem wordInTape_of_pack_cold {allocs : List Allocation} {v : PtrVal}
    {limit stop p mn : Nat}
    (hPLt : p < flatSpace) (hPLim : p ≤ limit)
    (h4 : 4 ≤ p) (hRd : readU32At allocs v (p - 4) = mn)
    (hEnd : p + mn ≤ stop) :
    WordInTape allocs v limit stop ((flatEsc * flatSpace) ||| p) := by
  have ⟨hMod, hDiv⟩ := packed_word_div_mod (hdr := flatEsc) hPLt
  refine Or.inr ⟨by rw [hMod]; exact hPLim,
    fun hLt => by rw [hDiv] at hLt; omega,
    fun _ => by rw [hMod, hRd]; exact ⟨h4, hEnd⟩⟩

/-! # Section 3: Pure List & `ElimListsInv` Preservation Lemmas (Plan A)

Proves:
1. `elimLists_step_bounds`: whenever `left > 0`, `0 < min(aw, bw) ≤ left`, proving
   `step_out_of_range()` unreachable at every loop iteration.
2. Reusable `DoublyLinkedSide` framing and update lemmas (`pop_tail`, `insert_after`, `replace`).
3. The four branch preservation theorems (`same_node`, `aw_lt_bw`, `aw_gt_bw`, `aw_eq_bw`). -/

theorem getElem?_lt_length {α : Type} {L : List α} {i : Nat} {u : α}
    (h : Trusted.MirSemantics.getElem? L i = some u) : i < L.length := by
  induction L generalizing i with
  | nil => cases i <;> cases h
  | cons x xs ih =>
    cases i with
    | zero => exact Nat.zero_lt_succ _
    | succ k => exact Nat.succ_lt_succ (ih h)

theorem getElem?_eq_none_of_ge {α : Type} {L : List α} {i : Nat}
    (h : L.length ≤ i) : Trusted.MirSemantics.getElem? L i = none := by
  induction L generalizing i with
  | nil => cases i <;> rfl
  | cons x xs ih =>
    cases i with
    | zero => simp at h
    | succ k => exact ih (Nat.le_of_succ_le_succ h)

theorem getElem?_eq_some_of_lt {α : Type} {L : List α} {i : Nat}
    (h : i < L.length) : ∃ u, Trusted.MirSemantics.getElem? L i = some u := by
  induction L generalizing i with
  | nil => cases h
  | cons x xs ih =>
    cases i with
    | zero => exact ⟨x, rfl⟩
    | succ k => exact ih (Nat.lt_of_succ_lt_succ h)

theorem getElem?_mem {α : Type} {L : List α} {i : Nat} {u : α}
    (h : Trusted.MirSemantics.getElem? L i = some u) : u ∈ L := by
  induction L generalizing i with
  | nil => cases i <;> cases h
  | cons x xs ih =>
    cases i with
    | zero =>
      have e : x = u := Option.some.inj h
      subst e; exact List.mem_cons_self
    | succ k => exact List.mem_cons_of_mem x (ih h)

theorem mem_exists_getElem? {α : Type} {L : List α} {u : α} (h : u ∈ L) :
    ∃ i, Trusted.MirSemantics.getElem? L i = some u := by
  induction L with
  | nil => cases h
  | cons x xs ih =>
    cases h with
    | head => exact ⟨0, rfl⟩
    | tail _ hIn =>
      rcases ih hIn with ⟨k, hk⟩
      exact ⟨k + 1, hk⟩

theorem getElem?_append_left {α : Type} {A B : List α} {i : Nat}
    (h : i < A.length) :
    Trusted.MirSemantics.getElem? (A ++ B) i = Trusted.MirSemantics.getElem? A i := by
  induction A generalizing i with
  | nil => cases h
  | cons x xs ih =>
    cases i with
    | zero => rfl
    | succ k => exact ih (Nat.lt_of_succ_lt_succ h)

theorem getElem?_append_right {α : Type} {A B : List α} {i : Nat}
    (h : A.length ≤ i) :
    Trusted.MirSemantics.getElem? (A ++ B) i = Trusted.MirSemantics.getElem? B (i - A.length) := by
  induction A generalizing i with
  | nil => simp [Nat.sub_zero]
  | cons x xs ih =>
    cases i with
    | zero => simp at h
    | succ k =>
      change Trusted.MirSemantics.getElem? (xs ++ B) k =
        Trusted.MirSemantics.getElem? B ((k + 1) - (xs.length + 1))
      rw [Nat.succ_sub_succ]
      exact ih (Nat.le_of_succ_le_succ h)

theorem exists_snoc_of_ne_nil {α : Type} {L : List α} (h : L ≠ []) :
    ∃ L' t, L = L' ++ [t] := by
  induction L with
  | nil => exact False.elim (h rfl)
  | cons x xs ih =>
    cases xs with
    | nil => exact ⟨[], x, rfl⟩
    | cons y ys =>
      rcases ih (by intro hc; cases hc) with ⟨L', t, hEq⟩
      exact ⟨x :: L', t, by rw [hEq]; rfl⟩

theorem listTail_nil : listTail [] = 0 := rfl

theorem listTail_append_singleton (L : List Nat) (t : Nat) :
    listTail (L ++ [t]) = t := by
  unfold listTail
  cases hEq : L ++ [t] with
  | nil =>
    have hLen := congrArg List.length hEq
    simp at hLen
  | cons a as =>
    dsimp only
    rw [← hEq]
    have hLen : (L ++ [t]).length - 1 = L.length := by simp
    rw [hLen, getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl

theorem listTail_append_of_ne_nil {A B : List Nat} (hB : B ≠ []) :
    listTail (A ++ B) = listTail B := by
  rcases exists_snoc_of_ne_nil hB with ⟨B', t, rfl⟩
  rw [← List.append_assoc, listTail_append_singleton, listTail_append_singleton]

theorem listTail_zero_iff {L : List Nat} (hPos : ∀ u, u ∈ L → 1 ≤ u) :
    listTail L = 0 ↔ L = [] := by
  constructor
  · intro h0
    cases L with
    | nil => rfl
    | cons x xs =>
      rcases exists_snoc_of_ne_nil (L := x :: xs) (by intro hc; cases hc) with ⟨L', t, hEq⟩
      rw [hEq, listTail_append_singleton] at h0
      have hIn : t ∈ x :: xs := by rw [hEq]; exact List.mem_append_right _ List.mem_cons_self
      have := hPos t hIn
      omega
  · intro h; rw [h]; rfl

theorem listTail_mem_of_ne_nil {L : List Nat} (h : L ≠ []) : listTail L ∈ L := by
  rcases exists_snoc_of_ne_nil h with ⟨L', t, rfl⟩
  rw [listTail_append_singleton]
  exact List.mem_append_right _ List.mem_cons_self

theorem listNoDup_append_disj {A B : List Nat} (h : listNoDup (A ++ B)) :
    ∀ u, u ∈ A → u ∈ B → False := by
  intro u hA hB
  rcases mem_exists_getElem? hA with ⟨i, hi⟩
  rcases mem_exists_getElem? hB with ⟨j, hj⟩
  have hILt := getElem?_lt_length hi
  have hi' : Trusted.MirSemantics.getElem? (A ++ B) i = some u := by
    rw [getElem?_append_left hILt]; exact hi
  have hj' : Trusted.MirSemantics.getElem? (A ++ B) (A.length + j) = some u := by
    rw [getElem?_append_right (Nat.le_add_right _ _), Nat.add_sub_cancel_left]; exact hj
  have hEq := h i (A.length + j) u hi' hj'
  omega

theorem listNoDup_append_left {A B : List Nat} (h : listNoDup (A ++ B)) : listNoDup A := by
  intro i j u hi hj
  exact h i j u (by rw [getElem?_append_left (getElem?_lt_length hi)]; exact hi)
                (by rw [getElem?_append_left (getElem?_lt_length hj)]; exact hj)

theorem listNoDup_append_right {A B : List Nat} (h : listNoDup (A ++ B)) : listNoDup B := by
  intro i j u hi hj
  have h1 : Trusted.MirSemantics.getElem? (A ++ B) (A.length + i) = some u := by
    rw [getElem?_append_right (Nat.le_add_right _ _), Nat.add_sub_cancel_left]; exact hi
  have h2 : Trusted.MirSemantics.getElem? (A ++ B) (A.length + j) = some u := by
    rw [getElem?_append_right (Nat.le_add_right _ _), Nat.add_sub_cancel_left]; exact hj
  have hEq := h (A.length + i) (A.length + j) u h1 h2
  omega

theorem listNoDup_insert {A B : List Nat} {x : Nat}
    (hND : listNoDup (A ++ B)) (hNot : x ∉ A ++ B) :
    listNoDup (A ++ x :: B) := by
  intro i j u hi hj
  have hNotA : x ∉ A := fun hm => hNot (List.mem_append_left _ hm)
  have hNotB : x ∉ B := fun hm => hNot (List.mem_append_right _ hm)
  have hCase : ∀ k, Trusted.MirSemantics.getElem? (A ++ x :: B) k = some u →
      (k < A.length ∧ Trusted.MirSemantics.getElem? A k = some u) ∨
      (k = A.length ∧ u = x) ∨
      (A.length < k ∧ Trusted.MirSemantics.getElem? B (k - A.length - 1) = some u) := by
    intro k hk
    cases Nat.decLt k A.length with
    | isTrue hLt =>
      rw [getElem?_append_left hLt] at hk
      exact Or.inl ⟨hLt, hk⟩
    | isFalse hNotLt =>
      rw [getElem?_append_right (by omega)] at hk
      cases hSub : k - A.length with
      | zero =>
        rw [hSub] at hk
        exact Or.inr (Or.inl ⟨by omega, (Option.some.inj hk).symm⟩)
      | succ d =>
        rw [hSub] at hk
        exact Or.inr (Or.inr ⟨by omega, by
          change Trusted.MirSemantics.getElem? B ((d + 1) - 1) = some u
          rw [Nat.add_sub_cancel]; exact hk⟩)
  rcases hCase i hi with ⟨hiL, hiA⟩ | ⟨hiE, hux⟩ | ⟨hiG, hiB⟩
  · rcases hCase j hj with ⟨hjL, hjA⟩ | ⟨hjE, hux⟩ | ⟨hjG, hjB⟩
    · exact listNoDup_append_left hND i j u hiA hjA
    · subst hux; exact False.elim (hNotA (getElem?_mem hiA))
    · exact False.elim (listNoDup_append_disj hND u (getElem?_mem hiA) (getElem?_mem hjB))
  · subst hux
    rcases hCase j hj with ⟨_, hjA⟩ | ⟨hjE, _⟩ | ⟨_, hjB⟩
    · exact False.elim (hNotA (getElem?_mem hjA))
    · omega
    · exact False.elim (hNotB (getElem?_mem hjB))
  · rcases hCase j hj with ⟨_, hjA⟩ | ⟨_, hux⟩ | ⟨hjG, hjB⟩
    · exact False.elim (listNoDup_append_disj hND u (getElem?_mem hjA) (getElem?_mem hiB))
    · subst hux; exact False.elim (hNotB (getElem?_mem hiB))
    · have hEq := listNoDup_append_right hND (i - A.length - 1) (j - A.length - 1) u hiB hjB
      omega

theorem listNoDup_replace {A B : List Nat} {y x : Nat}
    (hND : listNoDup (A ++ y :: B)) (hNot : x ∉ A ++ y :: B) :
    listNoDup (A ++ x :: B) := by
  have hND' : listNoDup (A ++ B) := by
    have hA := listNoDup_append_left hND
    have hB : listNoDup B := by
      have hYB := listNoDup_append_right hND
      intro i j u hi hj
      have hEq := hYB (i + 1) (j + 1) u hi hj
      omega
    intro i j u hi hj
    cases Nat.decLt i A.length with
    | isTrue hiL =>
      rw [getElem?_append_left hiL] at hi
      cases Nat.decLt j A.length with
      | isTrue hjL =>
        rw [getElem?_append_left hjL] at hj
        exact hA i j u hi hj
      | isFalse hjG =>
        rw [getElem?_append_right (by omega)] at hj
        have hDisj := listNoDup_append_disj hND u (getElem?_mem hi)
          (List.mem_cons_of_mem y (getElem?_mem hj))
        exact False.elim hDisj
    | isFalse hiG =>
      rw [getElem?_append_right (by omega)] at hi
      cases Nat.decLt j A.length with
      | isTrue hjL =>
        rw [getElem?_append_left hjL] at hj
        have hDisj := listNoDup_append_disj hND u (getElem?_mem hj)
          (List.mem_cons_of_mem y (getElem?_mem hi))
        exact False.elim hDisj
      | isFalse hjG =>
        rw [getElem?_append_right (by omega)] at hj
        have hEq := hB (i - A.length) (j - A.length) u hi hj
        omega
  have hNot' : x ∉ A ++ B := by
    intro hm
    rcases List.mem_append.mp hm with hA | hB
    · exact hNot (List.mem_append_left _ hA)
    · exact hNot (List.mem_append_right _ (List.mem_cons_of_mem y hB))
  exact listNoDup_insert hND' hNot'

theorem split_at_elem {L : List Nat} {u : Nat} (hIn : u ∈ L) :
    ∃ A B, L = A ++ u :: B := by
  induction L with
  | nil => cases hIn
  | cons x xs ih =>
    cases hIn with
    | head => exact ⟨[], xs, rfl⟩
    | tail _ hIn' =>
      rcases ih hIn' with ⟨A, B, hEq⟩
      exact ⟨x :: A, B, by rw [hEq]; rfl⟩

theorem list_append_eq_of_len_eq {α : Type} {A B C D : List α}
    (hEq : A ++ B = C ++ D) (hLen : A.length = C.length) : A = C ∧ B = D := by
  induction A generalizing C with
  | nil =>
    cases C with
    | nil => exact ⟨rfl, hEq⟩
    | cons _ _ => simp at hLen
  | cons a as ih =>
    cases C with
    | nil => simp at hLen
    | cons c cs =>
      simp only [List.cons_append] at hEq
      have ⟨hAC, hRest⟩ := List.cons.inj hEq
      subst hAC
      have ⟨h1, h2⟩ := ih hRest (by simp at hLen; exact hLen)
      exact ⟨congrArg (List.cons a) h1, h2⟩

theorem sumWidth_append (allocs : List Allocation) (ptr : PtrVal) (x y aw bw : Nat)
    (A B : List Nat) :
    sumWidth allocs ptr x y aw bw (A ++ B) =
      sumWidth allocs ptr x y aw bw A + sumWidth allocs ptr x y aw bw B := by
  induction A with
  | nil => simp [sumWidth]
  | cons u us ih =>
    simp only [List.cons_append, sumWidth, ih, Nat.add_assoc]

theorem sumWidth_congr {a1 a2 : List Allocation} {ptr : PtrVal}
    {x1 y1 aw1 bw1 x2 y2 aw2 bw2 : Nat} {L : List Nat}
    (h : ∀ u, u ∈ L → logWidth a1 ptr x1 y1 aw1 bw1 u = logWidth a2 ptr x2 y2 aw2 bw2 u) :
    sumWidth a1 ptr x1 y1 aw1 bw1 L = sumWidth a2 ptr x2 y2 aw2 bw2 L := by
  induction L with
  | nil => rfl
  | cons u us ih =>
    simp only [sumWidth]
    rw [h u List.mem_cons_self, ih (fun v hv => h v (List.mem_cons_of_mem u hv))]

/-- **Plan A (`step_out_of_range()` unreachability theorem)**: whenever `left > 0` at a loop head
satisfying `ElimListsInv`, both active tails `x` and `y` are in `1..nodes` with strictly positive
widths `aw, bw` bounded by `left`, so `w = min(aw, bw)` satisfies `0 < w ∧ w ≤ left` and the
`w.wrapping_sub(1) >= left` panic guard never trips. -/
theorem elimLists_step_bounds {allocs : List Allocation} {a : PtrVal}
    {nodes x y aw bw m left : Nat}
    (hEL : ElimListsInv allocs a nodes x y aw bw m left)
    (hLeftPos : 0 < left) :
    1 ≤ x ∧ x < nodes ∧ 1 ≤ y ∧ y < nodes ∧
    0 < aw ∧ aw ≤ left ∧ 0 < bw ∧ bw ≤ left ∧
    (let w := if aw < bw then aw else bw; 0 < w ∧ w ≤ left ∧ w - 1 < left) := by
  rcases hEL with ⟨P0, Q0, P1, Q1, _, _, hSame, hRange, hPos, hT0, hT1, _, _, _, hSQ0, _, hSQ1, hEqW⟩
  have hQ0Ne : Q0 ≠ [] := by
    intro hNil; subst hNil; unfold sumWidth at hSQ0; omega
  have hQ1Ne : Q1 ≠ [] := by
    intro hNil; subst hNil; unfold sumWidth at hSQ1; omega
  rcases exists_snoc_of_ne_nil hQ0Ne with ⟨Q0', tx, hQ0Eq⟩
  rcases exists_snoc_of_ne_nil hQ1Ne with ⟨Q1', ty, hQ1Eq⟩
  have hTx : tx = x := by
    rw [hQ0Eq, ← List.append_assoc, listTail_append_singleton] at hT0; exact hT0
  have hTy : ty = y := by
    rw [hQ1Eq, ← List.append_assoc, listTail_append_singleton] at hT1; exact hT1
  subst tx; subst ty
  have hxIn : x ∈ P0 ++ Q0 := by
    rw [hQ0Eq]; exact List.mem_append_right _ (List.mem_append_right _ List.mem_cons_self)
  have hyIn : y ∈ P0 ++ Q0 := (hSame y).mpr (by
    rw [hQ1Eq]; exact List.mem_append_right _ (List.mem_append_right _ List.mem_cons_self))
  have ⟨hxLo, hxHi⟩ := hRange x hxIn
  have ⟨hyLo, hyHi⟩ := hRange y hyIn
  have hLogX : logWidth allocs a x y aw bw x = aw := by
    unfold logWidth
    rw [ite_eq_right (by omega : x ≠ 0), ite_eq_left rfl]
  have hLogY : logWidth allocs a x y aw bw y = bw := by
    unfold logWidth
    rw [ite_eq_right (by omega : y ≠ 0)]
    cases Nat.decEq y x with
    | isTrue hYX => rw [ite_eq_left hYX]; exact hEqW hYX.symm
    | isFalse hYX => rw [ite_eq_right hYX, ite_eq_left rfl]
  have hAwPos : 0 < aw := by rw [← hLogX]; exact hPos x hxIn
  have hBwPos : 0 < bw := by rw [← hLogY]; exact hPos y hyIn
  have hAwLe : aw ≤ left := by
    rw [hQ0Eq, sumWidth_append] at hSQ0
    unfold sumWidth at hSQ0
    rw [hLogX] at hSQ0
    omega
  have hBwLe : bw ≤ left := by
    rw [hQ1Eq, sumWidth_append] at hSQ1
    unfold sumWidth at hSQ1
    rw [hLogY] at hSQ1
    omega
  refine ⟨hxLo, hxHi, hyLo, hyHi, hAwPos, hAwLe, hBwPos, hBwLe, ?_⟩
  dsimp only
  cases Nat.decLt aw bw with
  | isTrue hLt => rw [ite_eq_left hLt]; omega
  | isFalse hGe => rw [ite_eq_right hGe]; omega

theorem ArenaLinkUpdated.link {a0 a1 : List Allocation} {ptr : PtrVal}
    {id side high val : Nat} (h : ArenaLinkUpdated a0 a1 ptr id side high val)
    (id' side' high' : Nat) (hs : side' < 2) (hh : high' < 2) :
    arenaReadLink a1 ptr id' side' high' =
      if id' = id ∧ side' = side ∧ high' = high then val
      else arenaReadLink a0 ptr id' side' high' := by
  rcases h with ⟨_, hL, _⟩; exact hL id' side' high' hs hh

theorem ArenaLinkUpdated.width {a0 a1 : List Allocation} {ptr : PtrVal}
    {id side high val : Nat} (h : ArenaLinkUpdated a0 a1 ptr id side high val) (u : Nat) :
    arenaReadWidth a1 ptr u = arenaReadWidth a0 ptr u := by
  rcases h with ⟨_, _, hU⟩; exact (hU u).1

theorem ArenaU32Updated.link {a0 a1 : List Allocation} {ptr : PtrVal}
    {id lane val : Nat} (h : ArenaU32Updated a0 a1 ptr id lane val)
    (id' side' high' : Nat) (hs : side' < 2) (hh : high' < 2) :
    arenaReadLink a1 ptr id' side' high' = arenaReadLink a0 ptr id' side' high' := by
  rcases h with ⟨_, hL, _⟩; exact hL id' side' high' hs hh

theorem ArenaU32Updated.lane {a0 a1 : List Allocation} {ptr : PtrVal}
    {id lane val : Nat} (h : ArenaU32Updated a0 a1 ptr id lane val)
    (id' lane' : Nat) (hl : lane' = 2 ∨ lane' = 3) :
    readU32At a1 ptr (16 * id' + 4 * lane') =
      if id' = id ∧ lane' = lane then val
      else readU32At a0 ptr (16 * id' + 4 * lane') := by
  rcases h with ⟨_, _, hU⟩; exact hU id' lane' hl

theorem doublyLinked_frame_link_other_side {a0 a1 : List Allocation} {ptr : PtrVal}
    {id side side' high val : Nat} {L : List Nat}
    (hSide : side < 2) (hNe : side ≠ side')
    (hUp : ArenaLinkUpdated a0 a1 ptr id side' high val)
    (hDL : DoublyLinkedSide a0 ptr side L) :
    DoublyLinkedSide a1 ptr side L := by
  intro i u hAt
  rcases hDL i u hAt with ⟨h0, h1⟩
  have hL0 := ArenaLinkUpdated.link hUp u side 0 hSide (by omega)
  have hL1 := ArenaLinkUpdated.link hUp u side 1 hSide (by omega)
  rw [ite_eq_right (fun hc => hNe hc.2.1)] at hL0 hL1
  rw [hL0, hL1]
  exact ⟨h0, h1⟩

theorem doublyLinked_frame_u32 {a0 a1 : List Allocation} {ptr : PtrVal}
    {id lane val side : Nat} {L : List Nat}
    (hSide : side < 2)
    (hUp : ArenaU32Updated a0 a1 ptr id lane val)
    (hDL : DoublyLinkedSide a0 ptr side L) :
    DoublyLinkedSide a1 ptr side L := by
  intro i u hAt
  rcases hDL i u hAt with ⟨h0, h1⟩
  rw [ArenaU32Updated.link hUp u side 0 hSide (by omega), ArenaU32Updated.link hUp u side 1 hSide (by omega)]
  exact ⟨h0, h1⟩

theorem doublyLinked_tail_links {allocs : List Allocation} {ptr : PtrVal}
    {side t : Nat} {L' : List Nat}
    (hDL : DoublyLinkedSide allocs ptr side (L' ++ [t])) :
    arenaReadLink allocs ptr t side 0 = listTail L' ∧
    arenaReadLink allocs ptr t side 1 = 0 := by
  have hAt : Trusted.MirSemantics.getElem? (L' ++ [t]) L'.length = some t := by
    rw [getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
  rcases hDL L'.length t hAt with ⟨h0, h1⟩
  have hNext0 : arenaReadLink allocs ptr t side 1 = 0 := by
    rw [h1, getElem?_eq_none_of_ge (by simp)]
  refine ⟨?_, hNext0⟩
  rw [h0]
  cases hL : L' with
  | nil => rfl
  | cons a as =>
    have hLen : (a :: as).length = as.length + 1 := rfl
    rw [hLen]
    dsimp only
    rw [getElem?_append_left (by simp)]
    unfold listTail
    simp only [List.length_cons, Nat.add_sub_cancel]

theorem doublyLinked_pop_tail {a0 a1 : List Allocation} {ptr : PtrVal}
    {side t : Nat} {L' : List Nat}
    (hSide : side < 2)
    (hND : listNoDup (L' ++ [t]))
    (_hPos : ∀ u, u ∈ L' → 1 ≤ u)
    (hDL : DoublyLinkedSide a0 ptr side (L' ++ [t]))
    (hUp : ArenaLinkUpdated a0 a1 ptr (listTail L') side 1 0) :
    DoublyLinkedSide a1 ptr side L' := by
  intro i u hAt
  have hILt := getElem?_lt_length hAt
  have hAtFull : Trusted.MirSemantics.getElem? (L' ++ [t]) i = some u := by
    rw [getElem?_append_left hILt]; exact hAt
  rcases hDL i u hAtFull with ⟨h0, h1⟩
  have hU0 : arenaReadLink a1 ptr u side 0 = arenaReadLink a0 ptr u side 0 := by
    have h := ArenaLinkUpdated.link hUp u side 0 hSide (by omega)
    rw [ite_eq_right (by omega)] at h
    exact h
  rw [hU0, h0]
  constructor
  · cases i with
    | zero => rfl
    | succ k => dsimp only; rw [getElem?_append_left (by omega)]
  · have hU1 := ArenaLinkUpdated.link hUp u side 1 hSide (by omega)
    rw [hU1]
    cases Nat.decEq (i + 1) L'.length with
    | isTrue hLast =>
      have hTailEq : listTail L' = u := by
        unfold listTail
        cases hL : L' with
        | nil => rw [hL] at hILt; cases hILt
        | cons a as =>
          rw [hL] at hAt hLast
          have hIdx : (a :: as).length - 1 = i := by omega
          rw [hIdx, hAt]
      rw [ite_eq_left ⟨hTailEq.symm, rfl, rfl⟩]
      rw [getElem?_eq_none_of_ge (by omega)]
    | isFalse hNotLast =>
      have hILt' : i + 1 < L'.length := by omega
      have hUNe : u ≠ listTail L' := by
        intro hEq
        have hLNe : L' ≠ [] := by intro hN; rw [hN] at hILt; cases hILt
        rcases exists_snoc_of_ne_nil hLNe with ⟨L'', p, hLEq⟩
        rw [hLEq, listTail_append_singleton] at hEq
        subst hEq
        have hAtP : Trusted.MirSemantics.getElem? L' (L'.length - 1) = some u := by
          rw [hLEq]
          have hLen : (L'' ++ [u]).length - 1 = L''.length := by simp
          rw [hLen, getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
        have hIdxEq := listNoDup_append_left hND i (L'.length - 1) u hAt hAtP
        omega
      rw [ite_eq_right (fun hc => hUNe hc.1), h1, getElem?_append_left hILt']

def listHead0 : List Nat → Nat
  | [] => 0
  | b :: _ => b

theorem doublyLinked_elem_links {allocs : List Allocation} {ptr : PtrVal}
    {side y : Nat} {A B : List Nat}
    (hDL : DoublyLinkedSide allocs ptr side (A ++ y :: B)) :
    arenaReadLink allocs ptr y side 0 = listTail A ∧
    arenaReadLink allocs ptr y side 1 = listHead0 B := by
  have hAt : Trusted.MirSemantics.getElem? (A ++ y :: B) A.length = some y := by
    rw [getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
  rcases hDL A.length y hAt with ⟨h0, h1⟩
  constructor
  · rw [h0]
    cases hA : A with
    | nil => rfl
    | cons a as =>
      have hLen : (a :: as).length = as.length + 1 := rfl
      rw [hLen]; dsimp only
      rw [getElem?_append_left (by simp)]
      unfold listTail
      simp only [List.length_cons, Nat.add_sub_cancel]
  · rw [h1, getElem?_append_right (Nat.le_succ _)]
    have hSub : A.length + 1 - A.length = 1 := by omega
    rw [hSub]
    cases B with
    | nil => rfl
    | cons b bs => rfl

/-- Inserting fresh node `x` immediately after `y` in `A ++ y :: B` on `side` preserves
`DoublyLinkedSide` for `A ++ y :: x :: B` (handles both `step_aw_lt_bw` and `step_aw_gt_bw`). -/
theorem doublyLinked_insert_after {a0 a1 a2 a3 a4 : List Allocation} {ptr : PtrVal}
    {side x y : Nat} {A B : List Nat}
    (hSide : side < 2)
    (hND : listNoDup (A ++ y :: B))
    (hXNot : x ∉ A ++ y :: B)
    (hPos : ∀ u, u ∈ A ++ y :: B → 1 ≤ u)
    (hDL : DoublyLinkedSide a0 ptr side (A ++ y :: B))
    (hW1 : ArenaLinkUpdated a0 a1 ptr x side 0 y)
    (hW2 : ArenaLinkUpdated a1 a2 ptr x side 1 (listHead0 B))
    (hW3 : ArenaLinkUpdated a2 a3 ptr y side 1 x)
    (hW4 : (B = [] ∧ a4 = a3) ∨ (∃ b bs, B = b :: bs ∧ ArenaLinkUpdated a3 a4 ptr b side 0 x)) :
    DoublyLinkedSide a4 ptr side (A ++ y :: x :: B) := by
  have hYNeX : y ≠ x := fun h => hXNot (by rw [← h]; exact List.mem_append_right _ List.mem_cons_self)
  have hNotA : x ∉ A := fun h => hXNot (List.mem_append_left _ h)
  have hNotB : x ∉ B := fun h => hXNot (List.mem_append_right _ (List.mem_cons_of_mem y h))
  have hYNotA : y ∉ A := fun h => listNoDup_append_disj hND y h List.mem_cons_self
  have hYNotB : y ∉ B := by
    intro hB
    have hYB := listNoDup_append_right hND
    rcases mem_exists_getElem? hB with ⟨k, hk⟩
    have hEq := hYB 0 (k + 1) y rfl hk
    omega
  have hRd4 : ∀ u hi, hi < 2 →
      arenaReadLink a4 ptr u side hi =
        match B with
        | [] => arenaReadLink a3 ptr u side hi
        | b :: _ => if u = b ∧ hi = 0 then x else arenaReadLink a3 ptr u side hi := by
    intro u hi hHi
    rcases hW4 with ⟨rfl, rfl⟩ | ⟨b, bs, rfl, hUp⟩
    · rfl
    · dsimp only
      have h := ArenaLinkUpdated.link hUp u side hi hSide hHi
      rw [h]
      cases Nat.decEq u b with
      | isTrue hEq =>
        cases Nat.decEq hi 0 with
        | isTrue h0 => rw [ite_eq_left ⟨hEq, rfl, h0⟩, ite_eq_left ⟨hEq, h0⟩]
        | isFalse h0 => rw [ite_eq_right (fun hc => h0 hc.2.2), ite_eq_right (fun hc => h0 hc.2)]
      | isFalse hNe =>
        rw [ite_eq_right (fun hc => hNe hc.1), ite_eq_right (fun hc => hNe hc.1)]
  have hRd3 : ∀ u hi, hi < 2 →
      arenaReadLink a3 ptr u side hi =
        if u = y ∧ hi = 1 then x
        else if u = x ∧ hi = 1 then (listHead0 B)
        else if u = x ∧ hi = 0 then y
        else arenaReadLink a0 ptr u side hi := by
    intro u hi hHi
    have h3 := ArenaLinkUpdated.link hW3 u side hi hSide hHi
    have h2 := ArenaLinkUpdated.link hW2 u side hi hSide hHi
    have h1 := ArenaLinkUpdated.link hW1 u side hi hSide hHi
    rw [h3]
    cases Nat.decEq u y with
    | isTrue hUY =>
      cases Nat.decEq hi 1 with
      | isTrue h1i => rw [ite_eq_left ⟨hUY, rfl, h1i⟩, ite_eq_left ⟨hUY, h1i⟩]
      | isFalse h1i =>
        rw [ite_eq_right (fun hc => h1i hc.2.2), ite_eq_right (fun hc => h1i hc.2), h2]
        rw [ite_eq_right (fun hc => hYNeX (hUY ▸ hc.1)), ite_eq_right (fun hc => hYNeX (hUY ▸ hc.1)), h1]
        rw [ite_eq_right (fun hc => hYNeX (hUY ▸ hc.1)), ite_eq_right (fun hc => hYNeX (hUY ▸ hc.1))]
    | isFalse hUY =>
      rw [ite_eq_right (fun hc => hUY hc.1), ite_eq_right (fun hc => hUY hc.1), h2]
      cases Nat.decEq u x with
      | isTrue hUX =>
        cases Nat.decEq hi 1 with
        | isTrue h1i => rw [ite_eq_left ⟨hUX, rfl, h1i⟩, ite_eq_left ⟨hUX, h1i⟩]
        | isFalse h1i =>
          rw [ite_eq_right (fun hc => h1i hc.2.2), ite_eq_right (fun hc => h1i hc.2), h1]
          cases Nat.decEq hi 0 with
          | isTrue h0i => rw [ite_eq_left ⟨hUX, rfl, h0i⟩, ite_eq_left ⟨hUX, h0i⟩]
          | isFalse h0i => rw [ite_eq_right (fun hc => h0i hc.2.2), ite_eq_right (fun hc => h0i hc.2)]
      | isFalse hUX =>
        rw [ite_eq_right (fun hc => hUX hc.1), ite_eq_right (fun hc => hUX hc.1), h1]
        rw [ite_eq_right (fun hc => hUX hc.1), ite_eq_right (fun hc => hUX hc.1)]
  intro i u hAt
  cases Nat.decLt i A.length with
  | isTrue hiA =>
    rw [getElem?_append_left hiA] at hAt
    have hUInA : u ∈ A := getElem?_mem hAt
    have hUNeX : u ≠ x := fun h => hNotA (h ▸ hUInA)
    have hUNeY : u ≠ y := fun h => hYNotA (h ▸ hUInA)
    have hAt0 : Trusted.MirSemantics.getElem? (A ++ y :: B) i = some u := by
      rw [getElem?_append_left hiA]; exact hAt
    rcases hDL i u hAt0 with ⟨h0, h1⟩
    have hUNeB : ∀ b bs, B = b :: bs → u ≠ b := fun b bs hB hUB =>
      listNoDup_append_disj hND u hUInA (by rw [hB]; exact List.mem_cons_of_mem y (hUB ▸ List.mem_cons_self))
    have hP4 : arenaReadLink a4 ptr u side 0 = arenaReadLink a0 ptr u side 0 := by
      rw [hRd4 u 0 (by omega)]
      cases B with
      | nil =>
        dsimp only
        rw [hRd3 u 0 (by omega), ite_eq_right (by omega), ite_eq_right (by omega),
            ite_eq_right (fun hc => hUNeX hc.1)]
      | cons b bs =>
        dsimp only
        rw [ite_eq_right (fun hc => hUNeB b bs rfl hc.1),
            hRd3 u 0 (by omega), ite_eq_right (by omega), ite_eq_right (by omega),
            ite_eq_right (fun hc => hUNeX hc.1)]
    have hN4 : arenaReadLink a4 ptr u side 1 = arenaReadLink a0 ptr u side 1 := by
      rw [hRd4 u 1 (by omega)]
      cases B with
      | nil =>
        dsimp only
        rw [hRd3 u 1 (by omega), ite_eq_right (fun hc => hUNeY hc.1),
            ite_eq_right (fun hc => hUNeX hc.1), ite_eq_right (by omega)]
      | cons b bs =>
        dsimp only
        rw [ite_eq_right (by omega),
            hRd3 u 1 (by omega), ite_eq_right (fun hc => hUNeY hc.1),
            ite_eq_right (fun hc => hUNeX hc.1), ite_eq_right (by omega)]
    rw [hP4, hN4, h0, h1]
    constructor
    · cases i with
      | zero => rfl
      | succ k => dsimp only; rw [getElem?_append_left (by omega), getElem?_append_left (by omega)]
    · cases Nat.decLt (i + 1) A.length with
      | isTrue hS => rw [getElem?_append_left hS, getElem?_append_left hS]
      | isFalse hE =>
        have hEq : i + 1 = A.length := by omega
        rw [hEq, getElem?_append_right (Nat.le_refl _), getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
  | isFalse hiGe =>
    rw [getElem?_append_right (by omega)] at hAt
    cases hSub : i - A.length with
    | zero =>
      -- u = y, i = A.length
      rw [hSub] at hAt
      have hUY : u = y := (Option.some.inj hAt).symm
      have hiE : i = A.length := by omega
      subst u; subst i
      have ⟨hY0, _⟩ := doublyLinked_elem_links hDL
      have hP4 : arenaReadLink a4 ptr y side 0 = listTail A := by
        rw [hRd4 y 0 (by omega)]
        cases B with
        | nil =>
          dsimp only
          rw [hRd3 y 0 (by omega), ite_eq_right (by omega), ite_eq_right (by omega),
              ite_eq_right (fun hc => hYNeX hc.1), hY0]
        | cons b bs =>
          dsimp only
          have hYNeB : y ≠ b := fun h => hYNotB (by rw [← h]; exact List.mem_cons_self)
          rw [ite_eq_right (fun hc => hYNeB hc.1),
              hRd3 y 0 (by omega), ite_eq_right (by omega), ite_eq_right (by omega),
              ite_eq_right (fun hc => hYNeX hc.1), hY0]
      have hN4 : arenaReadLink a4 ptr y side 1 = x := by
        rw [hRd4 y 1 (by omega)]
        cases B with
        | nil => dsimp only; rw [hRd3 y 1 (by omega), ite_eq_left ⟨rfl, rfl⟩]
        | cons b bs => dsimp only; rw [ite_eq_right (by omega), hRd3 y 1 (by omega), ite_eq_left ⟨rfl, rfl⟩]
      rw [hP4, hN4]
      constructor
      · cases hA : A with
        | nil => rfl
        | cons a as =>
          have hLen : (a :: as).length = as.length + 1 := rfl
          rw [hLen]; dsimp only
          rw [getElem?_append_left (by simp)]
          unfold listTail; simp only [List.length_cons, Nat.add_sub_cancel]
      · rw [getElem?_append_right (Nat.le_succ _), show A.length + 1 - A.length = 1 by omega]; rfl
    | succ d =>
      rw [hSub] at hAt
      cases d with
      | zero =>
        -- u = x, i = A.length + 1
        have hUX : u = x := (Option.some.inj hAt).symm
        have hiE : i = A.length + 1 := by omega
        subst u; subst i
        have hP4 : arenaReadLink a4 ptr x side 0 = y := by
          rw [hRd4 x 0 (by omega)]
          cases B with
          | nil =>
            dsimp only
            rw [hRd3 x 0 (by omega), ite_eq_right (by omega), ite_eq_right (by omega),
                ite_eq_left ⟨rfl, rfl⟩]
          | cons b bs =>
            dsimp only
            have hXNeB : x ≠ b := fun h => hNotB (by rw [← h]; exact List.mem_cons_self)
            rw [ite_eq_right (fun hc => hXNeB hc.1),
                hRd3 x 0 (by omega), ite_eq_right (by omega), ite_eq_right (by omega),
                ite_eq_left ⟨rfl, rfl⟩]
        have hN4 : arenaReadLink a4 ptr x side 1 = (listHead0 B) := by
          rw [hRd4 x 1 (by omega)]
          cases B with
          | nil =>
            dsimp only
            rw [hRd3 x 1 (by omega), ite_eq_right (fun hc => hYNeX hc.1.symm),
                ite_eq_left ⟨rfl, rfl⟩]
          | cons b bs =>
            dsimp only
            rw [ite_eq_right (by omega),
                hRd3 x 1 (by omega), ite_eq_right (fun hc => hYNeX hc.1.symm),
                ite_eq_left ⟨rfl, rfl⟩]
        rw [hP4, hN4]
        constructor
        · dsimp only
          rw [getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
        · rw [getElem?_append_right (by omega), show A.length + 1 + 1 - A.length = 2 by omega]
          cases B <;> rfl
      | succ k =>
        -- u = B[k], i = A.length + 2 + k
        have hAtB : Trusted.MirSemantics.getElem? B k = some u := hAt
        have hiE : i = A.length + k + 2 := by omega
        have hUInB : u ∈ B := getElem?_mem hAtB
        have hUNeX : u ≠ x := fun h => hNotB (h ▸ hUInB)
        have hUNeY : u ≠ y := fun h => hYNotB (h ▸ hUInB)
        have hAt0 : Trusted.MirSemantics.getElem? (A ++ y :: B) (A.length + k + 1) = some u := by
          rw [getElem?_append_right (by omega), show A.length + k + 1 - A.length = k + 1 by omega]
          exact hAtB
        rcases hDL (A.length + k + 1) u hAt0 with ⟨h0, h1⟩
        have hN4 : arenaReadLink a4 ptr u side 1 = arenaReadLink a0 ptr u side 1 := by
          rw [hRd4 u 1 (by omega)]
          cases B with
          | nil =>
            dsimp only
            rw [hRd3 u 1 (by omega), ite_eq_right (fun hc => hUNeY hc.1),
                ite_eq_right (fun hc => hUNeX hc.1), ite_eq_right (by omega)]
          | cons b bs =>
            dsimp only
            rw [ite_eq_right (by omega),
                hRd3 u 1 (by omega), ite_eq_right (fun hc => hUNeY hc.1),
                ite_eq_right (fun hc => hUNeX hc.1), ite_eq_right (by omega)]
        rw [hN4, h1]
        constructor
        · cases k with
          | zero =>
            cases B with
            | nil => cases hAtB
            | cons b bs =>
              have hUB : b = u := Option.some.inj hAtB
              subst b
              rw [hRd4 u 0 (by omega)]; dsimp only; rw [ite_eq_left ⟨rfl, rfl⟩]
              rw [hiE]; dsimp only
              rw [getElem?_append_right (by omega), show A.length + 0 + 1 - A.length = 1 by omega]; rfl
          | succ k' =>
            cases B with
            | nil => cases hAtB
            | cons b bs =>
              have hUNeB : u ≠ b := by
                intro hEq
                have hYB := listNoDup_append_right hND
                have h1' : Trusted.MirSemantics.getElem? (y :: b :: bs) 1 = some u := by rw [hEq]; rfl
                have h2' : Trusted.MirSemantics.getElem? (y :: b :: bs) (k' + 2) = some u := hAtB
                have := hYB 1 (k' + 2) u h1' h2'
                omega
              rw [hRd4 u 0 (by omega)]; dsimp only; rw [ite_eq_right (fun hc => hUNeB hc.1),
                  hRd3 u 0 (by omega), ite_eq_right (by omega), ite_eq_right (by omega),
                  ite_eq_right (fun hc => hUNeX hc.1), h0]
              rw [hiE]; dsimp only
              rw [getElem?_append_right (by omega), getElem?_append_right (by omega)]
              rw [show A.length + (k' + 1) - A.length = k' + 1 by omega,
                  show A.length + (k' + 1) + 1 - A.length = k' + 2 by omega]
              rfl
        · rw [hiE, getElem?_append_right (by omega), getElem?_append_right (by omega)]
          rw [show A.length + k + 1 + 1 - A.length = k + 2 by omega,
              show A.length + k + 2 + 1 - A.length = k + 3 by omega]
          rfl

/-- Replacing `y` by fresh `x` in `A ++ y :: B` on `side` preserves `DoublyLinkedSide` for
`A ++ x :: B` (handles `step_aw_eq_bw`). -/
theorem doublyLinked_replace {a0 a1 a2 a3 a4 : List Allocation} {ptr : PtrVal}
    {side x y : Nat} {A B : List Nat}
    (hSide : side < 2)
    (hND : listNoDup (A ++ y :: B))
    (hXNot : x ∉ A ++ y :: B)
    (hXPos : 1 ≤ x)
    (hPos : ∀ u, u ∈ A ++ y :: B → 1 ≤ u)
    (hDL : DoublyLinkedSide a0 ptr side (A ++ y :: B))
    (hW1 : ArenaLinkUpdated a0 a1 ptr x side 0 (listTail A))
    (hW2 : ArenaLinkUpdated a1 a2 ptr x side 1 (listHead0 B))
    (hW3 : ArenaLinkUpdated a2 a3 ptr (listTail A) side 1 x)
    (hW4 : (B = [] ∧ a4 = a3) ∨ (∃ b bs, B = b :: bs ∧ ArenaLinkUpdated a3 a4 ptr b side 0 x)) :
    DoublyLinkedSide a4 ptr side (A ++ x :: B) := by
  have hNotA : x ∉ A := fun h => hXNot (List.mem_append_left _ h)
  have hNotB : x ∉ B := fun h => hXNot (List.mem_append_right _ (List.mem_cons_of_mem y h))
  have hPyNeX : listTail A ≠ x := by
    cases hA : A with
    | nil =>
      intro hEq
      have h0 : x = 0 := hEq.symm
      omega
    | cons a as =>
      have hIn : listTail (a :: as) ∈ a :: as := listTail_mem_of_ne_nil (by intro h; cases h)
      intro hEq; exact hNotA (by rw [hA, ← hEq]; exact hIn)
  have hRd4 : ∀ u hi, hi < 2 →
      arenaReadLink a4 ptr u side hi =
        match B with
        | [] => arenaReadLink a3 ptr u side hi
        | b :: _ => if u = b ∧ hi = 0 then x else arenaReadLink a3 ptr u side hi := by
    intro u hi hHi
    rcases hW4 with ⟨rfl, rfl⟩ | ⟨b, bs, rfl, hUp⟩
    · rfl
    · dsimp only
      have h := ArenaLinkUpdated.link hUp u side hi hSide hHi
      rw [h]
      cases Nat.decEq u b with
      | isTrue hEq =>
        cases Nat.decEq hi 0 with
        | isTrue h0 => rw [ite_eq_left ⟨hEq, rfl, h0⟩, ite_eq_left ⟨hEq, h0⟩]
        | isFalse h0 => rw [ite_eq_right (fun hc => h0 hc.2.2), ite_eq_right (fun hc => h0 hc.2)]
      | isFalse hNe =>
        rw [ite_eq_right (fun hc => hNe hc.1), ite_eq_right (fun hc => hNe hc.1)]
  have hRd3 : ∀ u hi, hi < 2 →
      arenaReadLink a3 ptr u side hi =
        if u = listTail A ∧ hi = 1 then x
        else if u = x ∧ hi = 1 then (listHead0 B)
        else if u = x ∧ hi = 0 then listTail A
        else arenaReadLink a0 ptr u side hi := by
    intro u hi hHi
    have h3 := ArenaLinkUpdated.link hW3 u side hi hSide hHi
    have h2 := ArenaLinkUpdated.link hW2 u side hi hSide hHi
    have h1 := ArenaLinkUpdated.link hW1 u side hi hSide hHi
    rw [h3]
    cases Nat.decEq u (listTail A) with
    | isTrue hUPy =>
      cases Nat.decEq hi 1 with
      | isTrue h1i => rw [ite_eq_left ⟨hUPy, rfl, h1i⟩, ite_eq_left ⟨hUPy, h1i⟩]
      | isFalse h1i =>
        rw [ite_eq_right (fun hc => h1i hc.2.2), ite_eq_right (fun hc => h1i hc.2), h2]
        rw [ite_eq_right (fun hc => hPyNeX (hUPy ▸ hc.1)), ite_eq_right (fun hc => hPyNeX (hUPy ▸ hc.1)), h1]
        rw [ite_eq_right (fun hc => hPyNeX (hUPy ▸ hc.1)), ite_eq_right (fun hc => hPyNeX (hUPy ▸ hc.1))]
    | isFalse hUPy =>
      rw [ite_eq_right (fun hc => hUPy hc.1), ite_eq_right (fun hc => hUPy hc.1), h2]
      cases Nat.decEq u x with
      | isTrue hUX =>
        cases Nat.decEq hi 1 with
        | isTrue h1i => rw [ite_eq_left ⟨hUX, rfl, h1i⟩, ite_eq_left ⟨hUX, h1i⟩]
        | isFalse h1i =>
          rw [ite_eq_right (fun hc => h1i hc.2.2), ite_eq_right (fun hc => h1i hc.2), h1]
          cases Nat.decEq hi 0 with
          | isTrue h0i => rw [ite_eq_left ⟨hUX, rfl, h0i⟩, ite_eq_left ⟨hUX, h0i⟩]
          | isFalse h0i => rw [ite_eq_right (fun hc => h0i hc.2.2), ite_eq_right (fun hc => h0i hc.2)]
      | isFalse hUX =>
        rw [ite_eq_right (fun hc => hUX hc.1), ite_eq_right (fun hc => hUX hc.1), h1]
        rw [ite_eq_right (fun hc => hUX hc.1), ite_eq_right (fun hc => hUX hc.1)]
  intro i u hAt
  cases Nat.decLt i A.length with
  | isTrue hiA =>
    rw [getElem?_append_left hiA] at hAt
    have hUInA : u ∈ A := getElem?_mem hAt
    have hUNeX : u ≠ x := fun h => hNotA (h ▸ hUInA)
    have hAt0 : Trusted.MirSemantics.getElem? (A ++ y :: B) i = some u := by
      rw [getElem?_append_left hiA]; exact hAt
    rcases hDL i u hAt0 with ⟨h0, h1⟩
    have hUNeB : ∀ b bs, B = b :: bs → u ≠ b := fun b bs hB hUB =>
      listNoDup_append_disj hND u hUInA (by rw [hB]; exact List.mem_cons_of_mem y (hUB ▸ List.mem_cons_self))
    have hP4 : arenaReadLink a4 ptr u side 0 = arenaReadLink a0 ptr u side 0 := by
      rw [hRd4 u 0 (by omega)]
      cases B with
      | nil =>
        dsimp only
        rw [hRd3 u 0 (by omega), ite_eq_right (by omega), ite_eq_right (by omega),
            ite_eq_right (fun hc => hUNeX hc.1)]
      | cons b bs =>
        dsimp only
        rw [ite_eq_right (fun hc => hUNeB b bs rfl hc.1),
            hRd3 u 0 (by omega), ite_eq_right (by omega), ite_eq_right (by omega),
            ite_eq_right (fun hc => hUNeX hc.1)]
    rw [hP4, h0]
    constructor
    · cases i with
      | zero => rfl
      | succ k => dsimp only; rw [getElem?_append_left (by omega), getElem?_append_left (by omega)]
    · cases Nat.decEq (i + 1) A.length with
      | isTrue hLast =>
        have hUPy : u = listTail A := by
          unfold listTail
          cases hA : A with
          | nil => rw [hA] at hiA; cases hiA
          | cons a as =>
            rw [hA] at hAt hLast
            have hIdx : (a :: as).length - 1 = i := by omega
            rw [hIdx, hAt]
        rw [hRd4 u 1 (by omega)]
        cases B with
        | nil =>
          dsimp only
          rw [hRd3 u 1 (by omega), ite_eq_left ⟨hUPy, rfl⟩, hLast,
              getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
        | cons b bs =>
          dsimp only
          rw [ite_eq_right (by omega), hRd3 u 1 (by omega), ite_eq_left ⟨hUPy, rfl⟩, hLast,
              getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
      | isFalse hNotLast =>
        have hILt' : i + 1 < A.length := by omega
        have hUNePy : u ≠ listTail A := by
          intro hEq
          have hANe : A ≠ [] := by intro hN; rw [hN] at hiA; cases hiA
          rcases exists_snoc_of_ne_nil hANe with ⟨A', p, hAEq⟩
          rw [hAEq, listTail_append_singleton] at hEq
          subst hEq
          have hAtP : Trusted.MirSemantics.getElem? A (A.length - 1) = some u := by
            rw [hAEq]
            have hLen : (A' ++ [u]).length - 1 = A'.length := by simp
            rw [hLen, getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
          have hIdxEq := listNoDup_append_left hND i (A.length - 1) u hAt hAtP
          omega
        rw [hRd4 u 1 (by omega)]
        cases B with
        | nil =>
          dsimp only
          rw [hRd3 u 1 (by omega), ite_eq_right (fun hc => hUNePy hc.1),
              ite_eq_right (fun hc => hUNeX hc.1), ite_eq_right (by omega),
              h1, getElem?_append_left hILt', getElem?_append_left hILt']
        | cons b bs =>
          dsimp only
          rw [ite_eq_right (by omega), hRd3 u 1 (by omega), ite_eq_right (fun hc => hUNePy hc.1),
              ite_eq_right (fun hc => hUNeX hc.1), ite_eq_right (by omega),
              h1, getElem?_append_left hILt', getElem?_append_left hILt']
  | isFalse hiGe =>
    rw [getElem?_append_right (by omega)] at hAt
    cases hSub : i - A.length with
    | zero =>
      rw [hSub] at hAt
      have hUX : u = x := (Option.some.inj hAt).symm
      have hiE : i = A.length := by omega
      subst u; subst i
      have hP4 : arenaReadLink a4 ptr x side 0 = listTail A := by
        rw [hRd4 x 0 (by omega)]
        cases B with
        | nil =>
          dsimp only
          rw [hRd3 x 0 (by omega), ite_eq_right (by omega), ite_eq_right (by omega),
              ite_eq_left ⟨rfl, rfl⟩]
        | cons b bs =>
          dsimp only
          have hXNeB : x ≠ b := fun h => hNotB (by rw [← h]; exact List.mem_cons_self)
          rw [ite_eq_right (fun hc => hXNeB hc.1),
              hRd3 x 0 (by omega), ite_eq_right (by omega), ite_eq_right (by omega),
              ite_eq_left ⟨rfl, rfl⟩]
      have hN4 : arenaReadLink a4 ptr x side 1 = (listHead0 B) := by
        rw [hRd4 x 1 (by omega)]
        cases B with
        | nil =>
          dsimp only
          rw [hRd3 x 1 (by omega), ite_eq_right (fun hc => hPyNeX hc.1.symm),
              ite_eq_left ⟨rfl, rfl⟩]
        | cons b bs =>
          dsimp only
          rw [ite_eq_right (by omega),
              hRd3 x 1 (by omega), ite_eq_right (fun hc => hPyNeX hc.1.symm),
              ite_eq_left ⟨rfl, rfl⟩]
      rw [hP4, hN4]
      constructor
      · cases hA : A with
        | nil => rfl
        | cons a as =>
          have hLen : (a :: as).length = as.length + 1 := rfl
          rw [hLen]; dsimp only
          rw [getElem?_append_left (by simp)]
          unfold listTail; simp only [List.length_cons, Nat.add_sub_cancel]
      · rw [getElem?_append_right (Nat.le_succ _), show A.length + 1 - A.length = 1 by omega]
        cases B <;> rfl
    | succ k =>
      rw [hSub] at hAt
      have hAtB : Trusted.MirSemantics.getElem? B k = some u := hAt
      have hiE : i = A.length + k + 1 := by omega
      have hUInB : u ∈ B := getElem?_mem hAtB
      have hUNeX : u ≠ x := fun h => hNotB (h ▸ hUInB)
      have hUNePy : u ≠ listTail A := by
        intro hEq
        cases hA : A with
        | nil =>
          have h0 : u = 0 := by rw [hEq]; rw [hA]; rfl
          have hP := hPos u (List.mem_append_right _ (List.mem_cons_of_mem y hUInB))
          omega
        | cons a as =>
          have hInA : listTail A ∈ A := by
            rw [hA]; exact listTail_mem_of_ne_nil (by intro h; cases h)
          exact listNoDup_append_disj hND u (hEq ▸ hInA) (List.mem_cons_of_mem y hUInB)
      have hAt0 : Trusted.MirSemantics.getElem? (A ++ y :: B) (A.length + k + 1) = some u := by
        rw [getElem?_append_right (by omega), show A.length + k + 1 - A.length = k + 1 by omega]
        exact hAtB
      rcases hDL (A.length + k + 1) u hAt0 with ⟨h0, h1⟩
      have hN4 : arenaReadLink a4 ptr u side 1 = arenaReadLink a0 ptr u side 1 := by
        rw [hRd4 u 1 (by omega)]
        cases B with
        | nil =>
          dsimp only
          rw [hRd3 u 1 (by omega), ite_eq_right (fun hc => hUNePy hc.1),
              ite_eq_right (fun hc => hUNeX hc.1), ite_eq_right (by omega)]
        | cons b bs =>
          dsimp only
          rw [ite_eq_right (by omega),
              hRd3 u 1 (by omega), ite_eq_right (fun hc => hUNePy hc.1),
              ite_eq_right (fun hc => hUNeX hc.1), ite_eq_right (by omega)]
      rw [hN4, h1]
      constructor
      · cases k with
        | zero =>
          cases B with
          | nil => cases hAtB
          | cons b bs =>
            have hUB : b = u := Option.some.inj hAtB
            subst b
            rw [hRd4 u 0 (by omega)]; dsimp only; rw [ite_eq_left ⟨rfl, rfl⟩]
            rw [hiE]; dsimp only
            rw [getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
        | succ k' =>
          cases B with
          | nil => cases hAtB
          | cons b bs =>
            have hUNeB : u ≠ b := by
              intro hEq
              have hYB := listNoDup_append_right hND
              have h1' : Trusted.MirSemantics.getElem? (y :: b :: bs) 1 = some u := by rw [hEq]; rfl
              have h2' : Trusted.MirSemantics.getElem? (y :: b :: bs) (k' + 2) = some u := hAtB
              have := hYB 1 (k' + 2) u h1' h2'
              omega
            rw [hRd4 u 0 (by omega)]; dsimp only; rw [ite_eq_right (fun hc => hUNeB hc.1),
                hRd3 u 0 (by omega), ite_eq_right (by omega), ite_eq_right (by omega),
                ite_eq_right (fun hc => hUNeX hc.1), h0]
            rw [hiE]; dsimp only
            rw [getElem?_append_right (by omega), getElem?_append_right (by omega)]
            rw [show A.length + (k' + 1) - A.length = k' + 1 by omega]
            rfl
      · rw [hiE, getElem?_append_right (by omega), getElem?_append_right (by omega)]
        rw [show A.length + k + 1 + 1 - A.length = k + 2 by omega]
        rfl

/-- **Branch 1 (`x = y`) preservation of `ElimListsInv`**: popping `x` from both sides keeps
all remaining nodes' widths identical and reduces both `Q0` and `Q1` sums by `aw = bw`. -/
theorem elimLists_preserve_same_node {a0 a1 a2 : List Allocation} {ptr : PtrVal}
    {nodes x aw bw m left : Nat}
    (hEL : ElimListsInv a0 ptr nodes x x aw bw m left)
    (hLeftPos : 0 < left)
    (hUp1 : ArenaLinkUpdated a0 a1 ptr (arenaReadLink a0 ptr x 0 0) 0 1 0)
    (hUp2 : ArenaLinkUpdated a1 a2 ptr (arenaReadLink a0 ptr x 1 0) 1 1 0) :
    let px := arenaReadLink a0 ptr x 0 0
    let py := arenaReadLink a0 ptr x 1 0
    ElimListsInv a2 ptr nodes px py
      (arenaReadWidth a2 ptr px) (arenaReadWidth a2 ptr py) m (left - aw) := by
  dsimp only
  rcases hEL with ⟨P0, Q0, P1, Q1, hND0, hND1, hSame, hRange, hPos, hT0, hT1,
    hDL0, hDL1, hSP0, hSQ0, hSP1, hSQ1, hEqW⟩
  have hAB : aw = bw := hEqW rfl
  subst hAB
  have hQ0Ne : Q0 ≠ [] := by intro h; subst h; unfold sumWidth at hSQ0; omega
  have hQ1Ne : Q1 ≠ [] := by intro h; subst h; unfold sumWidth at hSQ1; omega
  rcases exists_snoc_of_ne_nil hQ0Ne with ⟨Q0', tx, hQ0Eq⟩
  rcases exists_snoc_of_ne_nil hQ1Ne with ⟨Q1', ty, hQ1Eq⟩
  have hTx : tx = x := by rw [hQ0Eq, ← List.append_assoc, listTail_append_singleton] at hT0; exact hT0
  have hTy : ty = x := by rw [hQ1Eq, ← List.append_assoc, listTail_append_singleton] at hT1; exact hT1
  subst tx; subst ty
  rw [hQ0Eq, ← List.append_assoc] at hND0 hDL0
  rw [hQ1Eq, ← List.append_assoc] at hND1 hDL1
  have hPxEq : arenaReadLink a0 ptr x 0 0 = listTail (P0 ++ Q0') := (doublyLinked_tail_links hDL0).1
  have hPyEq : arenaReadLink a0 ptr x 1 0 = listTail (P1 ++ Q1') := (doublyLinked_tail_links hDL1).1
  have hXNot0 : x ∉ P0 ++ Q0' := fun h => listNoDup_append_disj hND0 x h List.mem_cons_self
  have hXNot1 : x ∉ P1 ++ Q1' := fun h => listNoDup_append_disj hND1 x h List.mem_cons_self
  have hRange0' : ∀ u, u ∈ P0 ++ Q0' → 1 ≤ u ∧ u < nodes := fun u hu =>
    hRange u (by rw [hQ0Eq, ← List.append_assoc]; exact List.mem_append_left _ hu)
  have hRange1' : ∀ u, u ∈ P1 ++ Q1' → 1 ≤ u ∧ u < nodes := fun u hu =>
    hRange u ((hSame u).mpr (by rw [hQ1Eq, ← List.append_assoc]; exact List.mem_append_left _ hu))
  have hSame' : ∀ u, u ∈ P0 ++ Q0' ↔ u ∈ P1 ++ Q1' := by
    intro u
    have hUNe0 : u ∈ P0 ++ Q0' → u ≠ x := fun hu hEq => hXNot0 (hEq ▸ hu)
    have hUNe1 : u ∈ P1 ++ Q1' → u ≠ x := fun hu hEq => hXNot1 (hEq ▸ hu)
    constructor
    · intro hu
      have hIn1 : u ∈ (P1 ++ Q1') ++ [x] := by
        rw [List.append_assoc, ← hQ1Eq]
        exact (hSame u).mp (by rw [hQ0Eq, ← List.append_assoc]; exact List.mem_append_left _ hu)
      rcases List.mem_append.mp hIn1 with hL | hR
      · exact hL
      · cases hR with
        | head => exact False.elim (hUNe0 hu rfl)
        | tail _ h => cases h
    · intro hu
      have hIn0 : u ∈ (P0 ++ Q0') ++ [x] := by
        rw [List.append_assoc, ← hQ0Eq]
        exact (hSame u).mpr (by rw [hQ1Eq, ← List.append_assoc]; exact List.mem_append_left _ hu)
      rcases List.mem_append.mp hIn0 with hL | hR
      · exact hL
      · cases hR with
        | head => exact False.elim (hUNe1 hu rfl)
        | tail _ h => cases h
  have hDL0' : DoublyLinkedSide a2 ptr 0 (P0 ++ Q0') := by
    rw [hPxEq] at hUp1
    have h1 := doublyLinked_pop_tail (by omega) hND0 (fun u hu => (hRange0' u hu).1) hDL0 hUp1
    exact doublyLinked_frame_link_other_side (by omega) (by omega) hUp2 h1
  have hDL1' : DoublyLinkedSide a2 ptr 1 (P1 ++ Q1') := by
    have h1 := doublyLinked_frame_link_other_side (by omega) (by omega) hUp1 hDL1
    rw [hPyEq] at hUp2
    exact doublyLinked_pop_tail (by omega) hND1 (fun u hu => (hRange1' u hu).1) h1 hUp2
  have hWidthEq : ∀ u, arenaReadWidth a2 ptr u = arenaReadWidth a0 ptr u := fun u => by
    rw [ArenaLinkUpdated.width hUp2 u, ArenaLinkUpdated.width hUp1 u]
  have hLogEq : ∀ u, u ∈ P0 ++ Q0' →
      logWidth a2 ptr (arenaReadLink a0 ptr x 0 0) (arenaReadLink a0 ptr x 1 0)
        (arenaReadWidth a2 ptr (arenaReadLink a0 ptr x 0 0))
        (arenaReadWidth a2 ptr (arenaReadLink a0 ptr x 1 0)) u =
      logWidth a0 ptr x x aw aw u := by
    intro u hu
    have hUPos := (hRange0' u hu).1
    have hUNeX : u ≠ x := fun h => hXNot0 (h ▸ hu)
    unfold logWidth
    rw [ite_eq_right (by omega : u ≠ 0), ite_eq_right (by omega : u ≠ 0), ite_eq_right hUNeX, ite_eq_right hUNeX]
    cases Nat.decEq u (arenaReadLink a0 ptr x 0 0) with
    | isTrue h1 => rw [ite_eq_left h1, h1, hWidthEq]
    | isFalse h1 =>
      rw [ite_eq_right h1]
      cases Nat.decEq u (arenaReadLink a0 ptr x 1 0) with
      | isTrue h2 => rw [ite_eq_left h2, h2, hWidthEq]
      | isFalse h2 => rw [ite_eq_right h2, hWidthEq]
  have hLogX : logWidth a0 ptr x x aw aw x = aw := by
    have hXPos : 1 ≤ x := (hRange x (by rw [hQ0Eq]; exact List.mem_append_right _ (List.mem_append_right _ List.mem_cons_self))).1
    unfold logWidth
    rw [ite_eq_right (by omega : x ≠ 0), ite_eq_left rfl]
  refine ⟨P0, Q0', P1, Q1', listNoDup_append_left hND0, listNoDup_append_left hND1,
    hSame', hRange0', ?_, hPxEq.symm, hPyEq.symm, hDL0', hDL1', ?_, ?_, ?_, ?_,
    fun h => by rw [h]⟩
  · intro u hu
    rw [hLogEq u hu]
    exact hPos u (by rw [hQ0Eq, ← List.append_assoc]; exact List.mem_append_left _ hu)
  · rw [sumWidth_congr (fun u hu => hLogEq u (List.mem_append_left _ hu))]; exact hSP0
  · rw [sumWidth_congr (fun u hu => hLogEq u (List.mem_append_right _ hu))]
    rw [hQ0Eq, sumWidth_append] at hSQ0; simp only [sumWidth, hLogX, Nat.add_zero] at hSQ0; omega
  · rw [sumWidth_congr (fun u hu => hLogEq u ((hSame' u).mpr (List.mem_append_left _ hu)))]; exact hSP1
  · rw [sumWidth_congr (fun u hu => hLogEq u ((hSame' u).mpr (List.mem_append_right _ hu)))]
    rw [hQ1Eq, sumWidth_append] at hSQ1; simp only [sumWidth, hLogX, Nat.add_zero] at hSQ1; omega

/-- **Branch 2 (`x ≠ y`, `aw < bw`) preservation of `ElimListsInv`**: popping `x` from side 0,
inserting `x` after `y` on side 0, updating `x`'s width to `aw` and word, and reducing `y`'s
register width to `bw - aw` preserves `ElimListsInv` with `left - aw`. -/
theorem elimLists_preserve_aw_lt_bw {a0 a1 a2 a3 a4 a5 a6 a7 : List Allocation} {ptr : PtrVal}
    {nodes x y aw bw word m left : Nat}
    (hEL : ElimListsInv a0 ptr nodes x y aw bw m left)
    (hLeftPos : 0 < left)
    (hNe : x ≠ y) (hLt : aw < bw)
    (hW0 : ArenaLinkUpdated a0 a1 ptr (arenaReadLink a0 ptr x 0 0) 0 1 0)
    (hW1 : ArenaLinkUpdated a1 a2 ptr x 0 0 y)
    (hW2 : ArenaLinkUpdated a2 a3 ptr x 0 1 (arenaReadLink a1 ptr y 0 1))
    (hW3 : ArenaLinkUpdated a3 a4 ptr y 0 1 x)
    (hW4 : (arenaReadLink a1 ptr y 0 1 = 0 ∧ a5 = a4) ∨
           (arenaReadLink a1 ptr y 0 1 ≠ 0 ∧ ArenaLinkUpdated a4 a5 ptr (arenaReadLink a1 ptr y 0 1) 0 0 x))
    (hW5 : ArenaU32Updated a5 a6 ptr x 2 aw)
    (hW6 : ArenaU32Updated a6 a7 ptr x 3 word) :
    let px := arenaReadLink a0 ptr x 0 0
    let ny := arenaReadLink a1 ptr y 0 1
    let new_x := if ny = 0 then x else px
    let new_aw := if ny = 0 then aw else arenaReadWidth a7 ptr px
    ElimListsInv a7 ptr nodes new_x y new_aw (bw - aw) m (left - aw) := by
  dsimp only
  rcases hEL with ⟨P0, Q0, P1, Q1, hND0, hND1, hSame, hRange, hPos, hT0, hT1,
    hDL0, hDL1, hSP0, hSQ0, hSP1, hSQ1, hEqW⟩
  have hQ0Ne : Q0 ≠ [] := by intro h; subst h; unfold sumWidth at hSQ0; omega
  have hQ1Ne : Q1 ≠ [] := by intro h; subst h; unfold sumWidth at hSQ1; omega
  rcases exists_snoc_of_ne_nil hQ0Ne with ⟨Q0', tx, hQ0Eq⟩
  rcases exists_snoc_of_ne_nil hQ1Ne with ⟨Q1', ty, hQ1Eq⟩
  have hTx : tx = x := by rw [hQ0Eq, ← List.append_assoc, listTail_append_singleton] at hT0; exact hT0
  have hTy : ty = y := by rw [hQ1Eq, ← List.append_assoc, listTail_append_singleton] at hT1; exact hT1
  subst tx; subst ty
  rw [hQ0Eq, ← List.append_assoc] at hND0 hDL0
  have hPxEq : arenaReadLink a0 ptr x 0 0 = listTail (P0 ++ Q0') := (doublyLinked_tail_links hDL0).1
  have hXNotPop : x ∉ P0 ++ Q0' := fun h => listNoDup_append_disj hND0 x h List.mem_cons_self
  have hRangePop : ∀ u, u ∈ P0 ++ Q0' → 1 ≤ u ∧ u < nodes := fun u hu =>
    hRange u (by rw [hQ0Eq, ← List.append_assoc]; exact List.mem_append_left _ hu)
  have hDL0_1 : DoublyLinkedSide a1 ptr 0 (P0 ++ Q0') := by
    rw [hPxEq] at hW0
    exact doublyLinked_pop_tail (by omega) hND0 (fun u hu => (hRangePop u hu).1) hDL0 hW0
  have hYInFull : y ∈ (P0 ++ Q0') ++ [x] := by
    rw [List.append_assoc, ← hQ0Eq]
    exact (hSame y).mpr (by rw [hQ1Eq]; exact List.mem_append_right _ (List.mem_append_right _ List.mem_cons_self))
  have hYInPop : y ∈ P0 ++ Q0' := by
    rcases List.mem_append.mp hYInFull with hL | hR
    · exact hL
    · cases hR with
      | head => exact False.elim (hNe rfl)
      | tail _ h => cases h
  rcases split_at_elem hYInPop with ⟨A, B, hPopEq⟩
  have hDL0_1' : DoublyLinkedSide a1 ptr 0 (A ++ y :: B) := by rw [← hPopEq]; exact hDL0_1
  have hNyEq := (doublyLinked_elem_links hDL0_1').2
  have hW4' : (B = [] ∧ a5 = a4) ∨ (∃ b bs, B = b :: bs ∧ ArenaLinkUpdated a4 a5 ptr b 0 0 x) := by
    cases hB : B with
    | nil =>
      rw [hB] at hNyEq
      rcases hW4 with ⟨_, hEq⟩ | ⟨hNe0, _⟩
      · exact Or.inl ⟨rfl, hEq⟩
      · exact False.elim (hNe0 hNyEq)
    | cons b bs =>
      rw [hB] at hNyEq
      have hBPos : 1 ≤ b := (hRangePop b (by rw [hPopEq, hB]; exact List.mem_append_right _ (List.mem_cons_of_mem y List.mem_cons_self))).1
      rcases hW4 with ⟨h0, _⟩ | ⟨_, hUp⟩
      · rw [hNyEq] at h0; simp only [listHead0] at h0; omega
      · rw [hNyEq] at hUp; exact Or.inr ⟨b, bs, rfl, hUp⟩
  have hDL0_5 : DoublyLinkedSide a5 ptr 0 (A ++ y :: x :: B) := by
    rw [hNyEq] at hW2
    exact doublyLinked_insert_after (by omega) (hPopEq ▸ listNoDup_append_left hND0)
      (hPopEq ▸ hXNotPop) (fun u hu => (hRangePop u (hPopEq.symm ▸ hu)).1)
      hDL0_1' hW1 hW2 hW3 hW4'
  have hDL0_7 : DoublyLinkedSide a7 ptr 0 (A ++ y :: x :: B) :=
    doublyLinked_frame_u32 (by omega) hW6 (doublyLinked_frame_u32 (by omega) hW5 hDL0_5)
  have hDL1_7 : DoublyLinkedSide a7 ptr 1 (P1 ++ Q1) := by
    have h1 := doublyLinked_frame_link_other_side (by omega) (by omega) hW0 hDL1
    have h2 := doublyLinked_frame_link_other_side (by omega) (by omega) hW1 h1
    have h3 := doublyLinked_frame_link_other_side (by omega) (by omega) hW2 h2
    have h4 := doublyLinked_frame_link_other_side (by omega) (by omega) hW3 h3
    have h5 : DoublyLinkedSide a5 ptr 1 (P1 ++ Q1) := by
      rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
      · exact h4
      · exact doublyLinked_frame_link_other_side (by omega) (by omega) hUp h4
    exact doublyLinked_frame_u32 (by omega) hW6 (doublyLinked_frame_u32 (by omega) hW5 h5)
  -- Check new_x = listTail (A ++ y :: x :: B) and new_x ≠ y
  have hTailNew : listTail (A ++ y :: x :: B) =
      if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0 := by
    rw [hNyEq, hPxEq, hPopEq]
    cases hB : B with
    | nil =>
      rw [ite_eq_left (show listHead0 [] = 0 from rfl)]
      have hEq : A ++ y :: [x] = (A ++ [y]) ++ [x] := by simp
      rw [hEq, listTail_append_singleton]
    | cons b bs =>
      have hBPos : 1 ≤ b := (hRangePop b (by rw [hPopEq, hB]; exact List.mem_append_right _ (List.mem_cons_of_mem y List.mem_cons_self))).1
      rw [ite_eq_right (by change b ≠ 0; omega : listHead0 (b :: bs) ≠ 0)]
      have h1 : A ++ y :: x :: (b :: bs) = (A ++ [y, x]) ++ (b :: bs) := by simp
      have h2 : A ++ y :: (b :: bs) = (A ++ [y]) ++ (b :: bs) := by simp
      rw [h1, h2, listTail_append_of_ne_nil (by intro h; cases h),
          listTail_append_of_ne_nil (by intro h; cases h)]
  have hNewXNeY : (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) ≠ y := by
    rw [hNyEq, hPxEq, hPopEq]
    cases hB : B with
    | nil => rw [ite_eq_left (show listHead0 [] = 0 from rfl)]; exact hNe
    | cons b bs =>
      have hBPos : 1 ≤ b := (hRangePop b (by rw [hPopEq, hB]; exact List.mem_append_right _ (List.mem_cons_of_mem y List.mem_cons_self))).1
      rw [ite_eq_right (by change b ≠ 0; omega : listHead0 (b :: bs) ≠ 0)]
      have h2 : A ++ y :: (b :: bs) = (A ++ [y]) ++ (b :: bs) := by simp
      rw [h2, listTail_append_of_ne_nil (by intro h; cases h)]
      intro hEq
      have hTailInB : listTail (b :: bs) ∈ b :: bs := listTail_mem_of_ne_nil (by intro h; cases h)
      rw [hEq] at hTailInB
      have hNDpop : listNoDup (A ++ y :: (b :: bs)) := by rw [← hB, ← hPopEq]; exact listNoDup_append_left hND0
      have hYB := listNoDup_append_right hNDpop
      rcases mem_exists_getElem? hTailInB with ⟨k, hk⟩
      have := hYB 0 (k + 1) y rfl hk
      omega
  -- Check arenaReadWidth a7
  have hRdW7 : ∀ u, arenaReadWidth a7 ptr u = if u = x then aw else arenaReadWidth a0 ptr u := by
    intro u
    have h6 := ArenaU32Updated.lane hW6 u 2 (Or.inl rfl)
    rw [ite_eq_right (by omega)] at h6
    have h5 := ArenaU32Updated.lane hW5 u 2 (Or.inl rfl)
    have h4 : arenaReadWidth a5 ptr u = arenaReadWidth a4 ptr u := by
      rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
      · rfl
      · exact ArenaLinkUpdated.width hUp u
    have h04 : arenaReadWidth a4 ptr u = arenaReadWidth a0 ptr u := by
      rw [ArenaLinkUpdated.width hW3 u, ArenaLinkUpdated.width hW2 u, ArenaLinkUpdated.width hW1 u, ArenaLinkUpdated.width hW0 u]
    change arenaReadWidth a7 ptr u = arenaReadWidth a6 ptr u at h6
    change arenaReadWidth a6 ptr u = (if u = x ∧ 2 = 2 then aw else arenaReadWidth a5 ptr u) at h5
    rw [h6, h5, h4, h04]
    cases Nat.decEq u x with
    | isTrue hEq => rw [ite_eq_left ⟨hEq, rfl⟩, ite_eq_left hEq]
    | isFalse hNeX => rw [ite_eq_right (fun hc => hNeX hc.1), ite_eq_right hNeX]
  -- Check logWidth equality across all active nodes
  have hLogNew : ∀ u, u ∈ A ++ y :: x :: B →
      logWidth a7 ptr
        (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y
        (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0))
        (bw - aw) u =
      if u = y then bw - aw else logWidth a0 ptr x y aw bw u := by
    intro u hu
    have hUInOld : u ∈ P0 ++ Q0 := by
      rw [hQ0Eq, ← List.append_assoc]
      rcases List.mem_append.mp hu with hA | hR
      · exact List.mem_append_left _ (by rw [hPopEq]; exact List.mem_append_left _ hA)
      · cases hR with
        | head => exact List.mem_append_left _ (by rw [hPopEq]; exact List.mem_append_right _ List.mem_cons_self)
        | tail _ hR2 =>
          cases hR2 with
          | head => exact List.mem_append_right _ List.mem_cons_self
          | tail _ hB => exact List.mem_append_left _ (by rw [hPopEq]; exact List.mem_append_right _ (List.mem_cons_of_mem y hB))
    have hUPos : 1 ≤ u := (hRange u hUInOld).1
    cases Nat.decEq u y with
    | isTrue hUY =>
      rw [ite_eq_left hUY]
      unfold logWidth
      rw [ite_eq_right (by omega : u ≠ 0), ite_eq_right (fun hc => hNewXNeY (hUY ▸ hc).symm), ite_eq_left hUY]
    | isFalse hUY =>
      rw [ite_eq_right hUY]
      unfold logWidth
      rw [ite_eq_right (by omega : u ≠ 0), ite_eq_right (by omega : u ≠ 0)]
      cases Nat.decEq (arenaReadLink a1 ptr y 0 1) 0 with
      | isTrue hNy0 =>
        rw [ite_eq_left hNy0, ite_eq_left hNy0]
        cases Nat.decEq u x with
        | isTrue hUX => rw [ite_eq_left hUX, ite_eq_left hUX]
        | isFalse hUX => rw [ite_eq_right hUX, ite_eq_right hUY, ite_eq_right hUX, ite_eq_right hUY, hRdW7 u, ite_eq_right hUX]
      | isFalse hNyNe =>
        rw [ite_eq_right hNyNe, ite_eq_right hNyNe]
        have hPxNeX : arenaReadLink a0 ptr x 0 0 ≠ x := by
          rw [hPxEq, hPopEq]
          intro hEq
          have hIn : listTail (A ++ y :: B) ∈ A ++ y :: B := listTail_mem_of_ne_nil (by intro h; simp at h)
          rw [hEq, ← hPopEq] at hIn
          exact hXNotPop hIn
        cases Nat.decEq u (arenaReadLink a0 ptr x 0 0) with
        | isTrue hUPx =>
          rw [ite_eq_left hUPx, hRdW7 (arenaReadLink a0 ptr x 0 0), ite_eq_right hPxNeX]
          rw [ite_eq_right (by rw [hUPx]; exact hPxNeX), ite_eq_right hUY, hUPx]
        | isFalse hUPx =>
          rw [ite_eq_right hUPx, ite_eq_right hUY, hRdW7 u]
          cases Nat.decEq u x with
          | isTrue hUX => rw [ite_eq_left hUX, ite_eq_left hUX]
          | isFalse hUX => rw [ite_eq_right hUX, ite_eq_right hUX, ite_eq_right hUY]
  -- Helper: listNoDup and sameSet on A ++ y :: x :: B
  have hNDNew : listNoDup (A ++ y :: x :: B) := by
    have hEq : A ++ y :: x :: B = (A ++ [y]) ++ x :: B := by simp
    rw [hEq]
    apply listNoDup_insert
    · have hEq2 : (A ++ [y]) ++ B = A ++ y :: B := by simp
      rw [hEq2, ← hPopEq]; exact listNoDup_append_left hND0
    · intro hm
      have hEq2 : (A ++ [y]) ++ B = A ++ y :: B := by simp
      rw [hEq2, ← hPopEq] at hm
      exact hXNotPop hm
  have hMemNew : ∀ u, u ∈ A ++ y :: x :: B ↔ u ∈ P0 ++ Q0 := by
    intro u
    rw [hQ0Eq, ← List.append_assoc, hPopEq]
    constructor
    · intro hm
      rcases List.mem_append.mp hm with hA | hR
      · exact List.mem_append_left _ (List.mem_append_left _ hA)
      · cases hR with
        | head => exact List.mem_append_left _ (List.mem_append_right _ List.mem_cons_self)
        | tail _ hR2 =>
          cases hR2 with
          | head => exact List.mem_append_right _ List.mem_cons_self
          | tail _ hB => exact List.mem_append_left _ (List.mem_append_right _ (List.mem_cons_of_mem y hB))
    · intro hm
      rcases List.mem_append.mp hm with hL | hR
      · rcases List.mem_append.mp hL with hA | hYB
        · exact List.mem_append_left _ hA
        · cases hYB with
          | head => exact List.mem_append_right _ List.mem_cons_self
          | tail _ hB => exact List.mem_append_right _ (List.mem_cons_of_mem y (List.mem_cons_of_mem x hB))
      · cases hR with
        | head => exact List.mem_append_right _ (List.mem_cons_of_mem y List.mem_cons_self)
        | tail _ h => cases h
  have hSameNew : ∀ u, u ∈ A ++ y :: x :: B ↔ u ∈ P1 ++ Q1 := fun u =>
    Iff.trans (hMemNew u) (hSame u)
  have hRangeNew : ∀ u, u ∈ A ++ y :: x :: B → 1 ≤ u ∧ u < nodes := fun u hu =>
    hRange u ((hMemNew u).mp hu)
  have hPosNew : ∀ u, u ∈ A ++ y :: x :: B →
      0 < logWidth a7 ptr
        (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y
        (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0))
        (bw - aw) u := by
    intro u hu
    rw [hLogNew u hu]
    cases Nat.decEq u y with
    | isTrue hUY => rw [ite_eq_left hUY]; omega
    | isFalse hUY => rw [ite_eq_right hUY]; exact hPos u ((hMemNew u).mp hu)
  have hLogX0 : logWidth a0 ptr x y aw bw x = aw := by
    have hXPos := (hRange x (by rw [hQ0Eq]; exact List.mem_append_right _ (List.mem_append_right _ List.mem_cons_self))).1
    unfold logWidth; rw [ite_eq_right (by omega : x ≠ 0), ite_eq_left rfl]
  have hLogY0 : logWidth a0 ptr x y aw bw y = bw := by
    have hYPos := (hRange y ((hMemNew y).mp (List.mem_append_right _ List.mem_cons_self))).1
    unfold logWidth; rw [ite_eq_right (by omega : y ≠ 0), ite_eq_right (Ne.symm hNe), ite_eq_left rfl]
  have hYNotP1 : y ∉ P1 := by
    intro hm
    rw [hQ1Eq, ← List.append_assoc] at hND1
    exact listNoDup_append_disj hND1 y (List.mem_append_left _ hm) List.mem_cons_self
  have hYNotQ1' : y ∉ Q1' := by
    intro hm
    rw [hQ1Eq, ← List.append_assoc] at hND1
    exact listNoDup_append_disj hND1 y (List.mem_append_right _ hm) List.mem_cons_self
  have hSP1New : sumWidth a7 ptr
      (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y
      (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0))
      (bw - aw) P1 = m := by
    exact (sumWidth_congr (fun u hu => by
      rw [hLogNew u ((hSameNew u).mpr (List.mem_append_left _ hu)),
          ite_eq_right (fun hEq => hYNotP1 (by rw [← hEq]; exact hu))])).trans hSP1
  have hSQ1New : sumWidth a7 ptr
      (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y
      (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0))
      (bw - aw) Q1 = left - aw := by
    rw [hQ1Eq, sumWidth_append]
    have hQ1'Sum : sumWidth a7 ptr
        (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y
        (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0))
        (bw - aw) Q1' = sumWidth a0 ptr x y aw bw Q1' :=
      sumWidth_congr (fun u hu => by
        rw [hLogNew u ((hSameNew u).mpr (by rw [hQ1Eq]; exact List.mem_append_right _ (List.mem_append_left _ hu))),
            ite_eq_right (fun hEq => hYNotQ1' (by rw [← hEq]; exact hu))])
    rw [hQ1'Sum]
    have hYSum : sumWidth a7 ptr
        (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y
        (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0))
        (bw - aw) [y] = bw - aw := by
      simp only [sumWidth]; rw [hLogNew y (List.mem_append_right _ List.mem_cons_self), ite_eq_left rfl, Nat.add_zero]
    rw [hYSum]
    rw [hQ1Eq, sumWidth_append] at hSQ1
    simp only [sumWidth, hLogY0, Nat.add_zero] at hSQ1
    omega
  -- Split case: y ∈ P0 vs y ∈ Q0'
  have hSQ0' : sumWidth a0 ptr x y aw bw Q0' = left - aw := by
    rw [hQ0Eq, sumWidth_append] at hSQ0
    simp only [sumWidth, hLogX0, Nat.add_zero] at hSQ0; omega
  rcases List.mem_append.mp hYInPop with hYP0 | hYQ0'
  · rcases split_at_elem hYP0 with ⟨A1, A2, hP0Eq⟩
    have hNDpop := listNoDup_append_left hND0
    have hA_eq : A = A1 ∧ B = A2 ++ Q0' := by
      have hEq1 : A ++ y :: B = A1 ++ y :: (A2 ++ Q0') := by
        rw [← hPopEq, hP0Eq]; simp [List.append_assoc]
      have hL1 : Trusted.MirSemantics.getElem? (A ++ y :: B) A.length = some y := by
        rw [getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
      have hL2 : Trusted.MirSemantics.getElem? (A ++ y :: B) A1.length = some y := by
        rw [hEq1, getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
      have hLenEq : A.length = A1.length := (hPopEq ▸ hNDpop) A.length A1.length y hL1 hL2
      have ⟨hA, hR⟩ := list_append_eq_of_len_eq hEq1 hLenEq
      exact ⟨hA, (List.cons.inj hR).2⟩
    rcases hA_eq with ⟨hAA, hBB⟩; subst A; subst B
    have hSplitEq : (A1 ++ y :: x :: A2) ++ Q0' = A1 ++ y :: x :: (A2 ++ Q0') := by
      simp [List.append_assoc]
    have hYNotQ0' : y ∉ Q0' := fun hm =>
      listNoDup_append_disj hNDpop y hYP0 hm
    have hYNotA1 : y ∉ A1 := fun hm => by
      have hP0ND := listNoDup_append_left hNDpop
      rw [hP0Eq] at hP0ND
      exact listNoDup_append_disj hP0ND y hm List.mem_cons_self
    have hYNotA2 : y ∉ A2 := by
      intro hm
      have hP0ND := listNoDup_append_left hNDpop
      rw [hP0Eq] at hP0ND
      have hYB := listNoDup_append_right hP0ND
      rcases mem_exists_getElem? hm with ⟨k, hk⟩
      have := hYB 0 (k + 1) y rfl hk; omega
    refine ⟨A1 ++ y :: x :: A2, Q0', P1, Q1,
      hSplitEq.symm ▸ hNDNew, hND1,
      fun u => by rw [hSplitEq]; exact hSameNew u,
      fun u hu => hRangeNew u (hSplitEq ▸ hu),
      fun u hu => hPosNew u (hSplitEq ▸ hu),
      by rw [hSplitEq]; exact hTailNew, hT1,
      hSplitEq.symm ▸ hDL0_7, hDL1_7, ?_, ?_, hSP1New, hSQ1New,
      fun h => False.elim (hNewXNeY h)⟩
    · rw [sumWidth_append]
      have hA1S : sumWidth a7 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0)) (bw - aw) A1 = sumWidth a0 ptr x y aw bw A1 :=
        sumWidth_congr (fun u hu => by
          rw [hLogNew u (List.mem_append_left _ hu), ite_eq_right (fun hEq => hYNotA1 (by rw [← hEq]; exact hu))])
      have hA2S : sumWidth a7 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0)) (bw - aw) A2 = sumWidth a0 ptr x y aw bw A2 :=
        sumWidth_congr (fun u hu => by
          rw [hLogNew u (List.mem_append_right _ (List.mem_cons_of_mem y (List.mem_cons_of_mem x (List.mem_append_left _ hu)))),
              ite_eq_right (fun hEq => hYNotA2 (by rw [← hEq]; exact hu))])
      simp only [sumWidth]
      rw [hLogNew y (List.mem_append_right _ List.mem_cons_self), ite_eq_left rfl,
          hLogNew x (List.mem_append_right _ (List.mem_cons_of_mem y List.mem_cons_self)),
          ite_eq_right hNe, hLogX0]
      change sumWidth a7 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0)) (bw - aw) A1 + ((bw - aw) + (aw + sumWidth a7 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0)) (bw - aw) A2)) = m
      rw [hA1S, hA2S]
      rw [hP0Eq, sumWidth_append] at hSP0; simp only [sumWidth, hLogY0] at hSP0
      omega
    · exact (sumWidth_congr (fun u hu => by
        rw [hLogNew u (hSplitEq ▸ List.mem_append_right _ hu),
            ite_eq_right (fun hEq => hYNotQ0' (by rw [← hEq]; exact hu))])).trans hSQ0'
  · rcases split_at_elem hYQ0' with ⟨B1, B2, hQ0'Eq⟩
    have hNDpop := listNoDup_append_left hND0
    have hA_eq : A = P0 ++ B1 ∧ B = B2 := by
      have hEq1 : A ++ y :: B = (P0 ++ B1) ++ y :: B2 := by
        rw [← hPopEq, hQ0'Eq]; simp [List.append_assoc]
      have hL1 : Trusted.MirSemantics.getElem? (A ++ y :: B) A.length = some y := by
        rw [getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
      have hL2 : Trusted.MirSemantics.getElem? (A ++ y :: B) (P0 ++ B1).length = some y := by
        rw [hEq1, getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
      have hLenEq : A.length = (P0 ++ B1).length := (hPopEq ▸ hNDpop) A.length (P0 ++ B1).length y hL1 hL2
      have ⟨hA, hR⟩ := list_append_eq_of_len_eq hEq1 hLenEq
      exact ⟨hA, (List.cons.inj hR).2⟩
    rcases hA_eq with ⟨hAA, hBB⟩; subst A; subst B
    have hSplitEq : P0 ++ (B1 ++ y :: x :: B2) = (P0 ++ B1) ++ y :: x :: B2 := by
      simp [List.append_assoc]
    have hYNotP0 : y ∉ P0 := fun hm =>
      listNoDup_append_disj hNDpop y hm hYQ0'
    have hYNotB1 : y ∉ B1 := fun hm => by
      have hQND := listNoDup_append_right hNDpop
      rw [hQ0'Eq] at hQND
      exact listNoDup_append_disj hQND y hm List.mem_cons_self
    have hYNotB2 : y ∉ B2 := by
      intro hm
      have hQND := listNoDup_append_right hNDpop
      rw [hQ0'Eq] at hQND
      have hYB := listNoDup_append_right hQND
      rcases mem_exists_getElem? hm with ⟨k, hk⟩
      have := hYB 0 (k + 1) y rfl hk; omega
    refine ⟨P0, B1 ++ y :: x :: B2, P1, Q1,
      hSplitEq.symm ▸ hNDNew, hND1,
      fun u => by rw [hSplitEq]; exact hSameNew u,
      fun u hu => hRangeNew u (hSplitEq ▸ hu),
      fun u hu => hPosNew u (hSplitEq ▸ hu),
      by rw [hSplitEq]; exact hTailNew, hT1,
      hSplitEq.symm ▸ hDL0_7, hDL1_7, ?_, ?_, hSP1New, hSQ1New,
      fun h => False.elim (hNewXNeY h)⟩
    · exact (sumWidth_congr (fun u hu => by
        rw [hLogNew u (hSplitEq ▸ List.mem_append_left _ hu),
            ite_eq_right (fun hEq => hYNotP0 (by rw [← hEq]; exact hu))])).trans hSP0
    · rw [sumWidth_append]
      have hB1S : sumWidth a7 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0)) (bw - aw) B1 = sumWidth a0 ptr x y aw bw B1 :=
        sumWidth_congr (fun u hu => by
          rw [hLogNew u (List.mem_append_left _ (List.mem_append_right _ hu)),
              ite_eq_right (fun hEq => hYNotB1 (by rw [← hEq]; exact hu))])
      have hB2S : sumWidth a7 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0)) (bw - aw) B2 = sumWidth a0 ptr x y aw bw B2 :=
        sumWidth_congr (fun u hu => by
          rw [hLogNew u (List.mem_append_right _ (List.mem_cons_of_mem y (List.mem_cons_of_mem x hu))),
              ite_eq_right (fun hEq => hYNotB2 (by rw [← hEq]; exact hu))])
      simp only [sumWidth]
      rw [hLogNew y (List.mem_append_right _ List.mem_cons_self), ite_eq_left rfl,
          hLogNew x (List.mem_append_right _ (List.mem_cons_of_mem y List.mem_cons_self)),
          ite_eq_right hNe, hLogX0]
      change sumWidth a7 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0)) (bw - aw) B1 + ((bw - aw) + (aw + sumWidth a7 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) y (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr x 0 0)) (bw - aw) B2)) = left - aw
      rw [hB1S, hB2S]
      rw [hQ0'Eq, sumWidth_append] at hSQ0'; simp only [sumWidth, hLogY0] at hSQ0'
      omega

/-- **Branch 3 (`x ≠ y`, `aw > bw`) preservation of `ElimListsInv`**: exact mirror of Branch 2
operating on side 1 (`y` inserted after `x`, `x`'s register width reduced to `aw - bw`). -/
theorem elimLists_preserve_aw_gt_bw {a0 a1 a2 a3 a4 a5 a6 a7 : List Allocation} {ptr : PtrVal}
    {nodes x y aw bw word m left : Nat}
    (hEL : ElimListsInv a0 ptr nodes x y aw bw m left)
    (hLeftPos : 0 < left)
    (hNe : x ≠ y) (hGt : bw < aw)
    (hW0 : ArenaLinkUpdated a0 a1 ptr (arenaReadLink a0 ptr y 1 0) 1 1 0)
    (hW1 : ArenaLinkUpdated a1 a2 ptr y 1 0 x)
    (hW2 : ArenaLinkUpdated a2 a3 ptr y 1 1 (arenaReadLink a1 ptr x 1 1))
    (hW3 : ArenaLinkUpdated a3 a4 ptr x 1 1 y)
    (hW4 : (arenaReadLink a1 ptr x 1 1 = 0 ∧ a5 = a4) ∨
           (arenaReadLink a1 ptr x 1 1 ≠ 0 ∧ ArenaLinkUpdated a4 a5 ptr (arenaReadLink a1 ptr x 1 1) 1 0 y))
    (hW5 : ArenaU32Updated a5 a6 ptr y 2 bw)
    (hW6 : ArenaU32Updated a6 a7 ptr y 3 word) :
    let py := arenaReadLink a0 ptr y 1 0
    let nx := arenaReadLink a1 ptr x 1 1
    let new_y := if nx = 0 then y else py
    let new_bw := if nx = 0 then bw else arenaReadWidth a7 ptr py
    ElimListsInv a7 ptr nodes x new_y (aw - bw) new_bw m (left - bw) := by
  dsimp only
  rcases hEL with ⟨P0, Q0, P1, Q1, hND0, hND1, hSame, hRange, hPos, hT0, hT1,
    hDL0, hDL1, hSP0, hSQ0, hSP1, hSQ1, hEqW⟩
  have hQ0Ne : Q0 ≠ [] := by intro h; subst h; unfold sumWidth at hSQ0; omega
  have hQ1Ne : Q1 ≠ [] := by intro h; subst h; unfold sumWidth at hSQ1; omega
  rcases exists_snoc_of_ne_nil hQ0Ne with ⟨Q0', tx, hQ0Eq⟩
  rcases exists_snoc_of_ne_nil hQ1Ne with ⟨Q1', ty, hQ1Eq⟩
  have hTx : tx = x := by rw [hQ0Eq, ← List.append_assoc, listTail_append_singleton] at hT0; exact hT0
  have hTy : ty = y := by rw [hQ1Eq, ← List.append_assoc, listTail_append_singleton] at hT1; exact hT1
  subst tx; subst ty
  rw [hQ1Eq, ← List.append_assoc] at hND1 hDL1
  have hPyEq : arenaReadLink a0 ptr y 1 0 = listTail (P1 ++ Q1') := (doublyLinked_tail_links hDL1).1
  have hYNotPop : y ∉ P1 ++ Q1' := fun h => listNoDup_append_disj hND1 y h List.mem_cons_self
  have hRangePop : ∀ u, u ∈ P1 ++ Q1' → 1 ≤ u ∧ u < nodes := fun u hu =>
    hRange u ((hSame u).mpr (by rw [hQ1Eq, ← List.append_assoc]; exact List.mem_append_left _ hu))
  have hDL1_1 : DoublyLinkedSide a1 ptr 1 (P1 ++ Q1') := by
    rw [hPyEq] at hW0
    exact doublyLinked_pop_tail (by omega) hND1 (fun u hu => (hRangePop u hu).1) hDL1 hW0
  have hXInFull : x ∈ (P1 ++ Q1') ++ [y] := by
    rw [List.append_assoc, ← hQ1Eq]
    exact (hSame x).mp (by rw [hQ0Eq]; exact List.mem_append_right _ (List.mem_append_right _ List.mem_cons_self))
  have hXInPop : x ∈ P1 ++ Q1' := by
    rcases List.mem_append.mp hXInFull with hL | hR
    · exact hL
    · cases hR with
      | head => exact False.elim (hNe rfl)
      | tail _ h => cases h
  rcases split_at_elem hXInPop with ⟨A, B, hPopEq⟩
  have hDL1_1' : DoublyLinkedSide a1 ptr 1 (A ++ x :: B) := by rw [← hPopEq]; exact hDL1_1
  have hNxEq := (doublyLinked_elem_links hDL1_1').2
  have hW4' : (B = [] ∧ a5 = a4) ∨ (∃ b bs, B = b :: bs ∧ ArenaLinkUpdated a4 a5 ptr b 1 0 y) := by
    cases hB : B with
    | nil =>
      rw [hB] at hNxEq
      rcases hW4 with ⟨_, hEq⟩ | ⟨hNe0, _⟩
      · exact Or.inl ⟨rfl, hEq⟩
      · exact False.elim (hNe0 hNxEq)
    | cons b bs =>
      rw [hB] at hNxEq
      have hBPos : 1 ≤ b := (hRangePop b (by rw [hPopEq, hB]; exact List.mem_append_right _ (List.mem_cons_of_mem x List.mem_cons_self))).1
      rcases hW4 with ⟨h0, _⟩ | ⟨_, hUp⟩
      · rw [hNxEq] at h0; simp only [listHead0] at h0; omega
      · rw [hNxEq] at hUp; exact Or.inr ⟨b, bs, rfl, hUp⟩
  have hDL1_5 : DoublyLinkedSide a5 ptr 1 (A ++ x :: y :: B) := by
    rw [hNxEq] at hW2
    exact doublyLinked_insert_after (by omega) (hPopEq ▸ listNoDup_append_left hND1)
      (hPopEq ▸ hYNotPop) (fun u hu => (hRangePop u (hPopEq.symm ▸ hu)).1)
      hDL1_1' hW1 hW2 hW3 hW4'
  have hDL1_7 : DoublyLinkedSide a7 ptr 1 (A ++ x :: y :: B) :=
    doublyLinked_frame_u32 (by omega) hW6 (doublyLinked_frame_u32 (by omega) hW5 hDL1_5)
  have hDL0_7 : DoublyLinkedSide a7 ptr 0 (P0 ++ Q0) := by
    have h1 := doublyLinked_frame_link_other_side (by omega) (by omega) hW0 hDL0
    have h2 := doublyLinked_frame_link_other_side (by omega) (by omega) hW1 h1
    have h3 := doublyLinked_frame_link_other_side (by omega) (by omega) hW2 h2
    have h4 := doublyLinked_frame_link_other_side (by omega) (by omega) hW3 h3
    have h5 : DoublyLinkedSide a5 ptr 0 (P0 ++ Q0) := by
      rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
      · exact h4
      · exact doublyLinked_frame_link_other_side (by omega) (by omega) hUp h4
    exact doublyLinked_frame_u32 (by omega) hW6 (doublyLinked_frame_u32 (by omega) hW5 h5)
  have hTailNew : listTail (A ++ x :: y :: B) =
      if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0 := by
    rw [hNxEq, hPyEq, hPopEq]
    cases hB : B with
    | nil =>
      rw [ite_eq_left (show listHead0 [] = 0 from rfl)]
      have hEq : A ++ x :: [y] = (A ++ [x]) ++ [y] := by simp
      rw [hEq, listTail_append_singleton]
    | cons b bs =>
      have hBPos : 1 ≤ b := (hRangePop b (by rw [hPopEq, hB]; exact List.mem_append_right _ (List.mem_cons_of_mem x List.mem_cons_self))).1
      rw [ite_eq_right (by change b ≠ 0; omega : listHead0 (b :: bs) ≠ 0)]
      have h1 : A ++ x :: y :: (b :: bs) = (A ++ [x, y]) ++ (b :: bs) := by simp
      have h2 : A ++ x :: (b :: bs) = (A ++ [x]) ++ (b :: bs) := by simp
      rw [h1, h2, listTail_append_of_ne_nil (by intro h; cases h),
          listTail_append_of_ne_nil (by intro h; cases h)]
  have hNewYNeX : (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0) ≠ x := by
    rw [hNxEq, hPyEq, hPopEq]
    cases hB : B with
    | nil => rw [ite_eq_left (show listHead0 [] = 0 from rfl)]; exact Ne.symm hNe
    | cons b bs =>
      have hBPos : 1 ≤ b := (hRangePop b (by rw [hPopEq, hB]; exact List.mem_append_right _ (List.mem_cons_of_mem x List.mem_cons_self))).1
      rw [ite_eq_right (by change b ≠ 0; omega : listHead0 (b :: bs) ≠ 0)]
      have h2 : A ++ x :: (b :: bs) = (A ++ [x]) ++ (b :: bs) := by simp
      rw [h2, listTail_append_of_ne_nil (by intro h; cases h)]
      intro hEq
      have hTailInB : listTail (b :: bs) ∈ b :: bs := listTail_mem_of_ne_nil (by intro h; cases h)
      rw [hEq] at hTailInB
      have hNDpop : listNoDup (A ++ x :: (b :: bs)) := by rw [← hB, ← hPopEq]; exact listNoDup_append_left hND1
      have hXB := listNoDup_append_right hNDpop
      rcases mem_exists_getElem? hTailInB with ⟨k, hk⟩
      have := hXB 0 (k + 1) x rfl hk
      omega
  have hRdW7 : ∀ u, arenaReadWidth a7 ptr u = if u = y then bw else arenaReadWidth a0 ptr u := by
    intro u
    have h6 := ArenaU32Updated.lane hW6 u 2 (Or.inl rfl)
    rw [ite_eq_right (by omega)] at h6
    have h5 := ArenaU32Updated.lane hW5 u 2 (Or.inl rfl)
    have h4 : arenaReadWidth a5 ptr u = arenaReadWidth a4 ptr u := by
      rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
      · rfl
      · exact ArenaLinkUpdated.width hUp u
    have h04 : arenaReadWidth a4 ptr u = arenaReadWidth a0 ptr u := by
      rw [ArenaLinkUpdated.width hW3 u, ArenaLinkUpdated.width hW2 u, ArenaLinkUpdated.width hW1 u, ArenaLinkUpdated.width hW0 u]
    change arenaReadWidth a7 ptr u = arenaReadWidth a6 ptr u at h6
    change arenaReadWidth a6 ptr u = (if u = y ∧ 2 = 2 then bw else arenaReadWidth a5 ptr u) at h5
    rw [h6, h5, h4, h04]
    cases Nat.decEq u y with
    | isTrue hEq => rw [ite_eq_left ⟨hEq, rfl⟩, ite_eq_left hEq]
    | isFalse hNeY => rw [ite_eq_right (fun hc => hNeY hc.1), ite_eq_right hNeY]
  have hLogNew : ∀ u, u ∈ P0 ++ Q0 →
      logWidth a7 ptr x
        (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0)
        (aw - bw)
        (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) u =
      if u = x then aw - bw else logWidth a0 ptr x y aw bw u := by
    intro u hu
    have hUPos : 1 ≤ u := (hRange u hu).1
    cases Nat.decEq u x with
    | isTrue hUX =>
      rw [ite_eq_left hUX]
      unfold logWidth
      rw [ite_eq_right (by omega : u ≠ 0), ite_eq_left hUX]
    | isFalse hUX =>
      rw [ite_eq_right hUX]
      unfold logWidth
      rw [ite_eq_right (by omega : u ≠ 0), ite_eq_right (by omega : u ≠ 0), ite_eq_right hUX, ite_eq_right hUX]
      cases Nat.decEq (arenaReadLink a1 ptr x 1 1) 0 with
      | isTrue hNx0 =>
        rw [ite_eq_left hNx0, ite_eq_left hNx0]
        cases Nat.decEq u y with
        | isTrue hUY => rw [ite_eq_left hUY, ite_eq_left hUY]
        | isFalse hUY => rw [ite_eq_right hUY, ite_eq_right hUY, hRdW7 u, ite_eq_right hUY]
      | isFalse hNxNe =>
        rw [ite_eq_right hNxNe, ite_eq_right hNxNe]
        have hPyNeY : arenaReadLink a0 ptr y 1 0 ≠ y := by
          rw [hPyEq, hPopEq]
          intro hEq
          have hIn : listTail (A ++ x :: B) ∈ A ++ x :: B := listTail_mem_of_ne_nil (by intro h; simp at h)
          rw [hEq, ← hPopEq] at hIn
          exact hYNotPop hIn
        cases Nat.decEq u (arenaReadLink a0 ptr y 1 0) with
        | isTrue hUPy =>
          rw [ite_eq_left hUPy, hRdW7 (arenaReadLink a0 ptr y 1 0), ite_eq_right hPyNeY]
          rw [ite_eq_right (by rw [hUPy]; exact hPyNeY), hUPy]
        | isFalse hUPy =>
          rw [ite_eq_right hUPy, hRdW7 u]
  have hNDNew : listNoDup (A ++ x :: y :: B) := by
    have hEq : A ++ x :: y :: B = (A ++ [x]) ++ y :: B := by simp
    rw [hEq]
    apply listNoDup_insert
    · have hEq2 : (A ++ [x]) ++ B = A ++ x :: B := by simp
      rw [hEq2, ← hPopEq]; exact listNoDup_append_left hND1
    · intro hm
      have hEq2 : (A ++ [x]) ++ B = A ++ x :: B := by simp
      rw [hEq2, ← hPopEq] at hm
      exact hYNotPop hm
  have hMemNew : ∀ u, u ∈ A ++ x :: y :: B ↔ u ∈ P1 ++ Q1 := by
    intro u
    rw [hQ1Eq, ← List.append_assoc, hPopEq]
    constructor
    · intro hm
      rcases List.mem_append.mp hm with hA | hR
      · exact List.mem_append_left _ (List.mem_append_left _ hA)
      · cases hR with
        | head => exact List.mem_append_left _ (List.mem_append_right _ List.mem_cons_self)
        | tail _ hR2 =>
          cases hR2 with
          | head => exact List.mem_append_right _ List.mem_cons_self
          | tail _ hB => exact List.mem_append_left _ (List.mem_append_right _ (List.mem_cons_of_mem x hB))
    · intro hm
      rcases List.mem_append.mp hm with hL | hR
      · rcases List.mem_append.mp hL with hA | hXB
        · exact List.mem_append_left _ hA
        · cases hXB with
          | head => exact List.mem_append_right _ List.mem_cons_self
          | tail _ hB => exact List.mem_append_right _ (List.mem_cons_of_mem x (List.mem_cons_of_mem y hB))
      · cases hR with
        | head => exact List.mem_append_right _ (List.mem_cons_of_mem x List.mem_cons_self)
        | tail _ h => cases h
  have hSameNew : ∀ u, u ∈ P0 ++ Q0 ↔ u ∈ A ++ x :: y :: B := fun u =>
    Iff.trans (hSame u) (hMemNew u).symm
  have hPosNew : ∀ u, u ∈ P0 ++ Q0 →
      0 < logWidth a7 ptr x
        (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0)
        (aw - bw)
        (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) u := by
    intro u hu
    rw [hLogNew u hu]
    cases Nat.decEq u x with
    | isTrue hUX => rw [ite_eq_left hUX]; omega
    | isFalse hUX => rw [ite_eq_right hUX]; exact hPos u hu
  have hLogX0 : logWidth a0 ptr x y aw bw x = aw := by
    have hXPos := (hRange x (by rw [hQ0Eq]; exact List.mem_append_right _ (List.mem_append_right _ List.mem_cons_self))).1
    unfold logWidth; rw [ite_eq_right (by omega : x ≠ 0), ite_eq_left rfl]
  have hLogY0 : logWidth a0 ptr x y aw bw y = bw := by
    have hYPos := (hRange y ((hSame y).mpr (by rw [hQ1Eq]; exact List.mem_append_right _ (List.mem_append_right _ List.mem_cons_self)))).1
    unfold logWidth; rw [ite_eq_right (by omega : y ≠ 0), ite_eq_right (Ne.symm hNe), ite_eq_left rfl]
  have hXNotP0 : x ∉ P0 := by
    intro hm
    rw [hQ0Eq, ← List.append_assoc] at hND0
    exact listNoDup_append_disj hND0 x (List.mem_append_left _ hm) List.mem_cons_self
  have hXNotQ0' : x ∉ Q0' := by
    intro hm
    rw [hQ0Eq, ← List.append_assoc] at hND0
    exact listNoDup_append_disj hND0 x (List.mem_append_right _ hm) List.mem_cons_self
  have hSP0New : sumWidth a7 ptr x (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0) (aw - bw) (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) P0 = m := by
    exact (sumWidth_congr (fun u hu => by
      rw [hLogNew u (List.mem_append_left _ hu), ite_eq_right (fun hEq => hXNotP0 (by rw [← hEq]; exact hu))])).trans hSP0
  have hSQ0New : sumWidth a7 ptr x (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0) (aw - bw) (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) Q0 = left - bw := by
    rw [hQ0Eq, sumWidth_append]
    have hQ0'Sum : sumWidth a7 ptr x (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0) (aw - bw) (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) Q0' = sumWidth a0 ptr x y aw bw Q0' :=
      sumWidth_congr (fun u hu => by
        rw [hLogNew u (by rw [hQ0Eq]; exact List.mem_append_right _ (List.mem_append_left _ hu)),
            ite_eq_right (fun hEq => hXNotQ0' (by rw [← hEq]; exact hu))])
    rw [hQ0'Sum]
    have hXSum : sumWidth a7 ptr x (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0) (aw - bw) (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) [x] = aw - bw := by
      simp only [sumWidth]; rw [hLogNew x (by rw [hQ0Eq]; exact List.mem_append_right _ (List.mem_append_right _ List.mem_cons_self)), ite_eq_left rfl, Nat.add_zero]
    rw [hXSum]
    rw [hQ0Eq, sumWidth_append] at hSQ0
    simp only [sumWidth, hLogX0, Nat.add_zero] at hSQ0
    omega
  have hSQ1' : sumWidth a0 ptr x y aw bw Q1' = left - bw := by
    rw [hQ1Eq, sumWidth_append] at hSQ1
    simp only [sumWidth, hLogY0, Nat.add_zero] at hSQ1; omega
  rcases List.mem_append.mp hXInPop with hXP1 | hXQ1'
  · rcases split_at_elem hXP1 with ⟨A1, A2, hP1Eq⟩
    have hNDpop := listNoDup_append_left hND1
    have hA_eq : A = A1 ∧ B = A2 ++ Q1' := by
      have hEq1 : A ++ x :: B = A1 ++ x :: (A2 ++ Q1') := by
        rw [← hPopEq, hP1Eq]; simp [List.append_assoc]
      have hL1 : Trusted.MirSemantics.getElem? (A ++ x :: B) A.length = some x := by
        rw [getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
      have hL2 : Trusted.MirSemantics.getElem? (A ++ x :: B) A1.length = some x := by
        rw [hEq1, getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
      have hLenEq : A.length = A1.length := (hPopEq ▸ hNDpop) A.length A1.length x hL1 hL2
      have ⟨hA, hR⟩ := list_append_eq_of_len_eq hEq1 hLenEq
      exact ⟨hA, (List.cons.inj hR).2⟩
    rcases hA_eq with ⟨hAA, hBB⟩; subst A; subst B
    have hSplitEq : (A1 ++ x :: y :: A2) ++ Q1' = A1 ++ x :: y :: (A2 ++ Q1') := by
      simp [List.append_assoc]
    have hXNotQ1' : x ∉ Q1' := fun hm => listNoDup_append_disj hNDpop x hXP1 hm
    have hXNotA1 : x ∉ A1 := fun hm => by
      have hP1ND := listNoDup_append_left hNDpop
      rw [hP1Eq] at hP1ND
      exact listNoDup_append_disj hP1ND x hm List.mem_cons_self
    have hXNotA2 : x ∉ A2 := by
      intro hm
      have hP1ND := listNoDup_append_left hNDpop
      rw [hP1Eq] at hP1ND
      have hXB := listNoDup_append_right hP1ND
      rcases mem_exists_getElem? hm with ⟨k, hk⟩
      have := hXB 0 (k + 1) x rfl hk; omega
    refine ⟨P0, Q0, A1 ++ x :: y :: A2, Q1',
      hND0, hSplitEq.symm ▸ hNDNew,
      fun u => by rw [hSplitEq]; exact hSameNew u,
      hRange, hPosNew, hT0, by rw [hSplitEq]; exact hTailNew,
      hDL0_7, hSplitEq.symm ▸ hDL1_7, hSP0New, hSQ0New, ?_, ?_,
      fun h => False.elim (hNewYNeX h.symm)⟩
    · rw [sumWidth_append]
      have hA1S : sumWidth a7 ptr x (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0) (aw - bw) (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) A1 = sumWidth a0 ptr x y aw bw A1 :=
        sumWidth_congr (fun u hu => by
          rw [hLogNew u ((hSameNew u).mpr (List.mem_append_left _ hu)),
              ite_eq_right (fun hEq => hXNotA1 (by rw [← hEq]; exact hu))])
      have hA2S : sumWidth a7 ptr x (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0) (aw - bw) (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) A2 = sumWidth a0 ptr x y aw bw A2 :=
        sumWidth_congr (fun u hu => by
          rw [hLogNew u ((hSameNew u).mpr (List.mem_append_right _ (List.mem_cons_of_mem x (List.mem_cons_of_mem y (List.mem_append_left _ hu))))),
              ite_eq_right (fun hEq => hXNotA2 (by rw [← hEq]; exact hu))])
      simp only [sumWidth]
      rw [hLogNew x ((hSameNew x).mpr (List.mem_append_right _ List.mem_cons_self)), ite_eq_left rfl,
          hLogNew y ((hSameNew y).mpr (List.mem_append_right _ (List.mem_cons_of_mem x List.mem_cons_self))),
          ite_eq_right (Ne.symm hNe), hLogY0]
      change sumWidth a7 ptr x (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0) (aw - bw) (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) A1 + ((aw - bw) + (bw + sumWidth a7 ptr x (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0) (aw - bw) (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) A2)) = m
      rw [hA1S, hA2S]
      rw [hP1Eq, sumWidth_append] at hSP1; simp only [sumWidth, hLogX0] at hSP1
      omega
    · exact (sumWidth_congr (fun u hu => by
        rw [hLogNew u ((hSameNew u).mpr (hSplitEq ▸ List.mem_append_right _ hu)),
            ite_eq_right (fun hEq => hXNotQ1' (by rw [← hEq]; exact hu))])).trans hSQ1'
  · rcases split_at_elem hXQ1' with ⟨B1, B2, hQ1'Eq⟩
    have hNDpop := listNoDup_append_left hND1
    have hA_eq : A = P1 ++ B1 ∧ B = B2 := by
      have hEq1 : A ++ x :: B = (P1 ++ B1) ++ x :: B2 := by
        rw [← hPopEq, hQ1'Eq]; simp [List.append_assoc]
      have hL1 : Trusted.MirSemantics.getElem? (A ++ x :: B) A.length = some x := by
        rw [getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
      have hL2 : Trusted.MirSemantics.getElem? (A ++ x :: B) (P1 ++ B1).length = some x := by
        rw [hEq1, getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
      have hLenEq : A.length = (P1 ++ B1).length := (hPopEq ▸ hNDpop) A.length (P1 ++ B1).length x hL1 hL2
      have ⟨hA, hR⟩ := list_append_eq_of_len_eq hEq1 hLenEq
      exact ⟨hA, (List.cons.inj hR).2⟩
    rcases hA_eq with ⟨hAA, hBB⟩; subst A; subst B
    have hSplitEq : P1 ++ (B1 ++ x :: y :: B2) = (P1 ++ B1) ++ x :: y :: B2 := by
      simp [List.append_assoc]
    have hXNotP1 : x ∉ P1 := fun hm => listNoDup_append_disj hNDpop x hm hXQ1'
    have hXNotB1 : x ∉ B1 := fun hm => by
      have hQND := listNoDup_append_right hNDpop
      rw [hQ1'Eq] at hQND
      exact listNoDup_append_disj hQND x hm List.mem_cons_self
    have hXNotB2 : x ∉ B2 := by
      intro hm
      have hQND := listNoDup_append_right hNDpop
      rw [hQ1'Eq] at hQND
      have hXB := listNoDup_append_right hQND
      rcases mem_exists_getElem? hm with ⟨k, hk⟩
      have := hXB 0 (k + 1) x rfl hk; omega
    refine ⟨P0, Q0, P1, B1 ++ x :: y :: B2,
      hND0, hSplitEq.symm ▸ hNDNew,
      fun u => by rw [hSplitEq]; exact hSameNew u,
      hRange, hPosNew, hT0, by rw [hSplitEq]; exact hTailNew,
      hDL0_7, hSplitEq.symm ▸ hDL1_7, hSP0New, hSQ0New, ?_, ?_,
      fun h => False.elim (hNewYNeX h.symm)⟩
    · exact (sumWidth_congr (fun u hu => by
        rw [hLogNew u ((hSameNew u).mpr (hSplitEq ▸ List.mem_append_left _ hu)),
            ite_eq_right (fun hEq => hXNotP1 (by rw [← hEq]; exact hu))])).trans hSP1
    · rw [sumWidth_append]
      have hB1S : sumWidth a7 ptr x (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0) (aw - bw) (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) B1 = sumWidth a0 ptr x y aw bw B1 :=
        sumWidth_congr (fun u hu => by
          rw [hLogNew u ((hSameNew u).mpr (List.mem_append_left _ (List.mem_append_right _ hu))),
              ite_eq_right (fun hEq => hXNotB1 (by rw [← hEq]; exact hu))])
      have hB2S : sumWidth a7 ptr x (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0) (aw - bw) (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) B2 = sumWidth a0 ptr x y aw bw B2 :=
        sumWidth_congr (fun u hu => by
          rw [hLogNew u ((hSameNew u).mpr (List.mem_append_right _ (List.mem_cons_of_mem x (List.mem_cons_of_mem y hu)))),
              ite_eq_right (fun hEq => hXNotB2 (by rw [← hEq]; exact hu))])
      simp only [sumWidth]
      rw [hLogNew x ((hSameNew x).mpr (List.mem_append_right _ List.mem_cons_self)), ite_eq_left rfl,
          hLogNew y ((hSameNew y).mpr (List.mem_append_right _ (List.mem_cons_of_mem x List.mem_cons_self))),
          ite_eq_right (Ne.symm hNe), hLogY0]
      change sumWidth a7 ptr x (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0) (aw - bw) (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) B1 + ((aw - bw) + (bw + sumWidth a7 ptr x (if arenaReadLink a1 ptr x 1 1 = 0 then y else arenaReadLink a0 ptr y 1 0) (aw - bw) (if arenaReadLink a1 ptr x 1 1 = 0 then bw else arenaReadWidth a7 ptr (arenaReadLink a0 ptr y 1 0)) B2)) = left - bw
      rw [hB1S, hB2S]
      rw [hQ1'Eq, sumWidth_append] at hSQ1'; simp only [sumWidth, hLogX0] at hSQ1'
      omega

/-- **Branch 4 (`x ≠ y`, `aw = bw`) preservation of `ElimListsInv`**: popping `x` from side 0,
replacing `y` with `x` on side 0, popping `y` from side 1, and storing `aw` & `word` on `x`
eliminates `y` from both lists and reduces `left` by `aw = bw`. -/
theorem elimLists_preserve_aw_eq_bw {a0 a1 a2 a3 a4 a5 a6 a7 a8 : List Allocation} {ptr : PtrVal}
    {nodes x y aw bw word m left : Nat}
    (hEL : ElimListsInv a0 ptr nodes x y aw bw m left)
    (hLeftPos : 0 < left)
    (hNe : x ≠ y) (hEqAB : aw = bw)
    (hW0 : ArenaLinkUpdated a0 a1 ptr (arenaReadLink a0 ptr x 0 0) 0 1 0)
    (hW1 : ArenaLinkUpdated a1 a2 ptr x 0 0 (arenaReadLink a1 ptr y 0 0))
    (hW2 : ArenaLinkUpdated a2 a3 ptr x 0 1 (arenaReadLink a1 ptr y 0 1))
    (hW3 : ArenaLinkUpdated a3 a4 ptr (arenaReadLink a1 ptr y 0 0) 0 1 x)
    (hW4 : (arenaReadLink a1 ptr y 0 1 = 0 ∧ a5 = a4) ∨
           (arenaReadLink a1 ptr y 0 1 ≠ 0 ∧ ArenaLinkUpdated a4 a5 ptr (arenaReadLink a1 ptr y 0 1) 0 0 x))
    (hW5 : ArenaLinkUpdated a5 a6 ptr (arenaReadLink a5 ptr y 1 0) 1 1 0)
    (hW6 : ArenaU32Updated a6 a7 ptr x 2 aw)
    (hW7 : ArenaU32Updated a7 a8 ptr x 3 word) :
    let px := arenaReadLink a0 ptr x 0 0
    let ny0 := arenaReadLink a1 ptr y 0 1
    let py1 := arenaReadLink a5 ptr y 1 0
    let new_x := if ny0 = 0 then x else px
    let new_aw := if ny0 = 0 then aw else arenaReadWidth a8 ptr px
    let new_bw := arenaReadWidth a8 ptr py1
    ElimListsInv a8 ptr nodes new_x py1 new_aw new_bw m (left - aw) := by
  dsimp only
  subst hEqAB
  rcases hEL with ⟨P0, Q0, P1, Q1, hND0, hND1, hSame, hRange, hPos, hT0, hT1,
    hDL0, hDL1, hSP0, hSQ0, hSP1, hSQ1, hEqW⟩
  have hQ0Ne : Q0 ≠ [] := by intro h; subst h; unfold sumWidth at hSQ0; omega
  have hQ1Ne : Q1 ≠ [] := by intro h; subst h; unfold sumWidth at hSQ1; omega
  rcases exists_snoc_of_ne_nil hQ0Ne with ⟨Q0', tx, hQ0Eq⟩
  rcases exists_snoc_of_ne_nil hQ1Ne with ⟨Q1', ty, hQ1Eq⟩
  have hTx : tx = x := by rw [hQ0Eq, ← List.append_assoc, listTail_append_singleton] at hT0; exact hT0
  have hTy : ty = y := by rw [hQ1Eq, ← List.append_assoc, listTail_append_singleton] at hT1; exact hT1
  subst tx; subst ty
  rw [hQ0Eq, ← List.append_assoc] at hND0 hDL0
  rw [hQ1Eq, ← List.append_assoc] at hND1 hDL1
  have hPxEq : arenaReadLink a0 ptr x 0 0 = listTail (P0 ++ Q0') := (doublyLinked_tail_links hDL0).1
  have hXNotPop0 : x ∉ P0 ++ Q0' := fun h => listNoDup_append_disj hND0 x h List.mem_cons_self
  have hYNotPop1 : y ∉ P1 ++ Q1' := fun h => listNoDup_append_disj hND1 y h List.mem_cons_self
  have hXPos : 1 ≤ x := (hRange x (by rw [hQ0Eq]; exact List.mem_append_right _ (List.mem_append_right _ List.mem_cons_self))).1
  have hRangePop0 : ∀ u, u ∈ P0 ++ Q0' → 1 ≤ u ∧ u < nodes := fun u hu =>
    hRange u (by rw [hQ0Eq, ← List.append_assoc]; exact List.mem_append_left _ hu)
  have hRangePop1 : ∀ u, u ∈ P1 ++ Q1' → 1 ≤ u ∧ u < nodes := fun u hu =>
    hRange u ((hSame u).mpr (by rw [hQ1Eq, ← List.append_assoc]; exact List.mem_append_left _ hu))
  have hDL0_1 : DoublyLinkedSide a1 ptr 0 (P0 ++ Q0') := by
    rw [hPxEq] at hW0
    exact doublyLinked_pop_tail (by omega) hND0 (fun u hu => (hRangePop0 u hu).1) hDL0 hW0
  have hYInPop0 : y ∈ P0 ++ Q0' := by
    have hIn : y ∈ (P0 ++ Q0') ++ [x] := by
      rw [List.append_assoc, ← hQ0Eq]
      exact (hSame y).mpr (by rw [hQ1Eq]; exact List.mem_append_right _ (List.mem_append_right _ List.mem_cons_self))
    rcases List.mem_append.mp hIn with hL | hR
    · exact hL
    · cases hR with
      | head => exact False.elim (hNe rfl)
      | tail _ h => cases h
  rcases split_at_elem hYInPop0 with ⟨A, B, hPop0Eq⟩
  have hDL0_1' : DoublyLinkedSide a1 ptr 0 (A ++ y :: B) := by rw [← hPop0Eq]; exact hDL0_1
  have ⟨hPy0Eq, hNy0Eq⟩ := doublyLinked_elem_links hDL0_1'
  have hW4' : (B = [] ∧ a5 = a4) ∨ (∃ b bs, B = b :: bs ∧ ArenaLinkUpdated a4 a5 ptr b 0 0 x) := by
    cases hB : B with
    | nil =>
      rw [hB] at hNy0Eq
      rcases hW4 with ⟨_, hEq⟩ | ⟨hNe0, _⟩
      · exact Or.inl ⟨rfl, hEq⟩
      · exact False.elim (hNe0 hNy0Eq)
    | cons b bs =>
      rw [hB] at hNy0Eq
      have hBPos : 1 ≤ b := (hRangePop0 b (by rw [hPop0Eq, hB]; exact List.mem_append_right _ (List.mem_cons_of_mem y List.mem_cons_self))).1
      rcases hW4 with ⟨h0, _⟩ | ⟨_, hUp⟩
      · rw [hNy0Eq] at h0; simp only [listHead0] at h0; omega
      · rw [hNy0Eq] at hUp; exact Or.inr ⟨b, bs, rfl, hUp⟩
  have hDL0_5 : DoublyLinkedSide a5 ptr 0 (A ++ x :: B) := by
    rw [hPy0Eq] at hW1 hW3
    rw [hNy0Eq] at hW2
    exact doublyLinked_replace (by omega) (hPop0Eq ▸ listNoDup_append_left hND0)
      (hPop0Eq ▸ hXNotPop0) hXPos (fun u hu => (hRangePop0 u (hPop0Eq.symm ▸ hu)).1)
      hDL0_1' hW1 hW2 hW3 hW4'
  have hDL1_5 : DoublyLinkedSide a5 ptr 1 ((P1 ++ Q1') ++ [y]) := by
    have h1 := doublyLinked_frame_link_other_side (by omega) (by omega) hW0 hDL1
    have h2 := doublyLinked_frame_link_other_side (by omega) (by omega) hW1 h1
    have h3 := doublyLinked_frame_link_other_side (by omega) (by omega) hW2 h2
    have h4 := doublyLinked_frame_link_other_side (by omega) (by omega) hW3 h3
    rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
    · exact h4
    · exact doublyLinked_frame_link_other_side (by omega) (by omega) hUp h4
  have hPy1Eq : arenaReadLink a5 ptr y 1 0 = listTail (P1 ++ Q1') := (doublyLinked_tail_links hDL1_5).1
  have hDL0_8 : DoublyLinkedSide a8 ptr 0 (A ++ x :: B) := by
    have h6 := doublyLinked_frame_link_other_side (by omega) (by omega) hW5 hDL0_5
    exact doublyLinked_frame_u32 (by omega) hW7 (doublyLinked_frame_u32 (by omega) hW6 h6)
  have hDL1_8 : DoublyLinkedSide a8 ptr 1 (P1 ++ Q1') := by
    rw [hPy1Eq] at hW5
    have h6 := doublyLinked_pop_tail (by omega) hND1 (fun u hu => (hRangePop1 u hu).1) hDL1_5 hW5
    exact doublyLinked_frame_u32 (by omega) hW7 (doublyLinked_frame_u32 (by omega) hW6 h6)
  have hTailNew0 : listTail (A ++ x :: B) =
      if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0 := by
    rw [hNy0Eq, hPxEq, hPop0Eq]
    cases hB : B with
    | nil =>
      rw [ite_eq_left (show listHead0 [] = 0 from rfl)]; exact listTail_append_singleton A x
    | cons b bs =>
      have hBPos : 1 ≤ b := (hRangePop0 b (by rw [hPop0Eq, hB]; exact List.mem_append_right _ (List.mem_cons_of_mem y List.mem_cons_self))).1
      rw [ite_eq_right (by change b ≠ 0; omega : listHead0 (b :: bs) ≠ 0)]
      have h1 : A ++ x :: (b :: bs) = (A ++ [x]) ++ (b :: bs) := by simp
      have h2 : A ++ y :: (b :: bs) = (A ++ [y]) ++ (b :: bs) := by simp
      rw [h1, h2, listTail_append_of_ne_nil (by intro h; cases h),
          listTail_append_of_ne_nil (by intro h; cases h)]
  have hRdW8 : ∀ u, arenaReadWidth a8 ptr u = if u = x then aw else arenaReadWidth a0 ptr u := by
    intro u
    have h7 := ArenaU32Updated.lane hW7 u 2 (Or.inl rfl)
    rw [ite_eq_right (by omega)] at h7
    have h6 := ArenaU32Updated.lane hW6 u 2 (Or.inl rfl)
    have h5 : arenaReadWidth a6 ptr u = arenaReadWidth a5 ptr u := ArenaLinkUpdated.width hW5 u
    have h4 : arenaReadWidth a5 ptr u = arenaReadWidth a4 ptr u := by
      rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
      · rfl
      · exact ArenaLinkUpdated.width hUp u
    have h04 : arenaReadWidth a4 ptr u = arenaReadWidth a0 ptr u := by
      rw [ArenaLinkUpdated.width hW3 u, ArenaLinkUpdated.width hW2 u, ArenaLinkUpdated.width hW1 u, ArenaLinkUpdated.width hW0 u]
    change arenaReadWidth a8 ptr u = arenaReadWidth a7 ptr u at h7
    change arenaReadWidth a7 ptr u = (if u = x ∧ 2 = 2 then aw else arenaReadWidth a6 ptr u) at h6
    rw [h7, h6, h5, h4, h04]
    cases Nat.decEq u x with
    | isTrue hEq => rw [ite_eq_left ⟨hEq, rfl⟩, ite_eq_left hEq]
    | isFalse hNeX => rw [ite_eq_right (fun hc => hNeX hc.1), ite_eq_right hNeX]
  have hNDNew0 : listNoDup (A ++ x :: B) :=
    listNoDup_replace (hPop0Eq ▸ listNoDup_append_left hND0) (hPop0Eq ▸ hXNotPop0)
  have hYNotNew0 : y ∉ A ++ x :: B := by
    intro hm
    have hNDpop0 := hPop0Eq ▸ listNoDup_append_left hND0
    rcases List.mem_append.mp hm with hA | hR
    · exact listNoDup_append_disj hNDpop0 y hA List.mem_cons_self
    · cases hR with
      | head => exact hNe rfl
      | tail _ hB =>
        have hYB := listNoDup_append_right hNDpop0
        rcases mem_exists_getElem? hB with ⟨k, hk⟩
        have := hYB 0 (k + 1) y rfl hk; omega
  have hSameNew : ∀ u, u ∈ A ++ x :: B ↔ u ∈ P1 ++ Q1' := by
    intro u
    constructor
    · intro hu
      have hUNeY : u ≠ y := fun hEq => hYNotNew0 (hEq ▸ hu)
      have hInOld0 : u ∈ P0 ++ Q0 := by
        rw [hQ0Eq, ← List.append_assoc, hPop0Eq]
        rcases List.mem_append.mp hu with hA | hR
        · exact List.mem_append_left _ (List.mem_append_left _ hA)
        · cases hR with
          | head => exact List.mem_append_right _ List.mem_cons_self
          | tail _ hB => exact List.mem_append_left _ (List.mem_append_right _ (List.mem_cons_of_mem y hB))
      have hInOld1 : u ∈ (P1 ++ Q1') ++ [y] := by
        rw [List.append_assoc, ← hQ1Eq]; exact (hSame u).mp hInOld0
      rcases List.mem_append.mp hInOld1 with hL | hR
      · exact hL
      · cases hR with
        | head => exact False.elim (hUNeY rfl)
        | tail _ h => cases h
    · intro hu
      have hUNeY : u ≠ y := fun hEq => hYNotPop1 (hEq ▸ hu)
      have hInOld0 : u ∈ (A ++ y :: B) ++ [x] := by
        rw [← hPop0Eq, List.append_assoc, ← hQ0Eq]
        exact (hSame u).mpr (by rw [hQ1Eq, ← List.append_assoc]; exact List.mem_append_left _ hu)
      rcases List.mem_append.mp hInOld0 with hL | hR
      · rcases List.mem_append.mp hL with hA | hYB
        · exact List.mem_append_left _ hA
        · cases hYB with
          | head => exact False.elim (hUNeY rfl)
          | tail _ hB => exact List.mem_append_right _ (List.mem_cons_of_mem x hB)
      · cases hR with
        | head => exact List.mem_append_right _ List.mem_cons_self
        | tail _ h => cases h
  have hRangeNew0 : ∀ u, u ∈ A ++ x :: B → 1 ≤ u ∧ u < nodes := fun u hu =>
    hRangePop1 u ((hSameNew u).mp hu)
  have hNewAwEq : (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0)) =
      arenaReadWidth a8 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) := by
    cases Nat.decEq (arenaReadLink a1 ptr y 0 1) 0 with
    | isTrue h0 => rw [ite_eq_left h0, ite_eq_left h0, hRdW8 x, ite_eq_left rfl]
    | isFalse hNe0 => rw [ite_eq_right hNe0, ite_eq_right hNe0]
  have hLogNew : ∀ u, u ∈ A ++ x :: B →
      logWidth a8 ptr
        (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0)
        (arenaReadLink a5 ptr y 1 0)
        (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0))
        (arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0)) u =
      logWidth a0 ptr x y aw aw u := by
    intro u hu
    have hUPos := (hRangeNew0 u hu).1
    have hUNeY : u ≠ y := fun hEq => hYNotNew0 (hEq ▸ hu)
    unfold logWidth
    rw [ite_eq_right (by omega : u ≠ 0), ite_eq_right (by omega : u ≠ 0), hNewAwEq]
    have hLHS : (if u = (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) then
          arenaReadWidth a8 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0)
        else if u = arenaReadLink a5 ptr y 1 0 then arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0)
        else arenaReadWidth a8 ptr u) = arenaReadWidth a8 ptr u := by
      cases Nat.decEq u (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) with
      | isTrue h1 => rw [ite_eq_left h1, h1]
      | isFalse h1 =>
        rw [ite_eq_right h1]
        cases Nat.decEq u (arenaReadLink a5 ptr y 1 0) with
        | isTrue h2 => rw [ite_eq_left h2, h2]
        | isFalse h2 => rw [ite_eq_right h2]
    rw [hLHS, hRdW8 u]
    cases Nat.decEq u x with
    | isTrue hUX => rw [ite_eq_left hUX, ite_eq_left hUX]
    | isFalse hUX => rw [ite_eq_right hUX, ite_eq_right hUX, ite_eq_right hUNeY]
  have hLogX0 : logWidth a0 ptr x y aw aw x = aw := by
    unfold logWidth; rw [ite_eq_right (by omega : x ≠ 0), ite_eq_left rfl]
  have hLogY0 : logWidth a0 ptr x y aw aw y = aw := by
    have hYPos := (hRange y ((hSame y).mpr (by rw [hQ1Eq]; exact List.mem_append_right _ (List.mem_append_right _ List.mem_cons_self)))).1
    unfold logWidth; rw [ite_eq_right (by omega : y ≠ 0), ite_eq_right (Ne.symm hNe), ite_eq_left rfl]
  have hEqWNew : (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) =
      arenaReadLink a5 ptr y 1 0 →
      (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0)) =
      arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0) := by
    intro hEq; rw [hNewAwEq, hEq]
  have hSP1New : sumWidth a8 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) (arenaReadLink a5 ptr y 1 0) (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0)) (arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0)) P1 = m := by
    rw [sumWidth_congr (fun u hu => hLogNew u ((hSameNew u).mpr (List.mem_append_left _ hu)))]; exact hSP1
  have hSQ1'New : sumWidth a8 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) (arenaReadLink a5 ptr y 1 0) (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0)) (arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0)) Q1' = left - aw := by
    rw [sumWidth_congr (fun u hu => hLogNew u ((hSameNew u).mpr (List.mem_append_right _ hu)))]
    rw [hQ1Eq, sumWidth_append] at hSQ1; simp only [sumWidth, hLogY0, Nat.add_zero] at hSQ1; omega
  have hSQ0' : sumWidth a0 ptr x y aw aw Q0' = left - aw := by
    rw [hQ0Eq, sumWidth_append] at hSQ0; simp only [sumWidth, hLogX0, Nat.add_zero] at hSQ0; omega
  have hPosNew : ∀ u, u ∈ A ++ x :: B →
      0 < logWidth a8 ptr
        (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0)
        (arenaReadLink a5 ptr y 1 0)
        (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0))
        (arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0)) u := by
    intro u hu
    rw [hLogNew u hu]
    exact hPos u ((hSame u).mpr (by rw [hQ1Eq, ← List.append_assoc]; exact List.mem_append_left _ ((hSameNew u).mp hu)))
  rcases List.mem_append.mp hYInPop0 with hYP0 | hYQ0'
  · rcases split_at_elem hYP0 with ⟨A1, A2, hP0Eq⟩
    have hNDpop := listNoDup_append_left hND0
    have hA_eq : A = A1 ∧ B = A2 ++ Q0' := by
      have hEq1 : A ++ y :: B = A1 ++ y :: (A2 ++ Q0') := by
        rw [← hPop0Eq, hP0Eq]; simp [List.append_assoc]
      have hL1 : Trusted.MirSemantics.getElem? (A ++ y :: B) A.length = some y := by
        rw [getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
      have hL2 : Trusted.MirSemantics.getElem? (A ++ y :: B) A1.length = some y := by
        rw [hEq1, getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
      have hLenEq : A.length = A1.length := (hPop0Eq ▸ hNDpop) A.length A1.length y hL1 hL2
      have ⟨hA, hR⟩ := list_append_eq_of_len_eq hEq1 hLenEq
      exact ⟨hA, (List.cons.inj hR).2⟩
    rcases hA_eq with ⟨hAA, hBB⟩; subst A; subst B
    have hSplitEq : (A1 ++ x :: A2) ++ Q0' = A1 ++ x :: (A2 ++ Q0') := by simp [List.append_assoc]
    refine ⟨A1 ++ x :: A2, Q0', P1, Q1',
      hSplitEq.symm ▸ hNDNew0, listNoDup_append_left hND1,
      fun u => by rw [hSplitEq]; exact hSameNew u,
      fun u hu => hRangeNew0 u (hSplitEq ▸ hu),
      fun u hu => hPosNew u (hSplitEq ▸ hu),
      by rw [hSplitEq]; exact hTailNew0, hPy1Eq.symm,
      hSplitEq.symm ▸ hDL0_8, hDL1_8, ?_, ?_, hSP1New, hSQ1'New, hEqWNew⟩
    · rw [sumWidth_append]
      have hA1S : sumWidth a8 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) (arenaReadLink a5 ptr y 1 0) (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0)) (arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0)) A1 = sumWidth a0 ptr x y aw aw A1 :=
        sumWidth_congr (fun u hu => hLogNew u (List.mem_append_left _ hu))
      have hA2S : sumWidth a8 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) (arenaReadLink a5 ptr y 1 0) (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0)) (arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0)) A2 = sumWidth a0 ptr x y aw aw A2 :=
        sumWidth_congr (fun u hu => hLogNew u (List.mem_append_right _ (List.mem_cons_of_mem x (List.mem_append_left _ hu))))
      simp only [sumWidth]
      rw [hLogNew x (List.mem_append_right _ List.mem_cons_self), hLogX0]
      change sumWidth a8 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) (arenaReadLink a5 ptr y 1 0) (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0)) (arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0)) A1 + (aw + sumWidth a8 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) (arenaReadLink a5 ptr y 1 0) (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0)) (arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0)) A2) = m
      rw [hA1S, hA2S]
      rw [hP0Eq, sumWidth_append] at hSP0; simp only [sumWidth, hLogY0] at hSP0
      omega
    · rw [sumWidth_congr (fun u hu => hLogNew u (hSplitEq ▸ List.mem_append_right _ hu))]
      exact hSQ0'
  · rcases split_at_elem hYQ0' with ⟨B1, B2, hQ0'Eq⟩
    have hNDpop := listNoDup_append_left hND0
    have hA_eq : A = P0 ++ B1 ∧ B = B2 := by
      have hEq1 : A ++ y :: B = (P0 ++ B1) ++ y :: B2 := by
        rw [← hPop0Eq, hQ0'Eq]; simp [List.append_assoc]
      have hL1 : Trusted.MirSemantics.getElem? (A ++ y :: B) A.length = some y := by
        rw [getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
      have hL2 : Trusted.MirSemantics.getElem? (A ++ y :: B) (P0 ++ B1).length = some y := by
        rw [hEq1, getElem?_append_right (Nat.le_refl _), Nat.sub_self]; rfl
      have hLenEq : A.length = (P0 ++ B1).length := (hPop0Eq ▸ hNDpop) A.length (P0 ++ B1).length y hL1 hL2
      have ⟨hA, hR⟩ := list_append_eq_of_len_eq hEq1 hLenEq
      exact ⟨hA, (List.cons.inj hR).2⟩
    rcases hA_eq with ⟨hAA, hBB⟩; subst A; subst B
    have hSplitEq : P0 ++ (B1 ++ x :: B2) = (P0 ++ B1) ++ x :: B2 := by simp [List.append_assoc]
    refine ⟨P0, B1 ++ x :: B2, P1, Q1',
      hSplitEq.symm ▸ hNDNew0, listNoDup_append_left hND1,
      fun u => by rw [hSplitEq]; exact hSameNew u,
      fun u hu => hRangeNew0 u (hSplitEq ▸ hu),
      fun u hu => hPosNew u (hSplitEq ▸ hu),
      by rw [hSplitEq]; exact hTailNew0, hPy1Eq.symm,
      hSplitEq.symm ▸ hDL0_8, hDL1_8, ?_, ?_, hSP1New, hSQ1'New, hEqWNew⟩
    · rw [sumWidth_congr (fun u hu => hLogNew u (hSplitEq ▸ List.mem_append_left _ hu))]
      exact hSP0
    · rw [sumWidth_append]
      have hB1S : sumWidth a8 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) (arenaReadLink a5 ptr y 1 0) (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0)) (arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0)) B1 = sumWidth a0 ptr x y aw aw B1 :=
        sumWidth_congr (fun u hu => hLogNew u (List.mem_append_left _ (List.mem_append_right _ hu)))
      have hB2S : sumWidth a8 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) (arenaReadLink a5 ptr y 1 0) (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0)) (arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0)) B2 = sumWidth a0 ptr x y aw aw B2 :=
        sumWidth_congr (fun u hu => hLogNew u (List.mem_append_right _ (List.mem_cons_of_mem x hu)))
      simp only [sumWidth]
      rw [hLogNew x (List.mem_append_right _ List.mem_cons_self), hLogX0]
      change sumWidth a8 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) (arenaReadLink a5 ptr y 1 0) (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0)) (arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0)) B1 + (aw + sumWidth a8 ptr (if arenaReadLink a1 ptr y 0 1 = 0 then x else arenaReadLink a0 ptr x 0 0) (arenaReadLink a5 ptr y 1 0) (if arenaReadLink a1 ptr y 0 1 = 0 then aw else arenaReadWidth a8 ptr (arenaReadLink a0 ptr x 0 0)) (arenaReadWidth a8 ptr (arenaReadLink a5 ptr y 1 0)) B2) = left - aw
      rw [hB1S, hB2S]
      rw [hQ0'Eq, sumWidth_append] at hSQ0'; simp only [sumWidth, hLogY0] at hSQ0'
      omega

end ElimLoop

end

