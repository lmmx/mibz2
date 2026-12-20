module

public import LeanBwt.CarriedFacts

/-!
# Skipping interior equality comparisons in a clean word

A quartet requires three consecutive positive adjacent-byte comparisons.
A clean word licenses clearing the bits of a group that cannot participate
in a quartet crossing the boundary. Actual CRC input bytes are unchanged.
-/

@[expose] public section

namespace LeanBwt.CertifiedInterior

/-- A quartet starting at `i`, expressed in adjacent-comparison coordinates. -/
def triple (p : ℕ → Prop) (i : ℕ) : Prop := p i ∧ p (i+1) ∧ p (i+2)

def clean (p : ℕ → Prop) (lo hi : ℕ) : Prop :=
  ∀ i, lo ≤ i → i + 3 < hi → ¬triple p i

/-- The producer offers complete groups relative to the current unsettled
prefix. On commitment the consumer discards the offer. -/
def count (base lo hi : ℕ) : ℕ :=
  (hi-3-base)/64 - (lo+3-base+63)/64

theorem count_le_ideal (base lo hi : ℕ) (h : base ≤ lo) :
    count base lo hi ≤ (hi-lo-6)/64 := by
  unfold count
  omega

/-- Every comparison of a granted group is sufficiently far from the seams. -/
theorem margins (base lo hi b k : ℕ)
    (left : (lo+3-base+63)/64 ≤ b) (right : b < (hi-3-base)/64) (hk : k < 64) :
    lo + 3 ≤ base + b*64 + k ∧ base + b*64 + k + 3 < hi := by
  omega

/-- Only comparisons meeting both margins in some certified occurrence
are omitted. The subset may depend on alignment, extent or early exit. -/
def Certified (p masked : ℕ → Prop) : Prop :=
  ∀ j, masked j → ∃ lo hi, clean p lo hi ∧ lo + 3 ≤ j ∧ j + 3 < hi

theorem keep (p masked : ℕ → Prop) (ok : Certified p masked)
    (i j : ℕ) (hit : triple p i) (hl : i ≤ j) (hr : j ≤ i + 2) : ¬masked j := by
  intro gone
  obtain ⟨lo,hi,cert,h₁,h₂⟩ := ok j gone
  exact cert i (by omega) (by omega) hit

/-- Includes the two equalities carried across vector boundaries. Clearing
the last two bits of a skipped group does not hide a hit in the next. -/
theorem triple_iff (p masked : ℕ → Prop) (ok : Certified p masked) (i : ℕ) :
    triple (fun j => ¬masked j ∧ p j) i ↔ triple p i := by
  constructor
  · rintro ⟨⟨_,a⟩,⟨_,b⟩,⟨_,c⟩⟩
    exact ⟨a, b, c⟩
  · intro h
    refine ⟨⟨?_,h.1⟩, ⟨?_,h.2.1⟩, ⟨?_,h.2.2⟩⟩
    all_goals apply keep p masked ok i _ h <;> omega

/-- This equivalence is pointwise, so it also preserves the first
quartet and the decision to enter the stock RLE1 path. -/
theorem clean_iff (p masked : ℕ → Prop) (ok : Certified p masked) (lo hi : ℕ) :
    clean (fun j => ¬masked j ∧ p j) lo hi ↔ clean p lo hi := by
  simp only [clean, triple_iff p masked ok]

end LeanBwt.CertifiedInterior
