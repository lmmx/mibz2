/-!
# R7 pair-quotient-induction: an exact pair quotient leaves right-end elimination unchanged

Core Lean 4.37.1, no imports beyond the prelude. The state and the step are copied verbatim from
`research/lean-bwt/LeanBwt/WordIETMirror.lean` (the Mathlib-free mirror of `LeanBwt.WordIET.step`,
bridged to it by `AnnealBridge.mirror_step_represents`), with the byte word generalised to any type.

**Pair quotient.** A pairing involution T on [0, M) whose 2-orbits are adjacent pairs commutes with an
interval exchange exactly when every piece's top and bottom intervals are unions of T-pairs and T-pairs
map to T-pairs. With the global pairing (2k, 2k+1) that is: all positions and widths even. The quotient
by T is then the same two orders of the same labels with every width halved, i.e. the arena is
`scale 2 q` for its quotient `q`. (A pairing whose pairs lie inside pieces fixes every piece setwise,
so it acts trivially on labels: the quotient cannot pair two pieces.)

**Theorems.**
- `step_scale`: for k > 0, one elimination step commutes with scaling every width by k
  (same tails, same case, same node moved, same word joined, widths scaled).
- `elimLoop_scale`: the fuel-bounded loop to target k * t from the scaled state is the scaled loop to t.
- `trace_scale`: the case sequence (self/botWins/topWins/equal, per step) is identical.
- `pair_quotient_trace`: an exactly paired arena (st = scale 2 q) has exactly its quotient's trace,
  hence the same number of steps and the same final words. No comparison-based right-end induction
  gains a step from the quotient.
-/

namespace PairQuotient

def nth? {α : Type} : List α → Nat → Option α
  | [], _ => none
  | x :: _, 0 => some x
  | _ :: xs, n + 1 => nth? xs n

def listTail (L : List Nat) : Nat :=
  match L with
  | [] => 0
  | _ =>
    match nth? L (L.length - 1) with
    | some u => u
    | none => 0

def dropLast : List Nat → List Nat
  | [] => []
  | [_] => []
  | u :: us => u :: dropLast us

def insertAfter (anchor ins : Nat) : List Nat → List Nat
  | [] => []
  | u :: us => if u = anchor then u :: ins :: us else u :: insertAfter anchor ins us

def replaceFirst (old new : Nat) : List Nat → List Nat
  | [] => []
  | u :: us => if u = old then new :: us else u :: replaceFirst old new us

def updateFn {α : Type} (f : Nat → α) (k : Nat) (v : α) : Nat → α :=
  fun u => if u = k then v else f u

structure WordIET (β : Type) where
  side0 : List Nat
  side1 : List Nat
  width : Nat → Nat
  word  : Nat → List β

variable {β : Type}

def WordIET.listWidth (st : WordIET β) : List Nat → Nat
  | [] => 0
  | u :: us => st.width u + st.listWidth us

def WordIET.totalWidth (st : WordIET β) : Nat :=
  st.listWidth st.side0

/-- One step of right-end elimination (verbatim `WordIETMirror.WordIET.step`). -/
def WordIET.step (st : WordIET β) : WordIET β :=
  let x := listTail st.side0
  let y := listTail st.side1
  let aw := st.width x
  let bw := st.width y
  if x = 0 ∨ y = 0 then
    st
  else if x = y then
    { st with
      side0 := dropLast st.side0
      side1 := dropLast st.side1 }
  else
    let joined := st.word x ++ st.word y
    if aw < bw then
      { side0 := insertAfter y x (dropLast st.side0)
        side1 := st.side1
        width := updateFn st.width y (bw - aw)
        word  := updateFn st.word x joined }
    else if bw < aw then
      { side0 := st.side0
        side1 := insertAfter x y (dropLast st.side1)
        width := updateFn st.width x (aw - bw)
        word  := updateFn st.word y joined }
    else
      { side0 := replaceFirst y x (dropLast st.side0)
        side1 := dropLast st.side1
        width := st.width
        word  := updateFn st.word x joined }

