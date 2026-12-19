module

prelude
public import Init.Data.BitVec.Lemmas
public import Init.Data.Nat.Lemmas
public import Init.Data.List.Lemmas
public import Init.Omega
public import WordIETMirror
public import Spec
public import Captured
public import ElimCore
public import ElimLoop
public import ElimHelpers
public import ElimSteps
public import Anneal.MirWp.V2StepShield
public import Anneal.MirWp.V2ReturnMem
public import Anneal.CallSummaryV2

/-!
# Functional Bridge Proof: `eliminate_narrow_raw` ↔ `WordIETMirror.WordIET`

Proves the end-to-end functional refinement connecting the Anneal-verified raw-pointer
elimination loop (`Captured.body_17`, `eliminate_narrow_raw`) to the Mathlib-free
`WordIETMirror` model (whose byte-identical copy in `research/lean-bwt/LeanBwt/WordIETMirror.lean`
is proved equal to `LeanBwt.WordIET.step` and `LeanBwt.elimToWidth` in `LeanBwt.AnnealBridge`):

1. **Pure `WordIET` laws**:
   - `wordIET_step_four_branches`: explicit 4-branch characterization (`x = y`, `aw < bw`,
     `bw < aw`, `aw = bw`).
   - `step_totalWidth`: one active step decreases `totalWidth` by `min(aw, bw)`.
   - `step_preserves_wf_and_pos`, `elimToWidth_of_le`, `elimToWidth_of_gt`: unfolding laws
     for `WordIET.elimToWidth`.
2. **Concrete `ArenaRepresentsWordIET` preservation**:
   - `arenaRep_frame_tape`: framing across `join_word`'s `TapeOnlyAfterStop`.
   - `arenaRep_step_same_node`, `arenaRep_step_aw_lt_bw`, `arenaRep_step_aw_gt_bw`,
     `arenaRep_step_aw_eq_bw`: all four branches preserve `ArenaRepresentsWordIET` for `st.step`.
   - `arenaRep_flush_exit` & `arenaFlushedRep_extractCaller`: post-loop flush and caller-memory
     extraction preserve `ArenaFlushedRepresentsWordIET`.
3. **MIR loop refinement (`body_17`)**:
   - `eliminate_narrow_iter_refines_wordIET_step`: one non-failing loop iteration (`bb7 → bb7`)
     performs one `WordIET.step` across all four branches.
   - `eliminate_narrow_run_refines_elimToWidth`: strong induction on `left` proves that at loop
     exit (`bb31`) without tape overflow (`failed' = false`), `left' = 0` and the arena
     represents `st.elimToWidth m`.
   - `body17_summary`: end-to-end summary discharging both `Spec.elimLoopPost` and
     `Spec.elimLoopBridgePost` (`Expected.claim`).
-/

set_option maxHeartbeats 200000

@[expose] public section

namespace Bridge

open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp Anneal.CallSummaryV2
open Spec ElimCore ElimLoop ElimHelpers ElimSteps

abbrev WordIET := WordIETMirror.WordIET
abbrev dropLast := WordIETMirror.dropLast
abbrev insertAfter := WordIETMirror.insertAfter
abbrev replaceFirst := WordIETMirror.replaceFirst
abbrev updateFn := @WordIETMirror.updateFn
abbrev ArenaRepresentsWordIET := Spec.ArenaRepresentsWordIET
abbrev ArenaFlushedRepresentsWordIET := Spec.ArenaFlushedRepresentsWordIET

/-! ## Section 1: Pure `WordIET` Laws (`wordIET_step_four_branches`, `step_totalWidth`, `elimToWidth`) -/

theorem nth?_eq_getElem? {α : Type} :
    ∀ (L : List α) (i : Nat), WordIETMirror.nth? L i = Trusted.MirSemantics.getElem? L i
  | [], 0 => rfl
  | [], _ + 1 => rfl
  | _ :: _, 0 => rfl
  | _ :: xs, n + 1 => nth?_eq_getElem? xs n

theorem mirror_listNoDup_iff (L : List Nat) :
    WordIETMirror.listNoDup L ↔ Spec.listNoDup L := by
  constructor
  · intro h i j u hi hj
    exact h i j u (by rw [nth?_eq_getElem?]; exact hi) (by rw [nth?_eq_getElem?]; exact hj)
  · intro h i j u hi hj
    exact h i j u (by rw [← nth?_eq_getElem?]; exact hi) (by rw [← nth?_eq_getElem?]; exact hj)

theorem mirror_listTail_eq (L : List Nat) :
    WordIETMirror.listTail L = Spec.listTail L := by
  unfold WordIETMirror.listTail Spec.listTail
  cases L with
  | nil => rfl
  | cons a as =>
    dsimp only
    rw [nth?_eq_getElem?]
    cases Trusted.MirSemantics.getElem? (a :: as) ((a :: as).length - 1) <;> rfl

theorem wordIET_step_four_branches (st : WordIET)
    (hX : Spec.listTail st.side0 ≠ 0) (hY : Spec.listTail st.side1 ≠ 0) :
    let x := Spec.listTail st.side0
    let y := Spec.listTail st.side1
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
  have hNe0 : ¬ (Spec.listTail st.side0 = 0 ∨ Spec.listTail st.side1 = 0) := by
    intro h; rcases h with h | h; exact hX h; exact hY h
  refine ⟨?_, ?_, ?_, ?_⟩
  · intro hEq
    unfold WordIETMirror.WordIET.step
    dsimp only
    rw [mirror_listTail_eq, mirror_listTail_eq, ite_eq_right hNe0, ite_eq_left hEq]
  · intro hNe hLt
    unfold WordIETMirror.WordIET.step
    dsimp only
    rw [mirror_listTail_eq, mirror_listTail_eq, ite_eq_right hNe0, ite_eq_right hNe, ite_eq_left hLt]
  · intro hNe hGt
    unfold WordIETMirror.WordIET.step
    dsimp only
    rw [mirror_listTail_eq, mirror_listTail_eq, ite_eq_right hNe0, ite_eq_right hNe,
        ite_eq_right (by omega), ite_eq_left hGt]
  · intro hNe hEq
    unfold WordIETMirror.WordIET.step
    dsimp only
    rw [mirror_listTail_eq, mirror_listTail_eq, ite_eq_right hNe0, ite_eq_right hNe,
        ite_eq_right (by omega), ite_eq_right (by omega)]

theorem dropLast_append_singleton :
    ∀ (L : List Nat) (t : Nat), dropLast (L ++ [t]) = L
  | [], _ => rfl
  | [_], _ => rfl
  | a :: b :: rest, t => congrArg (a :: ·) (dropLast_append_singleton (b :: rest) t)

theorem insertAfter_split {A B : List Nat} {y x : Nat} (hNot : y ∉ A) :
    insertAfter y x (A ++ y :: B) = A ++ y :: x :: B := by
  induction A with
  | nil =>
    change (if y = y then y :: x :: B else y :: insertAfter y x B) = y :: x :: B
    rw [ite_eq_left rfl]
  | cons a as ih =>
    have hNe : a ≠ y := fun h => hNot (h ▸ List.mem_cons_self)
    have hNotAs : y ∉ as := fun h => hNot (List.mem_cons_of_mem a h)
    change (if a = y then a :: x :: (as ++ y :: B) else a :: insertAfter y x (as ++ y :: B)) = _
    rw [ite_eq_right hNe, ih hNotAs]
    rfl

theorem replaceFirst_split {A B : List Nat} {y x : Nat} (hNot : y ∉ A) :
    replaceFirst y x (A ++ y :: B) = A ++ x :: B := by
  induction A with
  | nil =>
    change (if y = y then x :: B else y :: replaceFirst y x B) = x :: B
    rw [ite_eq_left rfl]
  | cons a as ih =>
    have hNe : a ≠ y := fun h => hNot (h ▸ List.mem_cons_self)
    have hNotAs : y ∉ as := fun h => hNot (List.mem_cons_of_mem a h)
    change (if a = y then x :: (as ++ y :: B) else a :: replaceFirst y x (as ++ y :: B)) = _
    rw [ite_eq_right hNe, ih hNotAs]
    rfl

theorem listWidth_append (st : WordIET) (A B : List Nat) :
    st.listWidth (A ++ B) = st.listWidth A + st.listWidth B := by
  induction A with
  | nil => simp [WordIETMirror.WordIET.listWidth]
  | cons u us ih =>
    simp only [List.cons_append, WordIETMirror.WordIET.listWidth, ih, Nat.add_assoc]

theorem listWidth_congr {st1 st2 : WordIET} {L : List Nat}
    (h : ∀ u, u ∈ L → st1.width u = st2.width u) :
    st1.listWidth L = st2.listWidth L := by
  induction L with
  | nil => rfl
  | cons u us ih =>
    simp only [WordIETMirror.WordIET.listWidth]
    rw [h u List.mem_cons_self, ih (fun v hv => h v (List.mem_cons_of_mem u hv))]

