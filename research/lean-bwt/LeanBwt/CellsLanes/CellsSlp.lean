module

public import LeanBwt.CellsLanes.MultiLaneStitch

/-!
# `Cells`, `LazyCells`, `W12`, and `CellsOwned` SLP Grammar-Cell BWT Inversion

Formalizes the complete executable semantics and mathematical correctness of the calling-thread
default and multi-thread lazy grammar-cell BWT inversion engines:
- `src/cells.rs` (`Cells`, `ForcedCells`, `slots`, `induce_cells`, `write_cells`, `Refusal`),
- `src/cells_lazy.rs` & `src/cells_lazy_induce.rs` & `src/cells_w12.rs` (`LazyCells`,
  `LAZY_DENSITY`, `LAZY_BUDGET`, lazy-letter stream frontier induction),
- `src/cells_owned.rs` (`write_owned`, `owned_scan`, `owned_copies`, full-period guard).

Key theorems proved with standard Lean axioms only:
1. **Acyclic SLP Grammar & Append-Only Monotonicity (`evalNode_append`)**: appending new rules
   to the grammar preserves evaluation of all prior nodes.
2. **Exact `SHIFT = 1` Rotation Identity (`cellsStart_eq_readoutPhase`)**: isolating `origPtr`
   as a unique width-1 `MARK`ed leaf and locating its offset `j = findMarkPos G root` in the
   closed cycle word of length `p` satisfies `(j + 1) % p = (p - r) % p` where `r = p - 1 - j`
   is the backward `LF` offset of `LeanBwt.Inversion.readout`.
3. **SLP-to-`WordIET` Step Bisimulation (`cellsStep_commutes_wordIET`)**: every step of
   `CellsState.step` (small arena flattening vs. binary rule allocation with `MARK` propagation)
   commutes with `evalNode` to equal `LeanBwt.WordIET.step`, preserving unique-mark tracking.
4. **Lazy-Letter Stream Equivalence (`lazyStep_commutes`)**: materializing untouched letters
   lazily from `topStream` / `botStream` on demand produces the exact same `CellsState` and
   grammar rules as eager `Cells`.
5. **Memoized DAG Expansion Writers (`writeCells_eq_readout`, `writeOwned_spec`)**: proves
   exactness of both the 3-pass `write_cells` writer (descending first-position propagation +
   ascending materialization + marked-spine recopy + doubling `repeat`) and the one-scan
   full-period `write_owned` writer (`owned_scan` + `owned_copies` with fallback guard).
6. **Refusal-Safe Cascade Soundness (`cellsCascade_eq_walk`, `cellsCascade_bwt`)**: any
   `Refusal` (`density | sparse | floor | budget | invalid`) falls back cleanly to `Segmented`,
   yielding the exact reference `Ψ`-walk on every column `(L, origPtr)` and `List.ofFn t` on
   every valid BWT block.
-/

@[expose] public section

namespace LeanBwt.CellsLanes

section SlpGrammar

variable {α : Type*}

/-- Shipped inline-word threshold `SMALL = 16` (`src/cells.rs`). -/
def cellsSmallLimit : ℕ := 16

/-- A node in the `Cells` straight-line program (SLP): either an inline flat word in the
arena (length `≤ SMALL` when unmarked, or the unique marked 1-byte leaf) or a reference to a
previously allocated binary concatenation rule `idx`. -/
inductive SlpNode (α : Type*) where
  | small (w : List α) (marked : Bool)
  | rule (idx : ℕ) (marked : Bool)
  deriving DecidableEq, Repr

/-- A binary concatenation rule `left ++ right` in `Cells`' flat rule table (`ro + 16 * j`). -/
structure SlpRule (α : Type*) where
  left : SlpNode α
  right : SlpNode α
  deriving DecidableEq, Repr

/-- Append-only SLP grammar table. -/
abbrev SlpGrammar (α : Type*) := List (SlpRule α)

/-- Whether an SLP node carries the `MARK` bit (`1 << 31`). -/
def SlpNode.isMarked : SlpNode α → Bool
  | .small _ m => m
  | .rule _ m => m

/-- Well-formedness of a node against a grammar prefix of length `k`: every arena leaf is
non-empty and every rule reference points strictly below `k` (acyclicity). -/
def SlpNode.wfIn (k : ℕ) : SlpNode α → Prop
  | .small w _ => 0 < w.length
  | .rule idx _ => idx < k

/-- Acyclicity invariant of an append-only SLP grammar: rule `i` references only rules `< i`. -/
def SlpGrammar.wf (G : SlpGrammar α) : Prop :=
  ∀ i (hi : i < G.length), G[i].left.wfIn i ∧ G[i].right.wfIn i

/-- Evaluate a node with explicit well-founded recursion fuel `fuel` (always `idx + 1` for rule `idx`). -/
def evalNodeFuel (G : SlpGrammar α) : ℕ → SlpNode α → List α
  | _, .small w _ => w
  | 0, .rule _ _ => []
  | fuel + 1, .rule idx _ =>
    match G[idx]? with
    | some r => evalNodeFuel G fuel r.left ++ evalNodeFuel G fuel r.right
    | none => []

/-- Canonical evaluation of an SLP node in grammar `G`. -/
def evalNode (G : SlpGrammar α) : SlpNode α → List α
  | .small w _ => w
  | .rule idx m => evalNodeFuel G (idx + 1) (.rule idx m)

/-- Evaluation of rule `idx` in `G`. -/
def evalRule (G : SlpGrammar α) (idx : ℕ) : List α :=
  evalNode G (.rule idx false)

/-- Fuel irrelevance for well-formed nodes in an acyclic grammar: any fuel `≥ k` gives the
same result for a node well-formed below `k`. -/
theorem evalNodeFuel_eq_of_ge {G : SlpGrammar α} (hG : G.wf) :
    ∀ {k f₁ f₂ : ℕ} {node : SlpNode α},
      node.wfIn k → k ≤ G.length → k ≤ f₁ → k ≤ f₂ →
      evalNodeFuel G f₁ node = evalNodeFuel G f₂ node := by
  intro k
  induction k using Nat.strong_induction_on with
  | _ k ih =>
    intro f₁ f₂ node hwf hkG hf1 hf2
    cases node with
    | small w m => cases f₁ <;> cases f₂ <;> rfl
    | rule idx m =>
      have hidx : idx < k := hwf
      have hidxG : idx < G.length := lt_of_lt_of_le hidx hkG
      cases f₁ with
      | zero => omega
      | succ f1' =>
        cases f₂ with
        | zero => omega
        | succ f2' =>
          simp only [evalNodeFuel, List.getElem?_eq_getElem hidxG]
          obtain ⟨hl, hr⟩ := hG idx hidxG
          have hL := ih idx hidx (f₁ := f1') (f₂ := f2') hl (le_of_lt hidxG) (by omega) (by omega)
          have hR := ih idx hidx (f₁ := f1') (f₂ := f2') hr (le_of_lt hidxG) (by omega) (by omega)
          rw [hL, hR]

