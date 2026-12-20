import Floor

/-! The raw column has one independent letter per address. A trace is the
sequence of rows whose L letters are emitted, starting at Ψ(primary).
No single-cycle assumption. -/
set_option autoImplicit false
namespace Bound
open Floor

def Period {A : Type} (t : Nat → A) (n d : Nat) :=
  ∀ i, i + d < n → t i = t (i+d)

structure Orbit {A : Type} (x t : Nat → A) (n : Nat) where
  row : Nat → Nat
  step : Nat → Nat
  cancel : ∀ a b, step a = step b → a = b
  next : ∀ i, row (i+1) = step (row i)
  inRange : ∀ i, i < n → row i < n
  read : ∀ i, i < n → t i = x (row i)

variable {A : Type} {x t : Nat → A} {n q : Nat}

theorem collision (o : Orbit x t n) (i d : Nat) (e : o.row i = o.row (i+d)) :
    Period t n d := by
  have start : o.row 0 = o.row d := by
    induction i with
    | zero => simpa using e
    | succ i ih =>
      rw [Nat.succ_add, o.next, o.next] at e
      exact ih (o.cancel _ _ e)
  intro j hj
  have same : o.row j = o.row (j+d) := by
    induction j with
    | zero => simpa using start
    | succ j ih =>
      rw [Nat.succ_add, o.next, o.next, ih (by omega)]
  rw [o.read j (by omega), o.read _ hj, same]

/-- For every possible letter c, poison all unobserved cells with a
non-c. The first q positions (0 through q-1) must still be
readable from distinct rows. Use the c-poisoned walk for the c positions. -/
theorem periodReads (other : A → A) (different : ∀ c, other c ≠ c)
    (x t : Nat → A) (le : q ≤ n)
    (least : ∀ d, 0 < d → Period t n d → q ≤ d)
    (seen : List Nat)
    (sound : ∀ y, (∀ j ∈ seen, y j = x j) → Nonempty (Orbit y t n)) :
    q ≤ seen.length := by
  let poison := fun c j => if j ∈ seen then x j else other c
  let walk := fun c => Classical.choice (sound (poison c) (by intro j hj; simp [poison, hj]))
  let src := fun i => (walk (t i)).row i
  have good : ∀ i, i < q → src i ∈ seen ∧ t i = x (src i) := by
    intro i hi
    have h : t i = poison (t i) (src i) := (walk (t i)).read i (by omega)
    by_cases e : src i ∈ seen
    · exact ⟨e, by simpa [poison, e] using h⟩
    · exact False.elim (different (t i) (by simpa [poison, e] using h.symm))
  have ordered : ∀ i j, i < j → j < q → src i ≠ src j := by
    intro i j lt hj eq
    have same : t i = t j := by rw [(good i (by omega)).2, eq, ← (good j hj).2]
    have h := collision (walk (t j)) i (j-i) (by
      rw [show i + (j-i) = j by omega]
      unfold src at eq
      rwa [same] at eq)
    have := least _ (by omega) h
    omega
  have nd : ((List.range q).map src).Nodup := by
    apply List.nodup_iff_eq_of_getElem_eq.mpr
    intro i j hi hj e
    simp only [List.getElem_map, List.getElem_range] at e
    simp only [List.length_map, List.length_range] at hi hj
    rcases Nat.lt_trichotomy i j with a|a|a
    · exact False.elim (ordered i j a hj e)
    · exact a
    · exact False.elim (ordered j i a hi e.symm)
  have sub : (List.range q).map src ⊆ seen := by
    intro j hj
    obtain ⟨i, hi, rfl⟩ := List.mem_map.mp hj
    exact (good i (List.mem_range.mp hi)).1
  simpa using nd.length_le_of_subset sub

/-- Addressed probes may each expose a list of w letters. Covers
word loads and independent line reads with arbitrary adaptive routing. -/
theorem cellReads (other : A → A) (different : ∀ c, other c ≠ c)
    (x : Nat → A) (le : q ≤ n) (w : Nat) (cells : Nat → List Nat)
    (width : ∀ i, (cells i).length = w)
    (d : Tree Nat (List A) (Nat → A))
    (ok : ∀ y : Nat → A, Nonempty (Orbit y (run d (fun i => (cells i).map y)).2 n))
    (least : ∀ k, 0 < k → Period (run d (fun i => (cells i).map x)).2 n k → q ≤ k) :
    q ≤ (run d (fun i => (cells i).map x)).1.length * w := by
  let qs := (run d (fun i => (cells i).map x)).1
  have len : ∀ l : List Nat, (l.flatMap cells).length = l.length * w := by
    intro l
    induction l with
    | nil => simp
    | cons i l ih => simp [width, ih, Nat.succ_mul, Nat.add_comm]
  rw [← len]
  apply periodReads other different x _ le least
  intro y agree
  have eq := replay d (fun i => (cells i).map x) (fun i => (cells i).map y) (by
    intro i hi
    apply List.map_congr_left
    intro j hj
    exact agree j (List.mem_flatMap.mpr ⟨i, hi, hj⟩))
  rw [← eq]
  exact ok y

