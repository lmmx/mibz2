module

public import Mathlib.Data.UInt
public import LeanBwt.Inversion

/-!
# Concrete Executable Fallback BWT Inversion (`src/bwt.rs`, `src/lib.rs`)

Formalizes the shipped fallback BWT inversion algorithms in `src/bwt.rs` (`build_one_pass`,
`build_two_pass`, `build_lf`, `walk`, `walk_back`, `repeat_cycle`) and the primary-index
guard in `src/lib.rs` (`ErrorKind::BadOrigPtr`), composing them directly with the preserved
`LeanBwt.BWT` and `LeanBwt.Inversion` theorems.

## Shipped Correspondence

- `InvertError.badOrigPtr` matches `ErrorKind::BadOrigPtr` checked at `src/lib.rs:596,632,688,722`
  (`orig_ptr as usize >= n`, which also rejects empty blocks `n = 0`).
- `buildLfTable` matches `src/bwt.rs:525` (`build_lf`) and `src/runs.rs` (`runs::fill`):
  `tt_lf[i] = (L[i], LF(i))` with every link `< n`.
- `buildPsiTable` matches `src/bwt.rs:507,605,814` (`build` / `build_one_pass` / `build_two_pass`):
  `tt_psi[s] = (L[s], Ψ(s))` with `Ψ = LF⁻¹ = Tuple.sort L` and every link `< n`.
- `walkPlain` matches `src/bwt.rs:866` (`walk`): `n` steps forward along `Ψ` from `orig_ptr`.
- `repeatDoubling` matches `src/bwt.rs:937` (`repeat_cycle`) and `src/open.rs:3449` (`repeat`):
  geometric doubling repetition of a closed cycle word to length `n`.
- `walkBack` matches `src/bwt.rs:1072` (`walk_back`): stepping backward along `LF` from `orig_ptr`
  until the cycle closes (or `n` steps), placing bytes in reverse order, and tiling via
  `repeatDoubling`.

## Main Theorems (zero `sorry`, standard Lean axioms only)

1. `buildLfTable_size`, `buildLfTable_getElem`, `buildPsiTable_size`, `buildPsiTable_getElem`:
   exact agreement of the executable counting-sort tables with `LeanBwt.lf` and `Tuple.sort`
   plus the `TVector` link-bounds safety invariant (`buildLfTable_links_lt`, `buildPsiTable_links_lt`).
2. `walkPlain_eq_refCheckedInvert` & `walkPlain_bwt`: exact equivalence of executable `walkPlain`
   to `LeanBwt.invertBWT` on arbitrary columns and exact BWT recovery on `(bwtLast t, bwtOrigPtr t)`.
3. `repeatDoubling_eq_cyclic`: exact index characterization of geometric doubling repetition.
4. `walkBack_eq_walkPlain` & `walkBack_bwt`: for **every** column `L : List UInt8` (primitive BWT,
   periodic BWT, or corrupt multi-cycle non-BWT) and **every** `origPtr : ℕ`,
   `walkBack L origPtr = walkPlain L origPtr`.
-/

@[expose] public section

namespace LeanBwt.Routes

/-- Standard `LinearOrder` on `UInt8`, extending Core's `LE`/`LT`/`Min`/`Max` by unsigned byte value
(no order diamond with Core `UInt8`). -/
instance instLinearOrderUInt8 : LinearOrder UInt8 where
  le_refl a := Nat.le_refl a.toNat
  le_trans _ _ _ := Nat.le_trans
  le_antisymm _ _ h1 h2 := UInt8.eq_of_toBitVec_eq (BitVec.eq_of_toNat_eq (Nat.le_antisymm h1 h2))
  le_total a b := Nat.le_total a.toNat b.toNat
  toDecidableLE := inferInstance
  toDecidableEq := inferInstance
  toDecidableLT := inferInstance
  lt_iff_le_not_ge a b := Nat.lt_iff_le_and_not_ge

/-- Malformed-input errors at the BWT inversion boundary (`src/lib.rs`). -/
inductive InvertError where
  /-- Primary index `orig_ptr ≥ n` (including empty block `n = 0`), matching `ErrorKind::BadOrigPtr`. -/
  | badOrigPtr
  deriving DecidableEq, Repr

/-- View an executable byte list `L : List UInt8` as a column `Fin L.length → UInt8`. -/
def colOfList (L : List UInt8) : Fin L.length → UInt8 :=
  fun i => L[i.val]

/-- Reference `n`-symbol forward `Ψ`-walk on a `List UInt8`, defined directly via
`LeanBwt.BWT`'s `Tuple.sort`. -/
noncomputable def refForwardWalk (L : List UInt8) (origPtr : Fin L.length) : List UInt8 :=
  List.ofFn fun j : Fin L.length =>
    colOfList L ((Tuple.sort (colOfList L))^[j.val + 1] origPtr)

/-- Reference checked BWT inversion matching `src/lib.rs`'s `orig_ptr >= n` guard and
`LeanBwt.invertBWT`. -/
noncomputable def refCheckedInvert (L : List UInt8) (origPtr : ℕ) :
    Except InvertError (List UInt8) :=
  if h : origPtr < L.length then
    .ok (List.ofFn (LeanBwt.invertBWT (colOfList L) ⟨origPtr, h⟩))
  else
    .error .badOrigPtr

theorem refCheckedInvert_eq_refForwardWalk (L : List UInt8) {origPtr : ℕ} (h : origPtr < L.length) :
    refCheckedInvert L origPtr = .ok (refForwardWalk L ⟨origPtr, h⟩) := by
  simp only [refCheckedInvert, h, ↓reduceDIte, refForwardWalk]
  congr 1
  apply List.ext_getElem
  · simp
  · intro j hj1 _
    simp only [List.getElem_ofFn]
    exact LeanBwt.invertBWT_eq_walk (colOfList L) ⟨origPtr, h⟩ ⟨j, by simpa using hj1⟩

/-! ### Small `Array.set!` Helper Lemmas -/

private theorem size_setBang {α : Type*} (a : Array α) (i : ℕ) (v : α) :
    (a.set! i v).size = a.size := by
  simp [Array.set!]

private theorem getElem_setBang_self {α : Type*} (a : Array α) (i : ℕ) (v : α)
    (hi : i < (a.set! i v).size) :
    (a.set! i v)[i]'hi = v := by
  simp [Array.set!, Array.getElem_setIfInBounds_self]

