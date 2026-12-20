module

public import LeanBwt.CarriedFacts

/-!
# Wiring directly from width-classified tickets

The logical write of a band relates a destination to a labelled source.
Clipping, epoch reconstruction and overlapping fills preserve this relation.
Because the input bands partition destinations, the equal relation determines
the same unique labelled edge at each row, independently of order.
-/

@[expose] public section

namespace LeanBwt.TicketWire

/-- A contiguous piece in one byte's queue. -/
structure Clip where
  slot : ℕ
  dst : ℕ
  len : ℕ
  code : ℕ
  epoch : ℕ

/-- A queue stores just the low sixteen bits. A fence certifies the high part. -/
def Valid (r : ℕ → ℕ) (t : Clip) : Prop :=
  ∀ i, i < t.len → r (t.slot + i) / 65536 = t.epoch

def edge (r : ℕ → ℕ) (t : Clip) (d c y : ℕ) : Prop :=
  ∃ i, i < t.len ∧ d = t.dst + i ∧ c = t.code ∧ y = r (t.slot + i)

/-- Fence split at a source offset, advancing the two coordinates together.
Repeated empty epochs are permitted. -/
theorem split (r : ℕ → ℕ) (t : Clip) (cut ep d c y : ℕ) (h : cut ≤ t.len) :
    edge r t d c y ↔
    edge r {t with len := cut} d c y ∨
    edge r {t with slot := t.slot + cut, dst := t.dst + cut, len := t.len-cut,
                    epoch := ep} d c y := by
  simp only [edge]
  constructor
  · rintro ⟨i, hi, hd, hc, hy⟩
    by_cases hcut : i < cut
    · exact .inl ⟨i, hcut, hd, hc, hy⟩
    · refine .inr ⟨i-cut, by omega, by omega, hc, ?_⟩
      rwa [show t.slot + cut + (i-cut) = t.slot + i by omega]
  · rintro (⟨i, hi, hd, hc, hy⟩ | ⟨i, hi, hd, hc, hy⟩)
    · exact ⟨i, by omega, hd, hc, hy⟩
    · refine ⟨cut+i, by omega, by omega, hc, ?_⟩
      rwa [← Nat.add_assoc]

/-- Exact offsets touched in the scalar, four-wide and eight-wide families. -/
def filled (n i : ℕ) : Prop :=
  if n < 4 then i = 0 ∨ i = n/2 ∨ i = n-1
  else if n < 8 then i < 4 ∨ (n-4 ≤ i ∧ i < n)
  else ∃ s, ((s % 8 = 0 ∧ s < n-8) ∨ s = n-8) ∧ s ≤ i ∧ i < s+8

/-- In particular the duplicate end writes introduce no out-of-clip row. -/
theorem filled_iff (n i : ℕ) (h : 0 < n) : filled n i ↔ i < n := by
  unfold filled
  split
  · omega
  split
  · omega
  constructor
  · rintro ⟨s, hs, hlo, hhi⟩
    omega
  · intro hi
    by_cases last : n-8 ≤ i
    · exact ⟨n-8, .inr rfl, last, by omega⟩
    · exact ⟨i/8*8, .inl ⟨by omega, by omega⟩, by omega, by omega⟩

def bins (ts : List Clip) : List Clip :=
  ts.filter (·.len < 4) ++ ts.filter (fun t => 4 ≤ t.len && t.len < 8) ++
    ts.filter (·.len ≥ 8)

theorem mem_bins (t : Clip) (ts : List Clip) : t ∈ bins ts ↔ t ∈ ts := by
  simp only [bins, List.mem_append, List.mem_filter, Bool.and_eq_true, decide_eq_true_eq]
  grind

def wire (r : ℕ → ℕ) (ts : List Clip) (d c y : ℕ) : Prop :=
  ∃ t ∈ bins ts, ∃ i, filled t.len i ∧ d = t.dst+i ∧ c = t.code ∧
    y = r (t.slot+i) % 65536 + 65536*t.epoch

/-- No clipping or dispatch cost is assumed away. Only nonempty tickets
are issued. Each overlapping store has the same reconstruction. -/
theorem wire_iff (r : ℕ → ℕ) (ts : List Clip) (d c y : ℕ)
    (ok : ∀ t ∈ ts, 0 < t.len ∧ Valid r t) :
    wire r ts d c y ↔ ∃ t ∈ ts, edge r t d c y := by
  constructor
  · rintro ⟨t, ht, i, hi, hd, hc, hy⟩
    have hm := (mem_bins t ts).mp ht
    have hl := (filled_iff _ _ (ok t hm).1).mp hi
    refine ⟨t, hm, i, hl, hd, hc, ?_⟩
    rwa [← (ok t hm).2 i hl, Nat.mod_add_div] at hy
  · rintro ⟨t, ht, i, hi, hd, hc, hy⟩
    refine ⟨t, (mem_bins t ts).mpr ht, i, (filled_iff _ _ (ok t ht).1).mpr hi, hd, hc, ?_⟩
    rwa [← (ok t ht).2 i hi, Nat.mod_add_div]

/-- The cursor saved in one byte's queue when global rank `threshold`
has been reached. The cursor is absolute, in units of u16 slots. -/
def fence (r : ℕ → ℕ) (base threshold : ℕ) : ℕ → ℕ
  | 0 => base
  | n+1 => fence r base threshold n + if r (base+n) < threshold then 1 else 0

theorem fence_bounds (r : ℕ → ℕ) (base threshold n : ℕ) :
    base ≤ fence r base threshold n ∧ fence r base threshold n ≤ base+n := by
  induction n with
  | zero => simp [fence]
  | succ n ih => rw [fence]; split <;> omega

