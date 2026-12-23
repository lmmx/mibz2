import Std

/-! Adaptive probes and bounded writes. Cells can be bits, words or lines.
The observation includes errors. No state or time bound between probes. -/
set_option autoImplicit false
namespace Floor

variable {I V O : Type}

inductive Tree (I V O : Type) where
  | stop (o : O)
  | ask (i : I) (next : V → Tree I V O)

def run : Tree I V O → (I → V) → List I × O
  | .stop o, _ => ([], o)
  | .ask i next, x =>
    let r := run (next (x i)) x
    (i :: r.1, r.2)

def Correct (d : Tree I V O) (spec : (I → V) → O) :=
  ∀ x, (run d x).2 = spec x

def Cert (spec : (I → V) → O) (x : I → V) (q : List I) :=
  ∀ y, (∀ i ∈ q, y i = x i) → spec y = spec x

theorem replay (d : Tree I V O) (x y : I → V)
    (h : ∀ i ∈ (run d x).1, y i = x i) : run d y = run d x := by
  induction d with
  | stop => rfl
  | ask i k ih =>
    simp only [run, List.mem_cons] at h
    simp only [run, h i (.inl rfl), ih (x i) (fun j hj => h j (.inr hj))]

variable {d : Tree I V O} {spec : (I → V) → O}

theorem necessary (ok : Correct d spec) (x : I → V) :
    Cert spec x (run d x).1 := by
  intro y h
  rw [← ok y, ← ok x, replay d x y h]

/-- Sufficiency on one input. No uniform claim about the optimal tree on all inputs. -/
def guard [DecidableEq V] (d : Tree I V O) (x : I → V) (o : O) : List I → Tree I V O
  | [] => .stop o
  | i :: q => .ask i fun v => if v = x i then guard d x o q else d

theorem attainable [DecidableEq V] (ok : Correct d spec) (x : I → V) (q : List I)
    (c : Cert spec x q) :
    ∃ t, Correct t spec ∧ (run t x).1 = q := by
  refine ⟨guard d x (spec x) q, ?_, ?_⟩
  · intro y
    suffices h : (run (guard d x (spec x) q) y).2 = spec y ∨
        ((run (guard d x (spec x) q) y).2 = spec x ∧ ∀ i ∈ q, y i = x i) by
      exact h.elim id fun p => p.1.trans (c y p.2).symm
    clear c
    induction q with
    | nil => simp [guard, run]
    | cons i q ih =>
      by_cases e : y i = x i
      · simp [guard, run, e] at *
        exact ih
      · simp [guard, run, e, ok y]
  · clear c
    induction q <;> simp_all [guard, run]

/-- List of alternatives, each with a different observation. Their edit supports
are pairwise disjoint. Repeated reads are charged, but cannot help. -/
theorem packing [DecidableEq I] (ok : Correct d spec) (x : I → V) (ys : List (I → V))
    (bad : ∀ y ∈ ys, spec y ≠ spec x)
    (sep : ys.Pairwise fun y z => ∀ i, y i ≠ x i → z i = x i) :
    ys.length ≤ (run d x).1.length := by
  suffices h : ∀ q : List I, (∀ y ∈ ys, ∃ i ∈ q, y i ≠ x i) → ys.length ≤ q.length by
    apply h
    intro y hy
    apply Classical.byContradiction
    intro hn
    exact bad y hy (necessary ok x y (fun i hi => Classical.byContradiction fun ne => hn ⟨i, hi, ne⟩))
  clear bad
  induction ys with
  | nil => simp
  | cons y ys ih =>
    obtain ⟨apart, rest⟩ := List.pairwise_cons.mp sep
    intro q hit
    obtain ⟨i, hi, diff⟩ := hit y (by simp)
    have bound := ih rest (q.erase i) (by
      intro z hz
      obtain ⟨j, hj, ne⟩ := hit z (by simp [hz])
      have dis : j ≠ i := by
        intro eq
        subst j
        exact ne (apart z hz i diff)
      exact ⟨j, (List.mem_erase_of_ne dis).mpr hj, ne⟩)
    rw [List.length_erase_of_mem hi] at bound
    have := List.length_pos_of_mem hi
    simp only [List.length_cons]
    omega

/-- Delivery is an append trace with at most w bytes per event. -/
theorem delivery {B : Type} {w : Nat} (hw : 0 < w) (writes : List (List B))
    (cap : ∀ u ∈ writes, u.length ≤ w) :
    (writes.flatten.length + w - 1) / w ≤ writes.length := by
  apply (Nat.div_le_iff_le_mul hw).mpr
  suffices h : writes.flatten.length ≤ writes.length * w by omega
  induction writes with
  | nil => simp
  | cons u us ih =>
    simp only [List.flatten_cons, List.length_append, List.length_cons, Nat.succ_mul]
    have := cap u (by simp)
    have := ih (fun v hv => cap v (by simp [hv]))
    omega

theorem deliverable {B : Type} {w : Nat} (bs : List B) (k : Nat)
    (room : bs.length ≤ k * w) :
    ∃ writes : List (List B), writes.flatten = bs ∧
      (∀ u ∈ writes, u.length ≤ w) ∧ writes.length ≤ k := by
  induction k generalizing bs with
  | zero =>
    simp at room
    exact ⟨[], by simp [room]⟩
  | succ k ih =>
    rw [Nat.succ_mul] at room
    obtain ⟨ws, a, b, c⟩ := ih (bs.drop w) (by rw [List.length_drop]; omega)
    refine ⟨bs.take w :: ws, by simp [a], ?_, by simpa using c⟩
    intro u hu
    rcases List.mem_cons.mp hu with rfl | h
    · rw [List.length_take]; exact Nat.min_le_left _ _
    · exact b u h