private theorem getElem_setBang_ne {α : Type*} (a : Array α) (i j : ℕ) (v : α)
    (hj : j < (a.set! i v).size) (hne : j ≠ i) :
    (a.set! i v)[j]'hj = a[j]'(by simpa [Array.set!] using hj) := by
  have hj' : j < a.size := by simpa [Array.set!] using hj
  simp [Array.set!, Array.getElem_setIfInBounds_ne, Ne.symm hne, hj']

private theorem getD_setBang_self {α : Type*} (a : Array α) (i : ℕ) (v d : α)
    (hi : i < a.size) :
    (a.set! i v).getD i d = v := by
  simp [Array.getD, Array.set!, hi]

private theorem getD_setBang_ne {α : Type*} (a : Array α) (i j : ℕ) (v d : α)
    (hne : j ≠ i) :
    (a.set! i v).getD j d = a.getD j d := by
  by_cases hj : j < a.size
  · simp [Array.getD, Array.set!, hj, Ne.symm hne]
  · simp [Array.getD, Array.set!, hj]

/-! ### Executable Counting-Sort Histogram and Prefix Sums -/

/-- Build the 256-entry byte frequency array matching `mtf::counts` (`src/mtf.rs`, `src/bwt.rs`). -/
def countsOf (L : List UInt8) : Array ℕ :=
  L.foldl (fun acc b =>
    let idx := b.toNat
    acc.set! idx (acc.getD idx 0 + 1)) (Array.replicate 256 0)

/-- Build the 256-entry bucket-start array `ftab` matching `src/bwt.rs:531-537, 817-822`. -/
def buildFtabAux (counts : Array ℕ) (b cum : ℕ) (ftab : Array ℕ) : Array ℕ :=
  if b < 256 then
    let ftab' := ftab.set! b cum
    let cum' := cum + counts.getD b 0
    buildFtabAux counts (b + 1) cum' ftab'
  else
    ftab
termination_by 256 - b

def buildFtab (counts : Array ℕ) : Array ℕ :=
  buildFtabAux counts 0 0 (Array.replicate 256 0)

/-! ### Executable `LF` and `Ψ` Tables (`src/bwt.rs:525`, `src/bwt.rs:814`) -/

/-- Tail-recursive pass filling `tt_lf[i] = (L[i], LF(i))` (`src/bwt.rs:525` `build_lf`). -/
def buildLfAux (L : Array UInt8) (i : ℕ) (ftab : Array ℕ) (tt : Array (UInt8 × ℕ)) :
    Array (UInt8 × ℕ) :=
  if h : i < L.size then
    let c := L[i]
    let ci := c.toNat
    let lfPos := ftab.getD ci 0
    let ftab' := ftab.set! ci (lfPos + 1)
    let tt' := tt.push (c, lfPos)
    buildLfAux L (i + 1) ftab' tt'
  else
    tt
termination_by L.size - i

/-- Concrete executable `LF`-table builder matching `src/bwt.rs:525` (`build_lf`). -/
def buildLfTable (L : List UInt8) : Array (UInt8 × ℕ) :=
  let counts := countsOf L
  let ftab := buildFtab counts
  buildLfAux L.toArray 0 ftab (Array.mkEmpty L.length)

/-- Tail-recursive scatter pass filling `tt_psi[LF(i)] = (L[LF(i)], i)` (`src/bwt.rs:814` `build_two_pass`). -/
def buildPsiAux (L : Array UInt8) (i : ℕ) (ftab : Array ℕ) (tt : Array (UInt8 × ℕ)) :
    Array (UInt8 × ℕ) :=
  if h : i < L.size then
    let c := L[i]
    let ci := c.toNat
    let k := ftab.getD ci 0
    let ftab' := ftab.set! ci (k + 1)
    let oldByte := (tt.getD k (0, 0)).1
    let tt' := tt.set! k (oldByte, i)
    buildPsiAux L (i + 1) ftab' tt'
  else
    tt
termination_by L.size - i

/-- Concrete executable forward `Ψ`-table builder matching `src/bwt.rs:814` (`build_two_pass`). -/
def buildPsiTable (L : List UInt8) : Array (UInt8 × ℕ) :=
  let arr := L.toArray
  let counts := countsOf L
  let ftab := buildFtab counts
  let init := arr.map fun c => (c, 0)
  buildPsiAux arr 0 ftab init

/-! ### Proofs: Counting-Sort Histograms, Prefix Sums, and `LF` / `Ψ` Table Exactness -/

private theorem foldl_counts_inv (L : List UInt8) (init : Array ℕ) (hsz : init.size = 256) :
    let res := L.foldl (fun acc b =>
      let idx := b.toNat
      acc.set! idx (acc.getD idx 0 + 1)) init
    res.size = 256 ∧
    ∀ d < 256, res.getD d 0 = init.getD d 0 + L.countP (fun b => decide (b.toNat = d)) := by
  induction L generalizing init with
  | nil =>
    exact ⟨hsz, fun _ _ => by simp⟩
  | cons x xs ih =>
    have hx : x.toNat < 256 := x.toBitVec.isLt
    let step := init.set! x.toNat (init.getD x.toNat 0 + 1)
    have hsz' : step.size = 256 := by rw [size_setBang, hsz]
    obtain ⟨hres_sz, hres_get⟩ := ih step hsz'
    refine ⟨hres_sz, fun d hd => ?_⟩
    simp only [List.foldl_cons, List.countP_cons]
    rw [hres_get d hd]
    by_cases hdx : d = x.toNat
    · subst hdx
      have hst : step.getD x.toNat 0 = init.getD x.toNat 0 + 1 :=
        getD_setBang_self init x.toNat _ 0 (hsz.symm ▸ hx)
      rw [hst]
      simp; omega
    · have hst : step.getD d 0 = init.getD d 0 :=
        getD_setBang_ne init x.toNat d _ 0 hdx
      rw [hst]
      have hne : x.toNat ≠ d := Ne.symm hdx
      simp [hne]

private theorem countP_eq_finset_card (L : List UInt8) (d : ℕ) :
    L.countP (fun b => decide (b.toNat = d)) =
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat = d).card := by
  induction L with
  | nil => simp
  | cons x xs ih =>
    simp only [List.countP_cons, ih]
    let s0 := Finset.univ.filter fun j : Fin (x :: xs).length => (x :: xs)[j.val].toNat = d
    have hcard_tail :
        (s0.filter fun j => j.val ≠ 0).card =
        (Finset.univ.filter fun j : Fin xs.length => xs[j.val].toNat = d).card := by
      refine Finset.card_bij (fun j hj => ⟨j.val - 1, by
          have hne : j.val ≠ 0 := (Finset.mem_filter.mp hj).2
          have hlt : j.val < xs.length + 1 := j.isLt
          omega⟩)
        (fun j hj => ?_) (fun j₁ hj₁ j₂ hj₂ heq => ?_) (fun k hk => ?_)
      · simp only [Finset.mem_filter, Finset.mem_univ, true_and, s0] at hj ⊢
        rcases j with ⟨k, hk⟩
        cases k with
        | zero => exact absurd rfl hj.2
        | succ m => exact hj.1
      · have hne1 : j₁.val ≠ 0 := (Finset.mem_filter.mp hj₁).2
        have hne2 : j₂.val ≠ 0 := (Finset.mem_filter.mp hj₂).2
        have hval : j₁.val - 1 = j₂.val - 1 := congrArg Fin.val heq
        exact Fin.ext (by omega)
      · refine ⟨⟨k.val + 1, by simp [k.isLt]⟩, ?_, Fin.ext (by simp)⟩
        simp only [Finset.mem_filter, Finset.mem_univ, true_and, s0] at hk ⊢
        exact ⟨by simpa using hk, by omega⟩
    have hunion : s0 = (s0.filter fun j => j.val = 0) ∪ (s0.filter fun j => j.val ≠ 0) := by
      ext j
      simp only [Finset.mem_union, Finset.mem_filter]
      by_cases h0 : j.val = 0 <;> simp [h0]
    have hdisj : Disjoint (s0.filter fun j => j.val = 0) (s0.filter fun j => j.val ≠ 0) := by
      rw [Finset.disjoint_filter]; intro j _ h1 h2; exact h2 h1
    have hcard0 : (s0.filter fun j => j.val = 0).card = if x.toNat = d then 1 else 0 := by
      by_cases hx : x.toNat = d
      · have heq : s0.filter (fun j => j.val = 0) = {⟨0, by simp⟩} := by
          ext j
          simp only [Finset.mem_filter, Finset.mem_univ, true_and, Finset.mem_singleton, s0]
          constructor
          · rintro ⟨_, h0⟩; exact Fin.ext h0
          · rintro rfl; exact ⟨by simpa using hx, rfl⟩
        rw [heq, Finset.card_singleton]; simp [hx]
      · have heq : s0.filter (fun j => j.val = 0) = ∅ := by
          ext j
          simp only [Finset.mem_filter, Finset.mem_univ, true_and, Finset.notMem_empty,
            iff_false, s0]
          rintro ⟨hj, h0⟩
          have : x.toNat = d := by simpa [h0] using hj
          exact hx this
        rw [heq, Finset.card_empty]; simp [hx]
    have hsplit : s0.card = (if x.toNat = d then 1 else 0) +
        (Finset.univ.filter fun j : Fin xs.length => xs[j.val].toNat = d).card := by
      rw [← hcard0, ← hcard_tail, ← Finset.card_union_of_disjoint hdisj, ← hunion]
    change (Finset.univ.filter fun j : Fin xs.length => xs[j.val].toNat = d).card +
        (if decide (x.toNat = d) = true then 1 else 0) = s0.card
    rw [hsplit]
    by_cases hx : x.toNat = d <;> simp [hx, Nat.add_comm]

