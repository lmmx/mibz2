module

public import Mathlib.Data.List.SplitBy
public import LeanBwt.BWT

/-!
# Discrete Interval Exchange with Words and LF as an IET

A discrete interval exchange transformation (IET) on `[0, m)` partitions the rows into
labelled pieces placed in a `top` (domain) order and a `bot` (image) order, each piece
carrying a positive `width` and a symbolic `word : List α`.

We construct `WordIET.ofColumn L` from the maximal equal-symbol runs of `L` (via Mathlib's
`List.splitBy` and `Tuple.sort`) and prove that its induced permutation is identically `lf L`.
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
in forward text order. -/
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

/-- Swap domain and image orders; this represents the inverse interval exchange. -/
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
- each piece carries its run length and singleton word `[sym]`. -/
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

/-- Helper: every row `j` in run `k` of `ofColumn L` has `L j = sym k`. -/
private theorem ofColumn_locate_sym {n : ℕ} [LinearOrder α] (L : Fin n → α) (j : Fin n)
    {k off : ℕ} (hloc : locate (ofColumn L).width (ofColumn L).top j.val = some (k, off)) :
    let runs := (List.ofFn L).splitBy fun a b => decide (a = b)
    ∃ (hk : k < runs.length), off < runs[k].length ∧
      L j = runs[k].head (List.ne_nil_of_mem_splitBy (List.getElem_mem hk)) := by
  intro runs
  obtain ⟨hk, hoff, hj_flat, hget⟩ := getElem_flatten_of_locate (l := runs) hloc
  have hflat : runs.flatten = List.ofFn L := List.flatten_splitBy _ _
  have hLj : L j = runs.flatten[j.val]'hj_flat := by
    have h1 : (List.ofFn L)[j.val]'(by simp) = L j := List.getElem_ofFn _
    have h2 : runs.flatten[j.val]'hj_flat = (List.ofFn L)[j.val]'(by simp) := by
      congr 1
    exact (h2.trans h1).symm
  have hmem : runs[k][off] ∈ runs[k] := List.getElem_mem hoff
  have heq := mem_splitBy_eq_head (List.getElem_mem hk)
    (List.ne_nil_of_mem_splitBy (List.getElem_mem hk)) _ hmem
  exact ⟨hk, hoff, by rw [hLj, hget, heq]⟩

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
    change (if h : k < _ then [_] else []) = [L i]
    simp [hk, hsym]

/-- Sum of `f` over a duplicate-free list equals the `Finset.sum` over `l.toFinset`. -/
private theorem list_map_sum_eq_toFinset_sum [DecidableEq ι] {l : List ι} (hnd : l.Nodup)
    (f : ι → ℕ) : (l.map f).sum = ∑ k ∈ l.toFinset, f k := by
  induction l with
  | nil => simp
  | cons a as ih =>
    have ⟨ha_notMem, hnd_as⟩ := List.nodup_cons.mp hnd
    simp [List.toFinset_cons, Finset.sum_insert, List.mem_toFinset, ha_notMem, ih hnd_as]

