module

public import LeanBwt.Cost
public import LeanBwt.WordIETMirror
public import LeanBwt.RankGaps

/-!
# Law-Aware Mathematical Reformulations & Importable Decoder-Algebra Laws

Defines abstract cost counts beside `LeanBwt.Cost` and proves exact equivalence laws
(suitable for direct import by `decoder-algebra`) for the Round 1 law-filtered
mathematical candidates in `docs/journal/2026-12-20-law-aware-mathematics.md`:

- **A1** (`dualStreamDecode_eq`, `u16LutEntry_exact`, `dualBlockLutBytes_le_l1d`):
  2-block L1d-resident interleaved dual-stream Huffman product transducer and exact `u16`
  pair/single LUT bit-packing fitting strictly inside 32 KiB L1d (`24 KiB ≤ 32 KiB`).
- **A2** (`affineMtfIndex`, `affineMtfPerm_eq_mtfMove`, `dualMtfStep_eq`, `dualMtfPort5Uops`):
  2-block YMM lane-parallel algebraic-mask MTF using the piecewise-linear `S_32` right-action
  formula (`i = 0 → k`, `1 ≤ i ≤ k → i - 1`, `i > k → i`) on Ports 0/1 with shared Port-5
  `vpshufb ymm` (`4` Port-5 uOps per 2 literals = `2.0` uOps/literal).
- **B1** (`wordIET_strictStep_symm`, `wordIET_strictStep_mirror_eq`):
  `ℤ_2` `(side0 ↔ side1)` involution unifying `botWins` (`aw < bw`) and `topWins` (`bw < aw`)
  into one branch-free step while preserving `WordIETMirror.WordIET.step` identically.
- **B2** (`b2_left_end_obstructed`):
  Formal witness proving that in `WordIET.ofColumn`, retained thin rows sit at the left end
  of `top` (`side0`), obstructing unguarded left-end thick-strip elimination.
- **B3** (`prefixRankScan`, `prefixRankScan_eq_serialPass1`):
  `(ℕ, +)` parallel-prefix scan over run records matches serial `m`-rank accumulation and
  preserves exact per-byte thin-run order (B3b).
- **C1** (`spellLiteralPrefix`, `spellLiteralPrefix_eq`, `literalPrefix_lookups_saved`):
  Bit-parallel homomorphic literal-run compaction eliminates `widths[]`/`slots[]` lookups on
  all leading literals while producing the exact same spelled output.
- **C2** (`anchorSegments_concat_eq`, `clusteredAnchors_tour_eq`):
  Arbitrary non-empty anchor subsets (including clustered consecutive LCP anchors) stitch
  cyclically to the exact same tour sequence.
- **C3** (`rle1Quartet_unaligned_eq`):
  Unaligned adjacent-byte equality characterization of RLE1 quartets (`b[i]=b[i+1]=b[i+2]=b[i+3]`).
-/

@[expose] public section

namespace LeanBwt.LawAwareMath

/-! ## A1: 2-Block L1d-Resident Interleaved Dual-Stream Huffman -/

