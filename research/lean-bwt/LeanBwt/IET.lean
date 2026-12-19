module

public import Mathlib.Data.List.SplitBy
public import LeanBwt.BWT

/-!
# Discrete Interval Exchange with Words and LF as an IET

## Role in the proof

The reference algorithm in `LeanBwt.BWT` acts row-by-row on `Fin n`. To operate on runs rather than
individual rows, this module lifts `LF` to a discrete interval exchange transformation carrying
return words (`WordIET`).

1. **Piecewise tilings (`locate`, `startOf`)**: an ordered list of distinct pieces with positive
   widths tiles `[0, m)` into contiguous intervals `[startOf a, startOf a + width a)`.
2. **Word-carrying interval exchanges (`WordIET`, `WordIET.eval`, `WordIET.wordAt`, `WordIET.flip`)**:
   a `WordIET` pairs a domain order `top` with an image order `bot` (a permutation of the same
   active pieces), mapping each row at offset `off` inside piece `a` in `top` to the same offset
   `off` inside `a` in `bot`, while carrying a forward-order excursion word `word a`. Swapping
   `top` and `bot` (`flip`) gives the exact inverse exchange (`eval_flip_eval`), mirroring the
   paired top/bottom piece layout of `FlatSliceElim` (`src/open/endpoint/out_scratch_flat.rs`) and
   `Elim` (`src/open/endpoint.rs`).
3. **Initial run construction (`WordIET.ofColumn`)**: splitting `L` into maximal equal-symbol runs
   (`List.splitBy`) gives `top = [0, …, r - 1]`, stably sorting the runs by symbol (`Tuple.sort`)
   gives `bot`, and each run carries its run length and singleton word `[sym]`. This corresponds
   to run extraction (`maximal` / `each_run` in `src/open.rs`) and initial bottom-order placement
   (`assign_bottom` in `src/open/endpoint/out_scratch_flat.rs`).
4. **LF is the interval exchange over runs (`ofColumn_eval_eq_lf`)**: for any row `i` at offset
   `off` inside run `k`, `startOf bot k` counts all rows in runs preceding `k` in symbol-sorted
   order (`ofColumn_startOf_bot_eq_card_precedes`), and adding `off` counts the earlier rows in
   run `k` itself. By `ofColumn_lf_predecessors_partition` these two disjoint sets equal the exact
   counting-sort predecessor set of `lf_val_eq_count`, proving `(ofColumn L).eval i = (lf L i).val`.
-/

@[expose] public section

namespace LeanBwt

/-- Locate the unique piece and intra-piece offset containing row `k` in an ordered tiling. -/
def locate {ι : Type*} (width : ι → ℕ) : List ι → ℕ → Option (ι × ℕ)
  | [], _ => none
  | a :: as, k => if k < width a then some (a, k) else locate width as (k - width a)

/-- The starting coordinate of piece `a` in an ordered tiling `order`. -/
def startOf {ι : Type*} [DecidableEq ι] (order : List ι) (width : ι → ℕ) (a : ι) : ℕ :=
  ((order.takeWhile (· ≠ a)).map width).sum

section Tiling

variable {ι : Type*}

/-- `locate` distributes cleanly across list concatenation `++`. -/
theorem locate_append (width : ι → ℕ) (l₁ l₂ : List ι) (k : ℕ) :
    locate width (l₁ ++ l₂) k =
      if k < (l₁.map width).sum then locate width l₁ k
      else locate width l₂ (k - (l₁.map width).sum) := by
  induction l₁ generalizing k with
  | nil => simp
  | cons a as ih =>
    simp only [List.cons_append, locate, List.map_cons, List.sum_cons]
    split_ifs with h1 h2
    · rfl
    · omega
    · rw [ih]; split_ifs with h3
      · rfl
      · omega
    · rw [ih]; split_ifs with h3
      · omega
      · congr 1; omega

/-- `locate` returns `none` iff `k` is at least the total tiled width. -/
theorem locate_eq_none_iff (width : ι → ℕ) (l : List ι) (k : ℕ) :
    locate width l k = none ↔ (l.map width).sum ≤ k := by
  induction l generalizing k with
  | nil => simp [locate]
  | cons a as ih =>
    simp only [locate, List.map_cons, List.sum_cons]
    split_ifs with h
    · constructor
      · intro hnone; cases hnone
      · omega
    · rw [ih]; omega

/-- `startOf` on `a :: as` unfolds by comparing against `a`. -/
theorem startOf_cons [DecidableEq ι] (width : ι → ℕ) (b : ι) (bs : List ι) (a : ι) :
    startOf (b :: bs) width a = if b = a then 0 else width b + startOf bs width a := by
  unfold startOf
  by_cases h : b = a
  · subst h; simp
  · simp [h]

/-- `startOf` for the first occurrence of `a` after a prefix `l₁` not containing `a`. -/
theorem startOf_append_of_notMem [DecidableEq ι] (width : ι → ℕ) {l₁ l₂ : List ι} {a : ι}
    (h : a ∉ l₁) :
    startOf (l₁ ++ l₂) width a = (l₁.map width).sum + startOf l₂ width a := by
  induction l₁ with
  | nil => simp [startOf]
  | cons b bs ih =>
    have hba : b ≠ a := fun hEq => h (by simp [hEq])
    have hbs : a ∉ bs := fun hmem => h (List.mem_cons_of_mem b hmem)
    rw [List.cons_append, startOf_cons, ite_eq_right_iff.mpr (fun h => absurd h hba),
      List.map_cons, List.sum_cons, ih hbs, Nat.add_assoc]

/-- `startOf` for `a ∈ l₁` is unaffected by appending `l₂`. -/
theorem startOf_append_of_mem [DecidableEq ι] (width : ι → ℕ) {l₁ l₂ : List ι} {a : ι}
    (h : a ∈ l₁) :
    startOf (l₁ ++ l₂) width a = startOf l₁ width a := by
  induction l₁ with
  | nil => simp at h
  | cons b bs ih =>
    rw [List.cons_append, startOf_cons, startOf_cons]
    split_ifs with hba
    · rfl
    · have hbs : a ∈ bs := (List.mem_cons.mp h).resolve_left (Ne.symm hba)
      rw [ih hbs]

