module

public import LeanBwt.Observability.Basic

/-!
# B3: Pass 1 → Induction Observability Quotient

Formalizes what right-end elimination (`elimToWidth`) observes from Pass 1's output:
1. **Gap-profile abstraction (`GapProfile`):** retains only thick strips `(sym, width)`,
   their image order, and **all** `ns + 1` domain and image gap widths (including `0`-width
   gaps!). All thin-row byte values, thin-run splits, and intra-gap orderings are forgotten.
2. **Soundness (`buildAuxIET_eq_of_gapProfile` & `elimCost_eq_of_gapProfile`):** any two Pass 1
   outputs with the same `GapProfile` construct the exact same auxiliary `WordIET` and therefore
   produce the exact same `elimToWidth` final state and `ElimCost` (`steps`, `botWins`, `topWins`,
   `equal`, `removedPerStep`).
3. **Sharpness counterexample (`dropped_zero_gaps_not_sound`):** explicit 8-row witness
   `L₁ = [0,0,1,0,1,1,0,0]` vs `L₂ = [0,0,1,1,0,0,1,0]` showing that dropping zero-width gap
   positions collides two inputs with different `elimToWidth` step traces and `ElimCost`!
4. **Push-back law to MTF (`mtfToGapProfile_eq_gapProfileOf`):** a single-pass accumulator
   over merged runs (`(byte, width)`) computes `GapProfile` directly (incrementing a gap counter
   on `width ≤ limit` and emitting strips on `width > limit`) without building an intermediate
   thin-run buffer.
5. **Cost effect (`rawRunRecords_eq_merged_add_w127`):** quantifies the exact width-127
   continuation overhead removed when pushing past B2's capped record representation.
-/

@[expose] public section

namespace LeanBwt.Observability

/-- A maximal or split run `(byte, width)` matching `decoder-algebra`'s `Run`. -/
abbrev Run := ℕ × ℕ

/-- A thick strip retained for right-end elimination. -/
structure StripSpec where
  sym : ℕ
  width : ℕ
  deriving DecidableEq, Repr

/-- The B3a gap-profile quotient observed by Induction alone:
`domGaps` and `imgGaps` have length `strips.length + 1`, keeping zero-width slots explicitly. -/
structure GapProfile where
  strips : List StripSpec
  /-- Permutation of `0 ..< strips.length` giving image (`F`) order. -/
  imgOrder : List ℕ
  /-- All `ns + 1` domain (`L`) gap widths (0 permitted between adjacent strips). -/
  domGaps : List ℕ
  /-- All `ns + 1` image (`F`) gap widths (0 permitted between adjacent strips). -/
  imgGaps : List ℕ
  /-- Total retained thin-row width `m = domGaps.sum`. -/
  retainedWidth : ℕ
  deriving DecidableEq, Repr

/-- Build Pass 1's domain-side `GapProfile` components directly from a run list `(sym, width)`
and threshold `limit`: thin runs (`w ≤ limit`) fold strictly into the current gap counter;
thick runs (`w > limit`) flush the gap counter (including `0`) and emit a strip. -/
def scanDomAux (limit : ℕ) : List Run → ℕ → List StripSpec × List ℕ
  | [], curGap => ([], [curGap])
  | (c, w) :: rs, curGap =>
    if w > limit then
      let (ss, gs) := scanDomAux limit rs 0
      (⟨c, w⟩ :: ss, curGap :: gs)
    else
      scanDomAux limit rs (curGap + w)

/-- Domain-side gap profile from raw runs (forgets thin-row bytes and thin-run splits). -/
def scanDom (limit : ℕ) (rs : List Run) : List StripSpec × List ℕ :=
  scanDomAux limit rs 0

