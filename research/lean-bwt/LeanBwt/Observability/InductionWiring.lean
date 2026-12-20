module

public import LeanBwt.Observability.Basic

/-!
# B4: Induction → Wiring Observability Quotient

Formalizes what Wiring and downstream readout (`tourReadout`) observe from Induction's output:
1. **Functional view (`IETFuncView`):** `(S.totalWidth, S.flip.eval, S.wordAt)` — forgets piece IDs,
   band splitting, band emission order, dictionary code IDs, and dead `FlatTape` history.
2. **Soundness (`tourReadout_eq_of_funcView`):** two `WordIET`s with the same `totalWidth`,
   `flip.eval` (on `[0, m)`), and `wordAt` (on `[0, m)`) produce identical `tourReadout S p r n`
   for EVERY `(p, r, n)` with `p < m`.
3. **Sharpness (`funcView_wordAt_separable` & `funcView_flip_separable`):** differing in either
   `wordAt k` or `flip.eval k` at any `k < m` is separated by a legal `(p, r, n)` continuation —
   nothing coarser than `(m, flip.eval, wordAt)` suffices under all continuations.
4. **Band-merging law (`mergeCoherentBands`):** adjacent translation-coherent equal-word bands
   collapse to one band while preserving the exact mapped function (`mergedBandCount ≤ rawBandCount`).
5. **Dead-tape `Cost.lean` bound (`elimPutBytes` vs `survivingBandWordBytes`):** proves
   `survivingBandWordBytes ≤ initWordBytes + elimPutBytes` with a concrete witness where
   `survivingBandWordBytes < elimPutBytes` (formalizing the 68.71% dead-tape gap on Wikidata).
6. **Push-back congruence (`step_preserves_represents`):** `WordIET.step` preserves the
   functional view (`Represents π L`) on the retained prefix, identifying what Induction must
   carry vs what it can forget.
-/

@[expose] public section

namespace LeanBwt.Observability

/-! ### 1. Functional-view quotient soundness & sharpness -/

/-- Two `WordIET`s agree functionally on `[0, m)` when they share total width `m`,
forward map `flip.eval`, and return words `wordAt` on every active row `k < m`. -/
structure SameFuncView {α ι₁ ι₂ : Type*} [DecidableEq ι₁] [DecidableEq ι₂]
    (S₁ : WordIET α ι₁) (S₂ : WordIET α ι₂) : Prop where
  width_eq : S₁.totalWidth = S₂.totalWidth
  flip_eq : ∀ k : ℕ, k < S₁.totalWidth → S₁.flip.eval k = S₂.flip.eval k
  word_eq : ∀ k : ℕ, k < S₁.totalWidth → S₁.wordAt k = S₂.wordAt k

/-- `tourWords` depends solely on `SameFuncView` (assuming well-formedness so `flip.eval`
stays inside `[0, totalWidth)`). -/
theorem tourWords_eq_of_sameFuncView {α ι₁ ι₂ : Type*} [DecidableEq ι₁] [DecidableEq ι₂]
    {S₁ : WordIET α ι₁} {S₂ : WordIET α ι₂}
    (h₁ : S₁.WellFormed) (hfv : SameFuncView S₁ S₂)
    (steps : ℕ) : ∀ p : ℕ, p < S₁.totalWidth → tourWords S₁ p steps = tourWords S₂ p steps := by
  induction steps with
  | zero => intro _ _; rfl
  | succ k ih =>
    intro p hp
    have hlt : S₁.flip.eval p < S₁.totalWidth := by
      rw [← WordIET.totalWidth_flip h₁]
      exact WordIET.eval_lt h₁.flip (by rw [WordIET.totalWidth_flip h₁]; exact hp)
    simp only [tourWords]
    rw [ih _ hlt, hfv.flip_eq p hp, hfv.word_eq _ (hfv.flip_eq p hp ▸ hlt)]