/-- `startOf` of `a` in `l₁ ++ a :: l₂` when `a ∉ l₁`. -/
theorem startOf_middle [DecidableEq ι] (width : ι → ℕ) {l₁ l₂ : List ι} {a : ι} (h : a ∉ l₁) :
    startOf (l₁ ++ a :: l₂) width a = (l₁.map width).sum := by
  simp [startOf_append_of_notMem width h, startOf_cons]

/-- For a duplicate-free list `l`, `locate width l k = some (a, off)` iff `a ∈ l`,
`off < width a`, and `k = startOf l width a + off`. -/
theorem locate_eq_some_iff [DecidableEq ι] (width : ι → ℕ) {l : List ι} (hnd : l.Nodup)
    (k : ℕ) (a : ι) (off : ℕ) :
    locate width l k = some (a, off) ↔ a ∈ l ∧ off < width a ∧ k = startOf l width a + off := by
  induction l generalizing k with
  | nil => simp [locate]
  | cons b bs ih =>
    have ⟨hb_notMem, hnd_bs⟩ := List.nodup_cons.mp hnd
    simp only [locate, startOf_cons]
    by_cases hlt : k < width b
    · simp only [hlt, ↓reduceIte]
      constructor
      · intro h
        have hba : b = a := congrArg Prod.fst (Option.some.inj h)
        have hoff : k = off := congrArg Prod.snd (Option.some.inj h)
        subst hba; subst hoff
        simp [hlt]
      · rintro ⟨hmem, hoff, hk⟩
        by_cases hba : b = a
        · subst hba
          simp at hk
          rw [hk]
        · simp [hba] at hk
          omega
    · simp only [hlt, ↓reduceIte, ih hnd_bs]
      constructor
      · rintro ⟨hmem, hoff, hk⟩
        have hba : b ≠ a := fun hEq => hb_notMem (hEq ▸ hmem)
        refine ⟨List.mem_cons_of_mem b hmem, hoff, ?_⟩
        simp [hba]; omega
      · rintro ⟨hmem, hoff, hk⟩
        by_cases hba : b = a
        · subst hba
          simp at hk
          omega
        · simp [hba] at hk
          have hmem' : a ∈ bs := (List.mem_cons.mp hmem).resolve_left (Ne.symm hba)
          have hsub : k - width b = startOf bs width a + off := by omega
          exact ⟨hmem', hoff, hsub⟩

/-- Every piece `a ∈ l` fits inside `(l.map width).sum`: `startOf l width a + width a ≤ sum`. -/
theorem startOf_add_width_le [DecidableEq ι] (width : ι → ℕ) {l : List ι} (hnd : l.Nodup)
    {a : ι} (ha : a ∈ l) : startOf l width a + width a ≤ (l.map width).sum := by
  obtain ⟨l₁, l₂, rfl⟩ := List.append_of_mem ha
  have hnot : a ∉ l₁ := by
    intro hmem
    have := List.nodup_append.mp hnd
    exact this.2.2 a hmem a (List.mem_cons_self ..) rfl
  rw [startOf_middle width hnot, List.map_append, List.sum_append, List.map_cons, List.sum_cons]
  omega

/-- A piece `a ∈ l` with positive width has `locate width l (startOf l width a + off) = some (a, off)`. -/
theorem locate_startOf_add [DecidableEq ι] (width : ι → ℕ) {l : List ι} (hnd : l.Nodup)
    {a : ι} (ha : a ∈ l) {off : ℕ} (hoff : off < width a) :
    locate width l (startOf l width a + off) = some (a, off) :=
  (locate_eq_some_iff width hnd _ a off).mpr ⟨ha, hoff, rfl⟩

/-- `startOf` equals the sum of widths of pieces strictly preceding `a` in `l`. -/
theorem startOf_eq_sum_take [DecidableEq ι] (width : ι → ℕ) {l : List ι} (hnd : l.Nodup)
    {k : ℕ} (hk : k < l.length) :
    startOf l width l[k] = ((l.take k).map width).sum := by
  have hsplit : l = l.take k ++ l[k] :: l.drop (k + 1) := by
    conv_lhs => rw [← List.take_append_drop k l]
    rw [List.drop_eq_getElem_cons hk]
  have hnot : l[k] ∉ l.take k := by
    intro hmem
    rw [hsplit] at hnd
    exact (List.nodup_append.mp hnd).2.2 l[k] hmem l[k] (List.mem_cons_self ..) rfl
  have hmid := startOf_middle width (l₁ := l.take k) (l₂ := l.drop (k + 1)) hnot
  simpa only [← hsplit] using hmid

end Tiling

/-- A discrete weighted interval exchange on rows whose pieces carry symbolic return words
in forward text order. Models the live top/bottom piece layout maintained by `FlatSliceElim`
(`src/open/endpoint/out_scratch_flat.rs`) and `Elim` (`src/open/endpoint.rs`). -/
structure WordIET (α ι : Type*) where
  /-- Domain tiling order of active pieces. -/
  top : List ι
  /-- Image tiling order of active pieces. -/
  bot : List ι
  /-- Number of rows covered by each piece. -/
  width : ι → ℕ
  /-- Forward-order word emitted across each piece's return excursion. -/
  word : ι → List α

namespace WordIET

variable {α ι : Type*}

/-- Validity of a `WordIET`: `top` and `bot` are duplicate-free permutations of the same
active pieces, and every active piece has strictly positive width. -/
def WellFormed (S : WordIET α ι) : Prop :=
  S.top.Nodup ∧ S.bot.Nodup ∧ S.top.Perm S.bot ∧ ∀ a ∈ S.top, 0 < S.width a

/-- Total number of rows tiled by `S` (the active interval length `m`). -/
def totalWidth (S : WordIET α ι) : ℕ :=
  (S.top.map S.width).sum

/-- Swap domain and image orders; this represents the inverse interval exchange (`Ψ_m`). -/
def flip (S : WordIET α ι) : WordIET α ι :=
  { S with top := S.bot, bot := S.top }

