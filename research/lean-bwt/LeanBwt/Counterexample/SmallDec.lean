module

public import LeanBwt.Cost

/-!
# SmallDec: Cost-Metered Small-World Decoder Language

Formalizes the abstract cost vector `DecCost` beside `LeanBwt.Cost`, executable
overlapping back-reference copy (`copyPrev`), and the baseline bridge theorems
connecting `P_mibz2` costs identically to `LeanBwt.Cost` (`elimToWidth`,
`zorichBatches`, `readoutTourLength`, `spelledLength`).
-/

@[expose] public section

namespace LeanBwt.Counterexample

/-- Explicit per-execution cost vector matching `research/explorations/decoder-counterexample-search/small_dec.py`. -/
structure DecCost where
  huffReads : ℕ := 0
  mtfMoves : ℕ := 0
  mtfSymsMat : ℕ := 0
  w127Splits : ℕ := 0
  bwtReads : ℕ := 0
  rankQueries : ℕ := 0
  depRowVisits : ℕ := 0
  elimSteps : ℕ := 0
  selfClose : ℕ := 0
  botWins : ℕ := 0
  topWins : ℕ := 0
  equal : ℕ := 0
  zorichBatches : ℕ := 0
  wordsBuilt : ℕ := 0
  wordBytesBuilt : ℕ := 0
  survivingWordBytes : ℕ := 0
  edgesWired : ℕ := 0
  tourCodesMat : ℕ := 0
  bytesWrittenIndiv : ℕ := 0
  wordCopies : ℕ := 0
  wordBytesCopied : ℕ := 0
  backrefCopies : ℕ := 0
  backrefBytes : ℕ := 0
  settleBytes : ℕ := 0
  deriving DecidableEq, Repr

/-- Instructions of the `SmallDec` output sub-language. -/
inductive SmallDecOp (α : Type*) where
  | emitByte (b : α)
  | copyWord (w : List α)
  | copyPrev (dist len : ℕ)
  deriving DecidableEq, Repr

/-- Execute `len` overlapping back-reference byte copies at distance `dist` (1-indexed from end of `buf`).
When `dist = 0` or `dist > buf.length`, returns `buf` unchanged (guarded safe semantics). -/
def copyPrev {α : Type*} (buf : List α) (dist : ℕ) : ℕ → List α
  | 0 => buf
  | k + 1 =>
    if h : 0 < dist ∧ dist ≤ buf.length then
      let b := buf[buf.length - dist]'(by omega)
      copyPrev (buf ++ [b]) dist k
    else
      buf

theorem copyPrev_zero {α : Type*} (buf : List α) (dist : ℕ) :
    copyPrev buf dist 0 = buf := rfl