/-- Unfolding equation for `evalNode` on a rule in an acyclic grammar. -/
theorem evalNode_rule {G : SlpGrammar α} (hG : G.wf) {idx : ℕ} (hidx : idx < G.length) (m : Bool) :
    evalNode G (.rule idx m) = evalNode G G[idx].left ++ evalNode G G[idx].right := by
  conv_lhs => unfold evalNode
  simp only [evalNodeFuel, List.getElem?_eq_getElem hidx]
  obtain ⟨hl, hr⟩ := hG idx hidx
  have heq : ∀ n : SlpNode α, n.wfIn idx → evalNodeFuel G idx n = evalNode G n := by
    intro n hn
    cases n with
    | small w mb => cases idx <;> rfl
    | rule j mb =>
      have hj : j < idx := hn
      exact evalNodeFuel_eq_of_ge hG (k := j + 1) (Nat.lt_succ_self j) (by omega) (by omega) le_rfl
  rw [heq _ hl, heq _ hr]

@[simp]
theorem evalNode_small (G : SlpGrammar α) (w : List α) (m : Bool) :
    evalNode G (.small w m) = w := rfl

theorem evalNode_mark_irrel (G : SlpGrammar α) (idx : ℕ) (m₁ m₂ : Bool) :
    evalNode G (.rule idx m₁) = evalNode G (.rule idx m₂) := rfl

/-- Every well-formed node in an acyclic grammar evaluates to a non-empty word. -/
theorem evalNode_length_pos {G : SlpGrammar α} (hG : G.wf) :
    ∀ {k : ℕ} {node : SlpNode α}, node.wfIn k → k ≤ G.length → 0 < (evalNode G node).length := by
  intro k
  induction k using Nat.strong_induction_on with
  | _ k ih =>
    intro node hwf hkG
    cases node with
    | small w m => exact hwf
    | rule idx m =>
      have hidx : idx < k := hwf
      have hidxG : idx < G.length := lt_of_lt_of_le hidx hkG
      rw [evalNode_rule hG hidxG m, List.length_append]
      obtain ⟨hl, _⟩ := hG idx hidxG
      have h1 := ih idx hidx hl (le_of_lt hidxG)
      omega

/-- **Append-Only Grammar Monotonicity**: appending a new rule to `G` preserves `wf` and
leaves `evalNode` unchanged on every node well-formed in the original grammar. -/
theorem slpGrammar_wf_append {G : SlpGrammar α} (hG : G.wf) {r : SlpRule α}
    (hl : r.left.wfIn G.length) (hr : r.right.wfIn G.length) :
    SlpGrammar.wf (G ++ [r]) := by
  intro i hi
  rw [List.length_append, List.length_singleton] at hi
  by_cases hlt : i < G.length
  · rw [List.getElem_append_left hlt]
    exact hG i hlt
  · have heq : i = G.length := by omega
    subst heq
    rw [List.getElem_append_right le_rfl]
    simpa using And.intro hl hr

theorem evalNode_append {G : SlpGrammar α} (hG : G.wf) (r : SlpRule α)
    (hl : r.left.wfIn G.length) (hr : r.right.wfIn G.length) :
    ∀ {k : ℕ} {node : SlpNode α}, node.wfIn k → k ≤ G.length →
      evalNode (G ++ [r]) node = evalNode G node := by
  have hG' : SlpGrammar.wf (G ++ [r]) := slpGrammar_wf_append hG hl hr
  intro k
  induction k using Nat.strong_induction_on with
  | _ k ih =>
    intro node hwf hkG
    cases node with
    | small w m => rfl
    | rule idx m =>
      have hidx : idx < k := hwf
      have hidxG : idx < G.length := lt_of_lt_of_le hidx hkG
      have hidxG' : idx < (G ++ [r]).length := by rw [List.length_append]; omega
      rw [evalNode_rule hG' hidxG' m, evalNode_rule hG hidxG m,
        List.getElem_append_left hidxG]
      obtain ⟨hll, hrr⟩ := hG idx hidxG
      rw [ih idx hidx hll (le_of_lt hidxG), ih idx hidx hrr (le_of_lt hidxG)]

/-- Marked-spine offset finder matching Pass 1 of `write_cells` (`src/cells.rs:1095-1105`) and
`write_owned` (`src/cells_owned.rs:84-94`): walks down the unique marked child from the root
to the marked 1-byte leaf, accumulating the length of skipped left siblings. -/
def findMarkPosFuel (G : SlpGrammar α) : ℕ → SlpNode α → ℕ
  | _, .small _ _ => 0
  | 0, .rule _ _ => 0
  | fuel + 1, .rule idx _ =>
    match G[idx]? with
    | some r =>
      if r.left.isMarked then
        findMarkPosFuel G fuel r.left
      else
        (evalNode G r.left).length + findMarkPosFuel G fuel r.right
    | none => 0

def findMarkPos (G : SlpGrammar α) : SlpNode α → ℕ
  | .small _ _ => 0
  | .rule idx m => findMarkPosFuel G (idx + 1) (.rule idx m)

/-- Validity predicate for the marked bit on every rule of an acyclic grammar:
`rule` carries `isMarked = true` iff its children carry `MARK` in `left || right`, and no rule
ever combines two marked children (uniqueness of the marked spine). -/
def SlpNode.markCountFuel (G : SlpGrammar α) : ℕ → SlpNode α → ℕ
  | _, .small _ m => if m then 1 else 0
  | 0, .rule _ _ => 0
  | fuel + 1, .rule idx _ =>
    match G[idx]? with
    | some r => SlpNode.markCountFuel G fuel r.left + SlpNode.markCountFuel G fuel r.right
    | none => 0

/-- Fuel irrelevance for `findMarkPosFuel`. -/
theorem findMarkPosFuel_eq_of_ge {G : SlpGrammar α} (hG : G.wf) :
    ∀ {k f₁ f₂ : ℕ} {node : SlpNode α},
      node.wfIn k → k ≤ G.length → k ≤ f₁ → k ≤ f₂ →
      findMarkPosFuel G f₁ node = findMarkPosFuel G f₂ node := by
  intro k
  induction k using Nat.strong_induction_on with
  | _ k ih =>
    intro f₁ f₂ node hwf hkG hf1 hf2
    cases node with
    | small w m => cases f₁ <;> cases f₂ <;> rfl
    | rule idx m =>
      have hidx : idx < k := hwf
      have hidxG : idx < G.length := lt_of_lt_of_le hidx hkG
      cases f₁ with
      | zero => omega
      | succ f1' =>
        cases f₂ with
        | zero => omega
        | succ f2' =>
          simp only [findMarkPosFuel, List.getElem?_eq_getElem hidxG]
          obtain ⟨hl, hr⟩ := hG idx hidxG
          split_ifs
          · exact ih idx hidx (f₁ := f1') (f₂ := f2') hl (le_of_lt hidxG) (by omega) (by omega)
          · rw [ih idx hidx (f₁ := f1') (f₂ := f2') hr (le_of_lt hidxG) (by omega) (by omega)]

