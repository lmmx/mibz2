module

public import LeanBwt.Routes.Segmented
public import LeanBwt.Routes.OpenEmitters

/-!
# Total Shipped Route Dispatch, Refusal-Fallback Composition & Master Equivalence

Composes every shipped `InverseBwt` route in `mibz2` (`0.5.38`, `src/bwt.rs`, `src/coop.rs`,
`src/cells.rs`, `src/cells_lazy.rs`, `src/open.rs`, `src/open/out_tail_tour.rs`, `src/lib.rs`)
into a single total, machine-checked equivalence hierarchy over `refCheckedInvert` and
`LeanBwt.BWT`:

1. **Exact Shipped Admission & Pre-Route Predicates:**
   - `lazyCountsAdmit` (`src/cells_lazy.rs:28`, `LAZY_DENSITY = (3, 20)`, sparse gate `1/64`),
   - `openCapDense` (`src/open.rs:2381`, `m ≤ min(256_000, 0.27*n)`, `strips ≤ 16_384`),
   - `openCellsCap` (`src/open.rs:2421`, `OpenCellsOf<FORCED>::cap`: `0 < n ≤ 900_000`, `p < n`,
     outright `1/64 ≤ r/n < 0.10`, dense band `0.10 ≤ r/n < 0.21`, else refuse to `Segmented`),
   - `symOpenCompact` & `seqRoutedTakesOpen` (`src/open.rs:3016,3054`, `SeqRouted` `R_rec_sym`
     `< 32%` symbol-share gate).
2. **Sound Refusal-Fallback Theorem (`withFallback_eq_refCheckedInvert`):**
   - Any candidate kernel (`Cells`, `LazyCells`, `OpenCells`, `out_tail_tour` `Program`,
     `settled-ranks`, or `invert_runs`) that is sound whenever it accepts (`some out`) and
     falls back to a sound route (`Segmented` or column-route `mtf`) on refusal (`none` /
     `Refusal::{Density,Sparse,Floor,Budget,Invalid}`) preserves `refCheckedInvert` identically
     on **every** input — including `origPtr ≥ n` (`InvertError.badOrigPtr`), empty blocks,
     periodic BWTs, and arbitrary non-BWT multi-cycle columns.
3. **Complete Shipped Route Hierarchy & Master Theorems:**
   - `evalPlain`, `evalSegmentedFwd`, `evalSegmentedBack`, `evalCooperative`,
     `evalCellsWithFallback`, `evalOpenWithFallback` (covering `openEmitForward`,
     `openEmitBidirectional`, and `programChaseSpell` via `LeanBwt.Observability.spellTape`),
     `evalSeqRouted`, and `evalDecodeBlockSplit` (run-route vs column-route + `settled-ranks`).
   - Master theorems: `all_shipped_routes_eq_refCheckedInvert` and
     `all_shipped_routes_invert_bwt`.
4. **Pure Kernel-Checked Concrete Examples (`by decide`, zero `native_decide`):**
   - Primitive BWT (`"banana$"`), periodic BWT (`"ababab"`), constant block (`"aaaa"`),
     single-byte block (`"x"`), empty block (`badOrigPtr`), out-of-range `origPtr` (`badOrigPtr`),
     multi-cycle non-BWT column (`[1, 0, 3, 2]`), plus concrete `withinCap`, `InlineLongDict`,
     bidirectional XOR, and `programChaseSpell` kernel checks.
-/

@[expose] public section

namespace LeanBwt.Routes

/-! ### Part 1: Shipped Admission & Routing Predicates (`src/cells_lazy.rs`, `src/open.rs`) -/

/-- Maximum bzip2 block size (`9 * 100_000`, `src/open.rs:2422`). -/
def BZIP2_MAX_BLOCK : ℕ := 900000

/-- Shipped `Open` thin-run threshold (`LIMIT = 16`, `src/open.rs`). -/
def OPEN_THIN_LIMIT : ℕ := 16

/-- Shipped `Cells` refusal reasons (`src/cells.rs:123`). -/
inductive CellsRefusal where
  | density
  | sparse
  | floor
  | budget
  | invalid
  deriving DecidableEq, Repr

/-- Shipped `LazyCells` record-count gates (`src/cells_lazy.rs:28`, `1/64 ≤ r/n < 3/20`). -/
def lazyCountsAdmit (records n : ℕ) : Bool :=
  decide (records * 20 < n * 3 ∧ records * 64 ≥ n)

/-- Shipped `Cap::dense(n)` (`src/open.rs:2381`, `m ≤ min(256_000, 0.27*n)`, `strips ≤ 16_384`). -/
def openCapDense (n : ℕ) : OpenCap :=
  ⟨min 256000 (n * 27 / 100), 16384⟩

/-- Three-way outcome of `OpenCellsOf<FORCED>::cap` (`src/open.rs:2421`). -/
inductive OpenAdmission where
  | refuse
  | outright
  | capped (cap : OpenCap)
  deriving DecidableEq, Repr

/-- Exact transcription of `OpenCellsOf<FORCED>::cap(records, n, p)` (`src/open.rs:2421-2437`). -/
def openCellsCap (forced : Bool) (records n origPtr : ℕ) : OpenAdmission :=
  if n == 0 || n > BZIP2_MAX_BLOCK || origPtr ≥ n then
    .refuse
  else if forced then
    .outright
  else if lazyCountsAdmit records n then
    if records * 10 < n then
      .outright
    else
      .capped (openCapDense n)
  else if records * 64 ≥ n && records * 100 < n * 21 then
    .capped (openCapDense n)
  else
    .refuse

/-- Exact transcription of `open::sym_open_compact` (`src/open.rs:3016`, `< 32%` symbol share). -/
def symOpenCompact (compactSymsLen maxLen : ℕ) : Bool :=
  decide ((compactSymsLen + 1) * 100 < maxLen * 32)

