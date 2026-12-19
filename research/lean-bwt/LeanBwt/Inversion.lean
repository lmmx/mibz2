module

public import LeanBwt.Elimination

/-!
# Prefix Tour Readout, Running to Completion, and BWT Inversion

## Role in the proof

This module closes the proof chain from `LeanBwt.BWT` through `LeanBwt.Elimination` to recover the
original block `t`. In mibz2's open-complement pipeline (`src/open.rs`,
`src/open/endpoint/out_scratch_flat.rs`, `src/open/out_tail_tour.rs`), elimination does not have
to run all the way to a single cycle: it stops at a retained prefix `[0, m)` (`S.totalWidth = m`),
locates the starting row `(p₀, r₀)` in `[0, m)` representing `orig_ptr`, walks the forward
first-return map `S.flip.eval` (`Ψ_m`) from `p₀`, and concatenates each visited row's forward-order
return word to length `n`.

1. **Prefix tour readout (`tourWords`, `tourReadout`, `tourReadout_eq_walk`, `tourReadout_bwt`)**:
   for *any* state `S` representing `(lf L, L)` on `[0, m)` whose active prefix meets `orig_ptr`'s
   orbit (located intrinsically by `startRow` / `startOffset`), `tourReadout` reproduces the
   reference forward `Ψ`-walk (`walk` in `src/bwt.rs`) for every column `L`, and recovers
   `List.ofFn t` when `L = bwtLast t` and `origPtr = bwtOrigPtr t`. This matches the prefix tour
   and spelling stage (`Kernel::walk` / `lanes::walk` / `walk_slices` in `src/open.rs`, and
   `Arena::try_walk` / `spell_direct_no_settle` in `src/open/out_tail_tour.rs`).