def WordIET.elimLoop (target : Nat) : Nat → WordIET β → WordIET β
  | 0, st => st
  | fuel + 1, st =>
    if st.totalWidth ≤ target then st
    else WordIET.elimLoop target fuel st.step

/-- Case of the next step: 0 idle, 1 selfClose, 2 botWins (aw < bw), 3 topWins, 4 equal. -/
def WordIET.kind (st : WordIET β) : Nat :=
  let x := listTail st.side0
  let y := listTail st.side1
  if x = 0 ∨ y = 0 then 0
  else if x = y then 1
  else if st.width x < st.width y then 2
  else if st.width y < st.width x then 3
  else 4

/-- The case sequence of the loop (one entry per executed step). -/
def WordIET.trace (target : Nat) : Nat → WordIET β → List Nat
  | 0, _ => []
  | fuel + 1, st =>
    if st.totalWidth ≤ target then []
    else st.kind :: WordIET.trace target fuel st.step

/-- Scale every width by k (the arena of which `st` is the k-quotient). -/
def WordIET.scale (k : Nat) (st : WordIET β) : WordIET β :=
  { st with width := fun u => k * st.width u }

theorem listWidth_scale (k : Nat) (st : WordIET β) (l : List Nat) :
    (st.scale k).listWidth l = k * st.listWidth l := by
  induction l with
  | nil => simp [WordIET.listWidth]
  | cons u us ih =>
    simp only [WordIET.listWidth]
    rw [ih]
    simp [WordIET.scale, Nat.mul_add]

theorem totalWidth_scale (k : Nat) (st : WordIET β) :
    (st.scale k).totalWidth = k * st.totalWidth := by
  simp only [WordIET.totalWidth]
  have : (st.scale k).side0 = st.side0 := rfl
  rw [this, listWidth_scale]