/-- Evaluate the piecewise translation of `S` at row `k` (returning `k` if `k ≥ S.totalWidth`). -/
def eval [DecidableEq ι] (S : WordIET α ι) (k : ℕ) : ℕ :=
  match locate S.width S.top k with
  | some (a, off) => startOf S.bot S.width a + off
  | none => k

/-- The return word carried by row `k` in `S` (or `[]` if `k ≥ S.totalWidth`). -/
def wordAt (S : WordIET α ι) (k : ℕ) : List α :=
  match locate S.width S.top k with
  | some (a, _) => S.word a
  | none => []

/-- `top` and `bot` tile the same total number of rows. -/
theorem totalWidth_flip {S : WordIET α ι} (hS : S.WellFormed) :
    S.flip.totalWidth = S.totalWidth :=
  (hS.2.2.1.symm.map S.width).sum_eq

/-- Swapping `top` and `bot` preserves well-formedness. -/
theorem WellFormed.flip {S : WordIET α ι} (hS : S.WellFormed) :
    S.flip.WellFormed :=
  ⟨hS.2.1, hS.1, hS.2.2.1.symm, fun a ha => hS.2.2.2 a (hS.2.2.1.mem_iff.mpr ha)⟩

/-- Evaluating a well-formed `WordIET` maps `[0, S.totalWidth)` into `[0, S.totalWidth)`. -/
theorem eval_lt [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    {k : ℕ} (hk : k < S.totalWidth) : S.eval k < S.totalWidth := by
  unfold eval
  cases hloc : locate S.width S.top k with
  | none =>
    have hge := (locate_eq_none_iff S.width S.top k).mp hloc
    exact absurd hk (not_lt.mpr hge)
  | some p =>
    obtain ⟨a, off⟩ := p
    obtain ⟨ha, hoff, _⟩ := (locate_eq_some_iff S.width hS.1 k a off).mp hloc
    have hbot : a ∈ S.bot := hS.2.2.1.mem_iff.mp ha
    have hle := startOf_add_width_le S.width hS.2.1 hbot
    have hsum : (S.bot.map S.width).sum = S.totalWidth := totalWidth_flip hS
    dsimp only
    omega

/-- Evaluating `S.flip` after `S` is the identity on `[0, S.totalWidth)`. -/
theorem eval_flip_eval [DecidableEq ι] {S : WordIET α ι} (hS : S.WellFormed)
    {k : ℕ} (hk : k < S.totalWidth) : S.flip.eval (S.eval k) = k := by
  unfold eval
  cases hloc : locate S.width S.top k with
  | none =>
    have hge := (locate_eq_none_iff S.width S.top k).mp hloc
    exact absurd hk (not_lt.mpr hge)
  | some p =>
    obtain ⟨a, off⟩ := p
    obtain ⟨ha, hoff, hk_eq⟩ := (locate_eq_some_iff S.width hS.1 k a off).mp hloc
    have hbot : a ∈ S.bot := hS.2.2.1.mem_iff.mp ha
    have hloc' : locate S.width S.bot (startOf S.bot S.width a + off) = some (a, off) :=
      locate_startOf_add S.width hS.2.1 hbot hoff
    simp [flip, hloc', hk_eq]

/-- The bijection `Equiv.Perm (Fin S.totalWidth)` induced by a well-formed `WordIET`. -/
def toPerm [DecidableEq ι] (S : WordIET α ι) (hS : S.WellFormed) :
    Equiv.Perm (Fin S.totalWidth) where
  toFun i := ⟨S.eval i.val, eval_lt hS i.isLt⟩
  invFun i := ⟨S.flip.eval i.val, by
    have h1 : i.val < S.flip.totalWidth := by rw [totalWidth_flip hS]; exact i.isLt
    have h2 : S.flip.eval i.val < S.flip.totalWidth := eval_lt hS.flip h1
    rwa [totalWidth_flip hS] at h2⟩
  left_inv i := Fin.ext (eval_flip_eval hS i.isLt)
  right_inv i := Fin.ext (by
    have := eval_flip_eval hS.flip (k := i.val) (by rw [totalWidth_flip hS]; exact i.isLt)
    simpa [WordIET.flip] using this)

/-- Build the initial run-based `WordIET` of a column `L : Fin n → α`:
- pieces `0, …, r - 1` are the maximal equal-symbol runs of `L` (`List.splitBy`),
- `top` is `[0, …, r - 1]` (column order),
- `bot` is the runs stably sorted by their symbol (`Tuple.sort`),
- each piece carries its run length and singleton word `[sym]`.

Corresponds to maximal-run extraction (`maximal` / `each_run` in `src/open.rs`) together with
initial bottom-order construction (`assign_bottom` in `src/open/endpoint/out_scratch_flat.rs`). -/
noncomputable def ofColumn {n : ℕ} [LinearOrder α] (L : Fin n → α) : WordIET α ℕ :=
  let runs := (List.ofFn L).splitBy fun a b => decide (a = b)
  let r := runs.length
  let sym : Fin r → α := fun i =>
    runs[i].head (List.ne_nil_of_mem_splitBy (List.getElem_mem i.isLt))
  { top := List.range r
    bot := (List.finRange r).map fun i => (Tuple.sort sym i).val
    width := fun k => if hk : k < r then runs[k].length else 0
    word := fun k => if hk : k < r then [sym ⟨k, hk⟩] else [] }

/-- Every element in a run produced by `List.splitBy (decide (· = ·))` equals its head. -/
private theorem mem_splitBy_eq_head [DecidableEq α] {l m : List α}
    (hm : m ∈ l.splitBy fun a b => decide (a = b)) (hne : m ≠ []) :
    ∀ x ∈ m, x = m.head hne := by
  have hch := List.isChain_of_mem_splitBy hm
  clear hm
  rcases m with _ | ⟨a, t⟩
  · exact absurd rfl hne
  · induction t generalizing a with
    | nil => simp
    | cons d ds ih =>
      have ⟨hcd, htail⟩ := List.isChain_cons_cons.mp hch
      have heq : a = d := of_decide_eq_true hcd
      subst heq
      intro x hx
      rcases List.mem_cons.mp hx with rfl | hx'
      · rfl
      · exact ih a (List.cons_ne_nil _ _) htail x hx'

/-- Indexing into a flattened list of lists via `locate`. -/
private theorem getElem_flatten_of_locate {l : List (List α)} {k idx off : ℕ}
    (hloc : locate (fun i => if hi : i < l.length then l[i].length else 0)
      (List.range l.length) k = some (idx, off)) :
    ∃ (hidx : idx < l.length) (hoff : off < l[idx].length) (hk : k < l.flatten.length),
      l.flatten[k]'hk = l[idx][off] := by
  obtain ⟨hmem, hoff, hk_eq⟩ := (locate_eq_some_iff _ List.nodup_range k idx off).mp hloc
  have hidx : idx < l.length := List.mem_range.mp hmem
  have hoff' : off < l[idx].length := by simpa [hidx] using hoff
  have hstart : startOf (List.range l.length)
      (fun i => if hi : i < l.length then l[i].length else 0) idx =
      ((l.take idx).map List.length).sum := by
    have hidx_len : idx < (List.range l.length).length := by simp [hidx]
    have h1 := startOf_eq_sum_take
      (fun i => if hi : i < l.length then l[i].length else 0) List.nodup_range hidx_len
    rw [List.getElem_range hidx_len, List.take_range, Nat.min_eq_left hidx.le] at h1
    rw [h1]; congr 1
    apply List.ext_getElem
    · simp [Nat.min_eq_left hidx.le]
    · intro j hj _
      have hj' : j < idx := by simpa using hj
      simp [lt_trans hj' hidx]
  have hflat : l.flatten = (l.take idx).flatten ++ l[idx] ++ (l.drop (idx + 1)).flatten := by
    have hsplit : l = l.take idx ++ l[idx] :: l.drop (idx + 1) := by
      conv_lhs => rw [← List.take_append_drop idx l]
      rw [List.drop_eq_getElem_cons hidx]
    simpa only [List.flatten_append, List.flatten_cons, ← List.append_assoc] using
      congrArg List.flatten hsplit
  have hk_val : k = (l.take idx).flatten.length + off := by
    rw [hk_eq, hstart, List.length_flatten]
  have hk_lt : k < l.flatten.length := by
    rw [hflat, List.length_append, List.length_append]; omega
  refine ⟨hidx, hoff', hk_lt, ?_⟩
  have h1 : ((l.take idx).flatten ++ l[idx] ++ (l.drop (idx + 1)).flatten)[k]'(hflat ▸ hk_lt) =
      l[idx][off] := by
    rw [List.getElem_append_left (by rw [List.length_append]; omega),
      List.getElem_append_right (by omega)]
    congr 1; omega
  exact (by congr 1 : l.flatten[k]'hk_lt = _).trans h1

/-- `ofColumn L` is a well-formed `WordIET`. -/
theorem ofColumn_wellFormed {n : ℕ} [LinearOrder α] (L : Fin n → α) :
    (ofColumn L).WellFormed := by
  let runs := (List.ofFn L).splitBy fun a b => decide (a = b)
  let r := runs.length
  let sym : Fin r → α := fun i =>
    runs[i].head (List.ne_nil_of_mem_splitBy (List.getElem_mem i.isLt))
  have htop_nd : (List.range r).Nodup := List.nodup_range
  have hbot_nd : ((List.finRange r).map fun i => (Tuple.sort sym i).val).Nodup := by
    refine List.Nodup.map ?_ (List.nodup_finRange r)
    intro a b h
    exact (Tuple.sort sym).injective (Fin.ext h)
  have hperm : (List.range r).Perm ((List.finRange r).map fun i => (Tuple.sort sym i).val) := by
    refine (List.perm_ext_iff_of_nodup htop_nd hbot_nd).mpr fun k => ?_
    simp only [List.mem_range, List.mem_map, List.mem_finRange, true_and]
    constructor
    · intro hk
      exact ⟨(Tuple.sort sym).symm ⟨k, hk⟩, by simp⟩
    · rintro ⟨i, rfl⟩
      exact (Tuple.sort sym i).isLt
  refine ⟨htop_nd, hbot_nd, hperm, ?_⟩
  intro a ha
  have har : a < r := List.mem_range.mp ha
  change 0 < (if hk : a < r then runs[a].length else 0)
  simp only [har, ↓reduceDIte]
  exact List.length_pos_iff.mpr (List.ne_nil_of_mem_splitBy (List.getElem_mem har))

/-- The total width of `ofColumn L` equals the block length `n`. -/
theorem ofColumn_totalWidth {n : ℕ} [LinearOrder α] (L : Fin n → α) :
    (ofColumn L).totalWidth = n := by
  let runs := (List.ofFn L).splitBy fun a b => decide (a = b)
  have hmap : (List.range runs.length).map
      (fun k => if hk : k < runs.length then runs[k].length else 0) = runs.map List.length := by
    apply List.ext_getElem
    · simp
    · intro i hi _
      have hi' : i < runs.length := by simpa using hi
      simp [hi']
  change ((List.range runs.length).map
    (fun k => if hk : k < runs.length then runs[k].length else 0)).sum = n
  rw [hmap, ← List.length_flatten, List.flatten_splitBy, List.length_ofFn]

/-- Every active piece of `ofColumn L` carries a non-empty word (length 1). -/
theorem ofColumn_word_pos {n : ℕ} [LinearOrder α] (L : Fin n → α)
    {a : ℕ} (ha : a ∈ (ofColumn L).top) : 0 < ((ofColumn L).word a).length := by
  let runs := (List.ofFn L).splitBy fun a b => decide (a = b)
  have har : a < runs.length := List.mem_range.mp ha
  change 0 < (if hk : a < runs.length then [_] else []).length
  simp [har]

/-- The maximal equal-symbol runs of a column `L : Fin n → α`. -/
private abbrev columnRuns {n : ℕ} [LinearOrder α] (L : Fin n → α) : List (List α) :=
  (List.ofFn L).splitBy fun a b => decide (a = b)

/-- The constant symbol carried by run `u` of `L`. -/
private abbrev columnRunSym {n : ℕ} [LinearOrder α] (L : Fin n → α)
    (u : Fin (columnRuns L).length) : α :=
  (columnRuns L)[u].head (List.ne_nil_of_mem_splitBy (List.getElem_mem u.isLt))

/-- Helper: every row `j` in run `k` of `ofColumn L` has `L j = columnRunSym L ⟨k, hk⟩`. -/
private theorem ofColumn_locate_sym {n : ℕ} [LinearOrder α] (L : Fin n → α) (j : Fin n)
    {k off : ℕ} (hloc : locate (ofColumn L).width (ofColumn L).top j.val = some (k, off)) :
    ∃ (hk : k < (columnRuns L).length), off < (columnRuns L)[k].length ∧
      L j = columnRunSym L ⟨k, hk⟩ := by
  obtain ⟨hk, hoff, hj_flat, hget⟩ := getElem_flatten_of_locate (l := columnRuns L) hloc
  have hflat : (columnRuns L).flatten = List.ofFn L := List.flatten_splitBy _ _
  have hLj : L j = (columnRuns L).flatten[j.val]'hj_flat := by
    have h1 : (List.ofFn L)[j.val]'(by simp) = L j := List.getElem_ofFn _
    have h2 : (columnRuns L).flatten[j.val]'hj_flat = (List.ofFn L)[j.val]'(by simp) := by
      congr 1
    exact (h2.trans h1).symm
  have hmem : (columnRuns L)[k][off] ∈ (columnRuns L)[k] := List.getElem_mem hoff
  have heq := mem_splitBy_eq_head (List.getElem_mem hk)
    (List.ne_nil_of_mem_splitBy (List.getElem_mem hk)) _ hmem
  exact ⟨hk, hoff, by rw [hLj, hget, heq]; rfl⟩

/-- Every row `i` of `ofColumn L` carries the singleton word `[L i]`. -/
theorem ofColumn_wordAt {n : ℕ} [LinearOrder α] (L : Fin n → α) (i : Fin n) :
    (ofColumn L).wordAt i.val = [L i] := by
  unfold wordAt
  cases hloc : locate (ofColumn L).width (ofColumn L).top i.val with
  | none =>
    have hge := (locate_eq_none_iff _ _ _).mp hloc
    have htw : ((ofColumn L).top.map (ofColumn L).width).sum = n := ofColumn_totalWidth L
    omega
  | some p =>
    obtain ⟨k, off⟩ := p
    obtain ⟨hk, _, hsym⟩ := ofColumn_locate_sym L i hloc
    change (if h : k < _ then [columnRunSym L ⟨k, h⟩] else []) = [L i]
    simp [hk, hsym]

/-- The set of rows `j : Fin n` lying inside run `k` of `ofColumn L`. -/
private noncomputable abbrev runRows {n : ℕ} [LinearOrder α] (L : Fin n → α) (k : ℕ) :
    Finset (Fin n) :=
  Finset.univ.filter fun j : Fin n =>
    (locate (ofColumn L).width (ofColumn L).top j.val).map Prod.fst = some k

/-- Run `m` precedes run `k` in `(ofColumn L).bot`: either its symbol is strictly smaller, or
it carries the same symbol and occurs earlier in the column. -/
private abbrev precedesRun {n : ℕ} [LinearOrder α] (L : Fin n → α) (k : ℕ)
    (hk : k < (columnRuns L).length) (m : ℕ) : Prop :=
  if hm : m < (columnRuns L).length then
    columnRunSym L ⟨m, hm⟩ < columnRunSym L ⟨k, hk⟩ ∨
    (columnRunSym L ⟨m, hm⟩ = columnRunSym L ⟨k, hk⟩ ∧ m < k)
  else False

/-- The number of indices `j : Fin n` in a contiguous half-open interval `[lo, lo + len)` is `len`. -/
private theorem card_filter_interval {n lo len : ℕ} (hle : lo + len ≤ n) :
    (Finset.univ.filter fun j : Fin n => lo ≤ j.val ∧ j.val < lo + len).card = len := by
  have hbij :
      (Finset.univ.filter fun j : Fin n => lo ≤ j.val ∧ j.val < lo + len).card =
      (Finset.range len).card := by
    refine Finset.card_bij (fun j _ => j.val - lo)
      (fun j hj => ?_) (fun j₁ hj₁ j₂ hj₂ hEq => ?_) (fun d hd => ?_)
    · simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hj
      rw [Finset.mem_range]; omega
    · simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hj₁ hj₂
      exact Fin.ext (by omega)
    · rw [Finset.mem_range] at hd
      refine ⟨⟨lo + d, by omega⟩, ?_, by simp⟩
      simp only [Finset.mem_filter, Finset.mem_univ, true_and]
      omega
  rw [hbij, Finset.card_range]

/-- Run `k` contains exactly `(ofColumn L).width k` rows. -/
private theorem card_runRows {n : ℕ} [LinearOrder α] (L : Fin n → α) {k : ℕ}
    (hk : k ∈ (ofColumn L).top) : (runRows L k).card = (ofColumn L).width k := by
  let S := ofColumn L
  have hnd : S.top.Nodup := (ofColumn_wellFormed L).1
  have hle : startOf S.top S.width k + S.width k ≤ n :=
    ofColumn_totalWidth L ▸ startOf_add_width_le S.width hnd hk
  have hset : runRows L k =
      Finset.univ.filter fun j : Fin n =>
        startOf S.top S.width k ≤ j.val ∧ j.val < startOf S.top S.width k + S.width k := by
    ext j
    simp only [runRows, Finset.mem_filter, Finset.mem_univ, true_and, Option.map_eq_some_iff,
      Prod.exists]
    constructor
    · rintro ⟨a, off, hloc, rfl⟩
      obtain ⟨_, hoff, hj⟩ := (locate_eq_some_iff S.width hnd j.val a off).mp hloc
      omega
    · rintro ⟨hlo, hhi⟩
      exact ⟨k, j.val - startOf S.top S.width k,
        (locate_eq_some_iff S.width hnd j.val k _).mpr ⟨hk, by omega, by omega⟩, rfl⟩
  rw [hset]
  exact card_filter_interval hle

/-- Distinct runs cover disjoint sets of rows. -/
private theorem pairwiseDisjoint_runRows {n : ℕ} [LinearOrder α] (L : Fin n → α) (s : Set ℕ) :
    s.PairwiseDisjoint (runRows L) := by
  intro k₁ _ k₂ _ hne
  dsimp [Function.onFun]
  rw [Finset.disjoint_left]
  intro j hj₁ hj₂
  simp only [runRows, Finset.mem_filter, Finset.mem_univ, true_and] at hj₁ hj₂
  exact hne (Option.some.inj (hj₁.symm.trans hj₂))

/-- Rows whose run satisfies `P` are the disjoint union of `runRows L k` over runs `k` satisfying `P`. -/
private theorem filter_locate_eq_biUnion_runRows {n : ℕ} [LinearOrder α] (L : Fin n → α)
    (P : ℕ → Prop) [DecidablePred P] :
    (Finset.univ.filter fun j : Fin n =>
      ((locate (ofColumn L).width (ofColumn L).top j.val).map (fun p => decide (P p.1))).getD false = true) =
    ((ofColumn L).top.filter (fun k => decide (P k))).toFinset.biUnion (runRows L) := by
  ext j
  simp only [Finset.mem_filter, Finset.mem_univ, true_and, Finset.mem_biUnion, runRows,
    List.mem_toFinset, List.mem_filter, decide_eq_true_eq]
  cases hloc : locate (ofColumn L).width (ofColumn L).top j.val with
  | none => simp
  | some p =>
    obtain ⟨k, off⟩ := p
    obtain ⟨hk_mem, _, _⟩ := (locate_eq_some_iff _ (ofColumn_wellFormed L).1 j.val k off).mp hloc
    simp only [Option.map_some, Option.getD_some, decide_eq_true_eq, Option.some.injEq]
    exact ⟨fun hPk => ⟨k, ⟨hk_mem, hPk⟩, rfl⟩, fun ⟨_, ⟨_, hPk'⟩, hEq⟩ => hEq ▸ hPk'⟩

/-- Sum of widths of a filtered subset of runs equals the number of rows landing in those runs. -/
private theorem card_filter_locate_eq_sum {n : ℕ} [LinearOrder α] (L : Fin n → α)
    (P : ℕ → Prop) [DecidablePred P] :
    (Finset.univ.filter fun j : Fin n =>
      ((locate (ofColumn L).width (ofColumn L).top j.val).map (fun p => decide (P p.1))).getD false = true).card =
    (((ofColumn L).top.filter (fun k => decide (P k))).map (ofColumn L).width).sum := by
  rw [filter_locate_eq_biUnion_runRows, Finset.card_biUnion (pairwiseDisjoint_runRows L _),
    ← List.sum_toFinset _ ((ofColumn_wellFormed L).1.filter _)]
  exact Finset.sum_congr rfl fun k hk =>
    card_runRows L (List.mem_filter.mp (List.mem_toFinset.mp hk)).1

/-- Helper: in `List.range r`, earlier pieces start strictly before later pieces. -/
private theorem startOf_range_add_width_le (w : ℕ → ℕ) {r a b : ℕ} (hab : a < b) (hbr : b < r) :
    startOf (List.range r) w a + w a ≤ startOf (List.range r) w b := by
  have ha_len : a < (List.range r).length := by simp; omega
  have hb_len : b < (List.range r).length := by simp; omega
  have hta := startOf_eq_sum_take w List.nodup_range ha_len
  have htb := startOf_eq_sum_take w List.nodup_range hb_len
  rw [List.getElem_range ha_len, List.take_range, Nat.min_eq_left (lt_trans hab hbr).le] at hta
  rw [List.getElem_range hb_len, List.take_range, Nat.min_eq_left hbr.le] at htb
  rw [hta, htb]
  conv_rhs => rw [← List.take_append_drop (a + 1) (List.range b)]
  rw [List.take_range, Nat.min_eq_left hab, List.range_succ,
    List.map_append, List.sum_append, List.map_append, List.sum_append,
    List.map_singleton, List.sum_singleton]
  omega

/-- In top (column) order, a row `j` in run `m` lies strictly before run `k`'s start iff `m < k`. -/
private theorem ofColumn_run_lt_iff {n : ℕ} [LinearOrder α] (L : Fin n → α)
    {j : Fin n} {m off_j k : ℕ}
    (hlj : locate (ofColumn L).width (ofColumn L).top j.val = some (m, off_j))
    (hk : k < (columnRuns L).length) :
    m < k ↔ j.val < startOf (ofColumn L).top (ofColumn L).width k := by
  have hwf := ofColumn_wellFormed L
  obtain ⟨hm_top, hoff_j, hj_eq⟩ := (locate_eq_some_iff _ hwf.1 j.val m off_j).mp hlj
  have hm_r : m < (columnRuns L).length := List.mem_range.mp hm_top
  constructor
  · intro hmk
    have := startOf_range_add_width_le (ofColumn L).width hmk hk
    change startOf (ofColumn L).top (ofColumn L).width m + (ofColumn L).width m ≤
      startOf (ofColumn L).top (ofColumn L).width k at this
    omega
  · intro hjlt
    by_contra hge
    rcases lt_or_eq_of_le (not_lt.mp hge) with hkm | rfl
    · have := startOf_range_add_width_le (ofColumn L).width hkm hm_r
      change startOf (ofColumn L).top (ofColumn L).width k + (ofColumn L).width k ≤
        startOf (ofColumn L).top (ofColumn L).width m at this
      omega
    · omega

/-- The runs placed before run `k` in `(ofColumn L).bot` are precisely those satisfying
`precedesRun L k hk` (strictly smaller symbol, or equal symbol and earlier run index). -/
private theorem ofColumn_bot_take_perm_precedes {n : ℕ} [LinearOrder α] (L : Fin n → α)
    {k : ℕ} (hk : k < (columnRuns L).length) :
    ((ofColumn L).bot.take (lf (columnRunSym L) ⟨k, hk⟩).val).Perm
      ((ofColumn L).top.filter fun m => decide (precedesRun L k hk m)) := by
  let sym := columnRunSym L
  let r := (columnRuns L).length
  let pos : Fin r := lf sym ⟨k, hk⟩
  have hwf := ofColumn_wellFormed L
  have hbot_eq : (ofColumn L).bot = (List.finRange r).map fun u => (Tuple.sort sym u).val := rfl
  have hbot_len : (ofColumn L).bot.length = r := by rw [hbot_eq]; simp
  refine (List.perm_ext_iff_of_nodup hwf.2.1.take (hwf.1.filter _)).mpr fun m => ?_
  simp only [List.mem_filter, decide_eq_true_eq]
  constructor
  · intro hm_take
    obtain ⟨u, hu_len, hu_eq⟩ := List.getElem_of_mem hm_take
    have hu_lt : u < pos.val := by
      rw [List.length_take, hbot_len] at hu_len
      exact lt_of_lt_of_le hu_len (Nat.min_le_left _ _)
    have hu_r : u < r := lt_trans hu_lt pos.isLt
    have hm_eq : (Tuple.sort sym ⟨u, hu_r⟩).val = m := by
      rw [List.getElem_take] at hu_eq
      simpa [hbot_eq] using hu_eq
    have hm_r : m < r := hm_eq ▸ (Tuple.sort sym ⟨u, hu_r⟩).isLt
    have hlf_m : lf sym ⟨m, hm_r⟩ = ⟨u, hu_r⟩ := by
      have hsort : Tuple.sort sym ⟨u, hu_r⟩ = ⟨m, hm_r⟩ := Fin.ext hm_eq
      rw [← hsort]; simp [lf]
    have hord := (lf_lt_lf_iff sym ⟨m, hm_r⟩ ⟨k, hk⟩).mp (hlf_m ▸ Fin.mk_lt_mk.mpr hu_lt)
    exact ⟨List.mem_range.mpr hm_r, by
      rw [precedesRun, dite_eq_left_of_eq_true (eq_true hm_r)]
      simpa [Fin.lt_def] using hord⟩
  · rintro ⟨hm_top, hprec⟩
    have hm_r : m < r := List.mem_range.mp hm_top
    rw [precedesRun, dite_eq_left_of_eq_true (eq_true hm_r)] at hprec
    have hlt_lf : lf sym ⟨m, hm_r⟩ < pos :=
      (lf_lt_lf_iff sym ⟨m, hm_r⟩ ⟨k, hk⟩).mpr (by simpa [Fin.lt_def] using hprec)
    have hu_len : (lf sym ⟨m, hm_r⟩).val < ((ofColumn L).bot.take pos.val).length := by
      rw [List.length_take, hbot_len]
      exact Nat.lt_min.mpr ⟨hlt_lf, (lf sym ⟨m, hm_r⟩).isLt⟩
    have hget : ((ofColumn L).bot.take pos.val)[(lf sym ⟨m, hm_r⟩).val]'hu_len = m := by
      rw [List.getElem_take]; simp [hbot_eq, lf]
    exact hget ▸ List.getElem_mem hu_len

/-- The starting coordinate of run `k` in `(ofColumn L).bot` equals the number of rows of `L`
lying in runs that strictly precede `k` in symbol-sorted order. -/
private theorem ofColumn_startOf_bot_eq_card_precedes {n : ℕ} [LinearOrder α] (L : Fin n → α)
    {k : ℕ} (hk : k < (columnRuns L).length) :
    startOf (ofColumn L).bot (ofColumn L).width k =
      (Finset.univ.filter fun j : Fin n =>
        ((locate (ofColumn L).width (ofColumn L).top j.val).map
          (fun q => decide (precedesRun L k hk q.1))).getD false = true).card := by
  let sym := columnRunSym L
  let r := (columnRuns L).length
  let pos : Fin r := lf sym ⟨k, hk⟩
  have hbot_eq : (ofColumn L).bot = (List.finRange r).map fun u => (Tuple.sort sym u).val := rfl
  have hpos_len : pos.val < (ofColumn L).bot.length := by rw [hbot_eq]; simp [pos.isLt]
  have hbot_get : (ofColumn L).bot[pos.val]'hpos_len = k := by simp [hbot_eq, pos, lf]
  calc
    startOf (ofColumn L).bot (ofColumn L).width k
        = (((ofColumn L).bot.take pos.val).map (ofColumn L).width).sum := by
          have h := startOf_eq_sum_take (ofColumn L).width (ofColumn_wellFormed L).2.1 hpos_len
          rwa [hbot_get] at h
    _ = (((ofColumn L).top.filter fun m => decide (precedesRun L k hk m)).map
          (ofColumn L).width).sum :=
          ((ofColumn_bot_take_perm_precedes L hk).map (ofColumn L).width).sum_eq
    _ = _ := (card_filter_locate_eq_sum L (precedesRun L k hk)).symm

/-- The LF predecessors of row `i` (located in run `k` at offset `off`) partition disjointly into:
1. all rows lying in runs strictly preceding `k` in `(ofColumn L).bot`, and
2. the `off` earlier rows inside run `k` itself (`startOf k ≤ j < i`). -/
private theorem ofColumn_lf_predecessors_partition {n : ℕ} [LinearOrder α] (L : Fin n → α)
    {i : Fin n} {k off : ℕ}
    (hloc : locate (ofColumn L).width (ofColumn L).top i.val = some (k, off))
    (hk : k < (columnRuns L).length) :
    let precRows := Finset.univ.filter fun j : Fin n =>
      ((locate (ofColumn L).width (ofColumn L).top j.val).map
        (fun q => decide (precedesRun L k hk q.1))).getD false = true
    let sameRunBefore := Finset.univ.filter fun j : Fin n =>
      startOf (ofColumn L).top (ofColumn L).width k ≤ j.val ∧ j.val < i.val
    Disjoint precRows sameRunBefore ∧
    precRows ∪ sameRunBefore =
      (Finset.univ.filter fun j : Fin n => L j < L i) ∪
      (Finset.univ.filter fun j : Fin n => L j = L i ∧ j < i) := by
  have hwf := ofColumn_wellFormed L
  have htw : ((ofColumn L).top.map (ofColumn L).width).sum = n := ofColumn_totalWidth L
  obtain ⟨hk_top, hoff, hi_eq⟩ := (locate_eq_some_iff _ hwf.1 i.val k off).mp hloc
  obtain ⟨_, _, hLi⟩ := ofColumn_locate_sym L i hloc
  have hloc_same : ∀ {j : Fin n},
      startOf (ofColumn L).top (ofColumn L).width k ≤ j.val → j.val < i.val →
      locate (ofColumn L).width (ofColumn L).top j.val =
        some (k, j.val - startOf (ofColumn L).top (ofColumn L).width k) := fun {j} hlo hhi => by
    have h := locate_startOf_add (ofColumn L).width hwf.1 hk_top
      (off := j.val - startOf (ofColumn L).top (ofColumn L).width k) (by omega)
    rwa [Nat.add_sub_of_le hlo] at h
  refine ⟨?_, ?_⟩
  · rw [Finset.disjoint_filter]
    intro j _ hlocP ⟨hlo, hhi⟩
    rw [hloc_same hlo hhi] at hlocP
    simp only [Option.map_some, Option.getD_some, decide_eq_true_eq, precedesRun] at hlocP
    rw [dite_eq_left_of_eq_true (eq_true hk)] at hlocP
    rcases hlocP with hlt | ⟨_, hkk⟩ <;> exact lt_irrefl _ ‹_›
  · ext j
    simp only [Finset.mem_union, Finset.mem_filter, Finset.mem_univ, true_and, Fin.lt_def]
    cases hlj : locate (ofColumn L).width (ofColumn L).top j.val with
    | none => exact absurd ((locate_eq_none_iff _ _ _).mp hlj) (by omega)
    | some q =>
      obtain ⟨m, off_j⟩ := q
      obtain ⟨hm_r, _, hLj⟩ := ofColumn_locate_sym L j hlj
      have hord_mk := ofColumn_run_lt_iff L hlj hk
      simp only [Option.map_some, Option.getD_some, decide_eq_true_eq, precedesRun]
      rw [dite_eq_left_of_eq_true (eq_true hm_r)]
      constructor
      · rintro ((hlt | ⟨heq, hmk⟩) | ⟨hlo, hhi⟩)
        · exact Or.inl (by rw [hLj, hLi]; exact hlt)
        · exact Or.inr ⟨by rw [hLj, hLi]; exact heq, lt_of_lt_of_le (hord_mk.mp hmk) (by omega)⟩
        · have hmk : m = k := congrArg Prod.fst (Option.some.inj (hlj.symm.trans (hloc_same hlo hhi)))
          subst hmk
          exact Or.inr ⟨by rw [hLj, hLi], hhi⟩
      · rintro (hlt | ⟨heq, hji⟩)
        · exact Or.inl (Or.inl (by rwa [← hLj, ← hLi]))
        · by_cases hlt_s : j.val < startOf (ofColumn L).top (ofColumn L).width k
          · exact Or.inl (Or.inr ⟨by rwa [← hLj, ← hLi], hord_mk.mpr hlt_s⟩)
          · exact Or.inr ⟨not_lt.mp hlt_s, hji⟩

/-- LF is the interval exchange over maximal runs: evaluating `WordIET.ofColumn L` agrees with
`lf L` on every row `i : Fin n`.

Justifies initialising the run-level eliminator (`induced_out_scratch_flat_with` / `assign_bottom`
in `src/open/endpoint/out_scratch_flat.rs`, and `induced_with` in `src/open/endpoint.rs`) from the
maximal equal-symbol runs produced by `maximal` / `each_run` (`src/open.rs`) without ever
materialising a row-level LF table. -/
theorem ofColumn_eval_eq_lf {n : ℕ} [LinearOrder α] (L : Fin n → α) (i : Fin n) :
    (ofColumn L).eval i.val = (lf L i).val := by
  have hwf := ofColumn_wellFormed L
  have htw : ((ofColumn L).top.map (ofColumn L).width).sum = n := ofColumn_totalWidth L
  cases hloc : locate (ofColumn L).width (ofColumn L).top i.val with
  | none => exact absurd ((locate_eq_none_iff _ _ _).mp hloc) (by omega)
  | some p =>
    obtain ⟨k, off⟩ := p
    obtain ⟨_, hoff, hi_eq⟩ := (locate_eq_some_iff _ hwf.1 i.val k off).mp hloc
    obtain ⟨hk, _, _⟩ := ofColumn_locate_sym L i hloc
    set precRows : Finset (Fin n) := Finset.univ.filter fun j : Fin n =>
      ((locate (ofColumn L).width (ofColumn L).top j.val).map
        (fun q => decide (precedesRun L k hk q.1))).getD false = true
    set sameRunBefore : Finset (Fin n) := Finset.univ.filter fun j : Fin n =>
      startOf (ofColumn L).top (ofColumn L).width k ≤ j.val ∧ j.val < i.val
    have ⟨hdisj_parts, hunion_eq⟩ := ofColumn_lf_predecessors_partition L hloc hk
    have hsame_card : sameRunBefore.card = off := by
      simpa [sameRunBefore, hi_eq] using card_filter_interval (n := n)
        (lo := startOf (ofColumn L).top (ofColumn L).width k) (len := off) (by omega)
    have hdisj_lf : Disjoint
        (Finset.univ.filter fun j : Fin n => L j < L i)
        (Finset.univ.filter fun j : Fin n => L j = L i ∧ j < i) := by
      rw [Finset.disjoint_filter]
      intro j _ hlt ⟨heq, _⟩; exact hlt.ne heq
    calc
      (ofColumn L).eval i.val
          = startOf (ofColumn L).bot (ofColumn L).width k + off := by simp [eval, hloc]
      _ = precRows.card + sameRunBefore.card := by
          rw [ofColumn_startOf_bot_eq_card_precedes L hk, hsame_card]
      _ = (precRows ∪ sameRunBefore).card := (Finset.card_union_of_disjoint hdisj_parts).symm
      _ = ((Finset.univ.filter fun j : Fin n => L j < L i) ∪
            (Finset.univ.filter fun j : Fin n => L j = L i ∧ j < i)).card := by rw [hunion_eq]
      _ = (Finset.univ.filter fun j : Fin n => L j < L i).card +
          (Finset.univ.filter fun j : Fin n => L j = L i ∧ j < i).card :=
          Finset.card_union_of_disjoint hdisj_lf
      _ = (lf L i).val := (lf_val_eq_count L i).symm

end WordIET

end LeanBwt