theorem countsOf_spec (L : List UInt8) :
    (countsOf L).size = 256 ∧
    ∀ d < 256, (countsOf L).getD d 0 =
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat = d).card := by
  unfold countsOf
  have h0 : (Array.replicate 256 0).size = 256 := by simp
  obtain ⟨hsz, hget⟩ := foldl_counts_inv L (Array.replicate 256 0) h0
  refine ⟨hsz, fun d hd => ?_⟩
  rw [hget d hd, countP_eq_finset_card]
  simp [Array.getD, hd]

private theorem buildFtabAux_spec (L : List UInt8) (b : ℕ) (hb : b ≤ 256)
    (ftab : Array ℕ) (hsz : ftab.size = 256)
    (hcum : ∀ k < b, ftab.getD k 0 =
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < k).card)
    (cum : ℕ)
    (hcum_eq : cum = (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < b).card) :
    let res := buildFtabAux (countsOf L) b cum ftab
    res.size = 256 ∧
    ∀ k < 256, res.getD k 0 =
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < k).card := by
  induction hrem : 256 - b generalizing b cum ftab with
  | zero =>
    have hbeq : b = 256 := by omega
    subst hbeq
    unfold buildFtabAux
    simp only [lt_irrefl, ↓reduceIte]
    exact ⟨hsz, hcum⟩
  | succ m ih =>
    have hblt : b < 256 := by omega
    unfold buildFtabAux
    simp only [hblt, ↓reduceIte]
    let ftab' := ftab.set! b cum
    have hsz' : ftab'.size = 256 := by rw [size_setBang, hsz]
    have hcum' : ∀ k < b + 1, ftab'.getD k 0 =
        (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < k).card := by
      intro k hk
      by_cases hkb : k = b
      · rw [hkb, getD_setBang_self ftab b cum 0 (hsz.symm ▸ hblt), hcum_eq]
      · rw [getD_setBang_ne ftab b k cum 0 hkb]
        exact hcum k (by omega)
    have hcum_next : cum + (countsOf L).getD b 0 =
        (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < b + 1).card := by
      rw [hcum_eq, (countsOf_spec L).2 b hblt]
      have hunion :
          (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < b + 1) =
          (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < b) ∪
          (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat = b) := by
        ext j; simp only [Finset.mem_filter, Finset.mem_univ, true_and, Finset.mem_union]; omega
      have hdisj : Disjoint
          (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < b)
          (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat = b) := by
        rw [Finset.disjoint_filter]; intro j _ h1 h2; omega
      rw [hunion, Finset.card_union_of_disjoint hdisj]
    exact ih (b + 1) (by omega) ftab' hsz' hcum' (cum + (countsOf L).getD b 0) hcum_next (by omega)

theorem buildFtab_spec (L : List UInt8) :
    (buildFtab (countsOf L)).size = 256 ∧
    ∀ k < 256, (buildFtab (countsOf L)).getD k 0 =
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < k).card :=
  buildFtabAux_spec L 0 (by omega) (Array.replicate 256 0) (by simp)
    (fun _ hk => absurd hk (Nat.not_lt_zero _)) 0 (by simp)

private theorem uint8_lt_iff_toNat_lt (a b : UInt8) : a < b ↔ a.toNat < b.toNat := Iff.rfl

private theorem uint8_eq_iff_toNat_eq (a b : UInt8) : a = b ↔ a.toNat = b.toNat := by
  constructor
  · intro h; subst h; rfl
  · exact UInt8.eq_of_toBitVec_eq ∘ BitVec.eq_of_toNat_eq

private theorem lf_val_eq_toNat_counts (L : List UInt8) (i : Fin L.length) :
    (LeanBwt.lf (colOfList L) i).val =
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < L[i.val].toNat).card +
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat = L[i.val].toNat ∧ j.val < i.val).card := by
  rw [LeanBwt.lf_val_eq_count (colOfList L) i]
  refine congrArg₂ (· + ·) ?_ ?_
  · congr 1
  · congr 1

private theorem ftab_step_inv (L : List UInt8) (i : ℕ) (hilt : i < L.length)
    (ftab : Array ℕ) (hftab_sz : ftab.size = 256)
    (hftab : ∀ d < 256, ftab.getD d 0 =
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < d).card +
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat = d ∧ j.val < i).card) :
    let c := L[i]'hilt
    let ftab' := ftab.set! c.toNat (ftab.getD c.toNat 0 + 1)
    ftab'.size = 256 ∧
    ∀ d < 256, ftab'.getD d 0 =
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < d).card +
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat = d ∧ j.val < i + 1).card := by
  intro c ftab'
  have hci : c.toNat < 256 := c.toBitVec.isLt
  refine ⟨by rw [size_setBang, hftab_sz], fun d hd => ?_⟩
  by_cases hdc : d = c.toNat
  · subst hdc
    rw [getD_setBang_self ftab c.toNat _ 0 (hftab_sz.symm ▸ hci), hftab c.toNat hci]
    have hset :
        (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat = c.toNat ∧ j.val < i + 1) =
        insert ⟨i, hilt⟩ (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat = c.toNat ∧ j.val < i) := by
      ext j
      simp only [Finset.mem_filter, Finset.mem_univ, true_and, Finset.mem_insert]
      constructor
      · rintro ⟨hj, hlt⟩
        rcases Nat.lt_succ_iff_lt_or_eq.mp hlt with h1 | h2
        · exact Or.inr ⟨hj, h1⟩
        · exact Or.inl (Fin.ext h2)
      · rintro (rfl | ⟨hj, hlt⟩)
        · exact ⟨rfl, Nat.lt_succ_self i⟩
        · exact ⟨hj, Nat.lt_succ_of_lt hlt⟩
    have hnot : (⟨i, hilt⟩ : Fin L.length) ∉
        Finset.univ.filter (fun j : Fin L.length => L[j.val].toNat = c.toNat ∧ j.val < i) := by
      simp
    rw [hset, Finset.card_insert_of_notMem hnot, Nat.add_assoc]
  · rw [getD_setBang_ne ftab c.toNat d _ 0 hdc, hftab d hd]
    congr 1; congr 1; ext j
    simp only [Finset.mem_filter, Finset.mem_univ, true_and]
    constructor
    · rintro ⟨hj, hlt⟩; exact ⟨hj, Nat.lt_succ_of_lt hlt⟩
    · rintro ⟨hj, hlt⟩
      rcases Nat.lt_succ_iff_lt_or_eq.mp hlt with h1 | h2
      · exact ⟨hj, h1⟩
      · exfalso
        have hj_eq : j = ⟨i, hilt⟩ := Fin.ext h2
        subst hj_eq
        exact hdc hj.symm