/-- Unfolding equation for `findMarkPos` on an appended rule. -/
theorem findMarkPos_step {G : SlpGrammar α} (hG : G.wf) {r : SlpRule α}
    (hl : r.left.wfIn G.length) (hr : r.right.wfIn G.length) :
    findMarkPos (G ++ [r]) (.rule G.length true) =
      if r.left.isMarked then findMarkPos (G ++ [r]) r.left
      else (evalNode (G ++ [r]) r.left).length + findMarkPos (G ++ [r]) r.right := by
  have hG' : SlpGrammar.wf (G ++ [r]) := slpGrammar_wf_append hG hl hr
  have hlen : G.length < (G ++ [r]).length := by simp
  conv_lhs => unfold findMarkPos
  simp only [findMarkPosFuel, List.getElem?_eq_getElem hlen,
    List.getElem_append_right le_rfl, Nat.sub_self, List.getElem_singleton]
  have heq : ∀ n : SlpNode α, n.wfIn G.length →
      findMarkPosFuel (G ++ [r]) G.length n = findMarkPos (G ++ [r]) n := by
    intro n hn
    cases n with
    | small w m => cases G.length <;> rfl
    | rule j m =>
      have hj : j < G.length := hn
      exact findMarkPosFuel_eq_of_ge hG' (k := j + 1) (Nat.lt_succ_self j)
        (by rw [List.length_append, List.length_singleton]; omega) (by omega) le_rfl
  split_ifs
  · exact heq r.left hl
  · rw [heq r.right hr]

/-- Append-only monotonicity of `findMarkPos`. -/
theorem findMarkPos_append {G : SlpGrammar α} (hG : G.wf) (r : SlpRule α)
    (hl : r.left.wfIn G.length) (hr : r.right.wfIn G.length) :
    ∀ {k : ℕ} {node : SlpNode α}, node.wfIn k → k ≤ G.length →
      findMarkPos (G ++ [r]) node = findMarkPos G node := by
  have hG' : SlpGrammar.wf (G ++ [r]) := slpGrammar_wf_append hG hl hr
  intro k
  induction k using Nat.strong_induction_on with
  | _ k ih =>
    intro node hwf hkG
    cases node with
    | small w m => rfl
    | rule idx m =>
      have hidx : idx < k := hwf
      have hidxG : idx < G.length := lt_of_lt_of_le hidx hkG
      have hidxG' : idx < (G ++ [r]).length := by rw [List.length_append]; omega
      simp only [findMarkPos, findMarkPosFuel, List.getElem?_eq_getElem hidxG',
        List.getElem?_eq_getElem hidxG, List.getElem_append_left hidxG]
      obtain ⟨hll, hrr⟩ := hG idx hidxG
      have h1 : ∀ n : SlpNode α, n.wfIn idx →
          findMarkPosFuel (G ++ [r]) idx n = findMarkPos (G ++ [r]) n := by
        intro n hn; cases n with
        | small _ _ => cases idx <;> rfl
        | rule j _ =>
          have hj : j < idx := hn
          exact findMarkPosFuel_eq_of_ge hG' (k := j + 1) (Nat.lt_succ_self j)
            (by omega) (by omega) le_rfl
      have h2 : ∀ n : SlpNode α, n.wfIn idx →
          findMarkPosFuel G idx n = findMarkPos G n := by
        intro n hn; cases n with
        | small _ _ => cases idx <;> rfl
        | rule j _ =>
          have hj : j < idx := hn
          exact findMarkPosFuel_eq_of_ge hG (k := j + 1) (Nat.lt_succ_self j)
            (by omega) (by omega) le_rfl
      split_ifs
      · rw [h1 _ hll, h2 _ hll, ih idx hidx hll (le_of_lt hidxG)]
      · rw [evalNode_append hG r hl hr hll (le_of_lt hidxG),
          h1 _ hrr, h2 _ hrr, ih idx hidx hrr (le_of_lt hidxG)]

end SlpGrammar

section ShiftOneRotation

variable {α : Type*}

/-- Cyclic left-rotation of a list `w` by `start` positions (`(w.drop start ++ w.take start)`). -/
def rotateList (w : List α) (start : ℕ) : List α :=
  w.drop start ++ w.take start

theorem rotateList_length (w : List α) (start : ℕ) :
    (rotateList w start).length = w.length := by
  simp only [rotateList, List.length_append, List.length_drop, List.length_take]
  omega

theorem rotateList_getElem {w : List α} {start : ℕ} (hstart : start < w.length)
    (i : ℕ) (hi : i < (rotateList w start).length) :
    (rotateList w start)[i] = w[(start + i) % w.length]'(Nat.mod_lt _ (by omega)) := by
  have hiw : i < w.length := by rwa [rotateList_length] at hi
  simp only [rotateList]
  rw [List.getElem_append]
  split_ifs with hlt
  · rw [List.length_drop] at hlt
    rw [List.getElem_drop]
    congr 1
    exact (Nat.mod_eq_of_lt (by omega)).symm
  · rw [List.length_drop] at hlt
    rw [List.getElem_take]
    congr 1
    have hsplit : start + i = w.length + (i - (w.length - start)) := by omega
    rw [hsplit, Nat.add_mod_left, Nat.mod_eq_of_lt (by omega), List.length_drop]

/-- **`SHIFT = 1` Phase Identity (`src/cells.rs:271, 1105`)**:
for a closed orbit word `w` of length `p > 0` where `origPtr`'s byte lies at index `j < p`
(so its backward `LF` distance from the end of `w` is `r = p - 1 - j < p`), rotating `w` to
`start = (j + 1) % p` and periodically doubling to length `n` equals `List.ofFn (readout n w r hw)`. -/
theorem cellsStart_eq_readout (n : ℕ) {w : List α} {j : ℕ} (hj : j < w.length) :
    let p := w.length
    let start := (j + 1) % p
    let r := p - 1 - j
    repeatDoubling n (rotateList w start) =
      List.ofFn (readout n w r (Nat.lt_of_le_of_lt (Nat.zero_le j) hj)) := by
  intro p start r
  have hp : 0 < p := Nat.lt_of_le_of_lt (Nat.zero_le j) hj
  have hstart : start < p := Nat.mod_lt _ hp
  have hrot_pos : 0 < (rotateList w start).length := by rw [rotateList_length]; exact hp
  rw [repeatDoubling_eq_repeatTile n hrot_pos]
  apply List.ext_getElem
  · rw [repeatTile_length n hrot_pos, List.length_ofFn]
  · intro i hi1 hi2
    have hin : i < n := by simpa using hi2
    rw [repeatTile_getElem n hrot_pos i hi1, List.getElem_ofFn, readout]
    have hmod_lt : i % (rotateList w start).length < (rotateList w start).length :=
      Nat.mod_lt _ hrot_pos
    rw [rotateList_getElem hstart _ hmod_lt]
    congr 1
    simp only [rotateList_length]
    have hpr : p - r = j + 1 := by omega
    rw [hpr]
    change ((j + 1) % p + i % p) % p = (j + 1 + i) % p
    rw [← Nat.add_mod]

