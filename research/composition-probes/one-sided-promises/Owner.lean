import LeanBwt.Cost

/-!
# Which occurrence of a pending interval must retain the record?

Right-end elimination has a common active frontier. Each physical
slot is a name in one order. An occurrence may be initialised only
in the order where it will first be read. The point with equal ends
uses A and ignores the passive B cell.
-/
open LeanBwt
namespace Owner

variable {α : Type*}

/-- A and B addresses are on disjoint sides. The inactive contents
may be anything, even a previously used value. -/
def publish (a b : ℕ) (item dead : α) : α × α :=
  if b ≤ a then (item, dead) else (dead, item)

/-- The only loads allowed to determine an event's meaning, assuming
the two lists have the same current upper boundary d. -/
theorem current {a b d : ℕ} (item dead : α) (ha : a ≤ d) (hb : b ≤ d) :
    (a = d → (publish a b item dead).1 = item) ∧
    (b = d → a ≠ d → (publish a b item dead).2 = item) ∧
    (b = d → a = d → (publish a b item dead).1 = item) := by
  constructor
  · intro h
    simp [publish, show b ≤ a by omega]
  constructor
  · intro h k
    simp [publish, show ¬b ≤ a by omega]
  · intro h k
    simp [publish, show b ≤ a by omega]

/-- The other endpoints of distinct fronts are behind the containing
front intervals, or in a terminal prefix. Both fit the new boundary,
and an equality means that the write must be forwarded immediately. -/
theorem born {a b d x y : ℕ} (top : a + x ≤ d) (bot : b + y ≤ d) :
    max a b ≤ d - min x y := by omega

/-- Applying the same right cut to an active interval and its terminal
projection preserves the rightmost rank range and the remaining origin. -/
theorem shrink {p w z : ℕ} (pos : 0 < z) (size : z ≤ w) :
    p + w - z = p + (w-z) ∧ p + (w-z) + z = p+w ∧ p + (w-z) < p+w := by
  omega

/-- Terminal A may be a fictitious end in (m,2m]. Terminal B has a
real retained end in (0,m]. In particular no passive B terminal slot
ever has to be allocated. The final address is the true B start. -/
theorem terminal {a b m w : ℕ} (item dead : α) (wide : m+w ≤ a) (pos : 0 < w)
    (low : w ≤ b) (hi : b ≤ m) :
    (publish a b item dead).1 = item ∧ min a b - w + w = b := by
  simp [publish, show b ≤ a by omega,
    Nat.sub_add_cancel low]

/-- The survivor in a strict A-prefix split can keep its incoming name
on the left and give the released A-front slot to its rightmost child.
A forward traversal then sees the remainder first. -/
def link (old : ℕ → ℕ) (atSlot toSlot : ℕ) : ℕ → ℕ :=
  fun k => if k = atSlot then toSlot else old k

theorem forwarded (old : ℕ → ℕ) {winner free : ℕ} (distinct : winner ≠ free) :
    let child := link old free (old winner)
    let after := link child winner free
    after winner = free ∧ after (after winner) = old winner ∧
    (∀ k, k ≠ winner → k ≠ free → after k = old k) := by
  dsimp
  refine ⟨by simp [link], by simp [link, Ne.symm distinct], ?_⟩
  intro k h1 h2
  simp [link, h1, h2]

theorem forward {p w z : ℕ} (size : z < w) (head tail : α) (before after : List α) :
    before ++ (head :: tail :: after) = (before ++ [head]) ++ (tail :: after) ∧
    (p + (w-z)) + z = p+w := by
  simp only [List.append_assoc, List.cons_append, List.nil_append, true_and]
  omega

/-- At a fixed active capacity the address limit is independent of n.
Count records in four u32s, using the shipped four-word rule reserve
in addition to four words per potential node. -/
theorem capacity {s : ℕ} (ok : s ≤ 13106) :
    5*s + 3 ≤ 65535 ∧ 4*(5*s + 4) ≤ 8*(3*s + 3) := by omega

/-- One paying record is consumed by each front that genuinely ends.
A proper tie uses both and a diagonal uses only A. -/
def payloadReads (c : ElimCost) :=
  c.topWins + c.botWins + 2*c.equal + c.selfClose
def payloadWrites (c : ElimCost) :=
  c.topWins + c.botWins + c.equal
def stockLinkHalfStores (c : ElimCost) :=
  5*(c.topWins+c.botWins) + 6*c.equal + 2*c.selfClose

/-- Accounting in terms of the repository's elimination instrument.
Every original record and every birth is either eventually read or
belongs to the final ordered product. No assumption on the text cycle. -/
theorem traffic {ι : Type*} [DecidableEq ι] (goal : ℕ)
    (S : WordIET α ι) (hS : S.WellFormed) :
    let (T,c) := elimToWidth goal S hS
    S.top.length + payloadWrites c = payloadReads c + T.top.length ∧
    payloadReads c = c.steps + c.equal ∧
    payloadWrites c + c.selfClose = c.steps ∧
    stockLinkHalfStores c = 5 * payloadWrites c + c.equal + 2*c.selfClose := by
  have h := elimToWidth_spec goal S hS
  obtain ⟨_, _, _, steps, _, _, _, kept, _⟩ := h
  dsimp only [payloadReads, payloadWrites, stockLinkHalfStores]
  omega

end Owner
