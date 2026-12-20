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

end LeanBwt.TicketWire