theorem fence_full (r : ℕ → ℕ) (base threshold n : ℕ)
    (below : ∀ i, i < n → r (base+i) < threshold) :
    fence r base threshold n = base+n := by
  induction n with
  | zero => simp [fence]
  | succ n ih =>
    rw [fence, ite_eq_left (below n (by omega)), ih (fun i hi => below i (by omega))]
    omega

/-- In a stable byte queue, counting the ranks already issued locates
the first rank of the next epoch. No hypothesis of a nonempty epoch. -/
theorem lt_fence_iff (r : ℕ → ℕ) (base threshold n j : ℕ)
    (sorted : ∀ i k, base ≤ i → i ≤ k → k < base+n → r i ≤ r k)
    (hj : base ≤ j) (hend : j < base+n) :
    j < fence r base threshold n ↔ r j < threshold := by
  induction n with
  | zero => omega
  | succ n ih =>
    by_cases h : r (base+n) < threshold
    · have all : ∀ i, i < n+1 → r (base+i) < threshold := by
        intro i hi
        exact lt_of_le_of_lt (sorted _ _ (by omega) (by omega) (by omega)) h
      rw [fence_full r base threshold (n+1) all]
      exact iff_of_true hend (lt_of_le_of_lt (sorted _ _ hj (by omega) (by omega)) h)
    · rw [fence, ite_eq_right h, Nat.add_zero]
      by_cases last : j = base+n
      · have := (fence_bounds r base threshold n).2
        subst j
        omega
      · exact ih (fun i k hi hik hk => sorted i k hi hik (by omega)) (by omega)

/-- A ticket lies between the saved counters at its two surrounding
multiples of 65,536. The lower counter can equal the base. After the last
real snapshot the logical upper counter is the end of the byte queue. -/
def Between (r : ℕ → ℕ) (base n : ℕ) (t : Clip) : Prop :=
  fence r base (t.epoch * 65536) n ≤ t.slot ∧
    t.slot+t.len ≤ fence r base ((t.epoch+1) * 65536) n

theorem valid_of_between (r : ℕ → ℕ) (base n : ℕ) (t : Clip)
    (sorted : ∀ i k, base ≤ i → i ≤ k → k < base+n → r i ≤ r k)
    (h : Between r base n t) : Valid r t := by
  intro i hi
  obtain ⟨lo, upper⟩ := h
  have := (fence_bounds r base (t.epoch * 65536) n).1
  have := (fence_bounds r base ((t.epoch+1) * 65536) n).2
  have cut := fun k => lt_fence_iff r base k n (t.slot+i) sorted (by omega) (by omega)
  have low := (cut (t.epoch * 65536)).not.mp (by omega)
  have high := (cut ((t.epoch+1) * 65536)).mp (by omega)
  omega

/-- The writer needs only stable ranks and the producer's snapshot counts.
Apply this separately to the clips of each byte before combining the
disjoint destination writes. -/
theorem wire_of_counters (r : ℕ → ℕ) (base n : ℕ) (ts : List Clip) (d c y : ℕ)
    (sorted : ∀ i k, base ≤ i → i ≤ k → k < base+n → r i ≤ r k)
    (bounds : ∀ t ∈ ts, 0 < t.len ∧ Between r base n t) :
    wire r ts d c y ↔ ∃ t ∈ ts, edge r t d c y := by
  apply wire_iff
  exact fun t ht => ⟨(bounds t ht).1, valid_of_between _ _ _ t sorted (bounds t ht).2⟩

/-- The two OR operations the drain actually performs. The low half of a
rank is stored in the queue. The high half and the word code come from
the ticket. -/
def packed (code bits epoch rank : ℕ) : ℕ :=
  (code <<< bits ||| epoch <<< 16) ||| (rank % 65536)

/-- The packing guard makes the writer's natural-number calculation fit
below bit 31. Unpacking recovers the exact link and dictionary index. -/
theorem packed_fields (code bits epoch rank : ℕ) (hb : bits ≤ 31)
    (hcode : code < 2^(31-bits)) (hrank : rank < 2^bits)
    (hepoch : rank / 65536 = epoch) :
    let w := packed code bits epoch rank
    w < 2^31 ∧ w % 2^bits = rank ∧ w / 2^bits = code := by
  have hlo : rank % 65536 < 2^16 := Nat.mod_lt _ (by decide)
  have recover : (epoch <<< 16 ||| rank % 65536) = rank := by
    rw [← Nat.shiftLeft_add_eq_or_of_lt hlo, Nat.shiftLeft_eq, Nat.mul_comm,
        ← hepoch]
    exact Nat.div_add_mod rank 65536
  have eq : packed code bits epoch rank = rank + 2^bits * code := by
    rw [packed, Nat.or_assoc, recover, ← Nat.shiftLeft_add_eq_or_of_lt hrank,
        Nat.shiftLeft_eq, Nat.mul_comm, Nat.add_comm]
  have hpos : 0 < 2^bits := Nat.pow_pos (by decide)
  dsimp only
  rw [eq, Nat.add_mul_mod_self_left, Nat.mod_eq_of_lt hrank,
      Nat.add_mul_div_left _ _ hpos, Nat.div_eq_of_lt hrank, Nat.zero_add]
  refine ⟨?_, rfl, rfl⟩
  calc
    _ < 2^bits + 2^bits * code := Nat.add_lt_add_right hrank _
    _ = 2^bits * (code + 1) := by rw [Nat.mul_succ, Nat.add_comm]
    _ ≤ 2^bits * 2^(31-bits) := Nat.mul_le_mul_left _ hcode
    _ = 2^31 := by rw [← Nat.pow_add, Nat.add_sub_of_le hb]

end LeanBwt.TicketWire