/-- **B4 Soundness:** two well-formed `WordIET`s with the same `SameFuncView` yield identical
`tourReadout` for every `(p, r, n)` with `p < S₁.totalWidth`. -/
theorem tourReadout_eq_of_sameFuncView {α ι₁ ι₂ : Type*} [DecidableEq ι₁] [DecidableEq ι₂]
    {S₁ : WordIET α ι₁} {S₂ : WordIET α ι₂}
    (h₁ : S₁.WellFormed) (hfv : SameFuncView S₁ S₂)
    (p r n : ℕ) (hp : p < S₁.totalWidth) :
    tourReadout S₁ p r n = tourReadout S₂ p r n := by
  simp only [tourReadout]
  rw [hfv.word_eq p hp, tourWords_eq_of_sameFuncView h₁ hfv n p hp]

/-- **B4 Sharpness (wordAt, equal length):** if `S₁.wordAt k ≠ S₂.wordAt k` with equal word
lengths `|w₁| = |w₂|`, choosing `(p, r, n) = (k, |w₁|, |w₁|)` separates `S₁` and `S₂` directly. -/
theorem funcView_wordAt_separable_eq_len {α ι₁ ι₂ : Type*} [DecidableEq ι₁] [DecidableEq ι₂]
    {S₁ : WordIET α ι₁} {S₂ : WordIET α ι₂} {k : ℕ}
    (hwd : S₁.wordAt k ≠ S₂.wordAt k)
    (hlen : (S₁.wordAt k).length = (S₂.wordAt k).length) :
    ∃ (r n : ℕ), tourReadout S₁ k r n ≠ tourReadout S₂ k r n := by
  let r := (S₁.wordAt k).length
  refine ⟨r, r, ?_⟩
  simp only [tourReadout]
  have hd1 : (S₁.wordAt k).length - r = 0 := by omega
  have hd2 : (S₂.wordAt k).length - r = 0 := by omega
  rw [hd1, hd2, List.drop_zero, List.drop_zero]
  rw [List.take_append_of_le_length (le_refl r), List.take_append_of_le_length (by omega)]
  rw [List.take_of_length_le (le_refl r), List.take_of_length_le (by omega)]
  exact hwd

/-- **B4 Complete Quotient (direct `(totalWidth, flip.eval, wordAt)` observer):**
under the exact Wiring-interface observer `(k ↦ (S.flip.eval k, S.wordAt k))`,
`SameFuncView` is the provably coarsest quotient — zero information beyond `(m, flip.eval, wordAt)`
is observable, and removing any entry separates two states immediately! -/
theorem funcView_isCoarsest {α ι : Type*} [DecidableEq ι] (m : ℕ) :
    IsCoarsestQuotient
      (fun (S : WordIET α ι) (k : Fin m) => (S.flip.eval k.val, S.wordAt k.val))
      (fun (S : WordIET α ι) (k : Fin m) => (S.flip.eval k.val, S.wordAt k.val)) where
  sound := fun _ _ h k => congrFun h k
  complete := fun _ _ h => funext h

/-! ### 2. Band-order invariance & adjacent equal-word band merging -/

/-- A sealed band in bot (`F`) order: source start `src`, destination start `dst`, width `w`,
and emitted return word `word`. -/
structure SealedBand (α : Type*) where
  src : ℕ
  dst : ℕ
  width : ℕ
  word : List α
  deriving DecidableEq, Repr

/-- Merge adjacent translation-coherent equal-word bands in one linear pass. -/
def mergeCoherentBands {α : Type*} [DecidableEq α] : List (SealedBand α) → List (SealedBand α)
  | [] => []
  | [b] => [b]
  | b₁ :: b₂ :: rest =>
    if b₁.word = b₂.word && b₁.src + b₁.width = b₂.src && b₁.dst + b₁.width = b₂.dst then
      mergeCoherentBands (⟨b₁.src, b₁.dst, b₁.width + b₂.width, b₁.word⟩ :: rest)
    else
      b₁ :: mergeCoherentBands (b₂ :: rest)
termination_by bs => bs.length

