import Std

/-!
Exact laws for the three coordinate changes in this experiment.
The stable-order premise is the forward version of LeanBwt.lf_lt_lf_iff.
Everything here uses only Std. The model permits arbitrary last columns,
disconnected cycles and visits after the first return.
-/
set_option autoImplicit false

namespace TextAnchors

def walk {α : Type} (f : α → α) : Nat → α → α
  | 0, x => x
  | n+1, x => walk f n (f x)

theorem step_last {α : Type} (f : α → α) (n : Nat) (x : α) :
    walk f (n+1) x = f (walk f n x) := by
  induction n generalizing x with
  | zero => rfl
  | succ n ih => exact ih (f x)

theorem walk_add {α : Type} (f : α → α) (a b : Nat) (x : α) :
    walk f (a+b) x = walk f b (walk f a x) := by
  induction b with
  | zero => rfl
  | succ b ih =>
    rw [← Nat.add_assoc, step_last, ih, step_last]

theorem sampled {α : Type} (f : α → α) (t q j : Nat) (x : α) :
    walk f j (walk (walk f t) q x) = walk f (q*t+j) x := by
  have grid : walk (walk f t) q x = walk f (q*t) x := by
    induction q with
    | zero => simp only [Nat.zero_mul, walk]
    | succ q ih => rw [step_last, ih, Nat.succ_mul, walk_add]
  rw [grid, walk_add]

theorem walk_undo {α : Type} (f g : α → α) (undo : ∀ y, g (f y) = y)
    (a : Nat) (x : α) : walk g a (walk f a x) = x := by
  induction a with
  | zero => rfl
  | succ a ih =>
    rw [step_last f, walk, undo, ih]

section Column
variable {n : Nat} (P : Fin n → Fin n) (L : Fin n → Nat)

/-- The stable sort of the last column gives the forward permutation P. -/
def Stable : Prop :=
  ∀ x y, x.val < y.val ↔
    L (P x) < L (P y) ∨ (L (P x) = L (P y) ∧ (P x).val < (P y).val)

def Adj (x y : Fin n) : Prop := x.val + 1 = y.val

theorem pull_adj (hs : Stable P L) {x y : Fin n}
    (hc : L (P x) = L (P y)) (h : Adj (P x) (P y)) : Adj x y := by
  unfold Adj at *
  have hxy := (hs x y).mpr (Or.inr ⟨hc, by omega⟩)
  by_cases h1 : x.val + 1 = y.val
  · exact h1
  let z : Fin n := ⟨x.val+1, by omega⟩
  have hxz := (hs x z).mp (by dsimp [z]; omega)
  have hzy := (hs z y).mp (by dsimp [z]; omega)
  omega

/-- Equal k-symbol output, starting with the byte emitted on the very
first step, even if k is greater than the length of the marked orbit. -/
def Same : Nat → Fin n → Fin n → Prop
  | 0, _, _ => True
  | k+1, x, y => L (P x) = L (P y) ∧ Same k (P x) (P y)

def Joined (k : Nat) (y : Fin n) : Prop :=
  ∃ x, Adj x y ∧ Same P L k x y ∧ Adj (walk P k x) (walk P k y)

def Cut (k : Nat) (y : Fin n) : Prop := ¬ Joined P L k y

theorem adjacent_before (hs : Stable P L) {k : Nat} {x y : Fin n}
    (words : Same P L k x y) (h : Adj (walk P k x) (walk P k y)) : Adj x y := by
  induction k generalizing x y with
  | zero => exact h
  | succ k ih =>
    rw [Same] at words
    exact pull_adj P L hs words.1 (ih words.2 h)

theorem joined_succ (hs : Stable P L) (k : Nat) (y : Fin n) :
    Joined P L (k+1) y ↔ Joined P L 1 y ∧ Joined P L k (P y) := by
  constructor
  · rintro ⟨x, a, w, e⟩
    rw [Same] at w
    have adj := adjacent_before P L hs w.2 e
    exact ⟨⟨x, a, ⟨w.1, trivial⟩, adj⟩, ⟨P x, adj, w.2, e⟩⟩
  · rintro ⟨⟨x, a, w, ex⟩, ⟨z, b, u, ez⟩⟩
    have eq : z = P x := by
      change Adj (P x) (P y) at ex
      unfold Adj at *
      apply Fin.ext
      omega
    subst z
    change L (P x) = L (P y) ∧ True at w
    exact ⟨x, a, ⟨w.1, u⟩, ez⟩