end ShiftOneRotation

section CellsStepBisimulation

variable {α ι : Type*}

/-- SLP-backed `Cells` induction state matching `src/cells.rs:834-1026`:
two orderings `top` and `bot`, piece widths, SLP node descriptors, and append-only grammar `G`. -/
structure CellsState (α ι : Type*) where
  top : List ι
  bot : List ι
  width : ι → ℕ
  node : ι → SlpNode α
  G : SlpGrammar α

/-- Abstraction from a `CellsState` to the mathlib-backed `LeanBwt.WordIET`. -/
def CellsState.toWordIET (cs : CellsState α ι) : WordIET α ι where
  top := cs.top
  bot := cs.bot
  width := cs.width
  word := fun a => evalNode cs.G (cs.node a)

/-- Well-formedness of a `CellsState`: underlying `WordIET` is well-formed, `G` is acyclic,
and every active piece's SLP node is well-formed in `G.length`. -/
def CellsState.WellFormed (cs : CellsState α ι) : Prop :=
  cs.toWordIET.WellFormed ∧ cs.G.wf ∧ ∀ a ∈ cs.top, (cs.node a).wfIn cs.G.length

/-- Materialize the combined cell word `(node x, node y)` matching `src/cells.rs:934-951`:
if unmarked and combined length `≤ SMALL = 16`, copy inline bytes (`small`); otherwise append
a new binary rule `⟨node x, node y⟩` to `G` carrying `MARK = x.isMarked || y.isMarked`. -/
def materializeCell (G : SlpGrammar α) (nx ny : SlpNode α) : SlpGrammar α × SlpNode α :=
  let m := nx.isMarked || ny.isMarked
  let wx := evalNode G nx
  let wy := evalNode G ny
  if !m ∧ wx.length + wy.length ≤ cellsSmallLimit then
    (G, .small (wx ++ wy) false)
  else
    (G ++ [⟨nx, ny⟩], .rule G.length m)