2. **Partial elimination (`elimToPrefix`, `elimToPrefix_spec`)**: iterating `WordIET.step` down to
   any target prefix size `target` while tracking `(origPtr, 0)` across removed suffixes maintains
   `Represents (lf L) L` and returns a valid starting pair `(p', r')` (stopping early if
   `origPtr`'s orbit self-closes first). Models the elimination loop in
   `induced_out_scratch_flat_with` (`src/open/endpoint/out_scratch_flat.rs`) and `split`
   (`src/open.rs`).
3. **Full elimination (`elimToPrefix_zero_fixed`, `tourReadout_of_fixed`, `invertBWT`,
   `invertBWT_eq_walk`, `invertBWT_bwt`)**: setting `target = 0` stops only when `p'` is fixed by
   `S'.flip.eval`, so `tourReadout` collapses to cyclic `readout` of the single closed orbit word
   and recovers `t` for every non-empty block (primitive or periodic).
-/

@[expose] public section

namespace LeanBwt

/-- Walk the forward first-return map `S.flip.eval` (`Ψ_m`) for `k` steps from `p`,
concatenating the forward-order return word of each visited row. -/
def tourWords {α ι : Type*} [DecidableEq ι] (S : WordIET α ι) (p : ℕ) : ℕ → List α
  | 0 => []
  | k + 1 =>
    let p' := S.flip.eval p
    S.wordAt p' ++ tourWords S p' k

/-- Tour-and-spelling readout of `n` symbols from a state `S` on `[0, m)` starting at row `p`
and offset `r` (where `π^[r] p = origPtr`): emit the tail of `S.wordAt p` strictly after
`origPtr`, then concatenate the words visited by `S.flip.eval`, and take `n` symbols. -/
def tourReadout {α ι : Type*} [DecidableEq ι] (S : WordIET α ι) (p r n : ℕ) : List α :=
  ((S.wordAt p).drop ((S.wordAt p).length - r) ++ tourWords S p n).take n

/-- Intrinsic starting-offset characterization when `origPtr` may lie outside `[0, m)`:
given that `origPtr`'s backward `Ψ`-orbit (`π.symm`) meets `[0, m)`, `startOffset` is the
least `r ≥ 0` such that `(π.symm^[r] origPtr).val < m` (in particular `0` if `origPtr.val < m`). -/
def startOffset {n : ℕ} (π : Equiv.Perm (Fin n)) (m : ℕ) (origPtr : Fin n)
    (hmeet : ∃ k : ℕ, (π.symm^[k] origPtr).val < m) : ℕ :=
  Nat.find hmeet

/-- Intrinsic starting row in `[0, m)` for `origPtr`: `π.symm^[startOffset …] origPtr`. -/
def startRow {n : ℕ} (π : Equiv.Perm (Fin n)) (m : ℕ) (origPtr : Fin n)
    (hmeet : ∃ k : ℕ, (π.symm^[k] origPtr).val < m) : Fin n :=
  π.symm^[startOffset π m origPtr hmeet] origPtr

/-- The intrinsic starting pair `(startRow, startOffset)` lies in `[0, m)`, has offset
strictly less than `returnWord`'s length at `startRow`, and satisfies
`π^[startOffset] startRow = origPtr`. -/
theorem startRow_spec {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (origPtr : Fin n)
    (hmeet : ∃ k : ℕ, (π.symm^[k] origPtr).val < S.totalWidth) :
    let r := startOffset π S.totalWidth origPtr hmeet
    let p := startRow π S.totalWidth origPtr hmeet
    p.val < S.totalWidth ∧ r < (S.wordAt p.val).length ∧ π^[r] p = origPtr := by
  intro r p
  have hp : p.val < S.totalWidth := Nat.find_spec hmeet
  refine ⟨hp, ?_, perm_iterate_symm_iterate π r origPtr⟩
  rw [h.wordAt_eq p hp, returnWord_length]
  by_contra hge
  have hle : firstReturnTime π (WordIET.activePrefix n S.totalWidth) p hp ≤ r := not_lt.mp hge
  set k := firstReturnTime π (WordIET.activePrefix n S.totalWidth) p hp
  have hk0 : 0 < k := firstReturnTime_pos π (WordIET.activePrefix n S.totalWidth) p hp
  have hk_mem : (π^[k] p).val < S.totalWidth :=
    iterate_firstReturnTime_mem π (WordIET.activePrefix n S.totalWidth) p hp
  have hk_eq : π^[k] p = π.symm^[r - k] origPtr := by
    simpa [p, r, startRow, startOffset] using symm_iterate_iterate_eq π.symm hle origPtr
  exact Nat.find_min hmeet (by omega : r - k < r) (hk_eq ▸ hk_mem)

/-- One forward step under `S.flip.eval`: its destination `x'` stays in `[0, S.totalWidth)`,
its return word has positive length `k'`, indexing it reads `L (π.symm^[u + 1] x)`, and
stepping `k'` times by `π.symm` from `x` reaches `x'`. -/
private theorem flip_eval_wordAt {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) {x : Fin n} (hx : x.val < S.totalWidth) :
    ∃ hx' : S.flip.eval x.val < S.totalWidth,
      0 < (S.wordAt (S.flip.eval x.val)).length ∧
      π.symm^[(S.wordAt (S.flip.eval x.val)).length] x =
        ⟨S.flip.eval x.val, lt_of_lt_of_le hx' h.width_le⟩ ∧
      ∀ u (hu : u < (S.wordAt (S.flip.eval x.val)).length),
        (S.wordAt (S.flip.eval x.val))[u] = L (π.symm^[u + 1] x) := by
  have hx' : S.flip.eval x.val < S.totalWidth := by
    rw [← WordIET.totalWidth_flip h.wf]
    exact WordIET.eval_lt h.wf.flip (by rw [WordIET.totalWidth_flip h.wf]; exact hx)
  refine ⟨hx', ?_⟩
  let x' : Fin n := ⟨S.flip.eval x.val, lt_of_lt_of_le hx' h.width_le⟩
  have hev : S.eval x'.val = x.val := by
    have := WordIET.eval_flip_eval h.wf.flip (k := x.val)
      (by rw [WordIET.totalWidth_flip h.wf]; exact hx)
    simpa [WordIET.flip, x'] using this
  have hfr : firstReturn π (WordIET.activePrefix n S.totalWidth) ⟨x', hx'⟩ = ⟨x, hx⟩ := by
    apply Subtype.ext; apply Fin.ext
    rw [← h.eval_eq x' hx', hev]
  have hwd : S.wordAt x'.val = returnWord π L (WordIET.activePrefix n S.totalWidth) x' hx' :=
    h.wordAt_eq x' hx'
  have hlen : (S.wordAt x'.val).length =
      firstReturnTime π (WordIET.activePrefix n S.totalWidth) x' hx' := by
    rw [hwd, returnWord_length]
  have hpos : 0 < (S.wordAt x'.val).length := hlen ▸ firstReturnTime_pos π _ x' hx'
  have hiter : π^[(S.wordAt x'.val).length] x' = x := by
    rw [hlen]; exact congrArg Subtype.val hfr
  refine ⟨hpos, ?_, ?_⟩
  · change π.symm^[(S.wordAt x'.val).length] x = x'
    rw [← hiter, perm_symm_iterate_iterate]
  · intro u hu
    have hu' : u < (returnWord π L (WordIET.activePrefix n S.totalWidth) x' hx').length :=
      hwd ▸ hu
    have hget : (S.wordAt x'.val)[u] =
        (returnWord π L (WordIET.activePrefix n S.totalWidth) x' hx')[u]'hu' := by
      simp [hwd]
    rw [hget, returnWord_getElem]
    congr 1
    rw [← hiter, symm_iterate_iterate_eq π (Nat.succ_le_of_lt hu) x', hlen]
    congr 1
    omega

/-- Concatenating `steps` return words along `S.flip.eval` from `x` produces at least `steps`
symbols, with position `u` equal to `L (π.symm^[u + 1] x)`. -/
private theorem tourWords_spec {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (steps : ℕ) :
    ∀ (x : Fin n) (_ : x.val < S.totalWidth),
      steps ≤ (tourWords S x.val steps).length ∧
      ∀ u (hu : u < (tourWords S x.val steps).length),
        (tourWords S x.val steps)[u] = L (π.symm^[u + 1] x) := by
  induction steps with
  | zero =>
    intro x _
    exact ⟨Nat.zero_le _, fun u hu => by simp [tourWords] at hu⟩
  | succ k ih =>
    intro x hx
    obtain ⟨hx', hpos, hstep, hget⟩ := flip_eval_wordAt h hx
    have ⟨hlen_tl, hget_tl⟩ := ih ⟨S.flip.eval x.val, lt_of_lt_of_le hx' h.width_le⟩ hx'
    dsimp only at hlen_tl hget_tl
    refine ⟨?_, ?_⟩
    · simp only [tourWords, List.length_append]
      omega
    · intro u hu
      simp only [tourWords] at hu ⊢
      rw [List.getElem_append]
      split_ifs with hlt
      · exact hget u hlt
      · have hge : (S.wordAt (S.flip.eval x.val)).length ≤ u := not_lt.mp hlt
        have htl := hget_tl (u - (S.wordAt (S.flip.eval x.val)).length) (by
          rw [List.length_append] at hu; omega)
        rw [htl, ← hstep, ← Function.iterate_add_apply]
        congr 2
        omega

/-- Prefix tour-readout theorem (arbitrary column): if `S` represents `(π, L)` on `[0, m)`
with non-empty piece words, and `(p, r)` tracks `q` (`p < m`, `r < (S.wordAt p).length`,
`π^[r] p = q`), then `tourReadout S p r n` equals the `n`-symbol forward `π.symm`-walk from `q`.

Justifies the prefix tour-and-spelling phase (`Kernel::walk` / `lanes::walk` / `walk_slices` in
`src/open.rs`, and `Arena::try_walk` / `spell_direct_no_settle` in `src/open/out_tail_tour.rs`)
against the reference walk (`walk` in `src/bwt.rs`). -/
theorem tourReadout_eq_walk {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (_hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    {p q : Fin n} {r : ℕ} (hp : p.val < S.totalWidth)
    (hr : r < (S.wordAt p.val).length) (hq : π^[r] p = q) :
    tourReadout S p.val r n = List.ofFn fun j : Fin n => L (π.symm^[j.val + 1] q) := by
  have ⟨hlen_tw, hget_tw⟩ := tourWords_spec h n p hp
  have hwd : S.wordAt p.val = returnWord π L (WordIET.activePrefix n S.totalWidth) p hp :=
    h.wordAt_eq p hp
  have hlen_p : (S.wordAt p.val).length =
      firstReturnTime π (WordIET.activePrefix n S.totalWidth) p hp := by
    rw [hwd, returnWord_length]
  have hlen_drop : ((S.wordAt p.val).drop ((S.wordAt p.val).length - r)).length = r := by
    rw [List.length_drop]; omega
  have hp_eq : π.symm^[r] q = p := by
    rw [← hq, perm_symm_iterate_iterate]
  apply List.ext_getElem
  · simp only [tourReadout, List.length_take, List.length_append, hlen_drop, List.length_ofFn]
    omega
  · intro u hu1 hu2
    have hu_n : u < n := by simpa using hu2
    simp only [tourReadout, List.getElem_take, List.getElem_ofFn]
    rw [List.getElem_append]
    split_ifs with hlt
    · have hu_r : u < r := hlen_drop ▸ hlt
      rw [List.getElem_drop]
      have hu_w : (S.wordAt p.val).length - r + u <
          (returnWord π L (WordIET.activePrefix n S.totalWidth) p hp).length := by
        rw [← hwd]; omega
      have hget : (S.wordAt p.val)[(S.wordAt p.val).length - r + u]'(by omega) =
          (returnWord π L (WordIET.activePrefix n S.totalWidth) p hp)[
            (S.wordAt p.val).length - r + u]'hu_w := by
        simp [hwd]
      rw [hget, returnWord_getElem]
      congr 1
      rw [← hq, symm_iterate_iterate_eq π (by omega : u + 1 ≤ r) p, ← hlen_p]
      congr 1
      omega
    · have hu_ge : r ≤ u := hlen_drop ▸ not_lt.mp hlt
      have hu_tw : u - r < (tourWords S p.val n).length := by omega
      have hidx : u - ((S.wordAt p.val).drop ((S.wordAt p.val).length - r)).length = u - r := by
        rw [hlen_drop]
      simp only [hidx]
      rw [hget_tw (u - r) hu_tw, ← hp_eq, ← Function.iterate_add_apply]
      congr 2
      omega

/-- Prefix tour-readout theorem using the intrinsic starting row `(startRow, startOffset)` when
`origPtr` may lie outside the retained prefix `[0, m)`. -/
theorem tourReadout_startRow_eq_walk {n : ℕ} {α ι : Type*} [LinearOrder α] [DecidableEq ι]
    {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents (lf L) L) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (origPtr : Fin n)
    (hmeet : ∃ k : ℕ, ((Tuple.sort L)^[k] origPtr).val < S.totalWidth) :
    tourReadout S (startRow (lf L) S.totalWidth origPtr hmeet).val
      (startOffset (lf L) S.totalWidth origPtr hmeet) n =
      List.ofFn fun j : Fin n => L ((Tuple.sort L)^[j.val + 1] origPtr) := by
  have ⟨hp, hr, hq⟩ := startRow_spec h origPtr hmeet
  exact tourReadout_eq_walk h hw hp hr hq

/-- Prefix tour-readout BWT inversion theorem: for any non-empty block `t : Fin n → α` and any
state `S` representing `(lf (bwtLast t), bwtLast t)` on a retained prefix `[0, m)` that meets
`bwtOrigPtr t`'s orbit, walking `S.flip.eval` from `(startRow, startOffset)` and concatenating
return words to length `n` recovers `List.ofFn t`.

This is the top-level specification of mibz2's partial-elimination + prefix-tour inversion pipeline
(`split` / `Kernel::walk` in `src/open.rs`, `induced_out_scratch_flat_with` in
`src/open/endpoint/out_scratch_flat.rs`, and `Arena::try_walk` in `src/open/out_tail_tour.rs`). -/
theorem tourReadout_bwt {n : ℕ} [NeZero n] {α ι : Type*} [LinearOrder α] [DecidableEq ι]
    {t : Fin n → α} {S : WordIET α ι}
    (h : S.Represents (lf (bwtLast t)) (bwtLast t))
    (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (hmeet : ∃ k : ℕ, ((Tuple.sort (bwtLast t))^[k] (bwtOrigPtr t)).val < S.totalWidth) :
    tourReadout S (startRow (lf (bwtLast t)) S.totalWidth (bwtOrigPtr t) hmeet).val
      (startOffset (lf (bwtLast t)) S.totalWidth (bwtOrigPtr t) hmeet) n =
      List.ofFn t := by
  rw [tourReadout_startRow_eq_walk h hw (bwtOrigPtr t) hmeet]
  congr 1
  funext j
  exact bwtLast_iterate_psi_origPtr t j

/-- Run right-end elimination steps until `S.totalWidth ≤ target` or the tracked row `p` falls
into a self-closing piece `x = y`, returning the stopped state together with the updated
starting pair `(p', r')`. Setting `target = 0` runs elimination to completion for `p`'s orbit.
Models the elimination driver loop in `induced_out_scratch_flat_with`
(`src/open/endpoint/out_scratch_flat.rs`) and `induced_with` (`src/open/endpoint.rs`). -/
def elimToPrefix {α ι : Type*} [DecidableEq ι] (target : ℕ) (S : WordIET α ι) (hS : S.WellFormed)
    (p r : ℕ) (hp : p < S.totalWidth) : WordIET α ι × ℕ × ℕ :=
  if S.totalWidth ≤ target then
    (S, p, r)
  else
    have htop : S.top ≠ [] := fun h => absurd hp (by simp [WordIET.totalWidth, h])
    have hbot : S.bot ≠ [] := fun h =>
      htop (List.eq_nil_of_length_eq_zero (by rw [hS.2.2.1.length_eq, h]; rfl))
    let x := S.top.getLast htop
    let y := S.bot.getLast hbot
    if hlt : p < S.step.totalWidth then
      elimToPrefix target S.step (WordIET.step_wellFormed hS) p r hlt
    else if hxy : x = y then
      (S, p, r)
    else
      have hpre := WordIET.preimage_in_removed_suffix hS htop hbot hxy
        (Nat.le_of_not_lt hlt) hp
      elimToPrefix target S.step (WordIET.step_wellFormed hS)
        (S.flip.eval p) (r + (S.word y).length) hpre.1
termination_by S.totalWidth
decreasing_by
  all_goals exact (WordIET.step_totalWidth hS htop hbot).2

/-- Lifting a tracked origin `(p, r)` across a non-closing removed suffix: when `p` falls in
`[S.step.totalWidth, S.totalWidth)` and `x ≠ y`, its `Ψ`-preimage `p₁ = S.flip.eval p` survives
in `[0, S.step.totalWidth)` and `(p₁, r + (S.word y).length)` continues to track `q`. -/
private theorem tracked_removed_suffix_step {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    {p q : Fin n} {r : ℕ} (hp : p.val < S.totalWidth) (hge : S.step.totalWidth ≤ p.val)
    (hr : r < (S.wordAt p.val).length) (hq : π^[r] p = q) :
    let hrep' := WordIET.step_represents h
    let hpre := WordIET.preimage_in_removed_suffix h.wf htop hbot hxy hge hp
    let p₁ : Fin n := ⟨S.flip.eval p.val, lt_of_lt_of_le hpre.1 hrep'.width_le⟩
    r + (S.word (S.bot.getLast hbot)).length < (S.step.wordAt p₁.val).length ∧
    π^[r + (S.word (S.bot.getLast hbot)).length] p₁ = q := by
  intro hrep' hpre p₁
  have hdec : S.step.totalWidth < S.totalWidth := (WordIET.step_totalWidth h.wf htop hbot).2
  have hp₁_m : p₁.val < S.totalWidth := lt_trans hpre.1 hdec
  have hev : S.eval p₁.val = p.val := by
    simpa [WordIET.flip, p₁] using
      WordIET.eval_flip_eval h.wf.flip (k := p.val) (by rw [WordIET.totalWidth_flip h.wf]; exact hp)
  have hwd_step : S.step.wordAt p₁.val = S.wordAt p.val ++ S.word (S.bot.getLast hbot) := by
    have h2 := ((WordIET.step_eval_wordAt h.wf hpre.1).2 (by rw [hev]; exact hge)).2.2
    rwa [hev, hpre.2.1] at h2
  have hfr : firstReturn π (WordIET.activePrefix n S.totalWidth) ⟨p₁, hp₁_m⟩ = ⟨p, hp⟩ :=
    Subtype.ext (Fin.ext (by rw [← h.eval_eq p₁ hp₁_m, hev]))
  have hlen_y : (S.word (S.bot.getLast hbot)).length =
      firstReturnTime π (WordIET.activePrefix n S.totalWidth) p₁ hp₁_m := by
    rw [← hpre.2.1, h.wordAt_eq p₁ hp₁_m, returnWord_length]
  refine ⟨by rw [hwd_step, List.length_append]; omega, ?_⟩
  rw [Function.iterate_add_apply, hlen_y]
  change π^[r] (firstReturn π (WordIET.activePrefix n S.totalWidth) ⟨p₁, hp₁_m⟩).val = q
  rw [hfr]; exact hq

/-- `elimToPrefix` preserves the `Represents` invariant, non-empty piece words, and the tracked
origin relation `π^[r'] p' = q`. -/
theorem elimToPrefix_spec {n : ℕ} {α ι : Type*} [DecidableEq ι] (target : ℕ)
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    {p q : Fin n} {r : ℕ} (hp : p.val < S.totalWidth)
    (hr : r < (S.wordAt p.val).length) (hq : π^[r] p = q) :
    let res := elimToPrefix target S h.wf p.val r hp
    let S' := res.1
    let p' := res.2.1
    let r' := res.2.2
    ∃ hrep : S'.Represents π L,
      (∀ a ∈ S'.top, 0 < (S'.word a).length) ∧
      ∃ hp' : p' < S'.totalWidth,
        r' < (S'.wordAt p').length ∧
        π^[r'] ⟨p', lt_of_lt_of_le hp' hrep.width_le⟩ = q := by
  induction hm : S.totalWidth using Nat.strong_induction_on generalizing S p r with
  | _ m ih =>
    subst hm
    unfold elimToPrefix
    by_cases hstop : S.totalWidth ≤ target
    · simp only [hstop, ↓reduceIte]
      exact ⟨h, hw, hp, hr, hq⟩
    · simp only [hstop, ↓reduceIte]
      have htop_ne : S.top ≠ [] := fun h0 => absurd hp (by simp [WordIET.totalWidth, h0])
      have hbot_ne : S.bot ≠ [] := fun h0 =>
        htop_ne (List.eq_nil_of_length_eq_zero (by rw [h.wf.2.2.1.length_eq, h0]; rfl))
      have hrep' : S.step.Represents π L := WordIET.step_represents h
      have hw' : ∀ c ∈ S.step.top, 0 < (S.step.word c).length := WordIET.step_word_pos h.wf hw
      have hdec : S.step.totalWidth < S.totalWidth :=
        (WordIET.step_totalWidth h.wf htop_ne hbot_ne).2
      by_cases hlt : p.val < S.step.totalWidth
      · simp only [hlt]
        exact ih S.step.totalWidth hdec hrep' hw' hlt
          (lt_of_lt_of_le hr (WordIET.wordAt_length_le_step h.wf hlt)) hq rfl
      · simp only [hlt]
        by_cases hxy : S.top.getLast htop_ne = S.bot.getLast hbot_ne
        · simp only [hxy]; exact ⟨h, hw, hp, hr, hq⟩
        · simp only [hxy]
          have hpre := WordIET.preimage_in_removed_suffix h.wf htop_ne hbot_ne hxy
            (Nat.le_of_not_lt hlt) hp
          have ⟨hr₁, hq₁⟩ := tracked_removed_suffix_step h htop_ne hbot_ne hxy hp
            (Nat.le_of_not_lt hlt) hr hq
          exact ih S.step.totalWidth hdec hrep' hw' hpre.1 hr₁ hq₁ rfl

/-- When `target = 0`, `elimToPrefix` stops at a self-closing state where `p'` is a fixed point
of `S'.flip.eval`. -/
theorem elimToPrefix_zero_fixed {α ι : Type*} [DecidableEq ι]
    (S : WordIET α ι) (hS : S.WellFormed) (p r : ℕ) (hp : p < S.totalWidth) :
    let res := elimToPrefix 0 S hS p r hp
    res.1.flip.eval res.2.1 = res.2.1 := by
  induction hm : S.totalWidth using Nat.strong_induction_on generalizing S p r with
  | _ m ih =>
    subst hm
    unfold elimToPrefix
    have hstop : ¬ S.totalWidth ≤ 0 := by omega
    simp only [hstop, ↓reduceIte]
    have htop_ne : S.top ≠ [] := fun h0 => absurd hp (by simp [WordIET.totalWidth, h0])
    have hbot_ne : S.bot ≠ [] := fun h0 =>
      htop_ne (List.eq_nil_of_length_eq_zero (by rw [hS.2.2.1.length_eq, h0]; rfl))
    have hdec : S.step.totalWidth < S.totalWidth :=
      (WordIET.step_totalWidth hS htop_ne hbot_ne).2
    by_cases hlt : p < S.step.totalWidth
    · simp only [hlt]
      exact ih S.step.totalWidth hdec S.step (WordIET.step_wellFormed hS) p r hlt rfl
    · simp only [hlt]
      by_cases hxy : S.top.getLast htop_ne = S.bot.getLast hbot_ne
      · simp only [hxy]
        have hev := (WordIET.selfClose_eval_eq hS htop_ne hbot_ne hxy (Nat.le_of_not_lt hlt) hp).1
        simpa [hev] using WordIET.eval_flip_eval hS hp
      · simp only [hxy]
        have hpre := WordIET.preimage_in_removed_suffix hS htop_ne hbot_ne hxy
          (Nat.le_of_not_lt hlt) hp
        exact ih S.step.totalWidth hdec S.step (WordIET.step_wellFormed hS)
          (S.flip.eval p) (r + (S.word (S.bot.getLast hbot_ne)).length) hpre.1 rfl

/-- Read out `n` symbols cyclically from a non-empty closed orbit word `w` starting at phase
`w.length - r`. -/
def readout {α : Type*} (n : ℕ) (w : List α) (r : ℕ) (hw : 0 < w.length) : Fin n → α :=
  fun j => w[(w.length - r + j.val) % w.length]'(Nat.mod_lt _ hw)

private theorem tourWords_of_fixed {α ι : Type*} [DecidableEq ι]
    {S : WordIET α ι} {p : ℕ} (hfix : S.flip.eval p = p) (k : ℕ) :
    tourWords S p k = (List.replicate k (S.wordAt p)).flatten := by
  induction k with
  | zero => rfl
  | succ k ih => simp [tourWords, hfix, List.replicate_succ, ih]

private theorem flatten_replicate_getElem {α : Type*} (k : ℕ) (w : List α) (hw : 0 < w.length)
    (m : ℕ) (hm : m < (List.replicate k w).flatten.length) :
    (List.replicate k w).flatten[m] = w[m % w.length]'(Nat.mod_lt _ hw) := by
  induction k generalizing m with
  | zero => simp at hm
  | succ k ih =>
    simp only [List.replicate_succ, List.flatten_cons] at hm ⊢
    rw [List.getElem_append]
    split_ifs with hlt
    · congr 1; exact (Nat.mod_eq_of_lt hlt).symm
    · have hge : w.length ≤ m := not_lt.mp hlt
      rw [ih (m - w.length) (by rw [List.length_append] at hm; omega)]
      congr 1
      rw [← Nat.add_mod_left w.length (m - w.length), Nat.add_sub_cancel' hge]

/-- When `p` is a fixed point of `S.flip.eval` with `r < (S.wordAt p).length`, `tourReadout`
reduces to cyclic `readout` of the single word `S.wordAt p`. -/
theorem tourReadout_of_fixed {α ι : Type*} [DecidableEq ι]
    {S : WordIET α ι} {p r n : ℕ} (hfix : S.flip.eval p = p)
    (hr : r < (S.wordAt p).length) :
    tourReadout S p r n =
      List.ofFn (readout n (S.wordAt p) r (Nat.lt_of_le_of_lt (Nat.zero_le r) hr)) := by
  unfold tourReadout
  rw [tourWords_of_fixed hfix n]
  have hw : 0 < (S.wordAt p).length := Nat.lt_of_le_of_lt (Nat.zero_le r) hr
  have hlen_drop : ((S.wordAt p).drop ((S.wordAt p).length - r)).length = r := by
    rw [List.length_drop]; omega
  have hlen_rep : (List.replicate n (S.wordAt p)).flatten.length = n * (S.wordAt p).length := by
    simp [List.length_flatten, List.map_replicate, List.sum_replicate]
  have hn_le : n ≤ n * (S.wordAt p).length := Nat.le_mul_of_pos_right n hw
  apply List.ext_getElem
  · simp only [List.length_take, List.length_append, hlen_drop, hlen_rep, List.length_ofFn]; omega
  · intro u hu1 hu2
    have hu_n : u < n := by simpa using hu2
    simp only [List.getElem_take, List.getElem_ofFn, readout]
    rw [List.getElem_append]
    split_ifs with hlt
    · have hu_r : u < r := hlen_drop ▸ hlt
      rw [List.getElem_drop]; congr 1
      exact (Nat.mod_eq_of_lt (by omega : (S.wordAt p).length - r + u < (S.wordAt p).length)).symm
    · have hu_ge : r ≤ u := hlen_drop ▸ not_lt.mp hlt
      simp only [hlen_drop]
      rw [flatten_replicate_getElem n (S.wordAt p) hw (u - r) (by rw [hlen_rep]; omega)]
      congr 1
      rw [show (S.wordAt p).length - r + u = (S.wordAt p).length + (u - r) by omega,
        Nat.add_mod_left]

private theorem elimFull_spec {n : ℕ} {α : Type*} [LinearOrder α]
    (L : Fin n → α) (origPtr : Fin n) :
    let hp : origPtr.val < (WordIET.ofColumn L).totalWidth := by
      rw [WordIET.ofColumn_totalWidth]; exact origPtr.isLt
    let res := elimToPrefix 0 (WordIET.ofColumn L) (WordIET.ofColumn_wellFormed L) origPtr.val 0 hp
    ∃ hrep : res.1.Represents (lf L) L,
      (∀ a ∈ res.1.top, 0 < (res.1.word a).length) ∧
      ∃ hp' : res.2.1 < res.1.totalWidth,
        res.2.2 < (res.1.wordAt res.2.1).length ∧
        (lf L)^[res.2.2] ⟨res.2.1, lt_of_lt_of_le hp' hrep.width_le⟩ = origPtr :=
  elimToPrefix_spec 0 (WordIET.ofColumn_represents L) (fun _ => WordIET.ofColumn_word_pos L)
    (by rw [WordIET.ofColumn_totalWidth]; exact origPtr.isLt)
    (by rw [WordIET.ofColumn_wordAt L origPtr]; exact Nat.zero_lt_one)
    (rfl : (lf L)^[0] origPtr = origPtr)

/-- Full BWT inversion (retaining nothing, `target = 0`): run `elimToPrefix 0` from
`ofColumn L` and `(origPtr, 0)` until `origPtr`'s orbit closes, then read out the closed
orbit word. -/
noncomputable def invertBWT {n : ℕ} {α : Type*} [LinearOrder α]
    (L : Fin n → α) (origPtr : Fin n) : Fin n → α :=
  let hp : origPtr.val < (WordIET.ofColumn L).totalWidth := by
    rw [WordIET.ofColumn_totalWidth]; exact origPtr.isLt
  let res := elimToPrefix 0 (WordIET.ofColumn L) (WordIET.ofColumn_wellFormed L) origPtr.val 0 hp
  let hw : 0 < (res.1.wordAt res.2.1).length := by
    obtain ⟨_, _, _, hr', _⟩ := elimFull_spec L origPtr
    exact Nat.lt_of_le_of_lt (Nat.zero_le _) hr'
  readout n (res.1.wordAt res.2.1) res.2.2 hw

/-- Arbitrary-column theorem: for any column `L : Fin n → α` and origin row `origPtr`,
`invertBWT L origPtr` reproduces the forward `Ψ`-walk (`walk` in `src/bwt.rs`), as the `target = 0`
special case of `tourReadout_eq_walk`. -/
theorem invertBWT_eq_walk {n : ℕ} {α : Type*} [LinearOrder α]
    (L : Fin n → α) (origPtr : Fin n) (j : Fin n) :
    invertBWT L origPtr j = L ((Tuple.sort L)^[j.val + 1] origPtr) := by
  have hp : origPtr.val < (WordIET.ofColumn L).totalWidth := by
    rw [WordIET.ofColumn_totalWidth]; exact origPtr.isLt
  obtain ⟨hrep, hw', hp', hr', hq'⟩ := elimFull_spec L origPtr
  have hfix := elimToPrefix_zero_fixed (WordIET.ofColumn L) (WordIET.ofColumn_wellFormed L)
    origPtr.val 0 hp
  have h1 := tourReadout_of_fixed (n := n) hfix hr'
  have h2 := tourReadout_eq_walk hrep hw' hp' hr' hq'
  exact congrFun (List.ofFn_injective (h1.symm.trans h2)) j

/-- Main BWT inversion theorem: for any non-empty block `t : Fin n → α` (primitive or
periodic), running right-end elimination to completion (`target = 0`) on `bwtLast t` from
`bwtOrigPtr t` and reading out yields `t` (special case of `tourReadout_bwt`), proving end-to-end
equivalence with `Bwt::invert` (`src/bwt.rs`). -/
theorem invertBWT_bwt {n : ℕ} [NeZero n] {α : Type*} [LinearOrder α] (t : Fin n → α) :
    invertBWT (bwtLast t) (bwtOrigPtr t) = t := by
  funext j
  rw [invertBWT_eq_walk, bwtLast_iterate_psi_origPtr]

end LeanBwt