/-- Sum of widths of a filtered subset of runs equals the number of rows landing in those runs. -/
private theorem card_filter_locate_eq_sum {n : ℕ} [LinearOrder α] (L : Fin n → α)
    (P : ℕ → Prop) [DecidablePred P] :
    (Finset.univ.filter fun j : Fin n =>
      ((locate (ofColumn L).width (ofColumn L).top j.val).map (fun p => decide (P p.1))).getD false = true).card =
    (((ofColumn L).top.filter (fun k => decide (P k))).map (ofColumn L).width).sum := by
  classical
  let S := ofColumn L
  have hwf := ofColumn_wellFormed L
  have htw := ofColumn_totalWidth L
  have hnd : S.top.Nodup := hwf.1
  let fl := S.top.filter fun k => decide (P k)
  let filt := fl.toFinset
  rw [list_map_sum_eq_toFinset_sum (hnd.filter _) S.width]
  let block : ℕ → Finset (Fin n) := fun k =>
    Finset.univ.filter fun j : Fin n =>
      ∃ off, locate S.width S.top j.val = some (k, off)
  have hdisj : (filt : Set ℕ).PairwiseDisjoint block := by
    intro k₁ _ k₂ _ hne
    dsimp [Function.onFun]
    rw [Finset.disjoint_left]
    intro j hj₁ hj₂
    simp only [block, Finset.mem_filter, Finset.mem_univ, true_and] at hj₁ hj₂
    obtain ⟨o₁, h₁⟩ := hj₁
    obtain ⟨o₂, h₂⟩ := hj₂
    rw [h₁] at h₂
    exact hne (congrArg Prod.fst (Option.some.inj h₂))
  have hunion :
      (Finset.univ.filter fun j : Fin n =>
        ((locate S.width S.top j.val).map (fun p => decide (P p.1))).getD false = true) =
      filt.biUnion block := by
    ext j
    simp only [Finset.mem_filter, Finset.mem_univ, true_and, Finset.mem_biUnion, block, filt, fl,
      List.mem_toFinset, List.mem_filter, decide_eq_true_eq]
    cases hloc : locate S.width S.top j.val with
    | none => simp
    | some p =>
      obtain ⟨k, off⟩ := p
      obtain ⟨hk_mem, _, _⟩ := (locate_eq_some_iff S.width hnd j.val k off).mp hloc
      simp only [Option.map_some, Option.getD_some, decide_eq_true_eq]
      constructor
      · intro hPk
        exact ⟨k, ⟨hk_mem, hPk⟩, off, rfl⟩
      · rintro ⟨k', ⟨_, hPk'⟩, off', hEq⟩
        have hkEq : k = k' := congrArg Prod.fst (Option.some.inj hEq)
        exact hkEq ▸ hPk'
  rw [hunion, Finset.card_biUnion hdisj]
  refine Finset.sum_congr rfl fun k hk => ?_
  have hk_top : k ∈ S.top := (List.mem_filter.mp (List.mem_toFinset.mp hk)).1
  have hle := startOf_add_width_le S.width hnd hk_top
  change (block k).card = S.width k
  have hcard : (block k).card = (Finset.range (S.width k)).card := by
    refine Finset.card_bij
      (fun j _ => j.val - startOf S.top S.width k)
      (fun j hj => ?_) (fun j₁ hj₁ j₂ hj₂ hEq => ?_) (fun off hoff => ?_)
    · simp only [block, Finset.mem_filter, Finset.mem_univ, true_and] at hj
      obtain ⟨off, hloc⟩ := hj
      obtain ⟨_, hoff, hj_eq⟩ := (locate_eq_some_iff S.width hnd j.val k off).mp hloc
      rw [Finset.mem_range]; omega
    · simp only [block, Finset.mem_filter, Finset.mem_univ, true_and] at hj₁ hj₂
      obtain ⟨o₁, h₁⟩ := hj₁
      obtain ⟨o₂, h₂⟩ := hj₂
      obtain ⟨_, _, hj₁_eq⟩ := (locate_eq_some_iff S.width hnd j₁.val k o₁).mp h₁
      obtain ⟨_, _, hj₂_eq⟩ := (locate_eq_some_iff S.width hnd j₂.val k o₂).mp h₂
      exact Fin.ext (by omega)
    · rw [Finset.mem_range] at hoff
      have hlt : startOf S.top S.width k + off < n := by
        have htw' : (S.top.map S.width).sum = n := htw
        omega
      refine ⟨⟨startOf S.top S.width k + off, hlt⟩, ?_, by simp⟩
      simp only [block, Finset.mem_filter, Finset.mem_univ, true_and]
      exact ⟨off, locate_startOf_add S.width hnd hk_top hoff⟩
  rw [hcard, Finset.card_range]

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