theorem listWidth_updateFn_notMem {st st' : WordIET} {k v : Nat} {L : List Nat}
    (hW : st'.width = updateFn st.width k v) (hNot : k ∉ L) :
    st'.listWidth L = st.listWidth L := by
  apply listWidth_congr
  intro u hu
  rw [hW]
  change (if u = k then v else st.width u) = st.width u
  have hNe : u ≠ k := fun h => hNot (h ▸ hu)
  rw [ite_eq_right hNe]

theorem step_totalWidth (st : WordIET)
    (hWF : st.WellFormed)
    (hX : Spec.listTail st.side0 ≠ 0) (hY : Spec.listTail st.side1 ≠ 0) :
    let aw := st.width (Spec.listTail st.side0)
    let bw := st.width (Spec.listTail st.side1)
    st.step.totalWidth = st.totalWidth - (if aw < bw then aw else bw) := by
  rcases hWF with ⟨hND0m, hND1m, hSame, _⟩
  have hND0 : Spec.listNoDup st.side0 := (mirror_listNoDup_iff _).mp hND0m
  have h0Ne : st.side0 ≠ [] := by intro h; rw [h] at hX; exact hX rfl
  have h1Ne : st.side1 ≠ [] := by intro h; rw [h] at hY; exact hY rfl
  rcases exists_snoc_of_ne_nil h0Ne with ⟨L0', x, hS0⟩
  rcases exists_snoc_of_ne_nil h1Ne with ⟨L1', y, hS1⟩
  have hTx : Spec.listTail st.side0 = x := by rw [hS0, listTail_append_singleton]
  have hTy : Spec.listTail st.side1 = y := by rw [hS1, listTail_append_singleton]
  have hXNotL0 : x ∉ L0' := fun hm =>
    listNoDup_append_disj (by rw [← hS0]; exact hND0) x hm List.mem_cons_self
  have hFour := wordIET_step_four_branches st hX hY
  dsimp only at hFour ⊢
  rw [hTx, hTy] at hFour ⊢
  have hTot : st.totalWidth = st.listWidth L0' + st.width x := by
    unfold WordIETMirror.WordIET.totalWidth
    rw [hS0, listWidth_append]
    simp [WordIETMirror.WordIET.listWidth]
  cases Nat.decEq x y with
  | isTrue hEq =>
    subst hEq
    rw [hFour.1 rfl, ite_eq_right (Nat.lt_irrefl _), hTot]
    unfold WordIETMirror.WordIET.totalWidth
    dsimp only
    rw [hS0, dropLast_append_singleton]
    have hWL0 : WordIETMirror.WordIET.listWidth
        { side0 := L0', side1 := dropLast st.side1, width := st.width, word := st.word } L0' = st.listWidth L0' :=
      listWidth_congr (fun _ _ => rfl)
    rw [hWL0]
    omega
  | isFalse hNe =>
    have hYIn0 : y ∈ st.side0 := (hSame y).mpr (by rw [hS1]; exact List.mem_append_right _ List.mem_cons_self)
    have hYInL0 : y ∈ L0' := by
      rw [hS0] at hYIn0
      rcases List.mem_append.mp hYIn0 with hL | hR
      · exact hL
      · cases hR with
        | head => exact False.elim (hNe rfl)
        | tail _ h => cases h
    rcases split_at_elem hYInL0 with ⟨A, B, hL0Eq⟩
    have hNDL0 : Spec.listNoDup (A ++ y :: B) := by
      rw [← hL0Eq]; exact listNoDup_append_left (by rw [← hS0]; exact hND0)
    have hYNotA : y ∉ A := fun hm => listNoDup_append_disj hNDL0 y hm List.mem_cons_self
    have hYNotB : y ∉ B := by
      intro hm
      have hYB := listNoDup_append_right hNDL0
      rcases mem_exists_getElem? hm with ⟨k, hk⟩
      have h := hYB 0 (k + 1) y rfl hk
      omega
    have hL0W : st.listWidth L0' = st.listWidth A + st.width y + st.listWidth B := by
      rw [hL0Eq, listWidth_append]
      simp [WordIETMirror.WordIET.listWidth, Nat.add_assoc]
    cases Nat.decLt (st.width x) (st.width y) with
    | isTrue hLt =>
      rw [hFour.2.1 hNe hLt, ite_eq_left hLt, hTot, hL0W]
      unfold WordIETMirror.WordIET.totalWidth
      dsimp only
      rw [hS0, dropLast_append_singleton, hL0Eq, insertAfter_split hYNotA, listWidth_append]
      simp only [WordIETMirror.WordIET.listWidth]
      have hWA : WordIETMirror.WordIET.listWidth
          { side0 := A ++ y :: x :: B, side1 := st.side1,
            width := updateFn st.width y (st.width y - st.width x),
            word := updateFn st.word x (st.word x ++ st.word y) } A = st.listWidth A :=
        listWidth_updateFn_notMem rfl hYNotA
      have hWB : WordIETMirror.WordIET.listWidth
          { side0 := A ++ y :: x :: B, side1 := st.side1,
            width := updateFn st.width y (st.width y - st.width x),
            word := updateFn st.word x (st.word x ++ st.word y) } B = st.listWidth B :=
        listWidth_updateFn_notMem rfl hYNotB
      have hWy : updateFn st.width y (st.width y - st.width x) y = st.width y - st.width x := by
        unfold updateFn WordIETMirror.updateFn; rw [ite_eq_left rfl]
      have hWx : updateFn st.width y (st.width y - st.width x) x = st.width x := by
        unfold updateFn WordIETMirror.updateFn; rw [ite_eq_right hNe]
      change WordIETMirror.WordIET.listWidth
          { side0 := A ++ y :: x :: B, side1 := st.side1,
            width := updateFn st.width y (st.width y - st.width x),
            word := updateFn st.word x (st.word x ++ st.word y) } A +
        (updateFn st.width y (st.width y - st.width x) y +
         (updateFn st.width y (st.width y - st.width x) x +
          WordIETMirror.WordIET.listWidth
          { side0 := A ++ y :: x :: B, side1 := st.side1,
            width := updateFn st.width y (st.width y - st.width x),
            word := updateFn st.word x (st.word x ++ st.word y) } B)) = _
      rw [hWA, hWB, hWy, hWx]
      omega
    | isFalse hNotLt =>
      rw [ite_eq_right hNotLt]
      cases Nat.decLt (st.width y) (st.width x) with
      | isTrue hGt =>
        rw [hFour.2.2.1 hNe hGt, hTot]
        unfold WordIETMirror.WordIET.totalWidth
        dsimp only
        rw [hS0, listWidth_append]
        have hWL0 : WordIETMirror.WordIET.listWidth
            { side0 := L0' ++ [x], side1 := insertAfter x y (dropLast st.side1),
              width := updateFn st.width x (st.width x - st.width y),
              word := updateFn st.word y (st.word x ++ st.word y) } L0' = st.listWidth L0' :=
          listWidth_updateFn_notMem rfl hXNotL0
        have hWx : updateFn st.width x (st.width x - st.width y) x = st.width x - st.width y := by
          unfold updateFn WordIETMirror.updateFn; rw [ite_eq_left rfl]
        change WordIETMirror.WordIET.listWidth
            { side0 := L0' ++ [x], side1 := insertAfter x y (dropLast st.side1),
              width := updateFn st.width x (st.width x - st.width y),
              word := updateFn st.word y (st.word x ++ st.word y) } L0' +
          (updateFn st.width x (st.width x - st.width y) x + 0) = _
        rw [hWL0, hWx]
        omega
      | isFalse hNotGt =>
        have hEqW : st.width x = st.width y := by omega
        rw [hFour.2.2.2 hNe hEqW, hTot, hL0W, hEqW]
        unfold WordIETMirror.WordIET.totalWidth
        dsimp only
        rw [hS0, dropLast_append_singleton, hL0Eq, replaceFirst_split hYNotA, listWidth_append]
        simp only [WordIETMirror.WordIET.listWidth]
        have hWA : WordIETMirror.WordIET.listWidth
            { side0 := A ++ x :: B, side1 := dropLast st.side1,
              width := st.width, word := updateFn st.word x (st.word x ++ st.word y) } A = st.listWidth A :=
          listWidth_congr (fun _ _ => rfl)
        have hWB : WordIETMirror.WordIET.listWidth
            { side0 := A ++ x :: B, side1 := dropLast st.side1,
              width := st.width, word := updateFn st.word x (st.word x ++ st.word y) } B = st.listWidth B :=
          listWidth_congr (fun _ _ => rfl)
        change WordIETMirror.WordIET.listWidth
            { side0 := A ++ x :: B, side1 := dropLast st.side1,
              width := st.width, word := updateFn st.word x (st.word x ++ st.word y) } A +
          (st.width x + WordIETMirror.WordIET.listWidth
            { side0 := A ++ x :: B, side1 := dropLast st.side1,
              width := st.width, word := updateFn st.word x (st.word x ++ st.word y) } B) = _
        rw [hWA, hWB, hEqW]
        omega

theorem step_preserves_wf_and_pos (st : WordIET)
    (hWF : st.WellFormed) (hPos : ∀ u, u ∈ st.side0 → 1 ≤ u) :
    st.step.WellFormed ∧ (∀ u, u ∈ st.step.side0 → 1 ≤ u) := by
  cases hS0Nil : st.side0 with
  | nil =>
    have hX0 : WordIETMirror.listTail st.side0 = 0 := by rw [hS0Nil]; rfl
    have hEq : st.step = st := by
      unfold WordIETMirror.WordIET.step; dsimp only; rw [ite_eq_left (Or.inl hX0)]
    rw [hEq]; exact ⟨hWF, hPos⟩
  | cons a0 as0 =>
    have h0Ne : st.side0 ≠ [] := by rw [hS0Nil]; intro h; cases h
    have h1Ne : st.side1 ≠ [] := by
      intro h1
      have hIn : a0 ∈ st.side1 := (hWF.2.2.1 a0).mp (by rw [hS0Nil]; exact List.mem_cons_self)
      rw [h1] at hIn; cases hIn
    rcases exists_snoc_of_ne_nil h0Ne with ⟨L0', x, hS0⟩
    rcases exists_snoc_of_ne_nil h1Ne with ⟨L1', y, hS1⟩
    have hTx : Spec.listTail st.side0 = x := by rw [hS0, listTail_append_singleton]
    have hTy : Spec.listTail st.side1 = y := by rw [hS1, listTail_append_singleton]
    have hXIn : x ∈ st.side0 := by rw [hS0]; exact List.mem_append_right _ List.mem_cons_self
    have hYIn : y ∈ st.side0 := (hWF.2.2.1 y).mpr (by rw [hS1]; exact List.mem_append_right _ List.mem_cons_self)
    have hXNe0 : Spec.listTail st.side0 ≠ 0 := by rw [hTx]; have := hPos x hXIn; omega
    have hYNe0 : Spec.listTail st.side1 ≠ 0 := by rw [hTy]; have := hPos y hYIn; omega
    rcases hWF with ⟨hND0m, hND1m, hSame, hWPos⟩
    have hND0 : Spec.listNoDup (L0' ++ [x]) := by rw [← hS0]; exact (mirror_listNoDup_iff _).mp hND0m
    have hND1 : Spec.listNoDup (L1' ++ [y]) := by rw [← hS1]; exact (mirror_listNoDup_iff _).mp hND1m
    have hXNotL0 : x ∉ L0' := fun hm => listNoDup_append_disj hND0 x hm List.mem_cons_self
    have hYNotL1 : y ∉ L1' := fun hm => listNoDup_append_disj hND1 y hm List.mem_cons_self
    have hFour := wordIET_step_four_branches st hXNe0 hYNe0
    dsimp only at hFour; rw [hTx, hTy] at hFour
    cases Nat.decEq x y with
    | isTrue hEq =>
      subst hEq
      rw [hFour.1 rfl]; dsimp only
      rw [hS0, hS1, dropLast_append_singleton, dropLast_append_singleton]
      refine ⟨⟨(mirror_listNoDup_iff _).mpr (listNoDup_append_left hND0),
        (mirror_listNoDup_iff _).mpr (listNoDup_append_left hND1), ?_, ?_⟩, ?_⟩
      · intro u
        have hS := hSame u; rw [hS0, hS1] at hS
        constructor
        · intro hu
          have hUNe : u ≠ x := fun h => hXNotL0 (h ▸ hu)
          rcases List.mem_append.mp (hS.mp (List.mem_append_left _ hu)) with hL | hR
          · exact hL
          · cases hR with | head => exact False.elim (hUNe rfl) | tail _ h => cases h
        · intro hu
          have hUNe : u ≠ x := fun h => hYNotL1 (h ▸ hu)
          rcases List.mem_append.mp (hS.mpr (List.mem_append_left _ hu)) with hL | hR
          · exact hL
          · cases hR with | head => exact False.elim (hUNe rfl) | tail _ h => cases h
      · intro u hu; exact hWPos u (by rw [hS0]; exact List.mem_append_left _ hu)
      · intro u hu; exact hPos u (by rw [hS0]; exact List.mem_append_left _ hu)
    | isFalse hNe =>
      have hYInL0 : y ∈ L0' := by
        rw [hS0] at hYIn
        rcases List.mem_append.mp hYIn with hL | hR
        · exact hL
        · cases hR with | head => exact False.elim (hNe rfl) | tail _ h => cases h
      have hXInL1 : x ∈ L1' := by
        have hXIn1 := (hSame x).mp hXIn; rw [hS1] at hXIn1
        rcases List.mem_append.mp hXIn1 with hL | hR
        · exact hL
        · cases hR with | head => exact False.elim (hNe rfl) | tail _ h => cases h
      rcases split_at_elem hYInL0 with ⟨A0, B0, hL0Eq⟩
      rcases split_at_elem hXInL1 with ⟨A1, B1, hL1Eq⟩
      have hNDL0 : Spec.listNoDup (A0 ++ y :: B0) := by rw [← hL0Eq]; exact listNoDup_append_left hND0
      have hNDL1 : Spec.listNoDup (A1 ++ x :: B1) := by rw [← hL1Eq]; exact listNoDup_append_left hND1
      have hYNotA0 : y ∉ A0 := fun hm => listNoDup_append_disj hNDL0 y hm List.mem_cons_self
      have hXNotA1 : x ∉ A1 := fun hm => listNoDup_append_disj hNDL1 x hm List.mem_cons_self
      cases Nat.decLt (st.width x) (st.width y) with
      | isTrue hLt =>
        rw [hFour.2.1 hNe hLt]; dsimp only
        rw [hS0, dropLast_append_singleton, hL0Eq, insertAfter_split hYNotA0]
        have hMem : ∀ u, u ∈ A0 ++ y :: x :: B0 ↔ u ∈ st.side0 := by
          intro u; rw [hS0, hL0Eq]
          simp [List.mem_append, List.mem_cons, or_left_comm, or_comm]
        have hND0' : Spec.listNoDup (A0 ++ y :: x :: B0) := by
          have hSplit : A0 ++ y :: x :: B0 = (A0 ++ [y]) ++ x :: B0 := by simp [List.append_assoc]
          rw [hSplit]
          apply listNoDup_insert
          · rw [List.append_assoc]; exact hNDL0
          · rw [List.append_assoc]; intro hm; exact hXNotL0 (by rw [hL0Eq]; exact hm)
        refine ⟨⟨(mirror_listNoDup_iff _).mpr hND0', hND1m,
          fun u => (hMem u).trans (hSame u), ?_⟩, fun u hu => hPos u ((hMem u).mp hu)⟩
        intro u hu
        change 0 < (if u = y then st.width y - st.width x else st.width u)
        cases Nat.decEq u y with
        | isTrue hEq => rw [ite_eq_left hEq]; omega
        | isFalse hNeU => rw [ite_eq_right hNeU]; exact hWPos u ((hMem u).mp hu)
      | isFalse hNotLt =>
        cases Nat.decLt (st.width y) (st.width x) with
        | isTrue hGt =>
          rw [hFour.2.2.1 hNe hGt]; dsimp only
          rw [hS1, dropLast_append_singleton, hL1Eq, insertAfter_split hXNotA1]
          have hMem1 : ∀ u, u ∈ A1 ++ x :: y :: B1 ↔ u ∈ st.side1 := by
            intro u; rw [hS1, hL1Eq]
            simp [List.mem_append, List.mem_cons, or_left_comm, or_comm]
          have hND1' : Spec.listNoDup (A1 ++ x :: y :: B1) := by
            have hSplit : A1 ++ x :: y :: B1 = (A1 ++ [x]) ++ y :: B1 := by simp [List.append_assoc]
            rw [hSplit]
            apply listNoDup_insert
            · rw [List.append_assoc]; exact hNDL1
            · rw [List.append_assoc]; intro hm; exact hYNotL1 (by rw [hL1Eq]; exact hm)
          refine ⟨⟨hND0m, (mirror_listNoDup_iff _).mpr hND1',
            fun u => (hSame u).trans (hMem1 u).symm, ?_⟩, hPos⟩
          intro u hu
          change 0 < (if u = x then st.width x - st.width y else st.width u)
          cases Nat.decEq u x with
          | isTrue hEq => rw [ite_eq_left hEq]; omega
          | isFalse hNeU => rw [ite_eq_right hNeU]; exact hWPos u hu
        | isFalse hNotGt =>
          have hEqW : st.width x = st.width y := by omega
          rw [hFour.2.2.2 hNe hEqW]; dsimp only
          rw [hS0, hS1, dropLast_append_singleton, dropLast_append_singleton,
              hL0Eq, replaceFirst_split hYNotA0]
          have hYNotB0 : y ∉ B0 := by
            intro hm; have hYB := listNoDup_append_right hNDL0
            rcases mem_exists_getElem? hm with ⟨k, hk⟩
            have := hYB 0 (k + 1) y rfl hk; omega
          have hMem : ∀ u, u ∈ A0 ++ x :: B0 ↔ u ∈ L1' := by
            intro u
            have hS := hSame u; rw [hS0, hS1, hL0Eq] at hS
            constructor
            · intro hu
              have hUNeY : u ≠ y := by
                intro hEqY; subst hEqY
                rcases List.mem_append.mp hu with hA | hR
                · exact hYNotA0 hA
                · cases hR with | head => exact hNe rfl | tail _ hB => exact hYNotB0 hB
              have hIn0 : u ∈ (A0 ++ y :: B0) ++ [x] := by
                rcases List.mem_append.mp hu with hA | hR
                · exact List.mem_append_left _ (List.mem_append_left _ hA)
                · cases hR with
                  | head => exact List.mem_append_right _ List.mem_cons_self
                  | tail _ hB => exact List.mem_append_left _ (List.mem_append_right _ (List.mem_cons_of_mem y hB))
              rcases List.mem_append.mp (hS.mp hIn0) with hL | hR
              · exact hL
              · cases hR with | head => exact False.elim (hUNeY rfl) | tail _ h => cases h
            · intro hu
              have hUNeY : u ≠ y := fun h => hYNotL1 (h ▸ hu)
              rcases List.mem_append.mp (hS.mpr (List.mem_append_left _ hu)) with hL | hR
              · rcases List.mem_append.mp hL with hA | hR'
                · exact List.mem_append_left _ hA
                · cases hR' with
                  | head => exact False.elim (hUNeY rfl)
                  | tail _ hB => exact List.mem_append_right _ (List.mem_cons_of_mem x hB)
              · cases hR with
                | head => exact List.mem_append_right _ List.mem_cons_self
                | tail _ h => cases h
          have hSub0 : ∀ u, u ∈ A0 ++ x :: B0 → u ∈ st.side0 := fun u hu =>
            (hSame u).mpr (by rw [hS1]; exact List.mem_append_left _ ((hMem u).mp hu))
          refine ⟨⟨(mirror_listNoDup_iff _).mpr (listNoDup_replace hNDL0 (by rw [← hL0Eq]; exact hXNotL0)),
            (mirror_listNoDup_iff _).mpr (listNoDup_append_left hND1),
            hMem, fun u hu => hWPos u (hSub0 u hu)⟩, fun u hu => hPos u (hSub0 u hu)⟩

theorem elimLoop_of_le (target : Nat) :
    ∀ (fuel : Nat) (st : WordIET), st.totalWidth ≤ target →
      WordIETMirror.WordIET.elimLoop target fuel st = st
  | 0, _, _ => rfl
  | _ + 1, st, hLe => by
    unfold WordIETMirror.WordIET.elimLoop
    rw [ite_eq_left hLe]

theorem elimLoop_eq_of_ge (target : Nat) (n : Nat) :
    ∀ (st : WordIET) (f1 f2 : Nat),
      st.totalWidth = n →
      st.WellFormed →
      (∀ u, u ∈ st.side0 → 1 ≤ u) →
      n ≤ f1 → n ≤ f2 →
      WordIETMirror.WordIET.elimLoop target f1 st =
        WordIETMirror.WordIET.elimLoop target f2 st := by
  refine Nat.strongRecOn n ?_
  intro k ih st f1 f2 hTot hWF hPos hLe1 hLe2
  cases Nat.decLe st.totalWidth target with
  | isTrue hLe =>
    rw [elimLoop_of_le target f1 st hLe, elimLoop_of_le target f2 st hLe]
  | isFalse hGt =>
    have hKPos : 0 < k := by omega
    cases f1 with
    | zero => omega
    | succ g1 =>
      cases f2 with
      | zero => omega
      | succ g2 =>
        unfold WordIETMirror.WordIET.elimLoop
        rw [ite_eq_right hGt, ite_eq_right hGt]
        have hS0Ne : st.side0 ≠ [] := by
          intro hNil
          have h0 : st.totalWidth = 0 := by unfold WordIETMirror.WordIET.totalWidth; rw [hNil]; rfl
          omega
        have hS1Ne : st.side1 ≠ [] := by
          intro hNil
          cases hS0 : st.side0 with
          | nil => exact hS0Ne hS0
          | cons a _ =>
            have hIn := (hWF.2.2.1 a).mp (by rw [hS0]; exact List.mem_cons_self)
            rw [hNil] at hIn; cases hIn
        have hXIn : Spec.listTail st.side0 ∈ st.side0 := listTail_mem_of_ne_nil hS0Ne
        have hYIn : Spec.listTail st.side1 ∈ st.side0 :=
          (hWF.2.2.1 _).mpr (listTail_mem_of_ne_nil hS1Ne)
        have hXNe0 : Spec.listTail st.side0 ≠ 0 := by have := hPos _ hXIn; omega
        have hYNe0 : Spec.listTail st.side1 ≠ 0 := by have := hPos _ hYIn; omega
        have hStepTot := step_totalWidth st hWF hXNe0 hYNe0
        dsimp only at hStepTot
        have hAwPos : 0 < st.width (Spec.listTail st.side0) := hWF.2.2.2 _ hXIn
        have hBwPos : 0 < st.width (Spec.listTail st.side1) := hWF.2.2.2 _ hYIn
        have hStepLt : st.step.totalWidth < k := by
          rw [hStepTot, hTot]
          cases Nat.decLt (st.width (Spec.listTail st.side0)) (st.width (Spec.listTail st.side1)) with
          | isTrue hL => rw [ite_eq_left hL]; omega
          | isFalse hR => rw [ite_eq_right hR]; omega
        have ⟨hWF', hPos'⟩ := step_preserves_wf_and_pos st hWF hPos
        exact ih st.step.totalWidth hStepLt st.step g1 g2 rfl hWF' hPos' (by omega) (by omega)

theorem elimToWidth_of_le (st : WordIET) (target : Nat) (hLe : st.totalWidth ≤ target) :
    st.elimToWidth target = st :=
  elimLoop_of_le target st.totalWidth st hLe

theorem elimToWidth_of_gt (st : WordIET) (target : Nat)
    (hWF : st.WellFormed) (hPos : ∀ u, u ∈ st.side0 → 1 ≤ u)
    (hGt : target < st.totalWidth) :
    st.elimToWidth target = st.step.elimToWidth target := by
  have hS0Ne : st.side0 ≠ [] := by
    intro hNil
    have h0 : st.totalWidth = 0 := by unfold WordIETMirror.WordIET.totalWidth; rw [hNil]; rfl
    omega
  have hS1Ne : st.side1 ≠ [] := by
    intro hNil
    cases hS0 : st.side0 with
    | nil => exact hS0Ne hS0
    | cons a _ =>
      have hIn := (hWF.2.2.1 a).mp (by rw [hS0]; exact List.mem_cons_self)
      rw [hNil] at hIn; cases hIn
  have hXIn : Spec.listTail st.side0 ∈ st.side0 := listTail_mem_of_ne_nil hS0Ne
  have hYIn : Spec.listTail st.side1 ∈ st.side0 :=
    (hWF.2.2.1 _).mpr (listTail_mem_of_ne_nil hS1Ne)
  have hXNe0 : Spec.listTail st.side0 ≠ 0 := by have := hPos _ hXIn; omega
  have hYNe0 : Spec.listTail st.side1 ≠ 0 := by have := hPos _ hYIn; omega
  have hStepTot := step_totalWidth st hWF hXNe0 hYNe0
  dsimp only at hStepTot
  have hAwPos : 0 < st.width (Spec.listTail st.side0) := hWF.2.2.2 _ hXIn
  have hBwPos : 0 < st.width (Spec.listTail st.side1) := hWF.2.2.2 _ hYIn
  have hStepLt : st.step.totalWidth < st.totalWidth := by
    rw [hStepTot]
    cases Nat.decLt (st.width (Spec.listTail st.side0)) (st.width (Spec.listTail st.side1)) with
    | isTrue hL => rw [ite_eq_left hL]; omega
    | isFalse hR => rw [ite_eq_right hR]; omega
  have ⟨hWF', hPos'⟩ := step_preserves_wf_and_pos st hWF hPos
  unfold WordIETMirror.WordIET.elimToWidth
  have hFuel : st.totalWidth = (st.totalWidth - 1) + 1 := by omega
  conv => lhs; rw [hFuel]; unfold WordIETMirror.WordIET.elimLoop
  rw [ite_eq_right (by omega : ¬ (st.totalWidth ≤ target))]
  exact elimLoop_eq_of_ge target st.step.totalWidth st.step (st.totalWidth - 1) st.step.totalWidth rfl hWF' hPos'
    (by omega) (Nat.le_refl _)

/-! ## Section 2: `ArenaRepresentsWordIET` Framing and 4-Branch Preservation -/

theorem decodeTapeWord_congr_other {a0 a1 : List Allocation} {a v : PtrVal} {w : Nat}
    (hDisj : a.allocId ≠ v.allocId)
    (hOther : ∀ aid, some aid ≠ a.allocId → findAllocation aid a1 = findAllocation aid a0) :
    Spec.decodeTapeWord a1 v w = Spec.decodeTapeWord a0 v w := by
  unfold Spec.decodeTapeWord Spec.readTapeSlice Spec.readU32At
  cases hVid : v.allocId with
  | none => rfl
  | some vid =>
    dsimp only
    rw [hOther vid (by rw [← hVid]; exact Ne.symm hDisj)]

theorem arenaLinkUpdated_word {a0 a1 : List Allocation} {ptr : PtrVal}
    {id side high val : Nat} (h : ArenaLinkUpdated a0 a1 ptr id side high val) (u : Nat) :
    Spec.arenaReadWord a1 ptr u = Spec.arenaReadWord a0 ptr u :=
  (h.2.2 u).2

theorem arenaU32Updated_width_eq {a0 a1 : List Allocation} {ptr : PtrVal}
    {id val : Nat} (h : ArenaU32Updated a0 a1 ptr id 2 val) (u : Nat) :
    Spec.arenaReadWidth a1 ptr u = if u = id then val else Spec.arenaReadWidth a0 ptr u := by
  have hL := h.2.2 u 2 (Or.inl rfl)
  change Spec.arenaReadWidth a1 ptr u = if u = id ∧ (2 : Nat) = 2 then val else Spec.arenaReadWidth a0 ptr u at hL
  simp only [and_true] at hL
  exact hL

theorem arenaU32Updated_width_word {a0 a1 : List Allocation} {ptr : PtrVal}
    {id val : Nat} (h : ArenaU32Updated a0 a1 ptr id 2 val) (u : Nat) :
    Spec.arenaReadWord a1 ptr u = Spec.arenaReadWord a0 ptr u := by
  have hL := h.2.2 u 3 (Or.inr rfl)
  change Spec.arenaReadWord a1 ptr u = if u = id ∧ (3 : Nat) = 2 then val else Spec.arenaReadWord a0 ptr u at hL
  simp only [show (3 : Nat) ≠ 2 by decide, and_false, ↓reduceIte] at hL
  exact hL

theorem arenaU32Updated_word_width {a0 a1 : List Allocation} {ptr : PtrVal}
    {id val : Nat} (h : ArenaU32Updated a0 a1 ptr id 3 val) (u : Nat) :
    Spec.arenaReadWidth a1 ptr u = Spec.arenaReadWidth a0 ptr u := by
  have hL := h.2.2 u 2 (Or.inl rfl)
  change Spec.arenaReadWidth a1 ptr u = if u = id ∧ (2 : Nat) = 3 then val else Spec.arenaReadWidth a0 ptr u at hL
  simp only [show (2 : Nat) ≠ 3 by decide, and_false, ↓reduceIte] at hL
  exact hL

theorem arenaU32Updated_word_eq {a0 a1 : List Allocation} {ptr : PtrVal}
    {id val : Nat} (h : ArenaU32Updated a0 a1 ptr id 3 val) (u : Nat) :
    Spec.arenaReadWord a1 ptr u = if u = id then val else Spec.arenaReadWord a0 ptr u := by
  have hL := h.2.2 u 3 (Or.inr rfl)
  change Spec.arenaReadWord a1 ptr u = if u = id ∧ (3 : Nat) = 3 then val else Spec.arenaReadWord a0 ptr u at hL
  simp only [and_true] at hL
  exact hL

theorem arenaRep_tails_and_words {allocs : List Allocation} {a v : PtrVal}
    {nodes x y aw bw wx wy m left : Nat} {st : WordIET}
    (hRep : ArenaRepresentsWordIET allocs a v nodes x y aw bw wx wy m left st)
    (hLeftPos : 0 < left) :
    1 ≤ x ∧ x < nodes ∧ 1 ≤ y ∧ y < nodes ∧
    st.width x = aw ∧ st.width y = bw ∧
    st.word x = Spec.decodeTapeWord allocs v wx ∧
    st.word y = Spec.decodeTapeWord allocs v wy := by
  rcases hRep with ⟨hWF, hRange, hTx, hTy, _, _, hW, hWrd, hEqXY, hTot⟩
  have hS0Ne : st.side0 ≠ [] := by
    intro hNil
    have h0 : st.totalWidth = 0 := by unfold WordIETMirror.WordIET.totalWidth; rw [hNil]; rfl
    omega
  have hS1Ne : st.side1 ≠ [] := by
    intro hNil
    cases hS0 : st.side0 with
    | nil => exact hS0Ne hS0
    | cons u _ =>
      have hIn := (hWF.2.2.1 u).mp (by rw [hS0]; exact List.mem_cons_self)
      rw [hNil] at hIn; cases hIn
  have hXIn : x ∈ st.side0 := by rw [← hTx]; exact listTail_mem_of_ne_nil hS0Ne
  have hYIn : y ∈ st.side0 := (hWF.2.2.1 y).mpr (by rw [← hTy]; exact listTail_mem_of_ne_nil hS1Ne)
  have ⟨hxLo, hxHi⟩ := hRange x hXIn
  have ⟨hyLo, hyHi⟩ := hRange y hYIn
  have hWxEq : st.width x = aw := by
    rw [hW x hXIn]; unfold Spec.logWidth
    rw [ite_eq_right (by omega : x ≠ 0), ite_eq_left rfl]
  have hWyEq : st.width y = bw := by
    rw [hW y hYIn]; unfold Spec.logWidth
    rw [ite_eq_right (by omega : y ≠ 0)]
    cases Nat.decEq y x with
    | isTrue hEq => rw [ite_eq_left hEq]; exact (hEqXY hEq.symm).1
    | isFalse hNe => rw [ite_eq_right hNe, ite_eq_left rfl]
  have hWrdX : st.word x = Spec.decodeTapeWord allocs v wx := by
    rw [hWrd x hXIn]; unfold Spec.logWord
    rw [ite_eq_right (by omega : x ≠ 0), ite_eq_left rfl]
  have hWrdY : st.word y = Spec.decodeTapeWord allocs v wy := by
    rw [hWrd y hYIn]; unfold Spec.logWord
    rw [ite_eq_right (by omega : y ≠ 0)]
    cases Nat.decEq y x with
    | isTrue hEq => rw [ite_eq_left hEq, (hEqXY hEq.symm).2]
    | isFalse hNe => rw [ite_eq_right hNe, ite_eq_left rfl]
  exact ⟨hxLo, hxHi, hyLo, hyHi, hWxEq, hWyEq, hWrdX, hWrdY⟩

/-- Framing `ArenaRepresentsWordIET` across `join_word` (`TapeOnlyAfterStop`). -/
theorem arenaRep_frame_tape {a0 a1 : List Allocation} {a v : PtrVal}
    {nodes len limit stop stop' x y aw bw wx wy m left : Nat} {st : WordIET}
    (hDisj : a.allocId ≠ v.allocId)
    (hT0 : Spec.TapeInv ⟨a0⟩ v len limit stop)
    (hT1 : Spec.TapeInv ⟨a1⟩ v len limit stop')
    (hFr : Spec.TapeOnlyAfterStop a0 a1 v stop)
    (hAW0 : Spec.ArenaWordsValid a0 a v nodes limit stop)
    (hWxIn : Spec.WordInTape a0 v limit stop wx)
    (hWyIn : Spec.WordInTape a0 v limit stop wy)
    (hRep : ArenaRepresentsWordIET a0 a v nodes x y aw bw wx wy m left st) :
    ArenaRepresentsWordIET a1 a v nodes x y aw bw wx wy m left st := by
  rcases hRep with ⟨hWF, hRange, hTx, hTy, hDL0, hDL1, hW, hWrd, hEqXY, hTot⟩
  refine ⟨hWF, hRange, hTx, hTy,
    tapeOnlyAfterStop_preserves_DoublyLinkedSide hDisj hFr hDL0,
    tapeOnlyAfterStop_preserves_DoublyLinkedSide hDisj hFr hDL1,
    ?_, ?_, hEqXY, hTot⟩
  · intro u hu
    rw [hW u hu]
    unfold Spec.logWidth Spec.arenaReadWidth
    rw [tapeOnlyAfterStop_preserves_readU32At_arena hDisj hFr]
  · intro u hu
    rw [hWrd u hu]
    have hLW : Spec.logWord a1 a x y wx wy u = Spec.logWord a0 a x y wx wy u := by
      unfold Spec.logWord Spec.arenaReadWord
      rw [tapeOnlyAfterStop_preserves_readU32At_arena hDisj hFr]
    rw [hLW]
    have hWIn : Spec.WordInTape a0 v limit stop (Spec.logWord a0 a x y wx wy u) := by
      unfold Spec.logWord
      split
      · exact Or.inl rfl
      · split
        · exact hWxIn
        · split
          · exact hWyIn
          · exact hAW0 u (hRange u hu).2
    exact (tapeOnlyAfterStop_preserves_decodeTapeWord hT0 hT1 hFr hWIn).symm

/-- Branch 1 (`x = y`): `step_same_node` refines `st.step`. -/
theorem arenaRep_step_same_node {a0 a1 a2 : List Allocation} {a v : PtrVal}
    {nodes x aw bw wx wy m left : Nat} {st : WordIET}
    (hDisj : a.allocId ≠ v.allocId)
    (hLeftPos : 0 < left) (hAwLe : aw ≤ left)
    (hUp1 : ArenaLinkUpdated a0 a1 a (Spec.arenaReadLink a0 a x 0 0) 0 1 0)
    (hUp2 : ArenaLinkUpdated a1 a2 a (Spec.arenaReadLink a0 a x 1 0) 1 1 0)
    (hRep : ArenaRepresentsWordIET a0 a v nodes x x aw bw wx wy m left st) :
    let px := Spec.arenaReadLink a0 a x 0 0
    let py := Spec.arenaReadLink a0 a x 1 0
    ArenaRepresentsWordIET a2 a v nodes px py
      (Spec.arenaReadWidth a2 a px) (Spec.arenaReadWidth a2 a py)
      (Spec.arenaReadWord a2 a px) (Spec.arenaReadWord a2 a py) m (left - aw) st.step := by
  have hRepC := hRep
  have ⟨hxLo, _, _, _, hWxE, _, _, _⟩ := arenaRep_tails_and_words hRep hLeftPos
  rcases hRep with ⟨hWF, hRange, hTx, hTy, hDL0, hDL1, hW, hWrd, hEqXY, hTot⟩
  have hS0Ne : st.side0 ≠ [] := by
    intro hNil; rw [hNil] at hTx; change 0 = x at hTx; omega
  have hS1Ne : st.side1 ≠ [] := by
    intro hNil; rw [hNil] at hTy; change 0 = x at hTy; omega
  rcases exists_snoc_of_ne_nil hS0Ne with ⟨L0', tx, hS0⟩
  rcases exists_snoc_of_ne_nil hS1Ne with ⟨L1', ty, hS1⟩
  have hTx' : tx = x := by rw [hS0, listTail_append_singleton] at hTx; exact hTx
  have hTy' : ty = x := by rw [hS1, listTail_append_singleton] at hTy; exact hTy
  subst tx; subst ty
  have hXNe0 : Spec.listTail st.side0 ≠ 0 := by rw [hTx]; omega
  have hYNe0 : Spec.listTail st.side1 ≠ 0 := by rw [hTy]; omega
  have hFour := wordIET_step_four_branches st hXNe0 hYNe0
  dsimp only at hFour; rw [hTx, hTy] at hFour
  have hStepEq := hFour.1 rfl
  have ⟨hWF', hPos'⟩ := step_preserves_wf_and_pos st hWF (fun u hu => (hRange u hu).1)
  have hStepTot := step_totalWidth st hWF hXNe0 hYNe0
  dsimp only at hStepTot; rw [hTx, hTy, hWxE, ite_eq_right (Nat.lt_irrefl _)] at hStepTot
  have hND0 : Spec.listNoDup (L0' ++ [x]) := by rw [← hS0]; exact (mirror_listNoDup_iff _).mp hWF.1
  have hND1 : Spec.listNoDup (L1' ++ [x]) := by rw [← hS1]; exact (mirror_listNoDup_iff _).mp hWF.2.1
  have hXNotL0 : x ∉ L0' := fun hm => listNoDup_append_disj hND0 x hm List.mem_cons_self
  have hDL0' : Spec.DoublyLinkedSide a0 a 0 (L0' ++ [x]) := by rw [← hS0]; exact hDL0
  have hDL1' : Spec.DoublyLinkedSide a0 a 1 (L1' ++ [x]) := by rw [← hS1]; exact hDL1
  have hPxEq : Spec.arenaReadLink a0 a x 0 0 = Spec.listTail L0' := (doublyLinked_tail_links hDL0').1
  have hPyEq : Spec.arenaReadLink a0 a x 1 0 = Spec.listTail L1' := (doublyLinked_tail_links hDL1').1
  have hDL0_1 : Spec.DoublyLinkedSide a1 a 0 L0' :=
    doublyLinked_pop_tail (by decide) hND0 (fun u hu => (hRange u (by rw [hS0]; exact List.mem_append_left _ hu)).1)
      hDL0' (by rw [← hPxEq]; exact hUp1)
  have hDL0_2 : Spec.DoublyLinkedSide a2 a 0 L0' :=
    doublyLinked_frame_link_other_side (by decide) (by decide) hUp2 hDL0_1
  have hDL1_1 : Spec.DoublyLinkedSide a1 a 1 (L1' ++ [x]) :=
    doublyLinked_frame_link_other_side (by decide) (by decide) hUp1 hDL1'
  have hDL1_2 : Spec.DoublyLinkedSide a2 a 1 L1' :=
    doublyLinked_pop_tail (by decide) hND1
      (fun u hu => (hRange u ((hWF.2.2.1 u).mpr (by rw [hS1]; exact List.mem_append_left _ hu))).1)
      hDL1_1 (by rw [← hPyEq]; exact hUp2)
  have hWidthEq : ∀ u, Spec.arenaReadWidth a2 a u = Spec.arenaReadWidth a0 a u :=
    fun u => (ArenaLinkUpdated.width hUp2 u).trans (ArenaLinkUpdated.width hUp1 u)
  have hWordEq : ∀ u, Spec.arenaReadWord a2 a u = Spec.arenaReadWord a0 a u :=
    fun u => (arenaLinkUpdated_word hUp2 u).trans (arenaLinkUpdated_word hUp1 u)
  have hDecEq : ∀ w, Spec.decodeTapeWord a2 v w = Spec.decodeTapeWord a0 v w := fun w =>
    (decodeTapeWord_congr_other hDisj hUp2.1).trans (decodeTapeWord_congr_other hDisj hUp1.1)
  have hSide0 : st.step.side0 = L0' := by rw [hStepEq]; dsimp only; rw [hS0, dropLast_append_singleton]
  have hSide1 : st.step.side1 = L1' := by rw [hStepEq]; dsimp only; rw [hS1, dropLast_append_singleton]
  dsimp only
  refine ⟨hWF', fun u hu => hRange u (by rw [hSide0] at hu; rw [hS0]; exact List.mem_append_left _ hu),
    by rw [hSide0, hPxEq], by rw [hSide1, hPyEq],
    by rw [hSide0]; exact hDL0_2, by rw [hSide1]; exact hDL1_2,
    ?_, ?_, fun hEq => by rw [hEq]; exact ⟨rfl, rfl⟩, by omega⟩
  · intro u hu
    rw [hSide0] at hu
    have huIn : u ∈ st.side0 := by rw [hS0]; exact List.mem_append_left _ hu
    have hUNe0 : u ≠ 0 := by have := (hRange u huIn).1; omega
    have hUNeX : u ≠ x := fun h => hXNotL0 (h ▸ hu)
    have hStW : st.step.width u = st.width u := by rw [hStepEq]
    rw [hStW, hW u huIn]
    unfold Spec.logWidth
    rw [ite_eq_right hUNe0, ite_eq_right hUNeX, ite_eq_right hUNeX, ite_eq_right hUNe0]
    cases Nat.decEq u (Spec.arenaReadLink a0 a x 0 0) with
    | isTrue hU => rw [ite_eq_left hU, ← hU, hWidthEq]
    | isFalse hU =>
      rw [ite_eq_right hU]
      cases Nat.decEq u (Spec.arenaReadLink a0 a x 1 0) with
      | isTrue hU' => rw [ite_eq_left hU', ← hU', hWidthEq]
      | isFalse hU' => rw [ite_eq_right hU', hWidthEq]
  · intro u hu
    rw [hSide0] at hu
    have huIn : u ∈ st.side0 := by rw [hS0]; exact List.mem_append_left _ hu
    have hUNe0 : u ≠ 0 := by have := (hRange u huIn).1; omega
    have hUNeX : u ≠ x := fun h => hXNotL0 (h ▸ hu)
    have hStW : st.step.word u = st.word u := by rw [hStepEq]
    rw [hStW, hWrd u huIn, hDecEq]
    congr 1
    unfold Spec.logWord
    rw [ite_eq_right hUNe0, ite_eq_right hUNeX, ite_eq_right hUNeX, ite_eq_right hUNe0]
    cases Nat.decEq u (Spec.arenaReadLink a0 a x 0 0) with
    | isTrue hU => rw [ite_eq_left hU, ← hU, hWordEq]
    | isFalse hU =>
      rw [ite_eq_right hU]
      cases Nat.decEq u (Spec.arenaReadLink a0 a x 1 0) with
      | isTrue hU' => rw [ite_eq_left hU', ← hU', hWordEq]
      | isFalse hU' => rw [ite_eq_right hU', hWordEq]

/-- Branch 2 (`x ≠ y`, `aw < bw`): `step_aw_lt_bw` refines `st.step`. -/
theorem arenaRep_step_aw_lt_bw {a0 a1 a2 a3 a4 a5 a6 a7 : List Allocation} {a v : PtrVal}
    {nodes x y aw bw wx wy word m left : Nat} {st : WordIET}
    (hDisj : a.allocId ≠ v.allocId)
    (hLeftPos : 0 < left) (hNe : x ≠ y) (hLt : aw < bw) (hAwLe : aw ≤ left)
    (hDecWord : Spec.decodeTapeWord a0 v word = st.word x ++ st.word y)
    (hW0 : ArenaLinkUpdated a0 a1 a (Spec.arenaReadLink a0 a x 0 0) 0 1 0)
    (hW1 : ArenaLinkUpdated a1 a2 a x 0 0 y)
    (hW2 : ArenaLinkUpdated a2 a3 a x 0 1 (Spec.arenaReadLink a1 a y 0 1))
    (hW3 : ArenaLinkUpdated a3 a4 a y 0 1 x)
    (hW4 : (Spec.arenaReadLink a1 a y 0 1 = 0 ∧ a5 = a4) ∨
           (Spec.arenaReadLink a1 a y 0 1 ≠ 0 ∧ ArenaLinkUpdated a4 a5 a (Spec.arenaReadLink a1 a y 0 1) 0 0 x))
    (hW5 : ArenaU32Updated a5 a6 a x 2 aw)
    (hW6 : ArenaU32Updated a6 a7 a x 3 word)
    (hRep : ArenaRepresentsWordIET a0 a v nodes x y aw bw wx wy m left st) :
    let px := Spec.arenaReadLink a0 a x 0 0
    let ny := Spec.arenaReadLink a1 a y 0 1
    let nx := if ny = 0 then x else px
    let naw := if ny = 0 then aw else Spec.arenaReadWidth a7 a px
    let nwx := if ny = 0 then word else Spec.arenaReadWord a7 a px
    ArenaRepresentsWordIET a7 a v nodes nx y naw (bw - aw) nwx wy m (left - aw) st.step := by
  have ⟨hxLo, _, hyLo, _, hWxE, hWyE, _, _⟩ := arenaRep_tails_and_words hRep hLeftPos
  rcases hRep with ⟨hWF, hRange, hTx, hTy, hDL0, hDL1, hW, hWrd, _, hTot⟩
  have hS0Ne : st.side0 ≠ [] := by intro h; rw [h] at hTx; change 0 = x at hTx; omega
  have hS1Ne : st.side1 ≠ [] := by intro h; rw [h] at hTy; change 0 = y at hTy; omega
  rcases exists_snoc_of_ne_nil hS0Ne with ⟨L0', tx, hS0⟩
  rcases exists_snoc_of_ne_nil hS1Ne with ⟨L1', ty, hS1⟩
  have hTx' : tx = x := by rw [hS0, listTail_append_singleton] at hTx; exact hTx
  have hTy' : ty = y := by rw [hS1, listTail_append_singleton] at hTy; exact hTy
  subst tx; subst ty
  have hXNe0 : Spec.listTail st.side0 ≠ 0 := by rw [hTx]; omega
  have hYNe0 : Spec.listTail st.side1 ≠ 0 := by rw [hTy]; omega
  have hFour := wordIET_step_four_branches st hXNe0 hYNe0
  dsimp only at hFour; rw [hTx, hTy, hWxE, hWyE] at hFour
  have hStepEq := hFour.2.1 hNe hLt
  have ⟨hWF', _⟩ := step_preserves_wf_and_pos st hWF (fun u hu => (hRange u hu).1)
  have hStepTot := step_totalWidth st hWF hXNe0 hYNe0
  dsimp only at hStepTot; rw [hTx, hTy, hWxE, hWyE, ite_eq_left hLt] at hStepTot
  have hND0 : Spec.listNoDup (L0' ++ [x]) := by rw [← hS0]; exact (mirror_listNoDup_iff _).mp hWF.1
  have hXNotL0 : x ∉ L0' := fun hm => listNoDup_append_disj hND0 x hm List.mem_cons_self
  have hYInL0 : y ∈ L0' := by
    have hIn : y ∈ st.side0 := (hWF.2.2.1 y).mpr (by rw [hS1]; exact List.mem_append_right _ List.mem_cons_self)
    rw [hS0] at hIn
    rcases List.mem_append.mp hIn with hL | hR
    · exact hL
    · cases hR with | head => exact False.elim (hNe rfl) | tail _ h => cases h
  rcases split_at_elem hYInL0 with ⟨A, B, hL0Eq⟩
  have hNDL0 : Spec.listNoDup (A ++ y :: B) := by rw [← hL0Eq]; exact listNoDup_append_left hND0
  have hYNotA : y ∉ A := fun hm => listNoDup_append_disj hNDL0 y hm List.mem_cons_self
  have hYNotB : y ∉ B := by
    intro hm; have hYB := listNoDup_append_right hNDL0
    rcases mem_exists_getElem? hm with ⟨k, hk⟩
    have := hYB 0 (k + 1) y rfl hk; omega
  have hSide0 : st.step.side0 = A ++ y :: x :: B := by
    rw [hStepEq]; dsimp only; rw [hS0, dropLast_append_singleton, hL0Eq, insertAfter_split hYNotA]
  have hSide1 : st.step.side1 = st.side1 := by rw [hStepEq]
  have hDL0_0 : Spec.DoublyLinkedSide a0 a 0 (L0' ++ [x]) := by rw [← hS0]; exact hDL0
  have hPxEq : Spec.arenaReadLink a0 a x 0 0 = Spec.listTail L0' := (doublyLinked_tail_links hDL0_0).1
  have hDL0_1 : Spec.DoublyLinkedSide a1 a 0 (A ++ y :: B) := by
    rw [← hL0Eq]
    exact doublyLinked_pop_tail (by decide) hND0
      (fun u hu => (hRange u (by rw [hS0]; exact List.mem_append_left _ hu)).1)
      hDL0_0 (by rw [← hPxEq]; exact hW0)
  have hNyEq : Spec.arenaReadLink a1 a y 0 1 = listHead0 B := (doublyLinked_elem_links hDL0_1).2
  have hW4' : (B = [] ∧ a5 = a4) ∨ (∃ b bs, B = b :: bs ∧ ArenaLinkUpdated a4 a5 a b 0 0 x) := by
    cases hB : B with
    | nil =>
      rw [hB] at hNyEq
      rcases hW4 with ⟨_, hEq⟩ | ⟨hNe', _⟩
      · exact Or.inl ⟨rfl, hEq⟩
      · exact False.elim (hNe' hNyEq)
    | cons b bs =>
      rw [hB] at hNyEq
      have hbPos : 1 ≤ b := (hRange b (by rw [hS0, hL0Eq, hB]; exact List.mem_append_left _ (List.mem_append_right _ (List.mem_cons_of_mem y List.mem_cons_self)))).1
      rcases hW4 with ⟨h0, _⟩ | ⟨_, hUp⟩
      · rw [hNyEq] at h0; change b = 0 at h0; omega
      · rw [hNyEq] at hUp; exact Or.inr ⟨b, bs, rfl, hUp⟩
  have hDL0_5 : Spec.DoublyLinkedSide a5 a 0 (A ++ y :: x :: B) :=
    doublyLinked_insert_after (by decide) hNDL0 (by rw [← hL0Eq]; exact hXNotL0)
      (fun u hu => (hRange u (by rw [hS0, hL0Eq]; exact List.mem_append_left _ hu)).1)
      hDL0_1 hW1 (by rw [← hNyEq]; exact hW2) hW3 hW4'
  have hDL0_7 : Spec.DoublyLinkedSide a7 a 0 (A ++ y :: x :: B) :=
    doublyLinked_frame_u32 (by decide) hW6 (doublyLinked_frame_u32 (by decide) hW5 hDL0_5)
  have hDL1_4 : Spec.DoublyLinkedSide a4 a 1 st.side1 :=
    doublyLinked_frame_link_other_side (by decide) (by decide) hW3
      (doublyLinked_frame_link_other_side (by decide) (by decide) hW2
        (doublyLinked_frame_link_other_side (by decide) (by decide) hW1
          (doublyLinked_frame_link_other_side (by decide) (by decide) hW0 hDL1)))
  have hDL1_5 : Spec.DoublyLinkedSide a5 a 1 st.side1 := by
    rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
    · exact hDL1_4
    · exact doublyLinked_frame_link_other_side (by decide) (by decide) hUp hDL1_4
  have hDL1_7 : Spec.DoublyLinkedSide a7 a 1 st.side1 :=
    doublyLinked_frame_u32 (by decide) hW6 (doublyLinked_frame_u32 (by decide) hW5 hDL1_5)
  have hW5_0 : ∀ u, Spec.arenaReadWidth a5 a u = Spec.arenaReadWidth a0 a u := fun u => by
    have h4 : Spec.arenaReadWidth a4 a u = Spec.arenaReadWidth a0 a u :=
      (ArenaLinkUpdated.width hW3 u).trans ((ArenaLinkUpdated.width hW2 u).trans
        ((ArenaLinkUpdated.width hW1 u).trans (ArenaLinkUpdated.width hW0 u)))
    rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
    · exact h4
    · exact (ArenaLinkUpdated.width hUp u).trans h4
  have hWrd5_0 : ∀ u, Spec.arenaReadWord a5 a u = Spec.arenaReadWord a0 a u := fun u => by
    have h4 : Spec.arenaReadWord a4 a u = Spec.arenaReadWord a0 a u :=
      (arenaLinkUpdated_word hW3 u).trans ((arenaLinkUpdated_word hW2 u).trans
        ((arenaLinkUpdated_word hW1 u).trans (arenaLinkUpdated_word hW0 u)))
    rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
    · exact h4
    · exact (arenaLinkUpdated_word hUp u).trans h4
  have hW7 : ∀ u, Spec.arenaReadWidth a7 a u = if u = x then aw else Spec.arenaReadWidth a0 a u := fun u => by
    rw [arenaU32Updated_word_width hW6 u, arenaU32Updated_width_eq hW5 u, hW5_0 u]
  have hWrd7 : ∀ u, Spec.arenaReadWord a7 a u = if u = x then word else Spec.arenaReadWord a0 a u := fun u => by
    rw [arenaU32Updated_word_eq hW6 u, arenaU32Updated_width_word hW5 u, hWrd5_0 u]
  have hDec7 : ∀ w, Spec.decodeTapeWord a7 v w = Spec.decodeTapeWord a0 v w := fun w => by
    have h4 : Spec.decodeTapeWord a4 v w = Spec.decodeTapeWord a0 v w :=
      (decodeTapeWord_congr_other hDisj hW3.1).trans
        ((decodeTapeWord_congr_other hDisj hW2.1).trans
          ((decodeTapeWord_congr_other hDisj hW1.1).trans (decodeTapeWord_congr_other hDisj hW0.1)))
    have h5 : Spec.decodeTapeWord a5 v w = Spec.decodeTapeWord a0 v w := by
      rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
      · exact h4
      · exact (decodeTapeWord_congr_other hDisj hUp.1).trans h4
    exact (decodeTapeWord_congr_other hDisj hW6.1).trans
      ((decodeTapeWord_congr_other hDisj hW5.1).trans h5)
  have hNyZeroIff : Spec.arenaReadLink a1 a y 0 1 = 0 ↔ B = [] := by
    rw [hNyEq]
    cases hB : B with
    | nil => simp [listHead0]
    | cons b bs =>
      have hbPos : 1 ≤ b := (hRange b (by rw [hS0, hL0Eq, hB]; exact List.mem_append_left _ (List.mem_append_right _ (List.mem_cons_of_mem y List.mem_cons_self)))).1
      simp [listHead0]; omega
  have hNxTail : Spec.listTail (A ++ y :: x :: B) =
      if Spec.arenaReadLink a1 a y 0 1 = 0 then x else Spec.arenaReadLink a0 a x 0 0 := by
    cases hB : B with
    | nil =>
      have h0 : Spec.arenaReadLink a1 a y 0 1 = 0 := hNyZeroIff.mpr hB
      rw [ite_eq_left h0]
      have hSplit : A ++ [y, x] = (A ++ [y]) ++ [x] := by simp [List.append_assoc]
      rw [hSplit, listTail_append_singleton]
    | cons b bs =>
      have hNe0 : Spec.arenaReadLink a1 a y 0 1 ≠ 0 := fun h => by have := hNyZeroIff.mp h; rw [hB] at this; cases this
      rw [ite_eq_right hNe0, hPxEq, hL0Eq, hB]
      have h1 : A ++ y :: x :: b :: bs = (A ++ [y, x]) ++ (b :: bs) := by simp [List.append_assoc]
      have h2 : A ++ y :: b :: bs = (A ++ [y]) ++ (b :: bs) := by simp [List.append_assoc]
      rw [h1, h2, listTail_append_of_ne_nil (by intro h; cases h), listTail_append_of_ne_nil (by intro h; cases h)]
  have hNxNeY : (if Spec.arenaReadLink a1 a y 0 1 = 0 then x else Spec.arenaReadLink a0 a x 0 0) ≠ y := by
    cases hB : B with
    | nil => rw [ite_eq_left (hNyZeroIff.mpr hB)]; exact hNe
    | cons b bs =>
      have hNe0 : Spec.arenaReadLink a1 a y 0 1 ≠ 0 := fun h => by have := hNyZeroIff.mp h; rw [hB] at this; cases this
      rw [ite_eq_right hNe0, hPxEq, hL0Eq, hB]
      have h2 : A ++ y :: b :: bs = (A ++ [y]) ++ (b :: bs) := by simp [List.append_assoc]
      rw [h2, listTail_append_of_ne_nil (by intro h; cases h)]
      intro hEq
      exact hYNotB (by rw [hB, ← hEq]; exact listTail_mem_of_ne_nil (by intro h; cases h))
  have hPxNeX : Spec.arenaReadLink a1 a y 0 1 ≠ 0 → Spec.arenaReadLink a0 a x 0 0 ≠ x := by
    intro hNe0
    have hBNe : B ≠ [] := fun h => hNe0 (hNyZeroIff.mpr h)
    rw [hPxEq, hL0Eq]
    have hIn : Spec.listTail (A ++ y :: B) ∈ L0' := by
      rw [hL0Eq]; exact listTail_mem_of_ne_nil (by intro h; cases A <;> cases h)
    intro hEq; exact hXNotL0 (hEq ▸ hIn)
  have hSub0 : ∀ u, u ∈ A ++ y :: x :: B → u ∈ st.side0 := fun u hu => by
    rw [hS0, hL0Eq]
    rcases List.mem_append.mp hu with hA | hR
    · exact List.mem_append_left _ (List.mem_append_left _ hA)
    · cases hR with
      | head => exact List.mem_append_left _ (List.mem_append_right _ List.mem_cons_self)
      | tail _ hR2 =>
        cases hR2 with
        | head => exact List.mem_append_right _ List.mem_cons_self
        | tail _ hB => exact List.mem_append_left _ (List.mem_append_right _ (List.mem_cons_of_mem y hB))
  dsimp only
  refine ⟨hWF', fun u hu => hRange u (hSub0 u (by rw [← hSide0]; exact hu)),
    by rw [hSide0]; exact hNxTail, by rw [hSide1]; exact hTy,
    by rw [hSide0]; exact hDL0_7, by rw [hSide1]; exact hDL1_7,
    ?_, ?_, fun hEq => False.elim (hNxNeY hEq), by omega⟩
  · intro u hu
    have huIn : u ∈ st.side0 := hSub0 u (by rw [← hSide0]; exact hu)
    have hUNe0 : u ≠ 0 := by have := (hRange u huIn).1; omega
    have hStW : st.step.width u = updateFn st.width y (bw - aw) u := by rw [hStepEq]
    rw [hStW]; unfold updateFn WordIETMirror.updateFn Spec.logWidth
    rw [ite_eq_right hUNe0]
    cases Nat.decEq u y with
    | isTrue hUY =>
      subst hUY
      rw [ite_eq_left rfl, ite_eq_right (Ne.symm hNxNeY), ite_eq_left rfl]
    | isFalse hUNeY =>
      rw [ite_eq_right hUNeY, hW u huIn]
      unfold Spec.logWidth
      rw [ite_eq_right hUNe0]
      cases Nat.decEq u x with
      | isTrue hUX =>
        subst hUX
        rw [ite_eq_left rfl]
        cases Nat.decEq (Spec.arenaReadLink a1 a y 0 1) 0 with
        | isTrue h0 => rw [ite_eq_left h0, ite_eq_left h0, ite_eq_left rfl]
        | isFalse h0 =>
          rw [ite_eq_right h0, ite_eq_right h0, ite_eq_right (Ne.symm (hPxNeX h0)),
              ite_eq_right hUNeY, hW7, ite_eq_left rfl]
      | isFalse hUNeX =>
        rw [ite_eq_right hUNeX, ite_eq_right hUNeY]
        cases Nat.decEq (Spec.arenaReadLink a1 a y 0 1) 0 with
        | isTrue h0 =>
          rw [ite_eq_left h0, ite_eq_right hUNeX, ite_eq_right hUNeY, hW7, ite_eq_right hUNeX]
        | isFalse h0 =>
          rw [ite_eq_right h0, ite_eq_right h0]
          cases Nat.decEq u (Spec.arenaReadLink a0 a x 0 0) with
          | isTrue hUPx => rw [ite_eq_left hUPx, ← hUPx, hW7, ite_eq_right hUNeX]
          | isFalse hUPx => rw [ite_eq_right hUPx, ite_eq_right hUNeY, hW7, ite_eq_right hUNeX]
  · intro u hu
    have huIn : u ∈ st.side0 := hSub0 u (by rw [← hSide0]; exact hu)
    have hUNe0 : u ≠ 0 := by have := (hRange u huIn).1; omega
    have hStW : st.step.word u = updateFn st.word x (st.word x ++ st.word y) u := by rw [hStepEq]
    rw [hStW, hDec7]; unfold updateFn WordIETMirror.updateFn Spec.logWord
    rw [ite_eq_right hUNe0]
    cases Nat.decEq u x with
    | isTrue hUX =>
      subst hUX
      rw [ite_eq_left rfl, ← hDecWord]
      congr 1
      cases Nat.decEq (Spec.arenaReadLink a1 a y 0 1) 0 with
      | isTrue h0 => rw [ite_eq_left h0, ite_eq_left h0, ite_eq_left rfl]
      | isFalse h0 =>
        rw [ite_eq_right h0, ite_eq_right h0, ite_eq_right (Ne.symm (hPxNeX h0)),
            ite_eq_right hNe, hWrd7, ite_eq_left rfl]
    | isFalse hUNeX =>
      rw [ite_eq_right hUNeX, hWrd u huIn]
      congr 1
      unfold Spec.logWord
      rw [ite_eq_right hUNe0, ite_eq_right hUNeX]
      cases Nat.decEq u y with
      | isTrue hUY =>
        subst hUY
        rw [ite_eq_left rfl, ite_eq_right (Ne.symm hNxNeY), ite_eq_left rfl]
      | isFalse hUNeY =>
        rw [ite_eq_right hUNeY]
        cases Nat.decEq (Spec.arenaReadLink a1 a y 0 1) 0 with
        | isTrue h0 =>
          rw [ite_eq_left h0, ite_eq_right hUNeX, ite_eq_right hUNeY, hWrd7, ite_eq_right hUNeX]
        | isFalse h0 =>
          rw [ite_eq_right h0, ite_eq_right h0]
          cases Nat.decEq u (Spec.arenaReadLink a0 a x 0 0) with
          | isTrue hUPx => rw [ite_eq_left hUPx, ← hUPx, hWrd7, ite_eq_right hUNeX]
          | isFalse hUPx => rw [ite_eq_right hUPx, ite_eq_right hUNeY, hWrd7, ite_eq_right hUNeX]

/-- Branch 3 (`x ≠ y`, `bw < aw`): `step_aw_gt_bw` refines `st.step`. -/
theorem arenaRep_step_aw_gt_bw {a0 a1 a2 a3 a4 a5 a6 a7 : List Allocation} {a v : PtrVal}
    {nodes x y aw bw wx wy word m left : Nat} {st : WordIET}
    (hDisj : a.allocId ≠ v.allocId)
    (hLeftPos : 0 < left) (hNe : x ≠ y) (hGt : bw < aw) (hBwLe : bw ≤ left)
    (hDecWord : Spec.decodeTapeWord a0 v word = st.word x ++ st.word y)
    (hW0 : ArenaLinkUpdated a0 a1 a (Spec.arenaReadLink a0 a y 1 0) 1 1 0)
    (hW1 : ArenaLinkUpdated a1 a2 a y 1 0 x)
    (hW2 : ArenaLinkUpdated a2 a3 a y 1 1 (Spec.arenaReadLink a1 a x 1 1))
    (hW3 : ArenaLinkUpdated a3 a4 a x 1 1 y)
    (hW4 : (Spec.arenaReadLink a1 a x 1 1 = 0 ∧ a5 = a4) ∨
           (Spec.arenaReadLink a1 a x 1 1 ≠ 0 ∧ ArenaLinkUpdated a4 a5 a (Spec.arenaReadLink a1 a x 1 1) 1 0 y))
    (hW5 : ArenaU32Updated a5 a6 a y 2 bw)
    (hW6 : ArenaU32Updated a6 a7 a y 3 word)
    (hRep : ArenaRepresentsWordIET a0 a v nodes x y aw bw wx wy m left st) :
    let py := Spec.arenaReadLink a0 a y 1 0
    let nx := Spec.arenaReadLink a1 a x 1 1
    let ny := if nx = 0 then y else py
    let nbw := if nx = 0 then bw else Spec.arenaReadWidth a7 a py
    let nwy := if nx = 0 then word else Spec.arenaReadWord a7 a py
    ArenaRepresentsWordIET a7 a v nodes x ny (aw - bw) nbw wx nwy m (left - bw) st.step := by
  have ⟨hxLo, _, hyLo, _, hWxE, hWyE, _, _⟩ := arenaRep_tails_and_words hRep hLeftPos
  rcases hRep with ⟨hWF, hRange, hTx, hTy, hDL0, hDL1, hW, hWrd, _, hTot⟩
  have hS0Ne : st.side0 ≠ [] := by intro h; rw [h] at hTx; change 0 = x at hTx; omega
  have hS1Ne : st.side1 ≠ [] := by intro h; rw [h] at hTy; change 0 = y at hTy; omega
  rcases exists_snoc_of_ne_nil hS0Ne with ⟨L0', tx, hS0⟩
  rcases exists_snoc_of_ne_nil hS1Ne with ⟨L1', ty, hS1⟩
  have hTx' : tx = x := by rw [hS0, listTail_append_singleton] at hTx; exact hTx
  have hTy' : ty = y := by rw [hS1, listTail_append_singleton] at hTy; exact hTy
  subst tx; subst ty
  have hXNe0 : Spec.listTail st.side0 ≠ 0 := by rw [hTx]; omega
  have hYNe0 : Spec.listTail st.side1 ≠ 0 := by rw [hTy]; omega
  have hFour := wordIET_step_four_branches st hXNe0 hYNe0
  dsimp only at hFour; rw [hTx, hTy, hWxE, hWyE] at hFour
  have hStepEq := hFour.2.2.1 hNe hGt
  have ⟨hWF', _⟩ := step_preserves_wf_and_pos st hWF (fun u hu => (hRange u hu).1)
  have hStepTot := step_totalWidth st hWF hXNe0 hYNe0
  dsimp only at hStepTot; rw [hTx, hTy, hWxE, hWyE, ite_eq_right (by omega)] at hStepTot
  have hND1 : Spec.listNoDup (L1' ++ [y]) := by rw [← hS1]; exact (mirror_listNoDup_iff _).mp hWF.2.1
  have hYNotL1 : y ∉ L1' := fun hm => listNoDup_append_disj hND1 y hm List.mem_cons_self
  have hXInL1 : x ∈ L1' := by
    have hIn : x ∈ st.side1 := (hWF.2.2.1 x).mp (by rw [hS0]; exact List.mem_append_right _ List.mem_cons_self)
    rw [hS1] at hIn
    rcases List.mem_append.mp hIn with hL | hR
    · exact hL
    · cases hR with | head => exact False.elim (hNe rfl) | tail _ h => cases h
  rcases split_at_elem hXInL1 with ⟨A, B, hL1Eq⟩
  have hNDL1 : Spec.listNoDup (A ++ x :: B) := by rw [← hL1Eq]; exact listNoDup_append_left hND1
  have hXNotA : x ∉ A := fun hm => listNoDup_append_disj hNDL1 x hm List.mem_cons_self
  have hXNotB : x ∉ B := by
    intro hm; have hXB := listNoDup_append_right hNDL1
    rcases mem_exists_getElem? hm with ⟨k, hk⟩
    have := hXB 0 (k + 1) x rfl hk; omega
  have hSide0 : st.step.side0 = st.side0 := by rw [hStepEq]
  have hSide1 : st.step.side1 = A ++ x :: y :: B := by
    rw [hStepEq]; dsimp only; rw [hS1, dropLast_append_singleton, hL1Eq, insertAfter_split hXNotA]
  have hDL1_0 : Spec.DoublyLinkedSide a0 a 1 (L1' ++ [y]) := by rw [← hS1]; exact hDL1
  have hPyEq : Spec.arenaReadLink a0 a y 1 0 = Spec.listTail L1' := (doublyLinked_tail_links hDL1_0).1
  have hDL1_1 : Spec.DoublyLinkedSide a1 a 1 (A ++ x :: B) := by
    rw [← hL1Eq]
    exact doublyLinked_pop_tail (by decide) hND1
      (fun u hu => (hRange u ((hWF.2.2.1 u).mpr (by rw [hS1]; exact List.mem_append_left _ hu))).1)
      hDL1_0 (by rw [← hPyEq]; exact hW0)
  have hNxEq : Spec.arenaReadLink a1 a x 1 1 = listHead0 B := (doublyLinked_elem_links hDL1_1).2
  have hW4' : (B = [] ∧ a5 = a4) ∨ (∃ b bs, B = b :: bs ∧ ArenaLinkUpdated a4 a5 a b 1 0 y) := by
    cases hB : B with
    | nil =>
      rw [hB] at hNxEq
      rcases hW4 with ⟨_, hEq⟩ | ⟨hNe', _⟩
      · exact Or.inl ⟨rfl, hEq⟩
      · exact False.elim (hNe' hNxEq)
    | cons b bs =>
      rw [hB] at hNxEq
      have hbPos : 1 ≤ b := (hRange b ((hWF.2.2.1 b).mpr (by rw [hS1, hL1Eq, hB]; exact List.mem_append_left _ (List.mem_append_right _ (List.mem_cons_of_mem x List.mem_cons_self))))).1
      rcases hW4 with ⟨h0, _⟩ | ⟨_, hUp⟩
      · rw [hNxEq] at h0; change b = 0 at h0; omega
      · rw [hNxEq] at hUp; exact Or.inr ⟨b, bs, rfl, hUp⟩
  have hDL1_5 : Spec.DoublyLinkedSide a5 a 1 (A ++ x :: y :: B) :=
    doublyLinked_insert_after (by decide) hNDL1 (by rw [← hL1Eq]; exact hYNotL1)
      (fun u hu => (hRange u ((hWF.2.2.1 u).mpr (by rw [hS1, hL1Eq]; exact List.mem_append_left _ hu))).1)
      hDL1_1 hW1 (by rw [← hNxEq]; exact hW2) hW3 hW4'
  have hDL1_7 : Spec.DoublyLinkedSide a7 a 1 (A ++ x :: y :: B) :=
    doublyLinked_frame_u32 (by decide) hW6 (doublyLinked_frame_u32 (by decide) hW5 hDL1_5)
  have hDL0_4 : Spec.DoublyLinkedSide a4 a 0 st.side0 :=
    doublyLinked_frame_link_other_side (by decide) (by decide) hW3
      (doublyLinked_frame_link_other_side (by decide) (by decide) hW2
        (doublyLinked_frame_link_other_side (by decide) (by decide) hW1
          (doublyLinked_frame_link_other_side (by decide) (by decide) hW0 hDL0)))
  have hDL0_5 : Spec.DoublyLinkedSide a5 a 0 st.side0 := by
    rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
    · exact hDL0_4
    · exact doublyLinked_frame_link_other_side (by decide) (by decide) hUp hDL0_4
  have hDL0_7 : Spec.DoublyLinkedSide a7 a 0 st.side0 :=
    doublyLinked_frame_u32 (by decide) hW6 (doublyLinked_frame_u32 (by decide) hW5 hDL0_5)
  have hW5_0 : ∀ u, Spec.arenaReadWidth a5 a u = Spec.arenaReadWidth a0 a u := fun u => by
    have h4 : Spec.arenaReadWidth a4 a u = Spec.arenaReadWidth a0 a u :=
      (ArenaLinkUpdated.width hW3 u).trans ((ArenaLinkUpdated.width hW2 u).trans
        ((ArenaLinkUpdated.width hW1 u).trans (ArenaLinkUpdated.width hW0 u)))
    rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
    · exact h4
    · exact (ArenaLinkUpdated.width hUp u).trans h4
  have hWrd5_0 : ∀ u, Spec.arenaReadWord a5 a u = Spec.arenaReadWord a0 a u := fun u => by
    have h4 : Spec.arenaReadWord a4 a u = Spec.arenaReadWord a0 a u :=
      (arenaLinkUpdated_word hW3 u).trans ((arenaLinkUpdated_word hW2 u).trans
        ((arenaLinkUpdated_word hW1 u).trans (arenaLinkUpdated_word hW0 u)))
    rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
    · exact h4
    · exact (arenaLinkUpdated_word hUp u).trans h4
  have hW7 : ∀ u, Spec.arenaReadWidth a7 a u = if u = y then bw else Spec.arenaReadWidth a0 a u := fun u => by
    rw [arenaU32Updated_word_width hW6 u, arenaU32Updated_width_eq hW5 u, hW5_0 u]
  have hWrd7 : ∀ u, Spec.arenaReadWord a7 a u = if u = y then word else Spec.arenaReadWord a0 a u := fun u => by
    rw [arenaU32Updated_word_eq hW6 u, arenaU32Updated_width_word hW5 u, hWrd5_0 u]
  have hDec7 : ∀ w, Spec.decodeTapeWord a7 v w = Spec.decodeTapeWord a0 v w := fun w => by
    have h4 : Spec.decodeTapeWord a4 v w = Spec.decodeTapeWord a0 v w :=
      (decodeTapeWord_congr_other hDisj hW3.1).trans
        ((decodeTapeWord_congr_other hDisj hW2.1).trans
          ((decodeTapeWord_congr_other hDisj hW1.1).trans (decodeTapeWord_congr_other hDisj hW0.1)))
    have h5 : Spec.decodeTapeWord a5 v w = Spec.decodeTapeWord a0 v w := by
      rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
      · exact h4
      · exact (decodeTapeWord_congr_other hDisj hUp.1).trans h4
    exact (decodeTapeWord_congr_other hDisj hW6.1).trans
      ((decodeTapeWord_congr_other hDisj hW5.1).trans h5)
  have hNxZeroIff : Spec.arenaReadLink a1 a x 1 1 = 0 ↔ B = [] := by
    rw [hNxEq]
    cases hB : B with
    | nil => simp [listHead0]
    | cons b bs =>
      have hbPos : 1 ≤ b := (hRange b ((hWF.2.2.1 b).mpr (by rw [hS1, hL1Eq, hB]; exact List.mem_append_left _ (List.mem_append_right _ (List.mem_cons_of_mem x List.mem_cons_self))))).1
      simp [listHead0]; omega
  have hNyTail : Spec.listTail (A ++ x :: y :: B) =
      if Spec.arenaReadLink a1 a x 1 1 = 0 then y else Spec.arenaReadLink a0 a y 1 0 := by
    cases hB : B with
    | nil =>
      have h0 : Spec.arenaReadLink a1 a x 1 1 = 0 := hNxZeroIff.mpr hB
      rw [ite_eq_left h0]
      have hSplit : A ++ [x, y] = (A ++ [x]) ++ [y] := by simp [List.append_assoc]
      rw [hSplit, listTail_append_singleton]
    | cons b bs =>
      have hNe0 : Spec.arenaReadLink a1 a x 1 1 ≠ 0 := fun h => by have := hNxZeroIff.mp h; rw [hB] at this; cases this
      rw [ite_eq_right hNe0, hPyEq, hL1Eq, hB]
      have h1 : A ++ x :: y :: b :: bs = (A ++ [x, y]) ++ (b :: bs) := by simp [List.append_assoc]
      have h2 : A ++ x :: b :: bs = (A ++ [x]) ++ (b :: bs) := by simp [List.append_assoc]
      rw [h1, h2, listTail_append_of_ne_nil (by intro h; cases h), listTail_append_of_ne_nil (by intro h; cases h)]
  have hXNeNy : x ≠ (if Spec.arenaReadLink a1 a x 1 1 = 0 then y else Spec.arenaReadLink a0 a y 1 0) := by
    cases hB : B with
    | nil => rw [ite_eq_left (hNxZeroIff.mpr hB)]; exact hNe
    | cons b bs =>
      have hNe0 : Spec.arenaReadLink a1 a x 1 1 ≠ 0 := fun h => by have := hNxZeroIff.mp h; rw [hB] at this; cases this
      rw [ite_eq_right hNe0, hPyEq, hL1Eq, hB]
      have h2 : A ++ x :: b :: bs = (A ++ [x]) ++ (b :: bs) := by simp [List.append_assoc]
      rw [h2, listTail_append_of_ne_nil (by intro h; cases h)]
      intro hEq
      exact hXNotB (by rw [hB, hEq]; exact listTail_mem_of_ne_nil (by intro h; cases h))
  have hPyNeY : Spec.arenaReadLink a1 a x 1 1 ≠ 0 → Spec.arenaReadLink a0 a y 1 0 ≠ y := by
    intro _
    rw [hPyEq, hL1Eq]
    have hIn : Spec.listTail (A ++ x :: B) ∈ L1' := by
      rw [hL1Eq]; exact listTail_mem_of_ne_nil (by intro h; cases A <;> cases h)
    intro hEq; exact hYNotL1 (hEq ▸ hIn)
  dsimp only
  refine ⟨hWF', by rw [hSide0]; exact hRange,
    by rw [hSide0]; exact hTx, by rw [hSide1]; exact hNyTail,
    by rw [hSide0]; exact hDL0_7, by rw [hSide1]; exact hDL1_7,
    ?_, ?_, fun hEq => False.elim (hXNeNy hEq), by omega⟩
  · intro u hu
    rw [hSide0] at hu
    have hUNe0 : u ≠ 0 := by have := (hRange u hu).1; omega
    have hStW : st.step.width u = updateFn st.width x (aw - bw) u := by rw [hStepEq]
    rw [hStW]; unfold updateFn WordIETMirror.updateFn Spec.logWidth
    rw [ite_eq_right hUNe0]
    cases Nat.decEq u x with
    | isTrue hUX =>
      subst hUX
      rw [ite_eq_left rfl, ite_eq_left rfl]
    | isFalse hUNeX =>
      rw [ite_eq_right hUNeX, ite_eq_right hUNeX, hW u hu]
      unfold Spec.logWidth
      rw [ite_eq_right hUNe0, ite_eq_right hUNeX]
      cases Nat.decEq u y with
      | isTrue hUY =>
        subst hUY
        rw [ite_eq_left rfl]
        cases Nat.decEq (Spec.arenaReadLink a1 a x 1 1) 0 with
        | isTrue h0 => rw [ite_eq_left h0, ite_eq_left h0, ite_eq_left rfl]
        | isFalse h0 =>
          rw [ite_eq_right h0, ite_eq_right h0, ite_eq_right (Ne.symm (hPyNeY h0)), hW7, ite_eq_left rfl]
      | isFalse hUNeY =>
        rw [ite_eq_right hUNeY]
        cases Nat.decEq (Spec.arenaReadLink a1 a x 1 1) 0 with
        | isTrue h0 =>
          rw [ite_eq_left h0, ite_eq_right hUNeY, hW7, ite_eq_right hUNeY]
        | isFalse h0 =>
          rw [ite_eq_right h0, ite_eq_right h0]
          cases Nat.decEq u (Spec.arenaReadLink a0 a y 1 0) with
          | isTrue hUPy => rw [ite_eq_left hUPy, ← hUPy, hW7, ite_eq_right hUNeY]
          | isFalse hUPy => rw [ite_eq_right hUPy, hW7, ite_eq_right hUNeY]
  · intro u hu
    rw [hSide0] at hu
    have hUNe0 : u ≠ 0 := by have := (hRange u hu).1; omega
    have hStW : st.step.word u = updateFn st.word y (st.word x ++ st.word y) u := by rw [hStepEq]
    rw [hStW, hDec7]; unfold updateFn WordIETMirror.updateFn Spec.logWord
    rw [ite_eq_right hUNe0]
    cases Nat.decEq u y with
    | isTrue hUY =>
      subst hUY
      rw [ite_eq_left rfl, ← hDecWord]
      congr 1
      rw [ite_eq_right (Ne.symm hNe)]
      cases Nat.decEq (Spec.arenaReadLink a1 a x 1 1) 0 with
      | isTrue h0 => rw [ite_eq_left h0, ite_eq_left h0, ite_eq_left rfl]
      | isFalse h0 =>
        rw [ite_eq_right h0, ite_eq_right h0, ite_eq_right (Ne.symm (hPyNeY h0)), hWrd7, ite_eq_left rfl]
    | isFalse hUNeY =>
      rw [ite_eq_right hUNeY, hWrd u hu]
      congr 1
      unfold Spec.logWord
      rw [ite_eq_right hUNe0]
      cases Nat.decEq u x with
      | isTrue hUX =>
        subst hUX
        rw [ite_eq_left rfl, ite_eq_left rfl]
      | isFalse hUNeX =>
        rw [ite_eq_right hUNeX, ite_eq_right hUNeX, ite_eq_right hUNeY]
        cases Nat.decEq (Spec.arenaReadLink a1 a x 1 1) 0 with
        | isTrue h0 =>
          rw [ite_eq_left h0, ite_eq_right hUNeY, hWrd7, ite_eq_right hUNeY]
        | isFalse h0 =>
          rw [ite_eq_right h0, ite_eq_right h0]
          cases Nat.decEq u (Spec.arenaReadLink a0 a y 1 0) with
          | isTrue hUPy => rw [ite_eq_left hUPy, ← hUPy, hWrd7, ite_eq_right hUNeY]
          | isFalse hUPy => rw [ite_eq_right hUPy, hWrd7, ite_eq_right hUNeY]

/-- Branch 4 (`x ≠ y`, `aw = bw`): `step_aw_eq_bw` refines `st.step`. -/
theorem arenaRep_step_aw_eq_bw {a0 a1 a2 a3 a4 a5 a6 a7 a8 : List Allocation} {a v : PtrVal}
    {nodes x y aw bw wx wy word m left : Nat} {st : WordIET}
    (hDisj : a.allocId ≠ v.allocId)
    (hLeftPos : 0 < left) (hNe : x ≠ y) (hEq : aw = bw) (hAwLe : aw ≤ left)
    (hDecWord : Spec.decodeTapeWord a0 v word = st.word x ++ st.word y)
    (hW0 : ArenaLinkUpdated a0 a1 a (Spec.arenaReadLink a0 a x 0 0) 0 1 0)
    (hW1 : ArenaLinkUpdated a1 a2 a x 0 0 (Spec.arenaReadLink a1 a y 0 0))
    (hW2 : ArenaLinkUpdated a2 a3 a x 0 1 (Spec.arenaReadLink a1 a y 0 1))
    (hW3 : ArenaLinkUpdated a3 a4 a (Spec.arenaReadLink a1 a y 0 0) 0 1 x)
    (hW4 : (Spec.arenaReadLink a1 a y 0 1 = 0 ∧ a5 = a4) ∨
           (Spec.arenaReadLink a1 a y 0 1 ≠ 0 ∧ ArenaLinkUpdated a4 a5 a (Spec.arenaReadLink a1 a y 0 1) 0 0 x))
    (hW5 : ArenaLinkUpdated a5 a6 a (Spec.arenaReadLink a5 a y 1 0) 1 1 0)
    (hW6 : ArenaU32Updated a6 a7 a x 2 aw)
    (hW7 : ArenaU32Updated a7 a8 a x 3 word)
    (hRep : ArenaRepresentsWordIET a0 a v nodes x y aw bw wx wy m left st) :
    let px := Spec.arenaReadLink a0 a x 0 0
    let ny0 := Spec.arenaReadLink a1 a y 0 1
    let py1 := Spec.arenaReadLink a5 a y 1 0
    let nx := if ny0 = 0 then x else px
    let naw := if ny0 = 0 then aw else Spec.arenaReadWidth a8 a px
    let nbw := Spec.arenaReadWidth a8 a py1
    let nwx := if ny0 = 0 then word else Spec.arenaReadWord a8 a px
    let nwy := Spec.arenaReadWord a8 a py1
    ArenaRepresentsWordIET a8 a v nodes nx py1 naw nbw nwx nwy m (left - aw) st.step := by
  have ⟨hxLo, _, hyLo, _, hWxE, hWyE, _, _⟩ := arenaRep_tails_and_words hRep hLeftPos
  rcases hRep with ⟨hWF, hRange, hTx, hTy, hDL0, hDL1, hW, hWrd, _, hTot⟩
  have hS0Ne : st.side0 ≠ [] := by intro h; rw [h] at hTx; change 0 = x at hTx; omega
  have hS1Ne : st.side1 ≠ [] := by intro h; rw [h] at hTy; change 0 = y at hTy; omega
  rcases exists_snoc_of_ne_nil hS0Ne with ⟨L0', tx, hS0⟩
  rcases exists_snoc_of_ne_nil hS1Ne with ⟨L1', ty, hS1⟩
  have hTx' : tx = x := by rw [hS0, listTail_append_singleton] at hTx; exact hTx
  have hTy' : ty = y := by rw [hS1, listTail_append_singleton] at hTy; exact hTy
  subst tx; subst ty
  have hXNe0 : Spec.listTail st.side0 ≠ 0 := by rw [hTx]; omega
  have hYNe0 : Spec.listTail st.side1 ≠ 0 := by rw [hTy]; omega
  have hFour := wordIET_step_four_branches st hXNe0 hYNe0
  dsimp only at hFour; rw [hTx, hTy, hWxE, hWyE] at hFour
  have hStepEq := hFour.2.2.2 hNe hEq
  have ⟨hWF', _⟩ := step_preserves_wf_and_pos st hWF (fun u hu => (hRange u hu).1)
  have hStepTot := step_totalWidth st hWF hXNe0 hYNe0
  dsimp only at hStepTot; rw [hTx, hTy, hWxE, hWyE, hEq, ite_eq_right (Nat.lt_irrefl _)] at hStepTot
  have hND0 : Spec.listNoDup (L0' ++ [x]) := by rw [← hS0]; exact (mirror_listNoDup_iff _).mp hWF.1
  have hND1 : Spec.listNoDup (L1' ++ [y]) := by rw [← hS1]; exact (mirror_listNoDup_iff _).mp hWF.2.1
  have hXNotL0 : x ∉ L0' := fun hm => listNoDup_append_disj hND0 x hm List.mem_cons_self
  have hYInL0 : y ∈ L0' := by
    have hIn : y ∈ st.side0 := (hWF.2.2.1 y).mpr (by rw [hS1]; exact List.mem_append_right _ List.mem_cons_self)
    rw [hS0] at hIn
    rcases List.mem_append.mp hIn with hL | hR
    · exact hL
    · cases hR with | head => exact False.elim (hNe rfl) | tail _ h => cases h
  rcases split_at_elem hYInL0 with ⟨A, B, hL0Eq⟩
  have hNDL0 : Spec.listNoDup (A ++ y :: B) := by rw [← hL0Eq]; exact listNoDup_append_left hND0
  have hYNotA : y ∉ A := fun hm => listNoDup_append_disj hNDL0 y hm List.mem_cons_self
  have hYNotB : y ∉ B := by
    intro hm; have hYB := listNoDup_append_right hNDL0
    rcases mem_exists_getElem? hm with ⟨k, hk⟩
    have := hYB 0 (k + 1) y rfl hk; omega
  have hSide0 : st.step.side0 = A ++ x :: B := by
    rw [hStepEq]; dsimp only; rw [hS0, dropLast_append_singleton, hL0Eq, replaceFirst_split hYNotA]
  have hSide1 : st.step.side1 = L1' := by
    rw [hStepEq]; dsimp only; rw [hS1, dropLast_append_singleton]
  have hDL0_0 : Spec.DoublyLinkedSide a0 a 0 (L0' ++ [x]) := by rw [← hS0]; exact hDL0
  have hPxEq : Spec.arenaReadLink a0 a x 0 0 = Spec.listTail L0' := (doublyLinked_tail_links hDL0_0).1
  have hDL0_1 : Spec.DoublyLinkedSide a1 a 0 (A ++ y :: B) := by
    rw [← hL0Eq]
    exact doublyLinked_pop_tail (by decide) hND0
      (fun u hu => (hRange u (by rw [hS0]; exact List.mem_append_left _ hu)).1)
      hDL0_0 (by rw [← hPxEq]; exact hW0)
  have ⟨hPy0Eq, hNy0Eq⟩ := doublyLinked_elem_links hDL0_1
  have hW4' : (B = [] ∧ a5 = a4) ∨ (∃ b bs, B = b :: bs ∧ ArenaLinkUpdated a4 a5 a b 0 0 x) := by
    cases hB : B with
    | nil =>
      rw [hB] at hNy0Eq
      rcases hW4 with ⟨_, hEqA⟩ | ⟨hNe', _⟩
      · exact Or.inl ⟨rfl, hEqA⟩
      · exact False.elim (hNe' hNy0Eq)
    | cons b bs =>
      rw [hB] at hNy0Eq
      have hbPos : 1 ≤ b := (hRange b (by rw [hS0, hL0Eq, hB]; exact List.mem_append_left _ (List.mem_append_right _ (List.mem_cons_of_mem y List.mem_cons_self)))).1
      rcases hW4 with ⟨h0, _⟩ | ⟨_, hUp⟩
      · rw [hNy0Eq] at h0; change b = 0 at h0; omega
      · rw [hNy0Eq] at hUp; exact Or.inr ⟨b, bs, rfl, hUp⟩
  have hDL0_5 : Spec.DoublyLinkedSide a5 a 0 (A ++ x :: B) :=
    doublyLinked_replace (by decide) hNDL0 (by rw [← hL0Eq]; exact hXNotL0) hxLo
      (fun u hu => (hRange u (by rw [hS0, hL0Eq]; exact List.mem_append_left _ hu)).1)
      hDL0_1 (by rw [← hPy0Eq]; exact hW1) (by rw [← hNy0Eq]; exact hW2)
      (by rw [← hPy0Eq]; exact hW3) hW4'
  have hDL0_8 : Spec.DoublyLinkedSide a8 a 0 (A ++ x :: B) :=
    doublyLinked_frame_u32 (by decide) hW7
      (doublyLinked_frame_u32 (by decide) hW6
        (doublyLinked_frame_link_other_side (by decide) (by decide) hW5 hDL0_5))
  have hDL1_4 : Spec.DoublyLinkedSide a4 a 1 (L1' ++ [y]) :=
    doublyLinked_frame_link_other_side (by decide) (by decide) hW3
      (doublyLinked_frame_link_other_side (by decide) (by decide) hW2
        (doublyLinked_frame_link_other_side (by decide) (by decide) hW1
          (doublyLinked_frame_link_other_side (by decide) (by decide) hW0 (by rw [← hS1]; exact hDL1))))
  have hDL1_5 : Spec.DoublyLinkedSide a5 a 1 (L1' ++ [y]) := by
    rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
    · exact hDL1_4
    · exact doublyLinked_frame_link_other_side (by decide) (by decide) hUp hDL1_4
  have hPy1Eq : Spec.arenaReadLink a5 a y 1 0 = Spec.listTail L1' := (doublyLinked_tail_links hDL1_5).1
  have hDL1_6 : Spec.DoublyLinkedSide a6 a 1 L1' :=
    doublyLinked_pop_tail (by decide) hND1
      (fun u hu => (hRange u ((hWF.2.2.1 u).mpr (by rw [hS1]; exact List.mem_append_left _ hu))).1)
      hDL1_5 (by rw [← hPy1Eq]; exact hW5)
  have hDL1_8 : Spec.DoublyLinkedSide a8 a 1 L1' :=
    doublyLinked_frame_u32 (by decide) hW7 (doublyLinked_frame_u32 (by decide) hW6 hDL1_6)
  have hW6_0 : ∀ u, Spec.arenaReadWidth a6 a u = Spec.arenaReadWidth a0 a u := fun u => by
    have h4 : Spec.arenaReadWidth a4 a u = Spec.arenaReadWidth a0 a u :=
      (ArenaLinkUpdated.width hW3 u).trans ((ArenaLinkUpdated.width hW2 u).trans
        ((ArenaLinkUpdated.width hW1 u).trans (ArenaLinkUpdated.width hW0 u)))
    have h5 : Spec.arenaReadWidth a5 a u = Spec.arenaReadWidth a0 a u := by
      rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
      · exact h4
      · exact (ArenaLinkUpdated.width hUp u).trans h4
    exact (ArenaLinkUpdated.width hW5 u).trans h5
  have hWrd6_0 : ∀ u, Spec.arenaReadWord a6 a u = Spec.arenaReadWord a0 a u := fun u => by
    have h4 : Spec.arenaReadWord a4 a u = Spec.arenaReadWord a0 a u :=
      (arenaLinkUpdated_word hW3 u).trans ((arenaLinkUpdated_word hW2 u).trans
        ((arenaLinkUpdated_word hW1 u).trans (arenaLinkUpdated_word hW0 u)))
    have h5 : Spec.arenaReadWord a5 a u = Spec.arenaReadWord a0 a u := by
      rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
      · exact h4
      · exact (arenaLinkUpdated_word hUp u).trans h4
    exact (arenaLinkUpdated_word hW5 u).trans h5
  have hW8 : ∀ u, Spec.arenaReadWidth a8 a u = if u = x then aw else Spec.arenaReadWidth a0 a u := fun u => by
    rw [arenaU32Updated_word_width hW7 u, arenaU32Updated_width_eq hW6 u, hW6_0 u]
  have hWrd8 : ∀ u, Spec.arenaReadWord a8 a u = if u = x then word else Spec.arenaReadWord a0 a u := fun u => by
    rw [arenaU32Updated_word_eq hW7 u, arenaU32Updated_width_word hW6 u, hWrd6_0 u]
  have hDec8 : ∀ w, Spec.decodeTapeWord a8 v w = Spec.decodeTapeWord a0 v w := fun w => by
    have h4 : Spec.decodeTapeWord a4 v w = Spec.decodeTapeWord a0 v w :=
      (decodeTapeWord_congr_other hDisj hW3.1).trans
        ((decodeTapeWord_congr_other hDisj hW2.1).trans
          ((decodeTapeWord_congr_other hDisj hW1.1).trans (decodeTapeWord_congr_other hDisj hW0.1)))
    have h5 : Spec.decodeTapeWord a5 v w = Spec.decodeTapeWord a0 v w := by
      rcases hW4 with ⟨_, rfl⟩ | ⟨_, hUp⟩
      · exact h4
      · exact (decodeTapeWord_congr_other hDisj hUp.1).trans h4
    exact (decodeTapeWord_congr_other hDisj hW7.1).trans
      ((decodeTapeWord_congr_other hDisj hW6.1).trans
        ((decodeTapeWord_congr_other hDisj hW5.1).trans h5))
  have hNy0ZeroIff : Spec.arenaReadLink a1 a y 0 1 = 0 ↔ B = [] := by
    rw [hNy0Eq]
    cases hB : B with
    | nil => simp [listHead0]
    | cons b bs =>
      have hbPos : 1 ≤ b := (hRange b (by rw [hS0, hL0Eq, hB]; exact List.mem_append_left _ (List.mem_append_right _ (List.mem_cons_of_mem y List.mem_cons_self)))).1
      simp [listHead0]; omega
  have hNxTail : Spec.listTail (A ++ x :: B) =
      if Spec.arenaReadLink a1 a y 0 1 = 0 then x else Spec.arenaReadLink a0 a x 0 0 := by
    cases hB : B with
    | nil =>
      have h0 : Spec.arenaReadLink a1 a y 0 1 = 0 := hNy0ZeroIff.mpr hB
      rw [ite_eq_left h0, listTail_append_singleton]
    | cons b bs =>
      have hNe0 : Spec.arenaReadLink a1 a y 0 1 ≠ 0 := fun h => by have := hNy0ZeroIff.mp h; rw [hB] at this; cases this
      rw [ite_eq_right hNe0, hPxEq, hL0Eq, hB]
      have h1 : A ++ x :: b :: bs = (A ++ [x]) ++ (b :: bs) := by simp [List.append_assoc]
      have h2 : A ++ y :: b :: bs = (A ++ [y]) ++ (b :: bs) := by simp [List.append_assoc]
      rw [h1, h2, listTail_append_of_ne_nil (by intro h; cases h), listTail_append_of_ne_nil (by intro h; cases h)]
  have hNawEq : (if Spec.arenaReadLink a1 a y 0 1 = 0 then aw else Spec.arenaReadWidth a8 a (Spec.arenaReadLink a0 a x 0 0)) =
      Spec.arenaReadWidth a8 a (if Spec.arenaReadLink a1 a y 0 1 = 0 then x else Spec.arenaReadLink a0 a x 0 0) := by
    cases Nat.decEq (Spec.arenaReadLink a1 a y 0 1) 0 with
    | isTrue h0 => rw [ite_eq_left h0, ite_eq_left h0, hW8, ite_eq_left rfl]
    | isFalse h0 => rw [ite_eq_right h0, ite_eq_right h0]
  have hNwxEq : (if Spec.arenaReadLink a1 a y 0 1 = 0 then word else Spec.arenaReadWord a8 a (Spec.arenaReadLink a0 a x 0 0)) =
      Spec.arenaReadWord a8 a (if Spec.arenaReadLink a1 a y 0 1 = 0 then x else Spec.arenaReadLink a0 a x 0 0) := by
    cases Nat.decEq (Spec.arenaReadLink a1 a y 0 1) 0 with
    | isTrue h0 => rw [ite_eq_left h0, ite_eq_left h0, hWrd8, ite_eq_left rfl]
    | isFalse h0 => rw [ite_eq_right h0, ite_eq_right h0]
  have hSub0 : ∀ u, u ∈ A ++ x :: B → u ∈ st.side0 ∧ u ≠ y := fun u hu => by
    constructor
    · rw [hS0, hL0Eq]
      rcases List.mem_append.mp hu with hA | hR
      · exact List.mem_append_left _ (List.mem_append_left _ hA)
      · cases hR with
        | head => exact List.mem_append_right _ List.mem_cons_self
        | tail _ hB => exact List.mem_append_left _ (List.mem_append_right _ (List.mem_cons_of_mem y hB))
    · intro hEqY; subst hEqY
      rcases List.mem_append.mp hu with hA | hR
      · exact hYNotA hA
      · cases hR with | head => exact hNe rfl | tail _ hB => exact hYNotB hB
  dsimp only
  refine ⟨hWF', fun u hu => hRange u (hSub0 u (by rw [← hSide0]; exact hu)).1,
    by rw [hSide0]; exact hNxTail, by rw [hSide1, hPy1Eq],
    by rw [hSide0]; exact hDL0_8, by rw [hSide1]; exact hDL1_8,
    ?_, ?_, fun hEqNx => by rw [hNawEq, hNwxEq, hEqNx]; exact ⟨rfl, rfl⟩, by omega⟩
  · intro u hu
    have ⟨huIn, hUNeY⟩ := hSub0 u (by rw [← hSide0]; exact hu)
    have hUNe0 : u ≠ 0 := by have := (hRange u huIn).1; omega
    have hStW : st.step.width u = st.width u := by rw [hStepEq]
    rw [hStW, hW u huIn, hNawEq]
    unfold Spec.logWidth
    rw [ite_eq_right hUNe0, ite_eq_right hUNe0]
    have hLog8 : (if u = (if Spec.arenaReadLink a1 a y 0 1 = 0 then x else Spec.arenaReadLink a0 a x 0 0) then
          Spec.arenaReadWidth a8 a (if Spec.arenaReadLink a1 a y 0 1 = 0 then x else Spec.arenaReadLink a0 a x 0 0)
        else if u = Spec.arenaReadLink a5 a y 1 0 then Spec.arenaReadWidth a8 a (Spec.arenaReadLink a5 a y 1 0)
        else Spec.arenaReadWidth a8 a u) = Spec.arenaReadWidth a8 a u := by
      cases Nat.decEq u (if Spec.arenaReadLink a1 a y 0 1 = 0 then x else Spec.arenaReadLink a0 a x 0 0) with
      | isTrue h => rw [ite_eq_left h, ← h]
      | isFalse h =>
        rw [ite_eq_right h]
        cases Nat.decEq u (Spec.arenaReadLink a5 a y 1 0) with
        | isTrue h' => rw [ite_eq_left h', ← h']
        | isFalse h' => rw [ite_eq_right h']
    rw [hLog8, hW8]
    cases Nat.decEq u x with
    | isTrue hUX => rw [ite_eq_left hUX, ite_eq_left hUX]
    | isFalse hUNeX => rw [ite_eq_right hUNeX, ite_eq_right hUNeX, ite_eq_right hUNeY]
  · intro u hu
    have ⟨huIn, hUNeY⟩ := hSub0 u (by rw [← hSide0]; exact hu)
    have hUNe0 : u ≠ 0 := by have := (hRange u huIn).1; omega
    have hStW : st.step.word u = updateFn st.word x (st.word x ++ st.word y) u := by rw [hStepEq]
    rw [hStW, hNwxEq, hDec8]; unfold updateFn WordIETMirror.updateFn Spec.logWord
    rw [ite_eq_right hUNe0]
    have hLog8 : (if u = (if Spec.arenaReadLink a1 a y 0 1 = 0 then x else Spec.arenaReadLink a0 a x 0 0) then
          Spec.arenaReadWord a8 a (if Spec.arenaReadLink a1 a y 0 1 = 0 then x else Spec.arenaReadLink a0 a x 0 0)
        else if u = Spec.arenaReadLink a5 a y 1 0 then Spec.arenaReadWord a8 a (Spec.arenaReadLink a5 a y 1 0)
        else Spec.arenaReadWord a8 a u) = Spec.arenaReadWord a8 a u := by
      cases Nat.decEq u (if Spec.arenaReadLink a1 a y 0 1 = 0 then x else Spec.arenaReadLink a0 a x 0 0) with
      | isTrue h => rw [ite_eq_left h, ← h]
      | isFalse h =>
        rw [ite_eq_right h]
        cases Nat.decEq u (Spec.arenaReadLink a5 a y 1 0) with
        | isTrue h' => rw [ite_eq_left h', ← h']
        | isFalse h' => rw [ite_eq_right h']
    rw [hLog8, hWrd8]
    cases Nat.decEq u x with
    | isTrue hUX => rw [ite_eq_left hUX, ite_eq_left hUX, ← hDecWord]
    | isFalse hUNeX =>
      rw [ite_eq_right hUNeX, ite_eq_right hUNeX, hWrd u huIn]
      congr 1; unfold Spec.logWord
      rw [ite_eq_right hUNe0, ite_eq_right hUNeX, ite_eq_right hUNeY]

/-- `flush_exit` converts `ArenaRepresentsWordIET` (with synced register words) into
`ArenaFlushedRepresentsWordIET`. -/
theorem arenaRep_flush_exit {a1 a2 : List Allocation} {a v : PtrVal}
    {nodes x y aw bw wx wy m left : Nat} {st : WordIET}
    (hDisj : a.allocId ≠ v.allocId)
    (hXLt : x < nodes) (hYLt : y < nodes)
    (hWxSync : wx = Spec.arenaReadWord a1 a x)
    (hWySync : wy = Spec.arenaReadWord a1 a y)
    (hOther : ∀ aid, some aid ≠ a.allocId → findAllocation aid a2 = findAllocation aid a1)
    (hWords : ∀ id, id < nodes → Spec.arenaReadWord a2 a id = Spec.arenaReadWord a1 a id)
    (hL00 : Spec.arenaReadLink a2 a 0 0 0 = x)
    (hL01 : Spec.arenaReadLink a2 a 0 1 0 = y)
    (hLinks : ∀ id side high, 1 ≤ id → id < nodes → side < 2 → high < 2 →
      Spec.arenaReadLink a2 a id side high = Spec.arenaReadLink a1 a id side high)
    (hWidths : ∀ id, 1 ≤ id → id < nodes →
      Spec.arenaReadWidth a2 a id =
        if id = y then bw else if id = x then aw else Spec.arenaReadWidth a1 a id)
    (hRep : ArenaRepresentsWordIET a1 a v nodes x y aw bw wx wy m left st) :
    ArenaFlushedRepresentsWordIET a2 a v nodes m left st := by
  rcases hRep with ⟨hWF, hRange, hTx, hTy, hDL0, hDL1, hW, hWrd, hEqXY, hTot⟩
  unfold ArenaFlushedRepresentsWordIET Spec.ArenaFlushedRepresentsWordIET
  dsimp only
  rw [hL00, hL01, hWords x hXLt, hWords y hYLt, ← hWxSync, ← hWySync]
  have hDL0' : Spec.DoublyLinkedSide a2 a 0 st.side0 := by
    intro i u hAt
    have ⟨hGe1, hLt⟩ := hRange u (getElem?_mem hAt)
    rw [hLinks u 0 0 hGe1 hLt (by decide) (by decide),
        hLinks u 0 1 hGe1 hLt (by decide) (by decide)]
    exact hDL0 i u hAt
  have hDL1' : Spec.DoublyLinkedSide a2 a 1 st.side1 := by
    intro i u hAt
    have ⟨hGe1, hLt⟩ := hRange u ((hWF.2.2.1 u).mpr (getElem?_mem hAt))
    rw [hLinks u 1 0 hGe1 hLt (by decide) (by decide),
        hLinks u 1 1 hGe1 hLt (by decide) (by decide)]
    exact hDL1 i u hAt
  have hDecEq : ∀ w, Spec.decodeTapeWord a2 v w = Spec.decodeTapeWord a1 v w :=
    fun _ => decodeTapeWord_congr_other hDisj hOther
  refine ⟨hWF, hRange, hTx, hTy, hDL0', hDL1', ?_, ?_,
    fun hEq => by rw [hEq]; exact ⟨rfl, (hEqXY hEq).2⟩, hTot⟩
  · intro u hu
    have ⟨hGe1, hLt⟩ := hRange u hu
    have hUNe0 : u ≠ 0 := by omega
    rw [hW u hu]
    unfold Spec.logWidth
    rw [ite_eq_right hUNe0, ite_eq_right hUNe0]
    cases Nat.decEq u x with
    | isTrue hUX =>
      subst hUX
      rw [ite_eq_left rfl, ite_eq_left rfl, hWidths u hGe1 hLt]
      cases Nat.decEq u y with
      | isTrue hUY => rw [ite_eq_left hUY]; exact (hEqXY hUY).1
      | isFalse hUY => rw [ite_eq_right hUY, ite_eq_left rfl]
    | isFalse hUNeX =>
      rw [ite_eq_right hUNeX, ite_eq_right hUNeX]
      cases Nat.decEq u y with
      | isTrue hUY =>
        subst hUY
        rw [ite_eq_left rfl, ite_eq_left rfl, hWidths u hGe1 hLt, ite_eq_left rfl]
      | isFalse hUNeY =>
        rw [ite_eq_right hUNeY, ite_eq_right hUNeY, hWidths u hGe1 hLt,
            ite_eq_right hUNeY, ite_eq_right hUNeX]
  · intro u hu
    have ⟨hGe1, hLt⟩ := hRange u hu
    rw [hWrd u hu, hDecEq]
    congr 1
    unfold Spec.logWord
    rw [ite_eq_right (by omega : u ≠ 0), ite_eq_right (by omega : u ≠ 0)]
    split
    · rfl
    · split
      · rfl
      · exact (hWords u hLt).symm

/-- `extractCallerMemory` preserves `ArenaFlushedRepresentsWordIET`. -/
theorem arenaFlushedRep_extractCaller {cm : CallerMemory} {m : MemoryState}
    {a v : PtrVal} {nodes len limit stop stop' mW left : Nat} {st : WordIET}
    (hOldA : Spec.NarrowArenaInv cm a nodes limit)
    (hOldV : Spec.TapeInv cm v len limit stop)
    (hNewA : Spec.NarrowArenaInv ⟨m.allocations⟩ a nodes limit)
    (hNewV : Spec.TapeInv ⟨m.allocations⟩ v len limit stop')
    (hRep : ArenaFlushedRepresentsWordIET m.allocations a v nodes mW left st) :
    ArenaFlushedRepresentsWordIET (extractCallerMemory cm m).allocations a v nodes mW left st := by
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
      have hLink : ∀ id side high,
          Spec.arenaReadLink (extractCallerMemory cm m).allocations a id side high =
          Spec.arenaReadLink m.allocations a id side high := by
        intro id side high; unfold Spec.arenaReadLink Spec.readU16At extractCallerMemory
        rw [hAid]; dsimp only; rw [hFA, hFA1]
      have hWidth : ∀ id,
          Spec.arenaReadWidth (extractCallerMemory cm m).allocations a id =
          Spec.arenaReadWidth m.allocations a id := by
        intro id; unfold Spec.arenaReadWidth Spec.readU32At extractCallerMemory
        rw [hAid]; dsimp only; rw [hFA, hFA1]
      have hWord : ∀ id,
          Spec.arenaReadWord (extractCallerMemory cm m).allocations a id =
          Spec.arenaReadWord m.allocations a id := by
        intro id; unfold Spec.arenaReadWord Spec.readU32At extractCallerMemory
        rw [hAid]; dsimp only; rw [hFA, hFA1]
      have hDec : ∀ w,
          Spec.decodeTapeWord (extractCallerMemory cm m).allocations v w =
          Spec.decodeTapeWord m.allocations v w := by
        intro w; unfold Spec.decodeTapeWord Spec.readTapeSlice Spec.readU32At extractCallerMemory
        rw [hVid]; dsimp only; rw [hFV, hFV1]
      unfold ArenaFlushedRepresentsWordIET Spec.ArenaFlushedRepresentsWordIET at hRep ⊢
      dsimp only at hRep ⊢
      rw [hLink 0 0 0, hLink 0 1 0, hWidth, hWidth, hWord, hWord]
      rcases hRep with ⟨hWF, hRange, hTx, hTy, hDL0, hDL1, hW, hWrd, hEqXY, hTot⟩
      refine ⟨hWF, hRange, hTx, hTy, ?_, ?_, ?_, ?_, hEqXY, hTot⟩
      · intro i u hAt; rw [hLink, hLink]; exact hDL0 i u hAt
      · intro i u hAt; rw [hLink, hLink]; exact hDL1 i u hAt
      · intro u hu; rw [hW u hu]; unfold Spec.logWidth; rw [hWidth]
      · intro u hu; rw [hWrd u hu, hDec]; congr 1; unfold Spec.logWord; rw [hWord]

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
      nwx.bits.toNat = Spec.arenaReadWord m2.allocations a nx.bits.toNat ∧
      nwy.bits.toNat = Spec.arenaReadWord m2.allocations a ny.bits.toNat ∧
      (∀ st : WordIET,
        ArenaRepresentsWordIET m0.allocations a v nodes
          x.bits.toNat x.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
          m left0 st →
        ArenaRepresentsWordIET m2.allocations a v nodes
          nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
          m left'.bits.toNat st.step) ∧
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
  have hRepStep : ∀ st : WordIET,
      ArenaRepresentsWordIET m0.allocations a v nodes
        x.bits.toNat x.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
        m left0 st →
      ArenaRepresentsWordIET m2.allocations a v nodes
        nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
        m left'.bits.toNat st.step := by
    intro st hRep
    have hAwLe := (elimLists_step_bounds hC0C.2.2.2.2.2.2.2.2.2 hLeftPos).2.2.2.2.2.1
    rw [hLeftEq, hAwRd, hBwRd, hWxRd, hWyRd, hPxRd, hPyRd]
    exact arenaRep_step_same_node hC0C.1 hLeftPos hAwLe
      (by rw [← hPxRd]; exact hUp1) (by rw [← hPyRd]; exact hUp2) hRep
  refine ⟨m2, nx, ny, naw, nbw, nwx, nwy,
    hNxW, hNxS, hNxWf, hNyW, hNyS, hNyWf, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
    hNwxW, hNwxS, hNwxWf, hNwyW, hNwyS, hNwyWf, hC2, hWxRd, hWyRd, hRepStep, hIds, ?_⟩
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
      (wy.bits.toNat = Spec.arenaReadWord m1.allocations a y.bits.toNat →
        nwx.bits.toNat = Spec.arenaReadWord m2.allocations a nx.bits.toNat ∧
        wy.bits.toNat = Spec.arenaReadWord m2.allocations a y.bits.toNat) ∧
      (∀ st : WordIET,
        ArenaRepresentsWordIET m1.allocations a v nodes
          x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
          m left0 st →
        Spec.decodeTapeWord m1.allocations v wordSv.bits.toNat = st.word x.bits.toNat ++ st.word y.bits.toNat →
        ArenaRepresentsWordIET m2.allocations a v nodes
          nx.bits.toNat y.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat wy.bits.toNat
          m left'.bits.toNat st.step) ∧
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
  have hSync : wy.bits.toNat = Spec.arenaReadWord m1.allocations a y.bits.toNat →
      nwx.bits.toNat = Spec.arenaReadWord m2.allocations a nx.bits.toNat ∧
      wy.bits.toNat = Spec.arenaReadWord m2.allocations a y.bits.toNat := by
    intro hWyS
    have hWrd2 : ∀ u, Spec.arenaReadWord m2.allocations a u =
        if u = x.bits.toNat then wordSv.bits.toNat else Spec.arenaReadWord m1.allocations a u := fun u => by
      have h4 :=
        (arenaLinkUpdated_word hW3 u).trans ((arenaLinkUpdated_word hW2 u).trans
          ((arenaLinkUpdated_word hW1 u).trans (arenaLinkUpdated_word hW0 u)))
      rw [arenaU32Updated_word_eq hW6 u, arenaU32Updated_width_word hW5 u]
      rcases hW4 with ⟨_, hEq⟩ | ⟨_, hUp⟩
      · rw [hEq, h4]
      · rw [arenaLinkUpdated_word hUp u, h4]
    constructor
    · rw [hNxE, hNwxE]; split
      · rw [hWrd2, ite_eq_left rfl]
      · rfl
    · rw [hWrd2, ite_eq_right (Ne.symm hNe), hWyS]
  have hRepStep : ∀ st : WordIET,
      ArenaRepresentsWordIET m1.allocations a v nodes
        x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
        m left0 st →
      Spec.decodeTapeWord m1.allocations v wordSv.bits.toNat = st.word x.bits.toNat ++ st.word y.bits.toNat →
      ArenaRepresentsWordIET m2.allocations a v nodes
        nx.bits.toNat y.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat wy.bits.toNat
        m left'.bits.toNat st.step := by
    intro st hRep hDec
    have hAwLe := (elimLists_step_bounds hC1C.2.2.2.2.2.2.2.2.2 hLeftPos).2.2.2.2.2.1
    rw [hLeftEq, hNxE, hNawE, hNwxE, hNbwSub (by omega)]
    exact arenaRep_step_aw_lt_bw hC1C.1 hLeftPos hNe hLt hAwLe hDec hW0 hW1 hW2 hW3 hW4 hW5 hW6 hRep
  have hChkNx := checkValV2_scalar_ok hNxW hNxS hNxWf
  have hChkNaw := checkValV2_scalar_ok hNawW hNawS hNawWf
  have hChkNbw := checkValV2_scalar_ok hNbwW hNbwS hNbwWf
  have hChkNwx := checkValV2_scalar_ok hNwxW hNwxS hNwxWf
  refine ⟨m2, nx, naw, nbw, nwx, hNxW, hNxS, hNxWf, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
    hNwxW, hNwxS, hNwxWf, hC2, hSync, hRepStep, hIds, ?_⟩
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
      (wx.bits.toNat = Spec.arenaReadWord m1.allocations a x.bits.toNat →
        wx.bits.toNat = Spec.arenaReadWord m2.allocations a x.bits.toNat ∧
        nwy.bits.toNat = Spec.arenaReadWord m2.allocations a ny.bits.toNat) ∧
      (∀ st : WordIET,
        ArenaRepresentsWordIET m1.allocations a v nodes
          x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
          m left0 st →
        Spec.decodeTapeWord m1.allocations v wordSv.bits.toNat = st.word x.bits.toNat ++ st.word y.bits.toNat →
        ArenaRepresentsWordIET m2.allocations a v nodes
          x.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat wx.bits.toNat nwy.bits.toNat
          m left'.bits.toNat st.step) ∧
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
  have hSync : wx.bits.toNat = Spec.arenaReadWord m1.allocations a x.bits.toNat →
      wx.bits.toNat = Spec.arenaReadWord m2.allocations a x.bits.toNat ∧
      nwy.bits.toNat = Spec.arenaReadWord m2.allocations a ny.bits.toNat := by
    intro hWxS
    have hWrd2 : ∀ u, Spec.arenaReadWord m2.allocations a u =
        if u = y.bits.toNat then wordSv.bits.toNat else Spec.arenaReadWord m1.allocations a u := fun u => by
      have h4 :=
        (arenaLinkUpdated_word hW3 u).trans ((arenaLinkUpdated_word hW2 u).trans
          ((arenaLinkUpdated_word hW1 u).trans (arenaLinkUpdated_word hW0 u)))
      rw [arenaU32Updated_word_eq hW6 u, arenaU32Updated_width_word hW5 u]
      rcases hW4 with ⟨_, hEq⟩ | ⟨_, hUp⟩
      · rw [hEq, h4]
      · rw [arenaLinkUpdated_word hUp u, h4]
    constructor
    · rw [hWrd2, ite_eq_right hNe, hWxS]
    · rw [hNyE, hNwyE]; split
      · rw [hWrd2, ite_eq_left rfl]
      · rfl
  have hRepStep : ∀ st : WordIET,
      ArenaRepresentsWordIET m1.allocations a v nodes
        x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
        m left0 st →
      Spec.decodeTapeWord m1.allocations v wordSv.bits.toNat = st.word x.bits.toNat ++ st.word y.bits.toNat →
      ArenaRepresentsWordIET m2.allocations a v nodes
        x.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat wx.bits.toNat nwy.bits.toNat
        m left'.bits.toNat st.step := by
    intro st hRep hDec
    have hBwLe := (elimLists_step_bounds hC1C.2.2.2.2.2.2.2.2.2 hLeftPos).2.2.2.2.2.2.2.1
    rw [hLeftEq, hNyE, hNbwE, hNwyE, hNawSub (by omega)]
    exact arenaRep_step_aw_gt_bw hC1C.1 hLeftPos hNe hGt hBwLe hDec hW0 hW1 hW2 hW3 hW4 hW5 hW6 hRep
  have hChkNy := checkValV2_scalar_ok hNyW hNyS hNyWf
  have hChkNaw := checkValV2_scalar_ok hNawW hNawS hNawWf
  have hChkNbw := checkValV2_scalar_ok hNbwW hNbwS hNbwWf
  have hChkNwy := checkValV2_scalar_ok hNwyW hNwyS hNwyWf
  refine ⟨m2, ny, naw, nbw, nwy, hNyW, hNyS, hNyWf, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
    hNwyW, hNwyS, hNwyWf, hC2, hSync, hRepStep, hIds, ?_⟩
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
      nwx.bits.toNat = Spec.arenaReadWord m2.allocations a nx.bits.toNat ∧
      nwy.bits.toNat = Spec.arenaReadWord m2.allocations a ny.bits.toNat ∧
      (∀ st : WordIET,
        ArenaRepresentsWordIET m1.allocations a v nodes
          x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
          m left0 st →
        Spec.decodeTapeWord m1.allocations v wordSv.bits.toNat = st.word x.bits.toNat ++ st.word y.bits.toNat →
        ArenaRepresentsWordIET m2.allocations a v nodes
          nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
          m left'.bits.toNat st.step) ∧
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
  have hSyncX : nwx.bits.toNat = Spec.arenaReadWord m2.allocations a nx.bits.toNat := by
    rw [hNxE, hNwxE]; split
    · rw [arenaU32Updated_word_eq hW7 x.bits.toNat, ite_eq_left rfl]
    · rfl
  have hSyncY : nwy.bits.toNat = Spec.arenaReadWord m2.allocations a ny.bits.toNat := by
    rw [hNyE, hNwyE]
  have hRepStep : ∀ st : WordIET,
      ArenaRepresentsWordIET m1.allocations a v nodes
        x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
        m left0 st →
      Spec.decodeTapeWord m1.allocations v wordSv.bits.toNat = st.word x.bits.toNat ++ st.word y.bits.toNat →
      ArenaRepresentsWordIET m2.allocations a v nodes
        nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
        m left'.bits.toNat st.step := by
    intro st hRep hDec
    have hAwLe := (elimLists_step_bounds hC1C.2.2.2.2.2.2.2.2.2 hLeftPos).2.2.2.2.2.1
    rw [hLeftEq, hNxE, hNyE, hNawE, hNbwE, hNwxE, hNwyE]
    exact arenaRep_step_aw_eq_bw hC1C.1 hLeftPos hNe hEq hAwLe hDec hW0 hW1 hW2 hW3 hW4 hW5 hW6 hW7 hRep
  have hChkNx := checkValV2_scalar_ok hNxW hNxS hNxWf
  have hChkNy := checkValV2_scalar_ok hNyW hNyS hNyWf
  have hChkNaw := checkValV2_scalar_ok hNawW hNawS hNawWf
  have hChkNbw := checkValV2_scalar_ok hNbwW hNbwS hNbwWf
  have hChkNwx := checkValV2_scalar_ok hNwxW hNwxS hNwxWf
  have hChkNwy := checkValV2_scalar_ok hNwyW hNwyS hNwyWf
  refine ⟨m2, nx, ny, naw, nbw, nwx, nwy,
    hNxW, hNxS, hNxWf, hNyW, hNyS, hNyWf, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
    hNwxW, hNwxS, hNwxWf, hNwyW, hNwyS, hNwyWf, hC2, hSyncX, hSyncY, hRepStep, hIds, ?_⟩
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
      left'.bits.toNat =
        leftSv.bits.toNat - (if aw.bits.toNat < bw.bits.toNat then aw.bits.toNat else bw.bits.toNat) ∧
      left'.bits.toNat < leftSv.bits.toNat ∧
      Spec.CoupledInv ⟨m'.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
        nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
        m left'.bits.toNat ∧
      (wx.bits.toNat = Spec.arenaReadWord m0.allocations a x.bits.toNat ∧
       wy.bits.toNat = Spec.arenaReadWord m0.allocations a y.bits.toNat →
        nwx.bits.toNat = Spec.arenaReadWord m'.allocations a nx.bits.toNat ∧
        nwy.bits.toNat = Spec.arenaReadWord m'.allocations a ny.bits.toNat) ∧
      (∀ st : WordIET,
        ArenaRepresentsWordIET m0.allocations a v nodes
          x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
          m leftSv.bits.toNat st →
        failed' = false →
        ArenaRepresentsWordIET m'.allocations a v nodes
          nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
          m left'.bits.toNat st.step) ∧
      (∀ alloc, alloc ∈ m'.allocations → alloc.allocId ∈ allocIdsOf m0.allocations) ∧
      SafeTraceTo (prog 17) Spec.safetyPre
        (stateV2 (frameV2 17 7 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stopSv)), .immediate (some (.bool false)), .immediate (some (.scalar leftSv)), .immediate (some (.scalar takenSv)), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m0)
        (stateV2 (frameV2 17 7 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), .immediate (some (.scalar nx)), LocalSlot.dead, .immediate (some (.scalar ny)), LocalSlot.dead, .immediate (some (.scalar naw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nbw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nwx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar nwy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m') := by
  have hC0C := hC0
  rcases hC0 with ⟨hDisj0, hLimLt, _, hT0, hAW0, hWxIn, hWyIn, _, _, hEL0⟩
  rcases b17_iter_prefix hLeftW hLeftS hLeftWf hTakW hTakS hTakWf hXW hXS hXWf hYW hYS hYWf
      hAwW hAwS hAwWf hBwW hBwS hBwWf hLeftPos hEL0 with
    ⟨wSv, left', taken', _, _, _, hWNat, _, _, hLW', hLS', hLWf', hLNat', hLLt,
     hTakW', hTakS', hTakWf', hPre⟩
  have hLeftDec : left'.bits.toNat =
      leftSv.bits.toNat - (if aw.bits.toNat < bw.bits.toNat then aw.bits.toNat else bw.bits.toNat) := by
    rw [hLNat', hWNat]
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
       h13, h14, h15, h16, h17, h18, hC2, hSyncX, hSyncY, hRepBr, hIds, hBr⟩
    refine ⟨m2, stopSv, left', taken', nx, ny, naw, nbw, nwx, nwy, false,
      hStopW, hStopS, hStopWf, hLW', hLS', hLWf', hTakW', hTakS', hTakWf',
      h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15, h16, h17, h18,
      Nat.le_refl _, hLeftDec, hLLt, hC2, fun _ => ⟨hSyncX, hSyncY⟩,
      fun st hRep _ => hRepBr st hRep, hIds, hPre.trans ?_⟩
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
       hStLe, hT1, hWord1, hFrame, hDecJoin, hIds01, hSl12, hDe12, hChkJ, hTr12⟩
    have ⟨hC1, hWord1'⟩ := coupled_frame_join_word hC0C hStLe hT1 hFrame hWord1
    have hWrd01 : ∀ u, Spec.arenaReadWord m1.allocations a u = Spec.arenaReadWord m0.allocations a u :=
      fun u => tapeOnlyAfterStop_preserves_readU32At_arena hDisj0 hFrame
    have hPrepRep : ∀ st : WordIET,
        ArenaRepresentsWordIET m0.allocations a v nodes
          x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
          m leftSv.bits.toNat st →
        failed' = false →
        ArenaRepresentsWordIET m1.allocations a v nodes
          x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
          m leftSv.bits.toNat st ∧
        Spec.decodeTapeWord m1.allocations v wordSv.bits.toNat = st.word x.bits.toNat ++ st.word y.bits.toNat := by
      intro st hRep hFailF
      have ⟨_, _, _, _, _, _, hStWx, hStWy⟩ := arenaRep_tails_and_words hRep hLeftPos
      refine ⟨arenaRep_frame_tape hDisj0 hT0 hT1 hFrame hAW0 hWxIn hWyIn hRep, ?_⟩
      rw [hDecJoin hFailF, hStWx, hStWy]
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
        ⟨m2, nx, naw, nbw, nwx, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12,
         hC2, hSyncBr, hRepBr, hIds12, hBr⟩
      refine ⟨m2, stop', left', taken', nx, y, naw, nbw, nwx, wy, failed',
        hStW', hStS', hStWf', hLW', hLS', hLWf', hTakW', hTakS', hTakWf',
        h1, h2, h3, hYW, hYS, hYWf, h4, h5, h6, h7, h8, h9, h10, h11, h12, hWyW, hWyS, hWyWf,
        hStLe, hLeftDec, hLLt, hC2,
        fun ⟨_, hWyS⟩ => hSyncBr (by rw [hWrd01]; exact hWyS),
        fun st hRep hFailF => let ⟨hR1, hD1⟩ := hPrepRep st hRep hFailF; hRepBr st hR1 hD1,
        allocIds_trans hIds01 hIds12, (hPre.trans hTo19).trans ?_⟩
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
          ⟨m2, ny, naw, nbw, nwy, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12,
           hC2, hSyncBr, hRepBr, hIds12, hBr⟩
        refine ⟨m2, stop', left', taken', x, ny, naw, nbw, wx, nwy, failed',
          hStW', hStS', hStWf', hLW', hLS', hLWf', hTakW', hTakS', hTakWf',
          hXW, hXS, hXWf, h1, h2, h3, h4, h5, h6, h7, h8, h9, hWxW, hWxS, hWxWf, h10, h11, h12,
          hStLe, hLeftDec, hLLt, hC2,
          fun ⟨hWxS, _⟩ => hSyncBr (by rw [hWrd01]; exact hWxS),
          fun st hRep hFailF => let ⟨hR1, hD1⟩ := hPrepRep st hRep hFailF; hRepBr st hR1 hD1,
          allocIds_trans hIds01 hIds12, (hPre.trans hTo19).trans ?_⟩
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
           h13, h14, h15, h16, h17, h18, hC2, hSyncX, hSyncY, hRepBr, hIds12, hBr⟩
        refine ⟨m2, stop', left', taken', nx, ny, naw, nbw, nwx, nwy, failed',
          hStW', hStS', hStWf', hLW', hLS', hLWf', hTakW', hTakS', hTakWf',
          h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15, h16, h17, h18,
          hStLe, hLeftDec, hLLt, hC2,
          fun _ => ⟨hSyncX, hSyncY⟩,
          fun st hRep hFailF => let ⟨hR1, hD1⟩ := hPrepRep st hRep hFailF; hRepBr st hR1 hD1,
          allocIds_trans hIds01 hIds12, (hPre.trans hTo19).trans ?_⟩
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
        (failed = true → failed' = true) ∧
        Spec.CoupledInv ⟨m'.allocations⟩ a v nodes len limitSv.bits.toNat stop'.bits.toNat
          nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
          m left'.bits.toNat ∧
        (wx.bits.toNat = Spec.arenaReadWord m0.allocations a x.bits.toNat ∧
         wy.bits.toNat = Spec.arenaReadWord m0.allocations a y.bits.toNat →
          nwx.bits.toNat = Spec.arenaReadWord m'.allocations a nx.bits.toNat ∧
          nwy.bits.toNat = Spec.arenaReadWord m'.allocations a ny.bits.toNat) ∧
        (∀ st : WordIET,
          ArenaRepresentsWordIET m0.allocations a v nodes
            x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
            m leftSv.bits.toNat st →
          failed' = false →
          left'.bits.toNat = 0 ∧
          ArenaRepresentsWordIET m'.allocations a v nodes
            nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
            m 0 (st.elimToWidth m)) ∧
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
      Nat.le_refl _, .inl hFuel, fun h => h, hC0, fun h => h,
      fun st hRep _ => by
        rw [hFuel] at hRep
        have hEqElim : st.elimToWidth m = st := elimToWidth_of_le st m (by have := hRep.2.2.2.2.2.2.2.2.2; omega)
        rw [hEqElim]
        exact ⟨hFuel, hRep⟩,
      fun _ hm => mem_allocIdsOf hm, ?_⟩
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
        Nat.le_refl _, .inr rfl, fun _ => rfl, hC0, fun h => h,
        (fun _ _ hF => by cases hF),
        fun _ hm => mem_allocIdsOf hm, ?_⟩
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
         hWx1W, hWx1S, hWx1Wf, hWy1W, hWy1S, hWy1Wf, hStLe1, _, hL1Lt, hC1, hSync1, hRep1, hIds01, hStep1⟩
      rcases ih l1.bits.toNat (by omega) cm m1 a v limitSv st1 l1 t1 x1 y1 aw1 bw1 wx1 wy1 f1 nodes len m
          rfl hAW hVW hLimW hLimS hLimWf hSt1W hSt1S hSt1Wf
          hL1W hL1S hL1Wf hT1W hT1S hT1Wf hX1W hX1S hX1Wf hY1W hY1S hY1Wf
          hAw1W hAw1S hAw1Wf hBw1W hBw1S hBw1Wf hWx1W hWx1S hWx1Wf hWy1W hWy1S hWy1Wf
          hBoundA hBoundV hC1 with
        ⟨m2, st2, l2, t2, x2, y2, aw2, bw2, wx2, wy2, f2,
         h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15, h16, h17, h18,
         h19, h20, h21, hStLe2, hExit, hFailMono2, hC2, hSync2, hRep2, hIds12, hRest⟩
      exact ⟨m2, st2, l2, t2, x2, y2, aw2, bw2, wx2, wy2, f2,
        h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15, h16, h17, h18,
        h19, h20, h21, Nat.le_trans hStLe1 hStLe2, hExit, (fun h => by cases h), hC2,
        (fun hS => hSync2 (hSync1 hS)),
        (fun st hRep hF2 => by
          have hF1 : f1 = false := by
            cases h1' : f1 with
            | false => rfl
            | true => exact False.elim (by rw [hFailMono2 h1'] at hF2; cases hF2)
          have hRepStep := hRep1 st hRep hF1
          have ⟨hL2Z, hRepEnd⟩ := hRep2 st.step hRepStep hF2
          have hElimStep : st.elimToWidth m = st.step.elimToWidth m :=
            elimToWidth_of_gt st m hRep.1 (fun u hu => (hRep.2.1 u hu).1)
              (by have := hRep.2.2.2.2.2.2.2.2.2; omega)
          rw [hElimStep]
          exact ⟨hL2Z, hRepEnd⟩),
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
      (∀ st : WordIET,
        wx.bits.toNat = Spec.arenaReadWord m1.allocations a x.bits.toNat →
        wy.bits.toNat = Spec.arenaReadWord m1.allocations a y.bits.toNat →
        ArenaRepresentsWordIET m1.allocations a v nodes
          x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
          m left'.bits.toNat st →
        ArenaFlushedRepresentsWordIET m2.allocations a v nodes m left'.bits.toNat st) ∧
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
    ⟨m2, l10, hSl10, hDe10, hIds12, hInv2, hOther, hWords, hL00, hL01, hLinks, hWidths, hTr10⟩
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
  refine ⟨m2, hInv2, hT2, hAW2,
    fun st hWxS hWyS hRep =>
      arenaRep_flush_exit hDisj hXLt hYLt hWxS hWyS hOther hWords hL00 hL01 hLinks hWidths hRep,
    hIds12, ?_⟩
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
      x.bits.toNat = Spec.arenaReadLink m0.allocations a 0 0 0 ∧
      y.bits.toNat = Spec.arenaReadLink m0.allocations a 0 1 0 ∧
      aw.bits.toNat = Spec.arenaReadWidth m0.allocations a x.bits.toNat ∧
      bw.bits.toNat = Spec.arenaReadWidth m0.allocations a y.bits.toNat ∧
      wx.bits.toNat = Spec.arenaReadWord m0.allocations a x.bits.toNat ∧
      wy.bits.toNat = Spec.arenaReadWord m0.allocations a y.bits.toNat ∧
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
    hBwW, hBwS, hBwWf, hWxW, hWxS, hWxWf, hWyW, hWyS, hWyWf, hC0,
    hXRd, hYRd, hAwRd, hBwRd, hWxRd, hWyRd, ?_⟩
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

/-! ## Section 4: Top-Level Loop-Step and Loop-Exit Refinement Theorems -/

/-- Well-formedness of loop-head MIR registers and 64-bit pointer offset bounds required by
Profile v2 execution of `eliminate_narrow_raw`. -/
def LoopRegsWf (a v : PtrVal)
    (limit stop left taken x y aw bw wx wy : ScalarVal) (nodes len : Nat) : Prop :=
  a.width = .isize ∧ v.width = .isize ∧
  limit.width = .isize ∧ limit.signed = false ∧ limit.wf = true ∧
  stop.width = .isize ∧ stop.signed = false ∧ stop.wf = true ∧
  left.width = .i32 ∧ left.signed = false ∧ left.wf = true ∧
  taken.width = .isize ∧ taken.signed = false ∧ taken.wf = true ∧
  x.width = .i32 ∧ x.signed = false ∧ x.wf = true ∧
  y.width = .i32 ∧ y.signed = false ∧ y.wf = true ∧
  aw.width = .i32 ∧ aw.signed = false ∧ aw.wf = true ∧
  bw.width = .i32 ∧ bw.signed = false ∧ bw.wf = true ∧
  wx.width = .i32 ∧ wx.signed = false ∧ wx.wf = true ∧
  wy.width = .i32 ∧ wy.signed = false ∧ wy.wf = true ∧
  a.offsetBytes.toNat + 16 * nodes < Nat.pow 2 64 ∧
  v.offsetBytes.toNat + len < Nat.pow 2 64

/-- Loop-head MIR frame of `Captured.body_17` (`eliminate_narrow_raw`) at `bb7`, statement 0,
carrying the concrete registers `(a, v, limit, stop, failed, left, taken, x, y, aw, bw, wx, wy)`. -/
noncomputable def elimLoopHeadState (cm : CallerMemory) (mem : MemoryState)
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

/-- Loop-exit MIR frame of `Captured.body_17` (`eliminate_narrow_raw`) at `bb31`, statement 3
(immediately before `flush_exit`). -/
noncomputable def elimLoopExitState (cm : CallerMemory) (mem : MemoryState)
    (a v : PtrVal) (limit stop left taken x y aw bw wx wy : ScalarVal) (failed : Bool) : State :=
  let locals :=
    initLocalsLoop Captured.body_17
      [.tuple [.ptr a], .ptr v, .scalar limit, .scalar stop, .bool failed, .scalar left, .scalar taken]
      0 Captured.body_17.locals
  let set (ls : List LocalSlot) (i : Nat) (s : LocalSlot) : List LocalSlot :=
    (setElem? ls i s).getD ls
  let ls :=
    set (set (set (set (set (set locals 8 (.immediate (some (.scalar x))))
      10 (.immediate (some (.scalar y))))
      12 (.immediate (some (.scalar aw))))
      15 (.immediate (some (.scalar bw))))
      18 (.immediate (some (.scalar wx))))
      21 (.immediate (some (.scalar wy)))
  stateV2 (frameV2 17 31 3 ls) cm mem

theorem elimLoopHeadState_eq (cm : CallerMemory) (mem : MemoryState)
    (a v : PtrVal) (limit stop left taken x y aw bw wx wy : ScalarVal) (failed : Bool) :
    elimLoopHeadState cm mem a v limit stop left taken x y aw bw wx wy failed =
      stateV2 (frameV2 17 7 0 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limit)), .immediate (some (.scalar stop)), .immediate (some (.bool failed)), .immediate (some (.scalar left)), .immediate (some (.scalar taken)), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm mem := by
  unfold elimLoopHeadState
  dsimp only
  rw [b17_initLoc]
  rfl

theorem elimLoopExitState_eq (cm : CallerMemory) (mem : MemoryState)
    (a v : PtrVal) (limit stop left taken x y aw bw wx wy : ScalarVal) (failed : Bool) :
    elimLoopExitState cm mem a v limit stop left taken x y aw bw wx wy failed =
      stateV2 (frameV2 17 31 3 [.immediate none, .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limit)), .immediate (some (.scalar stop)), .immediate (some (.bool failed)), .immediate (some (.scalar left)), .immediate (some (.scalar taken)), .immediate (some (.scalar x)), LocalSlot.dead, .immediate (some (.scalar y)), LocalSlot.dead, .immediate (some (.scalar aw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar bw)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wx)), LocalSlot.dead, LocalSlot.dead, .immediate (some (.scalar wy)), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm mem := by
  unfold elimLoopExitState
  dsimp only
  rw [b17_initLoc]
  rfl

/-- **Single-Iteration Refinement (`eliminate_narrow_raw` ↔ `WordIET.step`)**:
Starting at `bb7` with `left > 0`, `failed = false`, `LoopRegsWf`, `CoupledInv`, and
`ArenaRepresentsWordIET ... st`, one iteration (`bb7 → bb7`) decreases `left` by `min(aw, bw)`
and, whenever `failed' = false`, leaves the concrete arena, tape, and registers representing
`st.step` across all four branches (`x = y`, `aw < bw`, `bw < aw`, `aw = bw`). -/
theorem eliminate_narrow_iter_refines_wordIET_step
    (cm : CallerMemory) (mem : MemoryState)
    (a v : PtrVal) (limit stop left taken x y aw bw wx wy : ScalarVal)
    (nodes len m : Nat) (st : WordIET)
    (hRegs : LoopRegsWf a v limit stop left taken x y aw bw wx wy nodes len)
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
  rcases hRegs with ⟨hAW, hVW, hLimW, hLimS, hLimWf, hStopW, hStopS, hStopWf,
    hLeftW, hLeftS, hLeftWf, hTakW, hTakS, hTakWf, hXW, hXS, hXWf, hYW, hYS, hYWf,
    hAwW, hAwS, hAwWf, hBwW, hBwS, hBwWf, hWxW, hWxS, hWxWf, hWyW, hWyS, hWyWf,
    hBoundA, hBoundV⟩
  rcases elim_loop_iter hAW hVW hLimW hLimS hLimWf hStopW hStopS hStopWf
      hLeftW hLeftS hLeftWf hTakW hTakS hTakWf hXW hXS hXWf hYW hYS hYWf
      hAwW hAwS hAwWf hBwW hBwS hBwWf hWxW hWxS hWxWf hWyW hWyS hWyWf
      hBoundA hBoundV hLeftPos hCoupled with
    ⟨mem', stop', left', taken', x', y', aw', bw', wx', wy', failed',
     _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _,
     _, hLeftDec, _, _, _, hRepStep, _, hTr⟩
  refine ⟨mem', stop', left', taken', x', y', aw', bw', wx', wy', failed',
    hLeftDec, ?_, fun hFail => hRepStep st hRep hFail⟩
  rw [elimLoopHeadState_eq, elimLoopHeadState_eq]
  exact hTr

/-- **Loop-Level Refinement (`eliminate_narrow_raw` loop ↔ `WordIET.elimToWidth`)**:
Running the entire `while left != 0 && !failed` loop (`bb7 → bb31`, stmt 3) from a state
representing `st : WordIET` with `st.totalWidth = m + left` exits with `left' = 0 ∨ failed' = true`,
and whenever the flat tape does not overflow (`failed' = false`), `left' = 0` and the arena
at loop exit represents `st.elimToWidth m`. -/
theorem eliminate_narrow_run_refines_elimToWidth
    (cm : CallerMemory) (mem : MemoryState)
    (a v : PtrVal) (limit stop left taken x y aw bw wx wy : ScalarVal) (failed : Bool)
    (nodes len m : Nat) (st : WordIET)
    (hRegs : LoopRegsWf a v limit stop left taken x y aw bw wx wy nodes len)
    (hCoupled : CoupledInv ⟨mem.allocations⟩ a v nodes len limit.bits.toNat stop.bits.toNat
      x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
      m left.bits.toNat)
    (hRep : ArenaRepresentsWordIET mem.allocations a v nodes
      x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
      m left.bits.toNat st) :
    ∃ (mem' : MemoryState)
      (stop' left' taken' x' y' aw' bw' wx' wy' : ScalarVal) (failed' : Bool),
      (left'.bits.toNat = 0 ∨ failed' = true) ∧
      SafeTraceTo (entryProgForBody Captured.program 17) Spec.safetyPre
        (elimLoopHeadState cm mem a v limit stop left taken x y aw bw wx wy failed)
        (elimLoopExitState cm mem' a v limit stop' left' taken' x' y' aw' bw' wx' wy' failed') ∧
      (failed' = false →
        left'.bits.toNat = 0 ∧
        ArenaRepresentsWordIET mem'.allocations a v nodes
          x'.bits.toNat y'.bits.toNat aw'.bits.toNat bw'.bits.toNat wx'.bits.toNat wy'.bits.toNat
          m 0 (st.elimToWidth m)) := by
  rcases hRegs with ⟨hAW, hVW, hLimW, hLimS, hLimWf, hStopW, hStopS, hStopWf,
    hLeftW, hLeftS, hLeftWf, hTakW, hTakS, hTakWf, hXW, hXS, hXWf, hYW, hYS, hYWf,
    hAwW, hAwS, hAwWf, hBwW, hBwS, hBwWf, hWxW, hWxS, hWxWf, hWyW, hWyS, hWyWf,
    hBoundA, hBoundV⟩
  rcases elim_loop_run left.bits.toNat cm mem a v limit stop left taken x y aw bw wx wy failed nodes len m
      rfl hAW hVW hLimW hLimS hLimWf hStopW hStopS hStopWf
      hLeftW hLeftS hLeftWf hTakW hTakS hTakWf hXW hXS hXWf hYW hYS hYWf
      hAwW hAwS hAwWf hBwW hBwS hBwWf hWxW hWxS hWxWf hWyW hWyS hWyWf
      hBoundA hBoundV hCoupled with
    ⟨mem', stop', left', taken', x', y', aw', bw', wx', wy', failed',
     _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _, _,
     _, hExit, _, _, _, hRepRun, _, hTr⟩
  refine ⟨mem', stop', left', taken', x', y', aw', bw', wx', wy', failed',
    hExit, ?_, fun hFail => hRepRun st hRep hFail⟩
  rw [elimLoopHeadState_eq, elimLoopExitState_eq]
  exact hTr

/-- End-to-end summary for `body_17` (`eliminate_narrow_raw`): discharges both
`Spec.elimLoopPost` (safety, termination, invariant preservation) and
`Spec.elimLoopBridgePost` (flushed arena in caller memory represents `st.elimToWidth m`). -/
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
          (∀ st : WordIET,
            ArenaFlushedRepresentsWordIET q.callerMem.allocations a v nodes m leftSv.bits.toNat st →
            failed' = false →
            left'.bits.toNat = 0 ∧
            ArenaFlushedRepresentsWordIET cm'.allocations a v nodes m 0 (st.elimToWidth m)) ∧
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
        (∀ st : WordIET,
          ArenaFlushedRepresentsWordIET cm.allocations a v nodes m leftSv.bits.toNat st →
          failed' = false →
          left'.bits.toNat = 0 ∧
          ArenaFlushedRepresentsWordIET cm'.allocations a v nodes m 0 (st.elimToWidth m)) ∧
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
           hBwW, hBwS, hBwWf, hWxW, hWxS, hWxWf, hWyW, hWyS, hWyWf, hC0,
           hXRd0, hYRd0, hAwRd0, hBwRd0, hWxRd0, hWyRd0, hTo7⟩
        -- Loop bb7 -> bb31 (stmt 3)
        rcases elim_loop_run leftSv.bits.toNat cm m0 a v limitSv stopSv leftSv takenSv x y aw bw wx wy failed nodes len m
            rfl hAW hVW hLimW hLimS hLimWf hStopW hStopS hStopWf
            hLeftW hLeftS hLeftWf hTakW hTakS hTakWf hXW hXS hXWf hYW hYS hYWf
            hAwW hAwS hAwWf hBwW hBwS hBwWf hWxW hWxS hWxWf hWyW hWyS hWyWf
            hBoundA hBoundV hC0 with
          ⟨m1, stop', left', taken', nx, ny, naw, nbw, nwx, nwy, failed',
           hStW', hStS', hStWf', hLW', hLS', hLWf', hTW', hTS', hTWf',
           hNxW, hNxS, hNxWf, hNyW, hNyS, hNyWf, hNawW, hNawS, hNawWf, hNbwW, hNbwS, hNbwWf,
           hStLe, hExit, _, hC1, hSyncRun, hRepRun, hIds01, hLoop⟩
        -- Exit bb31 (stmt 3) -> bb37 (stmt 23)
        rcases elim_loop_exit hAW hStW' hStS' hStWf' hLW' hLS' hLWf' hTW' hTS' hTWf'
            hNxW hNxS hNxWf hNyW hNyS hNyWf hNawW hNawS hNawWf hNbwW hNbwS hNbwWf
            hBoundA hExit hC1 with
          ⟨m2, hInvA2, hInvV2, hAW2, hFlushRep, hIds12, hOut⟩
        have hDone : evalStepV2 (prog 17) (stateV2 (frameV2 17 37 23 [.immediate (some (.tuple [.scalar stop', .bool failed', .scalar left', .scalar taken'])), .immediate (some (.tuple [.ptr a])), .immediate (some (.ptr v)), .immediate (some (.scalar limitSv)), .immediate (some (.scalar stop')), .immediate (some (.bool failed')), .immediate (some (.scalar left')), .immediate (some (.scalar taken')), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, LocalSlot.dead, .immediate none, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, .immediate none, .immediate none, .immediate none, .immediate (some .unit), LocalSlot.dead, LocalSlot.dead, LocalSlot.dead, LocalSlot.dead]) cm m2) =
            .done (.returned ⟨.tuple [.scalar stop', .bool failed', .scalar left', .scalar taken'], extractCallerMemory cm m2⟩) :=
          return_sub_done rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl rfl (allocIds_trans hIds01 hIds12) rfl
        rcases (((hTo7.trans hLoop).trans hOut).to_safeTraceV2 (.done (post := fun o => o = _) hDone rfl)).to_summary hInit with
          ⟨hWF, hBeh, hCS⟩
        have hBridgeOut : ∀ st : WordIET,
            ArenaFlushedRepresentsWordIET cm.allocations a v nodes m leftSv.bits.toNat st →
            failed' = false →
            left'.bits.toNat = 0 ∧
            ArenaFlushedRepresentsWordIET (extractCallerMemory cm m2).allocations a v nodes m 0 (st.elimToWidth m) := by
          intro st hFlRep hFailF
          have hRep0 : ArenaRepresentsWordIET m0.allocations a v nodes
              x.bits.toNat y.bits.toNat aw.bits.toNat bw.bits.toNat wx.bits.toNat wy.bits.toNat
              m leftSv.bits.toNat st := by
            unfold ArenaFlushedRepresentsWordIET Spec.ArenaFlushedRepresentsWordIET at hFlRep
            dsimp only at hFlRep
            rw [hAwRd0, hBwRd0, hWxRd0, hWyRd0, hXRd0, hYRd0]
            exact hFlRep
          have ⟨hLZero, hRep1⟩ := hRepRun st hRep0 hFailF
          have ⟨hSyncX1, hSyncY1⟩ := hSyncRun ⟨hWxRd0, hWyRd0⟩
          have hRep1' : ArenaRepresentsWordIET m1.allocations a v nodes
              nx.bits.toNat ny.bits.toNat naw.bits.toNat nbw.bits.toNat nwx.bits.toNat nwy.bits.toNat
              m left'.bits.toNat (st.elimToWidth m) := by
            rw [hLZero]; exact hRep1
          have hFl2 := hFlushRep (st.elimToWidth m) hSyncX1 hSyncY1 hRep1'
          rw [hLZero] at hFl2
          exact ⟨hLZero, arenaFlushedRep_extractCaller hInvAO hInvVO hInvA2 hInvV2 hFl2⟩
        exact ⟨stop', left', taken', failed', extractCallerMemory cm m2, hStLe, hExit,
          narrowArenaInv_extractCaller hInvAO hInvA2,
          tapeInv_extractCaller hInvVO hInvV2,
          arenaWordsValid_extractCaller hInvAO hInvVO hInvA2 hInvV2 hAW2,
          hBridgeOut, hWF, hBeh, hCS⟩
  rcases hSafe with ⟨n0, l0, m0, hD0, hL0, hA0, hV0, hW0, hE0⟩
  rcases hRun n0 l0 m0 hD0 hL0 hA0 hV0 hW0 hE0 with ⟨_, _, _, _, _, _, _, _, _, _, _, hWF, _, hCS⟩
  exact ⟨hWF, hCS, fun n l m hD hL hA hV hW hE =>
    let ⟨st', l', t', f', cm', h1, h2, h3, h4, h5, hBr, _, hB, _⟩ := hRun n l m hD hL hA hV hW hE
    ⟨st', l', t', f', cm', h1, h2, h3, h4, h5, hBr, hB⟩⟩

end Bridge

end
