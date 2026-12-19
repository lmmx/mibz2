module

public import LeanBwt.FirstReturn
public import LeanBwt.IET

/-!
# Right-End Elimination Step and Orbit-Word Preservation

## Role in the proof

Starting from `WordIET.ofColumn L` on `[0, n)`, mibz2 shrinks the active interval `[0, m)` from the
right by comparing the rightmost domain piece `x = top.getLast` (width `aw`) against the rightmost
image piece `y = bot.getLast` (width `bw`), removing `min(aw, bw)` rows per step. This module
formalises that step (`WordIET.step`) and proves that it preserves the first-return map and return
words on `[0, m')`.

1. **The four-branch step (`WordIET.step`)** corresponds to the four single-step cases of
   `FlatSliceElim::eliminate` / `eliminate_narrow` (`src/open/endpoint/out_scratch_flat.rs`) and
   `Elim::eliminate` (`src/open/endpoint.rs`):
   - *Self-closing (`x = y`)*: pop `x` from both `top` and `bot`; every popped row is a fixed point
     of the active first-return map (`selfClose_orbit`).
   - *Bottom wins (`aw < bw`)*: splice `x` right after `y` in `top`, shrink `y` to `bw - aw`, and
     compose `word x := word x ++ word y`.
   - *Top wins (`bw < aw`)*: splice `y` right after `x` in `bot`, shrink `x` to `aw - bw`, and
     compose `word y := word x ++ word y`.
   - *Equal (`aw = bw`)*: replace `y` with `x` in `top`, pop `y` from `bot`, and compose
     `word x := word x ++ word y`.
2. **Combinatorial step specification (`step_eval_wordAt`)**: every surviving row `k < m'` either
   stays inside `[0, m')` with unchanged image and word, or jumps into the removed suffix `[m', m)`
   and immediately returns to `[0, m')` in one further `S.eval`-step with its word extended on the
   left by `S.wordAt (S.eval k)`.
3. **Induction invariant (`Represents`, `ofColumn_represents`, `step_represents`)**: combining
   `step_eval_wordAt` with the one- and two-step tower laws of `LeanBwt.FirstReturn` shows that
   `S.step` represents the exact first-return map and return words of `(π, L)` on `[0, m')`. This
   invariant holds after *any* number of steps, supporting both partial elimination down to a
   retained prefix (`src/open/endpoint/out_scratch_flat.rs`) and full elimination to completion
   (`LeanBwt.Inversion`).
4. **Origin tracking across removed suffixes (`preimage_in_removed_suffix`, `selfClose_orbit`)**:
   when a tracked row `p` falls into the removed suffix `[m', m)` and `x ≠ y`, its `Ψ`-preimage
   `S.flip.eval p` survives in `[0, m')`, allowing partial/full elimination to follow `orig_ptr`.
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

private theorem locate_dropLast (width : ι → ℕ) {l : List ι} (hne : l ≠ [])
    {k : ℕ} (hk : k < (l.dropLast.map width).sum) :
    locate width l k = locate width l.dropLast k := by
  conv_lhs => rw [← List.dropLast_append_getLast hne]
  exact locate_append_left width _ _ hk

private theorem locate_getLast (width : ι → ℕ) {l : List ι} (hne : l ≠ [])
    {p : ℕ} (hlo : (l.dropLast.map width).sum ≤ p) (hhi : p < (l.map width).sum) :
    locate width l p = some (l.getLast hne, p - (l.dropLast.map width).sum) := by
  have hsum : (l.map width).sum = (l.dropLast.map width).sum + width (l.getLast hne) := by
    conv_lhs => rw [← List.dropLast_append_getLast hne]
    simp
  conv_lhs => rw [← List.dropLast_append_getLast hne]
  rw [locate_append_right width _ _ hlo]
  exact locate_cons_lt width _ _ (by omega)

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

private theorem nodup_perm_insertAfter_of_mem {l : List ι} (hnd : l.Nodup) {y x : ι}
    (hy : y ∈ l) (hx : x ∉ l) :
    (insertAfter l y x).Nodup ∧ (insertAfter l y x).Perm (l ++ [x]) := by
  obtain ⟨l₁, l₂, rfl, _, _, hy_not1, _, _⟩ := nodup_split_mem hnd hy
  exact nodup_perm_insertAfter hnd hy_not1 hx

private theorem nodup_perm_replace_of_mem {l : List ι} (hnd : l.Nodup) {y x : ι}
    (hy : y ∈ l) (hx : x ∉ l) :
    letI : BEq ι := instBEqOfDecidableEq
    (l.replace y x).Nodup ∧ (y :: l.replace y x).Perm (l ++ [x]) := by
  let _ : BEq ι := instBEqOfDecidableEq
  obtain ⟨l₁, l₂, rfl, h1, h2, hy_not1, _, hdisj⟩ := nodup_split_mem hnd hy
  have hx_not1 : x ∉ l₁ := fun hm => hx (List.mem_append_left _ hm)
  have hx_not2 : x ∉ l₂ := fun hm => hx (List.mem_append_right _ (List.mem_cons_of_mem _ hm))
  rw [replace_middle hy_not1]
  refine ⟨?_, ?_⟩
  · refine List.nodup_append.mpr ⟨h1, List.nodup_cons.mpr ⟨hx_not2, h2⟩, fun z hz1 z' hz2 hEq => ?_⟩
    subst hEq; rcases List.mem_cons.mp hz2 with rfl | hz2'
    · exact hx_not1 hz1
    · exact hdisj z hz1 hz2'
  · have hmid := (nodup_perm_insertAfter hnd hy_not1 hx).2
    rw [insertAfter_middle hy_not1] at hmid
    exact List.perm_middle.symm.trans hmid