/-- The positive horizon is essential. The zero-step translation has
a single component. For positive horizons no separation can heal. -/
theorem cut_iff (hs : Stable P L) {t : Nat} (pos : 0 < t) (y : Fin n) :
    Cut P L t y ↔ ∃ j, j < t ∧ Cut P L 1 (walk P j y) := by
  cases t with
  | zero => omega
  | succ k =>
    induction k generalizing y with
    | zero =>
      constructor
      · exact fun h => ⟨0, by omega, h⟩
      · rintro ⟨j, lt, h⟩
        have eq : j = 0 := by omega
        subst j
        exact h
    | succ k ih =>
      have decomp : Cut P L (k+1+1) y ↔ Cut P L 1 y ∨ Cut P L (k+1) (P y) := by
        unfold Cut
        rw [joined_succ P L hs]
        classical
        by_cases a : Joined P L 1 y <;> simp [a]
      rw [decomp, ih (P y) (by omega)]
      constructor
      · rintro (h | ⟨i, lt, u⟩)
        · exact ⟨0, by omega, h⟩
        · exact ⟨i+1, by omega, u⟩
      · rintro ⟨j, lt, u⟩
        cases j with
        | zero => exact Or.inl u
        | succ j => exact Or.inr ⟨j, by omega, u⟩

/-- D is exactly the LF image of the starts of maximal L-runs. -/
theorem base_cut (hs : Stable P L) (LF : Fin n → Fin n)
    (right : ∀ x, P (LF x) = x) (y : Fin n) :
    Cut P L 1 y ↔ ¬∃ x, Adj x (P y) ∧ L x = L (P y) := by
  unfold Cut
  apply not_congr
  constructor
  · rintro ⟨x, _, w, out⟩
    change L (P x) = L (P y) ∧ True at w
    exact ⟨P x, out, w.1⟩
  · rintro ⟨x, a, w⟩
    have h : L (P (LF x)) = L (P y) := by rw [right, w]
    have b : Adj (P (LF x)) (P y) := by rw [right]; exact a
    exact ⟨LF x, pull_adj P L hs h b, ⟨h, trivial⟩, b⟩

theorem cut_pullback (hs : Stable P L) (LF : Fin n → Fin n)
    (left : ∀ x, LF (P x) = x) (right : ∀ x, P (LF x) = x)
    {t : Nat} (pos : 0 < t) (y : Fin n) :
    Cut P L t y ↔ ∃ d j, j < t ∧ Cut P L 1 d ∧ walk LF j d = y := by
  rw [cut_iff P L hs pos]
  constructor
  · rintro ⟨j, h, u⟩
    exact ⟨_, j, h, u, walk_undo P LF left j y⟩
  · rintro ⟨d, j, h, u, eq⟩
    refine ⟨j, h, ?_⟩
    rw [← eq, walk_undo LF P right]
    exact u

end Column

section Schedule

/-- Endpoints in unrolled time. A comparison with the *last included*
time z avoids the one-step shift in the inverse schedule. -/
def Paired (G B : Int → Int) : Prop := ∀ i z, z < G i ↔ B z < i

theorem of_shared_test (G B : Int → Int) (ok : Int → Int → Prop)
    (go : ∀ i, i < G i) (back : ∀ z, B z < z)
    (f : ∀ i z, i ≤ z → (z < G i ↔ ok i z))
    (b : ∀ i z, i ≤ z → (B z < i ↔ ok i z)) : Paired G B := by
  intro i z
  by_cases h : i ≤ z
  · exact (f i z h).trans (b i z h).symm
  · have := go i
    have := back z
    omega