theorem kind_scale (k : Nat) (hk : 0 < k) (st : WordIET β) :
    (st.scale k).kind = st.kind := by
  cases st with
  | mk s0 s1 w wd =>
    simp only [WordIET.kind, WordIET.scale]
    by_cases h0 : listTail s0 = 0 ∨ listTail s1 = 0
    · simp [h0]
    · by_cases hxy : listTail s0 = listTail s1
      · simp [hxy]
      · by_cases hlt : w (listTail s0) < w (listTail s1)
        · have h' : k * w (listTail s0) < k * w (listTail s1) := (Nat.mul_lt_mul_left hk).2 hlt
          simp [h0, hxy, hlt, h']
        · have h' : ¬ k * w (listTail s0) < k * w (listTail s1) :=
            fun h => hlt ((Nat.mul_lt_mul_left hk).1 h)
          by_cases hgt : w (listTail s1) < w (listTail s0)
          · have h'' : k * w (listTail s1) < k * w (listTail s0) := (Nat.mul_lt_mul_left hk).2 hgt
            simp [h0, hxy, hlt, h', hgt, h'']
          · have h'' : ¬ k * w (listTail s1) < k * w (listTail s0) :=
              fun h => hgt ((Nat.mul_lt_mul_left hk).1 h)
            simp [h0, hxy, hlt, h', hgt, h'']

theorem step_scale (k : Nat) (hk : 0 < k) (st : WordIET β) :
    (st.scale k).step = st.step.scale k := by
  cases st with
  | mk s0 s1 w wd =>
    simp only [WordIET.step, WordIET.scale]
    by_cases h0 : listTail s0 = 0 ∨ listTail s1 = 0
    · simp [h0]
    · by_cases hxy : listTail s0 = listTail s1
      · have h1 : ¬ listTail s1 = 0 := fun h => h0 (Or.inr h)
        simp [hxy, h1]
      · by_cases hlt : w (listTail s0) < w (listTail s1)
        · have h' : k * w (listTail s0) < k * w (listTail s1) := (Nat.mul_lt_mul_left hk).2 hlt
          simp only [h0, hxy, hlt, h', ite_true, ite_false]
          congr 1
          funext u
          simp only [updateFn]
          split <;> simp [Nat.mul_sub]
        · have h' : ¬ k * w (listTail s0) < k * w (listTail s1) :=
            fun h => hlt ((Nat.mul_lt_mul_left hk).1 h)
          by_cases hgt : w (listTail s1) < w (listTail s0)
          · have h'' : k * w (listTail s1) < k * w (listTail s0) := (Nat.mul_lt_mul_left hk).2 hgt
            simp only [h0, hxy, hlt, h', hgt, h'', ite_true, ite_false]
            congr 1
            funext u
            simp only [updateFn]
            split <;> simp [Nat.mul_sub]
          · have h'' : ¬ k * w (listTail s1) < k * w (listTail s0) :=
              fun h => hgt ((Nat.mul_lt_mul_left hk).1 h)
            simp only [h0, hxy, hlt, h', hgt, h'', ite_false]

theorem elimLoop_scale (k : Nat) (hk : 0 < k) (target fuel : Nat) (st : WordIET β) :
    WordIET.elimLoop (k * target) fuel (st.scale k) = (WordIET.elimLoop target fuel st).scale k := by
  induction fuel generalizing st with
  | zero => simp [WordIET.elimLoop]
  | succ f ih =>
    simp only [WordIET.elimLoop]
    rw [totalWidth_scale]
    by_cases hle : st.totalWidth ≤ target
    · have : k * st.totalWidth ≤ k * target := Nat.mul_le_mul_left k hle
      simp [hle, this]
    · have : ¬ k * st.totalWidth ≤ k * target := fun h => hle ((Nat.mul_le_mul_left_iff hk).1 h)
      simp only [hle, this, ite_false]
      rw [step_scale k hk, ih]

theorem trace_scale (k : Nat) (hk : 0 < k) (target fuel : Nat) (st : WordIET β) :
    WordIET.trace (k * target) fuel (st.scale k) = WordIET.trace target fuel st := by
  induction fuel generalizing st with
  | zero => simp [WordIET.trace]
  | succ f ih =>
    simp only [WordIET.trace]
    rw [totalWidth_scale]
    by_cases hle : st.totalWidth ≤ target
    · have : k * st.totalWidth ≤ k * target := Nat.mul_le_mul_left k hle
      simp [hle, this]
    · have : ¬ k * st.totalWidth ≤ k * target := fun h => hle ((Nat.mul_le_mul_left_iff hk).1 h)
      simp only [hle, this, ite_false]
      rw [kind_scale k hk, step_scale k hk, ih]

/-- An exactly paired arena (every width even: `st = q.scale 2`) is eliminated with exactly its
pair quotient's case sequence; its final state is the quotient's final state with widths doubled
(same orders, same words). Steps are equal: the pair quotient saves no step. -/
theorem pair_quotient_trace (q : WordIET β) (target fuel : Nat) :
    WordIET.trace (2 * target) fuel (q.scale 2) = WordIET.trace target fuel q ∧
    WordIET.elimLoop (2 * target) fuel (q.scale 2) = (WordIET.elimLoop target fuel q).scale 2 :=
  ⟨trace_scale 2 (by decide) target fuel q, elimLoop_scale 2 (by decide) target fuel q⟩

/-- Words are untouched by scaling: the final words of the paired arena equal the quotient's. -/
theorem pair_quotient_words (q : WordIET β) (target fuel : Nat) :
    (WordIET.elimLoop (2 * target) fuel (q.scale 2)).word = (WordIET.elimLoop target fuel q).word := by
  rw [elimLoop_scale 2 (by decide)]
  rfl

end PairQuotient
