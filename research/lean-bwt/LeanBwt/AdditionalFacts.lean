module

public import LeanBwt.CarriedFacts

/-!
# Five more counts at decode boundaries

The traces are in the same units as CarriedFacts. Primary insertion
disables the two consumers that depend on the original thin stream.
Counts of producer work have to include those blocks too.
-/

@[expose] public section

namespace LeanBwt.AdditionalFacts

open LeanBwt.CarriedFacts (yes tile)

/-- P4. A token gives width in its low five bits. Bit five marks
a cut before one or more thick strips. Keep the last ordinal known
to have landed by each fence. The final suffix is always known. -/
def checkpoints (ws : List ℕ) : Array ℕ := Id.run do
  let mut ends := Array.replicate 16 0
  let mut m := 0
  let n := ws.length
  for (w,i) in ws.zipIdx do
    m := m + w % 32
    if w ≥ 32 || i+1 == n then
      ends := ends.setIfInBounds ((m-1)/65536) (i+1)
  return ends

/-- The old loop enters one checked step when fewer than sixteen
full-size writes fit. A fast landing exactly on a fence leaves the
cursor snapshot for the following checked step. -/
def dispatch (ws : List ℕ) (ends : Array ℕ) : List ℕ := Id.run do
  let mut m := 0
  let mut e := 0
  let mut burst := 0
  let mut outer := 0
  let mut slow := 0
  let mut used := 0
  for (w,i) in ws.zipIdx do
    let fence := (e+1)*65536
    if burst == 0 then
      outer := outer + 1
      let cut := ends[e]?.getD 0
      let safe := (fence-m)/16
      if i < cut then
        used := used + 1
        burst := cut-i
      else if safe ≥ 16 then burst := safe
    m := m + w % 32
    if burst > 0 then burst := burst - 1
    else
      slow := slow + 1
      if fence ≤ m then e := e+1
  return [outer, slow, used]

/-- Headers are the insertion flag and the number of original thick strips. -/
def sparse (xs : List ℕ) : List ℕ :=
  let ws := xs.drop 2
  let old := dispatch ws #[]
  let changed := xs.headD 0 == 0
  let fresh := if changed then dispatch ws (checkpoints ws) else old
  [xs.tail.headD 0, if changed then xs.tail.headD 0 else 0] ++ old.take 2 ++ fresh

/-- I4. Charge the first length test for every nonempty concatenation.
Count a second test only on a short left operand. Tape capacity remains
a separate guard on the same pairs. -/
def lengths (xs : List ℕ) : List ℕ := Id.run do
  let mut tested := 0
  let mut second := 0
  let mut both := 0
  for group in (xs.tail.drop (xs.headD 0)).toChunks 7 do
    let [x,y,_,_,l,r,_] := group | continue
    if x == y || l == 0 || r == 0 then continue
    tested := tested + 1
    if l / 524288 ≤ 16 then
      second := second + 1
      if r / 524288 ≤ 16 then both := both + 1
  return [tested, second, both, tested-both]

/-- Valid nonempty packed operands. An escape still lies above the
cutoff. An offset of zero is reserved for the empty atom. -/
def biased (n a : ℕ) : ℕ := (if n ≥ 8191 then 8191 else n-1)*524288+a

theorem shared_test (m n a b : ℕ) (ha : a < 524288) (hb : b < 524288) :
    biased m a ||| biased n b < 2^23 ↔ m ≤ 16 ∧ n ≤ 16 := by
  have bound (s t : ℕ) (ht : t < 524288) : biased s t < 2^23 ↔ s ≤ 16 := by
    unfold biased
    split <;> omega
  constructor
  · intro h
    exact ⟨(bound _ _ ha).mp (lt_of_le_of_lt Nat.left_le_or h),
           (bound _ _ hb).mp (lt_of_le_of_lt Nat.right_le_or h)⟩
  · intro h
    exact Nat.or_lt_two_pow ((bound _ _ ha).mpr h.1) ((bound _ _ hb).mpr h.2)

/-- W4. Reference by consecutive pairs, independently of the endpoint
test used by the observer. Nonempty queues only. -/
def ramp (xs : List ℕ) : List ℕ :=
  let q := xs.drop 2
  let good := xs.headD 1 == 0 && (q.zip q.tail).all (fun p => p.1+1 == p.2)
  [1, xs.tail.headD 0, yes good, if good then q.length else 0,
    if good then xs.tail.headD 0 else 0]

/-- The stable queue is strictly increasing. Endpoint equality forces
every intermediate step to be a unit step. Here n is the last index. -/
theorem ramp_of_span (r : ℕ → ℕ) (n : ℕ)
    (h : ∀ j, j < n → r j < r (j+1)) (e : r n = r 0+n) (i : ℕ) (hi : i ≤ n) :
    r i = r 0+i := by
  have gap (a b : ℕ) (hab : a ≤ b) (hb : b ≤ n) : r a + (b-a) ≤ r b := by
    induction b with
    | zero => have : a = 0 := by omega
              subst a
              simp
    | succ b ih =>
      by_cases he : a = b+1
      · simp [he]
      have := ih (by omega) (by omega)
      have := h b (by omega)
      omega
  have := gap 0 i (by omega) hi
  have := gap i n hi (by omega)
  omega

/-- V5. The primary window is occupied even when it has no singleton. -/
def windows (xs : List ℕ) : List ℕ :=
  let m := xs.headD 0
  let ds := xs.drop 2
  let used := (xs.tail.map (fun d => 96*d/m)).eraseDups.length
  [ds.length, used-1, 96-used]

/-- R4. A clean call that actually took the vector path ends in 1..64
table bytes. Zero denotes any refusal. -/
def remainder (xs : List ℕ) : List ℕ :=
  match tile xs with
  | _ :: n :: _ :: 1 :: _ => [if n ≥ 129 then (n-1)%64+1 else 0]
  | _ => [0]

/-- Nonoverlapping pairs only. Two histograms, indexed by length minus
one, charge both the old table updates and the remaining new update. -/
def tails (xs : List ℕ) : List ℕ :=
  let a := xs.headD 0
  let b := xs.tail.headD 0
  let ok := a > 0 && b > 0
  let old := if ok then [a,b] else []
  let fresh := if ok then [(a+b-1)%64+1] else []
  let hist := fun (ls : List ℕ) => (List.range 64).map fun i => ls.count (i+1)
  [1, yes (a > 0), yes ok, yes (ok && a+b > 64)] ++ hist old ++ hist fresh

theorem tail_bytes (a b : ℕ) (ha : 0 < a) (hb : 0 < b) (ha' : a ≤ 64) (hb' : b ≤ 64) :
    (a+b-1)%64+1+(if a+b > 64 then 64 else 0) = a+b := by
  split <;> omega

def counts (tag : ℕ) : List ℕ → List ℕ :=
  match tag with
  | 14 => sparse
  | 15 => lengths
  | 16 => ramp
  | 17 => windows
  | 18 => remainder
  | 19 => tails
  | _ => fun _ => []

end LeanBwt.AdditionalFacts