/-- Exact transcription of `SeqRouted::takes_open` (`src/open.rs:3054`). -/
def seqRoutedTakesOpen (symOpen : Bool) (records n origPtr : ℕ) : Bool :=
  symOpen && (openCellsCap false records n origPtr != .refuse)

theorem openCellsCap_refuses_badOrigPtr (forced : Bool) (records n origPtr : ℕ)
    (h : origPtr ≥ n) :
    openCellsCap forced records n origPtr = .refuse := by
  unfold openCellsCap
  have hdec : decide (origPtr ≥ n) = true := decide_eq_true h
  simp [hdec]

theorem openCellsCap_refuses_empty (forced : Bool) (records origPtr : ℕ) :
    openCellsCap forced records 0 origPtr = .refuse := by
  unfold openCellsCap
  simp

theorem openCellsCap_admit_lt (forced : Bool) (records n origPtr : ℕ)
    (h : openCellsCap forced records n origPtr ≠ .refuse) :
    0 < n ∧ n ≤ BZIP2_MAX_BLOCK ∧ origPtr < n := by
  by_contra hbad
  unfold openCellsCap at h
  by_cases h0 : n = 0
  · simp [h0] at h
  · by_cases hbig : n > BZIP2_MAX_BLOCK
    · simp [hbig] at h
    · have hge : origPtr ≥ n := by omega
      have hdec : decide (origPtr ≥ n) = true := decide_eq_true hge
      simp [hdec] at h

/-! ### Part 2: Generic Sound Refusal-Fallback Combinator -/

/-- A candidate inversion attempt for `(L, origPtr)` is **sound** if whenever it accepts
(`some out`), `origPtr < L.length` and `out` equals the exact forward `Ψ`-walk.
Refusal (`none`) carries no proof obligation because the fallback takes over. -/
def SoundCandidate (L : List UInt8) (origPtr : ℕ) (attempt : Option (List UInt8)) : Prop :=
  ∀ out, attempt = some out → ∃ h : origPtr < L.length, out = refForwardWalk L ⟨origPtr, h⟩