end Bound

namespace Bound

/-- hold[tick] lists the identifiers that survived this cut. -/
def usage (hold : List (List Nat)) (id : Nat) : Nat :=
  (hold.map (fun l => l.count id)).sum

private theorem areaSwap (hold : List (List Nat)) (ids : List Nat) :
    (ids.map (usage hold)).sum =
    (hold.map (fun l => (ids.map (fun i => l.count i)).sum)).sum := by
  induction ids with
  | nil =>
    induction hold with
    | nil => rfl
    | cons _ _ h => simp only [List.map_nil, List.map_cons, List.sum_nil, List.sum_cons, Nat.zero_add] at *; exact h
  | cons i ids ih =>
    rw [List.map_cons, List.sum_cons, ih]
    unfold usage
    clear ih
    induction hold with
    | nil => simp
    | cons l ls h =>
      simp only [List.map_cons, List.sum_cons] at *
      omega

private theorem atCut (l ids : List Nat) (nd : ids.Nodup) :
    (ids.map (fun i => l.count i)).sum ≤ l.length := by
  induction l with
  | nil => induction ids <;> simp_all
  | cons a l ih =>
    have plus : ∀ xs : List Nat,
        (xs.map (fun i => (a::l).count i)).sum =
          (xs.map (fun i => l.count i)).sum + xs.count a := by
      intro xs
      induction xs with
      | nil => simp
      | cons b xs h =>
        by_cases e : a = b
        · subst b
          simp only [List.map_cons, List.sum_cons, h, List.count_cons_self]
          omega
        · rw [List.map_cons, List.sum_cons, h]
          simp [e, Ne.symm e, Nat.add_assoc]
    rw [plus, List.length_cons]
    have := List.nodup_iff_count.mp nd a
    omega

theorem area (hold : List (List Nat)) (ids : List Nat) (nd : ids.Nodup)
    (K : Nat) (cap : ∀ l ∈ hold, l.length ≤ K) :
    (ids.map (usage hold)).sum ≤ hold.length * K := by
  rw [areaSwap]
  induction hold with
  | nil => simp
  | cons l ls ih =>
    have h := ih (fun s hs => cap s (by simp [hs]))
    have h' := Nat.le_trans (atCut l ids nd) (cap l (by simp))
    rw [List.map_cons, List.sum_cons, List.length_cons, Nat.succ_mul]
    omega

/-- Every hit owns its entire reuse gap. Other uses of space may be
ignored. For any positive price t, the right side pays for at most that
much hit credit per gap. The shortest-first fractional relaxation attains
this dual at the first gap that does not fit. -/
theorem rent (gaps hits : List Nat) (sub : hits.Sublist gaps) (t : Nat) :
    hits.length * t ≤ hits.sum + (gaps.map (fun g => t - g)).sum := by
  induction sub with
  | slnil => simp
  | cons a h ih =>
    simp only [List.map_cons, List.sum_cons]
    omega
  | cons_cons a h ih =>
    simp only [List.length_cons, Nat.succ_mul, List.sum_cons, List.map_cons]
    omega

theorem spaceTime (hold : List (List Nat)) (ids gaps : List Nat)
    (nd : ids.Nodup) (K : Nat) (cap : ∀ l ∈ hold, l.length ≤ K)
    (paid : (ids.map (usage hold)).Sublist gaps) (t : Nat) :
    ids.length * t ≤ hold.length * K + (gaps.map (fun g => t - g)).sum := by
  have h := rent _ _ paid t
  rw [List.length_map] at h
  exact Nat.le_trans h (Nat.add_le_add_right (area hold ids nd K cap) _)

/-- In a permutation, equal source and destination counts for one
colour imply equal directed cut counts. -/
def cross (a : Bool) (e : Bool × Bool) := e.1 == a && e.2 != a

theorem balance (es : List (Bool × Bool)) :
    es.countP (cross true) + es.countP Prod.snd =
    es.countP (cross false) + es.countP Prod.fst := by
  induction es with
  | nil => rfl
  | cons e es ih =>
    obtain ⟨a,b⟩ := e
    cases a <;> cases b <;> simp [cross] at * <;> omega

theorem quarter (es : List (Bool × Bool))
    (perm : es.countP Prod.fst = es.countP Prod.snd)
    (half : es.length ≤ 2 * (es.countP (cross true) + es.countP (cross false))) :
    es.length ≤ 4 * es.countP (cross false) := by
  have := balance es
  omega

end Bound

namespace Bound

/-- A bucket of MSB-equal XOR differences has complementary decisions
for the two choices of that bit. Total the larger side in each bucket. -/
theorem halfCut (buckets : List (Nat × Nat)) :
    (buckets.map (fun p => p.1 + p.2)).sum ≤
      2 * (buckets.map (fun p => max p.1 p.2)).sum := by
  induction buckets with
  | nil => simp
  | cons b bs ih =>
    simp only [List.map_cons, List.sum_cons]
    omega