theorem exactWrites {B : Type} {w : Nat} (hw : 0 < w) (bs : List B) :
    ∃ writes : List (List B), writes.flatten = bs ∧
      (∀ u ∈ writes, u.length ≤ w) ∧ writes.length = (bs.length + w - 1) / w := by
  let k := (bs.length + w - 1) / w
  have room : bs.length ≤ k * w := by
    have h := (Nat.div_le_iff_le_mul (x := bs.length + w - 1) (y := k) hw).mp (Nat.le_refl k)
    omega
  obtain ⟨ws, a, b, c⟩ := deliverable bs k room
  have low := delivery hw ws b
  rw [a] at low
  exact ⟨ws, a, b, Nat.le_antisymm c low⟩

def flip (x : Nat → Bool) (i j : Nat) := if j = i then !x j else x j

theorem requiredBits {f : (Nat → Bool) → O} {t : Tree Nat Bool O}
    (ok : Correct t f) (x : Nat → Bool) (n : Nat)
    (diff : ∀ i : Fin n, f (flip x i) ≠ f x) :
    (List.range n) ⊆ (run t x).1 := by
    intro i hi
    apply Classical.byContradiction
    intro miss
    apply diff ⟨i, List.mem_range.mp hi⟩
    apply necessary ok x
    intro j hj
    exact ite_eq_right (show j ≠ i from fun e => miss (e ▸ hj))

/-- Fix everything except a checked field, e.g. a 32-bit stored CRC.
A successful parse accepts precisely its expected bits. -/
theorem checkedField {f : (Nat → Bool) → O} {t : Tree Nat Bool O}
    (ok : Correct t f) (x : Nat → Bool) (n : Nat) (accepted : O → Prop)
    (check : ∀ y, accepted (f y) ↔ ∀ i ∈ List.range n, y i = x i)
    (same : ∀ y, accepted (f y) → f y = f x) :
    (List.range n) ⊆ (run t x).1 ∧
    ∃ u, Correct u f ∧ (run u x).1 = List.range n := by
  constructor
  · apply requiredBits ok
    intro i eq
    have pass : accepted (f (flip x i)) := by
      rw [eq]
      exact (check x).mpr fun _ _ => rfl
    have contra := (check _).mp pass i (List.mem_range.mpr i.isLt)
    simp [flip] at contra
  · exact attainable ok x _ fun y h => same y ((check y).mpr h)

/-- An EOB substitution followed by a set bit. The local syntactic
premise is that the parser at this boundary accepts an EOB only if
the following marker begins with zero. -/
theorem eobHit {f : (Nat → Bool) → O} {t : Tree Nat Bool O}
    (ok : Correct t f) (x : Nat → Bool) (a len : Nat) (code : Nat → Bool)
    (accepted : O → Prop) (pass : accepted (f x))
    (syntaxLaw : ∀ y, (∀ i, i < a → y i = x i) →
      (∀ j, j < len → y (a+j) = code j) → accepted (f y) → y (a+len) = false) :
    ∃ i ∈ (run t x).1, a ≤ i ∧ i ≤ a + len := by
  let y := fun i => if i < a then x i else if i < a + len then code (i-a)
                    else if i = a + len then true else x i
  apply Classical.byContradiction
  intro miss
  have eq := necessary ok x y (by
    intro i hi
    have h : ¬ (a ≤ i ∧ i ≤ a + len) := fun e => miss ⟨i, hi, e⟩
    unfold y
    by_cases lt : i < a
    · simp [lt]
    · simp [lt, show ¬i < a + len by omega, show i ≠ a + len by omega])
  have fail := syntaxLaw y (fun i hi => by simp [y, hi])
    (fun j hj => by simp [y, hj, show ¬ a+j < a by omega]) (eq.symm ▸ pass)
  simp [y, show ¬ a+len < a by omega] at fail

/- Unary block, canonical lengths [1,2,2]. Count zeros in the column up to
EOB or overflow. The fixed suffix starts with the zero high bit of EOS.
Option.none means rejection or exhausted fuel. -/
def unary (x : Nat → Bool) : Nat → Nat → Nat → Nat → Option Nat
  | 0, _, _, _ => none
  | fuel + 1, p, weight, n =>
    if n > 100000 then none
    else if !x p then unary x fuel (p+1) (2*weight) (n+weight)
    else if !x (p+1) then unary x fuel (p+2) (2*weight) (n+2*weight)
    else if n % 5 = 4 then none else some (4 * (n / 5) + n % 5)

def hard (i : Nat) := i == 16 || i == 17
def lengthObs (x : Nat → Bool) := unary x 19 0 1 0

set_option maxRecDepth 4096 in
theorem allFlips : lengthObs hard = some 52428 ∧
    ∀ i : Fin 18, lengthObs (flip hard i) ≠ lengthObs hard := by decide +kernel

/-- A full decoder may also reject for framing/CRC. Only the unedited
case needs to succeed. Project all other observable results to lengths. -/
theorem everyBit {f : (Nat → Bool) → O} {t : Tree Nat Bool O}
    (ok : Correct t f) (project : O → Option Nat)
    (accept : project (f hard) = some 52428)
    (refineFlip : ∀ i : Fin 18, project (f (flip hard i)) = none ∨
      project (f (flip hard i)) = lengthObs (flip hard i)) :
    List.range 18 ⊆ (run t hard).1 := by
  apply requiredBits ok
  intro i eq
  have h := refineFlip i
  rw [eq, accept] at h
  exact allFlips.2 i (h.resolve_left (by simp) |>.symm.trans allFlips.1.symm)

end Floor
