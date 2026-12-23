import Std

/-!
# Local cost of Open admission

Input: maximal run widths of the last column, in row order. A true head bit
means first physical record or byte different from its predecessor. This is
the cap-127 encoding contract, *not* a property of arbitrary records. A
single neighbouring record suffices to compute the bit across lane groups.
The two counters are retained rows and strips, in that order.
-/
namespace LeanBwt.CapHeads

abbrev Counts := Nat × Nat
abbrev Record := Bool × Nat

def add (x y : Counts) : Counts := (x.1 + y.1, x.2 + y.2)
def weight (w : Nat) : Counts := if w ≤ 16 then (w, 0) else (0, 1)

/-- The real producer uses one short head or a 127 head and continuation records.
Widths are positive on input. The formula below is total even for a zero width. -/
def emit (w : Nat) : List Record :=
  if w ≤ 127 then [(true, w)]
  else (true, 127) :: (List.replicate ((w - 1) / 127 - 1) (false, 127) ++
    [(false, (w - 1) % 127 + 1)])

def localSum : List Record → Counts
  | [] => (0,0)
  | (true, w) :: rs => add (weight w) (localSum rs)
  | (false, _) :: rs => localSum rs

def base : List Nat → Counts
  | [] => (0,0)
  | w :: ws => add (weight w) (base ws)

theorem records_per_run (w : Nat) (h : 0 < w) : (emit w).length = (w+126)/127 := by
  unfold emit
  split <;> simp <;> omega

theorem ignore_tail (n : Nat) (rs : List Record) :
    localSum (List.replicate n (false,127) ++ rs) = localSum rs := by
  induction n with
  | zero => rfl
  | succ n ih => simp [List.replicate_succ, localSum, ih]

/-- No positional sum or continuation coalescing is necessary. -/
theorem head_sum (ws : List Nat) : localSum (ws.flatMap emit) = base ws := by
  induction ws with
  | nil => rfl
  | cons w ws ih =>
    rw [List.flatMap_cons, base]
    unfold emit at *
    split
    · simp [localSum, ih]
    · have hn : ¬ w ≤ 16 := by omega
      simp [localSum, List.append_assoc, ignore_tail, ih, weight, hn]

/-- Rows after the first within a thin run. -/
def excess : List Nat → Nat
  | [] => 0
  | w :: ws => (if w ≤ 16 then w - 1 else 0) + excess ws

/-- Each thick head cancels one run. A thin head adds all its extra rows.
No empirical prediction from run density is necessary. -/
theorem balance (ws : List Nat) (pos : ∀ w ∈ ws, 0 < w) :
    (localSum (ws.flatMap emit)).1 + (localSum (ws.flatMap emit)).2 =
      ws.length + excess ws := by
  rw [head_sum]
  induction ws with
  | nil => rfl
  | cons w ws ih =>
    have hw := pos w (by simp)
    specialize ih (fun a ha => pos a (by simp [ha]))
    simp only [base, add, weight, List.length_cons, excess]
    split <;> simp only <;> omega

/-- Exact count of the decoder's marked split. Once p hits a run, all
remaining runs are unmarked. At a thick endpoint one fragment survives,
in the interior two. The width test is on the *unsplit* run. -/
def marked : List Nat → Nat → Counts
  | [], _ => (0,0)
  | w :: ws, p =>
    if p < w then
      if w ≤ 16 then base (w :: ws)
      else add (1, if 0 < p ∧ p + 1 < w then 2 else 1) (base ws)
    else add (weight w) (marked ws (p-w))

/-- Joint error cone: the strip increment implies the row increment. -/
def cone (b a : Counts) : Prop :=
  b.1 ≤ a.1 ∧ a.1 ≤ b.1 + 1 ∧ b.2 ≤ a.2 ∧ a.2 + b.1 ≤ b.2 + a.1

theorem mark_bound (ws : List Nat) (p : Nat) : cone (base ws) (marked ws p) := by
  induction ws generalizing p with
  | nil => simp [marked, base, cone]
  | cons w ws ih =>
    rw [marked]
    split
    · split
      · simp [cone]
      · rename_i h
        simp [base, weight, h, add, cone]
        split <;> omega
    · specialize ih (p-w)
      simp only [base, add, cone] at *
      omega

theorem record_bound (ws : List Nat) (p : Nat) :
    cone (localSum (ws.flatMap emit)) (marked ws p) := by
  rw [head_sum]
  exact mark_bound ws p

def fits (a cap : Counts) : Bool := decide (a.1 ≤ cap.1 ∧ a.2 ≤ cap.2)

/-- Keep the original marked decision as a lazy fallback on the two equality lines. -/
def gate (b cap : Counts) (fallback : Unit → Bool) : Bool :=
  if b.1 < cap.1 ∧ b.2 < cap.2 then true
  else if cap.1 < b.1 ∨ cap.2 < b.2 then false
  else fallback ()

theorem gate_exact (ws : List Nat) (p : Nat) (cap : Counts) :
    gate (localSum (ws.flatMap emit)) cap (fun _ => fits (marked ws p) cap)
      = fits (marked ws p) cap := by
  have h := record_bound ws p
  unfold cone at h
  unfold gate fits
  split
  · exact (decide_eq_true (by omega)).symm
  · split
    · exact (decide_eq_false (by omega)).symm
    · rfl

/-- Relaxing every continuation bit to true gives an upper bound using
only record widths. This certificate can *accept* but cannot safely reject. -/
def raw : List Record → Counts
  | [] => (0,0)
  | (_,w) :: rs => add (weight w) (raw rs)

theorem raw_ge (rs : List Record) :
    (localSum rs).1 ≤ (raw rs).1 ∧ (localSum rs).2 ≤ (raw rs).2 := by
  induction rs with
  | nil => simp [raw, localSum]
  | cons r rs ih =>
    obtain ⟨h, w⟩ := r
    cases h <;> simp only [localSum, raw, add] <;> omega

theorem raw_accept (ws : List Nat) (p : Nat) (cap : Counts)
    (hm : (raw (ws.flatMap emit)).1 < cap.1)
    (hs : (raw (ws.flatMap emit)).2 < cap.2) :
    fits (marked ws p) cap = true := by
  have h := record_bound ws p
  have u := raw_ge (ws.flatMap emit)
  unfold cone at h
  exact decide_eq_true (by omega)

-- 143 is encoded as 127 and 16. Counting the tail as thin would wrongly reject.
example : raw (emit 143) = (16,1) := by decide
example : marked [143] 0 = (1,1) := by decide

-- Both equality cases are necessary. Identical widths, different primary rows.
example : fits (marked [1,17] 0) (1,2) = true := by decide
example : fits (marked [1,17] 1) (1,2) = false := by decide
example : fits (marked [1,17] 1) (2,1) = true := by decide
example : fits (marked [1,17] 2) (2,1) = false := by decide

end LeanBwt.CapHeads
