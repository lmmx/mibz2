import LeanBwt.Observability.InductionWiring

/- Independent review of B4. Telescope the one-step bound. This is the
   append-every-result model, not FlatTape's forwarding implementation. -/
namespace Decoder.TapeAudit
open LeanBwt Observability

theorem trace_bound {α ι : Type*} [DecidableEq ι] (target : ℕ)
    (s : WordIET α ι) (wf : s.WellFormed) :
    activeWordBytes (elimToWidth target s wf).1 ≤
      activeWordBytes s + elimPutBytes target s wf := by
  induction hm : s.totalWidth using Nat.strong_induction_on generalizing s with
  | _ m ih =>
    subst hm
    unfold elimPutBytes elimToWidth
    by_cases stop : s.totalWidth ≤ target
    · simp [stop]
    simp only [stop, ↓reduceDIte]
    have pos : 0 < s.totalWidth := by omega
    have t : s.top ≠ [] := fun h => by simp [WordIET.totalWidth, h] at pos
    have b : s.bot ≠ [] := fun h =>
      t (List.eq_nil_of_length_eq_zero (by rw [wf.2.2.1.length_eq, h]; rfl))
    have step := step_activeWordBytes_le wf t b
    have recBound := ih _ (WordIET.step_totalWidth wf t b).2 s.step
      (WordIET.step_wellFormed wf) rfl
    exact recBound.trans ((Nat.add_le_add_right step _).trans_eq (Nat.add_assoc ..))

-- The direct observer asks for a successor, the text observer does not.
-- Identity and swap have indistinguishable constant words on both rows.
def two (swap : Bool) : WordIET ℕ ℕ :=
  ⟨[0,1], if swap then [1,0] else [0,1], fun _ => 1, fun _ => [7]⟩

theorem two_wf (v : Bool) : (two v).WellFormed := by
  cases v <;> simp [WordIET.WellFormed, two]
  exact List.Perm.swap _ _ _

private theorem same_words (v : Bool) (p : ℕ) (h : p < 2) :
    (two v).wordAt p = [7] ∧ (two v).flip.eval p < 2 := by
  have : p = 0 ∨ p = 1 := by omega
  rcases this with rfl | rfl <;> cases v <;> decide

private theorem constant (v : Bool) (p n : ℕ) (hp : p < 2) :
    tourWords (two v) p n = List.replicate n 7 := by
  induction n generalizing p with
  | zero => rfl
  | succ n ih =>
    have h := (same_words v p hp).2
    simp only [tourWords, ih _ h, (same_words v _ h).1, List.replicate_succ]
    rfl

theorem map_not_observable :
    (two false).WellFormed ∧ (two true).WellFormed ∧
    (two false).flip.eval 0 ≠ (two true).flip.eval 0 ∧
    ∀ p r n, p < 2 → tourReadout (two false) p r n = tourReadout (two true) p r n := by
  refine ⟨two_wf _, two_wf _, by decide, ?_⟩
  intro p r n hp
  simp only [tourReadout, (same_words _ p hp).1, constant _ p n hp]

-- A real equal/equal elimination trace. The 2-byte put is absent at seal,
-- but is read while making the 3-byte put. Dropping its payload changes text.
def three : WordIET ℕ ℕ := ⟨[0,1,2], [2,0,1], fun _ => 1, fun x => [x]⟩
def lost : WordIET ℕ ℕ := { three.step with word := Function.update three.step.word 2 [] }

theorem overwritten_live :
    three.WellFormed ∧ three.step.word 2 = [2,1] ∧
    three.step.step.top = [2] ∧ three.step.step.word 2 = [2,1,0] ∧
    tourReadout three.step.step 0 0 3 ≠ tourReadout lost.step 0 0 3 := by
  constructor
  · refine ⟨by decide, by decide, ?_, by simp [three]⟩
    exact List.perm_append_comm (l₁ := [0,1]) (l₂ := [2])
  · decide

-- A narrow positive control: keep the two sources of a fresh word i
-- until the next comparison. If it immediately dies into d with j, the
-- consumer can copy the three operands to d, without a store for i.
-- All other names survive unchanged. No claim for a still-live winner.
theorem immediate {α ι : Type*} [DecidableEq ι] (w : ι → List α)
    (i j d : ι) (x y : List α) (left : Bool) (other : j ≠ i) :
    let u := Function.update w i (x ++ y)
    let z := if left then u i ++ u j else u j ++ u i
    let parts := if left then [x,y,w j] else [w j,x,y]
    (∀ a, (a ≠ i ∨ a = d) →
      Function.update u d z a = Function.update w d parts.flatten a) ∧
    (x ++ y).length + z.length = parts.flatten.length + (x.length + y.length) := by
  have h (p q r : List α) : [p,q,r].flatten = p ++ (q ++ r) := by simp
  dsimp only
  constructor
  · intro a ha
    by_cases t : a = d
    · subst a
      cases left <;> simp [other, List.append_assoc]
    · have ne := ha.resolve_right t
      simp [ne,t]
  · cases left <;> simp [other, h] <;> omega

end Decoder.TapeAudit
