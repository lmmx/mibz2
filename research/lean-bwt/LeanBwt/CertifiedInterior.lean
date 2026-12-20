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

/-- The filter uses equality at i, i+1 and i+2 for a quartet at i.
On entry to group b it has already examined the first 64b comparisons.
It can use unmasked data to find the stopping point by triple_iff. -/
theorem hit_before_iff (i b : ℕ) :
    i + 3 < 64*b + 1 ↔ (i+2)/64 < b := by omega

/-- Count reached body groups and grants among them. Group zero is a
separate prologue. The last group needs one readable comparison byte.
The argument is the committed data of an actual vector call, after
the independent seam test. No grant is credited for a refused call. -/
def reached (marks data : List ℕ) : List ℕ :=
  let groups := (data.length-1)/64
  let hit := CarriedFacts.quartet data
  let body := (List.range groups).filter fun b => 0 < b && 64*b ≤ hit+2
  [groups, body.length, body.countP (fun b => marks[b]?.getD 0 == 1)]

/-- Event 20 is a LONG visit. Event 21 is a vector call. Both are
observations of the R1 diagnostic, independent of its timing clocks. -/
def observations (tag : ℕ) (xs : List ℕ) : List ℕ :=
  match tag, xs with
  | 20, [base,lo,hi,flag] => [if flag == 1 then count base lo hi else 0]
  | 21, n :: rest => reached (rest.take n) (rest.drop n)
  | _, _ => []

end LeanBwt.CertifiedInterior
