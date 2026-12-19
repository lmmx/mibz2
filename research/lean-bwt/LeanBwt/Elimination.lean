module

public import LeanBwt.FirstReturn
public import LeanBwt.IET

/-!
# Right-End Elimination Step and Orbit-Word Preservation

Defines one right-end Rauzy–Veech / Narrow elimination step on a `WordIET` (matching the
four-branch step in PR #3724's `eliminate_narrow` without pointers or bytes) and proves the
induction invariant: every step preserves the first-return map on `[0, m')` and the return
word carried along every surviving orbit.

Note: this invariant holds after *any* number of steps, covering both full elimination to
completion (`Inversion.lean`) and partial elimination down to a retained prefix (as used in
mibz2's open-complement endpoint kernel).
-/

@[expose] public section

namespace LeanBwt

/-- Insert `x` immediately after the first occurrence of `y` in `l`. -/
def insertAfter {ι : Type*} [DecidableEq ι] : List ι → ι → ι → List ι
  | [], _, _ => []
  | a :: as, y, x => if a = y then a :: x :: as else a :: insertAfter as y x

section ListHelpers

variable {ι : Type*} [DecidableEq ι]

private theorem locate_append_left (width : ι → ℕ) (l₁ l₂ : List ι) {k : ℕ}
    (hk : k < (l₁.map width).sum) : locate width (l₁ ++ l₂) k = locate width l₁ k := by
  rw [locate_append]; split_ifs <;> [rfl; omega]

private theorem locate_append_right (width : ι → ℕ) (l₁ l₂ : List ι) {k : ℕ}
    (hk : (l₁.map width).sum ≤ k) :
    locate width (l₁ ++ l₂) k = locate width l₂ (k - (l₁.map width).sum) := by
  rw [locate_append]; split_ifs <;> [omega; rfl]

omit [DecidableEq ι] in
private theorem locate_cons_lt (width : ι → ℕ) (a : ι) (as : List ι) {k : ℕ}
    (hk : k < width a) : locate width (a :: as) k = some (a, k) := by
  simp [locate, hk]

omit [DecidableEq ι] in
private theorem locate_cons_ge (width : ι → ℕ) (a : ι) (as : List ι) {k : ℕ}
    (hk : width a ≤ k) : locate width (a :: as) k = locate width as (k - width a) := by
  simp [locate, Nat.not_lt.mpr hk]

private theorem eval_of_locate {α : Type*} (S : WordIET α ι) {k : ℕ} {a : ι} {off : ℕ}
    (h : locate S.width S.top k = some (a, off)) :
    S.eval k = startOf S.bot S.width a + off := by
  simp [WordIET.eval, h]

private theorem insertAfter_middle {l₁ l₂ : List ι} {y x : ι} (h : y ∉ l₁) :
    insertAfter (l₁ ++ y :: l₂) y x = l₁ ++ y :: x :: l₂ := by
  induction l₁ with
  | nil => simp [insertAfter]
  | cons a as ih =>
    have hay : a ≠ y := fun hEq => h (by simp [hEq])
    have has : y ∉ as := fun hmem => h (List.mem_cons_of_mem a hmem)
    simp [insertAfter, hay, ih has]

private theorem replace_middle {l₁ l₂ : List ι} {y x : ι} (h : y ∉ l₁) :
    letI : BEq ι := instBEqOfDecidableEq
    (l₁ ++ y :: l₂).replace y x = l₁ ++ x :: l₂ := by
  let _ : BEq ι := instBEqOfDecidableEq
  induction l₁ with
  | nil => simp
  | cons a as ih =>
    have hay : a ≠ y := fun hEq => h (by simp [hEq])
    have has : y ∉ as := fun hmem => h (List.mem_cons_of_mem a hmem)
    have hbeq : (y == a) = false := by simp [Ne.symm hay]
    simp [List.replace, hbeq, ih has]

private theorem map_update_of_notMem {l : List ι} {w : ι → ℕ} {a : ι} (ha : a ∉ l) (v : ℕ) :
    l.map (Function.update w a v) = l.map w := by
  refine List.map_congr_left fun b hb => ?_
  have hba : b ≠ a := fun hEq => ha (hEq ▸ hb)
  simp [Function.update, hba]

private theorem locate_update_of_notMem {l : List ι} {w : ι → ℕ} {a : ι} (ha : a ∉ l) (v k : ℕ) :
    locate (Function.update w a v) l k = locate w l k := by
  induction l generalizing k with
  | nil => rfl
  | cons b bs ih =>
    have hba : b ≠ a := fun hEq => ha (by simp [hEq])
    have hbs : a ∉ bs := fun hmem => ha (List.mem_cons_of_mem b hmem)
    simp [locate, Function.update, hba, ih hbs]

private theorem startOf_update_of_notMem {l : List ι} {w : ι → ℕ} {a : ι} (ha : a ∉ l) (v : ℕ)
    (b : ι) : startOf l (Function.update w a v) b = startOf l w b := by
  induction l with
  | nil => rfl
  | cons c cs ih =>
    have hca : c ≠ a := fun hEq => ha (by simp [hEq])
    have hcs : a ∉ cs := fun hmem => ha (List.mem_cons_of_mem c hmem)
    simp [startOf_cons, Function.update, hca, ih hcs]

omit [DecidableEq ι] in
private theorem nodup_split_tail {l : List ι} (hnd : l.Nodup) (hne : l ≠ []) :
    l = l.dropLast ++ [l.getLast hne] ∧ l.dropLast.Nodup ∧ l.getLast hne ∉ l.dropLast := by
  have heq : l.dropLast ++ [l.getLast hne] = l := List.dropLast_append_getLast hne
  have hnd' : (l.dropLast ++ [l.getLast hne]).Nodup := heq.symm ▸ hnd
  have ⟨h1, _, hdisj⟩ := List.nodup_append.mp hnd'
  exact ⟨heq.symm, h1, fun hmem => hdisj _ hmem _ (List.mem_singleton.mpr rfl) rfl⟩

omit [DecidableEq ι] in
private theorem nodup_split_mem {l : List ι} (hnd : l.Nodup) {a : ι} (ha : a ∈ l) :
    ∃ l₁ l₂, l = l₁ ++ a :: l₂ ∧ l₁.Nodup ∧ l₂.Nodup ∧ a ∉ l₁ ∧ a ∉ l₂ ∧
      ∀ z ∈ l₁, z ∉ l₂ := by
  obtain ⟨l₁, l₂, rfl⟩ := List.append_of_mem ha
  have ⟨h1, h2, hdisj⟩ := List.nodup_append.mp hnd
  have ⟨ha2, h2'⟩ := List.nodup_cons.mp h2
  refine ⟨l₁, l₂, rfl, h1, h2', ?_, ha2, ?_⟩
  · intro hmem; exact hdisj a hmem a (List.mem_cons_self ..) rfl
  · intro z hz1 hz2; exact hdisj z hz1 z (List.mem_cons_of_mem a hz2) rfl

private theorem nodup_perm_insertAfter {l₁ l₂ : List ι} {y x : ι}
    (hnd : (l₁ ++ y :: l₂).Nodup) (hy : y ∉ l₁) (hx : x ∉ l₁ ++ y :: l₂) :
    (insertAfter (l₁ ++ y :: l₂) y x).Nodup ∧
    (insertAfter (l₁ ++ y :: l₂) y x).Perm ((l₁ ++ y :: l₂) ++ [x]) := by
  rw [insertAfter_middle hy]
  have hmid : (l₁ ++ y :: x :: l₂).Perm (x :: (l₁ ++ y :: l₂)) := by
    have h1 : l₁ ++ y :: x :: l₂ = (l₁ ++ [y]) ++ x :: l₂ := by simp
    have h2 : x :: (l₁ ++ y :: l₂) = x :: ((l₁ ++ [y]) ++ l₂) := by simp
    rw [h1, h2]; exact List.perm_middle
  have hperm : (l₁ ++ y :: x :: l₂).Perm ((l₁ ++ y :: l₂) ++ [x]) :=
    hmid.trans (List.perm_append_singleton x (l₁ ++ y :: l₂)).symm
  exact ⟨hmid.nodup_iff.mpr (List.nodup_cons.mpr ⟨hx, hnd⟩), hperm⟩

omit [DecidableEq ι] in
private theorem mem_dropLast_of_ne {l : List ι} (hne : l ≠ []) {a : ι}
    (ha : a ∈ l) (hne' : a ≠ l.getLast hne) : a ∈ l.dropLast := by
  rw [← List.dropLast_append_getLast hne] at ha
  exact (List.mem_append.mp ha).resolve_right (by simp [hne'])

private theorem startOf_getLast_eq (width : ι → ℕ) {l : List ι} (hnd : l.Nodup) (hne : l ≠ []) :
    startOf l width (l.getLast hne) = (l.dropLast.map width).sum := by
  have ⟨heq, _, hnot⟩ := nodup_split_tail hnd hne
  set last := l.getLast hne
  conv_lhs => rw [heq]
  simp [startOf_append_of_notMem width hnot, startOf_cons]

end ListHelpers

namespace WordIET

variable {α ι : Type*}

/-- One right-end elimination step on `S`: compare the last piece `x` of `top` and the last
piece `y` of `bot`, with widths `aw = width x` and `bw = width y`, and composed word
`w' = word x ++ word y`:
- `x = y` (self-closing): pop `x` from both orders (its rows are fixed points whose orbits close).
- `aw < bw` (bottom wins): pop `x` from `top`, insert `x` after `y` in `top`, shrink `y` to
  `bw - aw`, and set `word x := w'`.
- `bw < aw` (top wins): pop `y` from `bot`, insert `y` after `x` in `bot`, shrink `x` to
  `aw - bw`, and set `word y := w'`.
- `aw = bw` (equal): pop `x` from `top`, replace `y` with `x` in `top`, pop `y` from `bot`,
  and set `word x := w'`. -/
def step [DecidableEq ι] (S : WordIET α ι) : WordIET α ι :=
  letI : BEq ι := instBEqOfDecidableEq
  match htop : S.top, hbot : S.bot with
  | [], _ => S
  | _, [] => S
  | _ :: _, _ :: _ =>
    let x := S.top.getLast (by simp [htop])
    let y := S.bot.getLast (by simp [hbot])
    let aw := S.width x
    let bw := S.width y
    let w' := S.word x ++ S.word y
    if x = y then
      { S with top := S.top.dropLast, bot := S.bot.dropLast }
    else if aw < bw then
      { S with
        top := insertAfter S.top.dropLast y x
        width := Function.update S.width y (bw - aw)
        word := Function.update S.word x w' }
    else if bw < aw then
      { S with
        bot := insertAfter S.bot.dropLast x y
        width := Function.update S.width x (aw - bw)
        word := Function.update S.word y w' }
    else
      { S with
        top := S.top.dropLast.replace y x
        bot := S.bot.dropLast
        word := Function.update S.word x w' }

private theorem step_of_top_nil [DecidableEq ι] {S : WordIET α ι} (htop : S.top = []) :
    S.step = S := by
  cases S with | mk top bot width word =>
  dsimp at htop; subst htop; rfl

private theorem step_of_selfClose [DecidableEq ι] {S : WordIET α ι}
    (htop : S.top ≠ []) (hbot : S.bot ≠ []) (hxy : S.top.getLast htop = S.bot.getLast hbot) :
    S.step = { S with top := S.top.dropLast, bot := S.bot.dropLast } := by
  cases S with | mk top bot width word =>
  cases top with
  | nil => exact absurd rfl htop
  | cons a as =>
    cases bot with
    | nil => exact absurd rfl hbot
    | cons b bs => simp only [step]; simp [hxy]

private theorem step_of_botWins [DecidableEq ι] {S : WordIET α ι}
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    (hlt : S.width (S.top.getLast htop) < S.width (S.bot.getLast hbot)) :
    S.step =
      { S with
        top := insertAfter S.top.dropLast (S.bot.getLast hbot) (S.top.getLast htop)
        width := Function.update S.width (S.bot.getLast hbot)
          (S.width (S.bot.getLast hbot) - S.width (S.top.getLast htop))
        word := Function.update S.word (S.top.getLast htop)
          (S.word (S.top.getLast htop) ++ S.word (S.bot.getLast hbot)) } := by
  cases S with | mk top bot width word =>
  cases top with
  | nil => exact absurd rfl htop
  | cons a as =>
    cases bot with
    | nil => exact absurd rfl hbot
    | cons b bs => simp only [step]; simp [hxy, hlt]

private theorem step_of_topWins [DecidableEq ι] {S : WordIET α ι}
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    (hgt : S.width (S.bot.getLast hbot) < S.width (S.top.getLast htop)) :
    S.step =
      { S with
        bot := insertAfter S.bot.dropLast (S.top.getLast htop) (S.bot.getLast hbot)
        width := Function.update S.width (S.top.getLast htop)
          (S.width (S.top.getLast htop) - S.width (S.bot.getLast hbot))
        word := Function.update S.word (S.bot.getLast hbot)
          (S.word (S.top.getLast htop) ++ S.word (S.bot.getLast hbot)) } := by
  cases S with | mk top bot width word =>
  cases top with
  | nil => exact absurd rfl htop
  | cons a as =>
    cases bot with
    | nil => exact absurd rfl hbot
    | cons b bs =>
      have hnot : ¬ width ((a :: as).getLast htop) < width ((b :: bs).getLast hbot) :=
        not_lt.mpr hgt.le
      simp only [step]; simp [hxy, hnot, hgt]

private theorem step_of_equal [DecidableEq ι] {S : WordIET α ι}
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    (heq : S.width (S.top.getLast htop) = S.width (S.bot.getLast hbot)) :
    S.step =
      { S with
        top := letI : BEq ι := instBEqOfDecidableEq
          S.top.dropLast.replace (S.bot.getLast hbot) (S.top.getLast htop)
        bot := S.bot.dropLast
        word := Function.update S.word (S.top.getLast htop)
          (S.word (S.top.getLast htop) ++ S.word (S.bot.getLast hbot)) } := by
  cases S with | mk top bot width word =>
  cases top with
  | nil => exact absurd rfl htop
  | cons a as =>
    cases bot with
    | nil => exact absurd rfl hbot
    | cons b bs =>
      have h1 : ¬ width ((a :: as).getLast htop) < width ((b :: bs).getLast hbot) := by
        dsimp at heq; omega
      have h2 : ¬ width ((b :: bs).getLast hbot) < width ((a :: as).getLast htop) := by
        dsimp at heq; omega
      simp only [step]; simp [hxy, h1, h2]

private theorem totalWidth_eq_top_dropLast_add (S : WordIET α ι) (htop : S.top ≠ []) :
    S.totalWidth = (S.top.dropLast.map S.width).sum + S.width (S.top.getLast htop) := by
  unfold totalWidth
  conv_lhs => rw [← List.dropLast_append_getLast htop]
  rw [List.map_append, List.sum_append, List.map_singleton, List.sum_singleton]

private theorem totalWidth_eq_bot_dropLast_add {S : WordIET α ι} (hS : S.WellFormed)
    (hbot : S.bot ≠ []) :
    S.totalWidth = (S.bot.dropLast.map S.width).sum + S.width (S.bot.getLast hbot) := by
  rw [← totalWidth_flip hS]
  exact totalWidth_eq_top_dropLast_add S.flip hbot

private theorem bot_ne_nil {S : WordIET α ι} (hS : S.WellFormed) (htop : S.top ≠ []) :
    S.bot ≠ [] := fun hb =>
  htop (List.eq_nil_of_length_eq_zero (by rw [hS.2.2.1.length_eq, hb]; rfl))

/-- The active prefix `{ j : Fin n | j.val < m }` of rows retained at stage `m`. -/
abbrev activePrefix (n m : ℕ) : Set (Fin n) :=
  { j : Fin n | j.val < m }

/-- The induction invariant: `S` is a well-formed `WordIET` on `m = S.totalWidth ≤ n` rows
whose piecewise translation equals `firstReturn π (activePrefix n m)` and whose per-row word
equals `returnWord π L (activePrefix n m)` on every active row. -/
structure Represents [DecidableEq ι] {n : ℕ}
    (π : Equiv.Perm (Fin n)) (L : Fin n → α) (S : WordIET α ι) : Prop where
  wf : S.WellFormed
  width_le : S.totalWidth ≤ n
  eval_eq : ∀ (i : Fin n) (hi : i.val < S.totalWidth),
    S.eval i.val = (firstReturn π (activePrefix n S.totalWidth) ⟨i, hi⟩).val.val
  wordAt_eq : ∀ (i : Fin n) (hi : i.val < S.totalWidth),
    S.wordAt i.val = returnWord π L (activePrefix n S.totalWidth) i hi

/-- Base case: `ofColumn L` represents `(lf L, L)` on all `n` rows. -/
theorem ofColumn_represents {n : ℕ} [LinearOrder α] (L : Fin n → α) :
    (ofColumn L).Represents (lf L) L := by
  have htw : (ofColumn L).totalWidth = n := ofColumn_totalWidth L
  have htime : ∀ (i : Fin n) (hi : i.val < (ofColumn L).totalWidth),
      firstReturnTime (lf L) (activePrefix n (ofColumn L).totalWidth) i hi = 1 := fun i hi =>
    firstReturnTime_eq_of_spec (lf L) _ hi Nat.zero_lt_one (by simp [activePrefix, htw])
      (fun _ h0 h1 => by omega)
  refine ⟨ofColumn_wellFormed L, le_of_eq htw, fun i hi => ?_, fun i hi => ?_⟩
  · rw [ofColumn_eval_eq_lf]; simp [firstReturn, htime i hi]
  · rw [ofColumn_wordAt]; simp [returnWord, htime i hi]

/-- One elimination step preserves well-formedness. -/
theorem step_wellFormed [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed) :
    S.step.WellFormed := by
  by_cases htop : S.top = []
  · rwa [step_of_top_nil htop]
  have hbot : S.bot ≠ [] := bot_ne_nil hS htop
  have ⟨htop_eq, hT_nd, hx_notT⟩ := nodup_split_tail hS.1 htop
  have ⟨hbot_eq, hB_nd, hy_notB⟩ := nodup_split_tail hS.2.1 hbot
  set x := S.top.getLast htop
  set y := S.bot.getLast hbot
  have hx_mem : x ∈ S.top := List.getLast_mem htop
  have hy_mem : y ∈ S.bot := List.getLast_mem hbot
  by_cases hxy : x = y
  · rw [step_of_selfClose htop hbot hxy]
    have hperm_TB : S.top.dropLast.Perm S.bot.dropLast :=
      (List.perm_append_right_iff [x]).mp (by rw [← htop_eq, hxy, ← hbot_eq]; exact hS.2.2.1)
    exact ⟨hT_nd, hB_nd, hperm_TB, fun a ha => hS.2.2.2 a (htop_eq ▸ List.mem_append_left [x] ha)⟩
  · rcases lt_trichotomy (S.width x) (S.width y) with hlt | heq_w | hgt
    · rw [step_of_botWins htop hbot hxy hlt]
      have hy_in_T : y ∈ S.top.dropLast :=
        mem_dropLast_of_ne htop (hS.2.2.1.mem_iff.mpr hy_mem) (Ne.symm hxy)
      obtain ⟨t₁, t₂, hT_split, _, _, hy_not1, _, _⟩ := nodup_split_mem hT_nd hy_in_T
      have ⟨hnd_new, hperm_new⟩ :=
        nodup_perm_insertAfter (hT_split ▸ hT_nd) hy_not1 (hT_split ▸ hx_notT)
      rw [← hT_split] at hnd_new hperm_new
      have hperm_top : (insertAfter S.top.dropLast y x).Perm S.top := by
        conv_rhs => rw [htop_eq]
        exact hperm_new
      refine ⟨hnd_new, hS.2.1, hperm_top.trans hS.2.2.1, fun a ha => ?_⟩
      dsimp only
      by_cases hay : a = y
      · subst hay; rw [Function.update_self]; exact Nat.sub_pos_of_lt hlt
      · rw [Function.update_of_ne hay]; exact hS.2.2.2 a (hperm_top.mem_iff.mp ha)
    · rw [step_of_equal htop hbot hxy heq_w]
      have hy_in_T : y ∈ S.top.dropLast :=
        mem_dropLast_of_ne htop (hS.2.2.1.mem_iff.mpr hy_mem) (Ne.symm hxy)
      obtain ⟨t₁, t₂, hT_split, h1, h2, hy_not1, _, hdisj⟩ := nodup_split_mem hT_nd hy_in_T
      have hx_not1 : x ∉ t₁ := fun hm => hx_notT (hT_split ▸ List.mem_append_left _ hm)
      have hx_not2 : x ∉ t₂ := fun hm =>
        hx_notT (hT_split ▸ List.mem_append_right _ (List.mem_cons_of_mem _ hm))
      have hrep_eq : (letI : BEq ι := instBEqOfDecidableEq; S.top.dropLast.replace y x) =
          t₁ ++ x :: t₂ := by
        rw [hT_split]; exact replace_middle hy_not1
      have hnd_rep : (t₁ ++ x :: t₂).Nodup := by
        refine List.nodup_append.mpr ⟨h1, List.nodup_cons.mpr ⟨hx_not2, h2⟩, fun z hz1 z' hz2 hEq => ?_⟩
        subst hEq; rcases List.mem_cons.mp hz2 with rfl | hz2'
        · exact hx_not1 hz1
        · exact hdisj z hz1 hz2'
      have hperm_rep : (t₁ ++ x :: t₂).Perm S.bot.dropLast := by
        have hmid2 := (nodup_perm_insertAfter (hT_split ▸ hT_nd) hy_not1 (hT_split ▸ hx_notT)).2
        rw [insertAfter_middle hy_not1] at hmid2
        have h1' : (y :: (t₁ ++ x :: t₂)).Perm S.top := by
          rw [htop_eq, hT_split]; exact List.perm_middle.symm.trans hmid2
        have hb : S.bot.Perm (y :: S.bot.dropLast) := by
          conv_lhs => rw [hbot_eq]
          exact List.perm_append_singleton y S.bot.dropLast
        exact (List.perm_cons y).mp ((h1'.trans hS.2.2.1).trans hb)
      refine ⟨hrep_eq ▸ hnd_rep, hB_nd, hrep_eq ▸ hperm_rep, fun a ha => ?_⟩
      exact hS.2.2.2 a (hS.2.2.1.mem_iff.mpr
        (hbot_eq ▸ List.mem_append_left [y] ((hrep_eq ▸ hperm_rep).mem_iff.mp ha)))
    · rw [step_of_topWins htop hbot hxy hgt]
      have hx_in_B : x ∈ S.bot.dropLast :=
        mem_dropLast_of_ne hbot (hS.2.2.1.mem_iff.mp hx_mem) hxy
      obtain ⟨b₁, b₂, hB_split, _, _, hx_not1, _, _⟩ := nodup_split_mem hB_nd hx_in_B
      have ⟨hnd_new, hperm_new⟩ :=
        nodup_perm_insertAfter (hB_split ▸ hB_nd) hx_not1 (hB_split ▸ hy_notB)
      rw [← hB_split] at hnd_new hperm_new
      have hperm_bot : (insertAfter S.bot.dropLast x y).Perm S.bot := by
        conv_rhs => rw [hbot_eq]
        exact hperm_new
      refine ⟨hS.1, hnd_new, hS.2.2.1.trans hperm_bot.symm, fun a ha => ?_⟩
      dsimp only
      by_cases hax : a = x
      · subst hax; rw [Function.update_self]; exact Nat.sub_pos_of_lt hgt
      · rw [Function.update_of_ne hax]; exact hS.2.2.2 a ha

/-- One elimination step preserves positivity of every active piece's word length. -/
theorem step_word_pos [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (hw : ∀ a ∈ S.top, 0 < (S.word a).length) :
    ∀ a ∈ S.step.top, 0 < (S.step.word a).length := by
  by_cases htop : S.top = []
  · rwa [step_of_top_nil htop]
  have hbot : S.bot ≠ [] := bot_ne_nil hS htop
  have hwf' := step_wellFormed hS
  have ⟨htop_eq, _, _⟩ := nodup_split_tail hS.1 htop
  have ⟨hbot_eq, _, _⟩ := nodup_split_tail hS.2.1 hbot
  set x := S.top.getLast htop
  set y := S.bot.getLast hbot
  have hx_pos : 0 < (S.word x).length := hw x (List.getLast_mem htop)
  by_cases hxy : x = y
  · rw [step_of_selfClose htop hbot hxy]
    exact fun a ha => hw a (htop_eq ▸ List.mem_append_left [x] ha)
  · rcases lt_trichotomy (S.width x) (S.width y) with hlt | heq_w | hgt
    · rw [step_of_botWins htop hbot hxy hlt] at hwf' ⊢
      intro a ha; dsimp only
      by_cases hax : a = x
      · subst hax; rw [Function.update_self, List.length_append]; exact Nat.add_pos_left hx_pos _
      · rw [Function.update_of_ne hax]
        exact hw a (hS.2.2.1.mem_iff.mpr (hwf'.2.2.1.mem_iff.mp ha))
    · rw [step_of_equal htop hbot hxy heq_w] at hwf' ⊢
      intro a ha; dsimp only
      by_cases hax : a = x
      · subst hax; rw [Function.update_self, List.length_append]; exact Nat.add_pos_left hx_pos _
      · rw [Function.update_of_ne hax]
        exact hw a (hS.2.2.1.mem_iff.mpr (hbot_eq ▸ List.mem_append_left [y] (hwf'.2.2.1.mem_iff.mp ha)))
    · rw [step_of_topWins htop hbot hxy hgt]
      intro a ha; dsimp only
      by_cases hay : a = y
      · subst hay; rw [Function.update_self, List.length_append]; exact Nat.add_pos_left hx_pos _
      · rw [Function.update_of_ne hay]; exact hw a ha

/-- Exact width drop: for any non-empty well-formed `S`, one step removes
`min (width x) (width y)` rows, strictly decreasing `totalWidth`. -/
theorem step_totalWidth [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ []) :
    S.step.totalWidth = S.totalWidth - min (S.width (S.top.getLast htop))
      (S.width (S.bot.getLast hbot)) ∧
    S.step.totalWidth < S.totalWidth := by
  have ⟨htop_eq, hT_nd, hx_notT⟩ := nodup_split_tail hS.1 htop
  have htw_top := totalWidth_eq_top_dropLast_add S htop
  have htw_bot := totalWidth_eq_bot_dropLast_add hS hbot
  set x := S.top.getLast htop
  set y := S.bot.getLast hbot
  have hx_pos : 0 < S.width x := hS.2.2.2 x (List.getLast_mem htop)
  have hy_pos : 0 < S.width y := hS.2.2.2 y (hS.2.2.1.mem_iff.mpr (List.getLast_mem hbot))
  have hdrop : S.step.totalWidth = S.totalWidth - min (S.width x) (S.width y) := by
    by_cases hxy : x = y
    · rw [step_of_selfClose htop hbot hxy]
      change (S.top.dropLast.map S.width).sum = _
      rw [hxy, min_self, htw_top, hxy]; omega
    · rcases lt_trichotomy (S.width x) (S.width y) with hlt | heq_w | hgt
      · rw [step_of_botWins htop hbot hxy hlt]
        have hy_in_T : y ∈ S.top.dropLast :=
          mem_dropLast_of_ne htop (hS.2.2.1.mem_iff.mpr (List.getLast_mem hbot)) (Ne.symm hxy)
        obtain ⟨t₁, t₂, hT_split, _, _, hy_not1, hy_not2, _⟩ := nodup_split_mem hT_nd hy_in_T
        change ((insertAfter S.top.dropLast y x).map
          (Function.update S.width y (S.width y - S.width x))).sum = _
        rw [hT_split, insertAfter_middle hy_not1]
        simp only [List.map_append, List.map_cons, List.sum_append, List.sum_cons,
          map_update_of_notMem hy_not1, map_update_of_notMem hy_not2,
          Function.update_self, Function.update_of_ne hxy]
        rw [htw_top, hT_split]
        simp only [List.map_append, List.map_cons, List.sum_append, List.sum_cons]
        rw [Nat.min_eq_left hlt.le]; omega
      · have hwf' := step_wellFormed hS
        rw [step_of_equal htop hbot hxy heq_w] at hwf' ⊢
        have hflip : ((letI : BEq ι := instBEqOfDecidableEq
            S.top.dropLast.replace y x).map S.width).sum = (S.bot.dropLast.map S.width).sum :=
          (hwf'.2.2.1.map S.width).sum_eq
        change ((letI : BEq ι := instBEqOfDecidableEq
          S.top.dropLast.replace y x).map S.width).sum = _
        rw [hflip, htw_bot, heq_w, min_self]; omega
      · rw [step_of_topWins htop hbot hxy hgt]
        change (S.top.map (Function.update S.width x (S.width x - S.width y))).sum = _
        conv_lhs => rw [htop_eq]
        simp only [List.map_append, List.map_singleton, List.sum_append, List.sum_singleton,
          map_update_of_notMem hx_notT, Function.update_self]
        rw [htw_top, Nat.min_eq_right hgt.le]; omega
  refine ⟨hdrop, ?_⟩
  have : 0 < min (S.width x) (S.width y) := lt_min hx_pos hy_pos
  omega

/-- Shared conclusion for an unchanged piece `a` whose image stays inside `[0, S.step.totalWidth)`. -/
private theorem unchanged_step_spec [DecidableEq ι] {S : WordIET α ι} {k off : ℕ} {a : ι}
    (hloc : locate S.width S.top k = some (a, off))
    (hloc' : locate S.step.width S.step.top k = some (a, off))
    (hstart : startOf S.step.bot S.step.width a = startOf S.bot S.width a)
    (hwd : S.step.word a = S.word a)
    (hlt : startOf S.bot S.width a + off < S.step.totalWidth) :
    (S.eval k < S.step.totalWidth → S.step.eval k = S.eval k ∧ S.step.wordAt k = S.wordAt k) ∧
    (S.step.totalWidth ≤ S.eval k →
      S.eval (S.eval k) < S.step.totalWidth ∧
      S.step.eval k = S.eval (S.eval k) ∧
      S.step.wordAt k = S.wordAt (S.eval k) ++ S.wordAt k) := by
  have hev : S.eval k = startOf S.bot S.width a + off := by simp [eval, hloc]
  have hev' : S.step.eval k = startOf S.bot S.width a + off := by simp [eval, hloc', hstart]
  have hw1 : S.wordAt k = S.word a := by simp [wordAt, hloc]
  have hw2 : S.step.wordAt k = S.word a := by simp [wordAt, hloc', hwd]
  exact ⟨fun _ => ⟨hev'.trans hev.symm, hw2.trans hw1.symm⟩, fun hge => by omega⟩

/-- Purely combinatorial step specification (Case 1: `x = y`, self-closing). -/
private theorem step_spec_selfClose [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ []) (hxy : S.top.getLast htop = S.bot.getLast hbot)
    {k : ℕ} (hk : k < S.step.totalWidth) :
    S.eval k < S.step.totalWidth ∧ S.step.eval k = S.eval k ∧ S.step.wordAt k = S.wordAt k := by
  have ⟨htop_eq, hT_nd, _⟩ := nodup_split_tail hS.1 htop
  have ⟨hbot_eq, hB_nd, _⟩ := nodup_split_tail hS.2.1 hbot
  have hstep_eq := step_of_selfClose htop hbot hxy
  have hwf' := step_wellFormed hS
  have hT_sum : (S.top.dropLast.map S.width).sum = S.step.totalWidth := by rw [hstep_eq]; rfl
  have hB_sum : (S.bot.dropLast.map S.width).sum = S.step.totalWidth := by
    rw [← totalWidth_flip hwf', hstep_eq]; rfl
  have hloc_top : locate S.width S.top k = locate S.width S.top.dropLast k := by
    conv_lhs => rw [htop_eq]
    exact locate_append_left S.width _ _ (by rw [hT_sum]; exact hk)
  cases hloc : locate S.width S.top.dropLast k with
  | none => exact absurd hk (not_lt.mpr (hT_sum ▸ (locate_eq_none_iff _ _ _).mp hloc))
  | some p =>
    obtain ⟨a, off⟩ := p
    obtain ⟨ha_T, hoff, _⟩ := (locate_eq_some_iff S.width hT_nd k a off).mp hloc
    rw [hstep_eq] at hwf'
    have ha_B : a ∈ S.bot.dropLast := hwf'.2.2.1.mem_iff.mp ha_T
    have hstart_eq : startOf S.bot S.width a = startOf S.bot.dropLast S.width a := by
      conv_lhs => rw [hbot_eq]
      exact startOf_append_of_mem S.width ha_B
    have hle := startOf_add_width_le S.width hB_nd ha_B
    have hev : S.eval k = startOf S.bot.dropLast S.width a + off := by
      simp [eval, hloc_top, hloc, hstart_eq]
    have hev' : S.step.eval k = startOf S.bot.dropLast S.width a + off := by
      simp [eval, hstep_eq, hloc]
    exact ⟨by omega, by rw [hev, hev'], by simp [wordAt, hloc_top, hstep_eq, hloc]⟩

/-- Purely combinatorial step specification (Case 2: `x ≠ y`, `aw < bw`, bottom wins). -/
private theorem step_spec_botWins [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    (hlt : S.width (S.top.getLast htop) < S.width (S.bot.getLast hbot))
    {k : ℕ} (hk : k < S.step.totalWidth) :
    (S.eval k < S.step.totalWidth → S.step.eval k = S.eval k ∧ S.step.wordAt k = S.wordAt k) ∧
    (S.step.totalWidth ≤ S.eval k →
      S.eval (S.eval k) < S.step.totalWidth ∧
      S.step.eval k = S.eval (S.eval k) ∧
      S.step.wordAt k = S.wordAt (S.eval k) ++ S.wordAt k) := by
  have ⟨htop_eq, hT_nd, hx_notT⟩ := nodup_split_tail hS.1 htop
  have ⟨hbot_eq, hB_nd, hy_notB⟩ := nodup_split_tail hS.2.1 hbot
  have htw_top := totalWidth_eq_top_dropLast_add S htop
  have htw_bot := totalWidth_eq_bot_dropLast_add hS hbot
  have hstep_eq := step_of_botWins htop hbot hxy hlt
  have hdrop := (step_totalWidth hS htop hbot).1
  set x := S.top.getLast htop
  set y := S.bot.getLast hbot
  set aw := S.width x
  set bw := S.width y
  have hm' : S.step.totalWidth = S.totalWidth - aw := by rw [hdrop, Nat.min_eq_left hlt.le]
  have hT_sum : (S.top.dropLast.map S.width).sum = S.step.totalWidth := by omega
  have hB_sum : (S.bot.dropLast.map S.width).sum = S.totalWidth - bw := by omega
  have hy_in_T : y ∈ S.top.dropLast :=
    mem_dropLast_of_ne htop (hS.2.2.1.mem_iff.mpr (List.getLast_mem hbot)) (Ne.symm hxy)
  obtain ⟨t₁, t₂, hT_split, ht₁_nd, ht₂_nd, hy_not1, hy_not2, _⟩ := nodup_split_mem hT_nd hy_in_T
  have hx_not1 : x ∉ t₁ := fun hm => hx_notT (hT_split ▸ List.mem_append_left _ hm)
  have hx_not2 : x ∉ t₂ := fun hm =>
    hx_notT (hT_split ▸ List.mem_append_right _ (List.mem_cons_of_mem _ hm))
  have hx_in_B : x ∈ S.bot.dropLast :=
    mem_dropLast_of_ne hbot (hS.2.2.1.mem_iff.mp (List.getLast_mem htop)) hxy
  let w' := Function.update S.width y (bw - aw)
  have htop'_eq : S.step.top = t₁ ++ y :: x :: t₂ := by
    rw [hstep_eq]; dsimp only; rw [hT_split, insertAfter_middle hy_not1]
  have hbot'_eq : S.step.bot = S.bot := by rw [hstep_eq]
  have hw'_eq : S.step.width = w' := by rw [hstep_eq]
  have hword'_eq : S.step.word = Function.update S.word x (S.word x ++ S.word y) := by rw [hstep_eq]
  have hstart_B : ∀ a ∈ S.bot.dropLast, startOf S.bot w' a = startOf S.bot S.width a := by
    intro a ha
    conv_lhs => rw [hbot_eq]
    conv_rhs => rw [hbot_eq]
    rw [startOf_append_of_mem w' ha, startOf_append_of_mem S.width ha,
      startOf_update_of_notMem hy_notB]
  have hstart_y : startOf S.bot S.width y = S.totalWidth - bw := by
    rw [startOf_getLast_eq S.width hS.2.1 hbot, hB_sum]
  have hstart_y' : startOf S.bot w' y = S.totalWidth - bw := by
    rw [startOf_getLast_eq w' hS.2.1 hbot, map_update_of_notMem hy_notB, hB_sum]
  set s₁ := (t₁.map S.width).sum
  have hloc_top : locate S.width S.top k = locate S.width (t₁ ++ y :: t₂) k := by
    conv_lhs => rw [htop_eq]
    rw [locate_append_left S.width _ _ (by rw [hT_sum]; exact hk), hT_split]
  by_cases hk1 : k < s₁
  · have hloc1 : locate S.width S.top k = locate S.width t₁ k := by
      rw [hloc_top]; exact locate_append_left S.width _ _ hk1
    have hloc1' : locate w' S.step.top k = locate S.width t₁ k := by
      rw [htop'_eq, locate_append_left w' _ _ (by rw [map_update_of_notMem hy_not1]; exact hk1),
        locate_update_of_notMem hy_not1]
    cases hl : locate S.width t₁ k with
    | none => exact absurd hk1 (not_lt.mpr ((locate_eq_none_iff _ _ _).mp hl))
    | some p =>
      obtain ⟨a, off⟩ := p
      obtain ⟨ha1, hoff, _⟩ := (locate_eq_some_iff S.width ht₁_nd k a off).mp hl
      have ha_B : a ∈ S.bot.dropLast := mem_dropLast_of_ne hbot
        (hS.2.2.1.mem_iff.mp (htop_eq ▸ List.mem_append_left [x] (hT_split ▸ List.mem_append_left _ ha1)))
        (fun hEq => by subst hEq; exact hy_not1 ha1)
      have hle_B := startOf_add_width_le S.width hB_nd ha_B
      rw [← startOf_append_of_mem S.width (l₂ := [y]) ha_B, ← hbot_eq] at hle_B
      exact unchanged_step_spec (hloc1.trans hl) (hw'_eq ▸ hloc1'.trans hl)
        (by rw [hbot'_eq, hw'_eq, hstart_B a ha_B])
        (by rw [hword'_eq, Function.update_of_ne (show a ≠ x from fun hEq => hx_not1 (hEq ▸ ha1))])
        (by omega)
  · have hk1_ge : s₁ ≤ k := not_lt.mp hk1
    by_cases hk2 : k < s₁ + (bw - aw)
    · have hloc2 : locate S.width S.top k = some (y, k - s₁) := by
        rw [hloc_top, locate_append_right S.width _ _ hk1_ge]
        exact locate_cons_lt S.width _ _ (by omega)
      have hloc2' : locate w' S.step.top k = some (y, k - s₁) := by
        rw [htop'_eq, locate_append_right w' _ _ (by rw [map_update_of_notMem hy_not1]; exact hk1_ge),
          map_update_of_notMem hy_not1]
        exact locate_cons_lt w' _ _ (by simp [w']; omega)
      exact unchanged_step_spec hloc2 (hw'_eq ▸ hloc2')
        (by rw [hbot'_eq, hw'_eq, hstart_y', hstart_y])
        (by rw [hword'_eq, Function.update_of_ne (Ne.symm hxy)])
        (by rw [hstart_y]; omega)
    · by_cases hk3 : k < s₁ + bw
      · set off' := k - (s₁ + (bw - aw))
        have hoff'_lt : off' < aw := by omega
        have hloc3 : locate S.width S.top k = some (y, k - s₁) := by
          rw [hloc_top, locate_append_right S.width _ _ hk1_ge]
          exact locate_cons_lt S.width _ _ (by omega)
        have hloc3' : locate w' S.step.top k = some (x, off') := by
          have hw'y : w' y = bw - aw := by simp [w']
          have hw'x : w' x = aw := by simp [w', Function.update_of_ne hxy, aw]
          rw [htop'_eq, locate_append_right w' _ _ (by rw [map_update_of_notMem hy_not1]; exact hk1_ge),
            map_update_of_notMem hy_not1, locate_cons_ge w' _ _ (by rw [hw'y]; omega),
            show k - s₁ - w' y = off' by rw [hw'y]; omega]
          exact locate_cons_lt w' _ _ (by rw [hw'x]; exact hoff'_lt)
        have hev1 : S.eval k = S.step.totalWidth + off' := by
          simp only [eval, hloc3, hstart_y]; omega
        have hloc_ev : locate S.width S.top (S.eval k) = some (x, off') := by
          rw [hev1]; conv_lhs => rw [htop_eq]
          rw [locate_append_right S.width _ _ (by rw [hT_sum]; omega), hT_sum,
            Nat.add_sub_cancel_left]
          exact locate_cons_lt S.width _ _ hoff'_lt
        have hev2 := eval_of_locate S hloc_ev
        have hev' : S.step.eval k = startOf S.bot S.width x + off' := by
          simp [eval, hw'_eq, hbot'_eq, hloc3', hstart_B x hx_in_B]
        have hle_x := startOf_add_width_le S.width hB_nd hx_in_B
        rw [← startOf_append_of_mem S.width (l₂ := [y]) hx_in_B, ← hbot_eq] at hle_x
        exact ⟨fun _ => by omega,
          fun _ => ⟨by omega, hev'.trans hev2.symm, by
            simp [wordAt, hw'_eq, hword'_eq, hloc3', hloc3, hloc_ev]⟩⟩
      · have hw'y : w' y = bw - aw := by simp [w']
        have hw'x : w' x = aw := by simp [w', Function.update_of_ne hxy, aw]
        have hloc4 : locate S.width S.top k = locate S.width t₂ (k - (s₁ + bw)) := by
          rw [hloc_top, locate_append_right S.width _ _ hk1_ge,
            locate_cons_ge S.width _ _ (by omega)]
          congr 1; omega
        have hloc4' : locate w' S.step.top k = locate S.width t₂ (k - (s₁ + bw)) := by
          rw [htop'_eq, locate_append_right w' _ _ (by rw [map_update_of_notMem hy_not1]; exact hk1_ge),
            map_update_of_notMem hy_not1,
            locate_cons_ge w' _ _ (by rw [hw'y]; omega),
            locate_cons_ge w' _ _ (by rw [hw'y, hw'x]; omega),
            locate_update_of_notMem hy_not2]
          congr 1; rw [hw'y, hw'x]; omega
        cases hl : locate S.width t₂ (k - (s₁ + bw)) with
        | none =>
          have hge := (locate_eq_none_iff _ _ _).mp hl
          rw [hT_split, List.map_append, List.map_cons, List.sum_append, List.sum_cons] at hT_sum
          omega
        | some p =>
          obtain ⟨a, off⟩ := p
          obtain ⟨ha2, hoff, _⟩ := (locate_eq_some_iff S.width ht₂_nd _ a off).mp hl
          have ha_B : a ∈ S.bot.dropLast := mem_dropLast_of_ne hbot
            (hS.2.2.1.mem_iff.mp (htop_eq ▸ List.mem_append_left [x]
              (hT_split ▸ List.mem_append_right _ (List.mem_cons_of_mem _ ha2))))
            (fun hEq => by subst hEq; exact hy_not2 ha2)
          have hle_B := startOf_add_width_le S.width hB_nd ha_B
          rw [← startOf_append_of_mem S.width (l₂ := [y]) ha_B, ← hbot_eq] at hle_B
          exact unchanged_step_spec (hloc4.trans hl) (hw'_eq ▸ hloc4'.trans hl)
            (by rw [hbot'_eq, hw'_eq, hstart_B a ha_B])
            (by rw [hword'_eq, Function.update_of_ne (show a ≠ x from fun hEq => hx_not2 (hEq ▸ ha2))])
            (by omega)

/-- Purely combinatorial step specification (Case 3: `x ≠ y`, `bw < aw`, top wins). -/
private theorem step_spec_topWins [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    (hgt : S.width (S.bot.getLast hbot) < S.width (S.top.getLast htop))
    {k : ℕ} (hk : k < S.step.totalWidth) :
    (S.eval k < S.step.totalWidth → S.step.eval k = S.eval k ∧ S.step.wordAt k = S.wordAt k) ∧
    (S.step.totalWidth ≤ S.eval k →
      S.eval (S.eval k) < S.step.totalWidth ∧
      S.step.eval k = S.eval (S.eval k) ∧
      S.step.wordAt k = S.wordAt (S.eval k) ++ S.wordAt k) := by
  have ⟨htop_eq, hT_nd, hx_notT⟩ := nodup_split_tail hS.1 htop
  have ⟨hbot_eq, hB_nd, hy_notB⟩ := nodup_split_tail hS.2.1 hbot
  have htw_top := totalWidth_eq_top_dropLast_add S htop
  have htw_bot := totalWidth_eq_bot_dropLast_add hS hbot
  have hstep_eq := step_of_topWins htop hbot hxy hgt
  have hdrop := (step_totalWidth hS htop hbot).1
  set x := S.top.getLast htop
  set y := S.bot.getLast hbot
  set aw := S.width x
  set bw := S.width y
  have hm' : S.step.totalWidth = S.totalWidth - bw := by rw [hdrop, Nat.min_eq_right hgt.le]
  have hT_sum : (S.top.dropLast.map S.width).sum = S.totalWidth - aw := by omega
  have hB_sum : (S.bot.dropLast.map S.width).sum = S.step.totalWidth := by omega
  have hx_in_B : x ∈ S.bot.dropLast :=
    mem_dropLast_of_ne hbot (hS.2.2.1.mem_iff.mp (List.getLast_mem htop)) hxy
  obtain ⟨b₁, b₂, hB_split, _, _, hx_not1, hx_not2, hB_disj⟩ := nodup_split_mem hB_nd hx_in_B
  have hy_not1 : y ∉ b₁ := fun hm => hy_notB (hB_split ▸ List.mem_append_left _ hm)
  have hy_not2 : y ∉ b₂ := fun hm =>
    hy_notB (hB_split ▸ List.mem_append_right _ (List.mem_cons_of_mem _ hm))
  let w' := Function.update S.width x (aw - bw)
  have htop'_eq : S.step.top = S.top := by rw [hstep_eq]
  have hbot'_eq : S.step.bot = b₁ ++ x :: y :: b₂ := by
    rw [hstep_eq]; dsimp only; rw [hB_split, insertAfter_middle hx_not1]
  have hw'_eq : S.step.width = w' := by rw [hstep_eq]
  have hword'_eq : S.step.word = Function.update S.word y (S.word x ++ S.word y) := by rw [hstep_eq]
  have hstart_B_eq : ∀ a ∈ S.bot.dropLast, startOf S.step.bot w' a = startOf S.bot S.width a := by
    intro a ha
    rw [hbot'_eq]
    conv_rhs => rw [hbot_eq, startOf_append_of_mem S.width ha, hB_split]
    rw [hB_split] at ha
    rcases List.mem_append.mp ha with ha1 | ha23
    · rw [startOf_append_of_mem w' ha1, startOf_append_of_mem S.width ha1,
        startOf_update_of_notMem hx_not1]
    · rcases List.mem_cons.mp ha23 with rfl | ha2
      · rw [startOf_middle w' hx_not1, map_update_of_notMem hx_not1, startOf_middle S.width hx_not1]
      · have ha_not1 : a ∉ b₁ := fun hm => hB_disj a hm ha2
        have hax : a ≠ x := fun hEq => hx_not2 (hEq ▸ ha2)
        have hay : a ≠ y := fun hEq => hy_not2 (hEq ▸ ha2)
        rw [startOf_append_of_notMem w' ha_not1, map_update_of_notMem hx_not1,
          startOf_cons, ite_eq_right_iff.mpr (fun h => absurd h (Ne.symm hax)),
          startOf_cons, ite_eq_right_iff.mpr (fun h => absurd h (Ne.symm hay)),
          startOf_update_of_notMem hx_not2,
          startOf_append_of_notMem S.width ha_not1, startOf_cons,
          ite_eq_right_iff.mpr (fun h => absurd h (Ne.symm hax))]
        have hw'x : w' x = aw - bw := by simp [w']
        have hw'y : w' y = bw := by simp [w', Function.update_of_ne (Ne.symm hxy), bw]
        rw [hw'x, hw'y]; omega
  by_cases hkT : k < S.totalWidth - aw
  · have hlocT : locate S.width S.top k = locate S.width S.top.dropLast k := by
      conv_lhs => rw [htop_eq]
      exact locate_append_left S.width _ _ (by rw [hT_sum]; exact hkT)
    have hlocT' : locate w' S.step.top k = locate S.width S.top.dropLast k := by
      rw [htop'_eq]; conv_lhs => rw [htop_eq]
      rw [locate_append_left w' _ _ (by rw [map_update_of_notMem hx_notT, hT_sum]; exact hkT),
        locate_update_of_notMem hx_notT]
    cases hl : locate S.width S.top.dropLast k with
    | none => exact absurd hkT (not_lt.mpr (hT_sum ▸ (locate_eq_none_iff _ _ _).mp hl))
    | some p =>
      obtain ⟨a, off⟩ := p
      obtain ⟨haT, hoff, _⟩ := (locate_eq_some_iff S.width hT_nd k a off).mp hl
      by_cases hay : a = y
      · subst hay
        have hstart_y : startOf S.bot S.width y = S.step.totalWidth := by
          rw [startOf_getLast_eq S.width hS.2.1 hbot, hB_sum]
        have hev1 : S.eval k = S.step.totalWidth + off := by simp [eval, hlocT, hl, hstart_y]
        have hloc_ev : locate S.width S.top (S.eval k) = some (x, aw - bw + off) := by
          rw [hev1]; conv_lhs => rw [htop_eq]
          rw [locate_append_right S.width _ _ (by rw [hT_sum]; omega), hT_sum,
            show S.step.totalWidth + off - (S.totalWidth - aw) = aw - bw + off by omega]
          exact locate_cons_lt S.width _ _ (by omega)
        have hev2 := eval_of_locate S hloc_ev
        have hstart_y' : startOf S.step.bot w' y = startOf S.bot S.width x + (aw - bw) := by
          rw [hbot'_eq, startOf_append_of_notMem w' hy_not1, map_update_of_notMem hx_not1]
          have hsx : startOf S.bot S.width x = (b₁.map S.width).sum := by
            conv_lhs => rw [hbot_eq, startOf_append_of_mem S.width hx_in_B, hB_split]
            exact startOf_middle S.width hx_not1
          rw [← hsx, startOf_cons, ite_eq_right_iff.mpr (fun h => absurd h hxy), startOf_cons]
          simp [w']
        have hev' : S.step.eval k = startOf S.bot S.width x + (aw - bw) + off := by
          simp [eval, hw'_eq, hlocT', hl, hstart_y']
        have hle_x := startOf_add_width_le S.width hB_nd hx_in_B
        rw [← startOf_append_of_mem S.width (l₂ := [y]) hx_in_B, ← hbot_eq] at hle_x
        exact ⟨fun _ => by omega,
          fun _ => ⟨by omega, by rw [hev', hev2]; omega, by
            simp [wordAt, hw'_eq, hword'_eq, hlocT', hlocT, hl, hloc_ev]⟩⟩
      · have haB : a ∈ S.bot.dropLast := mem_dropLast_of_ne hbot
          (hS.2.2.1.mem_iff.mp (htop_eq ▸ List.mem_append_left [x] haT)) hay
        have hle_B := startOf_add_width_le S.width hB_nd haB
        rw [← startOf_append_of_mem S.width (l₂ := [y]) haB, ← hbot_eq] at hle_B
        exact unchanged_step_spec (hlocT.trans hl) (hw'_eq ▸ hlocT'.trans hl)
          (hw'_eq ▸ hstart_B_eq a haB) (by rw [hword'_eq, Function.update_of_ne hay]) (by omega)
  · have hkT_ge : S.totalWidth - aw ≤ k := not_lt.mp hkT
    set off := k - (S.totalWidth - aw)
    have hlocX : locate S.width S.top k = some (x, off) := by
      conv_lhs => rw [htop_eq]
      rw [locate_append_right S.width _ _ (by rw [hT_sum]; exact hkT_ge), hT_sum]
      exact locate_cons_lt S.width _ _ (by omega)
    have hlocX' : locate w' S.step.top k = some (x, off) := by
      rw [htop'_eq]; conv_lhs => rw [htop_eq]
      rw [locate_append_right w' _ _ (by rw [map_update_of_notMem hx_notT, hT_sum]; exact hkT_ge),
        map_update_of_notMem hx_notT, hT_sum]
      exact locate_cons_lt w' _ _ (by simp [w']; omega)
    have hle_x := startOf_add_width_le S.width hB_nd hx_in_B
    rw [← startOf_append_of_mem S.width (l₂ := [y]) hx_in_B, ← hbot_eq] at hle_x
    exact unchanged_step_spec hlocX (hw'_eq ▸ hlocX')
      (hw'_eq ▸ hstart_B_eq x hx_in_B) (by rw [hword'_eq, Function.update_of_ne hxy]) (by omega)

/-- Purely combinatorial step specification (Case 4: `x ≠ y`, `aw = bw`, equal). -/
private theorem step_spec_equal [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    (heq_w : S.width (S.top.getLast htop) = S.width (S.bot.getLast hbot))
    {k : ℕ} (hk : k < S.step.totalWidth) :
    (S.eval k < S.step.totalWidth → S.step.eval k = S.eval k ∧ S.step.wordAt k = S.wordAt k) ∧
    (S.step.totalWidth ≤ S.eval k →
      S.eval (S.eval k) < S.step.totalWidth ∧
      S.step.eval k = S.eval (S.eval k) ∧
      S.step.wordAt k = S.wordAt (S.eval k) ++ S.wordAt k) := by
  have ⟨htop_eq, hT_nd, hx_notT⟩ := nodup_split_tail hS.1 htop
  have ⟨hbot_eq, hB_nd, _⟩ := nodup_split_tail hS.2.1 hbot
  have htw_top := totalWidth_eq_top_dropLast_add S htop
  have htw_bot := totalWidth_eq_bot_dropLast_add hS hbot
  have hstep_eq := step_of_equal htop hbot hxy heq_w
  have hdrop := (step_totalWidth hS htop hbot).1
  set x := S.top.getLast htop
  set y := S.bot.getLast hbot
  set aw := S.width x
  set bw := S.width y
  have hm' : S.step.totalWidth = S.totalWidth - aw := by rw [hdrop, heq_w, min_self]
  have hT_sum : (S.top.dropLast.map S.width).sum = S.step.totalWidth := by omega
  have hB_sum : (S.bot.dropLast.map S.width).sum = S.step.totalWidth := by omega
  have hy_in_T : y ∈ S.top.dropLast :=
    mem_dropLast_of_ne htop (hS.2.2.1.mem_iff.mpr (List.getLast_mem hbot)) (Ne.symm hxy)
  obtain ⟨t₁, t₂, hT_split, ht₁_nd, ht₂_nd, hy_not1, hy_not2, _⟩ := nodup_split_mem hT_nd hy_in_T
  have hx_not1 : x ∉ t₁ := fun hm => hx_notT (hT_split ▸ List.mem_append_left _ hm)
  have hx_not2 : x ∉ t₂ := fun hm =>
    hx_notT (hT_split ▸ List.mem_append_right _ (List.mem_cons_of_mem _ hm))
  have hx_in_B : x ∈ S.bot.dropLast :=
    mem_dropLast_of_ne hbot (hS.2.2.1.mem_iff.mp (List.getLast_mem htop)) hxy
  have htop'_eq : S.step.top = t₁ ++ x :: t₂ := by
    rw [hstep_eq]; dsimp only; rw [hT_split]; exact replace_middle hy_not1
  have hbot'_eq : S.step.bot = S.bot.dropLast := by rw [hstep_eq]
  have hw'_eq : S.step.width = S.width := by rw [hstep_eq]
  have hword'_eq : S.step.word = Function.update S.word x (S.word x ++ S.word y) := by rw [hstep_eq]
  set s₁ := (t₁.map S.width).sum
  have hloc_top : locate S.width S.top k = locate S.width (t₁ ++ y :: t₂) k := by
    conv_lhs => rw [htop_eq]
    rw [locate_append_left S.width _ _ (by rw [hT_sum]; exact hk), hT_split]
  by_cases hk1 : k < s₁
  · have hloc1 : locate S.width S.top k = locate S.width t₁ k := by
      rw [hloc_top]; exact locate_append_left S.width _ _ hk1
    have hloc1' : locate S.width S.step.top k = locate S.width t₁ k := by
      rw [htop'_eq]; exact locate_append_left S.width _ _ hk1
    cases hl : locate S.width t₁ k with
    | none => exact absurd hk1 (not_lt.mpr ((locate_eq_none_iff _ _ _).mp hl))
    | some p =>
      obtain ⟨a, off⟩ := p
      obtain ⟨ha1, hoff, _⟩ := (locate_eq_some_iff S.width ht₁_nd k a off).mp hl
      have haB : a ∈ S.bot.dropLast := mem_dropLast_of_ne hbot
        (hS.2.2.1.mem_iff.mp (htop_eq ▸ List.mem_append_left [x] (hT_split ▸ List.mem_append_left _ ha1)))
        (fun hEq => by subst hEq; exact hy_not1 ha1)
      have hstart_eq : startOf S.bot S.width a = startOf S.bot.dropLast S.width a := by
        conv_lhs => rw [hbot_eq]
        exact startOf_append_of_mem S.width haB
      have hle_B := startOf_add_width_le S.width hB_nd haB
      exact unchanged_step_spec (hloc1.trans hl) (hw'_eq ▸ hloc1'.trans hl)
        (by rw [hbot'_eq, hw'_eq, hstart_eq])
        (by rw [hword'_eq, Function.update_of_ne (show a ≠ x from fun hEq => hx_not1 (hEq ▸ ha1))])
        (by rw [hstart_eq]; omega)
  · have hk1_ge : s₁ ≤ k := not_lt.mp hk1
    by_cases hk2 : k < s₁ + bw
    · set off := k - s₁
      have hoff_lt : off < aw := by omega
      have hloc2 : locate S.width S.top k = some (y, off) := by
        rw [hloc_top, locate_append_right S.width _ _ hk1_ge]
        exact locate_cons_lt S.width _ _ (by omega)
      have hloc2' : locate S.width S.step.top k = some (x, off) := by
        rw [htop'_eq, locate_append_right S.width _ _ hk1_ge]
        exact locate_cons_lt S.width _ _ hoff_lt
      have hstart_y : startOf S.bot S.width y = S.step.totalWidth := by
        rw [startOf_getLast_eq S.width hS.2.1 hbot, hB_sum]
      have hev1 : S.eval k = S.step.totalWidth + off := by simp [eval, hloc2, hstart_y]
      have hloc_ev : locate S.width S.top (S.eval k) = some (x, off) := by
        rw [hev1]; conv_lhs => rw [htop_eq]
        rw [locate_append_right S.width _ _ (by rw [hT_sum]; omega), hT_sum,
          Nat.add_sub_cancel_left]
        exact locate_cons_lt S.width _ _ hoff_lt
      have hstart_x : startOf S.bot S.width x = startOf S.bot.dropLast S.width x := by
        conv_lhs => rw [hbot_eq]
        exact startOf_append_of_mem S.width hx_in_B
      have hev2 : S.eval (S.eval k) = startOf S.bot.dropLast S.width x + off := by
        rw [eval_of_locate S hloc_ev, hstart_x]
      have hev' : S.step.eval k = startOf S.bot.dropLast S.width x + off := by
        simp [eval, hw'_eq, hbot'_eq, hloc2']
      have hle_x := startOf_add_width_le S.width hB_nd hx_in_B
      exact ⟨fun _ => by omega,
        fun _ => ⟨by omega, hev'.trans hev2.symm, by
          simp [wordAt, hw'_eq, hword'_eq, hloc2', hloc2, hloc_ev]⟩⟩
    · have hloc3 : locate S.width S.top k = locate S.width t₂ (k - (s₁ + bw)) := by
        rw [hloc_top, locate_append_right S.width _ _ hk1_ge,
          locate_cons_ge S.width _ _ (by omega)]
        congr 1; omega
      have hloc3' : locate S.width S.step.top k = locate S.width t₂ (k - (s₁ + bw)) := by
        rw [htop'_eq, locate_append_right S.width _ _ hk1_ge,
          locate_cons_ge S.width _ _ (by omega)]
        congr 1; omega
      cases hl : locate S.width t₂ (k - (s₁ + bw)) with
      | none =>
        have hge := (locate_eq_none_iff _ _ _).mp hl
        rw [hT_split, List.map_append, List.map_cons, List.sum_append, List.sum_cons] at hT_sum
        omega
      | some p =>
        obtain ⟨a, off⟩ := p
        obtain ⟨ha2, hoff, _⟩ := (locate_eq_some_iff S.width ht₂_nd _ a off).mp hl
        have haB : a ∈ S.bot.dropLast := mem_dropLast_of_ne hbot
          (hS.2.2.1.mem_iff.mp (htop_eq ▸ List.mem_append_left [x]
            (hT_split ▸ List.mem_append_right _ (List.mem_cons_of_mem _ ha2))))
          (fun hEq => by subst hEq; exact hy_not2 ha2)
        have hstart_eq : startOf S.bot S.width a = startOf S.bot.dropLast S.width a := by
          conv_lhs => rw [hbot_eq]
          exact startOf_append_of_mem S.width haB
        have hle_B := startOf_add_width_le S.width hB_nd haB
        exact unchanged_step_spec (hloc3.trans hl) (hw'_eq ▸ hloc3'.trans hl)
          (by rw [hbot'_eq, hw'_eq, hstart_eq])
          (by rw [hword'_eq, Function.update_of_ne (show a ≠ x from fun hEq => hx_not2 (hEq ▸ ha2))])
          (by rw [hstart_eq]; omega)

/-- Unified purely combinatorial specification of one elimination step on `[0, S.step.totalWidth)`. -/
theorem step_eval_wordAt [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    {k : ℕ} (hk : k < S.step.totalWidth) :
    (S.eval k < S.step.totalWidth → S.step.eval k = S.eval k ∧ S.step.wordAt k = S.wordAt k) ∧
    (S.step.totalWidth ≤ S.eval k →
      S.eval (S.eval k) < S.step.totalWidth ∧
      S.step.eval k = S.eval (S.eval k) ∧
      S.step.wordAt k = S.wordAt (S.eval k) ++ S.wordAt k) := by
  by_cases htop : S.top = []
  · rw [step_of_top_nil htop] at hk
    have h0 : S.totalWidth = 0 := by simp [totalWidth, htop]
    omega
  have hbot : S.bot ≠ [] := bot_ne_nil hS htop
  by_cases hxy : S.top.getLast htop = S.bot.getLast hbot
  · have ⟨hlt, hev, hwd⟩ := step_spec_selfClose hS htop hbot hxy hk
    exact ⟨fun _ => ⟨hev, hwd⟩, fun hge => by omega⟩
  · rcases lt_trichotomy (S.width (S.top.getLast htop)) (S.width (S.bot.getLast hbot)) with
      hlt | heq_w | hgt
    · exact step_spec_botWins hS htop hbot hxy hlt hk
    · exact step_spec_equal hS htop hbot hxy heq_w hk
    · exact step_spec_topWins hS htop hbot hxy hgt hk

/-- Main induction-step theorem: one elimination step preserves the first-return map and the
return word read along every surviving orbit. -/
theorem step_represents [DecidableEq ι] {n : ℕ} {π : Equiv.Perm (Fin n)} {L : Fin n → α}
    {S : WordIET α ι} (h : S.Represents π L) :
    S.step.Represents π L := by
  by_cases htop : S.top = []
  · rwa [step_of_top_nil htop]
  have hbot : S.bot ≠ [] := bot_ne_nil h.wf htop
  have hle_m : S.step.totalWidth ≤ S.totalWidth := (step_totalWidth h.wf htop hbot).2.le
  have hsub : activePrefix n S.step.totalWidth ⊆ activePrefix n S.totalWidth :=
    fun _ hj => lt_of_lt_of_le hj hle_m
  have hboth : ∀ (i : Fin n) (hi : i.val < S.step.totalWidth),
      S.step.eval i.val = (firstReturn π (activePrefix n S.step.totalWidth) ⟨i, hi⟩).val.val ∧
      S.step.wordAt i.val = returnWord π L (activePrefix n S.step.totalWidth) i hi := by
    intro i hi
    have ⟨h1, h2⟩ := step_eval_wordAt h.wf hi
    have hi_m : i.val < S.totalWidth := hsub hi
    have hev_i := h.eval_eq i hi_m
    by_cases hret : S.eval i.val < S.step.totalWidth
    · have hmem : (firstReturn π (activePrefix n S.totalWidth) ⟨i, hi_m⟩).val ∈
          activePrefix n S.step.totalWidth := by
        change (firstReturn π (activePrefix n S.totalWidth) ⟨i, hi_m⟩).val.val < S.step.totalWidth
        omega
      have ht1 := firstReturn_subset_one π L hsub hi hmem
      exact ⟨by rw [(h1 hret).1, hev_i, ← ht1.2.1],
        by rw [(h1 hret).2, h.wordAt_eq i hi_m, ← ht1.2.2]⟩
    · have ⟨hev2_lt, hstep_ev, hstep_wd⟩ := h2 (not_lt.mp hret)
      set y := firstReturn π (activePrefix n S.totalWidth) ⟨i, hi_m⟩
      have hy_not : y.val ∉ activePrefix n S.step.totalWidth := by
        change ¬ y.val.val < S.step.totalWidth; omega
      have hy_ev := h.eval_eq y.val y.2
      have hz_mem : (firstReturn π (activePrefix n S.totalWidth) y).val ∈
          activePrefix n S.step.totalWidth := by
        change (firstReturn π (activePrefix n S.totalWidth) y).val.val < S.step.totalWidth
        rw [← hy_ev, ← hev_i]; exact hev2_lt
      have ht2 := firstReturn_subset_two π L hsub hi hy_not hz_mem
      exact ⟨by rw [hstep_ev, hev_i, hy_ev, ← ht2.2.1],
        by rw [hstep_wd, hev_i, h.wordAt_eq y.val y.2, h.wordAt_eq i hi_m, ← ht2.2.2]⟩
  exact ⟨step_wellFormed h.wf, le_trans hle_m h.width_le,
    fun i hi => (hboth i hi).1, fun i hi => (hboth i hi).2⟩

/-- Purely combinatorial self-closing characterization: when `x = y`, every row `p` in the
removed suffix `[S.step.totalWidth, S.totalWidth)` is fixed by `S.eval` and carries `S.word x`. -/
theorem selfClose_eval_eq [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (heq : S.top.getLast htop = S.bot.getLast hbot)
    {p : ℕ} (hlo : S.step.totalWidth ≤ p) (hhi : p < S.totalWidth) :
    S.eval p = p ∧ S.wordAt p = S.word (S.top.getLast htop) := by
  have ⟨htop_eq, _, _⟩ := nodup_split_tail hS.1 htop
  have htw_top := totalWidth_eq_top_dropLast_add S htop
  have htw_bot := totalWidth_eq_bot_dropLast_add hS hbot
  have hdrop := (step_totalWidth hS htop hbot).1
  set x := S.top.getLast htop
  have hm' : S.step.totalWidth = S.totalWidth - S.width x := by rw [hdrop, ← heq, min_self]
  have hT_sum : (S.top.dropLast.map S.width).sum = S.step.totalWidth := by omega
  have hB_sum : (S.bot.dropLast.map S.width).sum = S.step.totalWidth := by
    rw [← heq] at htw_bot; omega
  have hloc : locate S.width S.top p = some (x, p - S.step.totalWidth) := by
    conv_lhs => rw [htop_eq]
    rw [locate_append_right S.width _ _ (by rw [hT_sum]; exact hlo), hT_sum]
    exact locate_cons_lt S.width _ _ (by omega)
  have hstart_x : startOf S.bot S.width x = S.step.totalWidth := by
    rw [heq, startOf_getLast_eq S.width hS.2.1 hbot, hB_sum]
  exact ⟨by simp only [eval, hloc, hstart_x]; omega, by simp [wordAt, hloc]⟩

/-- Self-closing step: when the two right-end pieces coincide (`x = y`), every row `i` in the
popped suffix `[S.step.totalWidth, S.totalWidth)` is a fixed point of the active first-return
map, so `S.word x` is the complete orbit word of `i` under `π` with length
`Function.minimalPeriod π i`. -/
theorem selfClose_orbit [DecidableEq ι] {n : ℕ} {π : Equiv.Perm (Fin n)} {L : Fin n → α}
    {S : WordIET α ι} (h : S.Represents π L) (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (heq : S.top.getLast htop = S.bot.getLast hbot)
    {i : Fin n} (hlo : S.step.totalWidth ≤ i.val) (hhi : i.val < S.totalWidth) :
    firstReturn π (activePrefix n S.totalWidth) ⟨i, hhi⟩ = ⟨i, hhi⟩ ∧
    (S.word (S.top.getLast htop)).length = Function.minimalPeriod π i ∧
    S.word (S.top.getLast htop) = returnWord π L (activePrefix n S.totalWidth) i hhi := by
  have ⟨hev, hwd_p⟩ := selfClose_eval_eq h.wf htop hbot heq hlo hhi
  have hfix : firstReturn π (activePrefix n S.totalWidth) ⟨i, hhi⟩ = ⟨i, hhi⟩ :=
    Subtype.ext (Fin.ext (by rw [← h.eval_eq i hhi, hev]))
  have hwd : S.word (S.top.getLast htop) = returnWord π L (activePrefix n S.totalWidth) i hhi := by
    rw [← hwd_p, h.wordAt_eq i hhi]
  exact ⟨hfix, by rw [hwd, returnWord_length, firstReturnTime_eq_minimalPeriod_of_fixed π _ hhi hfix],
    hwd⟩

/-- Preimage bound when `x ≠ y`: any row `p` in the removed suffix
`[S.step.totalWidth, S.totalWidth)` maps under `S.flip.eval` into `[0, S.step.totalWidth)`,
and its old word was `S.word y`. -/
theorem preimage_in_removed_suffix [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hne : S.top.getLast htop ≠ S.bot.getLast hbot)
    {p : ℕ} (hlo : S.step.totalWidth ≤ p) (hhi : p < S.totalWidth) :
    S.flip.eval p < S.step.totalWidth ∧
    S.wordAt (S.flip.eval p) = S.word (S.bot.getLast hbot) ∧
    S.step.wordAt (S.flip.eval p) =
      S.word (S.top.getLast htop) ++ S.word (S.bot.getLast hbot) := by
  have ⟨htop_eq, hT_nd, _⟩ := nodup_split_tail hS.1 htop
  have ⟨hbot_eq, _, _⟩ := nodup_split_tail hS.2.1 hbot
  have htw_top := totalWidth_eq_top_dropLast_add S htop
  have htw_bot := totalWidth_eq_bot_dropLast_add hS hbot
  have hdrop := (step_totalWidth hS htop hbot).1
  set x := S.top.getLast htop
  set y := S.bot.getLast hbot
  have hT_sum : (S.top.dropLast.map S.width).sum = S.totalWidth - S.width x := by omega
  have hB_sum : (S.bot.dropLast.map S.width).sum = S.totalWidth - S.width y := by omega
  have hloc_bot : locate S.width S.bot p = some (y, p - (S.totalWidth - S.width y)) := by
    conv_lhs => rw [hbot_eq]
    rw [locate_append_right S.width _ _ (by rw [hB_sum]; omega), hB_sum]
    exact locate_cons_lt S.width _ _ (by omega)
  have hpre_eq : S.flip.eval p = startOf S.top S.width y + (p - (S.totalWidth - S.width y)) := by
    simp [eval, flip, hloc_bot]
  have hy_top_mem : y ∈ S.top := hS.2.2.1.mem_iff.mpr (List.getLast_mem hbot)
  have hy_in_T : y ∈ S.top.dropLast := mem_dropLast_of_ne htop hy_top_mem (Ne.symm hne)
  have hle_y := startOf_add_width_le S.width hT_nd hy_in_T
  rw [← startOf_append_of_mem S.width (l₂ := [x]) hy_in_T, ← htop_eq] at hle_y
  have hpre_lt : S.flip.eval p < S.step.totalWidth := by omega
  have hloc_pre : locate S.width S.top (S.flip.eval p) =
      some (y, p - (S.totalWidth - S.width y)) := by
    rw [hpre_eq]
    exact locate_startOf_add S.width hS.1 hy_top_mem (by omega)
  have hwd_pre : S.wordAt (S.flip.eval p) = S.word y := by simp [wordAt, hloc_pre]
  have heval_pre : S.eval (S.flip.eval p) = p := by
    simpa [flip] using eval_flip_eval hS.flip (k := p) (by rw [totalWidth_flip hS]; exact hhi)
  have hloc_p : locate S.width S.top p = some (x, p - (S.totalWidth - S.width x)) := by
    conv_lhs => rw [htop_eq]
    rw [locate_append_right S.width _ _ (by rw [hT_sum]; omega), hT_sum]
    exact locate_cons_lt S.width _ _ (by omega)
  have hstep_wd := ((step_eval_wordAt hS hpre_lt).2 (by rw [heval_pre]; exact hlo)).2.2
  rw [heval_pre, show S.wordAt p = S.word x by simp [wordAt, hloc_p], hwd_pre] at hstep_wd
  exact ⟨hpre_lt, hwd_pre, hstep_wd⟩

/-- Monotonicity of word lengths on surviving rows: if `p < S.step.totalWidth`, the length of
the word carried at `p` never decreases across a step. -/
theorem wordAt_length_le_step [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    {p : ℕ} (hp : p < S.step.totalWidth) :
    (S.wordAt p).length ≤ (S.step.wordAt p).length := by
  have ⟨h1, h2⟩ := step_eval_wordAt hS hp
  by_cases hlt : S.eval p < S.step.totalWidth
  · rw [(h1 hlt).2]
  · rw [(h2 (not_lt.mp hlt)).2.2, List.length_append]; omega

end WordIET

end LeanBwt
