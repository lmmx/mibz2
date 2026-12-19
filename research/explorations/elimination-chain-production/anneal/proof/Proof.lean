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
import Bridge
import Anneal.MirWp.V2StepShield
import Anneal.MirWp.V2ReturnMem
import Anneal.CallSummaryV2

/-!
  Anneal Profile v2 end-to-end safety, coupled-invariant, and functional `WordIET` bridge proof
  for `elim_narrow_anneal` (all 18 captured bodies):

  - `WordIETMirror`: Mathlib-free `WordIET` state, `step`, and `elimToWidth` specification seam
    (byte-identical to `research/lean-bwt/LeanBwt/WordIETMirror.lean`).
  - `ElimHelpers`: `body_0..body_10` (`NarrowArena` helpers, `inline_join`, `flush_exit`).
  - `ElimSteps`: `body_11..body_16` (`put_cold_raw`, `join_word`, `step_same_node`,
    `step_aw_lt_bw`, `step_aw_gt_bw`, `step_aw_eq_bw`).
  - `Bridge`: `WordIET` laws (`wordIET_step_four_branches`, `step_totalWidth`, `elimToWidth`),
    4-branch `ArenaRepresentsWordIET` preservation, `body_17` (`eliminate_narrow_raw`),
    `eliminate_narrow_iter_refines_wordIET_step`, `eliminate_narrow_run_refines_elimToWidth`,
    and `body17_summary`.
  - `Proof` (this file): `all_bodies_verified`, `spec_property_ok` (including
    `Spec.elimLoopBridgePost`), and `Proof.verify`.
-/

set_option maxHeartbeats 200000

open Trusted.MirAst Trusted.MirSemantics Anneal.MirWp Anneal.CallSummaryV2
open ElimCore ElimLoop ElimHelpers ElimSteps Bridge

namespace Proof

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
    Spec.elimLoopPost Captured.program ∧ Spec.elimLoopBridgePost Captured.program := by
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_, ?_, ?_⟩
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
    rcases (body17_summary _ hV ⟨n, l, m, hD, hL, hA, hV', hW, hE⟩).2.2 n l m hD hL hA hV' hW hE with
      ⟨st', l', t', f', cm', h1, h2, h3, h4, h5, _, hB⟩
    exact ⟨st', l', t', f', cm', h1, h2, h3, h4, h5, hB⟩
  · unfold Spec.elimLoopBridgePost; rw [body_at_17]; dsimp only
    intro q hV; rcases q with ⟨args, cm⟩; rcases args_shape_elim_loop hV.2.1 with ⟨_, _, _, _, _, _, _, rfl⟩
    dsimp only; intro n l m st hD hL hA hV' hW hE hRep
    rcases (body17_summary _ hV ⟨n, l, m, hD, hL, hA, hV', hW, hE⟩).2.2 n l m hD hL hA hV' hW hE with
      ⟨st', l', t', f', cm', h1, h2, h3, h4, h5, hBr, hB⟩
    exact ⟨st', l', t', f', cm', h1, h2, h3, h4, h5, hBr st hRep, hB⟩

theorem spec_property_ok : Spec.property Captured.program := by
  rcases post_0_10 with ⟨h0, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10⟩
  rcases post_11_17 with ⟨h11, h12, h13, h14, h15, h16, h17, h17b⟩
  exact ⟨h0, h1, h2, h3, h4, h5, h6, h7, h8, h9, h10, h11, h12, h13, h14, h15, h16, h17, h17b⟩

/-- Top-level Anneal Profile v2 verification theorem covering all 18 captured bodies (`body_0..body_17`)
and the end-to-end `WordIET` functional refinement postcondition (`Spec.elimLoopBridgePost`). -/
public theorem verify : Expected.claim :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, all_bodies_verified, spec_property_ok⟩

end Proof