private theorem buildLfAux_spec (L : List UInt8) (i : ℕ) (hi : i ≤ L.length)
    (ftab : Array ℕ) (hftab_sz : ftab.size = 256)
    (hftab : ∀ d < 256, ftab.getD d 0 =
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < d).card +
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat = d ∧ j.val < i).card)
    (tt : Array (UInt8 × ℕ)) (htt_sz : tt.size = i)
    (htt : ∀ (k : ℕ) (hk : k < i),
      tt[k]'(htt_sz.symm ▸ hk) =
        (L[k]'(lt_of_lt_of_le hk hi),
         (LeanBwt.lf (colOfList L) ⟨k, lt_of_lt_of_le hk hi⟩).val)) :
    ∃ hsz : (buildLfAux L.toArray i ftab tt).size = L.length,
      ∀ (k : Fin L.length), (buildLfAux L.toArray i ftab tt)[k.val]'(hsz.symm ▸ k.isLt) =
        (L[k.val], (LeanBwt.lf (colOfList L) k).val) := by
  induction hrem : L.length - i generalizing i ftab tt with
  | zero =>
    have hieq : i = L.length := by omega
    subst hieq
    unfold buildLfAux
    have hnot : ¬ (L.length < L.toArray.size) := by simp
    simp only [hnot, ↓reduceDIte]
    exact ⟨htt_sz, fun k => htt k.val k.isLt⟩
  | succ m ih =>
    have hilt : i < L.length := by omega
    have hilt_arr : i < L.toArray.size := by simpa using hilt
    unfold buildLfAux
    simp only [hilt_arr, ↓reduceDIte]
    have hc_eq : L.toArray[i]'hilt_arr = L[i]'hilt := by simp
    have hci : (L[i]'hilt).toNat < 256 := (L[i]'hilt).toBitVec.isLt
    have hlfPos : ftab.getD (L[i]'hilt).toNat 0 = (LeanBwt.lf (colOfList L) ⟨i, hilt⟩).val := by
      rw [hftab _ hci, lf_val_eq_toNat_counts]
    obtain ⟨hftab'_sz, hftab'⟩ := ftab_step_inv L i hilt ftab hftab_sz hftab
    let tt' := tt.push (L[i]'hilt, ftab.getD (L[i]'hilt).toNat 0)
    have htt'_sz : tt'.size = i + 1 := by simp [tt', htt_sz]
    have htt' : ∀ (k : ℕ) (hk : k < i + 1),
        tt'[k]'(htt'_sz.symm ▸ hk) =
          (L[k]'(lt_of_lt_of_le hk (by omega)),
           (LeanBwt.lf (colOfList L) ⟨k, lt_of_lt_of_le hk (by omega)⟩).val) := by
      intro k hk
      rcases Nat.lt_succ_iff_lt_or_eq.mp hk with hlt | heq
      · simp only [tt', Array.getElem_push_lt (htt_sz.symm ▸ hlt)]
        exact htt k hlt
      · subst heq
        have hidx : tt.size = k := htt_sz
        simp only [tt', Array.getElem_push, hidx, lt_irrefl, ↓reduceDIte, hlfPos]
    simpa only [hc_eq] using ih (i + 1) (by omega) _ hftab'_sz hftab' tt' htt'_sz htt' (by omega)

/-- **Theorem (`buildLfTable_size`):** `buildLfTable L` has length `L.length`. -/
theorem buildLfTable_size (L : List UInt8) : (buildLfTable L).size = L.length :=
  (buildLfAux_spec L 0 (Nat.zero_le _) (buildFtab (countsOf L))
    (buildFtab_spec L).1 (fun d hd => by simp [(buildFtab_spec L).2 d hd])
    (Array.mkEmpty L.length) (by simp) (fun _ hk => absurd hk (Nat.not_lt_zero _))).1

/-- **Theorem (`buildLfTable_getElem`):** Entry `i` of `buildLfTable L` (matching `src/bwt.rs:525`
`build_lf`) is `(L[i], (lf L i).val)`. -/
theorem buildLfTable_getElem (L : List UInt8) (i : Fin L.length) :
    (buildLfTable L)[i.val]'(by rw [buildLfTable_size]; exact i.isLt) =
      (L[i.val], (LeanBwt.lf (colOfList L) i).val) :=
  (buildLfAux_spec L 0 (Nat.zero_le _) (buildFtab (countsOf L))
    (buildFtab_spec L).1 (fun d hd => by simp [(buildFtab_spec L).2 d hd])
    (Array.mkEmpty L.length) (by simp) (fun _ hk => absurd hk (Nat.not_lt_zero _))).2 i

private theorem buildPsiAux_spec (L : List UInt8) (i : ℕ) (hi : i ≤ L.length)
    (ftab : Array ℕ) (hftab_sz : ftab.size = 256)
    (hftab : ∀ d < 256, ftab.getD d 0 =
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat < d).card +
      (Finset.univ.filter fun j : Fin L.length => L[j.val].toNat = d ∧ j.val < i).card)
    (tt : Array (UInt8 × ℕ)) (htt_sz : tt.size = L.length)
    (htt_byte : ∀ (s : Fin L.length), (tt[s.val]'(htt_sz.symm ▸ s.isLt)).1 = L[s.val])
    (htt_link : ∀ (k : Fin L.length), k.val < i →
      (tt[(LeanBwt.lf (colOfList L) k).val]'(htt_sz.symm ▸ (LeanBwt.lf (colOfList L) k).isLt)).2 = k.val) :
    ∃ hsz : (buildPsiAux L.toArray i ftab tt).size = L.length,
      ∀ (s : Fin L.length),
        (buildPsiAux L.toArray i ftab tt)[s.val]'(hsz.symm ▸ s.isLt) =
          (L[s.val], (Tuple.sort (colOfList L) s).val) := by
  induction hrem : L.length - i generalizing i ftab tt with
  | zero =>
    have hieq : i = L.length := by omega
    subst hieq
    unfold buildPsiAux
    have hnot : ¬ (L.length < L.toArray.size) := by simp
    simp only [hnot, ↓reduceDIte]
    refine ⟨htt_sz, fun s => Prod.ext (htt_byte s) ?_⟩
    let k : Fin L.length := Tuple.sort (colOfList L) s
    have hlf_k : LeanBwt.lf (colOfList L) k = s := by simp [k, LeanBwt.lf]
    have hlink := htt_link k k.isLt
    simpa [hlf_k] using hlink
  | succ m ih =>
    have hilt : i < L.length := by omega
    have hilt_arr : i < L.toArray.size := by simpa using hilt
    unfold buildPsiAux
    simp only [hilt_arr, ↓reduceDIte]
    have hc_eq : L.toArray[i]'hilt_arr = L[i]'hilt := by simp
    have hci : (L[i]'hilt).toNat < 256 := (L[i]'hilt).toBitVec.isLt
    let lfIdx : Fin L.length := LeanBwt.lf (colOfList L) ⟨i, hilt⟩
    let k := ftab.getD (L[i]'hilt).toNat 0
    have hk_eq : k = lfIdx.val := by
      simp only [k, lfIdx, hftab _ hci, lf_val_eq_toNat_counts]
    have hk_lt : k < L.length := hk_eq ▸ lfIdx.isLt
    obtain ⟨hftab'_sz, hftab'⟩ := ftab_step_inv L i hilt ftab hftab_sz hftab
    let oldByte := (tt.getD k (0, 0)).1
    have holdByte : oldByte = L[k]'hk_lt := by
      have hk_sz : k < tt.size := htt_sz.symm ▸ hk_lt
      simp only [oldByte, Array.getD, hk_sz, ↓reduceDIte]
      exact htt_byte ⟨k, hk_lt⟩
    let tt' := tt.set! k (oldByte, i)
    have htt'_sz : tt'.size = L.length := by rw [size_setBang, htt_sz]
    have htt'_byte : ∀ (s : Fin L.length), (tt'[s.val]'(htt'_sz.symm ▸ s.isLt)).1 = L[s.val] := by
      intro s
      by_cases hsk : s.val = k
      · have hval : (tt'[s.val]'(htt'_sz.symm ▸ s.isLt)) = (oldByte, i) := by
          simp [tt', hsk]
        rw [hval]
        simpa [hsk] using holdByte
      · rw [getElem_setBang_ne tt k s.val (oldByte, i) (htt'_sz.symm ▸ s.isLt) hsk]
        exact htt_byte s
    have htt'_link : ∀ (j : Fin L.length), j.val < i + 1 →
        (tt'[(LeanBwt.lf (colOfList L) j).val]'(htt'_sz.symm ▸ (LeanBwt.lf (colOfList L) j).isLt)).2 = j.val := by
      intro j hj
      rcases Nat.lt_succ_iff_lt_or_eq.mp hj with hlt | heq
      · have hne : (LeanBwt.lf (colOfList L) j).val ≠ k := by
          rw [hk_eq]
          intro hfeq
          have hj_eq : j = ⟨i, hilt⟩ := (LeanBwt.lf (colOfList L)).injective (Fin.ext hfeq)
          have : j.val = i := congrArg Fin.val hj_eq
          omega
        rw [getElem_setBang_ne tt k (LeanBwt.lf (colOfList L) j).val (oldByte, i)
          (htt'_sz.symm ▸ (LeanBwt.lf (colOfList L) j).isLt) hne]
        exact htt_link j hlt
      · have hj_eq : j = ⟨i, hilt⟩ := Fin.ext heq
        subst hj_eq
        have hval : (LeanBwt.lf (colOfList L) ⟨i, hilt⟩).val = k := hk_eq.symm
        simp [tt', hval]
    simpa only [hc_eq] using ih (i + 1) (by omega) _ hftab'_sz hftab' tt' htt'_sz htt'_byte htt'_link (by omega)

/-- **Theorem (`buildPsiTable_size`):** `buildPsiTable L` has length `L.length`. -/
theorem buildPsiTable_size (L : List UInt8) : (buildPsiTable L).size = L.length :=
  (buildPsiAux_spec L 0 (Nat.zero_le _) (buildFtab (countsOf L))
    (buildFtab_spec L).1 (fun d hd => by simp [(buildFtab_spec L).2 d hd])
    (L.toArray.map fun c => (c, 0)) (by simp)
    (fun s => by simp) (fun _ hk => absurd hk (Nat.not_lt_zero _))).1

/-- **Theorem (`buildPsiTable_getElem`):** Entry `s` of `buildPsiTable L` (matching `src/bwt.rs:814`
`build_two_pass` / `build`) is `(L[s], (Tuple.sort L s).val)`. -/
theorem buildPsiTable_getElem (L : List UInt8) (s : Fin L.length) :
    (buildPsiTable L)[s.val]'(by rw [buildPsiTable_size]; exact s.isLt) =
      (L[s.val], (Tuple.sort (colOfList L) s).val) :=
  (buildPsiAux_spec L 0 (Nat.zero_le _) (buildFtab (countsOf L))
    (buildFtab_spec L).1 (fun d hd => by simp [(buildFtab_spec L).2 d hd])
    (L.toArray.map fun c => (c, 0)) (by simp)
    (fun s => by simp) (fun _ hk => absurd hk (Nat.not_lt_zero _))).2 s

/-- **`TVector` Bounds Safety Invariant (`src/bwt.rs:484-486`):** every link stored in
`buildLfTable` and `buildPsiTable` is strictly below `L.length`. -/
theorem buildLfTable_links_lt (L : List UInt8) (i : Fin L.length) :
    ((buildLfTable L)[i.val]'(by rw [buildLfTable_size]; exact i.isLt)).2 < L.length := by
  rw [buildLfTable_getElem L i]
  exact (LeanBwt.lf (colOfList L) i).isLt

theorem buildPsiTable_links_lt (L : List UInt8) (s : Fin L.length) :
    ((buildPsiTable L)[s.val]'(by rw [buildPsiTable_size]; exact s.isLt)).2 < L.length := by
  rw [buildPsiTable_getElem L s]
  exact (Tuple.sort (colOfList L) s).isLt

/-! ### Executable Forward Walk (`src/bwt.rs:866` `walk`) -/

/-- Step `k` times forward in the `Ψ`-table `tt` from current entry `p`. -/
def walkPlainAux (tt : Array (UInt8 × ℕ)) (p : UInt8 × ℕ) : ℕ → List UInt8
  | 0 => []
  | k + 1 =>
    let p' := tt.getD p.2 (0, 0)
    p'.1 :: walkPlainAux tt p' k

/-- Concrete executable plain BWT inversion matching `src/bwt.rs:222,866` (`Plain::invert`)
and `src/lib.rs:596,632` (`BadOrigPtr`). -/
def walkPlain (L : List UInt8) (origPtr : ℕ) : Except InvertError (List UInt8) :=
  if origPtr < L.length then
    let tt := buildPsiTable L
    let p0 := tt.getD origPtr (0, 0)
    .ok (walkPlainAux tt p0 L.length)
  else
    .error .badOrigPtr

private theorem walkPlainAux_eq_ofFn (L : List UInt8) (k : ℕ) (r : Fin L.length) :
    walkPlainAux (buildPsiTable L) ((buildPsiTable L).getD r.val (0, 0)) k =
      List.ofFn fun u : Fin k => colOfList L ((Tuple.sort (colOfList L))^[u.val + 1] r) := by
  induction k generalizing r with
  | zero => rfl
  | succ m ih =>
    have hsz := buildPsiTable_size L
    let r' : Fin L.length := Tuple.sort (colOfList L) r
    have hp_val : (buildPsiTable L).getD r.val (0, 0) = (L[r.val], r'.val) := by
      simp only [Array.getD, hsz, r.isLt, ↓reduceDIte]
      exact buildPsiTable_getElem L r
    have hp'_val : (buildPsiTable L).getD r'.val (0, 0) = (L[r'.val], (Tuple.sort (colOfList L) r').val) := by
      simp only [Array.getD, hsz, r'.isLt, ↓reduceDIte]
      exact buildPsiTable_getElem L r'
    unfold walkPlainAux
    rw [hp_val]
    dsimp only
    rw [ih r', hp'_val, List.ofFn_succ]
    rfl

/-- **Theorem (`walkPlain_eq_refCheckedInvert`):** Executable `walkPlain` agrees identically with
`refCheckedInvert` (hence `LeanBwt.invertBWT`) on **every** byte list `L` and **every** `origPtr`. -/
theorem walkPlain_eq_refCheckedInvert (L : List UInt8) (origPtr : ℕ) :
    walkPlain L origPtr = refCheckedInvert L origPtr := by
  unfold walkPlain
  split_ifs with h
  · rw [refCheckedInvert_eq_refForwardWalk L h]
    dsimp only
    congr 1
    exact walkPlainAux_eq_ofFn L L.length ⟨origPtr, h⟩
  · simp [refCheckedInvert, h]

/-- **Theorem (`walkPlain_err_iff`):** `walkPlain` fails with `InvertError.badOrigPtr` if and only
if `origPtr ≥ L.length` (in particular on any empty block `L = []`). -/
theorem walkPlain_err_iff (L : List UInt8) (origPtr : ℕ) :
    walkPlain L origPtr = .error .badOrigPtr ↔ L.length ≤ origPtr := by
  rw [walkPlain_eq_refCheckedInvert]
  unfold refCheckedInvert
  split_ifs with h
  · constructor
    · intro heq; cases heq
    · omega
  · constructor
    · intro _; omega
    · intro _; rfl

private theorem refForwardWalk_ofFn {n : ℕ} (L : Fin n → UInt8) (origPtr : Fin n) :
    refForwardWalk (List.ofFn L) ⟨origPtr.val, by simp⟩ =
      List.ofFn fun j : Fin n => L ((Tuple.sort L)^[j.val + 1] origPtr) := by
  have hlen : (List.ofFn L).length = n := List.length_ofFn
  let e : Fin (List.ofFn L).length ≃o Fin n := Fin.castOrderIso hlen
  have hcol : ∀ i : Fin (List.ofFn L).length, colOfList (List.ofFn L) i = L (e i) := fun i => by
    simp [colOfList, e]
    rfl
  have hsort_eq : ∀ k : Fin (List.ofFn L).length,
      e (Tuple.sort (colOfList (List.ofFn L)) k) = Tuple.sort L (e k) := by
    let σ : Equiv.Perm (Fin n) := (e.toEquiv.symm.trans (Tuple.sort (colOfList (List.ofFn L)))).trans e.toEquiv
    have hmono : Monotone (L ∘ σ) := by
      intro a b hab
      have h1 : colOfList (List.ofFn L) (Tuple.sort (colOfList (List.ofFn L)) (e.symm a)) ≤
          colOfList (List.ofFn L) (Tuple.sort (colOfList (List.ofFn L)) (e.symm b)) :=
        Tuple.monotone_sort (colOfList (List.ofFn L)) (e.symm.monotone hab)
      simpa [σ, hcol] using h1
    have hstab : ∀ {a b : Fin n}, a ≤ b → L (σ a) = L (σ b) → σ a ≤ σ b := by
      intro a b hab heq
      have h1 : colOfList (List.ofFn L) (Tuple.sort (colOfList (List.ofFn L)) (e.symm a)) =
          colOfList (List.ofFn L) (Tuple.sort (colOfList (List.ofFn L)) (e.symm b)) := by
        simpa [σ, hcol] using heq
      have h2 := Tuple.isStable_sort (colOfList (List.ofFn L)) (e.symm.monotone hab) h1
      exact e.monotone h2
    have huniq : σ = Tuple.sort L := by
      apply Equiv.ext
      intro a
      have hval : (σ.symm (σ a)).val = ((Tuple.sort L).symm (σ a)).val := by
        have hlt_iff : ∀ x y : Fin n, σ.symm x < σ.symm y ↔ (Tuple.sort L).symm x < (Tuple.sort L).symm y := by
          intro x y
          rw [LeanBwt.lf_lt_lf_iff L x y]
          constructor
          · intro hlt
            have hle : L x ≤ L y := by simpa using hmono hlt.le
            rcases hle.lt_or_eq with hltL | heqL
            · exact Or.inl hltL
            · refine Or.inr ⟨heqL, lt_of_le_of_ne ?_ ?_⟩
              · have := hstab hlt.le (by simpa using heqL)
                simpa using this
              · rintro rfl; exact lt_irrefl _ hlt
          · rintro (hltL | ⟨heqL, hxy⟩)
            · by_contra hge
              have hle : L y ≤ L x := by simpa using hmono (not_lt.mp hge)
              exact not_lt_of_ge hle hltL
            · by_contra hge
              have hle := hstab (not_lt.mp hge) (by simpa using heqL.symm)
              simp only [Equiv.apply_symm_apply] at hle
              exact not_lt_of_ge hle hxy
        have hcard1 : (σ.symm (σ a)).val = (Finset.univ.filter fun j : Fin n => σ.symm j < σ.symm (σ a)).card := by
          have h1 := Fin.card_Iio (σ.symm (σ a))
          rw [show Finset.Iio (σ.symm (σ a)) = Finset.univ.filter (fun k : Fin n => k < σ.symm (σ a)) by
            ext; simp] at h1
          rw [← h1]
          refine Finset.card_bij (fun k _ => σ k) (fun k hk => ?_) (fun _ _ _ _ h => σ.injective h) (fun j hj => ?_)
          · simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hk ⊢; simpa using hk
          · refine ⟨σ.symm j, ?_, by simp⟩
            simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hj ⊢; exact hj
        have hcard2 : ((Tuple.sort L).symm (σ a)).val =
            (Finset.univ.filter fun j : Fin n => (Tuple.sort L).symm j < (Tuple.sort L).symm (σ a)).card := by
          have h2 := Fin.card_Iio ((Tuple.sort L).symm (σ a))
          rw [show Finset.Iio ((Tuple.sort L).symm (σ a)) =
            Finset.univ.filter (fun k : Fin n => k < (Tuple.sort L).symm (σ a)) by ext; simp] at h2
          rw [← h2]
          refine Finset.card_bij (fun k _ => Tuple.sort L k) (fun k hk => ?_)
            (fun _ _ _ _ h => (Tuple.sort L).injective h) (fun j hj => ?_)
          · simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hk ⊢; simpa using hk
          · refine ⟨(Tuple.sort L).symm j, ?_, by simp⟩
            simp only [Finset.mem_filter, Finset.mem_univ, true_and] at hj ⊢; exact hj
        rw [hcard1, hcard2]
        congr 1; ext j
        simp only [Finset.mem_filter, Finset.mem_univ, true_and]
        exact hlt_iff j (σ a)
      have hsymm_eq : σ.symm (σ a) = (Tuple.sort L).symm (σ a) := Fin.ext hval
      simpa using (congrArg (Tuple.sort L) hsymm_eq).symm
    intro k
    have := congrArg (fun f => f (e k)) huniq
    simpa [σ] using this
  have hiter : ∀ m : ℕ, ∀ k : Fin (List.ofFn L).length,
      e ((Tuple.sort (colOfList (List.ofFn L)))^[m] k) = (Tuple.sort L)^[m] (e k) := by
    intro m
    induction m with
    | zero => intro k; rfl
    | succ m ih =>
      intro k
      rw [Function.iterate_succ_apply', Function.iterate_succ_apply', hsort_eq, ih]
  apply List.ext_getElem
  · simp [refForwardWalk, hlen]
  · intro j _ _
    simp only [refForwardWalk, List.getElem_ofFn, hcol, hiter]
    congr 1

/-- **Theorem (`walkPlain_bwt`):** On any non-empty block `t : Fin n → UInt8`, executable
`walkPlain` applied to `(bwtLast t, bwtOrigPtr t)` recovers `List.ofFn t` exactly. -/
theorem walkPlain_bwt {n : ℕ} [NeZero n] (t : Fin n → UInt8) :
    walkPlain (List.ofFn (LeanBwt.bwtLast t)) (LeanBwt.bwtOrigPtr t).val = .ok (List.ofFn t) := by
  have hlen : (List.ofFn (LeanBwt.bwtLast t)).length = n := List.length_ofFn
  have horig : (LeanBwt.bwtOrigPtr t).val < (List.ofFn (LeanBwt.bwtLast t)).length := by
    rw [hlen]; exact (LeanBwt.bwtOrigPtr t).isLt
  rw [walkPlain_eq_refCheckedInvert, refCheckedInvert_eq_refForwardWalk _ horig]
  congr 1
  rw [refForwardWalk_ofFn (LeanBwt.bwtLast t) (LeanBwt.bwtOrigPtr t)]
  congr 1
  funext j
  exact LeanBwt.bwtLast_iterate_psi_origPtr t j

/-! ### Geometric Doubling `repeat_cycle` (`src/bwt.rs:937`, `src/open.rs:3449`) -/

/-- Exact cyclic repetition of a list `w` to length `n`: index `j` holds `w[j % w.length]`. -/
def cyclicTile {α : Type*} (n : ℕ) (w : List α) (hw : 0 < w.length) : List α :=
  List.ofFn fun j : Fin n => w[j.val % w.length]'(Nat.mod_lt _ hw)

/-- Geometric doubling loop matching `src/bwt.rs:937` (`repeat_cycle`) and `src/open.rs:3449`
(`repeat`): repeatedly appends `acc.take (min acc.length (n - acc.length))` until `acc.length ≥ n`. -/
def repeatDoublingAux {α : Type*} (n : ℕ) (acc : List α) (hpos : 0 < acc.length) : List α :=
  if h : acc.length < n then
    let take := min acc.length (n - acc.length)
    have htake_pos : 0 < take := by omega
    have hlen_gt : acc.length < (acc ++ acc.take take).length := by
      rw [List.length_append, List.length_take]; omega
    repeatDoublingAux n (acc ++ acc.take take) (lt_trans hpos hlen_gt)
  else
    acc.take n
termination_by n - acc.length

/-- Repeat a non-empty period `w` to length `n` via geometric doubling. -/
def repeatDoubling {α : Type*} (n : ℕ) (w : List α) : List α :=
  if h : 0 < w.length then
    repeatDoublingAux n w h
  else
    []

private theorem repeatDoublingAux_spec {α : Type*} (n : ℕ) (w : List α) (hw : 0 < w.length)
    (acc : List α) (hpos : 0 < acc.length)
    (hdvd : acc.length < n → w.length ∣ acc.length)
    (hmod : ∀ u (hu : u < acc.length), acc[u]'hu = w[u % w.length]'(Nat.mod_lt _ hw)) :
    repeatDoublingAux n acc hpos = cyclicTile n w hw := by
  induction hrem : n - acc.length using Nat.strong_induction_on generalizing acc with
  | _ d ih =>
    unfold repeatDoublingAux
    split_ifs with hlt
    · let take := min acc.length (n - acc.length)
      let acc' := acc ++ acc.take take
      have htake_le : take ≤ acc.length := Nat.min_le_left _ _
      have htake_pos : 0 < take := by omega
      have hlen' : acc'.length = acc.length + take := by
        simp [acc', List.length_append, List.length_take, Nat.min_eq_left htake_le]
      have hdiv_acc : w.length ∣ acc.length := hdvd hlt
      have hdvd' : acc'.length < n → w.length ∣ acc'.length := by
        intro hlt'
        have htake_eq : take = acc.length := by
          have : acc.length < n - acc.length := by omega
          exact Nat.min_eq_left (Nat.le_of_lt this)
        rw [hlen', htake_eq]
        exact Nat.dvd_add hdiv_acc hdiv_acc
      have hmod' : ∀ u (hu : u < acc'.length), acc'[u]'hu = w[u % w.length]'(Nat.mod_lt _ hw) := by
        intro u hu
        simp only [acc']
        rw [List.getElem_append]
        split_ifs with hu1
        · exact hmod u hu1
        · rw [List.getElem_take]
          have hsub : u - acc.length < acc.length := by omega
          rw [hmod (u - acc.length) hsub]
          congr 1
          obtain ⟨q, hq⟩ := hdiv_acc
          have hadd : u = (u - acc.length) + w.length * q := by omega
          conv_rhs => rw [hadd, Nat.add_mul_mod_self_left]
      have hdec : n - acc'.length < d := by omega
      exact ih (n - acc'.length) hdec acc' _ hdvd' hmod' rfl
    · apply List.ext_getElem
      · simp [cyclicTile, List.length_take]; omega
      · intro u _ hu2
        have hu : u < n := by simpa [cyclicTile] using hu2
        simp only [List.getElem_take, cyclicTile, List.getElem_ofFn]
        exact hmod u (by omega)

/-- **Theorem (`repeatDoubling_eq_cyclic`):** For any non-empty period `w`, geometric doubling
`repeatDoubling n w` produces `cyclicTile n w`, whose `j`-th element is `w[j % w.length]`. -/
theorem repeatDoubling_eq_cyclic {α : Type*} (n : ℕ) (w : List α) (hw : 0 < w.length) :
    repeatDoubling n w = cyclicTile n w hw := by
  simp only [repeatDoubling, hw, ↓reduceDIte]
  exact repeatDoublingAux_spec n w hw w hw (fun _ => dvd_refl _) (fun u hu => by
    congr 1; exact (Nat.mod_eq_of_lt hu).symm)

/-! ### Executable Backward `LF` Walk (`src/bwt.rs:1072` `walk_back`) -/

/-- Step backward along `LF` from `cur`, prepending each visited byte to `acc` (writing last-to-first,
matching `out[n - 1 - k] = e as u8`), stopping when `LF(cur) = origPtr` or fuel hits `0`. -/
def walkBackAux (tt : Array (UInt8 × ℕ)) (origPtr cur : ℕ) : ℕ → List UInt8 → List UInt8
  | 0, acc => acc
  | fuel + 1, acc =>
    let e := tt.getD cur (0, 0)
    let acc' := e.1 :: acc
    let next := e.2
    if next == origPtr then
      acc'
    else
      walkBackAux tt origPtr next fuel acc'

/-- Concrete executable backward `LF` BWT inversion matching `src/bwt.rs:1072` (`walk_back`)
and `src/bwt.rs:525` (`build_lf`). -/
def walkBack (L : List UInt8) (origPtr : ℕ) : Except InvertError (List UInt8) :=
  if origPtr < L.length then
    let tt := buildLfTable L
    let cycle := walkBackAux tt origPtr origPtr L.length []
    .ok (repeatDoubling L.length cycle)
  else
    .error .badOrigPtr

private theorem firstReturnTime_singleton_le_card {α : Type*} [Fintype α] [DecidableEq α]
    (π : Equiv.Perm α) (r : α) :
    LeanBwt.firstReturnTime π {r} r (Set.mem_singleton r) ≤ Fintype.card α := by
  let m := LeanBwt.firstReturnTime π {r} r (Set.mem_singleton r)
  have hinj : Function.Injective (fun k : Fin m => π^[k.val] r) := by
    intro a b hab
    dsimp only at hab
    by_contra hne
    have hval : a.val ≠ b.val := fun h => hne (Fin.ext h)
    rcases Nat.lt_or_gt_of_ne hval with hlt | hgt
    · have hdiff : 0 < b.val - a.val ∧ b.val - a.val < m := ⟨by omega, by omega⟩
      have hcomp : π^[a.val] (π^[b.val - a.val] r) = π^[a.val] r := by
        rw [← Function.iterate_add_apply, show a.val + (b.val - a.val) = b.val by omega, hab.symm]
      have hfix : π^[b.val - a.val] r = r := (π.injective.iterate a.val) hcomp
      exact LeanBwt.iterate_notMem_of_lt_firstReturnTime π {r} (Set.mem_singleton r)
        hdiff.1 hdiff.2 (Set.mem_singleton_iff.mpr hfix)
    · have hdiff : 0 < a.val - b.val ∧ a.val - b.val < m := ⟨by omega, by omega⟩
      have hcomp : π^[b.val] (π^[a.val - b.val] r) = π^[b.val] r := by
        rw [← Function.iterate_add_apply, show b.val + (a.val - b.val) = a.val by omega, hab]
      have hfix : π^[a.val - b.val] r = r := (π.injective.iterate b.val) hcomp
      exact LeanBwt.iterate_notMem_of_lt_firstReturnTime π {r} (Set.mem_singleton r)
        hdiff.1 hdiff.2 (Set.mem_singleton_iff.mpr hfix)
  simpa using Fintype.card_le_of_injective _ hinj

private theorem walkBackAux_eq_append (L : List UInt8) (r : Fin L.length)
    (steps fuel : ℕ) (hsteps_pos : 0 < steps) (hsteps_le : steps ≤ fuel)
    (cur : Fin L.length)
    (hno_early : ∀ j, 0 < j → j < steps → (LeanBwt.lf (colOfList L))^[j] cur ≠ r)
    (hend : (LeanBwt.lf (colOfList L))^[steps] cur = r)
    (acc : List UInt8) :
    walkBackAux (buildLfTable L) r.val cur.val fuel acc =
      (List.ofFn fun u : Fin steps => L[((LeanBwt.lf (colOfList L))^[steps - 1 - u.val] cur).val]) ++ acc := by
  let π := LeanBwt.lf (colOfList L)
  induction steps generalizing cur fuel acc with
  | zero => omega
  | succ s ih =>
    cases fuel with
    | zero => omega
    | succ fuel' =>
      have hsz := buildLfTable_size L
      have he_val : (buildLfTable L).getD cur.val (0, 0) = (L[cur.val], (π cur).val) := by
        simp only [Array.getD, hsz, cur.isLt, ↓reduceDIte]
        exact buildLfTable_getElem L cur
      unfold walkBackAux
      simp only [he_val]
      cases s with
      | zero =>
        have hnext_eq : (π cur).val = r.val := congrArg Fin.val (by simpa [π] using hend)
        simp only [hnext_eq, beq_self_eq_true, ↓reduceIte]
        apply List.ext_getElem
        · simp
        · intro u _ _
          cases u <;> simp
      | succ s' =>
        have hne : π cur ≠ r := hno_early 1 (by omega) (by omega)
        have hne_val : ((π cur).val == r.val) = false := by
          simp only [beq_eq_false_iff_ne]
          intro heq
          exact hne (Fin.ext heq)
        simp only [hne_val, Bool.false_eq_true, ↓reduceIte]
        have hno_next : ∀ j, 0 < j → j < s' + 1 → π^[j] (π cur) ≠ r := by
          intro j hj1 hj2
          rw [← Function.iterate_succ_apply]
          exact hno_early (j + 1) (by omega) (by omega)
        have hend_next : π^[s' + 1] (π cur) = r := by
          rw [← Function.iterate_succ_apply]; exact hend
        rw [ih fuel' (by omega) (by omega) (π cur) hno_next hend_next (L[cur.val] :: acc)]
        have hconcat :
            (List.ofFn fun u : Fin (s' + 1 + 1) => L[(π^[s' + 1 + 1 - 1 - u.val] cur).val]) =
            (List.ofFn fun u : Fin (s' + 1) => L[(π^[s' + 1 - 1 - u.val] (π cur)).val]) ++ [L[cur.val]] := by
          rw [List.ofFn_succ', List.concat_eq_append]
          congr 1
          · congr 1
            funext u
            congr 1; congr 1
            rw [← Function.iterate_succ_apply]
            congr 1; simp; omega
          · simp
        rw [hconcat, List.append_assoc, List.singleton_append]

private theorem perm_iterate_mod_of_fix {α : Type*} (π : Equiv.Perm α) {m : ℕ} {x : α}
    (hfix : π^[m] x = x) (k : ℕ) :
    π^[k] x = π^[k % m] x := by
  have hmul : ∀ q : ℕ, π^[m * q] x = x := by
    intro q
    induction q with
    | zero => simp
    | succ q ih =>
      rw [Nat.mul_succ, Nat.add_comm, Function.iterate_add_apply, ih, hfix]
  have hdiv : k = k % m + m * (k / m) := by
    have := Nat.div_add_mod k m
    omega
  conv_lhs => rw [hdiv, Function.iterate_add_apply, hmul]

/-- **Theorem (`walkBack_eq_walkPlain`):** On **every** byte column `L : List UInt8` (valid BWT,
periodic BWT, or arbitrary corrupt multi-cycle column) and **every** `origPtr : ℕ`, the
backward `LF` walk with `repeatDoubling` (`src/bwt.rs:1072`) produces the **exact same** result
as the forward `Ψ` walk (`src/bwt.rs:866`) and `LeanBwt.invertBWT`. -/
theorem walkBack_eq_walkPlain (L : List UInt8) (origPtr : ℕ) :
    walkBack L origPtr = walkPlain L origPtr := by
  rw [walkPlain_eq_refCheckedInvert]
  unfold walkBack
  split_ifs with h
  · rw [refCheckedInvert_eq_refForwardWalk L h]
    dsimp only
    congr 1
    let r : Fin L.length := ⟨origPtr, h⟩
    let π := LeanBwt.lf (colOfList L)
    let m := LeanBwt.firstReturnTime π {r} r (Set.mem_singleton r)
    have hm_pos : 0 < m := LeanBwt.firstReturnTime_pos π {r} r (Set.mem_singleton r)
    have hm_le : m ≤ L.length := by
      simpa using firstReturnTime_singleton_le_card π r
    have hm_end : π^[m] r = r :=
      Set.mem_singleton_iff.mp (LeanBwt.iterate_firstReturnTime_mem π {r} r (Set.mem_singleton r))
    have hm_no : ∀ j, 0 < j → j < m → π^[j] r ≠ r := fun j hj1 hj2 heq =>
      LeanBwt.iterate_notMem_of_lt_firstReturnTime π {r} (Set.mem_singleton r) hj1 hj2
        (Set.mem_singleton_iff.mpr heq)
    have hcycle : walkBackAux (buildLfTable L) origPtr origPtr L.length [] =
        List.ofFn fun u : Fin m => L[(π^[m - 1 - u.val] r).val] := by
      simpa using walkBackAux_eq_append L r m L.length hm_pos hm_le r hm_no hm_end []
    rw [hcycle]
    have hlen_pos : 0 < (List.ofFn fun u : Fin m => L[(π^[m - 1 - u.val] r).val]).length := by
      simpa using hm_pos
    rw [repeatDoubling_eq_cyclic L.length _ hlen_pos]
    have hsymm_fix : π.symm^[m] r = r := by
      conv_lhs => rw [← hm_end]
      exact LeanBwt.perm_symm_iterate_iterate π m r
    apply List.ext_getElem
    · simp [cyclicTile, refForwardWalk]
    · intro j hj1 _
      have hj : j < L.length := by simpa [cyclicTile] using hj1
      simp only [cyclicTile, refForwardWalk, List.getElem_ofFn, List.length_ofFn, colOfList]
      congr 1; congr 1
      have hlt_m : j % m < m := Nat.mod_lt j hm_pos
      have hstep : π^[m - 1 - j % m] r = π.symm^[j % m + 1] r := by
        have h1 := LeanBwt.symm_iterate_iterate_eq π (by omega : j % m + 1 ≤ m) r
        rw [hm_end] at h1
        have hsub : m - (j % m + 1) = m - 1 - j % m := by omega
        rw [hsub] at h1
        exact h1.symm
      have hmod : π.symm^[j + 1] r = π.symm^[j % m + 1] r := by
        rw [Function.iterate_succ_apply', Function.iterate_succ_apply',
          perm_iterate_mod_of_fix π.symm hsymm_fix j]
      change π^[m - 1 - j % m] r = π.symm^[j + 1] r
      rw [hstep, hmod]
  · simp [refCheckedInvert, h]

/-- **Theorem (`walkBack_bwt`):** On any non-empty block `t : Fin n → UInt8`, executable
`walkBack` applied to `(bwtLast t, bwtOrigPtr t)` recovers `List.ofFn t` exactly. -/
theorem walkBack_bwt {n : ℕ} [NeZero n] (t : Fin n → UInt8) :
    walkBack (List.ofFn (LeanBwt.bwtLast t)) (LeanBwt.bwtOrigPtr t).val = .ok (List.ofFn t) := by
  rw [walkBack_eq_walkPlain]
  exact walkPlain_bwt t

end LeanBwt.Routes
