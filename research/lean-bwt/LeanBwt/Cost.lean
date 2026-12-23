module

public import LeanBwt.Inversion

/-!
# Abstract Per-Run Costs on BWT Elimination and Readout

Defines per-run abstract cost observables on right-end IET elimination (`WordIET.step`) and
prefix tour-and-spelling readout (`tourReadout`), without altering any existing statement:

- `StepKind`: the four branches of `WordIET.step` (`selfClose`, `botWins`, `topWins`, `equal`).
- `WordIET.stepKind` and `WordIET.rowsRemoved`: single-step branch classification and width drop.
- `ElimCost` and `elimToWidth`: per-run step count, four-case breakdown, per-step rows removed,
  and step-kind trace to reach a retained prefix of at most `target` rows.
- `zorichBatches`: maximal same-type strict-run count on a step-kind trace (Zorich acceleration).
- `tourLength`, `readoutTourLength`, and `spelledLength`: exact forward-tour transition count
  and emitted symbol count for `tourReadout`.

Proves the structural identities connecting these costs:
- `elimToWidth_steps_eq_sum_cases`: total steps = sum of the four case counts.
- `elimToWidth_removed_sum`: rows removed per step sum to `S.totalWidth - S'.totalWidth`
  (and `n - S'.totalWidth` from `WordIET.ofColumn L`, i.e. `n - m` when stopping at width `m`).
- `elimToWidth_steps_le_removed_sum`: every step removes at least one row (`steps ≤ n - m`).
- `elimToWidth_piece_count`: `selfClose + equal = S.top.length - S'.top.length`.
- `zorichBatches_le_length` and `zorichBatches_ge_nonStrict`: bounds on Zorich batch count.
- `spelledLength_eq` / `spelledLength_bwt`: total spelled length equals `n`.
- `tourReadout_eq_take_tourLength`: `tourReadout` needs only `readoutTourLength` forward steps.
- `tourLength_eq_totalWidth_of_singleCycle`: when `π` is a single cycle on `Fin n` and `0 < m`,
  one full tour of `m` steps spells exact length `n` and `readoutTourLength = m`.
-/

@[expose] public section

namespace LeanBwt

/-- The four branches of `WordIET.step` on a non-empty `WordIET`. -/
inductive StepKind where
  /-- Rightmost `top` and `bot` pieces coincide (`x = y`): self-closing orbit. -/
  | selfClose
  /-- `x ≠ y` and `width x < width y` (bottom wins; Rust Type 0). -/
  | botWins
  /-- `x ≠ y` and `width y < width x` (top wins; Rust Type 1). -/
  | topWins
  /-- `x ≠ y` and `width x = width y` (equal width). -/
  | equal
  deriving DecidableEq, Repr

namespace WordIET

variable {α ι : Type*}

/-- Branch taken by `WordIET.step` on `S`, or `none` if `S` is empty. -/
def stepKind [DecidableEq ι] (S : WordIET α ι) : Option StepKind :=
  match htop : S.top, hbot : S.bot with
  | [], _ => none
  | _, [] => none
  | _ :: _, _ :: _ =>
    let x := S.top.getLast (by simp [htop])
    let y := S.bot.getLast (by simp [hbot])
    if x = y then some .selfClose
    else if S.width x < S.width y then some .botWins
    else if S.width y < S.width x then some .topWins
    else some .equal

/-- Number of rows removed by a single call to `WordIET.step` (`0` if empty). -/
def rowsRemoved [DecidableEq ι] (S : WordIET α ι) : ℕ :=
  match htop : S.top, hbot : S.bot with
  | [], _ => 0
  | _, [] => 0
  | _ :: _, _ :: _ =>
    min (S.width (S.top.getLast (by simp [htop])))
      (S.width (S.bot.getLast (by simp [hbot])))

private theorem bot_ne_nil_of_top_ne_nil {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) : S.bot ≠ [] := fun hbot =>
  htop (List.eq_nil_of_length_eq_zero (by rw [hS.2.2.1.length_eq, hbot]; rfl))

theorem rowsRemoved_eq_min [DecidableEq ι] {S : WordIET α ι}
    (htop : S.top ≠ []) (hbot : S.bot ≠ []) :
    S.rowsRemoved = min (S.width (S.top.getLast htop)) (S.width (S.bot.getLast hbot)) := by
  cases S with | mk top bot width word =>
  cases top with
  | nil => exact absurd rfl htop
  | cons a as =>
    cases bot with
    | nil => exact absurd rfl hbot
    | cons b bs => rfl

theorem rowsRemoved_pos [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) : 0 < S.rowsRemoved := by
  have hbot := bot_ne_nil_of_top_ne_nil hS htop
  rw [rowsRemoved_eq_min htop hbot]
  have hx := hS.2.2.2 _ (List.getLast_mem htop)
  have hy := hS.2.2.2 _ (hS.2.2.1.mem_iff.mpr (List.getLast_mem hbot))
  exact lt_min hx hy

private theorem width_le_totalWidth {S : WordIET α ι} {a : ι} (ha : a ∈ S.top) :
    S.width a ≤ S.totalWidth := by
  obtain ⟨l₁, l₂, heq⟩ := List.append_of_mem ha
  have htw : S.totalWidth = ((l₁ ++ a :: l₂).map S.width).sum := by
    unfold totalWidth; rw [heq]
  rw [htw, List.map_append, List.map_cons, List.sum_append, List.sum_cons]
  omega

theorem step_totalWidth_add_rowsRemoved [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed) :
    S.step.totalWidth + S.rowsRemoved = S.totalWidth := by
  by_cases htop : S.top = []
  · cases S with | mk top bot width word =>
    dsimp at htop; subst htop
    simp [step, rowsRemoved, totalWidth]
  · have hbot := bot_ne_nil_of_top_ne_nil hS htop
    have hdrop := (step_totalWidth hS htop hbot).1
    have hrm := rowsRemoved_eq_min htop hbot
    have hle : min (S.width (S.top.getLast htop)) (S.width (S.bot.getLast hbot)) ≤ S.totalWidth :=
      le_trans (min_le_left _ _) (width_le_totalWidth (List.getLast_mem htop))
    omega

theorem rowsRemoved_eq_sub [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed) :
    S.rowsRemoved = S.totalWidth - S.step.totalWidth := by
  have h := step_totalWidth_add_rowsRemoved hS
  omega