/-- An outgoing false-to-true edge cannot be followed by another. -/
theorem independent (a b c : Bool) (h : cross false (a,b) = true) :
    cross false (b,c) = false := by
  cases a <;> cases b <;> simp_all [cross]

/-- If each nonterminal level loses at least a quarter, even charging
each level at the initial sort rate per row costs at most four masses. -/
theorem totalRows (levels : List Nat) (n : Nat)
    (shrink : (n :: levels).Pairwise fun a b => 4*b ≤ 3*a) :
    (n :: levels).sum ≤ 4*n := by
  induction levels generalizing n with
  | nil => simp; omega
  | cons m ms ih =>
    obtain ⟨h, rest⟩ := List.pairwise_cons.mp shrink
    have := h m (by simp)
    have := ih m rest
    rw [List.sum_cons]
    omega

/-- Distinct output values absent from the initial memory must first
be introduced. A producer returns one register value. -/
theorem producers (novel initial produced : List Nat) (nd : novel.Nodup)
    (away : ∀ v ∈ novel, v ∉ initial) (source : novel ⊆ initial ++ produced) :
    novel.length ≤ produced.length := by
  apply nd.length_le_of_subset
  intro v hv
  exact (List.mem_append.mp (source hv)).resolve_left (away v hv)

end Bound

namespace Bound

/-- SmallDec LB-C2.1-PRE, at the independent symbol cut. True = RUNB,
false = RUNA, none = any nonzero rank. A token at positive weight
contributes its digit times that weight, or one row and resets it. -/
def rows : List (Option Bool) → Nat → Nat
  | [], _ => 0
  | none :: xs, _ => 1 + rows xs 1
  | some false :: xs, w => w + rows xs (2*w)
  | some true :: xs, w => 2*w + rows xs (2*w)

theorem runChoice (left right : List (Option Bool)) (w : Nat) (pos : 0 < w) :
    rows (left ++ some false :: right) w < rows (left ++ some true :: right) w := by
  induction left generalizing w with
  | nil => simp [rows]; omega
  | cons a l ih =>
    cases a with
    | none => simpa [rows] using ih 1 (by decide)
    | some b =>
      cases b <;> simpa [rows] using ih (2*w) (by omega)

theorem noWildcard (left right : List (Option Bool)) (target : Nat) :
    ∃ b, rows (left ++ some b :: right) 1 ≠ target := by
  have h := runChoice left right 1 (by decide)
  by_cases e : rows (left ++ some false :: right) 1 = target
  · exact ⟨true, by omega⟩
  · exact ⟨false, e⟩

end Bound

namespace Bound

/-- Branching-program cut. At a common output frontier suppose k
independent bits must be reproduced. Encode the internal state followed
by a padded transcript of at most reads answers of b bits. -/
theorem cutBits (k state reads b : Nat) (code : Nat → Nat)
    (fits : ∀ i < 2^k, code i < 2^(state + reads*b))
    (recover : ∀ i < 2^k, ∀ j < 2^k, code i = code j → i = j) :
    k ≤ state + reads * b := by
  have nd : ((List.range (2^k)).map code).Nodup := by
    apply List.nodup_iff_eq_of_getElem_eq.mpr
    intro i j hi hj eq
    simp only [List.getElem_map, List.getElem_range] at eq
    simp only [List.length_map, List.length_range] at hi hj
    exact recover i hi j hj eq
  have sub : (List.range (2^k)).map code ⊆ List.range (2^(state + reads*b)) := by
    intro x hx
    obtain ⟨i, hi, rfl⟩ := List.mem_map.mp hx
    exact List.mem_range.mpr (fits i (List.mem_range.mp hi))
  have bound := nd.length_le_of_subset sub
  simp only [List.length_range, List.length_map] at bound
  exact Nat.le_of_not_gt fun h => Nat.not_le_of_gt
    (Nat.pow_lt_pow_right (a := 2) (by decide) h) bound

/-- Trace up to the first output is already a certificate for that
letter. With primary zero it is the minimum. An unseen zero would
change the result on any strictly positive column. -/
theorem firstMinimum (x : Nat → Nat) (seen : List Nat) (n : Nat)
    (positive : ∀ y : Nat → Nat, (∀ j ∈ seen, y j = x j) → ∀ i < n, y i ≠ 0) :
    n ≤ seen.length := by
  have sub : List.range n ⊆ seen := by
    intro i hi
    by_cases h : i ∈ seen
    · exact h
    · have z := positive (fun j => if j ∈ seen then x j else 0)
        (by intro j hj; simp [hj]) i (List.mem_range.mp hi)
      simp [h] at z
  simpa using (List.nodup_range (n := n)).length_le_of_subset sub

end Bound