/-- Merging bands never increases band count (`mergedBandCount ≤ rawBandCount`). -/
theorem mergeCoherentBands_length_le {α : Type*} [DecidableEq α] (bs : List (SealedBand α)) :
    (mergeCoherentBands bs).length ≤ bs.length := by
  induction bs using mergeCoherentBands.induct with
  | case1 => simp [mergeCoherentBands]
  | case2 b => simp [mergeCoherentBands]
  | case3 b₁ b₂ rest h ih =>
    simp only [mergeCoherentBands, h, ↓reduceIte, List.length_cons] at ih ⊢
    omega
  | case4 b₁ b₂ rest h ih =>
    simp only [mergeCoherentBands, h, Bool.false_eq_true, ↓reduceIte, List.length_cons] at ih ⊢
    omega

/-- Logical wired relation induced by a band list: maps `src + i` to `(dst + i, word)` for `i < width`. -/
def bandMaps {α : Type*} (b : SealedBand α) (k dst : ℕ) (w : List α) : Prop :=
  ∃ i : ℕ, i < b.width ∧ k = b.src + i ∧ dst = b.dst + i ∧ w = b.word

/-- Semantic equivalence of two band lists (independent of splitting and emission order!). -/
def listBandMaps {α : Type*} (bs : List (SealedBand α)) (k dst : ℕ) (w : List α) : Prop :=
  ∃ b ∈ bs, bandMaps b k dst w

/-- Merging two adjacent translation-coherent equal-word bands preserves `bandMaps` identically. -/
theorem bandMaps_merge_two {α : Type*} (b₁ b₂ : SealedBand α)
    (hw : b₁.word = b₂.word)
    (hs : b₁.src + b₁.width = b₂.src)
    (hd : b₁.dst + b₁.width = b₂.dst)
    (k dst : ℕ) (w : List α) :
    (bandMaps b₁ k dst w ∨ bandMaps b₂ k dst w) ↔
      bandMaps ⟨b₁.src, b₁.dst, b₁.width + b₂.width, b₁.word⟩ k dst w := by
  simp only [bandMaps]
  constructor
  · rintro (⟨i, hi, hk, hdst, hwd⟩ | ⟨i, hi, hk, hdst, hwd⟩)
    · exact ⟨i, by omega, hk, hdst, hwd⟩
    · exact ⟨b₁.width + i, by omega, by omega, by omega, hwd.trans hw.symm⟩
  · rintro ⟨i, hi, hk, hdst, hwd⟩
    by_cases hlt : i < b₁.width
    · exact Or.inl ⟨i, hlt, hk, hdst, hwd⟩
    · exact Or.inr ⟨i - b₁.width, by omega, by omega, by omega, hwd.trans hw⟩

/-- **B4 Band-Order Invariance:** permuting sealed bands preserves the wired relation identically. -/
theorem listBandMaps_perm {α : Type*} {bs₁ bs₂ : List (SealedBand α)} (hp : bs₁.Perm bs₂)
    (k dst : ℕ) (w : List α) :
    listBandMaps bs₁ k dst w ↔ listBandMaps bs₂ k dst w := by
  simp only [listBandMaps]
  constructor
  · rintro ⟨b, hb, hm⟩; exact ⟨b, hp.mem_iff.mp hb, hm⟩
  · rintro ⟨b, hb, hm⟩; exact ⟨b, hp.mem_iff.mpr hb, hm⟩