/-- For both orientations, include the first edge which would violate
the prefix test. hered is the subinterval law on the half-open test. -/
theorem paired_stops {G B : Int → Int} {ok : Int → Int → Prop}
    (hered : ∀ a b c d, a ≤ b → b ≤ c → c ≤ d → ok a d → ok b c)
    (go : ∀ i, i < G i ∧ ok i (G i - 1) ∧ ¬ok i (G i))
    (back : ∀ z, B z < z ∧ ok (B z + 1) z ∧ ¬ok (B z) z) : Paired G B := by
  apply of_shared_test G B ok (fun i => (go i).1) (fun z => (back z).1)
  · intro i z h
    constructor
    · intro lt
      exact hered i i z (G i-1) (by omega) h (by omega) (go i).2.1
    · intro hz
      by_cases lt : z < G i
      · exact lt
      · exact False.elim ((go i).2.2 (hered i i (G i) z (by omega)
          (Int.le_of_lt (go i).1) (by omega) hz))
  · intro i z h
    constructor
    · intro lt
      exact hered (B z+1) i z z (by omega) h (by omega) (back z).2.1
    · intro hz
      by_cases lt : B z < i
      · exact lt
      · exact False.elim ((back z).2.2 (hered i (B z) z z (by omega)
          (Int.le_of_lt (back z).1) (by omega) hz))

/-- Cumulative nonnegative edge costs, e.g. the reciprocal-width toll. -/
def budget (total : Int → Int) (cap goal i j : Int) : Prop :=
  j - i < cap ∧ total j - total i < goal

theorem weighted_pair {G B total : Int → Int} (cap goal : Int)
    (mono : ∀ a b, a ≤ b → total a ≤ total b)
    (go : ∀ i, i < G i ∧ budget total cap goal i (G i - 1) ∧ ¬budget total cap goal i (G i))
    (back : ∀ z, B z < z ∧ budget total cap goal (B z + 1) z ∧ ¬budget total cap goal (B z) z) :
    Paired G B := by
  refine paired_stops ?_ go back
  intro a b c d ab bc cd ok
  have := mono a b ab
  have := mono c d cd
  unfold budget at *
  omega

theorem nondecreasing {G B : Int → Int} (h : Paired G B)
    {i j : Int} (le : i ≤ j) : G i ≤ G j := by
  have b := h j (G j)
  have a := h i (G j)
  omega

theorem compose {G₁ G₂ B₁ B₂ : Int → Int} (f : Paired G₁ B₁) (g : Paired G₂ B₂) :
    Paired (fun x => G₂ (G₁ x)) (fun x => B₁ (B₂ x)) :=
  fun i z => (g (G₁ i) z).trans (f i (B₂ z))

theorem repeat_schedule {G B : Int → Int} (h : Paired G B) (j : Nat) :
    Paired (walk G j) (walk B j) := by
  induction j with
  | zero => exact fun _ _ => Iff.rfl
  | succ j ih =>
    intro i z
    rw [walk, step_last B]
    exact (ih (G i) z).trans (h i (walk B j z))

theorem arrivals {G B : Int → Int} (h : Paired G B) (e i : Int) :
    G i = e ↔ B (e-1) < i ∧ i ≤ B e := by
  have a := h i (e-1)
  have b := h i e
  omega

theorem inverse_schedule {G B : Int → Int} (h : Paired G B) (j : Nat)
    (mark : Int → Prop) (i : Int) :
    (∃ z, mark z ∧ i ≤ z ∧ z < walk G j i) ↔
    (∃ z, mark z ∧ i ≤ z ∧ walk B j z < i) := by
  simp only [repeat_schedule h j _ _]

/-- Interior starts in a sampled tile force the same decision on
their entire prefix class. This step of the lower bound is local. -/
theorem force_prefix {G B : Int → Int} (h : Paired G B)
    (same : Int → Int → Int → Prop)
    (uniform : ∀ i j v, same i j v → i+v < G i → j+v < G j)
    {s i j v : Int} (le : s ≤ i) (inside : i + v < G s)
    (agree : same i j v) : j + v < G j :=
  uniform i j v agree (Int.lt_of_lt_of_le inside (nondecreasing h le))

end Schedule

section Landing

variable {α : Type} (P LF : α → α)

