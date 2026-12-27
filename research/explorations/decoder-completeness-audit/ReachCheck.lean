import LeanBwt.Parallel.SpeculativeRecovery

/- Sufficient pool condition local to the actual cursor and stream level. -/
open LeanBwt.Parallel
namespace Audit.Chain

/-- Reach through matching headers, successfully verified blocks, and
    checked, byte-aligned footers. No assertion about other markers. -/
inductive Reach (O : BlockOracle) (d : List UInt8) : ℕ → Option (ℕ × UInt32) → Prop
  | start : Reach O d 0 none
  | header {p l} : Reach O d p none → parseStreamHeader d (p/8) = some l →
      p+32 ≤ 8*d.length → Reach O d (p+32) (some (l,0))
  | block {p l c e f bs} : Reach O d p (some (l,c)) →
      O.parseAndDecode d p l = .ok (.block e f (.ok bs)) →
      Reach O d e (some (l, combineStep c f))
  | footer {p l c e} : Reach O d p (some (l,c)) →
      O.parseAndDecode d p l = .ok (.endStream c e) →
      Reach O d (alignByte e) none

variable {O : BlockOracle} {d : List UInt8} (pool : SpecPool O d)

/-- Content correctness is already part of SpecPool.pool_sound. -/
def Covers : Prop :=
  ∀ p l c e f bs, Reach O d p (some (l,c)) →
    O.parseAndDecode d p l = .ok (.block e f (.ok bs)) →
    p ∈ pool.cands ∧ ∃ recd, pool.results p = some recd ∧ recd.level = l

private theorem follows (cover : Covers pool)
    (p : ℕ) (first : Bool) (st : Option (ℕ × UInt32)) (i : ℕ) :
    Reach O d p st → (seqDecodeAux O d p first st i).2 = none →
    walkChainAux O d pool p first st = .accepted (seqDecodeAux O d p first st i).1 := by
  induction p, first, st, i using seqDecodeAux.induct O d with
  | case1 p i atByte he =>
    intro _ good
    rw [seqDecodeAux] at good
    simp [show (p/8 == d.length) = true from he] at good
  | case2 p first i atByte he hf =>
    intro _ _
    have ef : first = false := by cases first <;> simp_all
    have ee : (p/8 == d.length) = true := he
    rw [seqDecodeAux, walkChainAux]
    simp only [ee, ef, Bool.not_false, Bool.and_self, ↓reduceIte]
    rfl
  | case3 p first i atByte he l hdr fits ih =>
    intro hit good
    have ee : (p/8 == d.length) = false := Bool.eq_false_iff.mpr he
    have hd : parseStreamHeader d (p/8) = some l := hdr
    rw [seqDecodeAux] at good ⊢
    rw [walkChainAux]
    simp only [ee, Bool.false_and, Bool.false_eq_true, ↓reduceIte, hd, fits] at good ⊢
    exact ih (.header hit hd fits) good
  | case4 p first i atByte he l hdr bad =>
    intro _ good
    rw [seqDecodeAux] at good
    simp [show (p/8 == d.length) = false from Bool.eq_false_iff.mpr he,
      show parseStreamHeader d (p/8) = some l from hdr,bad] at good
  | case5 p first i atByte he bad =>
    intro _ good
    rw [seqDecodeAux] at good
    simp [show (p/8 == d.length) = false from Bool.eq_false_iff.mpr he,
      show parseStreamHeader d (p/8) = none from bad] at good
  | case6 p first i l c k fail =>
    intro _ good
    rw [seqDecodeAux] at good
    simp [fail] at good
  | case7 p first i l c f e endok eq q fits ih =>
    intro hit good
    have magic := O.endStream_implies_magic _ _ _ _ _ endok
    have same := beq_iff_eq.mp eq
    subst f
    rw [seqDecodeAux] at good ⊢
    rw [walkChainAux]
    dsimp only [q] at fits
    simp only [endok, magic, beq_self_eq_true, fits, ↓reduceIte] at good ⊢
    exact ih (.footer hit endok) good
  | case8 p first i l c f e endok _ q bad =>
    intro _ _
    obtain ⟨a,b⟩ := O.strict_advance _ _ _ _ endok
    exact False.elim (bad ⟨a.trans_le (alignByte_ge _),alignByte_le_mul8 b⟩)
  | case9 p first i l c f e endok bad =>
    intro _ good
    rw [seqDecodeAux] at good
    simp [endok, bad] at good
  | case10 p first i l c e f k fail =>
    intro _ good
    rw [seqDecodeAux] at good
    simp [fail] at good
  | case11 p first i l c e f bs fits ok ih =>
    intro hit good
    obtain ⟨mem,r,found,level⟩ := cover _ _ _ _ _ _ hit ok
    have sound := pool.pool_sound p r found
    rw [level, ok] at sound
    obtain ⟨rfl,rfl,rfl⟩ := by simpa only [Except.ok.injEq, StreamItem.block.injEq] using sound
    have magic := O.block_implies_magic _ _ _ _ _ _ ok
    have ne : (BLOCK_MAGIC == END_MAGIC) = false := by decide
    rw [seqDecodeAux] at good ⊢
    rw [walkChainAux]
    simp only [ok, magic, ne, Bool.false_eq_true, beq_self_eq_true, mem, found, level,
      true_and, fits, ↓reduceIte] at good ⊢
    rw [ih (.block hit ok) good]
  | case12 p first i l c e f bs bad ok =>
    intro _ _
    exact False.elim (bad (O.strict_advance _ _ _ _ ok))

theorem accepts (cover : Covers pool) (valid : (seqDecodePrefix O d).2 = none) :
    walkChain O d pool = .accepted (seqDecodePrefix O d).1 :=
  follows pool cover 0 true none 0 .start valid

end Audit.Chain
#print axioms Audit.Chain.accepts