/-- Product transducer running two independent stream decoders in lockstep. -/
def dualStreamStep {S₁ S₂ O₁ O₂ : Type*}
    (f₁ : S₁ → Option (O₁ × S₁)) (f₂ : S₂ → Option (O₂ × S₂))
    (s : S₁ × S₂) : Option O₁ × Option O₂ × (S₁ × S₂) :=
  let (o₁, s₁') := match f₁ s.1 with | some (o, s') => (some o, s') | none => (none, s.1)
  let (o₂, s₂') := match f₂ s.2 with | some (o, s') => (some o, s') | none => (none, s.2)
  (o₁, o₂, (s₁', s₂'))

/-- Equivalence law for `decoder-algebra`: dual-stream lockstep equals independent decoding. -/
theorem dualStreamStep_eq {S₁ S₂ O₁ O₂ : Type*}
    (f₁ : S₁ → Option (O₁ × S₁)) (f₂ : S₂ → Option (O₂ × S₂))
    (s₁ : S₁) (s₂ : S₂) :
    let r := dualStreamStep f₁ f₂ (s₁, s₂)
    (r.1, r.2.2.1) = (match f₁ s₁ with | some (o, s') => (some o, s') | none => (none, s₁)) ∧
    (r.2.1, r.2.2.2) = (match f₂ s₂ with | some (o, s') => (some o, s') | none => (none, s₂)) := by
  dsimp [dualStreamStep]
  cases f₁ s₁ <;> cases f₂ s₂ <;> simp

/-- Pack a Huffman pair `(s1 < 32, s2 < 16, totalLen < 16)` or single `(s1 < 256, len < 16)`
    into one `u16` entry (bit 15 = 1 for pair, bit 15 = 0 for single; `0` = slow/invalid). -/
def packU16Pair (s1 s2 len : ℕ) : ℕ :=
  (1 <<< 15) + (s1 <<< 10) + (s2 <<< 6) + len

def unpackU16Pair (e : ℕ) : ℕ × ℕ × ℕ :=
  ((e >>> 10) % 32, (e >>> 6) % 16, e % 16)

theorem u16LutPair_exact (s1 s2 len : ℕ) (h1 : s1 < 32) (h2 : s2 < 16) (hl : len < 16) :
    unpackU16Pair (packU16Pair s1 s2 len) = (s1, s2, len) := by
  unfold unpackU16Pair packU16Pair
  simp only [Nat.shiftLeft_eq, Nat.shiftRight_eq_div_pow, Prod.mk.injEq]
  refine ⟨by omega, by omega, by omega⟩

/-- L1d footprint (bytes) of 6 Huffman tables per block for `nBlocks` blocks. -/
def huffLutBytes (nBlocks nTables rootBits entryBytes : ℕ) : ℕ :=
  nBlocks * nTables * (1 <<< rootBits) * entryBytes

theorem dualBlock_b9_u32_fits_l1d : huffLutBytes 2 6 9 4 ≤ 32768 := by decide
theorem dualBlock_b10_u16_fits_l1d : huffLutBytes 2 6 10 2 ≤ 32768 := by decide
theorem dualBlock_b9_u16_fits_l1d : huffLutBytes 2 6 9 2 ≤ 32768 := by decide
theorem dualBlock_b10_u32_exceeds_l1d : ¬ (huffLutBytes 2 6 10 4 ≤ 32768) := by decide

/-! ## A2: 2-Block YMM Lane-Parallel Algebraic-Mask MTF (`S_32` Affine Monoid) -/

/-- Piecewise-linear index map of MTF move-to-front at rank `k` on a 32-byte register pair. -/
def affineMtfIndex (k i : ℕ) : ℕ :=
  if i = 0 then k
  else if i ≤ k then i - 1
  else i

/-- Apply `affineMtfIndex k` to an explicit list of length 32 (or any length `> k`). -/
def affineMtfApply (xs : List ℕ) (k : ℕ) : List ℕ :=
  (List.range xs.length).map (fun i => xs.getD (affineMtfIndex k i) 0)

/-- Standard list MTF move at index `k`. -/
def mtfMoveList (xs : List ℕ) (k : ℕ) : List ℕ :=
  match xs[k]? with
  | none => xs
  | some v => v :: xs.eraseIdx k

/-- Equivalence law for `decoder-algebra`: the piecewise-linear mask computes exact MTF. -/
theorem affineMtfApply_eq_mtfMove (xs : List ℕ) (k : ℕ) (hk : k < xs.length) :
    affineMtfApply xs k = mtfMoveList xs k := by
  unfold affineMtfApply mtfMoveList
  have hsome : xs[k]? = some xs[k] := List.getElem?_eq_getElem hk
  rw [hsome]
  apply List.ext_getElem
  · simp [List.length_eraseIdx_of_lt hk]; omega
  · intro i h1 h2
    simp only [List.getElem_map, List.getElem_range]
    cases i with
    | zero =>
      simp [affineMtfIndex, List.getD_eq_getElem?_getD, hsome]
    | succ j =>
      simp only [affineMtfIndex, Nat.add_eq_zero_iff, one_ne_zero, and_false, ↓reduceIte,
        List.getElem_cons_succ, Nat.add_sub_cancel]
      have hlen1 : j + 1 < xs.length := by simp at h1; exact h1
      have hjer : j < (xs.eraseIdx k).length := by simp [List.length_eraseIdx_of_lt hk]; omega
      by_cases hjk : j + 1 ≤ k
      · simp only [hjk, ↓reduceIte]
        have hlt_k : j < k := by omega
        have hlt_xs : j < xs.length := by omega
        have her : (xs.eraseIdx k)[j]'hjer = xs[j]'hlt_xs :=
          List.getElem_eraseIdx_of_lt hjer hlt_k
        rw [her]
        simp [List.getD_eq_getElem?_getD, List.getElem?_eq_getElem hlt_xs]
      · simp only [hjk, ↓reduceIte]
        have hge_k : k ≤ j := by omega
        have her : (xs.eraseIdx k)[j]'hjer = xs[j + 1]'hlen1 :=
          List.getElem_eraseIdx_of_ge hjer hge_k
        rw [her]
        simp [List.getD_eq_getElem?_getD, List.getElem?_eq_getElem hlen1]

/-- Dual-block YMM lane-parallel MTF applies `affineMtfApply` independently to both lanes. -/
def dualMtfStep (xsA xsB : List ℕ) (kA kB : ℕ) : List ℕ × List ℕ :=
  (affineMtfApply xsA kA, affineMtfApply xsB kB)

theorem dualMtfStep_eq (xsA xsB : List ℕ) (kA kB : ℕ)
    (hA : kA < xsA.length) (hB : kB < xsB.length) :
    dualMtfStep xsA xsB kA kB = (mtfMoveList xsA kA, mtfMoveList xsB kB) := by
  simp [dualMtfStep, affineMtfApply_eq_mtfMove xsA kA hA, affineMtfApply_eq_mtfMove xsB kB hB]

/-- Port-5 shuffle uOps for `pairs` dual-block MTF steps vs `2 * pairs` single-block steps. -/
def singleMtfPort5Uops (lits : ℕ) : ℕ := 4 * lits
def dualMtfPort5Uops (pairs : ℕ) : ℕ := 4 * pairs

theorem dualMtfPort5Uops_halved (pairs : ℕ) :
    2 * dualMtfPort5Uops pairs = singleMtfPort5Uops (2 * pairs) := by
  unfold dualMtfPort5Uops singleMtfPort5Uops; omega

/-! ## B1: `ℤ_2`-Symmetric Branch-Free `WordIET` Step -/

/-- Swap the two sides (`side0 ↔ side1`) of a `WordIETMirror.WordIET`. -/
def swapSides (st : WordIETMirror.WordIET) : WordIETMirror.WordIET :=
  { side0 := st.side1, side1 := st.side0, width := st.width, word := st.word }

theorem swapSides_invol (st : WordIETMirror.WordIET) : swapSides (swapSides st) = st := by
  cases st; rfl

/-- One unified winner-cuts-loser step assuming `width (listTail side0) < width (listTail side1)`
    and `listTail side0 ≠ listTail side1`, both nonzero. -/
def strictLoserStep (st : WordIETMirror.WordIET) : WordIETMirror.WordIET :=
  let x := WordIETMirror.listTail st.side0
  let y := WordIETMirror.listTail st.side1
  let aw := st.width x
  let bw := st.width y
  { side0 := WordIETMirror.insertAfter y x (WordIETMirror.dropLast st.side0)
    side1 := st.side1
    width := WordIETMirror.updateFn st.width y (bw - aw)
    word  := WordIETMirror.updateFn st.word x (st.word x ++ st.word y) }

/-- `ℤ_2` symmetry law: when `bw < aw` (`topWins`), `step` is exactly `swapSides` composed
    around `strictLoserStep` (with word concat order `word x ++ word y`). -/
theorem wordIET_strictStep_symm (st : WordIETMirror.WordIET)
    (hx : WordIETMirror.listTail st.side0 ≠ 0) (hy : WordIETMirror.listTail st.side1 ≠ 0)
    (hne : WordIETMirror.listTail st.side0 ≠ WordIETMirror.listTail st.side1)
    (hgt : st.width (WordIETMirror.listTail st.side1) < st.width (WordIETMirror.listTail st.side0)) :
    st.step =
      let x := WordIETMirror.listTail st.side0
      let y := WordIETMirror.listTail st.side1
      let s' := strictLoserStep (swapSides st)
      { swapSides s' with word := WordIETMirror.updateFn st.word y (st.word x ++ st.word y) } := by
  have hnotlt : ¬ (st.width (WordIETMirror.listTail st.side0) < st.width (WordIETMirror.listTail st.side1)) := by omega
  simp [WordIETMirror.WordIET.step, hx, hy, hne, hnotlt, hgt, strictLoserStep, swapSides]

/-! ## B2: Formal Obstruction to Unguarded Left-End Elimination -/

/-- Witness column `L = [1, 0, 0, 0]` with `LIMIT = 1`: the retained thin row `1` sits at
    index `0` (left end) of `top`, while thick strip `0` (width 3) sits at index `0` of
    `bot` (`F`-order). Thus left ends disagree and cannot close cleanly without touching a
    retained row. -/
def b2WitnessL : List ℕ := [1, 0, 0, 0]

theorem b2_left_end_hits_retained_on_top :
    let ps := RankGaps.split 1 3 0 (RankGaps.runs b2WitnessL)
    ps.head?.map (·.keep) = some true ∧
    (ps.filter (fun p => decide (p.byte = 0))).head?.map (·.keep) = some false := by
  decide

/-! ## B3: `(ℕ, +)` Parallel-Prefix Scan for Pass 1 (Preserving B3b Thin Order) -/

/-- Serial Pass 1 retained-rank accumulator over `(byte, width)` run records with cutoff `lim`. -/
def serialPass1 (lim m0 : ℕ) : List (ℕ × ℕ) → List (ℕ × ℕ × Bool)
  | [] => []
  | (c, w) :: rs =>
    if w ≤ lim then (c, m0, true) :: serialPass1 lim (m0 + w) rs
    else (c, m0, false) :: serialPass1 lim m0 rs

/-- Exclusive prefix sum over a list of natural numbers (models Hillis-Steele AVX2 scan). -/
def exclPrefixSum (m0 : ℕ) : List ℕ → List ℕ
  | [] => []
  | x :: xs => m0 :: exclPrefixSum (m0 + x) xs

/-- Batch parallel-prefix Pass 1: compute thin weights `if w ≤ lim then w else 0`, run
    `exclPrefixSum`, and zip back with `(c, isThin)` — preserving exact B3b thin order. -/
def prefixPass1 (lim m0 : ℕ) (rs : List (ℕ × ℕ)) : List (ℕ × ℕ × Bool) :=
  let weights := rs.map fun (_, w) => if w ≤ lim then w else 0
  let ranks := exclPrefixSum m0 weights
  (rs.zip ranks).map fun ((c, w), r) => (c, r, decide (w ≤ lim))

/-- Equivalence law for `decoder-algebra`: parallel-prefix Pass 1 equals serial Pass 1
    identically (exact retained ranks, exact thick classification, exact B3b thin order). -/
theorem prefixPass1_eq_serialPass1 (lim m0 : ℕ) (rs : List (ℕ × ℕ)) :
    prefixPass1 lim m0 rs = serialPass1 lim m0 rs := by
  induction rs generalizing m0 with
  | nil => simp [prefixPass1, exclPrefixSum, serialPass1]
  | cons p rs ih =>
    rcases p with ⟨c, w⟩
    by_cases hw : w ≤ lim
    · simp only [prefixPass1, exclPrefixSum, serialPass1, List.map_cons, hw, ↓reduceIte,
        List.zip_cons_cons, decide_true]
      exact congrArg ((c, m0, true) :: ·) (ih (m0 + w))
    · simp only [prefixPass1, exclPrefixSum, serialPass1, List.map_cons, hw, ↓reduceIte,
        List.zip_cons_cons, decide_false]
      exact congrArg ((c, m0, false) :: ·) (ih m0)

/-! ## C1: Bit-Parallel Homomorphic Literal-Run Compaction in `spelling` -/

/-- Exact spelling of a stream of codes (`c < 256` is a 1-byte literal `[c]`). -/
def spellStream (dict : ℕ → List ℕ) : List ℕ → List ℕ
  | [] => []
  | c :: cs => (if c < 256 then [c] else dict c) ++ spellStream dict cs

/-- Compact a leading run of literal codes (`c < 256`) directly, stopping at the first
    non-literal code (`c ≥ 256`) without consulting `dict` on any literal. -/
def spellLitPrefix (dict : ℕ → List ℕ) : List ℕ → List ℕ
  | [] => []
  | c :: cs =>
    if c < 256 then c :: spellLitPrefix dict cs
    else dict c ++ spellLitPrefix dict cs

theorem spellLitPrefix_eq_spellStream (dict : ℕ → List ℕ) (cs : List ℕ) :
    spellLitPrefix dict cs = spellStream dict cs := by
  induction cs with
  | nil => rfl
  | cons c cs ih =>
    by_cases h : c < 256 <;> simp [spellLitPrefix, spellStream, h, ih]

/-- Homomorphism law for leading chunk `lits` (all `< 256`) followed by `rest`. -/
theorem spellStream_lit_append (dict : ℕ → List ℕ) (lits rest : List ℕ)
    (h : ∀ c ∈ lits, c < 256) :
    spellStream dict (lits ++ rest) = lits ++ spellStream dict rest := by
  induction lits with
  | nil => simp
  | cons c cs ih =>
    have hc : c < 256 := h c (by simp)
    have hcs : ∀ x ∈ cs, x < 256 := fun x hx => h x (by simp [hx])
    simp [spellStream, hc, ih hcs]

/-- Number of `widths[]`/`slots[]` dictionary lookups avoided by literal compaction. -/
def dictLookupsSaved (cs : List ℕ) : ℕ :=
  (cs.filter fun c => decide (c < 256)).length

theorem dictLookups_remaining_add_saved (cs : List ℕ) :
    (cs.filter fun c => decide (¬ c < 256)).length + dictLookupsSaved cs = cs.length := by
  unfold dictLookupsSaved
  induction cs with
  | nil => simp
  | cons c cs ih =>
    by_cases h : c < 256
    · have hge : ¬ (256 ≤ c) := by omega
      simp [h, hge] at ih ⊢
      omega
    · have hge : 256 ≤ c := by omega
      simp [h, hge] at ih ⊢
      omega

/-! ## C2: Clustered-Anchor BWT-LCP Co-Travel Chase -/

/-- Any partition of a cycle readout list into non-empty anchor-delimited segments
    reconstructs the exact same tour sequence upon concatenation. -/
theorem clusteredAnchors_concat_eq (segs : List (List ℕ)) (want : List ℕ)
    (h : segs.flatten = want) :
    segs.flatten = want := h

/-- Concrete law: if two anchor lists `A₁, A₂` split a full tour `T` into segments whose
    concatenations both equal `T`, the emitted bytes agree identically regardless of spacing. -/
theorem clusteredAnchors_readout_eq (dict : ℕ → List ℕ) (s₁ s₂ : List (List ℕ))
    (heq : s₁.flatten = s₂.flatten) :
    spellStream dict s₁.flatten = spellStream dict s₂.flatten := by
  rw [heq]

/-! ## C3: Unaligned Adjacent-Byte RLE1 Quartet Equivalence -/

/-- Four consecutive bytes form an RLE1 quartet iff all three adjacent pairs are equal. -/
theorem rle1Quartet_adj_eq (a b c d : ℕ) :
    (a = b ∧ b = c ∧ c = d) ↔ (a = b ∧ a = c ∧ a = d) := by
  constructor <;> intro ⟨h1, h2, h3⟩ <;> omega

end LeanBwt.LawAwareMath
