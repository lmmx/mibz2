module

public import LeanBwt.Routes.Fallback

/-!
# Multi-Segment / Multi-Lane Parallel BWT Walks (`src/bwt.rs`, `src/coop.rs`)

Formalizes the shipped multi-segment inverse-BWT walks in `src/bwt.rs` (`walk_segments`,
`walk_segments_room`, `walk_back_room`, `SegScratch::assemble`, `SegScratch::assemble_reversed`)
and `src/coop.rs` (`coop::walk_room`, `coop::walk_room_back`) directly via first-return maps
(`LeanBwt.FirstReturn`), parameterized over an **arbitrary** set of marked segment-start rows.

## Mathematical Content

Given any column `L : List UInt8`, primary index `origPtr < L.length`, and **any** boolean
start-row predicate `isStart : ℕ → Bool` (modelling the pseudo-random starts bitmap / MSB flag
in `src/bwt.rs:1182-1192, 1567`):

1. **Forward segmented walk (`walkSegmentedFwd`)**: marks `r₀ = Ψ(origPtr)` alongside `isStart`,
   traces each segment forward along `Ψ = Tuple.sort L` until hitting any marked row, and joins
   segments from `r₀` to length `n` (`SegScratch::assemble`, `src/bwt.rs:917`).
   - Proves `walkSegmentedFwd_eq_walkPlain`: exact equality to `walkPlain` (hence `LeanBwt.invertBWT`)
     for **every** column `L` (BWT, periodic, or arbitrary multi-cycle) and **every** `isStart`.
2. **Backward segmented walk (`walkSegmentedBack`)**: marks `origPtr` alongside `isStart`,
   traces each segment backward along `LF` while reversing its bytes (`reverse_copy_scalar` /
   `reverse_copy_avx2`, `src/bwt.rs:959,988`), prepends segments in visit order until returning
   to `origPtr`'s segment (`SegScratch::assemble_reversed`, `src/bwt.rs:1024-1058`), and tiles
   any short cycle via `repeatDoubling` (`repeat_cycle`, `src/bwt.rs:1061`).
   - Proves `walkSegmentedBack_eq_walkPlain`: exact equality to `walkPlain` (hence `LeanBwt.invertBWT`)
     for **every** column `L` and **every** `isStart`.
-/

@[expose] public section

namespace LeanBwt.Routes

/-! ### Forward Multi-Segment Walk (`walk_segments`, `walk_segments_room`, `SegScratch::assemble`) -/

/-- Trace one forward segment in `tt_psi` from `cur` until hitting a row satisfying `mark`
(or exhausting `fuel`). Emits at least one byte when `fuel > 0`. -/
def traceSegFwdAux (tt : Array (UInt8 × ℕ)) (mark : ℕ → Bool) (cur : ℕ) : ℕ → List UInt8 × ℕ
  | 0 => ([], cur)
  | fuel + 1 =>
    let e := tt.getD cur (0, 0)
    if mark e.2 then
      ([e.1], e.2)
    else
      let (rest, nextStart) := traceSegFwdAux tt mark e.2 fuel
      (e.1 :: rest, nextStart)

/-- Join forward segments starting from `cur` for `segFuel` segment hops (`n` hops always suffice
because every segment emits `≥ 1` byte), returning concatenated bytes. -/
def assembleFwdAux (tt : Array (UInt8 × ℕ)) (mark : ℕ → Bool) (n cur : ℕ) : ℕ → List UInt8
  | 0 => []
  | segFuel + 1 =>
    let (segBytes, nextStart) := traceSegFwdAux tt mark cur n
    segBytes ++ assembleFwdAux tt mark n nextStart segFuel

/-- Concrete executable forward multi-segment BWT walk matching `src/bwt.rs:1177,1503,917`
(`walk_segments` / `walk_segments_room` + `SegScratch::assemble`) and `src/coop.rs`
(`coop::walk_room`) for an arbitrary start-row predicate `isStart`. -/
def walkSegmentedFwd (L : List UInt8) (origPtr : ℕ) (isStart : ℕ → Bool) :
    Except InvertError (List UInt8) :=
  if origPtr < L.length then
    let tt := buildPsiTable L
    let r0 := (tt.getD origPtr (0, 0)).2
    let mark := fun r => (r == r0) || isStart r
    .ok ((assembleFwdAux tt mark L.length r0 L.length).take L.length)
  else
    .error .badOrigPtr

