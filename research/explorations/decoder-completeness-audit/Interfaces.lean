import LeanBwt.Inversion
import LeanBwt.AnnealBridge

/- Independent interface results. No executable decoder or Rust axioms. -/
open LeanBwt
namespace Audit

variable {n : ℕ} {α : Type} [LinearOrder α]

/-- Sorted rotations may break ties differently. Their last columns agree. -/
theorem last_of_sorted [NeZero n] (t : Fin n → α) (σ : Equiv.Perm (Fin n))
    (sorted : Monotone (rotation t ∘ σ)) :
    (fun i => t (σ i - 1)) = bwtLast t := by
  have eq : rotation t ∘ σ = rotation t ∘ bwtPerm t :=
    Tuple.unique_monotone sorted (Tuple.monotone_sort _)
  funext i
  simpa [rotation, bwtLast, sub_eq_add_neg] using
    congrFun (congrArg ofLex (congrFun eq i)) (-1)

/-- Any row with the right rotation works, even if its orbit misses the canonical row. -/
theorem tied_origin [NeZero n] (t : Fin n → α) (o : Fin n)
    (tie : rotation t (bwtPerm t o) = rotation t 0) :
    invertBWT (bwtLast t) o = t := by
  funext j
  rw [invertBWT_eq_walk]
  let x := (Tuple.sort (bwtLast t))^[j.val+1] o
  have h := rotation_bwtPerm_iterate_lf t (j.val+1) x
  have cancel : (lf (bwtLast t))^[j.val+1] x = o :=
    perm_iterate_symm_iterate (lf (bwtLast t)) _ _
  rw [cancel, tie] at h
  have h' := congrFun (congrArg ofLex h.symm) j
  have hn : Fin.ofNat n (j.val+1) = j + 1 := by
    ext
    simp [Fin.val_add]
  change t (bwtPerm t x - Fin.ofNat n (j.val+1) + j) = t (0 + j) at h'
  rw [hn, add_comm j, ← sub_sub, sub_add_cancel, zero_add] at h'
  exact h'

theorem any_sort [NeZero n] (t : Fin n → α) (σ : Equiv.Perm (Fin n))
    (sorted : Monotone (rotation t ∘ σ)) :
    invertBWT (fun i => t (σ i - 1)) (σ.symm 0) = t := by
  rw [last_of_sorted t σ sorted]
  apply tied_origin
  have eq : rotation t ∘ σ = rotation t ∘ bwtPerm t :=
    Tuple.unique_monotone sorted (Tuple.monotone_sort _)
  simpa using congrFun eq.symm (σ.symm 0)

section
variable {X B : Type} [Fintype X] (π : Equiv.Perm X) (L : X → B)
  (S : Set X) [DecidablePred (· ∈ S)] {R : Type}

/-- Edges carry the destination's reverse-LF word. R may be a dense rank type. -/
def spell (next : R → R) (edge : R → List B) (r : R) : ℕ → List B
  | 0 => []
  | k+1 => edge r ++ spell next edge (next r) k

theorem ranked (row : R → S) (next : R → R) (edge : R → List B)
    (wire : ∀ r, firstReturn π S (row (next r)) = row r)
    (words : ∀ r, edge r = returnWord π L S (row (next r)).val (row (next r)).property)
    (k : ℕ) (r : R) (i : ℕ) (hi : i < k) :
    (spell next edge r k)[i]? = some (L (π.symm^[i+1] (row r).val)) := by
  induction k generalizing r i with
  | zero => omega
  | succ k ih =>
    let y := row (next r)
    let d := firstReturnTime π S y.val y.property
    have hd : 0 < d := firstReturnTime_pos π S _ _
    have len : (edge r).length = d := by rw [words, returnWord_length]
    have stop : π^[d] y.val = (row r).val := congrArg Subtype.val (wire r)
    rw [spell, ← stop]
    by_cases small : i < (edge r).length
    · rw [List.getElem?_append_left small]
      rw [words] at small ⊢
      rw [List.getElem?_eq_getElem small, returnWord_getElem, symm_iterate_iterate_eq π (show i+1 ≤ d by
        rw [returnWord_length] at small; exact small)]
      rw [show d - (i+1) = d - 1 - i by omega]
    · rw [List.getElem?_append_right (by omega), len, ih _ _ (by omega)]
      rw [show i+1 = i-d+1+d by omega, Function.iterate_add_apply _ (i-d+1) d, perm_symm_iterate_iterate]

end

open AnnealBridge
local instance : LinearOrder UInt8 := LinearOrder.lift' UInt8.toNat (by intro a b h; exact UInt8.toNat_inj.mp h)