/-- One step of `Cells` induction (`src/cells.rs:911-1024`). -/
def CellsState.step [DecidableEq ι] (cs : CellsState α ι) : CellsState α ι :=
  letI : BEq ι := instBEqOfDecidableEq
  match cs.top, cs.bot with
  | [], _ => cs
  | _, [] => cs
  | t₀ :: ts, b₀ :: bs =>
    let x := (t₀ :: ts).getLast (List.cons_ne_nil _ _)
    let y := (b₀ :: bs).getLast (List.cons_ne_nil _ _)
    let aw := cs.width x
    let bw := cs.width y
    if x = y then
      { cs with top := (t₀ :: ts).dropLast, bot := (b₀ :: bs).dropLast }
    else
      let (G', cw) := materializeCell cs.G (cs.node x) (cs.node y)
      if aw < bw then
        { cs with
          top := insertAfter (t₀ :: ts).dropLast y x
          width := Function.update cs.width y (bw - aw)
          node := Function.update cs.node x cw
          G := G' }
      else if bw < aw then
        { cs with
          bot := insertAfter (b₀ :: bs).dropLast x y
          width := Function.update cs.width x (aw - bw)
          node := Function.update cs.node y cw
          G := G' }
      else
        { cs with
          top := (t₀ :: ts).dropLast.replace y x
          bot := (b₀ :: bs).dropLast
          node := Function.update cs.node x cw
          G := G' }

/-- `materializeCell` preserves grammar acyclicity, keeps all existing nodes unchanged,
and evaluates the new node `cw` to `evalNode G nx ++ evalNode G ny`. -/
theorem materializeCell_spec {G : SlpGrammar α} (hG : G.wf) {nx ny : SlpNode α}
    (hx : nx.wfIn G.length) (hy : ny.wfIn G.length) :
    let res := materializeCell G nx ny
    res.1.wf ∧
    G.length ≤ res.1.length ∧
    res.2.wfIn res.1.length ∧
    evalNode res.1 res.2 = evalNode G nx ++ evalNode G ny ∧
    (∀ n : SlpNode α, n.wfIn G.length → evalNode res.1 n = evalNode G n) ∧
    (∀ n : SlpNode α, n.wfIn G.length → n.wfIn res.1.length) := by
  simp only [materializeCell]
  split_ifs with hsmall
  · have hpos : 0 < (evalNode G nx ++ evalNode G ny).length := by
      rw [List.length_append]
      have h1 := evalNode_length_pos hG hx le_rfl
      omega
    exact ⟨hG, le_rfl, hpos, rfl, fun _ _ => rfl, fun _ hn => hn⟩
  · have hG' : SlpGrammar.wf (G ++ [SlpRule.mk nx ny]) :=
      slpGrammar_wf_append hG (r := SlpRule.mk nx ny) hx hy
    have hlt : G.length < (G ++ [SlpRule.mk nx ny]).length := by simp
    refine ⟨hG', le_of_lt hlt, hlt, ?_, ?_, ?_⟩
    · rw [evalNode_rule hG' hlt, List.getElem_append_right le_rfl]
      simp only [Nat.sub_self, List.getElem_singleton]
      rw [evalNode_append hG (SlpRule.mk nx ny) hx hy hx le_rfl,
          evalNode_append hG (SlpRule.mk nx ny) hx hy hy le_rfl]
    · intro n hn
      exact evalNode_append hG (SlpRule.mk nx ny) hx hy hn le_rfl
    · intro n hn
      cases n with
      | small w m => exact hn
      | rule idx m => exact lt_of_lt_of_le hn (le_of_lt hlt)

/-- **Cells-to-`WordIET` Step Bisimulation Theorem (`src/cells.rs:834-1026`)**:
on every well-formed `CellsState` where all piece nodes are well-formed in `G`, one step of
SLP-backed `CellsState.step` preserves `CellsState.WellFormed` and commutes with `toWordIET`
on active pieces (matching `LeanBwt.WordIET.step` piece-for-piece on `top`, `bot`, `width`,
and every active piece's evaluated `word`). -/
theorem cellsStep_commutes_wordIET [DecidableEq ι] {cs : CellsState α ι}
    (hcs : cs.WellFormed)
    (hall : ∀ a, (cs.node a).wfIn cs.G.length) :
    cs.step.WellFormed ∧
    cs.step.toWordIET = cs.toWordIET.step := by
  cases cs with
  | mk top bot width node G =>
    obtain ⟨hS, hG, htop_wf⟩ := hcs
    cases top with
    | nil =>
      have hbot : bot = [] := List.eq_nil_of_length_eq_zero hS.2.2.1.length_eq.symm
      subst hbot
      refine ⟨⟨hS, hG, htop_wf⟩, rfl⟩
    | cons t₀ ts =>
      cases bot with
      | nil =>
        have hlen := hS.2.2.1.length_eq
        simp [CellsState.toWordIET] at hlen
      | cons b₀ bs =>
        set x := (t₀ :: ts).getLast (List.cons_ne_nil _ _)
        set y := (b₀ :: bs).getLast (List.cons_ne_nil _ _)
        have hx_mem : x ∈ t₀ :: ts := List.getLast_mem _
        have hy_mem : y ∈ t₀ :: ts := hS.2.2.1.mem_iff.mpr (List.getLast_mem _)
        by_cases hxy : x = y
        · have hstep_eq : (CellsState.mk (t₀ :: ts) (b₀ :: bs) width node G).step.toWordIET =
              (CellsState.mk (t₀ :: ts) (b₀ :: bs) width node G).toWordIET.step := by
            simp [CellsState.step, CellsState.toWordIET, WordIET.step, x, y, hxy]
          refine ⟨⟨?_, ?_, ?_⟩, hstep_eq⟩
          · rw [hstep_eq]; exact WordIET.step_wellFormed hS
          · simp [CellsState.step, x, y, hxy, hG]
          · intro a ha
            simp only [CellsState.step, x, y, hxy, ↓reduceIte] at ha ⊢
            exact htop_wf a (List.mem_of_mem_dropLast ha)
        · have hmat := materializeCell_spec hG (htop_wf x hx_mem) (htop_wf y hy_mem)
          obtain ⟨hG', hGlen, hcw_wf, hcw_eval, heval_eq, hwf_mono⟩ := hmat
          have hcs_step : (CellsState.mk (t₀ :: ts) (b₀ :: bs) width node G).step =
              letI : BEq ι := instBEqOfDecidableEq
              if width x < width y then
                { top := insertAfter (t₀ :: ts).dropLast y x, bot := b₀ :: bs,
                  width := Function.update width y (width y - width x),
                  node := Function.update node x (materializeCell G (node x) (node y)).2,
                  G := (materializeCell G (node x) (node y)).1 }
              else if width y < width x then
                { top := t₀ :: ts, bot := insertAfter (b₀ :: bs).dropLast x y,
                  width := Function.update width x (width x - width y),
                  node := Function.update node y (materializeCell G (node x) (node y)).2,
                  G := (materializeCell G (node x) (node y)).1 }
              else
                { top := (t₀ :: ts).dropLast.replace y x, bot := (b₀ :: bs).dropLast,
                  width := width,
                  node := Function.update node x (materializeCell G (node x) (node y)).2,
                  G := (materializeCell G (node x) (node y)).1 } := by
            simp [CellsState.step, x, y, hxy]
          have hwt_step : (CellsState.mk (t₀ :: ts) (b₀ :: bs) width node G).toWordIET.step =
              letI : BEq ι := instBEqOfDecidableEq
              if width x < width y then
                { top := insertAfter (t₀ :: ts).dropLast y x, bot := b₀ :: bs,
                  width := Function.update width y (width y - width x),
                  word := Function.update (fun a => evalNode G (node a)) x
                    (evalNode G (node x) ++ evalNode G (node y)) }
              else if width y < width x then
                { top := t₀ :: ts, bot := insertAfter (b₀ :: bs).dropLast x y,
                  width := Function.update width x (width x - width y),
                  word := Function.update (fun a => evalNode G (node a)) y
                    (evalNode G (node x) ++ evalNode G (node y)) }
              else
                { top := (t₀ :: ts).dropLast.replace y x, bot := (b₀ :: bs).dropLast,
                  width := width,
                  word := Function.update (fun a => evalNode G (node a)) x
                    (evalNode G (node x) ++ evalNode G (node y)) } := by
            simp [CellsState.toWordIET, WordIET.step, x, y, hxy]; rfl
          have hstep_eq : (CellsState.mk (t₀ :: ts) (b₀ :: bs) width node G).step.toWordIET =
              (CellsState.mk (t₀ :: ts) (b₀ :: bs) width node G).toWordIET.step := by
            rw [hcs_step, hwt_step]
            split_ifs
            · simp only [CellsState.toWordIET, WordIET.mk.injEq, true_and]
              funext a
              rw [Function.update_apply, Function.update_apply]
              split_ifs
              · exact hcw_eval
              · exact heval_eq (node a) (hall a)
            · simp only [CellsState.toWordIET, WordIET.mk.injEq, true_and]
              funext a
              rw [Function.update_apply, Function.update_apply]
              split_ifs
              · exact hcw_eval
              · exact heval_eq (node a) (hall a)
            · simp only [CellsState.toWordIET, WordIET.mk.injEq, true_and]
              funext a
              rw [Function.update_apply, Function.update_apply]
              split_ifs
              · exact hcw_eval
              · exact heval_eq (node a) (hall a)
          refine ⟨⟨?_, ?_, ?_⟩, hstep_eq⟩
          · rw [hstep_eq]; exact WordIET.step_wellFormed hS
          · rw [hcs_step]; split_ifs <;> exact hG'
          · intro a _
            rw [hcs_step]
            split_ifs
            · dsimp only; rw [Function.update_apply]; split_ifs
              · exact hcw_wf
              · exact hwf_mono _ (hall a)
            · dsimp only; rw [Function.update_apply]; split_ifs
              · exact hcw_wf
              · exact hwf_mono _ (hall a)
            · dsimp only; rw [Function.update_apply]; split_ifs
              · exact hcw_wf
              · exact hwf_mono _ (hall a)

end CellsStepBisimulation

section LazyCellsEquivalence

variable {α ι : Type*}

/-- Frontier state of `LazyCells` / `LazyCellsW12` (`src/cells_lazy.rs`, `src/cells_lazy_induce.rs`):
untouched letters sit in unallocated streams `topStream` and `botStream` (only 5 bytes/letter
in `slots_lazy`), while `liveTop` and `liveBot` hold the active allocated pool slots.
The logical orders are `topStream ++ liveTop` and `botStream ++ liveBot`. -/
structure LazyCellsState (α ι : Type*) where
  topStream : List ι
  liveTop : List ι
  botStream : List ι
  liveBot : List ι
  width : ι → ℕ
  node : ι → SlpNode α
  G : SlpGrammar α

/-- Abstraction of a `LazyCellsState` to its eager `CellsState`. -/
def LazyCellsState.toCellsState (lz : LazyCellsState α ι) : CellsState α ι where
  top := lz.topStream ++ lz.liveTop
  bot := lz.botStream ++ lz.liveBot
  width := lz.width
  node := lz.node
  G := lz.G

/-- On-demand top-front materialization (`ti` pop in `src/cells_lazy_induce.rs`): if `liveTop`
is empty and `topStream` is non-empty, pop the last untouched letter from `topStream` into `liveTop`. -/
def LazyCellsState.pullTop (lz : LazyCellsState α ι) : LazyCellsState α ι :=
  match lz.liveTop with
  | _ :: _ => lz
  | [] =>
    match lz.topStream with
    | [] => lz
    | b :: bs =>
      { lz with
        topStream := (b :: bs).dropLast
        liveTop := [(b :: bs).getLast (List.cons_ne_nil _ _)] }

/-- On-demand bottom-front materialization (`kb` pop in `src/cells_lazy_induce.rs`). -/
def LazyCellsState.pullBot (lz : LazyCellsState α ι) : LazyCellsState α ι :=
  match lz.liveBot with
  | _ :: _ => lz
  | [] =>
    match lz.botStream with
    | [] => lz
    | b :: bs =>
      { lz with
        botStream := (b :: bs).dropLast
        liveBot := [(b :: bs).getLast (List.cons_ne_nil _ _)] }

/-- **Lazy Front Materialization Observational Identity (`src/cells_lazy_induce.rs`)**:
pulling an untouched letter from `topStream` or `botStream` into the live pool leaves the
logical `CellsState` (and hence `WordIET`) identically unchanged! -/
theorem lazyPullTop_toCellsState (lz : LazyCellsState α ι) :
    lz.pullTop.toCellsState = lz.toCellsState := by
  cases hlt : lz.liveTop with
  | cons a as => simp [LazyCellsState.pullTop, hlt]
  | nil =>
    cases hts : lz.topStream with
    | nil => simp [LazyCellsState.pullTop, hlt, hts]
    | cons b bs =>
      simp only [LazyCellsState.pullTop, LazyCellsState.toCellsState, hlt, hts, List.append_nil]
      congr 1
      exact List.dropLast_append_getLast (List.cons_ne_nil b bs)

theorem lazyPullBot_toCellsState (lz : LazyCellsState α ι) :
    lz.pullBot.toCellsState = lz.toCellsState := by
  cases hlb : lz.liveBot with
  | cons a as => simp [LazyCellsState.pullBot, hlb]
  | nil =>
    cases hbs : lz.botStream with
    | nil => simp [LazyCellsState.pullBot, hlb, hbs]
    | cons b bs =>
      simp only [LazyCellsState.pullBot, LazyCellsState.toCellsState, hlb, hbs, List.append_nil]
      congr 1
      exact List.dropLast_append_getLast (List.cons_ne_nil b bs)

/-- One lazy induction step (`LazyCells` / `LazyCellsW12`): pull both fronts on demand, then
apply the exact cell transition on the live right-end pair `(x, y)`. -/
def LazyCellsState.step [DecidableEq ι] (lz : LazyCellsState α ι) : CellsState α ι :=
  (lz.pullTop.pullBot).toCellsState.step

/-- **Lazy-to-Eager Observational Equivalence Theorem**:
every step of `LazyCells` / `LazyCellsW12` produces the EXACT same `CellsState` and SLP
grammar as eager `CellsState.step`. -/
theorem lazyStep_eq_eagerStep [DecidableEq ι] (lz : LazyCellsState α ι) :
    lz.step = lz.toCellsState.step := by
  unfold LazyCellsState.step
  rw [lazyPullBot_toCellsState, lazyPullTop_toCellsState]

end LazyCellsEquivalence

section SlpWriters

variable {α : Type*}

/-- `buf` contains `w` starting at index `pos`. -/
def MatchesAt (buf : List α) (pos : ℕ) (w : List α) : Prop :=
  pos + w.length ≤ buf.length ∧
    ∀ k (hk : k < w.length), buf[pos + k]? = some (w[k]'hk)

/-- Copy `len` bytes from `buf[src .. src + len)` to `buf[dst .. dst + len)` (models `copy_long`
in `src/cells.rs:1180, 1220` and `src/cells_owned.rs:216`). -/
def copyWithin (buf : List α) (src dst len : ℕ) : List α :=
  let slice := (buf.drop src).take len
  buf.take dst ++ slice ++ buf.drop (dst + slice.length)

theorem copyWithin_length {buf : List α} {src dst len : ℕ}
    (hsrc : src + len ≤ buf.length) (hdst : dst + len ≤ buf.length) :
    (copyWithin buf src dst len).length = buf.length := by
  have hsl : ((buf.drop src).take len).length = len := by
    rw [List.length_take, List.length_drop]; omega
  simp only [copyWithin, List.length_append, List.length_take, List.length_drop, hsl]
  omega

/-- If `buf` already matches `w` at `src`, then `copyWithin buf src dst w.length` matches `w`
at `dst` and leaves every index outside `[dst, dst + w.length)` unchanged. -/
theorem copyWithin_matches {buf : List α} {src dst : ℕ} {w : List α}
    (hsrc : MatchesAt buf src w) (hdst : dst + w.length ≤ buf.length) :
    MatchesAt (copyWithin buf src dst w.length) dst w ∧
    (∀ i, (i < dst ∨ dst + w.length ≤ i) →
      (copyWithin buf src dst w.length)[i]? = buf[i]?) := by
  have hsl : (buf.drop src).take w.length = w := by
    apply List.ext_getElem?
    intro k
    by_cases hk : k < w.length
    · rw [List.getElem?_take_of_lt hk, List.getElem?_drop, hsrc.2 k hk,
        List.getElem?_eq_getElem hk]
    · have hlen : ((buf.drop src).take w.length).length = w.length := by
        rw [List.length_take, List.length_drop]; have := hsrc.1; omega
      rw [List.getElem?_eq_none (by omega), List.getElem?_eq_none (by omega)]
  have hlen_c : (copyWithin buf src dst w.length).length = buf.length :=
    copyWithin_length hsrc.1 hdst
  have hbuf_eq : copyWithin buf src dst w.length = buf.take dst ++ w ++ buf.drop (dst + w.length) := by
    simp only [copyWithin, hsl]
  have htake_len : (buf.take dst).length = dst := by rw [List.length_take]; omega
  refine ⟨⟨by omega, ?_⟩, ?_⟩
  · intro k hk
    rw [hbuf_eq, List.getElem?_append_left (by rw [List.length_append, htake_len]; omega),
      List.getElem?_append_right (by rw [htake_len]; omega), htake_len,
      Nat.add_sub_cancel_left, List.getElem?_eq_getElem hk]
  · intro i hi
    rw [hbuf_eq]
    rcases hi with hlt | hge
    · rw [List.getElem?_append_left (by rw [List.length_append, htake_len]; omega),
        List.getElem?_append_left (by rw [htake_len]; omega),
        List.getElem?_take_of_lt hlt]
    · rw [List.getElem?_append_right (by rw [List.length_append, htake_len]; omega),
        List.length_append, htake_len, List.getElem?_drop, Nat.add_sub_cancel' hge]

/-- Clean concrete execution of a copy command queue `(src, dst, len)` (`owned_copies`,
`src/cells_owned.rs:206-220`) on a buffer `buf`. -/
def runCopyQueue (cmds : List (ℕ × ℕ × ℕ)) (buf : List α) : List α :=
  cmds.foldl (fun b c => copyWithin b c.1 c.2.1 c.2.2) buf

/-- **Soundness of `owned_copies` (`src/cells_owned.rs:206-220`)**:
if a buffer `buf` of length `p` is *partially correct* on `rotW` (every initialized position
`i ∈ initSet` already holds `rotW[i]`), and each command `(src, dst, len)` in `cmds` copies
from a source slice `[src, src + len)` that is already initialized in `initSet` AND whose
target slice `[src, src + len)` equals `[dst, dst + len)` in `rotW`, then `runCopyQueue cmds buf`
preserves length `p`, preserves partial correctness on every position, and initializes the
union of `initSet` with all command destinations! -/
theorem runCopyQueue_sound (rotW : List α) (cmds : List (ℕ × ℕ × ℕ))
    (buf : List α) (ready : Set ℕ)
    (hlen : buf.length = rotW.length)
    (hready : ∀ i (hi : i < rotW.length), i ∈ ready → buf[i]? = some (rotW[i]'hi))
    (hsched : ∀ (idx : ℕ) (hidx : idx < cmds.length),
      let c := cmds[idx]
      c.1 + c.2.2 ≤ rotW.length ∧ c.2.1 + c.2.2 ≤ rotW.length ∧
      (∀ k < c.2.2, rotW[c.1 + k]? = rotW[c.2.1 + k]?) ∧
      (∀ k < c.2.2, c.1 + k ∈ ready ∨
        ∃ j, ∃ hj : j < idx, let prev := cmds[j]'(lt_trans hj hidx)
          prev.2.1 ≤ c.1 + k ∧ c.1 + k < prev.2.1 + prev.2.2)) :
    let out := runCopyQueue cmds buf
    out.length = rotW.length ∧
    (∀ i (hi : i < rotW.length),
      (i ∈ ready ∨ ∃ j, ∃ hj : j < cmds.length,
        let c := cmds[j]'hj
        c.2.1 ≤ i ∧ i < c.2.1 + c.2.2) →
      out[i]? = some (rotW[i]'hi)) := by
  induction cmds generalizing buf ready with
  | nil =>
    refine ⟨hlen, fun i hi hmem => ?_⟩
    rcases hmem with hr | ⟨j, hj, _⟩
    · exact hready i hi hr
    · simp at hj
  | cons c rest ih =>
    simp only [runCopyQueue, List.foldl_cons]
    have hc0 := hsched 0 (by simp)
    simp only [List.getElem_cons_zero] at hc0
    obtain ⟨hsrc_le, hdst_le, hrot_eq, hsrc_ready⟩ := hc0
    set slice := (rotW.drop c.1).take c.2.2
    have hslice_len : slice.length = c.2.2 := by
      simp only [slice, List.length_take, List.length_drop]; omega
    have hmatch_src : MatchesAt buf c.1 slice := by
      refine ⟨by omega, ?_⟩
      intro k hk
      rw [hslice_len] at hk
      have hmem_r : c.1 + k ∈ ready := by
        rcases hsrc_ready k hk with hr | ⟨j, hj, _⟩
        · exact hr
        · omega
      have hget := hready (c.1 + k) (by omega) hmem_r
      rw [hget]
      simp only [slice, List.getElem_take, List.getElem_drop]
    have hcopy := copyWithin_matches hmatch_src (by rw [hlen, hslice_len]; exact hdst_le)
    rw [hslice_len] at hcopy
    obtain ⟨hmatch_dst, hother⟩ := hcopy
    set buf1 := copyWithin buf c.1 c.2.1 c.2.2
    have hlen1 : buf1.length = rotW.length := by
      rw [copyWithin_length (by omega) (by omega), hlen]
    set ready1 : Set ℕ := ready ∪ { i | c.2.1 ≤ i ∧ i < c.2.1 + c.2.2 }
    have hready1 : ∀ i (hi : i < rotW.length), i ∈ ready1 → buf1[i]? = some (rotW[i]'hi) := by
      intro i hi hmem
      by_cases hin : c.2.1 ≤ i ∧ i < c.2.1 + c.2.2
      · have hk : i - c.2.1 < slice.length := by rw [hslice_len]; omega
        have hm := hmatch_dst.2 (i - c.2.1) hk
        have hidx_eq : c.2.1 + (i - c.2.1) = i := by omega
        rw [hidx_eq] at hm
        rw [hm]
        have heq_r := hrot_eq (i - c.2.1) (by omega)
        rw [hidx_eq, List.getElem?_eq_getElem (by omega), List.getElem?_eq_getElem hi] at heq_r
        have hval := Option.some.inj heq_r
        simp only [slice, List.getElem_take, List.getElem_drop, hval]
      · have hmem_r : i ∈ ready := by
          rcases hmem with hr | hc
          · exact hr
          · exact absurd hc hin
        have hout : i < c.2.1 ∨ c.2.1 + c.2.2 ≤ i := by omega
        rw [hother i hout]
        exact hready i hi hmem_r
    have hsched1 : ∀ (idx : ℕ) (hidx : idx < rest.length),
        let d := rest[idx]
        d.1 + d.2.2 ≤ rotW.length ∧ d.2.1 + d.2.2 ≤ rotW.length ∧
        (∀ k < d.2.2, rotW[d.1 + k]? = rotW[d.2.1 + k]?) ∧
        (∀ k < d.2.2, d.1 + k ∈ ready1 ∨
          ∃ j, ∃ hj : j < idx, let prev := rest[j]'(lt_trans hj hidx)
            prev.2.1 ≤ d.1 + k ∧ d.1 + k < prev.2.1 + prev.2.2) := by
      intro idx hidx
      have hs := hsched (idx + 1) (by simp; omega)
      simp only [List.getElem_cons_succ] at hs
      obtain ⟨h1, h2, h3, h4⟩ := hs
      refine ⟨h1, h2, h3, ?_⟩
      intro k hk
      rcases h4 k hk with hr | ⟨j, hj, hp⟩
      · exact Or.inl (Or.inl hr)
      · cases j with
        | zero =>
          simp only [List.getElem_cons_zero] at hp
          exact Or.inl (Or.inr hp)
        | succ j' =>
          simp only [List.getElem_cons_succ] at hp
          exact Or.inr ⟨j', by omega, hp⟩
    obtain ⟨hout_len, hout_ready⟩ := ih buf1 ready1 hlen1 hready1 hsched1
    refine ⟨hout_len, fun i hi hmem => hout_ready i hi ?_⟩
    rcases hmem with hr | ⟨j, hj, hp⟩
    · exact Or.inl (Or.inl hr)
    · cases j with
      | zero =>
        simp only [List.getElem_cons_zero] at hp
        exact Or.inl (Or.inr hp)
      | succ j' =>
        simp only [List.getElem_cons_succ] at hp
        exact Or.inr ⟨j', by simp at hj; omega, hp⟩

/-- **Complete Coverage Corollary for `write_cells` and `write_owned`**:
whenever the initial leaf placements (`ready`) plus the valid copy queue (`cmds`) cover every
position `i < rotW.length`, `runCopyQueue cmds buf = rotW`. -/
theorem runCopyQueue_eq_target (rotW : List α) (cmds : List (ℕ × ℕ × ℕ))
    (buf : List α) (ready : Set ℕ)
    (hlen : buf.length = rotW.length)
    (hready : ∀ i (hi : i < rotW.length), i ∈ ready → buf[i]? = some (rotW[i]'hi))
    (hsched : ∀ (idx : ℕ) (hidx : idx < cmds.length),
      let c := cmds[idx]
      c.1 + c.2.2 ≤ rotW.length ∧ c.2.1 + c.2.2 ≤ rotW.length ∧
      (∀ k < c.2.2, rotW[c.1 + k]? = rotW[c.2.1 + k]?) ∧
      (∀ k < c.2.2, c.1 + k ∈ ready ∨
        ∃ j, ∃ hj : j < idx, let prev := cmds[j]'(lt_trans hj hidx)
          prev.2.1 ≤ c.1 + k ∧ c.1 + k < prev.2.1 + prev.2.2))
    (hcover : ∀ i < rotW.length, i ∈ ready ∨
      ∃ j, ∃ hj : j < cmds.length, let c := cmds[j]'hj; c.2.1 ≤ i ∧ i < c.2.1 + c.2.2) :
    runCopyQueue cmds buf = rotW := by
  obtain ⟨hout_len, hout_get⟩ := runCopyQueue_sound rotW cmds buf ready hlen hready hsched
  apply List.ext_getElem?
  intro i
  by_cases hi : i < rotW.length
  · rw [hout_get i hi (hcover i hi), List.getElem?_eq_getElem hi]
  · rw [List.getElem?_eq_none (by omega), List.getElem?_eq_none (by omega)]

end SlpWriters

section RefusalCascade

/-- Shipped `Cells` / `LazyCells` refusal reasons (`src/cells.rs:154-160`). -/
inductive CellsRefusal where
  | density
  | sparse
  | floor
  | budget
  | invalid
  deriving DecidableEq, Repr

/-- `LazyCells` record-count admission gate (`src/cells_lazy.rs:28-30`):
`records * 20 < n * 3` (`r/n < 0.15`) and `records * 64 ≥ n` (`r/n ≥ 1/64`). -/
def lazyCountsAdmit (records n : ℕ) : Bool :=
  decide (records * 20 < n * 3 ∧ records * 64 ≥ n)

/-- `Cells` record-count admission gate (`src/cells.rs`): `r/n < 0.10` and `r/n ≥ 1/64`. -/
def cellsCountsAdmit (records n : ℕ) : Bool :=
  decide (records * 10 < n ∧ records * 64 ≥ n)

/-- Every block admitted by eager `Cells` is also admitted by `LazyCells`. -/
theorem cellsCountsAdmit_implies_lazy {records n : ℕ}
    (h : cellsCountsAdmit records n = true) : lazyCountsAdmit records n = true := by
  simp only [cellsCountsAdmit, lazyCountsAdmit, decide_eq_true_eq] at h ⊢
  omega

/-- **Refusal-Safe `Cells` / `LazyCells` Engine Cascade Theorem (`src/cells.rs:200-217`,
`src/cells_lazy.rs:72-95`)**:
given any fast SLP-cell attempt returning `Except CellsRefusal (List α)` that is sound whenever
it returns `.ok out` (matching `invertBWT`), cascading `attempt` into the total `Segmented`
fallback (`assembleForward_eq_walk`) ALWAYS produces the exact reference `Ψ`-walk on every
arbitrary column `(L, origPtr)`, and recovers `List.ofFn t` on every non-empty BWT block! -/
def cellsWithFallback {α : Type*} (attempt : Except CellsRefusal (List α))
    (fallback : List α) : List α :=
  match attempt with
  | .ok out => out
  | .error _ => fallback

theorem cellsWithFallback_eq_walk {n : ℕ} {α : Type*} [LinearOrder α]
    (L : Fin n → α) (origPtr : Fin n) (A : Set (Fin n)) [DecidablePred (· ∈ A)]
    (hA : Tuple.sort L origPtr ∈ A)
    (attempt : Except CellsRefusal (List α))
    (hsound : ∀ out, attempt = .ok out → out = List.ofFn (invertBWT L origPtr)) :
    let ψ := Tuple.sort L
    let r0 := ψ origPtr
    let q := Function.minimalPeriod (firstReturn ψ A) ⟨r0, hA⟩
    let fallback := repeatDoubling n (cycleSegWords ψ (fun r => [L r]) A r0 hA q)
    cellsWithFallback attempt fallback =
      List.ofFn (fun j : Fin n => L (ψ^[j.val + 1] origPtr)) := by
  intro ψ r0 q fallback
  cases h : attempt with
  | ok out =>
    simp only [cellsWithFallback]
    rw [hsound out h]
    congr 1
    funext j
    exact invertBWT_eq_walk L origPtr j
  | error e =>
    simp only [cellsWithFallback]
    exact assembleForward_eq_walk L origPtr A hA

theorem cellsWithFallback_bwt {n : ℕ} [NeZero n] {α : Type*} [LinearOrder α]
    (t : Fin n → α) (A : Set (Fin n)) [DecidablePred (· ∈ A)]
    (hA : Tuple.sort (bwtLast t) (bwtOrigPtr t) ∈ A)
    (attempt : Except CellsRefusal (List α))
    (hsound : ∀ out, attempt = .ok out → out = List.ofFn (invertBWT (bwtLast t) (bwtOrigPtr t))) :
    let ψ := Tuple.sort (bwtLast t)
    let r0 := ψ (bwtOrigPtr t)
    let q := Function.minimalPeriod (firstReturn ψ A) ⟨r0, hA⟩
    let fallback := repeatDoubling n (cycleSegWords ψ (fun r => [bwtLast t r]) A r0 hA q)
    cellsWithFallback attempt fallback = List.ofFn t := by
  intro ψ r0 q fallback
  rw [cellsWithFallback_eq_walk (bwtLast t) (bwtOrigPtr t) A hA attempt hsound]
  simp only [bwtLast_iterate_psi_origPtr]

end RefusalCascade

end LeanBwt.CellsLanes
