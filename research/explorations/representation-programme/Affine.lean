import Std

/- Pointwise constructor laws. The prefix is the part of L before
   a record. No minimality, primitive string or single-cycle premise. -/
namespace Decoder.Representation

def lf (base : Nat → Nat) (pre : List Nat) (c : Nat) : Nat :=
  base c + pre.count c

theorem recordLF (base : Nat → Nat) (pre : List Nat) (c t : Nat) :
    lf base (pre ++ List.replicate t c) c = lf base pre c + t := by
  simp [lf, Nat.add_assoc]

theorem recordPsi (base : Nat → Nat) (pre : List Nat) (c t : Nat) :
    pre.length + (lf base (pre ++ List.replicate t c) c - lf base pre c) =
      (pre ++ List.replicate t c).length := by
  simp [recordLF]

-- Splitting at CAP does not disturb this or any other bucket.
theorem splitCursor (base : Nat → Nat) (pre : List Nat) (c d a b : Nat) :
    lf base ((pre ++ List.replicate a c) ++ List.replicate b c) d =
    lf base (pre ++ List.replicate (a + b) c) d := by
  simp [List.append_assoc]

theorem packed (l c : Nat) (hc : c < 256) (hl : l < 2^24) :
    (l*256+c)/256 = l ∧ (l*256+c)%256 = c ∧ l*256+c < 2^32 := by
  omega

-- M stores the predecessor at the start. Crossings can only go right.
theorem moveHint (starts : Nat → Nat) (mono : ∀ i j, i ≤ j → starts i ≤ starts j)
    (j k x t : Nat) (lo : starts j ≤ x) (hi : x+t < starts (k+1)) :
    j ≤ k := by
  apply Nat.le_of_not_lt
  intro h
  have := mono (k+1) j h
  omega

abbrev Record := Nat × Nat

def bucket (c : Nat) (rs : List Record) := rs.filter (fun r => r.1 == c)

def level (bit : Nat → Bool) (rs : List Record) :=
  rs.filter (fun r => !(bit r.1)) ++ rs.filter (fun r => bit r.1)

theorem bucketFilter (c : Nat) (rs : List Record) (bit : Nat → Bool) :
    bucket c (rs.filter (fun r => bit r.1)) =
      if bit c then bucket c rs else [] := by
  induction rs with
  | nil => simp [bucket]
  | cons r rs ih =>
    unfold bucket at *
    by_cases h : r.1 = c
    · cases hb : bit c <;> simp [h, hb] at ih ⊢ <;> exact ih
    · cases hb : bit r.1 <;> simp [h, hb, ih]

theorem levelStable (c : Nat) (rs : List Record) (bit : Nat → Bool) :
    bucket c (level bit rs) = bucket c rs := by
  unfold level
  rw [show ∀ xs ys, bucket c (xs ++ ys) = bucket c xs ++ bucket c ys from
    fun x y => List.filter_append x y]
  rw [bucketFilter c rs (fun a => !(bit a)), bucketFilter]
  cases bit c <;> simp

theorem matrixStable (c : Nat) (rs : List Record) (bits : List (Nat → Bool)) :
    bucket c (bits.foldl (fun x bit => level bit x) rs) = bucket c rs := by
  induction bits generalizing rs with
  | nil => rfl
  | cons b bs ih => exact (ih (level b rs)).trans (levelStable c rs b)

-- At a level a zero stays after preceding zeros, a one after
-- all zeros and preceding ones.
theorem levelIndex (pre post : List Record) (r : Record) (bit : Nat → Bool) :
    let z := fun a : Record => !(bit a.1)
    let o := fun a : Record => bit a.1
    let j := if bit r.1 then ((pre ++ r :: post).filter z).length + (pre.filter o).length
      else pre.length - (pre.filter o).length
    (level bit (pre ++ r :: post))[j]? = some r := by
  dsimp only
  have part : (pre.filter (fun a => !(bit a.1))).length +
      (pre.filter (fun a => bit a.1)).length = pre.length := by
    induction pre with
    | nil => rfl
    | cons a xs ih =>
      cases h : bit a.1 <;> simp [h] <;> omega
  unfold level
  cases h : bit r.1
  · simp only [Bool.false_eq_true, ↓reduceIte]
    rw [show pre.length - (pre.filter (fun a => bit a.1)).length =
      (pre.filter (fun a => !(bit a.1))).length by omega]
    simp [List.filter_append, h, List.append_assoc]
  · simp only [↓reduceIte]
    rw [List.getElem?_append_right (by omega), Nat.add_sub_cancel_left]
    simp [List.filter_append, h]

-- The sum of record widths for one symbol counts precisely the
-- expanded rows before a cut. This also covers a split capped record.
def expand (rs : List Record) := rs.flatMap (fun r => List.replicate r.2 r.1)
def mass (rs : List Record) := (rs.map Prod.snd).sum

theorem massCount (c : Nat) (rs : List Record) :
    mass (bucket c rs) = (expand rs).count c := by
  induction rs with
  | nil => rfl
  | cons a xs ih =>
    unfold mass bucket expand at *
    by_cases h : a.1 = c <;> simp [List.count_replicate, h, ih]

theorem matrixMass (c : Nat) (rs : List Record) (bits : List (Nat → Bool)) :
    mass (bucket c (bits.foldl (fun x bit => level bit x) rs)) =
      (expand rs).count c := by
  rw [matrixStable, massCount]

-- Bias is applied modulo 2^32. This uses the bounded nonnegative
-- bucket result, even when the adjustment itself is negative.
theorem bias32 (base offset before : Nat) (hb : before < 2^32) (h : base + offset < 2^32) :
    ((before + offset) + (base + 2^32 - before)) % 2^32 = base + offset
    := by
  omega

-- A free split grants the second start and the join position. The
-- cut changes the dependence depth, but preserves every row visit.
def visit (next : Nat → Nat) (i : Nat) : Nat → List Nat
  | 0 => []
  | n+1 => i :: visit next (next i) n

def afterRows (next : Nat → Nat) (i : Nat) : Nat → Nat
  | 0 => i
  | n+1 => afterRows next (next i) n

theorem segmentSplit (next : Nat → Nat) (i a b : Nat) :
    visit next i (a+b) =
      visit next i a ++ visit next (afterRows next i a) b := by
  induction a generalizing i with
  | zero => simp [visit, afterRows]
  | succ a ih => simp [Nat.succ_add, visit, afterRows, ih]

theorem segmentWork (next : Nat → Nat) (i n : Nat) :
    (visit next i n).length = n := by
  induction n generalizing i with
  | zero => rfl
  | succ n ih => simp [visit, ih]

end Decoder.Representation