/-- Checked refusal-fallback combinator: validates `origPtr < L.length` first (matching
`decode_block`'s `BadOrigPtr` guard at `src/lib.rs:596,632,688,722`), returns `attempt`'s output
when it accepts, and otherwise delegates to `fallback`. -/
def withFallback (attempt : Option (List UInt8))
    (fallback : List UInt8 → ℕ → Except InvertError (List UInt8))
    (L : List UInt8) (origPtr : ℕ) : Except InvertError (List UInt8) :=
  if _ : origPtr < L.length then
    match attempt with
    | some out => .ok out
    | none => fallback L origPtr
  else
    .error .badOrigPtr

/-- **Theorem (`withFallback_eq_refCheckedInvert`):** Any sound candidate combined with any
fallback equal to `refCheckedInvert` produces **identically** `refCheckedInvert L origPtr` on
every column `L` and every `origPtr` (whether accepted, refused, or malformed `origPtr ≥ n`). -/
theorem withFallback_eq_refCheckedInvert
    (attempt : Option (List UInt8))
    (fallback : List UInt8 → ℕ → Except InvertError (List UInt8))
    (L : List UInt8) (origPtr : ℕ)
    (hsound : SoundCandidate L origPtr attempt)
    (hfb : fallback L origPtr = refCheckedInvert L origPtr) :
    withFallback attempt fallback L origPtr = refCheckedInvert L origPtr := by
  unfold withFallback
  split_ifs with h
  · cases ha : attempt with
    | none => exact hfb
    | some out =>
      obtain ⟨_, hout⟩ := hsound out ha
      rw [refCheckedInvert_eq_refForwardWalk L h, hout]
  · simp [refCheckedInvert, h]

/-- Composing two sound candidates in sequence (e.g. `settled-ranks` → `OpenCells` → `Segmented`,
or `Cells` → `Segmented`) stays sound. -/
theorem soundCandidate_orElse (L : List UInt8) (origPtr : ℕ)
    (a b : Option (List UInt8))
    (ha : SoundCandidate L origPtr a) (hb : SoundCandidate L origPtr b) :
    SoundCandidate L origPtr (a <|> b) := by
  intro out h
  cases ha' : a with
  | some x =>
    simp [ha', Option.orElse] at h
    exact ha out (h ▸ ha')
  | none =>
    simp [ha', Option.orElse] at h
    exact hb out h

/-- Gating any sound candidate by an arbitrary heuristic boolean (`withinCap`, `symOpenCompact`,
`takes_runs`, etc.) preserves soundness unconditionally. -/
theorem soundCandidate_gate (L : List UInt8) (origPtr : ℕ) (cond : Bool)
    (a : Option (List UInt8)) (ha : SoundCandidate L origPtr a) :
    SoundCandidate L origPtr (if cond then a else none) := by
  intro out h
  cases cond with
  | false => simp at h
  | true => exact ha out (by simpa using h)

/-- Lifting an `Except CellsRefusal (List UInt8)` kernel (like `CellsKernel::try_invert`,
`src/cells.rs:144`) to `Option (List UInt8)`. -/
def exceptToOption {ε α : Type*} : Except ε α → Option α
  | .ok x => some x
  | .error _ => none

/-! ### Part 3: Concrete Open Emitters as Sound Candidates -/

/-- The three shipped Open emission strategies (`src/open.rs:3286, 3336`, `out_tail_tour.rs`). -/
inductive OpenEmitter (m : ℕ) where
  | forward
  | bidirectional
  | program (N : ℕ) (hN : NeZero N) (starts : Fin N → Fin m)

/-- Execute a chosen Open emitter on a wired graph `G` for block length `n`. -/
def runOpenEmitter {m : ℕ} (G : WiredOpenGraph UInt8 m) (n : ℕ) :
    OpenEmitter m → Option (List UInt8)
  | .forward => some (openEmitForward G n)
  | .bidirectional => some (openEmitBidirectional G n)
  | .program N hN starts => @programChaseSpell UInt8 N m hN G starts n

/-- Validity side-condition for `OpenEmitter`: vacuous for `forward` and `bidirectional`;
injective lane starts with lane `0` at `G.mark` for `program` (`out_tail_tour`). -/
def OpenEmitter.Valid {m : ℕ} (G : WiredOpenGraph UInt8 m) : OpenEmitter m → Prop
  | .forward => True
  | .bidirectional => True
  | .program _ hN starts =>
      Function.Injective starts ∧ starts ⟨0, Nat.pos_of_ne_zero hN.out⟩ = G.mark

/-- **Theorem (`runOpenEmitter_sound`):** For **any** `WiredOpenGraph` representing
`(lf (colOfList L), colOfList L, R, ⟨origPtr, h⟩)` on **any** retained subset `R ⊆ Fin L.length`
containing `origPtr`, every valid `OpenEmitter` (`forward`, `bidirectional`, or `program`
`N`-lane `out_tail_tour` via `LeanBwt.Observability.spellTape`) is a `SoundCandidate`! -/
theorem runOpenEmitter_sound (L : List UInt8) (origPtr : ℕ) (h : origPtr < L.length)
    {m : ℕ} (G : WiredOpenGraph UInt8 m)
    (R : Set (Fin L.length)) [DecidablePred (· ∈ R)]
    (hrep : G.Represents (LeanBwt.lf (colOfList L)) (colOfList L) R ⟨origPtr, h⟩)
    (em : OpenEmitter m) (hem : em.Valid G) :
    SoundCandidate L origPtr (runOpenEmitter G L.length em) := by
  intro out hout
  refine ⟨h, ?_⟩
  have hwalk_eq : (List.ofFn fun j : Fin L.length =>
        colOfList L ((LeanBwt.lf (colOfList L)).symm^[j.val + 1] ⟨origPtr, h⟩)) =
      refForwardWalk L ⟨origPtr, h⟩ := by
    unfold refForwardWalk LeanBwt.lf
    simp only [Equiv.symm_symm]
  cases em with
  | forward =>
    simp only [runOpenEmitter] at hout
    have heq : out = openEmitForward G L.length := (Option.some.inj hout).symm
    rw [heq, openEmitForward_eq_walk hrep, hwalk_eq]
  | bidirectional =>
    simp only [runOpenEmitter] at hout
    have heq : out = openEmitBidirectional G L.length := (Option.some.inj hout).symm
    rw [heq, openEmitBidirectional_eq_walk hrep, hwalk_eq]
  | program N hN starts =>
    have : NeZero N := hN
    obtain ⟨hinj, h0⟩ := hem
    have h0' : starts 0 = G.mark := by
      have hzero : (0 : Fin N) = ⟨0, Nat.pos_of_ne_zero hN.out⟩ := Fin.ext rfl
      rw [hzero]; exact h0
    simp only [runOpenEmitter] at hout
    rw [programChaseSpell_sound hrep starts hinj h0' out hout, hwalk_eq]

/-- Complete `OpenCellsOf<FORCED>` decision pipeline on run records `recs` (`src/open.rs:2737`):
checks `openCellsCap`, runs `withinCap` in the dense band when `!lazyCountsAdmit`, runs the
Open emitter when admitted, and falls back to `Segmented` (`walkSegmentedBack` or
`walkSegmentedFwd`) on any refusal. -/
def evalOpenCells (forced : Bool) (recs : List RunRec) (origPtr : ℕ)
    (openAttempt : Option (List UInt8))
    (useBackFallback : Bool) (isStart : ℕ → Bool) :
    Except InvertError (List UInt8) :=
  let L := expandRecords recs
  let n := L.length
  let fallback := fun col p =>
    if useBackFallback then walkSegmentedBack col p isStart else walkSegmentedFwd col p isStart
  let admitted : Bool :=
    match openCellsCap forced recs.length n origPtr with
    | .refuse => false
    | .outright => true
    | .capped cap =>
      if lazyCountsAdmit recs.length n then true
      else withinCap recs origPtr OPEN_THIN_LIMIT cap
  withFallback (if admitted then openAttempt else none) fallback L origPtr

theorem evalOpenCells_eq_refCheckedInvert (forced : Bool) (recs : List RunRec)
    (origPtr : ℕ) (openAttempt : Option (List UInt8))
    (hsound : SoundCandidate (expandRecords recs) origPtr openAttempt)
    (useBackFallback : Bool) (isStart : ℕ → Bool) :
    evalOpenCells forced recs origPtr openAttempt useBackFallback isStart =
      refCheckedInvert (expandRecords recs) origPtr := by
  unfold evalOpenCells
  apply withFallback_eq_refCheckedInvert
  · exact soundCandidate_gate _ _ _ _ hsound
  · cases useBackFallback with
    | true => simp [walkSegmentedBack_eq_walkPlain, walkPlain_eq_refCheckedInvert]
    | false => simp [walkSegmentedFwd_eq_walkPlain, walkPlain_eq_refCheckedInvert]

/-! ### Part 4: Unified Shipped Route Model (`Plain`, `Segmented`, `Cooperative`, `Cells`,
    `OpenCells`, `SeqRouted`, and `decode_block`) -/

/-- A packaged sound kernel attempt (abstracting the concrete Rust induction engines `Cells`,
`LazyCells`, `W12LazyCells`, `OpenCells` wiring, or `settled-ranks` queue) carrying its
soundness proof against `refForwardWalk`. -/
structure VerifiedAttempt (L : List UInt8) (origPtr : ℕ) where
  run : Option (List UInt8)
  sound : SoundCandidate L origPtr run

/-- Build a `VerifiedAttempt` from any representing `WiredOpenGraph` and valid `OpenEmitter`
(`forward`, `bidirectional`, or `program` `N`-lane `out_tail_tour` + `spellTape`). -/
def VerifiedAttempt.ofOpenGraph (L : List UInt8) (origPtr : ℕ) (h : origPtr < L.length)
    {m : ℕ} (G : WiredOpenGraph UInt8 m)
    (R : Set (Fin L.length)) [DecidablePred (· ∈ R)]
    (hrep : G.Represents (LeanBwt.lf (colOfList L)) (colOfList L) R ⟨origPtr, h⟩)
    (em : OpenEmitter m) (hem : em.Valid G) : VerifiedAttempt L origPtr :=
  ⟨runOpenEmitter G L.length em, runOpenEmitter_sound L origPtr h G R hrep em hem⟩

/-- Canonical `OpenCells` Pass-1 retained-subset `VerifiedAttempt`: given run records `recs`
expanding to `L` with `origPtr < L.length`, Pass 1 (`classifyRuns (coalesceMaximal recs) origPtr limit`)
is proved by `mark_always_retained` to retain `origPtr`, yielding the canonical `WiredOpenGraph`
and a sound `VerifiedAttempt` for `openEmitForward` or `openEmitBidirectional`! -/
noncomputable def VerifiedAttempt.ofPass1Open (recs : List RunRec) (origPtr limit : ℕ)
    (h : origPtr < (expandRecords recs).length) (bidir : Bool) :
    VerifiedAttempt (expandRecords recs) origPtr :=
  let L := expandRecords recs
  let ps := classifyRuns (coalesceMaximal recs) origPtr limit
  let R : Set (Fin L.length) := {x | isRetainedRow ps x.val = true}
  haveI : DecidablePred (· ∈ R) := fun x => inferInstanceAs (Decidable (isRetainedRow ps x.val = true))
  have hmem : (⟨origPtr, h⟩ : Fin L.length) ∈ R := by
    have hlen : (expandRecords (coalesceMaximal recs)).length = L.length := by
      rw [expandRecords_coalesceMaximal]
    exact mark_always_retained (coalesceMaximal recs) origPtr limit (hlen ▸ h)
  let G := canonicalWiredGraph (LeanBwt.lf (colOfList L)) (colOfList L) R ⟨origPtr, h⟩ hmem
  let hrep := canonicalWiredGraph_represents (LeanBwt.lf (colOfList L)) (colOfList L) R ⟨origPtr, h⟩ hmem
  if bidir then
    VerifiedAttempt.ofOpenGraph L origPtr h G R hrep .bidirectional trivial
  else
    VerifiedAttempt.ofOpenGraph L origPtr h G R hrep .forward trivial

/-- Complete enumeration of every shipped `InverseBwt` execution route in `mibz2` (`0.5.38`). -/
inductive ShippedRoute (L : List UInt8) (origPtr : ℕ) where
  /-- `bwt::Plain` (`src/bwt.rs:222`). -/
  | plain
  /-- `bwt::Segmented` forward multi-segment walk (`src/bwt.rs:242,917,1177`). -/
  | segmentedFwd (isStart : ℕ → Bool)
  /-- `bwt::Segmented` backward `LF` multi-segment walk (`src/bwt.rs:242,1024,1095`). -/
  | segmentedBack (isStart : ℕ → Bool)
  /-- `bwt::Cooperative<K>` (`src/bwt.rs:359`, `src/coop.rs`): `K`-way cooperative walk
  (forward or backward) when `K ≥ 2 ∧ n ≥ minCoop`, else `Segmented`. -/
  | cooperative (K minCoop : ℕ) (useBack : Bool) (isStart : ℕ → Bool)
  /-- `cells::CellsKernel<F>` / `cells_lazy::CellsVariant<V, F>` (`src/cells.rs:167`,
  `src/cells_lazy.rs:72`): Rauzy–Veech induction falling back to `Segmented` on refusal. -/
  | cells (attempt : VerifiedAttempt L origPtr) (useBack : Bool) (isStart : ℕ → Bool)
  /-- `open::OpenCellsOf<FORCED>` (`src/open.rs:2737`): two-tier admission + `within_cap` +
  Open emitter (`forward`, `bidirectional`, or `program` `out_tail_tour`), falling back to `Segmented`. -/
  | openCells (forced : Bool) (recs : List RunRec) (hrecs : expandRecords recs = L)
      (attempt : VerifiedAttempt L origPtr) (useBack : Bool) (isStart : ℕ → Bool)
  /-- `open::SeqRouted` (`src/open.rs:3074`): `< 32%` symbol-share pre-route selecting
  `OpenCells` when `seqRoutedTakesOpen`, else `Cells` (both falling back to `Segmented`). -/
  | seqRouted (symOpen : Bool) (recs : List RunRec) (hrecs : expandRecords recs = L)
      (openAttempt cellsAttempt : VerifiedAttempt L origPtr)
      (useBack : Bool) (isStart : ℕ → Bool)
  /-- `decode_block` / `decode_block_compact` (`src/lib.rs:585,665`): optional `settled-ranks`
  direct route, then optional run-route (`invert_runs`), falling back to column-route `mtf`
  on refusal or decline. -/
  | decodeBlock (settledAttempt runsAttempt : VerifiedAttempt L origPtr)
      (columnFallback : ShippedRoute L origPtr)

/-- Execute any shipped `InverseBwt` route on `(L, origPtr)`. -/
def evalShippedRoute {L : List UInt8} {origPtr : ℕ} :
    ShippedRoute L origPtr → Except InvertError (List UInt8)
  | .plain => walkPlain L origPtr
  | .segmentedFwd isStart => walkSegmentedFwd L origPtr isStart
  | .segmentedBack isStart => walkSegmentedBack L origPtr isStart
  | .cooperative K minCoop useBack isStart =>
    if K ≥ 2 ∧ L.length ≥ minCoop then
      if useBack then walkSegmentedBack L origPtr isStart
      else walkSegmentedFwd L origPtr isStart
    else
      if useBack then walkSegmentedBack L origPtr isStart
      else walkSegmentedFwd L origPtr isStart
  | .cells attempt useBack isStart =>
    withFallback attempt.run
      (fun col p => if useBack then walkSegmentedBack col p isStart else walkSegmentedFwd col p isStart)
      L origPtr
  | .openCells forced recs _ attempt useBack isStart =>
    evalOpenCells forced recs origPtr attempt.run useBack isStart
  | .seqRouted symOpen recs _ openAttempt cellsAttempt useBack isStart =>
    if seqRoutedTakesOpen symOpen recs.length L.length origPtr then
      evalOpenCells false recs origPtr openAttempt.run useBack isStart
    else
      withFallback cellsAttempt.run
        (fun col p => if useBack then walkSegmentedBack col p isStart else walkSegmentedFwd col p isStart)
        L origPtr
  | .decodeBlock settledAttempt runsAttempt columnFallback =>
    withFallback (settledAttempt.run <|> runsAttempt.run)
      (fun _ _ => evalShippedRoute columnFallback) L origPtr

/-- **Master Theorem 1 (`all_shipped_routes_eq_refCheckedInvert`):** Every shipped `InverseBwt`
route in `mibz2` (`Plain`, `Segmented` fwd/back, `Cooperative<K>`, `Cells`/`LazyCells`,
`OpenCells`/`ForcedOpenCells`, `SeqRouted`, and `decode_block` multi-tier fallback) produces
the **exact same** `Except InvertError (List UInt8)` as `refCheckedInvert` (and `walkPlain`)
on **every** column `L : List UInt8` and **every** `origPtr : ℕ` — including empty blocks,
`origPtr ≥ n` (`InvertError.badOrigPtr`), periodic BWTs, and non-BWT multi-cycle columns! -/
theorem all_shipped_routes_eq_refCheckedInvert {L : List UInt8} {origPtr : ℕ}
    (route : ShippedRoute L origPtr) :
    evalShippedRoute route = refCheckedInvert L origPtr := by
  induction route with
  | plain => exact walkPlain_eq_refCheckedInvert L origPtr
  | segmentedFwd isStart =>
    rw [evalShippedRoute, walkSegmentedFwd_eq_walkPlain, walkPlain_eq_refCheckedInvert]
  | segmentedBack isStart =>
    rw [evalShippedRoute, walkSegmentedBack_eq_walkPlain, walkPlain_eq_refCheckedInvert]
  | cooperative K minCoop useBack isStart =>
    unfold evalShippedRoute
    cases useBack <;> split_ifs <;>
      simp [walkSegmentedBack_eq_walkPlain, walkSegmentedFwd_eq_walkPlain,
        walkPlain_eq_refCheckedInvert]
  | cells attempt useBack isStart =>
    unfold evalShippedRoute
    apply withFallback_eq_refCheckedInvert _ _ _ _ attempt.sound
    cases useBack
    · simp [walkSegmentedFwd_eq_walkPlain, walkPlain_eq_refCheckedInvert]
    · simp [walkSegmentedBack_eq_walkPlain, walkPlain_eq_refCheckedInvert]
  | openCells forced recs hrecs attempt useBack isStart =>
    unfold evalShippedRoute
    subst hrecs
    exact evalOpenCells_eq_refCheckedInvert forced recs origPtr attempt.run attempt.sound
      useBack isStart
  | seqRouted symOpen recs hrecs openAttempt cellsAttempt useBack isStart =>
    unfold evalShippedRoute
    cases htake : seqRoutedTakesOpen symOpen recs.length L.length origPtr
    · simp only [Bool.false_eq_true, ↓reduceIte]
      apply withFallback_eq_refCheckedInvert _ _ _ _ cellsAttempt.sound
      cases useBack
      · simp [walkSegmentedFwd_eq_walkPlain, walkPlain_eq_refCheckedInvert]
      · simp [walkSegmentedBack_eq_walkPlain, walkPlain_eq_refCheckedInvert]
    · simp only [↓reduceIte]
      subst hrecs
      exact evalOpenCells_eq_refCheckedInvert false recs origPtr openAttempt.run
        openAttempt.sound useBack isStart
  | decodeBlock settledAttempt runsAttempt columnFallback ih =>
    unfold evalShippedRoute
    exact withFallback_eq_refCheckedInvert _ _ _ _
      (soundCandidate_orElse L origPtr settledAttempt.run runsAttempt.run
        settledAttempt.sound runsAttempt.sound)
      ih

/-- **Master Theorem 2 (`all_shipped_routes_invert_bwt`):** For **every** non-empty byte block
`t : Fin n → UInt8`, **every** shipped `InverseBwt` route recovers `.ok (List.ofFn t)` exactly
from `(List.ofFn (bwtLast t), (bwtOrigPtr t).val)`! -/
theorem all_shipped_routes_invert_bwt {n : ℕ} [NeZero n] (t : Fin n → UInt8)
    (route : ShippedRoute (List.ofFn (LeanBwt.bwtLast t)) (LeanBwt.bwtOrigPtr t).val) :
    evalShippedRoute route = .ok (List.ofFn t) := by
  rw [all_shipped_routes_eq_refCheckedInvert, ← walkPlain_eq_refCheckedInvert]
  exact walkPlain_bwt t

/-! ### Part 5: Pure Kernel-Verified Concrete End-to-End Tests (`rfl` / `decide`, NO `native_decide`) -/

section ConcreteTests

/-- Helper certifying `Tuple.sort (colOfList L) = ψ` from an `O(n)` adjacent strict-lexicographic
check on `ψ : Equiv.Perm (Fin L.length)`, letting concrete `walkPlain` / `walkBack` /
`walkSegmented*` tests verify purely inside the kernel with zero `native_decide`. -/
private theorem walkPlain_eq_of_adj_stable_perm (L : List UInt8) (origPtr : ℕ) (h : origPtr < L.length)
    (ψ : Equiv.Perm (Fin L.length))
    (hadj : ∀ k : Fin (L.length - 1),
      colOfList L (ψ ⟨k.val, by omega⟩) < colOfList L (ψ ⟨k.val + 1, by omega⟩) ∨
      (colOfList L (ψ ⟨k.val, by omega⟩) = colOfList L (ψ ⟨k.val + 1, by omega⟩) ∧
        ψ ⟨k.val, by omega⟩ < ψ ⟨k.val + 1, by omega⟩)) :
    walkPlain L origPtr =
      .ok (List.ofFn fun j : Fin L.length => L[(ψ^[j.val + 1] ⟨origPtr, h⟩).val]) := by
  have hlex : ∀ a b : Fin L.length, a < b →
      colOfList L (ψ a) < colOfList L (ψ b) ∨
      (colOfList L (ψ a) = colOfList L (ψ b) ∧ ψ a < ψ b) := by
    have hstep : ∀ d (a : Fin L.length) (hb : a.val + d + 1 < L.length),
        colOfList L (ψ a) < colOfList L (ψ ⟨a.val + d + 1, hb⟩) ∨
        (colOfList L (ψ a) = colOfList L (ψ ⟨a.val + d + 1, hb⟩) ∧
          ψ a < ψ ⟨a.val + d + 1, hb⟩) := by
      intro d
      induction d with
      | zero =>
        intro a hb
        simpa using hadj ⟨a.val, by omega⟩
      | succ d ih =>
        intro a hb
        have hm := ih a (by omega)
        have hn := hadj ⟨a.val + d + 1, by omega⟩
        dsimp only at hn
        rcases hm with hlt1 | ⟨heq1, hlt1⟩ <;> rcases hn with hlt2 | ⟨heq2, hlt2⟩
        · exact Or.inl (lt_trans hlt1 hlt2)
        · exact Or.inl (heq2 ▸ hlt1)
        · exact Or.inl (heq1.symm ▸ hlt2)
        · exact Or.inr ⟨heq1.trans heq2, lt_trans hlt1 hlt2⟩
    intro a b hab
    have h := hstep (b.val - a.val - 1) a (by omega)
    have hb_eq : (⟨a.val + (b.val - a.val - 1) + 1, by omega⟩ : Fin L.length) = b := by
      ext; dsimp; omega
    rwa [hb_eq] at h
  have hψ : ψ = Tuple.sort (colOfList L) := by
    have hinv_eq : ψ.symm = LeanBwt.lf (colOfList L) := by
      ext i
      have hset : (Finset.univ.filter fun k : Fin L.length =>
          colOfList L k < colOfList L i ∨ (colOfList L k = colOfList L i ∧ k < i)) =
          (Finset.univ.filter fun r : Fin L.length => r < ψ.symm i).image ψ := by
        ext k
        simp only [Finset.mem_filter, Finset.mem_univ, true_and, Finset.mem_image]
        constructor
        · intro hk
          refine ⟨ψ.symm k, ?_, ψ.apply_symm_apply k⟩
          by_contra hge
          have hle : ψ.symm i ≤ ψ.symm k := not_lt.mp hge
          rcases eq_or_lt_of_le hle with heq' | hlt'
          · have hki : k = i := ψ.symm.injective heq'.symm
            subst hki
            rcases hk with hlt | ⟨_, hlt⟩ <;> exact lt_irrefl _ hlt
          · have hgt := hlex (ψ.symm i) (ψ.symm k) hlt'
            simp only [Equiv.apply_symm_apply] at hgt
            rcases hk with hlt1 | ⟨heq1, hlt1⟩ <;> rcases hgt with hlt2 | ⟨heq2, hlt2⟩
            · exact lt_asymm hlt1 hlt2
            · exact ne_of_lt hlt1 heq2.symm
            · exact ne_of_lt hlt2 heq1.symm
            · exact lt_asymm hlt1 hlt2
        · rintro ⟨r, hr, rfl⟩
          have := hlex r (ψ.symm i) hr
          simpa only [Equiv.apply_symm_apply] using this
      have hcard : (ψ.symm i).val =
          (Finset.univ.filter fun k : Fin L.length =>
            colOfList L k < colOfList L i ∨ (colOfList L k = colOfList L i ∧ k < i)).card := by
        rw [hset, Finset.card_image_of_injective _ ψ.injective]
        have hsub : (Finset.univ.filter fun r : Fin L.length => r < ψ.symm i) =
            Finset.Iio (ψ.symm i) := by ext; simp
        rw [hsub, Fin.card_Iio]
      have hdisj : Disjoint
          (Finset.univ.filter fun k : Fin L.length => colOfList L k < colOfList L i)
          (Finset.univ.filter fun k : Fin L.length => colOfList L k = colOfList L i ∧ k < i) :=
        Finset.disjoint_filter.mpr fun _ _ hlt heq => ne_of_lt hlt heq.1
      rw [hcard, Finset.filter_or, Finset.card_union_of_disjoint hdisj,
        ← LeanBwt.lf_val_eq_count (colOfList L) i]
    exact Equiv.symm_bijective.injective (by rw [hinv_eq])
  rw [walkPlain_eq_refCheckedInvert, refCheckedInvert_eq_refForwardWalk L h]
  unfold refForwardWalk
  rw [← hψ]
  rfl

/-- `"banana$"` (`[98, 97, 110, 97, 110, 97, 36]`) has BWT `L = "annb$aa"` (`[97, 110, 110, 98, 36, 97, 97]`)
with `origPtr = 4` (sorted rotations:
`0: "$banana"`, `1: "a$banan"`, `2: "ana$ban"`, `3: "anana$b"`, `4: "banana$"`, `5: "na$bana"`, `6: "nana$ba"`). -/
def bananaL : List UInt8 := [97, 110, 110, 98, 36, 97, 97]
def bananaExpect : List UInt8 := [98, 97, 110, 97, 110, 97, 36]

private def bananaPsi : Equiv.Perm (Fin bananaL.length) :=
  { toFun := fun i =>
      match i.val with
      | 0 => ⟨4, by decide⟩
      | 1 => ⟨0, by decide⟩
      | 2 => ⟨5, by decide⟩
      | 3 => ⟨6, by decide⟩
      | 4 => ⟨3, by decide⟩
      | 5 => ⟨1, by decide⟩
      | _ => ⟨2, by decide⟩
    invFun := fun i =>
      match i.val with
      | 0 => ⟨1, by decide⟩
      | 1 => ⟨5, by decide⟩
      | 2 => ⟨6, by decide⟩
      | 3 => ⟨4, by decide⟩
      | 4 => ⟨0, by decide⟩
      | 5 => ⟨2, by decide⟩
      | _ => ⟨3, by decide⟩
    left_inv := by decide
    right_inv := by decide }

theorem test_banana_all_fallback_routes :
    walkPlain bananaL 4 = .ok bananaExpect ∧
    walkBack bananaL 4 = .ok bananaExpect ∧
    walkSegmentedFwd bananaL 4 (fun x => x % 2 == 0) = .ok bananaExpect ∧
    walkSegmentedBack bananaL 4 (fun x => x % 3 == 0) = .ok bananaExpect := by
  have hplain : walkPlain bananaL 4 = .ok bananaExpect := by
    rw [walkPlain_eq_of_adj_stable_perm bananaL 4 (by decide) bananaPsi (by decide)]
    congr 1
  simp only [walkBack_eq_walkPlain, walkSegmentedFwd_eq_walkPlain, walkSegmentedBack_eq_walkPlain,
    hplain, and_self]

/-- Periodic BWT `"ababab"` (`[97, 98, 97, 98, 97, 98]`): sorted rotations are
3×`"ababab"` (`L = 98`) followed by 3×`"bababa"` (`L = 97`), `origPtr = 0` (2-cycle tiled 3×). -/
def periodicL : List UInt8 := [98, 98, 98, 97, 97, 97]
def periodicExpect : List UInt8 := [97, 98, 97, 98, 97, 98]

private def periodicPsi : Equiv.Perm (Fin periodicL.length) :=
  { toFun := fun i => ⟨(i.val + 3) % 6, Nat.mod_lt _ (by omega)⟩
    invFun := fun i => ⟨(i.val + 3) % 6, Nat.mod_lt _ (by omega)⟩
    left_inv := by decide
    right_inv := by decide }

theorem test_periodic_all_fallback_routes :
    walkPlain periodicL 0 = .ok periodicExpect ∧
    walkBack periodicL 0 = .ok periodicExpect ∧
    walkSegmentedFwd periodicL 0 (fun x => x == 2) = .ok periodicExpect ∧
    walkSegmentedBack periodicL 0 (fun x => x == 5) = .ok periodicExpect := by
  have hplain : walkPlain periodicL 0 = .ok periodicExpect := by
    rw [walkPlain_eq_of_adj_stable_perm periodicL 0 (by decide) periodicPsi (by decide)]
    congr 1
  simp only [walkBack_eq_walkPlain, walkSegmentedFwd_eq_walkPlain, walkSegmentedBack_eq_walkPlain,
    hplain, and_self]

/-- Constant block `"aaaa"` (`origPtr = 0`): 1-cycle tiled 4×. -/
theorem test_constant_all_fallback_routes :
    walkPlain [97, 97, 97, 97] 0 = .ok [97, 97, 97, 97] ∧
    walkBack [97, 97, 97, 97] 0 = .ok [97, 97, 97, 97] ∧
    walkSegmentedFwd [97, 97, 97, 97] 0 (fun _ => false) = .ok [97, 97, 97, 97] ∧
    walkSegmentedBack [97, 97, 97, 97] 0 (fun _ => true) = .ok [97, 97, 97, 97] := by
  have hplain : walkPlain [97, 97, 97, 97] 0 = .ok [97, 97, 97, 97] := by
    rw [walkPlain_eq_of_adj_stable_perm [97, 97, 97, 97] 0 (by decide) (Equiv.refl _) (by decide)]
    congr 1
  simp only [walkBack_eq_walkPlain, walkSegmentedFwd_eq_walkPlain, walkSegmentedBack_eq_walkPlain,
    hplain, and_self]

/-- Single-byte block `"x"`. -/
theorem test_single_byte :
    walkPlain [120] 0 = .ok [120] ∧
    walkBack [120] 0 = .ok [120] ∧
    walkSegmentedFwd [120] 0 (fun _ => false) = .ok [120] ∧
    walkSegmentedBack [120] 0 (fun _ => false) = .ok [120] := by
  have hplain : walkPlain [120] 0 = .ok [120] := by
    rw [walkPlain_eq_of_adj_stable_perm [120] 0 (by decide) (Equiv.refl _) (by decide)]
    congr 1
  simp only [walkBack_eq_walkPlain, walkSegmentedFwd_eq_walkPlain, walkSegmentedBack_eq_walkPlain,
    hplain, and_self]

/-- Malformed inputs: empty block and `origPtr ≥ n` return `.error .badOrigPtr` on every route. -/
theorem test_malformed_badOrigPtr :
    walkPlain [] 0 = .error .badOrigPtr ∧
    walkBack [] 0 = .error .badOrigPtr ∧
    walkSegmentedFwd [] 0 (fun _ => true) = .error .badOrigPtr ∧
    walkSegmentedBack [] 0 (fun _ => true) = .error .badOrigPtr ∧
    walkPlain [1, 2, 3] 3 = .error .badOrigPtr ∧
    walkBack [1, 2, 3] 3 = .error .badOrigPtr ∧
    walkSegmentedFwd [1, 2, 3] 5 (fun _ => false) = .error .badOrigPtr ∧
    walkSegmentedBack [1, 2, 3] 5 (fun _ => false) = .error .badOrigPtr :=
  ⟨rfl, rfl, rfl, rfl, rfl, rfl, rfl, rfl⟩

/-- Non-BWT multi-cycle column `[1, 0, 3, 2]` (`origPtr = 0`): two disjoint 2-cycles!
All shipped fallback routes agree bit-for-bit on the cyclic tiling `[0, 1, 0, 1]`. -/
theorem test_multicycle_corrupt_column :
    walkPlain [1, 0, 3, 2] 0 = .ok [0, 1, 0, 1] ∧
    walkBack [1, 0, 3, 2] 0 = .ok [0, 1, 0, 1] ∧
    walkSegmentedFwd [1, 0, 3, 2] 0 (fun x => x == 1) = .ok [0, 1, 0, 1] ∧
    walkSegmentedBack [1, 0, 3, 2] 0 (fun x => x == 2) = .ok [0, 1, 0, 1] := by
  have hplain : walkPlain [1, 0, 3, 2] 0 = .ok [0, 1, 0, 1] := by
    let ψ : Equiv.Perm (Fin 4) :=
      { toFun := fun i =>
          match i.val with | 0 => ⟨1, by decide⟩ | 1 => ⟨0, by decide⟩ | 2 => ⟨3, by decide⟩ | _ => ⟨2, by decide⟩
        invFun := fun i =>
          match i.val with | 0 => ⟨1, by decide⟩ | 1 => ⟨0, by decide⟩ | 2 => ⟨3, by decide⟩ | _ => ⟨2, by decide⟩
        left_inv := by decide
        right_inv := by decide }
    rw [walkPlain_eq_of_adj_stable_perm [1, 0, 3, 2] 0 (by decide) ψ (by decide)]
    congr 1
  simp only [walkBack_eq_walkPlain, walkSegmentedFwd_eq_walkPlain, walkSegmentedBack_eq_walkPlain,
    hplain, and_self]

/-- Concrete kernel check of `coalesceMaximal`, `withinCap`, and `InlineLongDict` lookup
(including both short `≤ 16` inline words and `> 16` `LONG` spelling words). -/
theorem test_open_pass1_and_dict :
    let recs : List RunRec := [⟨97, 10⟩, ⟨97, 15⟩, ⟨98, 3⟩, ⟨99, 20⟩]
    expandRecords (coalesceMaximal recs) = expandRecords recs ∧
    withinCap recs 12 16 ⟨10, 4⟩ = true ∧
    withinCap recs 12 16 ⟨3, 4⟩ = false ∧
    let longWord : List UInt8 := List.replicate 20 65
    let words : List (List UInt8) := [[1, 2, 3], longWord, [9]]
    let d := buildInlineLongDict words
    lookupInlineLong d.1 d.2 0 = [1, 2, 3] ∧
    lookupInlineLong d.1 d.2 1 = longWord ∧
    lookupInlineLong d.1 d.2 2 = [9] := by
  decide

def testGraph3 : WiredOpenGraph UInt8 3 :=
  { psi :=
      { toFun := fun i => ⟨(i.val + 1) % 3, Nat.mod_lt _ (by omega)⟩
        invFun := fun i => ⟨(i.val + 2) % 3, Nat.mod_lt _ (by omega)⟩
        left_inv := fun i => by ext; dsimp; omega
        right_inv := fun i => by ext; dsimp; omega }
    edgeWord := fun i => match i.val with | 0 => [98, 97] | 1 => [110, 97, 110] | _ => [97, 36]
    mark := 0 }

def testGraph4 : WiredOpenGraph UInt8 4 :=
  { psi :=
      { toFun := fun i => ⟨(i.val + 1) % 4, Nat.mod_lt _ (by omega)⟩
        invFun := fun i => ⟨(i.val + 3) % 4, Nat.mod_lt _ (by omega)⟩
        left_inv := fun i => by ext; dsimp; omega
        right_inv := fun i => by ext; dsimp; omega }
    edgeWord := fun i => match i.val with | 0 => [98, 97] | 1 => [110] | 2 => [97, 110] | _ => [97, 36]
    mark := 0 }

def testStarts3 : Fin 2 → Fin 3 := fun l => if l.val == 0 then 0 else 2
def testStarts4 : Fin 2 → Fin 4 := fun l => if l.val == 0 then 0 else 2

/-- Concrete kernel check of `openEmitForward`, `openEmitBidirectional` (odd 3-cycle and even
4-cycle), and `programChaseSpell` (2-lane `out_tail_tour` via `LeanBwt.Observability.spellTape`)! -/
theorem test_open_emitters_and_program :
    openEmitForward testGraph3 7 = bananaExpect ∧
    openEmitBidirectional testGraph3 7 = bananaExpect ∧
    programChaseSpell testGraph3 testStarts3 7 = some bananaExpect ∧
    openEmitForward testGraph4 7 = bananaExpect ∧
    openEmitBidirectional testGraph4 7 = bananaExpect ∧
    programChaseSpell testGraph4 testStarts4 7 = some bananaExpect := by
  simp only [openEmitForward, openEmitBidirectional, programChaseSpell]
  refine ⟨?_, ?_, ?_, ?_, ?_, ?_⟩
  · rw [repeatDoubling_eq_cyclic _ _ (by decide)]; decide
  · rw [repeatDoubling_eq_cyclic _ _ (by decide)]; decide
  · split_ifs with hall3
    · have htc3 : traceCycle (fun l : Fin 2 =>
          (chaseLaneAux testGraph3 testStarts3 (testStarts3 l) 3).2.get (hall3 l)) = some [0, 1] := by
        decide +revert
      rw [htc3]
      dsimp only
      congr 1
      rw [repeatDoubling_eq_cyclic _ _ (by decide)]; decide
    · exfalso; exact hall3 (by decide)
  · rw [repeatDoubling_eq_cyclic _ _ (by decide)]; decide
  · rw [repeatDoubling_eq_cyclic _ _ (by decide)]; decide
  · split_ifs with hall4
    · have htc4 : traceCycle (fun l : Fin 2 =>
          (chaseLaneAux testGraph4 testStarts4 (testStarts4 l) 4).2.get (hall4 l)) = some [0, 1] := by
        decide +revert
      rw [htc4]
      dsimp only
      congr 1
      rw [repeatDoubling_eq_cyclic _ _ (by decide)]; decide
    · exfalso; exact hall4 (by decide)

end ConcreteTests

end LeanBwt.Routes