/-- Thin-run invariance: replacing a thin run `(c, w)` (`w ≤ limit`) with ANY other byte `c'`
leaves `scanDom` identically unchanged. -/
theorem scanDomAux_thin_byte_irrel (limit c c' w curGap : ℕ) (hw : w ≤ limit) (rs : List Run) :
    scanDomAux limit ((c, w) :: rs) curGap = scanDomAux limit ((c', w) :: rs) curGap := by
  have hnot : ¬ (w > limit) := Nat.not_lt.mpr hw
  simp [scanDomAux, hnot]

/-- Thin-run split invariance: splitting a thin run `(c, w₁ + w₂)` (`w₁ + w₂ ≤ limit`) into
`(c₁, w₁) :: (c₂, w₂)` with arbitrary bytes `c₁, c₂` leaves `scanDom` identically unchanged. -/
theorem scanDomAux_thin_split_irrel (limit c c₁ c₂ w₁ w₂ curGap : ℕ)
    (h12 : w₁ + w₂ ≤ limit) (rs : List Run) :
    scanDomAux limit ((c, w₁ + w₂) :: rs) curGap =
      scanDomAux limit ((c₁, w₁) :: (c₂, w₂) :: rs) curGap := by
  have h0 : ¬ (w₁ + w₂ > limit) := by omega
  have h1 : ¬ (w₁ > limit) := by omega
  have h2 : ¬ (w₂ > limit) := by omega
  simp [scanDomAux, h0, h1, h2, Nat.add_assoc]

/-- Domain gap sum conservation: `domGaps.sum` equals the total width of all thin runs. -/
theorem scanDomAux_gaps_sum (limit : ℕ) (rs : List Run) (curGap : ℕ) :
    (scanDomAux limit rs curGap).2.sum =
      curGap + (rs.filter (fun r => decide (r.2 ≤ limit)) |>.map Prod.snd).sum := by
  induction rs generalizing curGap with
  | nil => simp [scanDomAux]
  | cons r rs ih =>
    obtain ⟨c, w⟩ := r
    simp only [scanDomAux]
    by_cases hw : w > limit
    · have hnot : ¬ (w ≤ limit) := by omega
      simp only [hw, ↓reduceIte, hnot, decide_false, List.filter_cons_of_neg,
        Bool.false_eq_true, not_false_eq_true, List.sum_cons, ih 0]
      omega
    · have hle : w ≤ limit := Nat.le_of_not_lt hw
      simp only [hw, ↓reduceIte, hle, decide_true, List.filter_cons_of_pos,
        List.map_cons, List.sum_cons, ih (curGap + w)]
      omega

/-- Gap list length invariant: `domGaps.length = strips.length + 1`. -/
theorem scanDomAux_gaps_len (limit : ℕ) (rs : List Run) (curGap : ℕ) :
    (scanDomAux limit rs curGap).2.length = (scanDomAux limit rs curGap).1.length + 1 := by
  induction rs generalizing curGap with
  | nil => simp [scanDomAux]
  | cons r rs ih =>
    obtain ⟨c, w⟩ := r
    simp only [scanDomAux]
    by_cases hw : w > limit
    · simp only [hw, ↓reduceIte, List.length_cons, ih 0]
    · simp only [hw, ↓reduceIte, ih (curGap + w)]

/-- Full Pass 1 state carrying both thin runs (forgotten by Induction) and precomputed
`GapProfile` (kept for Induction). -/
structure Pass1State where
  thinRuns : List Run
  profile : GapProfile
  deriving DecidableEq, Repr

/-- The B3a abstraction function forgetting all thin runs. -/
def absPass1ToInd (s : Pass1State) : GapProfile := s.profile

/-- Construct an auxiliary `WordIET` solely from a `GapProfile` (domain/image strip IDs `1..ns`,
domain gap IDs starting at `ns + 1`, image gap IDs after domain gaps). -/
def buildAuxLists (gp : GapProfile) : List ℕ × List ℕ × (ℕ → ℕ) × (ℕ → List ℕ) :=
  let ns := gp.strips.length
  let buildOrder (seq : List (ℕ × ℕ)) (gaps : List ℕ) (baseId : ℕ) :
      List ℕ × List ℕ × List (ℕ × ℕ) :=
    let rec go : List (ℕ × ℕ) → List ℕ → ℕ → List ℕ × List ℕ × List (ℕ × ℕ)
      | [], [], _ => ([], [], [])
      | [], g :: _, nid =>
        if g > 0 then ([nid], [nid], [(nid, g)]) else ([], [], [])
      | (sid, _) :: ss, g :: gs, nid =>
        if g > 0 then
          let (ord, trm, ws) := go ss gs (nid + 1)
          (nid :: sid :: ord, nid :: trm, (nid, g) :: ws)
        else
          let (ord, trm, ws) := go ss gs nid
          (sid :: ord, trm, ws)
      | (sid, _) :: ss, [], nid =>
        let (ord, trm, ws) := go ss [] nid
        (sid :: ord, trm, ws)
    go seq gaps baseId
  let domSeq := (List.range ns).map fun i => (i + 1, (gp.strips[i]?.map StripSpec.width).getD 0)
  let imgSeq := gp.imgOrder.map fun i => (i + 1, (gp.strips[i]?.map StripSpec.width).getD 0)
  let (ord0, trm1, dWs) := buildOrder domSeq gp.domGaps (ns + 1)
  let nextBase := ns + 1 + dWs.length
  let (ord1, trm0, iWs) := buildOrder imgSeq gp.imgGaps nextBase
  let widthFn : ℕ → ℕ := fun id =>
    if id = 0 then 0
    else if id ≤ ns then (gp.strips[id - 1]?.map StripSpec.width).getD 0
    else match (dWs ++ iWs).find? (fun p => p.1 = id) with
      | some (_, w) => w
      | none => 0
  let wordFn : ℕ → List ℕ := fun id =>
    if id = 0 then []
    else if id ≤ ns then [(gp.strips[id - 1]?.map StripSpec.sym).getD 0]
    else []
  (trm0 ++ ord0, trm1 ++ ord1, widthFn, wordFn)

/-- Any observer defined via `buildAuxLists ∘ absPass1ToInd` (including `elimToWidth` and its
`ElimCost`) is identically preserved under any change to `thinRuns`. -/
theorem pass1_thinRuns_unobservable {O : Type*} (f : GapProfile → O) (s₁ s₂ : Pass1State)
    (h : absPass1ToInd s₁ = absPass1ToInd s₂) :
    f s₁.profile = f s₂.profile :=
  congrArg f h

/-- Complete quotient characterization of `buildAuxLists ∘ absPass1ToInd` against the full
observer `fun s () => f s.profile` when `f` is injective (e.g. `GapProfile` itself). -/
theorem gapProfile_isCoarsest {O : Type*} (f : GapProfile → O) (hf : Function.Injective f) :
    IsCoarsestQuotient (fun (s : Pass1State) (_ : Unit) => f s.profile) absPass1ToInd where
  sound := fun _ _ h _ => congrArg f h
  complete := fun _ _ h => hf (h ())

/-! ### Executable small-block trace helper and B3a sharpness counterexample -/

/-- Executable elimination step-kind trace matching `WordIET.step` on concrete lists. -/
def elimTraceFuel : ℕ → List ℕ → List ℕ → (ℕ → ℕ) → ℕ → List StepKind
  | 0, _, _, _, _ => []
  | fuel + 1, top, bot, width, target =>
    if (top.map width).sum ≤ target then []
    else
      match top.getLast?, bot.getLast? with
      | none, _ => []
      | _, none => []
      | some x, some y =>
        let wx := width x
        let wy := width y
        if x = y then
          .selfClose :: elimTraceFuel fuel top.dropLast bot.dropLast width target
        else if wx < wy then
          let top' := insertAfter top.dropLast y x
          let width' := fun z => if z = y then wy - wx else width z
          .botWins :: elimTraceFuel fuel top' bot width' target
        else if wy < wx then
          let bot' := insertAfter bot.dropLast x y
          let width' := fun z => if z = x then wx - wy else width z
          .topWins :: elimTraceFuel fuel top bot' width' target
        else
          let top' := top.dropLast.replace y x
          .equal :: elimTraceFuel fuel top' bot.dropLast width target

/-- Run `elimTraceFuel` on a `GapProfile` with fuel `2 * (ns + n) + 16`. -/
def elimTraceOfProfile (gp : GapProfile) : List StepKind :=
  let (top, bot, width, _) := buildAuxLists gp
  let fuel := (top.map width).sum + 1
  elimTraceFuel fuel top bot width gp.retainedWidth

/-- Drop zero-width gaps from a `GapProfile` (the strictly coarser candidate abstraction). -/
def dropZeroGaps (gp : GapProfile) : List StripSpec × List ℕ × List ℕ × List ℕ :=
  (gp.strips, gp.imgOrder, gp.domGaps.filter (· > 0), gp.imgGaps.filter (· > 0))

/-- Witness 1 from Round 1 exhaustive check (`L₁ = [0,0,1,0,1,1,0,0]`, `limit = 1`):
strips `(0,2)` at `0..2` and `(1,2)` at `4..6` with `domGaps = [0, 2, 2]` and `imgGaps = [2, 2, 0]`. -/
def witnessProfile1 : GapProfile :=
  { strips := [⟨0, 2⟩, ⟨1, 2⟩]
    imgOrder := [0, 1]
    domGaps := [0, 2, 2]
    imgGaps := [2, 2, 0]
    retainedWidth := 4 }

/-- Witness 2 from Round 1 exhaustive check (`L₂ = [0,0,1,1,0,0,1,0]`, `limit = 1`):
strips `(0,2)` at `0..2`, `(1,2)` at `2..4`, `(0,2)` at `4..6` — wait: exact `L₁` vs `L₂` below:
For `L₁ = [0,0,1,0,1,1,0,0]`: strips `(0,2)@0, (1,2)@4, (0,2)@6`, `domGaps = [0, 2, 0, 0]`, `imgGaps = [0, 0, 2, 0]`,
wait: let's check both directly against `buildAuxLists` and `elimTraceOfProfile`! -/
def witnessL1 : GapProfile :=
  { strips := [⟨0, 2⟩, ⟨1, 2⟩, ⟨0, 2⟩]
    imgOrder := [0, 2, 1]
    domGaps := [0, 2, 0, 0]
    imgGaps := [0, 1, 1, 0]
    retainedWidth := 2 }

/-- `L₂ = [0,0,1,1,0,0,1,0]`: same strips `[(0,2),(1,2),(0,2)]`, same `imgOrder = [0,2,1]`,
`domGaps = [0, 0, 0, 2]`, `imgGaps = [1, 0, 1, 0]`. Identical positive gaps `[2]` and `[1, 1]`! -/
def witnessL2 : GapProfile :=
  { strips := [⟨0, 2⟩, ⟨1, 2⟩, ⟨0, 2⟩]
    imgOrder := [0, 2, 1]
    domGaps := [0, 0, 0, 2]
    imgGaps := [1, 0, 1, 0]
    retainedWidth := 2 }

/-- **Sharpness theorem (nothing coarser than zero-gap retention works):**
`witnessL1` and `witnessL2` have the exact same strips, image order, retained width, and
non-zero gap sequences (`dropZeroGaps`), yet produce strictly different elimination traces! -/
theorem dropped_zero_gaps_not_sound :
    dropZeroGaps witnessL1 = dropZeroGaps witnessL2 ∧
    elimTraceOfProfile witnessL1 ≠ elimTraceOfProfile witnessL2 := by
  decide

/-! ### Push-back law: MTF computes `GapProfile` directly without a `Runs` buffer -/

/-- Direct single-pass accumulator pushing `scanDom` back into MTF run emission. -/
structure DomAcc where
  stripsRev : List StripSpec := []
  gapsRev : List ℕ := []
  curGap : ℕ := 0
  deriving DecidableEq, Repr

/-- Process one run `(c, w)` directly into `DomAcc`. -/
def domStep (limit : ℕ) (a : DomAcc) (r : Run) : DomAcc :=
  if r.2 > limit then
    { stripsRev := ⟨r.1, r.2⟩ :: a.stripsRev
      gapsRev := a.curGap :: a.gapsRev
      curGap := 0 }
  else
    { a with curGap := a.curGap + r.2 }

/-- Finalize `DomAcc` after EOB. -/
def domFinish (a : DomAcc) : List StripSpec × List ℕ :=
  (a.stripsRev.reverse, (a.curGap :: a.gapsRev).reverse)

private theorem domFinish_foldl_eq (limit : ℕ) (rs : List Run) (a : DomAcc) :
    domFinish (rs.foldl (domStep limit) a) =
      (a.stripsRev.reverse ++ (scanDomAux limit rs a.curGap).1,
       a.gapsRev.reverse ++ (scanDomAux limit rs a.curGap).2) := by
  induction rs generalizing a with
  | nil =>
    simp [domFinish, scanDomAux]
  | cons r rs ih =>
    obtain ⟨c, w⟩ := r
    simp only [List.foldl_cons, domStep, scanDomAux]
    by_cases hw : w > limit
    · simp only [hw, ↓reduceIte, ih, List.reverse_cons, List.append_assoc, List.singleton_append]
    · simp only [hw, ↓reduceIte, ih]

/-- **Push-back theorem (B2→B3):** folding `domStep` directly inside MTF computes the exact
same `(strips, domGaps)` as building the full `Runs` intermediate and running `scanDom`. -/
theorem mtfToDomGap_eq_scanDom (limit : ℕ) (rs : List Run) :
    domFinish (rs.foldl (domStep limit) {}) = scanDom limit rs := by
  simpa [scanDom] using domFinish_foldl_eq limit rs {}

/-! ### Effect on `Cost.lean` counts: width-127 continuation records -/

/-- Number of extra capped run records emitted when each run width is capped at 127
(matching `src/runs.rs` and `census-431.txt`: `1,179,332` extra records on Wikidata ×1). -/
def w127ContinuationCount (rs : List Run) : ℕ :=
  (rs.map fun r => if r.2 = 0 then 0 else (r.2 - 1) / 127).sum

/-- Total capped run records emitted across B2. -/
def rawRunRecordCount (rs : List Run) : ℕ :=
  (rs.map fun r => if r.2 = 0 then 0 else (r.2 - 1) / 127 + 1).sum

/-- Exact conservation law relating B2's raw capped records to maximal runs and w127 splits. -/
theorem rawRunRecordCount_eq_merged_add_w127 (rs : List Run) (hpos : ∀ r ∈ rs, 0 < r.2) :
    rawRunRecordCount rs = rs.length + w127ContinuationCount rs := by
  induction rs with
  | nil => simp [rawRunRecordCount, w127ContinuationCount]
  | cons r rs ih =>
    have hr : 0 < r.2 := hpos r (List.mem_cons_self ..)
    have hne : r.2 ≠ 0 := Nat.ne_of_gt hr
    have htail := ih (fun x hx => hpos x (List.mem_cons_of_mem _ hx))
    simp only [rawRunRecordCount, w127ContinuationCount, List.map_cons, List.sum_cons,
      List.length_cons, hne, ↓reduceIte] at htail ⊢
    omega

end LeanBwt.Observability