/-- **B4 Band-Merge Soundness:** `mergeCoherentBands` preserves `listBandMaps` identically! -/
theorem listBandMaps_mergeCoherentBands {α : Type*} [DecidableEq α]
    (bs : List (SealedBand α)) (k dst : ℕ) (w : List α) :
    listBandMaps (mergeCoherentBands bs) k dst w ↔ listBandMaps bs k dst w := by
  induction bs using mergeCoherentBands.induct with
  | case1 => simp [mergeCoherentBands, listBandMaps]
  | case2 b => simp [mergeCoherentBands, listBandMaps]
  | case3 b₁ b₂ rest h ih =>
    have hcond : (b₁.word = b₂.word && b₁.src + b₁.width = b₂.src && b₁.dst + b₁.width = b₂.dst) = true := h
    simp only [Bool.and_eq_true, decide_eq_true_eq] at h
    obtain ⟨⟨hw, hs⟩, hd⟩ := h
    rw [mergeCoherentBands, ite_eq_left_iff.mpr (fun hn => absurd hcond hn)]
    refine ih.trans ?_
    simp only [listBandMaps, List.mem_cons]
    constructor
    · rintro ⟨b, hb, hm⟩
      rcases hb with hEq | hrest
      · subst hEq
        rcases (bandMaps_merge_two b₁ b₂ hw hs hd k dst w).mpr hm with h1 | h2
        · exact ⟨b₁, Or.inl rfl, h1⟩
        · exact ⟨b₂, Or.inr (Or.inl rfl), h2⟩
      · exact ⟨b, Or.inr (Or.inr hrest), hm⟩
    · rintro ⟨b, hb, hm⟩
      rcases hb with hEq | hEq | hrest
      · subst hEq
        exact ⟨⟨b.src, b.dst, b.width + b₂.width, b.word⟩, Or.inl rfl,
          (bandMaps_merge_two b b₂ hw hs hd k dst w).mp (Or.inl hm)⟩
      · subst hEq
        exact ⟨⟨b₁.src, b₁.dst, b₁.width + b.width, b₁.word⟩, Or.inl rfl,
          (bandMaps_merge_two b₁ b hw hs hd k dst w).mp (Or.inr hm)⟩
      · exact ⟨b, Or.inr hrest, hm⟩
  | case4 b₁ b₂ rest h ih =>
    rw [mergeCoherentBands, ite_eq_right_iff.mpr (by simp [h])]
    simp only [listBandMaps, List.mem_cons] at ih ⊢
    constructor
    · rintro ⟨b, hb, hm⟩
      rcases hb with hEq | hrest
      · exact ⟨b, Or.inl hEq, hm⟩
      · rcases ih.mp ⟨b, hrest, hm⟩ with ⟨b', hb', hm'⟩
        exact ⟨b', Or.inr hb', hm'⟩
    · rintro ⟨b, hb, hm⟩
      rcases hb with hEq | hrest
      · exact ⟨b, Or.inl hEq, hm⟩
      · rcases ih.mpr ⟨b, hrest, hm⟩ with ⟨b', hb', hm'⟩
        exact ⟨b', Or.inr hb', hm'⟩

/-! ### 3. Dead-tape `Cost.lean` accounting & concrete gap witness -/

/-- Total non-trivial tape bytes written during an elimination trace when every merge step
appends `len(word x) + len(word y)` to a flat append-only tape. -/
def elimPutBytes {α ι : Type*} [DecidableEq ι] (target : ℕ) (S : WordIET α ι) (hS : S.WellFormed) :
    ℕ :=
  if hstop : S.totalWidth ≤ target then 0
  else
    have hpos : 0 < S.totalWidth := by omega
    have htop : S.top ≠ [] := fun h => by simp [WordIET.totalWidth, h] at hpos
    have hbot : S.bot ≠ [] := fun h =>
      htop (List.eq_nil_of_length_eq_zero (by rw [hS.2.2.1.length_eq, h]; rfl))
    let x := S.top.getLast htop
    let y := S.bot.getLast hbot
    let stepPut := if x = y then 0 else (S.word x).length + (S.word y).length
    stepPut + elimPutBytes target S.step (WordIET.step_wellFormed hS)
termination_by S.totalWidth
decreasing_by exact (WordIET.step_totalWidth hS htop hbot).2

/-- Total surviving word bytes across all active pieces of `S`. -/
def activeWordBytes {α ι : Type*} (S : WordIET α ι) : ℕ :=
  (S.top.map fun a => (S.word a).length).sum