/-- Every possible RLE1 quartet beginning inside a sampled word
flags that actual word, even at a seam or on multiple visits. -/
theorem flag_complete (undo : ∀ x, LF (P x) = x) (key : α → Nat)
    (hit : α → Prop) {h j t : Nat} (lt : j < t) (p : α)
    (starts : hit (walk P (h+j) p)) :
    ∃ u v, hit u ∧ v < t ∧ key (walk LF v u) = key (walk P h p) := by
  refine ⟨_, j, starts, lt, ?_⟩
  rw [walk_add, walk_undo P LF undo]

/-- Count-position edits give each input position an independent
nonnegative width. A zero count can give an empty destination slice. -/
def extent (width : Nat → Nat) (start : Nat) : Nat → Nat
  | 0 => 0
  | k+1 => extent width start k + width (start+k)

theorem landing (w : Nat → Nat) (s k : Nat) :
    extent w 0 (s+k) = extent w 0 s + extent w s k := by
  induction k with
  | zero => rfl
  | succ k ih =>
    change extent w 0 (s+k) + w (0+(s+k)) =
      extent w 0 s + (extent w s k + w (s+k))
    rw [Nat.zero_add, ih, Nat.add_assoc]

theorem disjoint (w : Nat → Nat) (s k u : Nat) (le : s + k ≤ u) :
    extent w 0 s + extent w s k ≤ extent w 0 u := by
  rw [← landing]
  have e := landing w (s+k) (u - (s+k))
  rw [Nat.add_sub_of_le le] at e
  omega

end Landing
section Gaps

theorem gap_chord (a u v g : Nat) :
    v * min a g + u * min (a+u+v) g ≤ (u+v) * min (a+u) g := by
  by_cases h : g ≤ a+u
  · rw [Nat.min_eq_right h, Nat.add_mul, Nat.add_comm (u*g)]
    exact Nat.add_le_add (Nat.mul_le_mul_left _ (Nat.min_le_right _ _))
      (Nat.mul_le_mul_left _ (Nat.min_le_right _ _))
  · rw [Nat.min_eq_left (by omega : a+u ≤ g)]
    calc
      _ ≤ v*a + u*(a+u+v) := Nat.add_le_add
        (Nat.mul_le_mul_left _ (Nat.min_le_left _ _))
        (Nat.mul_le_mul_left _ (Nat.min_le_left _ _))
      _ = _ := by
        simp only [Nat.mul_add, Nat.add_mul]
        rw [Nat.mul_comm v u]
        omega

def support (gs : List Nat) (t : Nat) : Nat :=
  (gs.map (fun g => min t g)).sum

/-- The straight chord is below K, including arbitrarily long gaps. -/
theorem support_chord (gs : List Nat) (a u v : Nat) :
    v * support gs a + u * support gs (a+u+v) ≤ (u+v) * support gs (a+u) := by
  induction gs with
  | nil => simp [support]
  | cons g gs ih =>
    have e (t : Nat) : support (g::gs) t = min t g + support gs t := by
      simp [support]
    rw [e, e, e, Nat.mul_add, Nat.mul_add u, Nat.mul_add (u+v)]
    have h := gap_chord a u v g
    omega

/-- Remove h places at each side of a gap and the cut itself. The
number of disjoint h-windows left pays the positive excess over 3h. -/
theorem uncovered (g h : Nat) (pos : 0 < h) :
    g - min (3*h) g ≤ h * ((g - 2*h - 1) / h) := by
  have m := Nat.mod_lt (g - 2*h - 1) pos
  have e := Nat.mod_add_div (g - 2*h - 1) h
  omega

end Gaps

end TextAnchors

#print axioms TextAnchors.sampled
#print axioms TextAnchors.base_cut
#print axioms TextAnchors.cut_pullback
#print axioms TextAnchors.weighted_pair
#print axioms TextAnchors.inverse_schedule
#print axioms TextAnchors.force_prefix
#print axioms TextAnchors.flag_complete
#print axioms TextAnchors.disjoint
#print axioms TextAnchors.support_chord
#print axioms TextAnchors.uncovered