theorem copyPrev_length {α : Type*} (buf : List α) {dist : ℕ}
    (hd : 0 < dist) (hbuf : dist ≤ buf.length) :
    ∀ k : ℕ, (copyPrev buf dist k).length = buf.length + k := by
  intro k
  induction k generalizing buf with
  | zero => simp [copyPrev]
  | succ k ih =>
    simp only [copyPrev, hd, hbuf, and_self, ↓reduceDIte]
    rw [ih (buf ++ [buf[buf.length - dist]'(by omega)]) (by simp; omega)]
    simp; omega

theorem copyPrev_prefix {α : Type*} (buf : List α) {dist : ℕ}
    (hd : 0 < dist) (hbuf : dist ≤ buf.length) :
    ∀ (k i : ℕ) (hi : i < buf.length),
      (copyPrev buf dist k)[i]'(by rw [copyPrev_length buf hd hbuf]; omega) = buf[i]'hi := by
  intro k
  induction k generalizing buf with
  | zero => intro i hi; rfl
  | succ k ih =>
    intro i hi
    simp only [copyPrev, hd, hbuf, and_self, ↓reduceDIte]
    have hi' : i < (buf ++ [buf[buf.length - dist]'(by omega)]).length := by simp; omega
    have h1 := ih (buf ++ [buf[buf.length - dist]'(by omega)]) (by simp; omega) i hi'
    rw [List.getElem_append_left hi] at h1
    exact h1

/-- Exact element characterization of overlapping `copyPrev`: every newly appended byte at
index `buf.length + j` equals `buf[buf.length - dist + j % dist]`! -/
theorem copyPrev_getElem {α : Type*} (buf : List α) {dist : ℕ}
    (hd : 0 < dist) (hbuf : dist ≤ buf.length) :
    ∀ (k j : ℕ) (hj : j < k),
      (copyPrev buf dist k)[buf.length + j]'(by rw [copyPrev_length buf hd hbuf]; omega) =
        buf[buf.length - dist + j % dist]'(by
          have hmod := Nat.mod_lt j hd
          omega) := by
  intro k
  induction k generalizing buf with
  | zero => intro j hj; omega
  | succ k ih =>
    intro j hj
    let nb := buf[buf.length - dist]'(by omega)
    let buf' := buf ++ [nb]
    have hbuf'_len : buf'.length = buf.length + 1 := by simp [buf']
    have hbuf'_ge : dist ≤ buf'.length := by omega
    simp only [copyPrev, hd, hbuf, and_self, ↓reduceDIte]
    change (copyPrev buf' dist k)[buf.length + j]'_ = _
    cases j with
    | zero =>
      have hp := copyPrev_prefix buf' hd hbuf'_ge k buf.length (by omega)
      have hlast : buf'[buf.length]'(by omega) = nb := by
        simp [buf']
      simpa [nb, hlast] using hp
    | succ j' =>
      have hidx : buf.length + (j' + 1) = buf'.length + j' := by omega
      have hih := ih buf' hbuf'_ge j' (by omega)
      have hlhs : (copyPrev buf' dist k)[buf.length + (j' + 1)]'(by rw [copyPrev_length buf' hd hbuf'_ge]; omega) =
          (copyPrev buf' dist k)[buf'.length + j']'(by rw [copyPrev_length buf' hd hbuf'_ge]; omega) := by
        congr 1
      rw [hlhs, hih]
      -- Now simplify buf'[buf.length + 1 - dist + j' % dist] = buf[buf.length - dist + (j'+1) % dist]
      by_cases hwrap : j' % dist + 1 = dist
      · have hmod_succ : (j' + 1) % dist = 0 := by
          by_cases hd1 : dist = 1
          · subst hd1; exact Nat.mod_one (j' + 1)
          · rw [Nat.add_mod, show 1 % dist = 1 from Nat.mod_eq_of_lt (by omega)]
            rw [hwrap, Nat.mod_self]
        have hpos_eq : buf'.length - dist + j' % dist = buf.length := by omega
        simp only [hmod_succ, Nat.add_zero]
        have : buf'[buf'.length - dist + j' % dist]'(by have := Nat.mod_lt j' hd; omega) =
            buf'[buf.length]'(by omega) := by
          congr 1
        rw [this]
        simp [buf', nb]
      · have hlt : j' % dist + 1 < dist := by
          have := Nat.mod_lt j' hd
          omega
        have hmod_succ : (j' + 1) % dist = j' % dist + 1 := by
          have hd1 : 1 < dist := by omega
          rw [Nat.add_mod, Nat.mod_eq_of_lt hd1, Nat.mod_eq_of_lt hlt]
        have hpos_eq : buf'.length - dist + j' % dist = buf.length - dist + (j' + 1) % dist := by omega
        have hlt_buf : buf'.length - dist + j' % dist < buf.length := by omega
        have hget := List.getElem_append_left (as := buf) (bs := [nb])
          (i := buf'.length - dist + j' % dist) (h' := by simp; omega) hlt_buf
        exact hget.trans (by congr 1)

/-- Execute a `SmallDecOp` program starting from an empty buffer, accumulating output and cost. -/
def execOps {α : Type*} (ops : List (SmallDecOp α)) : List α × DecCost :=
  ops.foldl
    (fun (buf, c) op =>
      match op with
      | .emitByte b =>
        (buf ++ [b], { c with bytesWrittenIndiv := c.bytesWrittenIndiv + 1 })
      | .copyWord w =>
        (buf ++ w, { c with wordCopies := c.wordCopies + 1, wordBytesCopied := c.wordBytesCopied + w.length })
      | .copyPrev d len =>
        (copyPrev buf d len, { c with backrefCopies := c.backrefCopies + 1, backrefBytes := c.backrefBytes + len }))
    ([], {})

theorem elimToWidth_word_pos {α ι : Type*} [DecidableEq ι] (target : ℕ)
    (S : WordIET α ι) (hS : S.WellFormed) (hw : ∀ a ∈ S.top, 0 < (S.word a).length) :
    ∀ a ∈ (elimToWidth target S hS).1.top, 0 < ((elimToWidth target S hS).1.word a).length := by
  induction hm : S.totalWidth using Nat.strong_induction_on generalizing S with
  | _ m ih =>
    subst hm; unfold elimToWidth
    by_cases hstop : S.totalWidth ≤ target
    · simp only [hstop, ↓reduceDIte]; exact hw
    · simp only [hstop, ↓reduceDIte]
      have hpos : 0 < S.totalWidth := by omega
      have htop : S.top ≠ [] := fun h => by simp [WordIET.totalWidth, h] at hpos
      have hbot : S.bot ≠ [] := fun h =>
        htop (List.eq_nil_of_length_eq_zero (by rw [hS.2.2.1.length_eq, h]; rfl))
      exact ih S.step.totalWidth (WordIET.step_totalWidth hS htop hbot).2 S.step
        (WordIET.step_wellFormed hS) (WordIET.step_word_pos hS hw) rfl

/-- Bridge: extract baseline `DecCost` directly from `LeanBwt.Cost.elimToWidth` and `readoutTourLength`. -/
def baselineCostOfIET {α ι : Type*} [DecidableEq ι]
    (target : ℕ) (S : WordIET α ι) (hS : S.WellFormed)
    (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (p r n : ℕ) (hp : p < (elimToWidth target S hS).1.totalWidth) : DecCost :=
  let res := elimToWidth target S hS
  let S' := res.1
  let c := res.2
  have hwf' : S'.WellFormed := (elimToWidth_spec target S hS).1
  have hpos' : ∀ a ∈ S'.top, 0 < (S'.word a).length := elimToWidth_word_pos target S hS hw
  let tl := readoutTourLength S' hwf' hpos' p hp r n
  { depRowVisits := tl
    elimSteps := c.steps
    selfClose := c.selfClose
    botWins := c.botWins
    topWins := c.topWins
    equal := c.equal
    zorichBatches := LeanBwt.zorichBatches c.kinds
    edgesWired := S'.totalWidth
    tourCodesMat := tl
    settleBytes := spelledLength S' p r n }

/-- Bridge theorem: `baselineCostOfIET` step count equals the sum of its four `StepKind` counts. -/
theorem baselineCostOfIET_steps_eq_sum {α ι : Type*} [DecidableEq ι]
    (target : ℕ) (S : WordIET α ι) (hS : S.WellFormed)
    (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (p r n : ℕ) (hp : p < (elimToWidth target S hS).1.totalWidth) :
    let dc := baselineCostOfIET target S hS hw p r n hp
    dc.elimSteps = dc.selfClose + dc.botWins + dc.topWins + dc.equal :=
  elimToWidth_steps_eq_sum_cases target S hS

/-- Bridge theorem: on any single-cycle BWT block, `baselineCostOfIET.depRowVisits` equals `m`. -/
theorem baselineCostOfIET_depVisits_eq_m {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (target : ℕ) (h : S.Represents π L) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (hcyc : ∀ u v : Fin n, ∃ k : ℕ, π.symm^[k] u = v)
    {p : Fin n} (hp : p.val < (elimToWidth target S h.wf).1.totalWidth)
    {r : ℕ} (hr : r < ((elimToWidth target S h.wf).1.wordAt p.val).length) :
    (baselineCostOfIET target S h.wf hw p.val r n hp).depRowVisits =
      (elimToWidth target S h.wf).1.totalWidth := by
  have ⟨hrep', hw'⟩ := elimToWidth_represents target h hw
  exact (tourLength_eq_totalWidth_of_singleCycle hrep' hw' hcyc hp hr).2

end LeanBwt.Counterexample