private theorem insertAfter_length [DecidableEq ι] (l : List ι) (y x : ι) (hy : y ∈ l) :
    (insertAfter l y x).length = l.length + 1 := by
  induction l with
  | nil => simp at hy
  | cons a as ih =>
    simp only [insertAfter]
    by_cases h : a = y
    · simp [h]
    · have hy' : y ∈ as := (List.mem_cons.mp hy).resolve_left (Ne.symm h)
      simp [h, ih hy']

/-- Exact active piece count change under one step, classified by `stepKind`. -/
theorem step_top_length [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ []) :
    match S.stepKind with
    | some .selfClose => S.step.top.length + 1 = S.top.length
    | some .equal     => S.step.top.length + 1 = S.top.length
    | some .botWins   => S.step.top.length = S.top.length
    | some .topWins   => S.step.top.length = S.top.length
    | none            => False := by
  cases S with | mk top bot width word =>
  cases top with
  | nil => exact absurd rfl htop
  | cons a as =>
    cases bot with
    | nil => exact absurd rfl hbot
    | cons b bs =>
      simp only [stepKind, step]
      set x := (a :: as).getLast (by simp)
      set y := (b :: bs).getLast (by simp)
      by_cases hxy : x = y
      · simp [hxy]
      · simp only [hxy, ↓reduceIte]
        by_cases hlt : width x < width y
        · simp only [hlt, ↓reduceIte]
          have hy_mem : y ∈ (a :: as) := hS.2.2.1.mem_iff.mpr (List.getLast_mem (by simp))
          have hy_dl : y ∈ (a :: as).dropLast := by
            rw [← List.dropLast_append_getLast (show a :: as ≠ [] by simp)] at hy_mem
            exact (List.mem_append.mp hy_mem).resolve_right
              (by simp only [List.mem_singleton]; exact Ne.symm hxy)
          rw [insertAfter_length _ _ _ hy_dl, List.length_dropLast]
          simp
        · simp only [hlt, ↓reduceIte]
          by_cases hgt : width y < width x
          · simp [hgt]
          · simp only [hgt, ↓reduceIte]
            let _ : BEq ι := instBEqOfDecidableEq
            rw [List.length_replace, List.length_dropLast]
            simp

end WordIET

/-- Per-run abstract cost summary for right-end elimination. -/
structure ElimCost where
  /-- Total number of `WordIET.step` iterations. -/
  steps : ℕ
  /-- Count of `StepKind.selfClose` (`x = y`) steps. -/
  selfClose : ℕ
  /-- Count of `StepKind.botWins` (`aw < bw`, Rust Type 0) steps. -/
  botWins : ℕ
  /-- Count of `StepKind.topWins` (`bw < aw`, Rust Type 1) steps. -/
  topWins : ℕ
  /-- Count of `StepKind.equal` (`aw = bw`) steps. -/
  equal : ℕ
  /-- Rows removed at each step, in execution order. -/
  removedPerStep : List ℕ
  /-- Branch taken at each step, in execution order. -/
  kinds : List StepKind
  deriving DecidableEq, Repr

namespace ElimCost

/-- Zero cost (zero steps taken). -/
def zero : ElimCost :=
  { steps := 0
    selfClose := 0
    botWins := 0
    topWins := 0
    equal := 0
    removedPerStep := []
    kinds := [] }

/-- Prepend one step of kind `k` removing `w` rows to a suffix cost `c`. -/
def cons (k : StepKind) (w : ℕ) (c : ElimCost) : ElimCost :=
  { steps := c.steps + 1
    selfClose := c.selfClose + if k = .selfClose then 1 else 0
    botWins := c.botWins + if k = .botWins then 1 else 0
    topWins := c.topWins + if k = .topWins then 1 else 0
    equal := c.equal + if k = .equal then 1 else 0
    removedPerStep := w :: c.removedPerStep
    kinds := k :: c.kinds }

end ElimCost

/-- Run `WordIET.step` until `S.totalWidth ≤ target`, returning the stopped state together
with its accumulated `ElimCost`. -/
def elimToWidth {α ι : Type*} [DecidableEq ι] (target : ℕ) (S : WordIET α ι) (hS : S.WellFormed) :
    WordIET α ι × ElimCost :=
  if hstop : S.totalWidth ≤ target then
    (S, ElimCost.zero)
  else
    have hpos : 0 < S.totalWidth := by omega
    have htop : S.top ≠ [] := fun h => by simp [WordIET.totalWidth, h] at hpos
    have hbot : S.bot ≠ [] := fun h =>
      htop (List.eq_nil_of_length_eq_zero (by rw [hS.2.2.1.length_eq, h]; rfl))
    let k : StepKind :=
      match S.stepKind with
      | some k => k
      | none => .selfClose
    let w := S.rowsRemoved
    let res := elimToWidth target S.step (WordIET.step_wellFormed hS)
    (res.1, ElimCost.cons k w res.2)
termination_by S.totalWidth
decreasing_by
  exact (WordIET.step_totalWidth hS htop hbot).2

private theorem stepKind_isSome {α ι : Type*} [DecidableEq ι] {S : WordIET α ι}
    (htop : S.top ≠ []) (hbot : S.bot ≠ []) : S.stepKind.isSome := by
  cases S with | mk top bot width word =>
  cases top with
  | nil => exact absurd rfl htop
  | cons a as =>
    cases bot with
    | nil => exact absurd rfl hbot
    | cons b bs =>
      dsimp only [WordIET.stepKind]
      split_ifs <;> rfl

/-- Core structural identities for `elimToWidth` proved simultaneously by strong induction
on `S.totalWidth`. -/
theorem elimToWidth_spec {α ι : Type*} [DecidableEq ι] (target : ℕ)
    (S : WordIET α ι) (hS : S.WellFormed) :
    let res := elimToWidth target S hS
    let S' := res.1
    let c := res.2
    S'.WellFormed ∧
    S'.totalWidth ≤ target ∧
    S'.totalWidth + c.removedPerStep.sum = S.totalWidth ∧
    c.steps = c.selfClose + c.botWins + c.topWins + c.equal ∧
    c.removedPerStep.length = c.steps ∧
    c.kinds.length = c.steps ∧
    (∀ w ∈ c.removedPerStep, 0 < w) ∧
    S'.top.length + c.selfClose + c.equal = S.top.length ∧
    c.selfClose = c.kinds.count .selfClose ∧
    c.botWins = c.kinds.count .botWins ∧
    c.topWins = c.kinds.count .topWins ∧
    c.equal = c.kinds.count .equal := by
  induction hm : S.totalWidth using Nat.strong_induction_on generalizing S with
  | _ m ih =>
    subst hm
    unfold elimToWidth
    by_cases hstop : S.totalWidth ≤ target
    · simp [hstop, ElimCost.zero, hS]
    · simp only [hstop, ↓reduceDIte]
      have hpos : 0 < S.totalWidth := by omega
      have htop : S.top ≠ [] := fun h => by simp [WordIET.totalWidth, h] at hpos
      have hbot : S.bot ≠ [] := fun h =>
        htop (List.eq_nil_of_length_eq_zero (by rw [hS.2.2.1.length_eq, h]; rfl))
      have hdec : S.step.totalWidth < S.totalWidth := (WordIET.step_totalWidth hS htop hbot).2
      have hih := ih S.step.totalWidth hdec S.step (WordIET.step_wellFormed hS) rfl
      rcases hih with ⟨hwf', hle', hsum', hsteps', hrlen', hklen', hrpos', hplen',
        hsc', hbw', htw', heq'⟩
      have hadd := WordIET.step_totalWidth_add_rowsRemoved hS
      have hwpos := WordIET.rowsRemoved_pos hS htop
      have hplen_step := WordIET.step_top_length hS htop hbot
      have hsome := stepKind_isSome htop hbot
      cases hk : S.stepKind with
      | none => simp [hk] at hsome
      | some kind =>
        rw [hk] at hplen_step
        simp only [ElimCost.cons, List.sum_cons, List.length_cons, List.mem_cons, List.count_cons]
        refine ⟨hwf', hle', by omega, ?_, by omega, by omega, ?_, ?_, ?_, ?_, ?_, ?_⟩
        · cases kind <;> simp <;> omega
        · rintro w (rfl | hw_mem)
          · exact hwpos
          · exact hrpos' w hw_mem
        · cases kind <;> simp at hplen_step ⊢ <;> omega
        · cases kind <;> simp [hsc']
        · cases kind <;> simp [hbw']
        · cases kind <;> simp [htw']
        · cases kind <;> simp [heq']

/-- Total steps equal the sum of the four step-case counts. -/
theorem elimToWidth_steps_eq_sum_cases {α ι : Type*} [DecidableEq ι] (target : ℕ)
    (S : WordIET α ι) (hS : S.WellFormed) :
    let c := (elimToWidth target S hS).2
    c.steps = c.selfClose + c.botWins + c.topWins + c.equal :=
  (elimToWidth_spec target S hS).2.2.2.1

/-- Rows removed per step sum to `S.totalWidth - S'.totalWidth`. -/
theorem elimToWidth_removed_sum {α ι : Type*} [DecidableEq ι] (target : ℕ)
    (S : WordIET α ι) (hS : S.WellFormed) :
    let res := elimToWidth target S hS
    res.2.removedPerStep.sum = S.totalWidth - res.1.totalWidth := by
  have h := (elimToWidth_spec target S hS).2.2.1
  omega

/-- From `WordIET.ofColumn L` of width `n`, rows removed sum to `n - S'.totalWidth`
(in particular `n - m` whenever the stopped prefix has exact width `m`). -/
theorem elimToWidth_ofColumn_removed_sum {n : ℕ} {α : Type*} [LinearOrder α]
    (L : Fin n → α) (target : ℕ) :
    let res := elimToWidth target (WordIET.ofColumn L) (WordIET.ofColumn_wellFormed L)
    res.2.removedPerStep.sum = n - res.1.totalWidth := by
  have h := elimToWidth_removed_sum target (WordIET.ofColumn L) (WordIET.ofColumn_wellFormed L)
  rwa [WordIET.ofColumn_totalWidth] at h

private theorem list_length_le_sum_of_pos (l : List ℕ) (hpos : ∀ w ∈ l, 0 < w) :
    l.length ≤ l.sum := by
  induction l with
  | nil => simp
  | cons w ws ih =>
    have hw : 0 < w := hpos w (List.mem_cons_self ..)
    have hws : ws.length ≤ ws.sum := ih (fun x hx => hpos x (List.mem_cons_of_mem w hx))
    simp only [List.length_cons, List.sum_cons]
    omega

/-- Every step removes at least one row, so `steps ≤ rows removed sum`. -/
theorem elimToWidth_steps_le_removed_sum {α ι : Type*} [DecidableEq ι] (target : ℕ)
    (S : WordIET α ι) (hS : S.WellFormed) :
    let c := (elimToWidth target S hS).2
    c.steps ≤ c.removedPerStep.sum := by
  have ⟨_, _, _, _, hrlen, _, hrpos, _⟩ := elimToWidth_spec target S hS
  change (elimToWidth target S hS).2.steps ≤ (elimToWidth target S hS).2.removedPerStep.sum
  rw [← hrlen]
  exact list_length_le_sum_of_pos _ hrpos

/-- Piece-count conservation: `selfClose + equal = S.top.length - S'.top.length`. -/
theorem elimToWidth_piece_count {α ι : Type*} [DecidableEq ι] (target : ℕ)
    (S : WordIET α ι) (hS : S.WellFormed) :
    let res := elimToWidth target S hS
    res.2.selfClose + res.2.equal = S.top.length - res.1.top.length := by
  have h := (elimToWidth_spec target S hS).2.2.2.2.2.2.2.1
  omega

/-- `elimToWidth` preserves `Represents π L` and positive piece word lengths. -/
theorem elimToWidth_represents {n : ℕ} {α ι : Type*} [DecidableEq ι] (target : ℕ)
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (hw : ∀ a ∈ S.top, 0 < (S.word a).length) :
    let S' := (elimToWidth target S h.wf).1
    S'.Represents π L ∧ ∀ a ∈ S'.top, 0 < (S'.word a).length := by
  induction hm : S.totalWidth using Nat.strong_induction_on generalizing S with
  | _ m ih =>
    subst hm
    unfold elimToWidth
    by_cases hstop : S.totalWidth ≤ target
    · simp only [hstop, ↓reduceDIte]
      exact ⟨h, hw⟩
    · simp only [hstop, ↓reduceDIte]
      have hpos : 0 < S.totalWidth := by omega
      have htop : S.top ≠ [] := fun h0 => by simp [WordIET.totalWidth, h0] at hpos
      have hbot : S.bot ≠ [] := fun h0 =>
        htop (List.eq_nil_of_length_eq_zero (by rw [h.wf.2.2.1.length_eq, h0]; rfl))
      have hdec := (WordIET.step_totalWidth h.wf htop hbot).2
      exact ih S.step.totalWidth hdec (WordIET.step_represents h)
        (WordIET.step_word_pos h.wf hw) rfl

/-! ### Zorich batch count on a step trace -/

/-- Auxiliary accumulator for `zorichBatches`: counts remaining batches given the previous
step's `StepKind` (merging consecutive `botWins` or consecutive `topWins` into one batch,
while every `selfClose` and `equal` starts its own batch). -/
def zorichBatchesAux : StepKind → List StepKind → ℕ
  | _, [] => 1
  | .botWins, .botWins :: ks => zorichBatchesAux .botWins ks
  | .topWins, .topWins :: ks => zorichBatchesAux .topWins ks
  | _, k' :: ks => 1 + zorichBatchesAux k' ks

/-- Number of Zorich batches in a step-kind trace: maximal contiguous runs of `botWins` or
`topWins` count as one batch each; each `selfClose` or `equal` step is one batch. -/
def zorichBatches : List StepKind → ℕ
  | [] => 0
  | k :: ks => zorichBatchesAux k ks

private theorem zorichBatchesAux_le (k : StepKind) (ks : List StepKind) :
    zorichBatchesAux k ks ≤ ks.length + 1 := by
  induction ks generalizing k with
  | nil => simp [zorichBatchesAux]
  | cons k' ks ih =>
    have h := ih k'
    cases k <;> cases k' <;> simp only [zorichBatchesAux, List.length_cons] <;> omega

/-- Zorich batching never produces more batches than individual steps. -/
theorem zorichBatches_le_length (ks : List StepKind) :
    zorichBatches ks ≤ ks.length := by
  cases ks with
  | nil => simp [zorichBatches]
  | cons k ks => exact zorichBatchesAux_le k ks

private theorem zorichBatchesAux_ge_nonStrict (k : StepKind) (ks : List StepKind) :
    (k :: ks).count .selfClose + (k :: ks).count .equal ≤ zorichBatchesAux k ks := by
  induction ks generalizing k with
  | nil => cases k <;> simp [zorichBatchesAux]
  | cons k' ks ih =>
    have h := ih k'
    cases k <;> cases k' <;> simp [zorichBatchesAux] at h ⊢ <;> omega

/-- Every non-strict step (`selfClose` or `equal`) forms its own batch, giving a lower bound
on Zorich batches. -/
theorem zorichBatches_ge_nonStrict (ks : List StepKind) :
    ks.count .selfClose + ks.count .equal ≤ zorichBatches ks := by
  cases ks with
  | nil => simp [zorichBatches]
  | cons k ks => exact zorichBatchesAux_ge_nonStrict k ks

/-! ### Readout costs: tour length and total spelled length -/

theorem flip_eval_lt {α ι : Type*} [DecidableEq ι] {S : WordIET α ι}
    (hS : S.WellFormed) {p : ℕ} (hp : p < S.totalWidth) :
    S.flip.eval p < S.totalWidth := by
  rw [← WordIET.totalWidth_flip hS]
  exact WordIET.eval_lt hS.flip (by rw [WordIET.totalWidth_flip hS]; exact hp)

theorem wordAt_pos_of_lt {α ι : Type*} [DecidableEq ι] {S : WordIET α ι}
    (hS : S.WellFormed) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    {p : ℕ} (hp : p < S.totalWidth) :
    0 < (S.wordAt p).length := by
  unfold WordIET.wordAt
  cases hloc : locate S.width S.top p with
  | none =>
    have hge := (locate_eq_none_iff S.width S.top p).mp hloc
    exact absurd hp (not_lt.mpr hge)
  | some q =>
    obtain ⟨a, off⟩ := q
    obtain ⟨ha, _, _⟩ := (locate_eq_some_iff S.width hS.1 p a off).mp hloc
    exact hw a ha

/-- Minimal number of forward `S.flip.eval` transitions from row `p` needed to accumulate at
least `rem` spelled symbols. -/
def tourLength {α ι : Type*} [DecidableEq ι] (S : WordIET α ι)
    (hS : S.WellFormed) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (p : ℕ) (hp : p < S.totalWidth) (rem : ℕ) : ℕ :=
  if hrem : rem = 0 then 0
  else
    let p' := S.flip.eval p
    have hp' : p' < S.totalWidth := flip_eval_lt hS hp
    1 + tourLength S hS hw p' hp' (rem - (S.wordAt p').length)
termination_by rem
decreasing_by
  exact Nat.sub_lt (Nat.pos_of_ne_zero hrem) (wordAt_pos_of_lt hS hw (flip_eval_lt hS hp))

/-- Tour length of `tourReadout S p r n`: the number of `S.flip.eval` steps required after
emitting the `r`-symbol tail of `S.wordAt p` to spell all `n` output symbols. -/
def readoutTourLength {α ι : Type*} [DecidableEq ι] (S : WordIET α ι)
    (hS : S.WellFormed) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (p : ℕ) (hp : p < S.totalWidth) (r n : ℕ) : ℕ :=
  tourLength S hS hw p hp (n - r)

/-- Total spelled length of `tourReadout S p r n`. -/
def spelledLength {α ι : Type*} [DecidableEq ι] (S : WordIET α ι) (p r n : ℕ) : ℕ :=
  (tourReadout S p r n).length

/-- Every tour step spells at least one symbol, so `tourLength ≤ rem`. -/
theorem tourLength_le {α ι : Type*} [DecidableEq ι] (S : WordIET α ι)
    (hS : S.WellFormed) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (p : ℕ) (hp : p < S.totalWidth) (rem : ℕ) :
    tourLength S hS hw p hp rem ≤ rem := by
  induction rem using Nat.strong_induction_on generalizing p with
  | _ rem ih =>
    unfold tourLength
    by_cases hrem : rem = 0
    · simp [hrem]
    · simp only [hrem, ↓reduceDIte]
      have hp' := flip_eval_lt hS hp
      have hpos := wordAt_pos_of_lt hS hw hp'
      have hih := ih (rem - (S.wordAt (S.flip.eval p)).length) (by omega) (S.flip.eval p) hp'
      omega

/-- `tourLength` steps of `tourWords` suffice to produce at least `rem` symbols, and taking
`rem` symbols agrees with running `tourWords` for any `k ≥ tourLength` steps (in particular
for `k = n` as in `tourReadout`). -/
theorem tourWords_tourLength_spec {α ι : Type*} [DecidableEq ι] (S : WordIET α ι)
    (hS : S.WellFormed) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (p : ℕ) (hp : p < S.totalWidth) (rem : ℕ) :
    rem ≤ (tourWords S p (tourLength S hS hw p hp rem)).length ∧
    ∀ k, tourLength S hS hw p hp rem ≤ k →
      (tourWords S p (tourLength S hS hw p hp rem)).take rem = (tourWords S p k).take rem := by
  induction rem using Nat.strong_induction_on generalizing p with
  | _ rem ih =>
    unfold tourLength
    by_cases hrem : rem = 0
    · simp [hrem]
    · simp only [hrem, ↓reduceDIte]
      have hp' : S.flip.eval p < S.totalWidth := flip_eval_lt hS hp
      have hpos : 0 < (S.wordAt (S.flip.eval p)).length := wordAt_pos_of_lt hS hw hp'
      have ⟨hlen_tl, htake_tl⟩ :=
        ih (rem - (S.wordAt (S.flip.eval p)).length) (by omega) (S.flip.eval p) hp'
      refine ⟨?_, ?_⟩
      · rw [Nat.add_comm, tourWords, List.length_append]
        omega
      · intro k hk
        obtain ⟨k', rfl⟩ : ∃ k', k = k' + 1 := ⟨k - 1, by omega⟩
        rw [Nat.add_comm, tourWords, tourWords, List.take_append, List.take_append]
        congr 1
        exact htake_tl k' (by omega)

/-- `tourReadout` emits the exact same `n` symbols when `tourWords` stops after
`readoutTourLength` steps instead of `n` steps. -/
theorem tourReadout_eq_take_tourLength {α ι : Type*} [DecidableEq ι] (S : WordIET α ι)
    (hS : S.WellFormed) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    {p r n : ℕ} (hp : p < S.totalWidth) (hr : r ≤ (S.wordAt p).length) :
    tourReadout S p r n =
      ((S.wordAt p).drop ((S.wordAt p).length - r) ++
        tourWords S p (readoutTourLength S hS hw p hp r n)).take n := by
  unfold tourReadout readoutTourLength
  have hlen_drop : ((S.wordAt p).drop ((S.wordAt p).length - r)).length = r := by
    rw [List.length_drop]; omega
  rw [List.take_append, List.take_append, hlen_drop]
  congr 1
  have hle : tourLength S hS hw p hp (n - r) ≤ n :=
    le_trans (tourLength_le S hS hw p hp (n - r)) (Nat.sub_le n r)
  exact ((tourWords_tourLength_spec S hS hw p hp (n - r)).2 n hle).symm

/-- Total spelled length equals `n` for any represented state `S` and tracked start `(p, r)`. -/
theorem spelledLength_eq {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    {p q : Fin n} {r : ℕ} (hp : p.val < S.totalWidth)
    (hr : r < (S.wordAt p.val).length) (hq : π^[r] p = q) :
    spelledLength S p.val r n = n := by
  unfold spelledLength
  rw [tourReadout_eq_walk h hw hp hr hq, List.length_ofFn]

/-- Total spelled length equals `n` for any non-empty BWT block `t : Fin n → α`. -/
theorem spelledLength_bwt {n : ℕ} [NeZero n] {α ι : Type*} [LinearOrder α] [DecidableEq ι]
    {t : Fin n → α} {S : WordIET α ι}
    (h : S.Represents (lf (bwtLast t)) (bwtLast t))
    (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (hmeet : ∃ k : ℕ, ((Tuple.sort (bwtLast t))^[k] (bwtOrigPtr t)).val < S.totalWidth) :
    spelledLength S (startRow (lf (bwtLast t)) S.totalWidth (bwtOrigPtr t) hmeet).val
      (startOffset (lf (bwtLast t)) S.totalWidth (bwtOrigPtr t) hmeet) n = n := by
  unfold spelledLength
  rw [tourReadout_bwt h hw hmeet, List.length_ofFn]

/-! ### Single-cycle identities: return-word partition and `readoutTourLength = m` -/

private theorem tourWords_length_succ {α ι : Type*} [DecidableEq ι] (S : WordIET α ι)
    (p k : ℕ) :
    (tourWords S p (k + 1)).length =
      (S.wordAt (S.flip.eval p)).length + (tourWords S (S.flip.eval p) k).length := by
  simp [tourWords]

private theorem tourLength_le_of_le_tourWords {α ι : Type*} [DecidableEq ι] (S : WordIET α ι)
    (hS : S.WellFormed) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (k : ℕ) : ∀ (p : ℕ) (hp : p < S.totalWidth) (rem : ℕ),
      rem ≤ (tourWords S p k).length → tourLength S hS hw p hp rem ≤ k := by
  induction k with
  | zero =>
    intro p hp rem hle
    have hrem : rem = 0 := by simp [tourWords] at hle; omega
    unfold tourLength
    simp [hrem]
  | succ k ih =>
    intro p hp rem hle
    unfold tourLength
    by_cases hrem : rem = 0
    · simp [hrem]
    · simp only [hrem, ↓reduceDIte]
      rw [tourWords_length_succ] at hle
      have hp' := flip_eval_lt hS hp
      have hih := ih (S.flip.eval p) hp' (rem - (S.wordAt (S.flip.eval p)).length) (by omega)
      omega

/-- Exact characterization of `tourLength`: it is the unique `k` such that `k` steps produce
at least `rem` symbols while any strictly smaller step count produces strictly fewer. -/
theorem tourLength_eq_of_bounds {α ι : Type*} [DecidableEq ι] (S : WordIET α ι)
    (hS : S.WellFormed) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    {p : ℕ} (hp : p < S.totalWidth) {rem k : ℕ}
    (hge : rem ≤ (tourWords S p k).length)
    (hprev : ∀ j < k, (tourWords S p j).length < rem) :
    tourLength S hS hw p hp rem = k := by
  have hle := tourLength_le_of_le_tourWords S hS hw k p hp rem hge
  by_contra hne
  have hlt : tourLength S hS hw p hp rem < k := lt_of_le_of_ne hle hne
  have hlt_len := hprev _ hlt
  have hge_len := (tourWords_tourLength_spec S hS hw p hp rem).1
  omega

/-- Stepping `k` times under `S.flip.eval` agrees with `(firstReturn π [0, m)).symm^[k]`
and advances `π.symm` by `(tourWords S x k).length` steps. -/
private theorem tourWords_iterate_firstReturn {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (k : ℕ) :
    ∀ (x : WordIET.activePrefix n S.totalWidth),
      ((firstReturn π (WordIET.activePrefix n S.totalWidth)).symm^[k] x).val.val =
        S.flip.eval^[k] x.val.val ∧
      π.symm^[(tourWords S x.val.val k).length] x.val =
        ((firstReturn π (WordIET.activePrefix n S.totalWidth)).symm^[k] x).val := by
  induction k with
  | zero => intro x; exact ⟨rfl, rfl⟩
  | succ k ih =>
    intro x
    have hx' : S.flip.eval x.val.val < S.totalWidth := flip_eval_lt h.wf x.2
    let x' : WordIET.activePrefix n S.totalWidth :=
      ⟨⟨S.flip.eval x.val.val, lt_of_lt_of_le hx' h.width_le⟩, hx'⟩
    have hev : S.eval x'.val.val = x.val.val := by
      have := WordIET.eval_flip_eval h.wf.flip (k := x.val.val)
        (by rw [WordIET.totalWidth_flip h.wf]; exact x.2)
      simpa [WordIET.flip, x'] using this
    have hfr : firstReturn π (WordIET.activePrefix n S.totalWidth) x' = x := by
      apply Subtype.ext; apply Fin.ext
      rw [← h.eval_eq x'.val x'.2, hev]
    have hphi : (firstReturn π (WordIET.activePrefix n S.totalWidth)).symm x = x' := by
      rw [← hfr, Equiv.symm_apply_apply]
    have hwd : S.wordAt x'.val.val =
        returnWord π L (WordIET.activePrefix n S.totalWidth) x'.val x'.2 := h.wordAt_eq x'.val x'.2
    have hlen : (S.wordAt x'.val.val).length =
        firstReturnTime π (WordIET.activePrefix n S.totalWidth) x'.val x'.2 := by
      rw [hwd, returnWord_length]
    have hstep_pi : π.symm^[(S.wordAt x'.val.val).length] x.val = x'.val := by
      have hiter : π^[(S.wordAt x'.val.val).length] x'.val = x.val := by
        rw [hlen]; exact congrArg Subtype.val hfr
      rw [← hiter, perm_symm_iterate_iterate]
    have ⟨hval_tl, hpi_tl⟩ := ih x'
    refine ⟨?_, ?_⟩
    · rw [Function.iterate_succ_apply, Function.iterate_succ_apply, hphi]
      exact hval_tl
    · rw [tourWords_length_succ, Nat.add_comm, Function.iterate_add_apply]
      change π.symm^[(tourWords S x'.val.val k).length]
        (π.symm^[(S.wordAt x'.val.val).length] x.val) = _
      rw [hstep_pi, hpi_tl, Function.iterate_succ_apply, hphi]

/-- Right-append recurrence for `(tourWords S q (k + 1)).length`. -/
private theorem tourWords_length_succ_right {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (k : ℕ) :
    ∀ (q : WordIET.activePrefix n S.totalWidth),
      (tourWords S q.val.val (k + 1)).length =
        (tourWords S q.val.val k).length +
          (S.wordAt (((firstReturn π (WordIET.activePrefix n S.totalWidth)).symm^[k + 1] q).val.val)).length := by
  induction k with
  | zero =>
    intro q
    have h1 : ((firstReturn π (WordIET.activePrefix n S.totalWidth)).symm q).val.val =
        S.flip.eval q.val.val := by
      simpa using (tourWords_iterate_firstReturn h 1 q).1
    simp [tourWords, h1]
  | succ k ih =>
    intro q
    have hq' : S.flip.eval q.val.val < S.totalWidth := flip_eval_lt h.wf q.2
    let q' : WordIET.activePrefix n S.totalWidth :=
      ⟨⟨S.flip.eval q.val.val, lt_of_lt_of_le hq' h.width_le⟩, hq'⟩
    have hphi_q : (firstReturn π (WordIET.activePrefix n S.totalWidth)).symm q = q' := by
      apply Subtype.ext; apply Fin.ext
      simpa [q'] using (tourWords_iterate_firstReturn h 1 q).1
    have hih := ih q'
    have hq'_val : q'.val.val = S.flip.eval q.val.val := rfl
    rw [hq'_val] at hih
    have hiter :
        (firstReturn π (WordIET.activePrefix n S.totalWidth)).symm^[k + 2] q =
        (firstReturn π (WordIET.activePrefix n S.totalWidth)).symm^[k + 1] q' := by
      rw [Function.iterate_succ_apply, hphi_q]
    calc (tourWords S q.val.val (k + 2)).length
        = (S.wordAt (S.flip.eval q.val.val)).length +
            (tourWords S (S.flip.eval q.val.val) (k + 1)).length := tourWords_length_succ S _ _
      _ = (S.wordAt (S.flip.eval q.val.val)).length +
            ((tourWords S (S.flip.eval q.val.val) k).length +
              (S.wordAt (((firstReturn π (WordIET.activePrefix n S.totalWidth)).symm^[k + 1] q').val.val)).length) := by
            rw [hih]
      _ = ((S.wordAt (S.flip.eval q.val.val)).length +
            (tourWords S (S.flip.eval q.val.val) k).length) +
            (S.wordAt (((firstReturn π (WordIET.activePrefix n S.totalWidth)).symm^[k + 2] q).val.val)).length := by
            rw [← Nat.add_assoc, hiter]
      _ = (tourWords S q.val.val (k + 1)).length +
            (S.wordAt (((firstReturn π (WordIET.activePrefix n S.totalWidth)).symm^[k + 2] q).val.val)).length := by
            rw [← tourWords_length_succ]

/-- Monotonicity of `(tourWords S p k).length` in `k`. -/
private theorem tourWords_length_mono {α ι : Type*} [DecidableEq ι] (S : WordIET α ι)
    {a b : ℕ} (hab : a ≤ b) : ∀ p, (tourWords S p a).length ≤ (tourWords S p b).length := by
  obtain ⟨d, rfl⟩ := Nat.exists_eq_add_of_le hab
  clear hab
  induction d with
  | zero => intro p; simp
  | succ d ih =>
    have hstep : ∀ k p, (tourWords S p k).length ≤ (tourWords S p (k + 1)).length := by
      intro k
      induction k with
      | zero => intro p; simp [tourWords]
      | succ k ihk =>
        intro p
        rw [tourWords_length_succ, tourWords_length_succ]
        have := ihk (S.flip.eval p)
        omega
    intro p
    exact le_trans (ih p) (hstep (a + d) p)

/-- Locate the excursion index `j < k` containing any offset `d < (tourWords S p k).length`. -/
private theorem exists_excursion_of_lt {α ι : Type*} [DecidableEq ι] (S : WordIET α ι)
    (p : ℕ) : ∀ {k d : ℕ}, d < (tourWords S p k).length →
      ∃ j < k, (tourWords S p j).length ≤ d ∧ d < (tourWords S p (j + 1)).length := by
  intro k
  induction k with
  | zero => intro d hd; simp [tourWords] at hd
  | succ k ih =>
    intro d hd
    by_cases hle : (tourWords S p k).length ≤ d
    · exact ⟨k, Nat.lt_succ_self k, hle, hd⟩
    · obtain ⟨j, hj, h1, h2⟩ := ih (Nat.lt_of_not_le hle)
      exact ⟨j, Nat.lt_succ_of_lt hj, h1, h2⟩

/-- Any offset `d` with `π.symm^[d] x ∈ [0, m)` cannot lie strictly inside an excursion. -/
private theorem eq_excursion_start_of_mem {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (x : WordIET.activePrefix n S.totalWidth)
    {j d : ℕ} (hlo : (tourWords S x.val.val j).length ≤ d)
    (hhi : d < (tourWords S x.val.val (j + 1)).length)
    (hmem : π.symm^[d] x.val ∈ WordIET.activePrefix n S.totalWidth) :
    d = (tourWords S x.val.val j).length := by
  by_contra hne
  let z := (firstReturn π (WordIET.activePrefix n S.totalWidth)).symm^[j + 1] x
  have hstep := tourWords_length_succ_right h j x
  have hrt : (S.wordAt z.val.val).length =
      firstReturnTime π (WordIET.activePrefix n S.totalWidth) z.val z.2 := by
    rw [h.wordAt_eq z.val z.2, returnWord_length]
  let r := (tourWords S x.val.val (j + 1)).length - d
  have hr_pos : 0 < r := by omega
  have hr_lt : r < firstReturnTime π (WordIET.activePrefix n S.totalWidth) z.val z.2 := by
    rw [← hrt]
    dsimp only [r, z]
    omega
  have hnotmem := iterate_notMem_of_lt_firstReturnTime π
    (WordIET.activePrefix n S.totalWidth) z.2 hr_pos hr_lt
  have hpi_r : π^[r] z.val = π.symm^[d] x.val := by
    change π^[r] ((firstReturn π (WordIET.activePrefix n S.totalWidth)).symm^[j + 1] x).val = _
    rw [← (tourWords_iterate_firstReturn h (j + 1) x).2]
    have hsub : d + r = (tourWords S x.val.val (j + 1)).length := by omega
    rw [← hsub, Nat.add_comm, Function.iterate_add_apply, perm_iterate_symm_iterate]
  exact hnotmem (hpi_r ▸ hmem)

/-- Before `φ = (firstReturn π [0, m)).symm` returns to `x`, all intermediate `π.symm`-iterates
up to `(tourWords S x k).length` are pairwise distinct. -/
private theorem tourWords_length_injective_visits {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (x : WordIET.activePrefix n S.totalWidth)
    {k : ℕ} (hmin : ∀ j, 0 < j → j < k →
      (firstReturn π (WordIET.activePrefix n S.totalWidth)).symm^[j] x ≠ x) :
    ∀ a b, a < (tourWords S x.val.val k).length → b < (tourWords S x.val.val k).length →
      π.symm^[a] x.val = π.symm^[b] x.val → a = b := by
  intro a b ha hb heq
  wlog hab : a ≤ b generalizing a b
  · exact (this b a hb ha heq.symm (by omega)).symm
  by_contra hne
  have hpos : 0 < b - a := by omega
  have hfix : π.symm^[b - a] x.val = x.val := by
    have h1 : π.symm^[a] (π.symm^[b - a] x.val) = π.symm^[a] x.val := by
      rw [← Function.iterate_add_apply, show a + (b - a) = b by omega, heq]
    exact (π.symm.bijective.iterate a).1 h1
  have hba_lt : b - a < (tourWords S x.val.val k).length := by omega
  obtain ⟨j, hjk, hlo, hhi⟩ := exists_excursion_of_lt S x.val.val hba_lt
  have hmem : π.symm^[b - a] x.val ∈ WordIET.activePrefix n S.totalWidth := by
    rw [hfix]; exact x.2
  have heq_lo := eq_excursion_start_of_mem h x hlo hhi hmem
  have hj_pos : 0 < j := by
    by_contra hj0
    have : j = 0 := by omega
    subst this; simp [tourWords] at heq_lo; omega
  have hphi_eq : (firstReturn π (WordIET.activePrefix n S.totalWidth)).symm^[j] x = x := by
    apply Subtype.ext
    rw [← (tourWords_iterate_firstReturn h j x).2, ← heq_lo, hfix]
  exact hmin j hj_pos hjk hphi_eq

/-- **Single-cycle partition and tour-length theorem:** if `S.Represents π L` on `[0, m)` with
`0 < m` and `π` acts transitively as a single cycle on `Fin n` (as for every primitive BWT
block), then:
1. one full tour of `m` steps under `S.flip.eval` spells exact length `n`
   (`(tourWords S p m).length = n`);
2. for any `p < m` and `r < (S.wordAt p).length`, the minimal forward tour length
   `readoutTourLength S h.wf hw p hp r n` equals `m = S.totalWidth`. -/
theorem tourLength_eq_totalWidth_of_singleCycle {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (hcyc : ∀ u v : Fin n, ∃ k : ℕ, π.symm^[k] u = v)
    {p : Fin n} (hp : p.val < S.totalWidth) {r : ℕ} (hr : r < (S.wordAt p.val).length) :
    (tourWords S p.val S.totalWidth).length = n ∧
    readoutTourLength S h.wf hw p.val hp r n = S.totalWidth := by
  let φ := (firstReturn π (WordIET.activePrefix n S.totalWidth)).symm
  let x : WordIET.activePrefix n S.totalWidth := ⟨p, hp⟩
  have hcardP : Fintype.card (WordIET.activePrefix n S.totalWidth) = S.totalWidth := by
    have hbij : WordIET.activePrefix n S.totalWidth ≃ Fin S.totalWidth :=
      { toFun := fun y => ⟨y.val.val, y.2⟩
        invFun := fun i => ⟨⟨i.val, lt_of_lt_of_le i.isLt h.width_le⟩, i.isLt⟩
        left_inv := fun y => by ext; rfl
        right_inv := fun i => by ext; rfl }
    rw [Fintype.card_congr hbij, Fintype.card_fin]
  set c := Function.minimalPeriod φ x
  have hc_pos : 0 < c := by
    obtain ⟨k, hk, heq⟩ := exists_return φ (S := {x}) (Set.mem_singleton x)
    exact Function.minimalPeriod_pos_of_mem_periodicPts
      (Function.mem_periodicPts.mpr ⟨k, hk, Set.mem_singleton_iff.mp heq⟩)
  have hmin_c : ∀ j, 0 < j → j < c → φ^[j] x ≠ x := fun j hj hlt heq => by
    have hle : c ≤ j := Function.IsPeriodicPt.minimalPeriod_le hj heq
    omega
  have hper_c : π.symm^[(tourWords S p.val c).length] p = p := by
    have h1 := (tourWords_iterate_firstReturn h c x).2
    change π.symm^[(tourWords S p.val c).length] p = (φ^[c] x).val at h1
    rw [Function.iterate_minimalPeriod] at h1
    exact h1
  have hpos_len : 0 < (tourWords S p.val c).length := by
    obtain ⟨c', hc'⟩ : ∃ c', c = c' + 1 := ⟨c - 1, by omega⟩
    rw [hc', tourWords_length_succ]
    have hpos_w := wordAt_pos_of_lt h.wf hw (flip_eval_lt h.wf hp)
    omega
  have hlen_c_le : (tourWords S p.val c).length ≤ n := by
    have hinj := tourWords_length_injective_visits h x hmin_c
    have hcard := Fintype.card_le_of_injective
      (fun i : Fin (tourWords S p.val c).length => π.symm^[i.val] p)
      (fun i j hij => Fin.ext (hinj i.val j.val i.isLt j.isLt hij))
    simpa using hcard
  have hlen_c_ge : n ≤ (tourWords S p.val c).length := by
    have hsurj : Function.Surjective
        (fun i : Fin (tourWords S p.val c).length => π.symm^[i.val] p) := by
      intro u
      obtain ⟨k, rfl⟩ := hcyc p u
      refine ⟨⟨k % (tourWords S p.val c).length, Nat.mod_lt _ hpos_len⟩, ?_⟩
      exact Function.IsPeriodicPt.iterate_mod_apply (f := π.symm) hper_c k
    have hcard := Fintype.card_le_of_surjective _ hsurj
    simpa using hcard
  have hlen_c_eq : (tourWords S p.val c).length = n := le_antisymm hlen_c_le hlen_c_ge
  have hc_le : c ≤ S.totalWidth := by
    rw [← hcardP]
    have hinj : Function.Injective (fun i : Fin c => φ^[i.val] x) := by
      intro i j hij
      dsimp only at hij
      have hval : i.val = j.val := by
        wlog hle : i.val ≤ j.val generalizing i j
        · exact (this hij.symm (by omega)).symm
        by_contra hne
        have hpos : 0 < j.val - i.val := by omega
        have hfix : φ^[j.val - i.val] x = x := by
          have h1 : φ^[i.val] (φ^[j.val - i.val] x) = φ^[i.val] x := by
            rw [← Function.iterate_add_apply, show i.val + (j.val - i.val) = j.val by omega, hij]
          exact (φ.bijective.iterate i.val).1 h1
        exact hmin_c (j.val - i.val) hpos (by omega) hfix
      exact Fin.ext hval
    have hcard := Fintype.card_le_of_injective _ hinj
    simpa using hcard
  have hc_ge : S.totalWidth ≤ c := by
    rw [← hcardP]
    have hsurj : Function.Surjective (fun i : Fin c => φ^[i.val] x) := by
      intro y
      obtain ⟨k, hk⟩ := hcyc p y.val
      set d := k % (tourWords S p.val c).length
      have hd_lt : d < (tourWords S p.val c).length := Nat.mod_lt _ hpos_len
      have hd_eq : π.symm^[d] p = y.val := by
        rw [← hk]; exact Function.IsPeriodicPt.iterate_mod_apply (f := π.symm) hper_c k
      obtain ⟨j, hjc, hlo, hhi⟩ := exists_excursion_of_lt S p.val hd_lt
      have heq_lo := eq_excursion_start_of_mem h x hlo hhi (hd_eq ▸ y.2)
      refine ⟨⟨j, hjc⟩, ?_⟩
      apply Subtype.ext
      change (φ^[j] x).val = y.val
      rw [← (tourWords_iterate_firstReturn h j x).2, ← heq_lo, hd_eq]
    have hcard := Fintype.card_le_of_surjective _ hsurj
    simpa using hcard
  have hc_eq : c = S.totalWidth := le_antisymm hc_le hc_ge
  have hlen_m : (tourWords S p.val S.totalWidth).length = n := hc_eq ▸ hlen_c_eq
  refine ⟨hlen_m, ?_⟩
  unfold readoutTourLength
  apply tourLength_eq_of_bounds S h.wf hw hp
  · omega
  · intro j hj
    have hle_prev := tourWords_length_mono S (show j ≤ S.totalWidth - 1 by omega) p.val
    have hlast := tourWords_length_succ_right h (S.totalWidth - 1) x
    have hm1 : S.totalWidth - 1 + 1 = S.totalWidth := by omega
    rw [hm1] at hlast
    have hper_m : φ^[S.totalWidth] x = x := by
      have hper : φ^[c] x = x := Function.iterate_minimalPeriod
      exact congrArg (fun k => φ^[k] x) hc_eq.symm |>.trans hper
    change (tourWords S p.val S.totalWidth).length =
        (tourWords S p.val (S.totalWidth - 1)).length + (S.wordAt (φ^[S.totalWidth] x).val.val).length
      at hlast
    rw [hper_m] at hlast
    change (tourWords S p.val S.totalWidth).length =
        (tourWords S p.val (S.totalWidth - 1)).length + (S.wordAt p.val).length at hlast
    omega

end LeanBwt