/-- The mirror's *actual* residual width must suffice. A target alone cannot
    supply an origin. This version assumes that the origin itself survives. -/
theorem mirror_read {L : Fin n → UInt8} (s : WordIETMirror.WordIET)
    (target : ℕ) (o : Fin n)
    (pos : ∀ u ∈ s.side0, 1 ≤ u)
    (rep : (toWordIET s).Represents (lf L) L)
    (words : ∀ a ∈ s.side0, 0 < (s.word a).length)
    (kept : o.val < (toWordIET (s.elimToWidth target)).totalWidth) :
    tourReadout (toWordIET (s.elimToWidth target)) o.val 0 n =
      List.ofFn (invertBWT L o) := by
  rw [toWordIET_elimToWidth s target ((toWordIET_wellFormed_iff s).mp rep.wf) pos] at kept ⊢
  obtain ⟨hr, hw⟩ := elimToWidth_represents target rep words
  have hlen := hr.wordAt_eq o kept
  have hn : 0 < ((elimToWidth target (toWordIET s) rep.wf).1.wordAt o.val).length := by
    rw [hlen, returnWord_length]
    exact firstReturnTime_pos _ _ _ _
  rw [tourReadout_eq_walk hr hw kept hn (rfl : (lf L)^[0] o = o)]
  exact congrArg List.ofFn (funext fun j => (invertBWT_eq_walk L o j).symm)

def one (label width : ℕ) : WordIETMirror.WordIET :=
  ⟨[label], [label], fun _ => width, fun _ => [65]⟩

/-- WellFormed by itself does not exclude the sentinel. -/
theorem sentinel : (one 0 1).WellFormed ∧ ((one 0 1).elimToWidth 0).totalWidth = 1 := by
  constructor
  · simp [one, WordIETMirror.WordIET.WellFormed, listNoDup_iff_nodup]
  · rfl

/-- One self-closing interval removes both rows at once. -/
theorem overshoot : ((one 1 2).elimToWidth 1).totalWidth = 0 := by rfl

/-- Epoch reconstruction from the *per-byte* snapshot counts. -/
theorem epoch (rank localIndex : ℕ) (cuts : ℕ → ℕ)
    (law : ∀ e, localIndex < cuts e ↔ rank < e * 65536)
    (e : ℕ) (lo : cuts e ≤ localIndex) (hi : localIndex < cuts (e+1)) :
    e * 65536 + rank % 65536 = rank := by
  have a := (law (e+1)).mp hi
  have b := mt (law e).mpr (Nat.not_lt.mpr lo)
  omega

/-- A block's absolute position is measured in already expanded bytes. -/
theorem placement {B : Type} (pre post : List (List B)) (block : List B)
    (i : ℕ) (h : i < block.length) :
    ((pre ++ block :: post).flatten)[pre.flatten.length + i]? = some block[i] := by
  rw [List.flatten_append, List.getElem?_append_right (by omega), Nat.add_sub_cancel_left,
    List.flatten_cons, List.getElem?_append_left h, List.getElem?_eq_getElem h]

end Audit
#print axioms Audit.any_sort
#print axioms Audit.ranked
#print axioms Audit.mirror_read
#print axioms Audit.sentinel
#print axioms Audit.overshoot
#print axioms Audit.epoch
#print axioms Audit.placement

namespace Audit
variable {B I : Type} [DecidableEq I]

/-- A nonempty path in the original exchange. Every internal vertex is
    outside [0,q). Words accumulate in reverse edge order, preserving each
    edge's internal order. The endpoint is required inside by the caller. -/
inductive Excursion (f : ℕ → ℕ) (w : ℕ → List B) (q : ℕ) :
    ℕ → ℕ → List B → Prop
  | one (x : ℕ) : Excursion f w q x (f x) (w x)
  | join {x y z : ℕ} {a b : List B} : Excursion f w q x y a → q ≤ y →
      Excursion f w q y z b → Excursion f w q x z (b ++ a)