/-- Replacing `x` (width `aw`) in a duplicate-free list `l = b₁ ++ x :: b₂` by `x :: y`
(with `x` shrunk to `aw - bw` and `y` of width `bw < aw`) preserves `startOf` for every piece
in `l` and places `y` at `startOf l w x + (aw - bw)`. -/
private theorem startOf_insertAfter_shrink {b₁ b₂ : List ι} {x y : ι} {w : ι → ℕ}
    (hnd : (b₁ ++ x :: b₂).Nodup) (hy : y ∉ b₁ ++ x :: b₂) (hgt : w y < w x) :
    let w' := Function.update w x (w x - w y)
    (∀ a ∈ b₁ ++ x :: b₂, startOf (b₁ ++ x :: y :: b₂) w' a = startOf (b₁ ++ x :: b₂) w a) ∧
    startOf (b₁ ++ x :: y :: b₂) w' y = startOf (b₁ ++ x :: b₂) w x + (w x - w y) := by
  have ⟨hnd1, hnd23, hdisj⟩ := List.nodup_append.mp hnd
  have ⟨hx_not2, _⟩ := List.nodup_cons.mp hnd23
  have hx_not1 : x ∉ b₁ := fun hm => hdisj x hm x (List.mem_cons_self ..) rfl
  have hy_not1 : y ∉ b₁ := fun hm => hy (List.mem_append_left _ hm)
  have hy_not2 : y ∉ b₂ := fun hm => hy (List.mem_append_right _ (List.mem_cons_of_mem _ hm))
  have hxy : x ≠ y := fun hEq => hy (List.mem_append_right _ (hEq ▸ List.mem_cons_self ..))
  let w' := Function.update w x (w x - w y)
  have hw'x : w' x = w x - w y := Function.update_self x _ w
  have hw'y : w' y = w y := Function.update_of_ne (Ne.symm hxy) _ w
  refine ⟨fun a ha => ?_, ?_⟩
  · rcases List.mem_append.mp ha with ha1 | ha23
    · rw [startOf_append_of_mem w' ha1, startOf_append_of_mem w ha1,
        startOf_update_of_notMem hx_not1]
    · rcases List.mem_cons.mp ha23 with rfl | ha2
      · rw [startOf_middle w' hx_not1, map_update_of_notMem hx_not1, startOf_middle w hx_not1]
      · have ha_not1 : a ∉ b₁ := fun hm => hdisj a hm a (List.mem_cons_of_mem x ha2) rfl
        have hax : a ≠ x := fun hEq => hx_not2 (hEq ▸ ha2)
        have hay : a ≠ y := fun hEq => hy_not2 (hEq ▸ ha2)
        rw [startOf_append_of_notMem w' ha_not1, map_update_of_notMem hx_not1,
          startOf_cons, ite_eq_right (fun h => absurd h (Ne.symm hax)),
          startOf_cons, ite_eq_right (fun h => absurd h (Ne.symm hay)),
          startOf_update_of_notMem hx_not2,
          startOf_append_of_notMem w ha_not1, startOf_cons,
          ite_eq_right (fun h => absurd h (Ne.symm hax)), hw'x, hw'y]
        omega
  · rw [startOf_append_of_notMem w' hy_not1, map_update_of_notMem hx_not1,
      startOf_cons, ite_eq_right (fun h => absurd h hxy),
      startOf_cons, ite_eq_left_iff.mpr (fun h => absurd rfl h),
      startOf_middle w hx_not1, hw'x]
    omega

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

/-- One right-end elimination step on `S`. Corresponds to the four branches of
`FlatSliceElim::eliminate` / `eliminate_narrow` in `src/open/endpoint/out_scratch_flat.rs` (and
`Elim::eliminate` in `src/open/endpoint.rs`): compare the last piece `x` of `top` and the last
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
  by_cases hxy : x = y
  · rw [step_of_selfClose htop hbot hxy]
    have hperm_TB : S.top.dropLast.Perm S.bot.dropLast :=
      (List.perm_append_right_iff [x]).mp (by rw [← htop_eq, hxy, ← hbot_eq]; exact hS.2.2.1)
    exact ⟨hT_nd, hB_nd, hperm_TB, fun a ha => hS.2.2.2 a (htop_eq ▸ List.mem_append_left [x] ha)⟩
  · rcases lt_trichotomy (S.width x) (S.width y) with hlt | heq_w | hgt
    · rw [step_of_botWins htop hbot hxy hlt]
      have hy_in_T : y ∈ S.top.dropLast :=
        mem_dropLast_of_ne htop (hS.2.2.1.mem_iff.mpr (List.getLast_mem hbot)) (Ne.symm hxy)
      have ⟨hnd_new, hperm_new⟩ := nodup_perm_insertAfter_of_mem hT_nd hy_in_T hx_notT
      have hperm_top : (insertAfter S.top.dropLast y x).Perm S.top := by
        rwa [← htop_eq] at hperm_new
      refine ⟨hnd_new, hS.2.1, hperm_top.trans hS.2.2.1, fun a ha => ?_⟩
      dsimp only
      by_cases hay : a = y
      · subst hay; rw [Function.update_self]; exact Nat.sub_pos_of_lt hlt
      · rw [Function.update_of_ne hay]; exact hS.2.2.2 a (hperm_top.mem_iff.mp ha)
    · rw [step_of_equal htop hbot hxy heq_w]
      have hy_in_T : y ∈ S.top.dropLast :=
        mem_dropLast_of_ne htop (hS.2.2.1.mem_iff.mpr (List.getLast_mem hbot)) (Ne.symm hxy)
      have ⟨hnd_rep, hperm_y⟩ := nodup_perm_replace_of_mem hT_nd hy_in_T hx_notT
      have hb : S.bot.Perm (y :: S.bot.dropLast) := by
        conv_lhs => rw [hbot_eq]
        exact List.perm_append_singleton y S.bot.dropLast
      have hperm_y' : (y :: (letI : BEq ι := instBEqOfDecidableEq; S.top.dropLast.replace y x)).Perm
          S.top := by
        rwa [← htop_eq] at hperm_y
      have hperm_rep : (letI : BEq ι := instBEqOfDecidableEq; S.top.dropLast.replace y x).Perm
          S.bot.dropLast :=
        (List.perm_cons y).mp ((hperm_y'.trans hS.2.2.1).trans hb)
      refine ⟨hnd_rep, hB_nd, hperm_rep, fun a ha => ?_⟩
      exact hS.2.2.2 a (hS.2.2.1.mem_iff.mpr
        (hbot_eq ▸ List.mem_append_left [y] (hperm_rep.mem_iff.mp ha)))
    · rw [step_of_topWins htop hbot hxy hgt]
      have hx_in_B : x ∈ S.bot.dropLast :=
        mem_dropLast_of_ne hbot (hS.2.2.1.mem_iff.mp (List.getLast_mem htop)) hxy
      have ⟨hnd_new, hperm_new⟩ := nodup_perm_insertAfter_of_mem hB_nd hx_in_B hy_notB
      have hperm_bot : (insertAfter S.bot.dropLast x y).Perm S.bot := by
        rwa [← hbot_eq] at hperm_new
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

private theorem top_dropLast_sum_eq (S : WordIET α ι) (htop : S.top ≠ []) :
    (S.top.dropLast.map S.width).sum = S.totalWidth - S.width (S.top.getLast htop) := by
  have := totalWidth_eq_top_dropLast_add S htop; omega

private theorem bot_dropLast_sum_eq {S : WordIET α ι} (hS : S.WellFormed) (hbot : S.bot ≠ []) :
    (S.bot.dropLast.map S.width).sum = S.totalWidth - S.width (S.bot.getLast hbot) := by
  have := totalWidth_eq_bot_dropLast_add hS hbot; omega

private theorem startOf_bot_getLast [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (hbot : S.bot ≠ []) :
    startOf S.bot S.width (S.bot.getLast hbot) = S.totalWidth - S.width (S.bot.getLast hbot) := by
  rw [startOf_getLast_eq S.width hS.2.1 hbot, bot_dropLast_sum_eq hS hbot]

private theorem mem_top_dropLast_of_ne_last {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot) :
    S.bot.getLast hbot ∈ S.top.dropLast :=
  mem_dropLast_of_ne htop (hS.2.2.1.mem_iff.mpr (List.getLast_mem hbot)) (Ne.symm hxy)

private theorem mem_bot_dropLast_of_ne_last {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot) :
    S.top.getLast htop ∈ S.bot.dropLast :=
  mem_dropLast_of_ne hbot (hS.2.2.1.mem_iff.mp (List.getLast_mem htop)) hxy

private theorem startOf_bot_eq_dropLast [DecidableEq ι] {S : WordIET α ι} (hbot : S.bot ≠ [])
    {a : ι} (ha : a ∈ S.bot.dropLast) :
    startOf S.bot S.width a = startOf S.bot.dropLast S.width a := by
  conv_lhs => rw [← List.dropLast_append_getLast hbot]
  exact startOf_append_of_mem S.width ha

private theorem startOf_bot_update_of_mem_dropLast [DecidableEq ι] {S : WordIET α ι}
    (hS : S.WellFormed) (hbot : S.bot ≠ []) (v : ℕ) {a : ι} (ha : a ∈ S.bot.dropLast) :
    startOf S.bot (Function.update S.width (S.bot.getLast hbot) v) a = startOf S.bot S.width a := by
  have ⟨hbot_eq, _, hy_notB⟩ := nodup_split_tail hS.2.1 hbot
  set y := S.bot.getLast hbot
  conv_lhs => rw [hbot_eq]
  conv_rhs => rw [hbot_eq]
  rw [startOf_append_of_mem _ ha, startOf_append_of_mem _ ha, startOf_update_of_notMem hy_notB]

/-- The purely combinatorial step specification on a surviving row `k`: either `S.eval k` stays
in `[0, m')` (leaving `eval` and `wordAt` unchanged), or `S.eval k` enters `[m', m)`, in which
case `S.eval (S.eval k) < m'`, `S.step.eval k` equals the two-step jump, and `S.step.wordAt k`
prepends `S.wordAt (S.eval k)` to `S.wordAt k`. -/
private abbrev StepSpec [DecidableEq ι] (S : WordIET α ι) (k : ℕ) : Prop :=
  (S.eval k < S.step.totalWidth → S.step.eval k = S.eval k ∧ S.step.wordAt k = S.wordAt k) ∧
  (S.step.totalWidth ≤ S.eval k →
    S.eval (S.eval k) < S.step.totalWidth ∧
    S.step.eval k = S.eval (S.eval k) ∧
    S.step.wordAt k = S.wordAt (S.eval k) ++ S.wordAt k)

/-- Any row landing in a piece `a ∈ S.bot.dropLast` has image strictly inside `[0, S.step.totalWidth)`,
since `(S.bot.dropLast.map S.width).sum = m - bw ≤ m - min aw bw = S.step.totalWidth`. -/
private theorem startOf_add_lt_step_totalWidth [DecidableEq ι] {S : WordIET α ι}
    (hS : S.WellFormed) (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    {a : ι} (ha : a ∈ S.bot.dropLast) {off : ℕ} (hoff : off < S.width a) :
    startOf S.bot S.width a + off < S.step.totalWidth := by
  have hle := startOf_add_width_le S.width (nodup_split_tail hS.2.1 hbot).2.1 ha
  rw [startOf_bot_eq_dropLast hbot ha, (step_totalWidth hS htop hbot).1]
  have := bot_dropLast_sum_eq hS hbot
  have := min_le_right (S.width (S.top.getLast htop)) (S.width (S.bot.getLast hbot))
  omega

/-- Shared conclusion for an unchanged row `k` whose image stays inside `[0, S.step.totalWidth)`. -/
private theorem unchanged_step_spec [DecidableEq ι] {S : WordIET α ι} {k off : ℕ} {a : ι}
    (hloc : locate S.width S.top k = some (a, off))
    (hloc' : locate S.step.width S.step.top k = some (a, off))
    (hstart : startOf S.step.bot S.step.width a = startOf S.bot S.width a)
    (hwd : S.step.word a = S.word a)
    (hlt : startOf S.bot S.width a + off < S.step.totalWidth) :
    StepSpec S k := by
  have hev : S.eval k = startOf S.bot S.width a + off := by simp [eval, hloc]
  have hev' : S.step.eval k = startOf S.bot S.width a + off := by simp [eval, hloc', hstart]
  exact ⟨fun _ => ⟨hev'.trans hev.symm, by simp [wordAt, hloc, hloc', hwd]⟩, fun hge => by omega⟩

/-- Direct (unchanged) branch for any piece `a ∈ S.bot.dropLast`: `startOf_add_lt_step_totalWidth`
supplies the bound `S.eval k < S.step.totalWidth` automatically. -/
private theorem stepSpec_of_botDropLast [DecidableEq ι] {S : WordIET α ι}
    (hS : S.WellFormed) (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    {k off : ℕ} {a : ι} (ha_B : a ∈ S.bot.dropLast) (hoff : off < S.width a)
    (hloc : locate S.width S.top k = some (a, off))
    (hloc' : locate S.step.width S.step.top k = some (a, off))
    (hstart : startOf S.step.bot S.step.width a = startOf S.bot S.width a)
    (hwd : S.step.word a = S.word a) :
    StepSpec S k :=
  unchanged_step_spec hloc hloc' hstart hwd
    (startOf_add_lt_step_totalWidth hS htop hbot ha_B hoff)

/-- Unchanged sublist branch: if `k` locates inside a duplicate-free sublist `l ⊆ S.top` that
avoids `y`, and `S.step` preserves `locate` on `l`, `startOf` on `S.bot.dropLast`, and `word`
on `l`, then `StepSpec S k` holds. -/
private theorem stepSpec_of_sublist [DecidableEq ι] {S : WordIET α ι}
    (hS : S.WellFormed) (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    {l : List ι} (hl_nd : l.Nodup) (hl_sub : ∀ a ∈ l, a ∈ S.top)
    (hy_not : S.bot.getLast hbot ∉ l)
    {k k' : ℕ} (hk' : k' < (l.map S.width).sum)
    (hloc : locate S.width S.top k = locate S.width l k')
    (hloc' : locate S.step.width S.step.top k = locate S.width l k')
    (hstart : ∀ a ∈ S.bot.dropLast, startOf S.step.bot S.step.width a = startOf S.bot S.width a)
    (hwd : ∀ a ∈ l, S.step.word a = S.word a) :
    StepSpec S k := by
  cases hl : locate S.width l k' with
  | none => exact absurd hk' (not_lt.mpr ((locate_eq_none_iff _ _ _).mp hl))
  | some p =>
    obtain ⟨a, off⟩ := p
    obtain ⟨ha_l, hoff, _⟩ := (locate_eq_some_iff S.width hl_nd k' a off).mp hl
    have ha_B : a ∈ S.bot.dropLast := mem_dropLast_of_ne hbot
      (hS.2.2.1.mem_iff.mp (hl_sub a ha_l)) (fun hEq => hy_not (hEq ▸ ha_l))
    exact stepSpec_of_botDropLast hS htop hbot ha_B hoff (hloc.trans hl) (hloc'.trans hl)
      (hstart a ha_B) (hwd a ha_l)

/-- Shared two-step (composed) branch for all three non-closing cases (`x ≠ y`):
when `k` lies in piece `y` of `S.top` and its image `q = S.eval k` falls in the removed suffix
`[m', m)`, `q` lands in the rightmost top piece `x` at offset `off_x = q - (m - aw)`, so
`S.eval q = startOf S.bot S.width x + off_x < m'` and `S.wordAt q ++ S.wordAt k = word x ++ word y`. -/
private theorem stepSpec_of_composed [DecidableEq ι] {S : WordIET α ι}
    (hS : S.WellFormed) (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    {k off_y off_x : ℕ}
    (hloc : locate S.width S.top k = some (S.bot.getLast hbot, off_y))
    (hoff_y : off_y < S.width (S.bot.getLast hbot))
    (hge : S.step.totalWidth ≤ startOf S.bot S.width (S.bot.getLast hbot) + off_y)
    (hoff_x_eq : off_x = startOf S.bot S.width (S.bot.getLast hbot) + off_y -
      (S.top.dropLast.map S.width).sum)
    (hev' : S.step.eval k = startOf S.bot S.width (S.top.getLast htop) + off_x)
    (hwd' : S.step.wordAt k = S.word (S.top.getLast htop) ++ S.word (S.bot.getLast hbot)) :
    StepSpec S k := by
  have htw_top := totalWidth_eq_top_dropLast_add S htop
  have htw_bot := totalWidth_eq_bot_dropLast_add hS hbot
  have hdrop := (step_totalWidth hS htop hbot).1
  have hstart_y := startOf_getLast_eq S.width hS.2.1 hbot
  set x := S.top.getLast htop
  set y := S.bot.getLast hbot
  have hev1 : S.eval k = startOf S.bot S.width y + off_y := eval_of_locate S hloc
  have hmin_le : min (S.width x) (S.width y) ≤ S.width x := min_le_left _ _
  have hloc_ev : locate S.width S.top (S.eval k) = some (x, off_x) := by
    have h := locate_getLast S.width htop (p := S.eval k) (by omega)
      (by change S.eval k < S.totalWidth; omega)
    rwa [show S.eval k - (S.top.dropLast.map S.width).sum = off_x by rw [hev1, hoff_x_eq]] at h
  have hev2 : S.eval (S.eval k) = startOf S.bot S.width x + off_x := eval_of_locate S hloc_ev
  exact ⟨fun hlt => by omega, fun _ =>
    ⟨hev2 ▸ startOf_add_lt_step_totalWidth hS htop hbot
        (mem_bot_dropLast_of_ne_last hS htop hbot hxy) (show off_x < S.width x by omega),
      hev'.trans hev2.symm,
      hwd'.trans (by simp [wordAt, hloc, hloc_ev])⟩⟩

/-- Shared top-splice skeleton for `botWins` (`mid = [y, x]`) and `equal` (`mid = [x]`):
when `aw ≤ bw`, `S.top.dropLast = t₁ ++ y :: t₂` has total width `S.step.totalWidth`, and
`S.step.top` replaces `y` by a slice `mid` of width `bw` while updating only `S.word x` and
leaving `t₁`, `t₂`, and `startOf ·` on `S.bot.dropLast` unchanged, `StepSpec S k` reduces to
rows inside the spliced window `s₁ ≤ k < s₁ + bw`. -/
private theorem stepSpec_of_top_splice [DecidableEq ι] {S : WordIET α ι}
    (hS : S.WellFormed) (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hle : S.width (S.top.getLast htop) ≤ S.width (S.bot.getLast hbot))
    {t₁ t₂ mid : List ι}
    (hT_split : S.top.dropLast = t₁ ++ S.bot.getLast hbot :: t₂)
    (htop'_eq : S.step.top = t₁ ++ mid ++ t₂)
    (hmap1 : t₁.map S.step.width = t₁.map S.width)
    (hloc1 : ∀ k', locate S.step.width t₁ k' = locate S.width t₁ k')
    (hloc2 : ∀ k', locate S.step.width t₂ k' = locate S.width t₂ k')
    (hmid_sum : (mid.map S.step.width).sum = S.width (S.bot.getLast hbot))
    (hstart_B : ∀ a ∈ S.bot.dropLast, startOf S.step.bot S.step.width a = startOf S.bot S.width a)
    (hword' : S.step.word = Function.update S.word (S.top.getLast htop)
      (S.word (S.top.getLast htop) ++ S.word (S.bot.getLast hbot)))
    {k : ℕ} (hk : k < S.step.totalWidth)
    (hmid : (t₁.map S.width).sum ≤ k → k < (t₁.map S.width).sum + S.width (S.bot.getLast hbot) →
      locate S.width S.top k = some (S.bot.getLast hbot, k - (t₁.map S.width).sum) →
      locate S.step.width S.step.top k =
        locate S.step.width mid (k - (t₁.map S.width).sum) →
      StepSpec S k) :
    StepSpec S k := by
  set y := S.bot.getLast hbot
  set s₁ := (t₁.map S.width).sum
  have ⟨htop_eq, hT_nd, hx_notT⟩ := nodup_split_tail hS.1 htop
  have hT_sum : (S.top.dropLast.map S.width).sum = S.step.totalWidth := by
    rw [top_dropLast_sum_eq S htop, (step_totalWidth hS htop hbot).1, Nat.min_eq_left hle]
  have ⟨ht₁_nd, hnd_yt₂, hdisj⟩ := List.nodup_append.mp (hT_split ▸ hT_nd)
  have ⟨hy_not2, ht₂_nd⟩ := List.nodup_cons.mp hnd_yt₂
  have hy_not1 : y ∉ t₁ := fun hm => hdisj y hm y (List.mem_cons_self ..) rfl
  have hloc_top : locate S.width S.top k = locate S.width (t₁ ++ y :: t₂) k := by
    rw [locate_dropLast S.width htop (by rw [hT_sum]; exact hk), hT_split]
  by_cases hk1 : k < s₁
  · refine stepSpec_of_sublist hS htop hbot ht₁_nd
      (fun a ha => htop_eq ▸ List.mem_append_left _ (hT_split ▸ List.mem_append_left _ ha))
      hy_not1 hk1 (hloc_top.trans (locate_append_left S.width _ _ hk1)) ?_ hstart_B
      (fun a ha => by
        rw [hword']
        exact Function.update_of_ne
          (fun (h : a = S.top.getLast htop) => hx_notT (hT_split ▸ List.mem_append_left _ (h ▸ ha))) _ _)
    rw [htop'_eq, List.append_assoc, locate_append_left _ _ _ (by rw [hmap1]; exact hk1), hloc1]
  · have hk1_ge : s₁ ≤ k := not_lt.mp hk1
    by_cases hk2 : k < s₁ + S.width y
    · refine hmid hk1_ge hk2 ?_ ?_
      · rw [hloc_top, locate_append_right S.width _ _ hk1_ge]
        exact locate_cons_lt S.width _ _ (by omega)
      · rw [htop'_eq, List.append_assoc,
          locate_append_right _ _ _ (by rw [hmap1]; exact hk1_ge), hmap1,
          locate_append_left _ _ _ (by rw [hmid_sum]; omega)]
    · have hsum2 : k - (s₁ + S.width y) < (t₂.map S.width).sum := by
        rw [hT_split, List.map_append, List.map_cons, List.sum_append, List.sum_cons] at hT_sum
        omega
      refine stepSpec_of_sublist hS htop hbot ht₂_nd
        (fun a ha => htop_eq ▸ List.mem_append_left _ (hT_split ▸ List.mem_append_right _ (List.mem_cons_of_mem _ ha)))
        hy_not2 hsum2 ?_ ?_ hstart_B
        (fun a ha => by
          rw [hword']
          exact Function.update_of_ne (fun (h : a = S.top.getLast htop) =>
            hx_notT (hT_split ▸ List.mem_append_right _ (List.mem_cons_of_mem _ (h ▸ ha)))) _ _)
      · rw [hloc_top, locate_append_right S.width _ _ hk1_ge,
          locate_cons_ge S.width _ _ (by omega)]
        congr 1; omega
      · rw [htop'_eq, locate_append_right _ _ _
            (by rw [List.map_append, List.sum_append, hmap1, hmid_sum]; omega),
          List.map_append, List.sum_append, hmap1, hmid_sum, hloc2]

/-- Bottom-coordinate effect of the top-wins step (`bw < aw`): every piece in `S.bot.dropLast`
keeps its bottom starting row, and `y` moves immediately after the shrunk `x`. -/
private theorem topWins_startOf_bot [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    (hgt : S.width (S.bot.getLast hbot) < S.width (S.top.getLast htop)) :
    (∀ a ∈ S.bot.dropLast, startOf S.step.bot S.step.width a = startOf S.bot S.width a) ∧
    startOf S.step.bot S.step.width (S.bot.getLast hbot) =
      startOf S.bot S.width (S.top.getLast htop) +
        (S.width (S.top.getLast htop) - S.width (S.bot.getLast hbot)) := by
  have ⟨_, hB_nd, hy_notB⟩ := nodup_split_tail hS.2.1 hbot
  have hstep_eq := step_of_topWins htop hbot hxy hgt
  have hx_in_B := mem_bot_dropLast_of_ne_last hS htop hbot hxy
  obtain ⟨b₁, b₂, hB_split, _, _, hx_not1, _, _⟩ := nodup_split_mem hB_nd hx_in_B
  have ⟨hB, hy⟩ := startOf_insertAfter_shrink (hB_split ▸ hB_nd) (hB_split ▸ hy_notB) hgt
  have hbot'_eq : S.step.bot = b₁ ++ S.top.getLast htop :: S.bot.getLast hbot :: b₂ := by
    rw [hstep_eq]; dsimp only; rw [hB_split, insertAfter_middle hx_not1]
  refine ⟨fun a ha => ?_, ?_⟩
  · rw [hbot'_eq, show S.step.width = Function.update S.width (S.top.getLast htop) _ by rw [hstep_eq],
      hB a (hB_split ▸ ha), ← hB_split, startOf_bot_eq_dropLast hbot ha]
  · rw [hbot'_eq, show S.step.width = Function.update S.width (S.top.getLast htop) _ by rw [hstep_eq],
      hy, ← hB_split, startOf_bot_eq_dropLast hbot hx_in_B]

/-- Purely combinatorial step specification (Case 1: `x = y`, self-closing). -/
private theorem step_spec_selfClose [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ []) (hxy : S.top.getLast htop = S.bot.getLast hbot)
    {k : ℕ} (hk : k < S.step.totalWidth) :
    StepSpec S k := by
  have ⟨htop_eq, hT_nd, hx_notT⟩ := nodup_split_tail hS.1 htop
  have hstep_eq := step_of_selfClose htop hbot hxy
  have hT_sum : (S.top.dropLast.map S.width).sum = S.step.totalWidth := by rw [hstep_eq]; rfl
  refine stepSpec_of_sublist hS htop hbot hT_nd
    (fun a ha => htop_eq ▸ List.mem_append_left _ ha) (hxy ▸ hx_notT)
    (hT_sum.symm ▸ hk) (locate_dropLast S.width htop (hT_sum.symm ▸ hk))
    (by rw [hstep_eq]) (fun a ha => by rw [hstep_eq]; exact (startOf_bot_eq_dropLast hbot ha).symm)
    (fun _ _ => by rw [hstep_eq])

/-- Purely combinatorial step specification (Case 2: `x ≠ y`, `aw < bw`, bottom wins).
Only the spliced `y`-window `[s₁, s₁ + bw)` changes: its left prefix `[s₁, s₁ + (bw - aw))`
stays in `y` with unchanged image and word; its right suffix `[s₁ + (bw - aw), s₁ + bw)`
moves into `x` and composes through the removed suffix `[m - aw, m)`. -/
private theorem step_spec_botWins [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    (hlt : S.width (S.top.getLast htop) < S.width (S.bot.getLast hbot))
    {k : ℕ} (hk : k < S.step.totalWidth) :
    StepSpec S k := by
  have hstep_eq := step_of_botWins htop hbot hxy hlt
  have hstart_y := startOf_bot_getLast hS hbot
  have hT_sum := top_dropLast_sum_eq S htop
  have hm' : S.step.totalWidth = S.totalWidth - S.width (S.top.getLast htop) := by
    rw [(step_totalWidth hS htop hbot).1, Nat.min_eq_left hlt.le]
  obtain ⟨t₁, t₂, hT_split, _, _, hy_not1, hy_not2, _⟩ :=
    nodup_split_mem (nodup_split_tail hS.1 htop).2.1 (mem_top_dropLast_of_ne_last hS htop hbot hxy)
  have hstart_B : ∀ a ∈ S.bot.dropLast, startOf S.step.bot S.step.width a = startOf S.bot S.width a :=
    fun a ha => by rw [hstep_eq]; exact startOf_bot_update_of_mem_dropLast hS hbot _ ha
  refine stepSpec_of_top_splice hS htop hbot hlt.le (mid := [S.bot.getLast hbot, S.top.getLast htop])
    hT_split (by rw [hstep_eq]; dsimp only; rw [hT_split, insertAfter_middle hy_not1]; simp)
    (by rw [hstep_eq]; exact map_update_of_notMem hy_not1 _)
    (fun k' => by rw [hstep_eq]; exact locate_update_of_notMem hy_not1 _ k')
    (fun k' => by rw [hstep_eq]; exact locate_update_of_notMem hy_not2 _ k')
    (by rw [hstep_eq]; simp [Function.update_of_ne hxy]; omega)
    hstart_B (by rw [hstep_eq]) hk fun hk1_ge hk2 hloc_y hloc_mid => ?_
  set x := S.top.getLast htop
  set y := S.bot.getLast hbot
  set s₁ := (t₁.map S.width).sum
  have hw'y : S.step.width y = S.width y - S.width x := by rw [hstep_eq]; simp [x, y]
  have hw'x : S.step.width x = S.width x := by rw [hstep_eq]; simp [Function.update_of_ne hxy, x]
  by_cases hsub : k < s₁ + (S.width y - S.width x)
  · have hloc' : locate S.step.width S.step.top k = some (y, k - s₁) := by
      rw [hloc_mid]; exact locate_cons_lt _ _ _ (by rw [hw'y]; omega)
    have hstart_y' : startOf S.step.bot S.step.width y = startOf S.bot S.width y := by
      rw [hstep_eq]; dsimp only
      rw [startOf_getLast_eq _ hS.2.1 hbot, map_update_of_notMem (nodup_split_tail hS.2.1 hbot).2.2,
        startOf_getLast_eq S.width hS.2.1 hbot]
    exact unchanged_step_spec hloc_y hloc' hstart_y'
      (by rw [hstep_eq]; exact Function.update_of_ne (Ne.symm hxy) _ _) (by omega)
  · set off' := k - (s₁ + (S.width y - S.width x))
    have hloc' : locate S.step.width S.step.top k = some (x, off') := by
      rw [hloc_mid, locate_cons_ge _ _ _ (by rw [hw'y]; omega),
        show k - s₁ - S.step.width y = off' by rw [hw'y]; omega]
      exact locate_cons_lt _ _ _ (by rw [hw'x]; dsimp only [off', x, y] at *; omega)
    exact stepSpec_of_composed hS htop hbot hxy (off_x := off') hloc_y
      (by dsimp only [x, y] at *; omega) (by dsimp only [x, y] at *; omega)
      (by dsimp only [off', x, y] at *; omega)
      (by simp only [eval, hloc', hstart_B x (mem_bot_dropLast_of_ne_last hS htop hbot hxy)]; rfl)
      (by simp only [wordAt, hloc']; rw [hstep_eq]; simp; rfl)

/-- Purely combinatorial step specification (Case 3: `x ≠ y`, `bw < aw`, top wins).
Rows in `S.top.dropLast` landing in `y` compose through the removed suffix `[m - bw, m)` into
the shifted `y` slot after `x` in `S.step.bot`; every other row in `S.top.dropLast` and in the
surviving prefix `[m - aw, m - bw)` of `x` stays unchanged. -/
private theorem step_spec_topWins [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    (hgt : S.width (S.bot.getLast hbot) < S.width (S.top.getLast htop))
    {k : ℕ} (hk : k < S.step.totalWidth) :
    StepSpec S k := by
  have ⟨htop_eq, hT_nd, hx_notT⟩ := nodup_split_tail hS.1 htop
  have hstep_eq := step_of_topWins htop hbot hxy hgt
  have hT_sum := top_dropLast_sum_eq S htop
  have hstart_y := startOf_bot_getLast hS hbot
  have hm' : S.step.totalWidth = S.totalWidth - S.width (S.bot.getLast hbot) := by
    rw [(step_totalWidth hS htop hbot).1, Nat.min_eq_right hgt.le]
  have ⟨hstart_B, hstart_y'⟩ := topWins_startOf_bot hS htop hbot hxy hgt
  set x := S.top.getLast htop
  set y := S.bot.getLast hbot
  by_cases hkT : k < S.totalWidth - S.width x
  · have hlocT : locate S.width S.top k = locate S.width S.top.dropLast k :=
      locate_dropLast S.width htop (by rw [hT_sum]; exact hkT)
    have hlocT' : locate S.step.width S.step.top k = locate S.width S.top.dropLast k := by
      rw [hstep_eq]; dsimp only
      rw [locate_dropLast _ htop (by rw [map_update_of_notMem hx_notT, hT_sum]; exact hkT),
        locate_update_of_notMem hx_notT]
    cases hl : locate S.width S.top.dropLast k with
    | none => exact absurd hkT (not_lt.mpr (hT_sum ▸ (locate_eq_none_iff _ _ _).mp hl))
    | some p =>
      obtain ⟨a, off⟩ := p
      obtain ⟨haT, hoff, _⟩ := (locate_eq_some_iff S.width hT_nd k a off).mp hl
      by_cases hay : a = y
      · subst hay
        exact stepSpec_of_composed hS htop hbot hxy (off_x := S.width x - S.width y + off)
          (hlocT.trans hl) hoff
          (by dsimp only [x, y] at *; omega) (by dsimp only [x, y] at *; omega)
          (by simp only [eval, hlocT', hl, hstart_y']; exact Nat.add_assoc _ _ _)
          (by simp only [wordAt, hlocT', hl]; rw [hstep_eq]; simp; rfl)
      · have haB : a ∈ S.bot.dropLast := mem_dropLast_of_ne hbot
          (hS.2.2.1.mem_iff.mp (htop_eq ▸ List.mem_append_left [x] haT)) hay
        exact stepSpec_of_botDropLast hS htop hbot haB hoff (hlocT.trans hl) (hlocT'.trans hl)
          (hstart_B a haB) (by rw [hstep_eq]; exact Function.update_of_ne hay _ _)
  · have hkT_ge : S.totalWidth - S.width x ≤ k := not_lt.mp hkT
    have hlocX : locate S.width S.top k = some (x, k - (S.totalWidth - S.width x)) := by
      rw [← hT_sum]; exact locate_getLast S.width htop (by rw [hT_sum]; exact hkT_ge)
        (by change k < S.totalWidth; omega)
    have hlocX' : locate S.step.width S.step.top k = some (x, k - (S.totalWidth - S.width x)) := by
      have htop_step : S.step.top = S.top := by rw [hstep_eq]
      have hsum' : (S.step.top.dropLast.map S.step.width).sum = S.totalWidth - S.width x := by
        rw [hstep_eq]; dsimp only; rw [map_update_of_notMem hx_notT, hT_sum]
      have h := locate_getLast S.step.width (htop_step.symm ▸ htop) (p := k)
        (by rw [hsum']; exact hkT_ge) (by change k < S.step.totalWidth; exact hk)
      rw [hsum'] at h; simpa only [htop_step] using h
    exact stepSpec_of_botDropLast hS htop hbot (mem_bot_dropLast_of_ne_last hS htop hbot hxy)
      (by dsimp only [x, y] at *; omega) hlocX hlocX'
      (hstart_B x (mem_bot_dropLast_of_ne_last hS htop hbot hxy))
      (by rw [hstep_eq]; exact Function.update_of_ne hxy _ _)

/-- Purely combinatorial step specification (Case 4: `x ≠ y`, `aw = bw`, equal).
Every row in the spliced `y`-window `[s₁, s₁ + bw)` moves directly into `x` and composes
through the removed suffix `[m - aw, m)`. -/
private theorem step_spec_equal [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    (htop : S.top ≠ []) (hbot : S.bot ≠ [])
    (hxy : S.top.getLast htop ≠ S.bot.getLast hbot)
    (heq_w : S.width (S.top.getLast htop) = S.width (S.bot.getLast hbot))
    {k : ℕ} (hk : k < S.step.totalWidth) :
    StepSpec S k := by
  have hstep_eq := step_of_equal htop hbot hxy heq_w
  have hstart_y := startOf_bot_getLast hS hbot
  have hT_sum := top_dropLast_sum_eq S htop
  have hm' : S.step.totalWidth = S.totalWidth - S.width (S.top.getLast htop) := by
    rw [(step_totalWidth hS htop hbot).1, heq_w, min_self]
  obtain ⟨t₁, t₂, hT_split, _, _, hy_not1, _, _⟩ :=
    nodup_split_mem (nodup_split_tail hS.1 htop).2.1 (mem_top_dropLast_of_ne_last hS htop hbot hxy)
  have hstart_B : ∀ a ∈ S.bot.dropLast, startOf S.step.bot S.step.width a = startOf S.bot S.width a :=
    fun a ha => by rw [hstep_eq]; exact (startOf_bot_eq_dropLast hbot ha).symm
  refine stepSpec_of_top_splice hS htop hbot heq_w.le (mid := [S.top.getLast htop]) hT_split
    (by rw [hstep_eq]; dsimp only; rw [hT_split, replace_middle hy_not1]; simp)
    (by rw [hstep_eq]) (fun _ => by rw [hstep_eq]) (fun _ => by rw [hstep_eq])
    (by rw [hstep_eq]; simp [heq_w]) hstart_B (by rw [hstep_eq])
    hk fun hk1_ge hk2 hloc_y hloc_mid => ?_
  set x := S.top.getLast htop
  set s₁ := (t₁.map S.width).sum
  have hloc' : locate S.step.width S.step.top k = some (x, k - s₁) := by
    rw [hloc_mid]; exact locate_cons_lt _ _ _ (by rw [hstep_eq]; dsimp only; omega)
  exact stepSpec_of_composed hS htop hbot hxy (off_x := k - s₁) hloc_y (by omega) (by omega) (by omega)
    (by simp only [eval, hloc', hstart_B x (mem_bot_dropLast_of_ne_last hS htop hbot hxy)]; rfl)
    (by simp only [wordAt, hloc']; rw [hstep_eq]; simp; rfl)

/-- Unified purely combinatorial specification of one elimination step on `[0, S.step.totalWidth)`.
Summarises all four branches of `FlatSliceElim::eliminate` / `eliminate_narrow`
(`src/open/endpoint/out_scratch_flat.rs`) and `Elim::eliminate` (`src/open/endpoint.rs`): every
surviving row either stays in `[0, m')` unchanged, or jumps into the removed suffix `[m', m)` and
returns to `[0, m')` on the next step with its word extended on the left. -/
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
  · exact step_spec_selfClose hS htop hbot hxy hk
  · rcases lt_trichotomy (S.width (S.top.getLast htop)) (S.width (S.bot.getLast hbot)) with
      hlt | heq_w | hgt
    · exact step_spec_botWins hS htop hbot hxy hlt hk
    · exact step_spec_equal hS htop hbot hxy heq_w hk
    · exact step_spec_topWins hS htop hbot hxy hgt hk

/-- Main induction-step theorem: one elimination step preserves the first-return map and the
return word read along every surviving orbit.

Justifies the loop invariant of `FlatSliceElim::eliminate` / `eliminate_narrow`
(`src/open/endpoint/out_scratch_flat.rs`) and `Elim::eliminate` (`src/open/endpoint.rs`) across
any number of right-end elimination steps. -/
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
    · have ht1 := firstReturn_subset_one π L hsub hi (show _ < S.step.totalWidth by omega)
      exact ⟨by rw [(h1 hret).1, hev_i, ← ht1.2.1],
        by rw [(h1 hret).2, h.wordAt_eq i hi_m, ← ht1.2.2]⟩
    · have ⟨hev2_lt, hstep_ev, hstep_wd⟩ := h2 (not_lt.mp hret)
      set y := firstReturn π (activePrefix n S.totalWidth) ⟨i, hi_m⟩
      have hy_ev := h.eval_eq y.val y.2
      have ht2 := firstReturn_subset_two π L hsub hi
        (show ¬ y.val.val < S.step.totalWidth by omega)
        (show (firstReturn π (activePrefix n S.totalWidth) y).val.val < S.step.totalWidth by
          rw [← hy_ev, ← hev_i]; exact hev2_lt)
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
  have hm' : S.step.totalWidth = S.totalWidth - S.width (S.top.getLast htop) := by
    rw [(step_totalWidth hS htop hbot).1, ← heq, min_self]
  have hT_sum : (S.top.dropLast.map S.width).sum = S.step.totalWidth := by
    rw [top_dropLast_sum_eq S htop, hm']
  have hloc : locate S.width S.top p = some (S.top.getLast htop, p - S.step.totalWidth) := by
    rw [← hT_sum]; exact locate_getLast S.width htop (by rw [hT_sum]; exact hlo) hhi
  have hstart_x : startOf S.bot S.width (S.top.getLast htop) = S.step.totalWidth := by
    rw [heq, startOf_bot_getLast hS hbot, ← heq, hm']
  exact ⟨by simp only [eval, hloc, hstart_x]; omega, by simp [wordAt, hloc]⟩

/-- Self-closing step: when the two right-end pieces coincide (`x = y`), every row `i` in the
popped suffix `[S.step.totalWidth, S.totalWidth)` is a fixed point of the active first-return
map, so `S.word x` is the complete orbit word of `i` under `π` with length
`Function.minimalPeriod π i`. Models the self-closing branch (`top_end == bot_end`) of
`FlatSliceElim::eliminate` / `eliminate_narrow` (`src/open/endpoint/out_scratch_flat.rs`). -/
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
  have hT_sum := top_dropLast_sum_eq S htop
  have hB_sum := bot_dropLast_sum_eq hS hbot
  have hdrop := (step_totalWidth hS htop hbot).1
  have hy_in_T := mem_top_dropLast_of_ne_last hS htop hbot hne
  have hle_y := startOf_add_width_le S.width hT_nd hy_in_T
  rw [← startOf_append_of_mem S.width (l₂ := [S.top.getLast htop]) hy_in_T, ← htop_eq] at hle_y
  set x := S.top.getLast htop
  set y := S.bot.getLast hbot
  have hloc_bot : locate S.width S.bot p = some (y, p - (S.totalWidth - S.width y)) := by
    rw [← hB_sum]
    exact locate_getLast S.width hbot (by rw [hB_sum]; omega)
      (by change p < S.flip.totalWidth; rw [totalWidth_flip hS]; exact hhi)
  have hpre_eq : S.flip.eval p = startOf S.top S.width y + (p - (S.totalWidth - S.width y)) := by
    simp [eval, flip, hloc_bot]
  have hpre_lt : S.flip.eval p < S.step.totalWidth := by omega
  have hloc_pre : locate S.width S.top (S.flip.eval p) =
      some (y, p - (S.totalWidth - S.width y)) := by
    rw [hpre_eq]
    exact locate_startOf_add S.width hS.1 (hS.2.2.1.mem_iff.mpr (List.getLast_mem hbot))
      (show p - (S.totalWidth - S.width y) < S.width y by omega)
  have hwd_pre : S.wordAt (S.flip.eval p) = S.word y := by simp [wordAt, hloc_pre]
  have heval_pre : S.eval (S.flip.eval p) = p := by
    simpa [flip] using eval_flip_eval hS.flip (k := p) (by rw [totalWidth_flip hS]; exact hhi)
  have hloc_p : locate S.width S.top p = some (x, p - (S.totalWidth - S.width x)) := by
    rw [← hT_sum]; exact locate_getLast S.width htop (by rw [hT_sum]; omega) hhi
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