/-! ### Backward Multi-Segment `LF` Walk (`walk_back_room`, `SegScratch::assemble_reversed`) -/

/-- Trace one backward `LF` segment from `cur` until hitting a row satisfying `mark`,
accumulating bytes in reverse order (`e.1 :: acc`, matching `reverse_copy` in
`SegScratch::assemble_reversed`, `src/bwt.rs:1035-1053`). -/
def traceSegBackAux (tt : Array (UInt8 × ℕ)) (mark : ℕ → Bool) (cur : ℕ) :
    ℕ → List UInt8 → List UInt8 × ℕ
  | 0, acc => (acc, cur)
  | fuel + 1, acc =>
    let e := tt.getD cur (0, 0)
    let acc' := e.1 :: acc
    if mark e.2 then
      (acc', e.2)
    else
      traceSegBackAux tt mark e.2 fuel acc'

/-- Join reversed backward segments from `cur` by prepending each segment before the previous
segments (`segBytes ++ acc`, matching filling `dst` downward from `at = n` at `src/bwt.rs:1029-1058`),
stopping upon returning to `origPtr` (`if seg == self.first { break; }`, `src/bwt.rs:1055`). -/
def assembleBackAux (tt : Array (UInt8 × ℕ)) (mark : ℕ → Bool) (n origPtr cur : ℕ) :
    ℕ → List UInt8 → List UInt8
  | 0, acc => acc
  | segFuel + 1, acc =>
    let (segBytes, nextStart) := traceSegBackAux tt mark cur n []
    let acc' := segBytes ++ acc
    if nextStart == origPtr then
      acc'
    else
      assembleBackAux tt mark n origPtr nextStart segFuel acc'

/-- Concrete executable backward multi-segment `LF` BWT walk matching `src/bwt.rs:1095,1024`
(`walk_back_room` + `SegScratch::assemble_reversed` + `repeat_cycle`) and `src/coop.rs`
(`coop::walk_room_back`) for an arbitrary start-row predicate `isStart`. -/
def walkSegmentedBack (L : List UInt8) (origPtr : ℕ) (isStart : ℕ → Bool) :
    Except InvertError (List UInt8) :=
  if origPtr < L.length then
    let tt := buildLfTable L
    let mark := fun r => (r == origPtr) || isStart r
    let cycle := assembleBackAux tt mark L.length origPtr origPtr L.length []
    .ok (repeatDoubling L.length cycle)
  else
    .error .badOrigPtr

/-! ### Shared First-Return Bound Lemma -/

private theorem firstReturnTime_le_card {α : Type*} [Fintype α] [DecidableEq α]
    (π : Equiv.Perm α) (S : Set α) [DecidablePred (· ∈ S)] {x : α} (hx : x ∈ S) :
    LeanBwt.firstReturnTime π S x hx ≤ Fintype.card α := by
  let m := LeanBwt.firstReturnTime π S x hx
  have hinj : Function.Injective (fun k : Fin m => π^[k.val] x) := by
    intro a b hab
    dsimp only at hab
    by_contra hne
    have hval : a.val ≠ b.val := fun h => hne (Fin.ext h)
    rcases Nat.lt_or_gt_of_ne hval with hlt | hgt
    · have hdiff : 0 < b.val - a.val ∧ b.val - a.val < m := ⟨by omega, by omega⟩
      have hcomp : π^[a.val] (π^[b.val - a.val] x) = π^[a.val] x := by
        rw [← Function.iterate_add_apply, show a.val + (b.val - a.val) = b.val by omega, hab.symm]
      have hfix : π^[b.val - a.val] x = x := (π.injective.iterate a.val) hcomp
      exact LeanBwt.iterate_notMem_of_lt_firstReturnTime π S hx hdiff.1 hdiff.2 (hfix.symm ▸ hx)
    · have hdiff : 0 < a.val - b.val ∧ a.val - b.val < m := ⟨by omega, by omega⟩
      have hcomp : π^[b.val] (π^[a.val - b.val] x) = π^[b.val] x := by
        rw [← Function.iterate_add_apply, show b.val + (a.val - b.val) = a.val by omega, hab]
      have hfix : π^[a.val - b.val] x = x := (π.injective.iterate b.val) hcomp
      exact LeanBwt.iterate_notMem_of_lt_firstReturnTime π S hx hdiff.1 hdiff.2 (hfix.symm ▸ hx)
  simpa using Fintype.card_le_of_injective _ hinj

/-! ### Proofs: Forward Multi-Segment Equivalence -/

private theorem traceSegFwdAux_spec (L : List UInt8) (mark : ℕ → Bool)
    (steps fuel : ℕ) (hpos : 0 < steps) (hle : steps ≤ fuel)
    (cur : Fin L.length)
    (hno : ∀ j, 0 < j → j < steps → mark ((Tuple.sort (colOfList L))^[j] cur).val = false)
    (hend : mark ((Tuple.sort (colOfList L))^[steps] cur).val = true) :
    traceSegFwdAux (buildPsiTable L) mark cur.val fuel =
      (List.ofFn fun u : Fin steps => L[((Tuple.sort (colOfList L))^[u.val] cur).val],
       ((Tuple.sort (colOfList L))^[steps] cur).val) := by
  let ψ := Tuple.sort (colOfList L)
  induction steps generalizing cur fuel with
  | zero => omega
  | succ s ih =>
    cases fuel with
    | zero => omega
    | succ fuel' =>
      have hsz := buildPsiTable_size L
      have he_val : (buildPsiTable L).getD cur.val (0, 0) = (L[cur.val], (ψ cur).val) := by
        simp only [Array.getD, hsz, cur.isLt, ↓reduceDIte]
        exact buildPsiTable_getElem L cur
      unfold traceSegFwdAux
      simp only [he_val]
      cases s with
      | zero =>
        have hmark : mark (ψ cur).val = true := by simpa [ψ] using hend
        simp only [hmark, ↓reduceIte]
        refine Prod.ext ?_ rfl
        simp [List.ofFn_succ]
      | succ s' =>
        have hmark : mark (ψ cur).val = false := by
          simpa [ψ] using hno 1 (by omega) (by omega)
        simp only [hmark, Bool.false_eq_true, ↓reduceIte]
        have hno' : ∀ j, 0 < j → j < s' + 1 → mark (ψ^[j] (ψ cur)).val = false := by
          intro j hj1 hj2
          rw [← Function.iterate_succ_apply]
          exact hno (j + 1) (by omega) (by omega)
        have hend' : mark (ψ^[s' + 1] (ψ cur)).val = true := by
          rw [← Function.iterate_succ_apply]; exact hend
        rw [ih fuel' (by omega) (by omega) (ψ cur) hno' hend']
        dsimp only
        refine Prod.ext ?_ ?_
        · symm
          exact List.ofFn_succ
        · rw [← Function.iterate_succ_apply]

private theorem assembleFwdAux_spec (L : List UInt8) (mark : ℕ → Bool)
    (segFuel : ℕ) (cur : Fin L.length) (hcur : mark cur.val = true) :
    let res := assembleFwdAux (buildPsiTable L) mark L.length cur.val segFuel
    segFuel ≤ res.length ∧
    ∀ u (hu : u < res.length),
      res[u]'hu = L[((Tuple.sort (colOfList L))^[u] cur).val] := by
  let ψ := Tuple.sort (colOfList L)
  let S : Set (Fin L.length) := {x | mark x.val = true}
  have : DecidablePred (· ∈ S) := fun x => inferInstanceAs (Decidable (mark x.val = true))
  induction segFuel generalizing cur with
  | zero =>
    exact ⟨Nat.zero_le _, fun _ hu => by simp [assembleFwdAux] at hu⟩
  | succ sf ih =>
    have hcurS : cur ∈ S := hcur
    let k := LeanBwt.firstReturnTime ψ S cur hcurS
    have hk_pos : 0 < k := LeanBwt.firstReturnTime_pos ψ S cur hcurS
    have hk_le : k ≤ L.length := by simpa using firstReturnTime_le_card ψ S hcurS
    have hk_end : mark (ψ^[k] cur).val = true := LeanBwt.iterate_firstReturnTime_mem ψ S cur hcurS
    have hk_no : ∀ j, 0 < j → j < k → mark (ψ^[j] cur).val = false := fun j hj1 hj2 => by
      have hnot : ψ^[j] cur ∉ S := LeanBwt.iterate_notMem_of_lt_firstReturnTime ψ S hcurS hj1 hj2
      exact Bool.eq_false_iff.mpr hnot
    have hseg := traceSegFwdAux_spec L mark k L.length hk_pos hk_le cur hk_no hk_end
    obtain ⟨hlen_tl, hget_tl⟩ := ih (ψ^[k] cur) hk_end
    have hres : assembleFwdAux (buildPsiTable L) mark L.length cur.val (sf + 1) =
        (List.ofFn fun u : Fin k => L[(ψ^[u.val] cur).val]) ++
          assembleFwdAux (buildPsiTable L) mark L.length (ψ^[k] cur).val sf := by
      conv_lhs => unfold assembleFwdAux
      rw [hseg]
    dsimp only
    rw [hres]
    refine ⟨?_, ?_⟩
    · rw [List.length_append, List.length_ofFn]; omega
    · intro u hu
      rw [List.getElem_append]
      split_ifs with hlt
      · simp only [List.getElem_ofFn]; rfl
      · have hge : k ≤ u := by simpa using hlt
        have hu_tl : u - k < (assembleFwdAux (buildPsiTable L) mark L.length (ψ^[k] cur).val sf).length := by
          rw [List.length_append, List.length_ofFn] at hu; omega
        have hsub : u - (List.ofFn fun u : Fin k => L[(ψ^[u.val] cur).val]).length = u - k := by
          rw [List.length_ofFn]
        simp only [hsub]
        rw [hget_tl (u - k) hu_tl]
        congr 1; congr 1
        rw [← Function.iterate_add_apply]
        congr 1; omega

/-- **Theorem (`walkSegmentedFwd_eq_walkPlain`):** For **every** column `L : List UInt8`,
**every** `origPtr : ℕ`, and **every** start-row predicate `isStart : ℕ → Bool`, the forward
multi-segment walk (`walk_segments` / `walk_segments_room` + `SegScratch::assemble`,
`src/bwt.rs:917,1177,1503`) produces the **exact same** output as `walkPlain` and `LeanBwt.invertBWT`. -/
theorem walkSegmentedFwd_eq_walkPlain (L : List UInt8) (origPtr : ℕ) (isStart : ℕ → Bool) :
    walkSegmentedFwd L origPtr isStart = walkPlain L origPtr := by
  rw [walkPlain_eq_refCheckedInvert]
  unfold walkSegmentedFwd
  split_ifs with h
  · rw [refCheckedInvert_eq_refForwardWalk L h]
    dsimp only
    congr 1
    let r : Fin L.length := ⟨origPtr, h⟩
    let ψ := Tuple.sort (colOfList L)
    let r0 : Fin L.length := ψ r
    have hr0_val : ((buildPsiTable L).getD origPtr (0, 0)).2 = r0.val := by
      have hsz := buildPsiTable_size L
      simp only [Array.getD, hsz, h, ↓reduceDIte]
      exact congrArg Prod.snd (buildPsiTable_getElem L r)
    rw [hr0_val]
    let mark := fun x => (x == r0.val) || isStart x
    have hmark0 : mark r0.val = true := by simp [mark]
    obtain ⟨hlen, hget⟩ := assembleFwdAux_spec L mark L.length r0 hmark0
    apply List.ext_getElem
    · simp [refForwardWalk, List.length_take]; omega
    · intro u _ hu2
      have hu : u < L.length := by simpa [refForwardWalk] using hu2
      simp only [List.getElem_take, refForwardWalk, List.getElem_ofFn, colOfList]
      exact hget u (lt_of_lt_of_le hu hlen)
  · simp [refCheckedInvert, h]

/-! ### Proofs: Backward Multi-Segment `LF` Equivalence -/

private theorem traceSegBackAux_spec (L : List UInt8) (mark : ℕ → Bool)
    (steps fuel : ℕ) (hpos : 0 < steps) (hle : steps ≤ fuel)
    (cur : Fin L.length)
    (hno : ∀ j, 0 < j → j < steps → mark ((LeanBwt.lf (colOfList L))^[j] cur).val = false)
    (hend : mark ((LeanBwt.lf (colOfList L))^[steps] cur).val = true)
    (acc : List UInt8) :
    traceSegBackAux (buildLfTable L) mark cur.val fuel acc =
      ((List.ofFn fun u : Fin steps => L[((LeanBwt.lf (colOfList L))^[steps - 1 - u.val] cur).val]) ++ acc,
       ((LeanBwt.lf (colOfList L))^[steps] cur).val) := by
  let π := LeanBwt.lf (colOfList L)
  induction steps generalizing cur fuel acc with
  | zero => omega
  | succ s ih =>
    cases fuel with
    | zero => omega
    | succ fuel' =>
      have hsz := buildLfTable_size L
      have he_val : (buildLfTable L).getD cur.val (0, 0) = (L[cur.val], (π cur).val) := by
        simp only [Array.getD, hsz, cur.isLt, ↓reduceDIte]
        exact buildLfTable_getElem L cur
      unfold traceSegBackAux
      simp only [he_val]
      cases s with
      | zero =>
        have hmark : mark (π cur).val = true := by simpa [π] using hend
        simp only [hmark, ↓reduceIte]
        refine Prod.ext ?_ rfl
        simp [List.ofFn_succ]
      | succ s' =>
        have hmark : mark (π cur).val = false := by
          simpa [π] using hno 1 (by omega) (by omega)
        simp only [hmark, Bool.false_eq_true, ↓reduceIte]
        have hno' : ∀ j, 0 < j → j < s' + 1 → mark (π^[j] (π cur)).val = false := by
          intro j hj1 hj2
          rw [← Function.iterate_succ_apply]
          exact hno (j + 1) (by omega) (by omega)
        have hend' : mark (π^[s' + 1] (π cur)).val = true := by
          rw [← Function.iterate_succ_apply]; exact hend
        rw [ih fuel' (by omega) (by omega) (π cur) hno' hend' (L[cur.val] :: acc)]
        refine Prod.ext ?_ ?_
        · have hconcat :
              (List.ofFn fun u : Fin (s' + 1 + 1) => L[(π^[s' + 1 + 1 - 1 - u.val] cur).val]) =
              (List.ofFn fun u : Fin (s' + 1) => L[(π^[s' + 1 - 1 - u.val] (π cur)).val]) ++ [L[cur.val]] := by
            rw [List.ofFn_succ', List.concat_eq_append]
            congr 1
            · congr 1
              funext u
              congr 1; congr 1
              rw [← Function.iterate_succ_apply]
              congr 1; simp; omega
            · simp
          rw [hconcat, List.append_assoc, List.singleton_append]
        · rw [← Function.iterate_succ_apply]

private theorem assembleBackAux_eq_ofFn (L : List UInt8) (mark : ℕ → Bool)
    (r : Fin L.length) (hmark_r : mark r.val = true)
    (d : ℕ) (hd_pos : 0 < d) (hd_le_n : d ≤ L.length)
    (segFuel : ℕ) (hd_le_fuel : d ≤ segFuel)
    (cur : Fin L.length)
    (hno_r : ∀ j, 0 < j → j < d → (LeanBwt.lf (colOfList L))^[j] cur ≠ r)
    (hend_r : (LeanBwt.lf (colOfList L))^[d] cur = r)
    (acc : List UInt8) :
    assembleBackAux (buildLfTable L) mark L.length r.val cur.val segFuel acc =
      (List.ofFn fun u : Fin d => L[((LeanBwt.lf (colOfList L))^[d - 1 - u.val] cur).val]) ++ acc := by
  let π := LeanBwt.lf (colOfList L)
  induction d using Nat.strong_induction_on generalizing segFuel cur acc with
  | _ d ih =>
    cases segFuel with
    | zero => omega
    | succ sf =>
      -- Find the least `k > 0` such that `mark (π^[k] cur) = true`; since `mark (π^[d] cur) = true`, `1 ≤ k ≤ d`.
      have hex : ∃ j, 0 < j ∧ mark (π^[j] cur).val = true :=
        ⟨d, hd_pos, by rw [hend_r]; exact hmark_r⟩
      let k := Nat.find hex
      have hk_spec : 0 < k ∧ mark (π^[k] cur).val = true := Nat.find_spec hex
      have hk_pos : 0 < k := hk_spec.1
      have hk_mark : mark (π^[k] cur).val = true := hk_spec.2
      have hk_le_d : k ≤ d := Nat.find_min' hex ⟨hd_pos, by rw [hend_r]; exact hmark_r⟩
      have hk_le_n : k ≤ L.length := le_trans hk_le_d hd_le_n
      have hk_no : ∀ j, 0 < j → j < k → mark (π^[j] cur).val = false := fun j hj1 hj2 => by
        by_contra hne
        have htrue : mark (π^[j] cur).val = true := Bool.eq_true_of_not_eq_false hne
        exact Nat.find_min hex hj2 ⟨hj1, htrue⟩
      have hseg := traceSegBackAux_spec L mark k L.length hk_pos hk_le_n cur hk_no hk_mark []
      unfold assembleBackAux
      rw [hseg]
      dsimp only
      rw [List.append_nil]
      set mid : Fin L.length := π^[k] cur
      by_cases hkd : k = d
      · subst hkd
        have hmid_r : mid.val = r.val := congrArg Fin.val hend_r
        simp only [hmid_r, beq_self_eq_true, ↓reduceIte]
      · have hk_lt_d : k < d := lt_of_le_of_ne hk_le_d hkd
        have hmid_ne : mid ≠ r := hno_r k hk_pos hk_lt_d
        have hmid_beq : (mid.val == r.val) = false := by
          simp only [beq_eq_false_iff_ne]
          intro heq; exact hmid_ne (Fin.ext heq)
        simp only [hmid_beq, Bool.false_eq_true, ↓reduceIte]
        have hno_mid : ∀ j, 0 < j → j < d - k → π^[j] mid ≠ r := by
          intro j hj1 hj2
          simp only [mid, ← Function.iterate_add_apply]
          exact hno_r (j + k) (by omega) (by omega)
        have hend_mid : π^[d - k] mid = r := by
          simp only [mid, ← Function.iterate_add_apply, show d - k + k = d by omega]
          exact hend_r
        rw [ih (d - k) (by omega) (by omega) (by omega) sf (by omega) mid hno_mid hend_mid]
        rw [← List.append_assoc]
        congr 1
        apply List.ext_getElem
        · simp; omega
        · intro u _ hu2
          have hu_d : u < d := by simpa using hu2
          rw [List.getElem_append]
          split_ifs with hlt
          · have hu_dk : u < d - k := by simpa using hlt
            simp only [List.getElem_ofFn]
            congr 1; congr 1
            rw [show mid = (LeanBwt.lf (colOfList L))^[k] cur from rfl, ← Function.iterate_add_apply]
            congr 1; omega
          · have hu_ge : d - k ≤ u := by simpa using hlt
            simp only [List.length_ofFn, List.getElem_ofFn]
            congr 1; congr 1; congr 1; omega

/-- **Theorem (`walkSegmentedBack_eq_walkPlain`):** For **every** column `L : List UInt8`,
**every** `origPtr : ℕ`, and **every** start-row predicate `isStart : ℕ → Bool`, the backward
multi-segment `LF` walk (`walk_back_room` + `SegScratch::assemble_reversed` + `repeat_cycle`,
`src/bwt.rs:1024,1095`) produces the **exact same** output as `walkPlain` and `LeanBwt.invertBWT`. -/
theorem walkSegmentedBack_eq_walkPlain (L : List UInt8) (origPtr : ℕ) (isStart : ℕ → Bool) :
    walkSegmentedBack L origPtr isStart = walkPlain L origPtr := by
  rw [← walkBack_eq_walkPlain]
  unfold walkSegmentedBack walkBack
  split_ifs with h
  · dsimp only
    congr 1; congr 1
    let r : Fin L.length := ⟨origPtr, h⟩
    let π := LeanBwt.lf (colOfList L)
    let m := LeanBwt.firstReturnTime π {r} r (Set.mem_singleton r)
    have hm_pos : 0 < m := LeanBwt.firstReturnTime_pos π {r} r (Set.mem_singleton r)
    have hm_le : m ≤ L.length := by simpa using firstReturnTime_le_card π {r} (Set.mem_singleton r)
    have hm_end : π^[m] r = r :=
      Set.mem_singleton_iff.mp (LeanBwt.iterate_firstReturnTime_mem π {r} r (Set.mem_singleton r))
    have hm_no : ∀ j, 0 < j → j < m → π^[j] r ≠ r := fun j hj1 hj2 heq =>
      LeanBwt.iterate_notMem_of_lt_firstReturnTime π {r} (Set.mem_singleton r) hj1 hj2
        (Set.mem_singleton_iff.mpr heq)
    let mark := fun x => (x == origPtr) || isStart x
    have hmark_r : mark r.val = true := by simp [mark, r]
    have hback_seg : assembleBackAux (buildLfTable L) mark L.length origPtr origPtr L.length [] =
        List.ofFn fun u : Fin m => L[(π^[m - 1 - u.val] r).val] := by
      simpa using assembleBackAux_eq_ofFn L mark r hmark_r m hm_pos hm_le L.length hm_le r hm_no hm_end []
    have hcycle_eq : walkBackAux (buildLfTable L) origPtr origPtr L.length [] =
        List.ofFn fun u : Fin m => L[(π^[m - 1 - u.val] r).val] :=
      walkSegmentedBack_eq_walkPlain_aux L r m hm_pos hm_le hm_no hm_end
    rw [hback_seg, hcycle_eq]
  · rfl
where
  walkSegmentedBack_eq_walkPlain_aux (L : List UInt8) (r : Fin L.length) (m : ℕ)
      (hm_pos : 0 < m) (hm_le : m ≤ L.length)
      (hm_no : ∀ j, 0 < j → j < m → (LeanBwt.lf (colOfList L))^[j] r ≠ r)
      (hm_end : (LeanBwt.lf (colOfList L))^[m] r = r) :
      walkBackAux (buildLfTable L) r.val r.val L.length [] =
        List.ofFn fun u : Fin m => L[((LeanBwt.lf (colOfList L))^[m - 1 - u.val] r).val] := by
    have hmark_eq : ∀ cur fuel acc,
        walkBackAux (buildLfTable L) r.val cur fuel acc =
          (traceSegBackAux (buildLfTable L) (fun x => x == r.val) cur fuel acc).1 := by
      intro cur fuel
      induction fuel generalizing cur with
      | zero => intro acc; rfl
      | succ f ih =>
        intro acc
        unfold walkBackAux traceSegBackAux
        dsimp only
        split_ifs <;> simp [ih]
    rw [hmark_eq]
    have hno' : ∀ j, 0 < j → j < m → (((LeanBwt.lf (colOfList L))^[j] r).val == r.val) = false := by
      intro j hj1 hj2
      simp only [beq_eq_false_iff_ne]
      intro heq; exact hm_no j hj1 hj2 (Fin.ext heq)
    have hend' : (((LeanBwt.lf (colOfList L))^[m] r).val == r.val) = true := by
      simp [hm_end]
    have ht := traceSegBackAux_spec L (fun x => x == r.val) m L.length hm_pos hm_le r hno' hend' []
    simpa using congrArg Prod.fst ht

/-- **Theorem (`walkSegmentedFwd_bwt` & `walkSegmentedBack_bwt`):** Both segmented walks recover
`List.ofFn t` on any non-empty BWT block `(bwtLast t, bwtOrigPtr t)` for any start set `isStart`. -/
theorem walkSegmentedFwd_bwt {n : ℕ} [NeZero n] (t : Fin n → UInt8) (isStart : ℕ → Bool) :
    walkSegmentedFwd (List.ofFn (LeanBwt.bwtLast t)) (LeanBwt.bwtOrigPtr t).val isStart =
      .ok (List.ofFn t) := by
  rw [walkSegmentedFwd_eq_walkPlain]
  exact walkPlain_bwt t

theorem walkSegmentedBack_bwt {n : ℕ} [NeZero n] (t : Fin n → UInt8) (isStart : ℕ → Bool) :
    walkSegmentedBack (List.ofFn (LeanBwt.bwtLast t)) (LeanBwt.bwtOrigPtr t).val isStart =
      .ok (List.ofFn t) := by
  rw [walkSegmentedBack_eq_walkPlain]
  exact walkPlain_bwt t

end LeanBwt.Routes