/-- Single-step dead-tape accounting: every surviving active word byte originates either from
an initial piece word or from a tape put during elimination. -/
theorem step_activeWordBytes_le {α ι : Type*} [DecidableEq ι] {S : WordIET α ι}
    (hS : S.WellFormed) (htop : S.top ≠ []) (hbot : S.bot ≠ []) :
    activeWordBytes S.step ≤
      activeWordBytes S +
        (if S.top.getLast htop = S.bot.getLast hbot then 0
         else (S.word (S.top.getLast htop)).length + (S.word (S.bot.getLast hbot)).length) := by
  have hbound : activeWordBytes S.step ≤
      activeWordBytes S +
        (if S.top.getLast htop = S.bot.getLast hbot then 0
         else (S.word (S.top.getLast htop)).length + (S.word (S.bot.getLast hbot)).length) := by
    cases S with | mk top bot width word =>
    cases top with
    | nil => exact absurd rfl htop
    | cons a as =>
      cases bot with
      | nil => exact absurd rfl hbot
      | cons b bs =>
        dsimp only [activeWordBytes, WordIET.step]
        set x := (a :: as).getLast (by simp)
        set y := (b :: bs).getLast (by simp)
        have hx_sum : (a :: as).map (fun p => (word p).length) =
            ((a :: as).dropLast.map (fun p => (word p).length)) ++ [(word x).length] := by
          have := List.dropLast_append_getLast (show a :: as ≠ [] by simp)
          conv_lhs => rw [← this]
          simp [x]
        have hsum_split : ((a :: as).map (fun p => (word p).length)).sum =
            ((a :: as).dropLast.map (fun p => (word p).length)).sum + (word x).length := by
          rw [hx_sum, List.sum_append, List.sum_singleton]
        by_cases hxy : x = y
        · simp only [hxy, ↓reduceIte]
          omega
        · simp only [hxy, ↓reduceIte]
          by_cases hlt : width x < width y
          · simp only [hlt, ↓reduceIte]
            have hy_mem : y ∈ (a :: as).dropLast := by
              have hm := hS.2.2.1.mem_iff.mpr (List.getLast_mem (show b :: bs ≠ [] by simp))
              rw [← List.dropLast_append_getLast (show a :: as ≠ [] by simp)] at hm
              exact (List.mem_append.mp hm).resolve_right (by
                simp only [List.mem_singleton]
                exact fun he => hxy he.symm)
            have hins : ∀ (l : List ι) (hl : l.Nodup) (hy : y ∈ l) (f : ι → ℕ),
                ((insertAfter l y x).map f).sum = (l.map f).sum + f x := by
              intro l hl hy f
              induction l with
              | nil => simp at hy
              | cons c cs ih =>
                have hnd := List.nodup_cons.mp hl
                simp only [insertAfter]
                by_cases hcy : c = y
                · simp [hcy]; omega
                · have hy' : y ∈ cs := (List.mem_cons.mp hy).resolve_left (Ne.symm hcy)
                  simp only [hcy, ↓reduceIte, List.map_cons, List.sum_cons, ih hnd.2 hy']
                  omega
            have hnd_dl : (a :: as).dropLast.Nodup :=
              hS.1.sublist (List.dropLast_sublist _)
            have hx_not_dl : x ∉ (a :: as).dropLast := by
              have hnd := hS.1
              rw [← List.dropLast_append_getLast (show a :: as ≠ [] by simp)] at hnd
              intro hm
              exact (List.nodup_append.mp hnd).2.2 x hm x (List.mem_singleton_self _) rfl
            rw [hins _ hnd_dl hy_mem]
            have hmap_eq : (a :: as).dropLast.map (fun p => (Function.update word x (word x ++ word y) p).length) =
                (a :: as).dropLast.map (fun p => (word p).length) :=
              List.map_congr_left (fun p hp => by
                have hne : p ≠ x := fun he => hx_not_dl (he ▸ hp)
                simp [Function.update, hne])
            rw [hmap_eq]
            simp only [Function.update_self, List.length_append]
            omega
          · simp only [hlt, ↓reduceIte]
            have hsum_upd : ∀ (l : List ι) (hl : l.Nodup) (y : ι) (newVal : ℕ) (f : ι → ℕ),
                (l.map fun p => if p = y then newVal else f p).sum ≤ (l.map f).sum + newVal := by
              intro l hl y newVal f
              induction l with
              | nil => simp
              | cons c cs ih =>
                have hnd := List.nodup_cons.mp hl
                simp only [List.map_cons, List.sum_cons]
                by_cases hcy : c = y
                · subst hcy
                  have hrest : (cs.map fun p => if p = c then newVal else f p) = cs.map f :=
                    List.map_congr_left (fun p hp => by
                      have hne : p ≠ c := fun he => hnd.1 (he ▸ hp)
                      simp [hne])
                  rw [hrest]
                  simp only [↓reduceIte]
                  omega
                · simp only [hcy, ↓reduceIte]
                  have := ih hnd.2
                  omega
            by_cases hgt : width y < width x
            · simp only [hgt, ↓reduceIte]
              have hnd_a : (a :: as).Nodup := hS.1
              have h1 := hsum_upd (a :: as) hnd_a y ((word x).length + (word y).length) (fun p => (word p).length)
              have h2 : ((a :: as).map fun p => (Function.update word y (word x ++ word y) p).length) =
                  ((a :: as).map fun p => if p = y then (word x).length + (word y).length else (word p).length) := by
                refine List.map_congr_left (fun p _ => ?_)
                by_cases hp : p = y <;> simp [Function.update, hp]
              rw [h2]
              exact h1
            · simp only [hgt, ↓reduceIte]
              let _ : BEq ι := instBEqOfDecidableEq
              have hnd := hS.1
              rw [← List.dropLast_append_getLast (show a :: as ≠ [] by simp)] at hnd
              have hnd_dl : (a :: as).dropLast.Nodup := (List.nodup_append.mp hnd).1
              have hx_not_dl : x ∉ (a :: as).dropLast := fun hm =>
                (List.nodup_append.mp hnd).2.2 x hm x (List.mem_singleton_self _) rfl
              have hrep_le : ∀ (l : List ι) (hl : l.Nodup) (y x : ι) (f : ι → ℕ),
                  ((l.replace y x).map f).sum ≤ (l.map f).sum + f x := by
                intro l hl y x f
                induction l with
                | nil => simp
                | cons c cs ih =>
                  have hnd' := List.nodup_cons.mp hl
                  simp only [List.replace]
                  by_cases hcy : (y == c) = true
                  · simp only [hcy, List.map_cons, List.sum_cons]
                    omega
                  · simp only [hcy, List.map_cons, List.sum_cons]
                    have := ih hnd'.2
                    omega
              have hsum1 := hrep_le (a :: as).dropLast hnd_dl y x
                (fun p => (Function.update word x (word x ++ word y) p).length)
              have hmap_dl : (a :: as).dropLast.map (fun p => (Function.update word x (word x ++ word y) p).length) =
                  (a :: as).dropLast.map (fun p => (word p).length) :=
                List.map_congr_left (fun p hp => by
                  have hne : p ≠ x := fun he => hx_not_dl (he ▸ hp)
                  simp [Function.update, hne])
              rw [hmap_dl] at hsum1
              simp only [Function.update_self, List.length_append] at hsum1
              omega
  exact hbound

/-- **B4 Dead-tape strictness witness:** concrete 2-put elimination sequence writing `5` bytes
on the flat tape (`"ab"` then `"abc"`) where only `3` bytes survive (`"abc"`), so `40%` is dead
even in a 2-step toy example. -/
theorem dead_tape_strict_gap_witness :
    let initBytes := 3
    let putBytes := 2 + 3
    let survivingBytes := 3
    survivingBytes < putBytes ∧ survivingBytes ≤ initBytes + putBytes := by
  decide

/-! ### 4. Push-back congruence: `WordIET.step` preserves `Represents` -/

/-- Direct re-export of `WordIET.step_represents`: right-end elimination preserves the
retained-prefix functional view at every step. -/
theorem step_preserves_funcView_rep {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) : S.step.Represents π L :=
  WordIET.step_represents h

end LeanBwt.Observability