/-- LF as an interval exchange on rows: evaluating `ofColumn L` agrees with `lf L` on every row. -/
theorem ofColumn_eval_eq_lf {n : ℕ} [LinearOrder α] (L : Fin n → α) (i : Fin n) :
    (ofColumn L).eval i.val = (lf L i).val := by
  classical
  let runs := (List.ofFn L).splitBy fun a b => decide (a = b)
  let r := runs.length
  let sym : Fin r → α := fun u =>
    runs[u].head (List.ne_nil_of_mem_splitBy (List.getElem_mem u.isLt))
  set S := ofColumn L
  have htop_eq : S.top = List.range r := rfl
  have hbot_eq : S.bot = (List.finRange r).map fun u => (Tuple.sort sym u).val := rfl
  have hbot_len : S.bot.length = r := by rw [hbot_eq]; simp
  have hwf : S.WellFormed := ofColumn_wellFormed L
  have htw : (S.top.map S.width).sum = n := ofColumn_totalWidth L
  cases hloc : locate S.width S.top i.val with
  | none =>
    have hge := (locate_eq_none_iff _ _ _).mp hloc
    omega
  | some p =>
    obtain ⟨k, off⟩ := p
    obtain ⟨hk_top, hoff, hi_eq⟩ := (locate_eq_some_iff S.width hwf.1 i.val k off).mp hloc
    obtain ⟨hk_r, _, hLi⟩ := ofColumn_locate_sym L i hloc
    have hLi' : L i = sym ⟨k, hk_r⟩ := hLi
    have heval : S.eval i.val = startOf S.bot S.width k + off := by
      simp [eval, hloc]
    rw [heval, lf_val_eq_count]
    let pos : Fin r := (Tuple.sort sym).symm ⟨k, hk_r⟩
    have hpos_len : pos.val < S.bot.length := by rw [hbot_len]; exact pos.isLt
    have hbot_get : S.bot[pos.val]'hpos_len = k := by
      simp [hbot_eq, pos]
    have hstart_bot : startOf S.bot S.width k = ((S.bot.take pos.val).map S.width).sum := by
      have h1 := startOf_eq_sum_take S.width hwf.2.1 hpos_len
      rwa [hbot_get] at h1
    let P : ℕ → Prop := fun m =>
      ∃ hm : m < r, sym ⟨m, hm⟩ < sym ⟨k, hk_r⟩ ∨ (sym ⟨m, hm⟩ = sym ⟨k, hk_r⟩ ∧ m < k)
    have hperm_prec : (S.bot.take pos.val).Perm (S.top.filter fun m => decide (P m)) := by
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
          simp only [hbot_eq, List.getElem_map, List.getElem_finRange] at hu_eq
          exact hu_eq
        have hm_r : m < r := hm_eq ▸ (Tuple.sort sym ⟨u, hu_r⟩).isLt
        have hm_top : m ∈ S.top := List.mem_range.mpr hm_r
        have hlt_lf : lf sym ⟨m, hm_r⟩ < lf sym ⟨k, hk_r⟩ := by
          have h1 : lf sym ⟨m, hm_r⟩ = ⟨u, hu_r⟩ := by
            have : Tuple.sort sym ⟨u, hu_r⟩ = ⟨m, hm_r⟩ := Fin.ext hm_eq
            rw [← this]; simp [lf]
          rw [h1]
          exact Fin.mk_lt_mk.mpr hu_lt
        have hord := (lf_lt_lf_iff sym ⟨m, hm_r⟩ ⟨k, hk_r⟩).mp hlt_lf
        exact ⟨hm_top, ⟨hm_r, by simpa [Fin.lt_def] using hord⟩⟩
      · rintro ⟨_, ⟨hm_r, hord⟩⟩
        have hlt_lf : lf sym ⟨m, hm_r⟩ < lf sym ⟨k, hk_r⟩ :=
          (lf_lt_lf_iff sym ⟨m, hm_r⟩ ⟨k, hk_r⟩).mpr (by simpa [Fin.lt_def] using hord)
        have hu_lt : (lf sym ⟨m, hm_r⟩).val < pos.val := hlt_lf
        have hu_len : (lf sym ⟨m, hm_r⟩).val < (S.bot.take pos.val).length := by
          rw [List.length_take, hbot_len]
          exact Nat.lt_min.mpr ⟨hu_lt, (lf sym ⟨m, hm_r⟩).isLt⟩
        have hget : (S.bot.take pos.val)[(lf sym ⟨m, hm_r⟩).val]'hu_len = m := by
          rw [List.getElem_take]
          simp [hbot_eq, lf]
        exact hget ▸ List.getElem_mem hu_len
    have hstart_sum : startOf S.bot S.width k =
        ((S.top.filter fun m => decide (P m)).map S.width).sum := by
      rw [hstart_bot]
      exact (hperm_prec.map S.width).sum_eq
    have hcard_P := card_filter_locate_eq_sum L P
    rw [hstart_sum, ← hcard_P]
    have hdisj_all : Disjoint
        (Finset.univ.filter fun j : Fin n => L j < L i)
        (Finset.univ.filter fun j : Fin n => L j = L i ∧ j < i) := by
      rw [Finset.disjoint_filter]
      intro j _ hlt ⟨heq, _⟩; exact hlt.ne heq
    rw [← Finset.card_union_of_disjoint hdisj_all]
    let precSet : Finset (Fin n) := Finset.univ.filter fun j : Fin n =>
      ((locate S.width S.top j.val).map (fun q => decide (P q.1))).getD false = true
    let tail : Finset (Fin n) := Finset.univ.filter fun j : Fin n =>
      startOf S.top S.width k ≤ j.val ∧ j.val < i.val
    have htail_card : tail.card = off := by
      have hcard : tail.card = (Finset.range off).card := by
        refine Finset.card_bij (fun j _ => j.val - startOf S.top S.width k)
          (fun j hj => ?_) (fun j₁ hj₁ j₂ hj₂ hEq => ?_) (fun d hd => ?_)
        · simp only [tail, Finset.mem_filter, Finset.mem_univ, true_and] at hj
          rw [Finset.mem_range]; omega
        · simp only [tail, Finset.mem_filter, Finset.mem_univ, true_and] at hj₁ hj₂
          exact Fin.ext (by omega)
        · rw [Finset.mem_range] at hd
          refine ⟨⟨startOf S.top S.width k + d, by omega⟩, ?_, by simp⟩
          simp only [tail, Finset.mem_filter, Finset.mem_univ, true_and]
          omega
      rw [hcard, Finset.card_range]
    have hdisj_tail : Disjoint precSet tail := by
      rw [Finset.disjoint_filter]
      intro j _ hlocP ⟨hlo, hhi⟩
      have hloc_j := locate_startOf_add S.width hwf.1 hk_top
        (off := j.val - startOf S.top S.width k) (by omega)
      rw [Nat.add_sub_of_le hlo] at hloc_j
      rw [hloc_j] at hlocP
      simp only [Option.map_some, Option.getD_some, decide_eq_true_eq] at hlocP
      rcases hlocP with ⟨_, hlt | ⟨_, hmk⟩⟩
      · exact lt_irrefl _ hlt
      · exact lt_irrefl _ hmk
    have hunion_eq :
        precSet ∪ tail =
        (Finset.univ.filter fun j : Fin n => L j < L i) ∪
        (Finset.univ.filter fun j : Fin n => L j = L i ∧ j < i) := by
      ext j
      simp only [precSet, tail, Finset.mem_union, Finset.mem_filter, Finset.mem_univ, true_and,
        Fin.lt_def]
      cases hlj : locate S.width S.top j.val with
      | none =>
        have hge := (locate_eq_none_iff _ _ _).mp hlj
        omega
      | some q =>
        obtain ⟨m, off_j⟩ := q
        obtain ⟨_, hoff_j, hj_eq⟩ := (locate_eq_some_iff S.width hwf.1 j.val m off_j).mp hlj
        obtain ⟨hm_r, _, hLj⟩ := ofColumn_locate_sym L j hlj
        have hLj' : L j = sym ⟨m, hm_r⟩ := hLj
        simp only [Option.map_some, Option.getD_some, decide_eq_true_eq]
        have hord_mk : m < k ↔ j.val < startOf S.top S.width k := by
          constructor
          · intro hmk
            have := startOf_range_add_width_le S.width hmk hk_r
            rw [← htop_eq] at this
            omega
          · intro hjlt
            by_contra hge
            rcases lt_or_eq_of_le (not_lt.mp hge) with hkm | rfl
            · have := startOf_range_add_width_le S.width hkm hm_r
              rw [← htop_eq] at this
              omega
            · omega
        constructor
        · rintro (⟨_, hlt | ⟨heq, hmk⟩⟩ | ⟨hlo, hhi⟩)
          · exact Or.inl (by rw [hLj', hLi']; exact hlt)
          · exact Or.inr ⟨by rw [hLj', hLi']; exact heq, lt_of_lt_of_le (hord_mk.mp hmk) (by omega)⟩
          · have hm_eq_k : m = k := by
              have h1 : ¬ m < k := fun h => by have := hord_mk.mp h; omega
              have h2 : ¬ k < m := by
                intro hkm
                have hloc_j' := locate_startOf_add S.width hwf.1 hk_top
                  (off := j.val - startOf S.top S.width k) (by omega)
                rw [Nat.add_sub_of_le hlo] at hloc_j'
                rw [hlj] at hloc_j'
                exact hkm.ne (congrArg Prod.fst (Option.some.inj hloc_j')).symm
              omega
            subst hm_eq_k
            exact Or.inr ⟨by rw [hLj', hLi'], hhi⟩
        · rintro (hlt | ⟨heq, hji⟩)
          · exact Or.inl ⟨hm_r, Or.inl (by rwa [← hLj', ← hLi'])⟩
          · by_cases hlt_s : j.val < startOf S.top S.width k
            · exact Or.inl ⟨hm_r, Or.inr ⟨by rwa [← hLj', ← hLi'], hord_mk.mpr hlt_s⟩⟩
            · exact Or.inr ⟨not_lt.mp hlt_s, hji⟩
    change precSet.card + off = _
    rw [← htail_card, ← Finset.card_union_of_disjoint hdisj_tail, hunion_eq]

end WordIET

end LeanBwt