private theorem carry (f : ℕ → ℕ) (w : ℕ → List B) (q target : ℕ)
    (s : WordIET B I) (wf : s.WellFormed)
    (hq : q ≤ (elimToWidth target s wf).1.totalWidth)
    (inv : ∀ i < s.totalWidth, Excursion f w q i (s.eval i) (s.wordAt i)) :
    q ≤ s.totalWidth ∧
      ∀ i < q, Excursion f w q i ((elimToWidth target s wf).1.eval i)
        ((elimToWidth target s wf).1.wordAt i) := by
  induction h : s.totalWidth using Nat.strong_induction_on generalizing s with
  | _ m ih =>
    subst h
    unfold elimToWidth at hq ⊢
    by_cases stop : s.totalWidth ≤ target
    · simp only [stop, ↓reduceDIte] at hq ⊢
      exact ⟨hq, fun i hi => inv i (hi.trans_le hq)⟩
    simp only [stop, ↓reduceDIte] at hq ⊢
    have ht : s.top ≠ [] := by
      intro e
      simp [WordIET.totalWidth, e] at stop
    have hb : s.bot ≠ [] := fun e =>
      ht (List.eq_nil_of_length_eq_zero (by rw [wf.2.2.1.length_eq, e]; rfl))
    have dec := (WordIET.step_totalWidth wf ht hb).2
    have le : q ≤ s.step.totalWidth := by
      have hle := elimToWidth_spec target s.step (WordIET.step_wellFormed wf)
      exact hq.trans (Nat.le.intro hle.2.2.1)
    refine ⟨le.trans dec.le, (ih _ dec s.step (WordIET.step_wellFormed wf) hq ?_ rfl).2⟩
    intro i hi
    have lt := hi.trans dec
    obtain ⟨short, long⟩ := WordIET.step_eval_wordAt wf hi
    rcases lt_or_ge (s.eval i) s.step.totalWidth with a|a
    · rw [(short a).1, (short a).2]
      exact inv i lt
    · rw [(long a).2.1, (long a).2.2]
      exact .join (inv i lt) (le.trans a) (inv _ (WordIET.eval_lt wf lt))

/-- Weighted loop law, including empty terminal words. No exact-cut claim. -/
theorem weighted (s : WordIET B I) (wf : s.WellFormed) (target : ℕ) :
    let t := (elimToWidth target s wf).1
    ∀ i < t.totalWidth, t.eval i < t.totalWidth ∧
      Excursion s.eval s.wordAt t.totalWidth i (t.eval i) (t.wordAt i) := by
  intro t i hi
  exact ⟨WordIET.eval_lt (elimToWidth_spec target s wf).1 hi,
    (carry s.eval s.wordAt t.totalWidth target s wf le_rfl (fun j _ => .one j)).2 i hi⟩
end Audit
#print axioms Audit.weighted

namespace Audit
variable {B : Type}

/-- Each job gets its final addresses before the jobs are reordered. -/
def assign (start : ℕ) : List (List B) → List (List (B × ℕ))
  | [] => []
  | b :: rest => b.zipIdx start :: assign (start + b.length) rest

private theorem assigned (start : ℕ) (blocks : List (List B)) :
    (assign start blocks).flatten = blocks.flatten.zipIdx start := by
  induction blocks generalizing start with
  | nil => rfl
  | cons b bs ih => rw [assign, List.flatten_cons, ih, List.flatten_cons, List.zipIdx_append]

/-- Observe a single address during a sequence of completed byte writes. -/
def finish (writes : List (B × ℕ)) (i : ℕ) (old : B) : B :=
  writes.foldl (fun v p => if p.2 = i then p.1 else v) old

private theorem last_write (writes : List (B × ℕ)) (i : ℕ) (old answer : B)
    (hit : ∀ b, (b,i) ∈ writes → b = answer)
    (miss : (∀ b, (b,i) ∉ writes) → old = answer) :
    finish writes i old = answer := by
  induction writes generalizing old with
  | nil => exact miss (by simp)
  | cons p writes ih =>
    obtain ⟨b,j⟩ := p
    apply ih _ (fun v h => hit _ (List.mem_cons_of_mem _ h))
    intro absent
    by_cases h : j = i
    · subst j
      simpa using hit b (by simp)
    · simp only [ite_eq_right h]
      exact miss fun v => by simp [absent v, Ne.symm h]

/-- Completion in any order (even interleaved bytes) preserves exact
    block order at every assigned address and leaves the suffix alone. -/
theorem completion (blocks : List (List B)) (writes : List (B × ℕ))
    (all : writes.Perm (assign 0 blocks).flatten) (i : ℕ) (old : B) :
    finish writes i old = (blocks.flatten[i]?).getD old := by
  rw [assigned] at all
  apply last_write
  · intro b h
    rw [List.mk_mem_zipIdx_iff_getElem?.mp (all.mem_iff.mp h)]
    rfl
  · intro absent
    cases h : blocks.flatten[i]? with
    | none => rfl
    | some b =>
      exact False.elim (absent b (all.mem_iff.mpr (List.mk_mem_zipIdx_iff_getElem?.mpr h)))
end Audit
#print axioms Audit.completion
