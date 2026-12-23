module

public import LeanBwt.WordIETMirror
public import LeanBwt.Elimination
public import LeanBwt.Cost

/-!
# Equivalence Between the Mathlib-Free Anneal Mirror and `LeanBwt`

Proves that the Mathlib-free mirror in `LeanBwt.WordIETMirror` (which is kept byte-for-byte
identical to `research/explorations/elimination-chain-production/anneal/proof/WordIETMirror.lean`
and hashed into Anneal's untainted `receipt.json`) agrees identically with `LeanBwt.WordIET.step`
and `(LeanBwt.elimToWidth target S hS).1` on all well-formed states with 1-based piece labels
(`1 ≤ u`, matching the arena sentinel convention where node `0` is the sentinel).

Composing this equivalence with `LeanBwt.WordIET.step_represents` and
`LeanBwt.elimToWidth_represents` connects the Anneal-certified MIR refinement of
`eliminate_narrow_raw` directly to the Mathlib-backed BWT first-return and orbit-word theorems.
-/

@[expose] public section

namespace LeanBwt.AnnealBridge

open WordIETMirror

/-- Embed a Mathlib-free `WordIETMirror.WordIET` into `LeanBwt.WordIET UInt8 ℕ`. -/
def toWordIET (st : WordIETMirror.WordIET) : LeanBwt.WordIET UInt8 ℕ :=
  { top := st.side0
    bot := st.side1
    width := st.width
    word := st.word }

/-- Project a `LeanBwt.WordIET UInt8 ℕ` into `WordIETMirror.WordIET`. -/
def ofWordIET (S : LeanBwt.WordIET UInt8 ℕ) : WordIETMirror.WordIET :=
  { side0 := S.top
    side1 := S.bot
    width := S.width
    word := S.word }

@[simp] theorem toWordIET_ofWordIET (S : LeanBwt.WordIET UInt8 ℕ) :
    toWordIET (ofWordIET S) = S := rfl

@[simp] theorem ofWordIET_toWordIET (st : WordIETMirror.WordIET) :
    ofWordIET (toWordIET st) = st := rfl

/-! ## Elementary helper equivalences -/

theorem nth?_eq_getElem? {α : Type} : ∀ (L : List α) (i : ℕ), WordIETMirror.nth? L i = L[i]?
  | [], _ => rfl
  | _ :: _, 0 => rfl
  | _ :: xs, i + 1 => nth?_eq_getElem? xs i

theorem listNoDup_iff_nodup (L : List ℕ) : WordIETMirror.listNoDup L ↔ L.Nodup := by
  constructor
  · intro h
    rw [List.nodup_iff_injective_getElem]
    intro ⟨i, hi⟩ ⟨j, hj⟩ hij
    have hi' : WordIETMirror.nth? L i = some L[i] := by
      rw [nth?_eq_getElem?, List.getElem?_eq_getElem hi]
    have hj' : WordIETMirror.nth? L j = some L[i] := by
      dsimp only at hij
      rw [nth?_eq_getElem?, List.getElem?_eq_getElem hj, ← hij]
    exact Fin.ext (h i j L[i] hi' hj')
  · intro h i j u hi hj
    rw [nth?_eq_getElem?] at hi hj
    have hi_lt : i < L.length := by
      by_contra hge
      rw [List.getElem?_eq_none (Nat.le_of_not_lt hge)] at hi
      cases hi
    have hj_lt : j < L.length := by
      by_contra hge
      rw [List.getElem?_eq_none (Nat.le_of_not_lt hge)] at hj
      cases hj
    rw [List.getElem?_eq_getElem hi_lt] at hi
    rw [List.getElem?_eq_getElem hj_lt] at hj
    have heq : L[i] = L[j] := Option.some.inj (hi.trans hj.symm)
    have hinj := List.nodup_iff_injective_getElem.mp h
    exact congrArg Fin.val (@hinj ⟨i, hi_lt⟩ ⟨j, hj_lt⟩ heq)

theorem listTail_eq_getLast : ∀ (L : List ℕ) (hne : L ≠ []),
    WordIETMirror.listTail L = L.getLast hne
  | [], hne => absurd rfl hne
  | a :: as, hne => by
    unfold WordIETMirror.listTail
    rw [nth?_eq_getElem?]
    have hlt : (a :: as).length - 1 < (a :: as).length := by simp
    rw [List.getElem?_eq_getElem hlt]
    exact (List.getLast_eq_getElem hne).symm

theorem listTail_eq_zero_iff {L : List ℕ} (hPos : ∀ u ∈ L, 1 ≤ u) :
    WordIETMirror.listTail L = 0 ↔ L = [] := by
  cases L with
  | nil => simp [WordIETMirror.listTail]
  | cons a as =>
    constructor
    · intro h
      have hne : a :: as ≠ [] := List.cons_ne_nil a as
      rw [listTail_eq_getLast (a :: as) hne] at h
      have hmem := List.getLast_mem hne
      have h1 := hPos _ hmem
      omega
    · intro h; cases h

theorem dropLast_eq : ∀ (L : List ℕ), WordIETMirror.dropLast L = L.dropLast
  | [] => rfl
  | [_] => rfl
  | u :: v :: rest => by
    simp only [WordIETMirror.dropLast, List.dropLast_cons_of_ne_nil (List.cons_ne_nil v rest)]
    exact congrArg (u :: ·) (dropLast_eq (v :: rest))

theorem insertAfter_eq (anchor ins : ℕ) : ∀ (L : List ℕ),
    WordIETMirror.insertAfter anchor ins L = LeanBwt.insertAfter L anchor ins
  | [] => rfl
  | u :: us => by
    simp only [WordIETMirror.insertAfter, LeanBwt.insertAfter]
    split_ifs
    · rfl
    · exact congrArg (u :: ·) (insertAfter_eq anchor ins us)

theorem replaceFirst_eq (old new : ℕ) : ∀ (L : List ℕ),
    WordIETMirror.replaceFirst old new L = L.replace old new
  | [] => rfl
  | u :: us => by
    simp only [WordIETMirror.replaceFirst, List.replace]
    by_cases h : u = old
    · subst h; simp
    · have hbeq : (old == u) = false := beq_false_of_ne (Ne.symm h)
      simp [h, hbeq, replaceFirst_eq old new us]

theorem updateFn_eq {α : Type} (f : ℕ → α) (k : ℕ) (v : α) :
    WordIETMirror.updateFn f k v = Function.update f k v := by
  funext u
  simp [WordIETMirror.updateFn, Function.update]

theorem listWidth_eq (st : WordIETMirror.WordIET) : ∀ (L : List ℕ),
    st.listWidth L = (L.map st.width).sum
  | [] => rfl
  | u :: us => by
    simp only [WordIETMirror.WordIET.listWidth, List.map_cons, List.sum_cons, listWidth_eq st us]

theorem toWordIET_totalWidth (st : WordIETMirror.WordIET) :
    (toWordIET st).totalWidth = st.totalWidth := by
  simp [toWordIET, LeanBwt.WordIET.totalWidth, WordIETMirror.WordIET.totalWidth, listWidth_eq]

theorem toWordIET_wellFormed_iff (st : WordIETMirror.WordIET) :
    (toWordIET st).WellFormed ↔ st.WellFormed := by
  unfold LeanBwt.WordIET.WellFormed WordIETMirror.WordIET.WellFormed toWordIET
  dsimp only
  constructor
  · rintro ⟨h0, h1, hperm, hpos⟩
    exact ⟨(listNoDup_iff_nodup _).mpr h0, (listNoDup_iff_nodup _).mpr h1,
      fun u => hperm.mem_iff, hpos⟩
  · rintro ⟨h0, h1, hmem, hpos⟩
    have hnd0 : st.side0.Nodup := (listNoDup_iff_nodup _).mp h0
    have hnd1 : st.side1.Nodup := (listNoDup_iff_nodup _).mp h1
    exact ⟨hnd0, hnd1, (List.perm_ext_iff_of_nodup hnd0 hnd1).mpr hmem, hpos⟩

/-! ## Exact step equivalence -/

/-- On every well-formed state with 1-based piece labels, one step of the Mathlib-free mirror
is definitionally equal (after embedding) to `LeanBwt.WordIET.step`. -/
theorem toWordIET_step (st : WordIETMirror.WordIET)
    (hWF : st.WellFormed) (hPos : ∀ u ∈ st.side0, 1 ≤ u) :
    toWordIET st.step = (toWordIET st).step := by
  have hPos1 : ∀ u ∈ st.side1, 1 ≤ u := fun u hu => hPos u ((hWF.2.2.1 u).mpr hu)
  cases h0 : st.side0 with
  | nil =>
    have h1 : st.side1 = [] := by
      cases h1' : st.side1 with
      | nil => rfl
      | cons b bs =>
        have hmem : b ∈ st.side0 := (hWF.2.2.1 b).mpr (by rw [h1']; exact List.mem_cons_self ..)
        rw [h0] at hmem; cases hmem
    cases st with | mk s0 s1 wd w =>
    dsimp only at h0 h1; subst h0; subst h1
    unfold WordIETMirror.WordIET.step LeanBwt.WordIET.step toWordIET
    simp [WordIETMirror.listTail]
  | cons a as =>
    cases h1 : st.side1 with
    | nil =>
      have hmem : a ∈ st.side1 := (hWF.2.2.1 a).mp (by rw [h0]; exact List.mem_cons_self ..)
      rw [h1] at hmem; cases hmem
    | cons b bs =>
      have hne0 : a :: as ≠ [] := List.cons_ne_nil a as
      have hne1 : b :: bs ≠ [] := List.cons_ne_nil b bs
      have hx_eq : WordIETMirror.listTail (a :: as) = (a :: as).getLast hne0 :=
        listTail_eq_getLast (a :: as) hne0
      have hy_eq : WordIETMirror.listTail (b :: bs) = (b :: bs).getLast hne1 :=
        listTail_eq_getLast (b :: bs) hne1
      have hx_ne0 : WordIETMirror.listTail (a :: as) ≠ 0 := by
        intro hz
        have := (listTail_eq_zero_iff (h0 ▸ hPos)).mp hz
        cases this
      have hy_ne0 : WordIETMirror.listTail (b :: bs) ≠ 0 := by
        intro hz
        have := (listTail_eq_zero_iff (h1 ▸ hPos1)).mp hz
        cases this
      cases st with
      | mk side0 side1 width word =>
        dsimp only at h0 h1
        subst h0; subst h1
        unfold WordIETMirror.WordIET.step LeanBwt.WordIET.step toWordIET
        dsimp only
        rw [ite_eq_right (fun hor => by rcases hor with h | h <;> contradiction)]
        rw [hx_eq, hy_eq]
        by_cases hxy : (a :: as).getLast hne0 = (b :: bs).getLast hne1
        · simp [hxy, dropLast_eq]
        · simp only [hxy, ↓reduceIte]
          by_cases hlt : width ((a :: as).getLast hne0) < width ((b :: bs).getLast hne1)
          · simp [hlt, dropLast_eq, insertAfter_eq, updateFn_eq]
          · simp only [hlt, ↓reduceIte]
            by_cases hgt : width ((b :: bs).getLast hne1) < width ((a :: as).getLast hne0)
            · simp [hgt, dropLast_eq, insertAfter_eq, updateFn_eq]
            · simp [hgt, dropLast_eq, replaceFirst_eq, updateFn_eq]

/-- `WordIETMirror.WordIET.step` preserves well-formedness and 1-based piece labels. -/
theorem step_wellFormed_and_pos (st : WordIETMirror.WordIET)
    (hWF : st.WellFormed) (hPos : ∀ u ∈ st.side0, 1 ≤ u) :
    st.step.WellFormed ∧ (∀ u ∈ st.step.side0, 1 ≤ u) := by
  have hWF' : (toWordIET st).WellFormed := (toWordIET_wellFormed_iff st).mpr hWF
  have hStepWF' : (toWordIET st).step.WellFormed := LeanBwt.WordIET.step_wellFormed hWF'
  rw [← toWordIET_step st hWF hPos] at hStepWF'
  have hStepWF : st.step.WellFormed := (toWordIET_wellFormed_iff st.step).mp hStepWF'
  refine ⟨hStepWF, ?_⟩
  intro u hu
  have hmem_dl : ∀ (L : List ℕ) (w : ℕ), w ∈ WordIETMirror.dropLast L → w ∈ L := by
    intro L w hw
    rw [dropLast_eq] at hw
    exact List.mem_of_mem_dropLast hw
  have hmem_ins : ∀ (L : List ℕ) (y x w : ℕ),
      w ∈ WordIETMirror.insertAfter y x L → w ∈ L ∨ w = x := by
    intro L y x w
    induction L with
    | nil => simp [WordIETMirror.insertAfter]
    | cons c cs ih =>
      simp only [WordIETMirror.insertAfter]
      split_ifs
      · simp only [List.mem_cons]; rintro (rfl | rfl | h) <;> tauto
      · simp only [List.mem_cons]; rintro (rfl | h)
        · exact Or.inl (Or.inl rfl)
        · rcases ih h with hL | rfl
          · exact Or.inl (Or.inr hL)
          · exact Or.inr rfl
  have hmem_rep : ∀ (L : List ℕ) (y x w : ℕ),
      w ∈ WordIETMirror.replaceFirst y x L → w ∈ L ∨ w = x := by
    intro L y x w
    induction L with
    | nil => simp [WordIETMirror.replaceFirst]
    | cons c cs ih =>
      simp only [WordIETMirror.replaceFirst]
      split_ifs
      · simp only [List.mem_cons]; rintro (rfl | h)
        · exact Or.inr rfl
        · exact Or.inl (Or.inr h)
      · simp only [List.mem_cons]; rintro (rfl | h)
        · exact Or.inl (Or.inl rfl)
        · rcases ih h with hL | rfl
          · exact Or.inl (Or.inr hL)
          · exact Or.inr rfl
  have hmem_sub : u ∈ st.side0 := by
    unfold WordIETMirror.WordIET.step at hu
    dsimp only at hu
    split_ifs at hu with h0 hxy hlt hgt
    · exact hu
    · exact hmem_dl _ _ hu
    · rcases hmem_ins _ _ _ _ hu with hL | rfl
      · exact hmem_dl _ _ hL
      · have hne : st.side0 ≠ [] := by
          intro hnil; rw [hnil] at h0; exact h0 (Or.inl rfl)
        rw [listTail_eq_getLast st.side0 hne]
        exact List.getLast_mem hne
    · exact hu
    · rcases hmem_rep _ _ _ _ hu with hL | rfl
      · exact hmem_dl _ _ hL
      · have hne : st.side0 ≠ [] := by
          intro hnil; rw [hnil] at h0; exact h0 (Or.inl rfl)
        rw [listTail_eq_getLast st.side0 hne]
        exact List.getLast_mem hne
  exact hPos u hmem_sub

/-! ## Loop-level equivalence (`elimToWidth`) -/

private theorem elimLoop_eq_elimToWidth (target : ℕ) :
    ∀ (fuel : ℕ) (st : WordIETMirror.WordIET)
      (hWF : st.WellFormed), (∀ u ∈ st.side0, 1 ≤ u) →
      st.totalWidth ≤ fuel →
      toWordIET (WordIETMirror.WordIET.elimLoop target fuel st) =
        (LeanBwt.elimToWidth target (toWordIET st) ((toWordIET_wellFormed_iff st).mpr hWF)).1 := by
  intro fuel
  induction fuel with
  | zero =>
    intro st hWF _hPos hle
    have h0 : st.totalWidth = 0 := Nat.eq_zero_of_le_zero hle
    have hstop : (toWordIET st).totalWidth ≤ target := by
      rw [toWordIET_totalWidth, h0]; exact Nat.zero_le target
    unfold WordIETMirror.WordIET.elimLoop LeanBwt.elimToWidth
    simp [hstop]
  | succ k ih =>
    intro st hWF hPos hle
    unfold WordIETMirror.WordIET.elimLoop LeanBwt.elimToWidth
    by_cases hstop : st.totalWidth ≤ target
    · have hstop' : (toWordIET st).totalWidth ≤ target := by
        rw [toWordIET_totalWidth]; exact hstop
      simp [hstop, hstop']
    · have hstop' : ¬ (toWordIET st).totalWidth ≤ target := by
        rw [toWordIET_totalWidth]; exact hstop
      simp only [hstop, ↓reduceIte, hstop', ↓reduceDIte]
      have hWF' : (toWordIET st).WellFormed := (toWordIET_wellFormed_iff st).mpr hWF
      have hpos_tw : 0 < (toWordIET st).totalWidth := by rw [toWordIET_totalWidth]; omega
      have htop : (toWordIET st).top ≠ [] := fun h => by
        simp [LeanBwt.WordIET.totalWidth, h] at hpos_tw
      have hbot : (toWordIET st).bot ≠ [] := fun h =>
        htop (List.eq_nil_of_length_eq_zero (by rw [hWF'.2.2.1.length_eq, h]; rfl))
      have hdec : (toWordIET st).step.totalWidth < (toWordIET st).totalWidth :=
        (LeanBwt.WordIET.step_totalWidth hWF' htop hbot).2
      have hstep_eq : toWordIET st.step = (toWordIET st).step := toWordIET_step st hWF hPos
      have hdec_m : st.step.totalWidth < st.totalWidth := by
        rw [← toWordIET_totalWidth, ← toWordIET_totalWidth, hstep_eq]; exact hdec
      have ⟨hStepWF, hStepPos⟩ := step_wellFormed_and_pos st hWF hPos
      have hih := ih st.step hStepWF hStepPos (by omega)
      rw [hih]
      have hsub : ∀ (S₁ S₂ : LeanBwt.WordIET UInt8 ℕ) (h1 : S₁.WellFormed) (h2 : S₂.WellFormed),
          S₁ = S₂ → (LeanBwt.elimToWidth target S₁ h1).1 = (LeanBwt.elimToWidth target S₂ h2).1 := by
        intro S₁ S₂ h1 h2 hEq; subst hEq; rfl
      exact hsub _ _ _ _ hstep_eq

/-- Loop-level bridge: the Mathlib-free mirror `st.elimToWidth target` (which Anneal's
untainted receipt proves is represented by `eliminate_narrow_raw`'s arena at exit) equals
the Mathlib-level `(LeanBwt.elimToWidth target (toWordIET st) hWF).1`. -/
theorem toWordIET_elimToWidth (st : WordIETMirror.WordIET) (target : ℕ)
    (hWF : st.WellFormed) (hPos : ∀ u ∈ st.side0, 1 ≤ u) :
    toWordIET (st.elimToWidth target) =
      (LeanBwt.elimToWidth target (toWordIET st) ((toWordIET_wellFormed_iff st).mpr hWF)).1 :=
  elimLoop_eq_elimToWidth target st.totalWidth st hWF hPos (Nat.le_refl _)

/-! ## End-to-end corollaries with `LeanBwt.WordIET.Represents` -/

/-- One mirror step preserves `LeanBwt.WordIET.Represents π L`. -/
theorem mirror_step_represents {n : ℕ} {π : Equiv.Perm (Fin n)} {L : Fin n → UInt8}
    {st : WordIETMirror.WordIET}
    (hPos : ∀ u ∈ st.side0, 1 ≤ u)
    (hRep : (toWordIET st).Represents π L) :
    (toWordIET st.step).Represents π L := by
  have hWF : st.WellFormed := (toWordIET_wellFormed_iff st).mp hRep.wf
  rw [toWordIET_step st hWF hPos]
  exact LeanBwt.WordIET.step_represents hRep

/-- Full loop corollary: running the mirror `st.elimToWidth target` from any 1-based state
representing `(π, L)` with non-empty piece words yields a state representing `(π, L)`
(exact first-return map and exact return words on `[0, totalWidth)` with `totalWidth ≤ target`). -/
theorem mirror_elimToWidth_represents {n : ℕ} {π : Equiv.Perm (Fin n)} {L : Fin n → UInt8}
    {st : WordIETMirror.WordIET} (target : ℕ)
    (hPos : ∀ u ∈ st.side0, 1 ≤ u)
    (hRep : (toWordIET st).Represents π L)
    (hWordPos : ∀ a ∈ st.side0, 0 < (st.word a).length) :
    (toWordIET (st.elimToWidth target)).Represents π L ∧
    (toWordIET (st.elimToWidth target)).totalWidth ≤ target := by
  have hWF : st.WellFormed := (toWordIET_wellFormed_iff st).mp hRep.wf
  rw [toWordIET_elimToWidth st target hWF hPos]
  exact ⟨(LeanBwt.elimToWidth_represents target hRep hWordPos).1,
    (LeanBwt.elimToWidth_spec target (toWordIET st) hRep.wf).2.1⟩

end LeanBwt.AnnealBridge

end
