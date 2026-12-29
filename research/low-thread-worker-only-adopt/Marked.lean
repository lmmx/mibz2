import LeanBwt.Cost

/-!
# A joint unit count for the two worker kernels

Input is the list of maximal runs. The unique run containing the primary
row records how many rows flank that row. Width classification precedes
splitting, so even a one-row flank of a thick run is a strip in Open.
The identities are local and therefore also hold on partial run lists.
-/
namespace LeanBwt.WorkerRoutes

inductive Run where
  | plain (extra : ℕ)       -- width is extra + 1
  | marked (left right : ℕ)
  deriving Repr

def width : Run → ℕ
  | .plain e => e + 1
  | .marked l r => l + 1 + r

def flanks (l r : ℕ) : ℕ := (if l = 0 then 0 else 1) + (if r = 0 then 0 else 1)

/-- Slot pairs in Cells after isolating the marked row. -/
def slots : Run → ℕ
  | .plain _ => 1
  | .marked l r => 1 + flanks l r

def pinned : Run → ℕ
  | .plain _ => 0
  | .marked _ _ => 1

def strips (t : ℕ) (x : Run) := if width x ≤ t then 0 else slots x - pinned x
def retained (t : ℕ) (x : Run) := if width x ≤ t then width x else pinned x

/-- Equal-adjacency pairs in thin runs still joined after isolating the marker. -/
def joins (t : ℕ) (x : Run) := if width x ≤ t then width x - slots x else 0

def count (f : Run → ℕ) (xs : List Run) := (xs.map f).sum

theorem one (t : ℕ) (x : Run) :
    retained t x + strips t x = slots x + joins t x := by
  have lo : pinned x ≤ slots x := by
    cases x <;> simp [pinned, slots]
  have hi : slots x ≤ width x := by
    cases x with
    | plain e => simp [slots, width]
    | marked l r =>
      cases l <;> cases r <;> simp [slots, flanks, width] <;> omega
  by_cases h : width x ≤ t <;> simp [retained, strips, joins, h] <;> omega

theorem ledger (t : ℕ) (xs : List Run) :
    count (retained t) xs + count (strips t) xs = count slots xs + count (joins t) xs := by
  induction xs with
  | nil => simp [count]
  | cons x xs ih =>
    simp only [count, List.map_cons, List.sum_cons] at *
    have := one t x
    omega

/-- The eager density check reads the CAP=127 record count, before
allocating any slots. Every original maximal run has at least one record,
and at most one marked run contributes at most two extra slots. -/
theorem densityRefusal (xs : List Run) (records : ℕ)
    (cover : xs.length ≤ records) (unique : count pinned xs ≤ 1)
    (dense : count width xs ≤ 10 * (count slots xs - 2)) :
    count width xs ≤ 10 * records := by
  have bound : ∀ ys, count slots ys ≤ ys.length + 2 * count pinned ys := by
    intro ys
    induction ys with
    | nil => simp [count]
    | cons y ys ih =>
      have step : slots y ≤ 1 + 2 * pinned y := by
        cases y with
        | plain e => simp [slots, pinned]
        | marked l r =>
          cases l <;> cases r <;> simp [slots, pinned, flanks]
      simp only [count, List.map_cons, List.sum_cons, List.length_cons] at *
      omega
  have := bound xs
  omega

/-- Open's auxiliary IET starts with one piece per strip plus gap terminals.
The left counts steps, retained rows and pieces left to seal. The right
separates eager slots, extra thin links, terminals and strict comparisons.
The premise is the constructor interface, not an equivalence proof for Rust. -/
theorem construction {α ι : Type*} [DecidableEq ι] (t gaps : ℕ) (xs : List Run)
    (S : WordIET α ι) (wf : S.WellFormed)
    (init : S.top.length = count (strips t) xs + gaps) :
    let m := count (retained t) xs
    let (last, c) := elimToWidth m S wf
    c.steps + m + last.top.length =
      count slots xs + count (joins t) xs + gaps + c.botWins + c.topWins := by
  have spec := elimToWidth_spec (count (retained t) xs) S wf
  have steps := elimToWidth_steps_eq_sum_cases (count (retained t) xs) S wf
  have pieces := spec.2.2.2.2.2.2.2.1
  have balance := ledger t xs
  dsimp only at steps pieces ⊢
  omega

/-- For a represented single cycle the retained term is the actual tour
length. Keep this separate from the zero-word auxiliary IET. -/
theorem chase {n : ℕ} {α ι : Type*} [DecidableEq ι]
    {π : Equiv.Perm (Fin n)} {L : Fin n → α} {S : WordIET α ι}
    (h : S.Represents π L) (hw : ∀ a ∈ S.top, 0 < (S.word a).length)
    (cyc : ∀ u v : Fin n, ∃ k : ℕ, π.symm^[k] u = v)
    {p : Fin n} (hp : p.val < S.totalWidth) {r : ℕ} (hr : r < (S.wordAt p.val).length)
    (t : ℕ) (xs : List Run) (size : S.totalWidth = count (retained t) xs) :
    readoutTourLength S h.wf hw p.val hp r n + count (strips t) xs =
      count slots xs + count (joins t) xs := by
  rw [(tourLength_eq_totalWidth_of_singleCycle h hw cyc hp hr).2, size]
  exact ledger t xs

/-- Width 37, two runs, three eager slots and one strip in both columns. -/
example :
    let a : List Run := [.marked 0 1, .plain 34]
    let b : List Run := [.marked 0 15, .plain 20]
    count width a = count width b ∧ count slots a = count slots b ∧
    count (strips 16) a = count (strips 16) b ∧
    count (retained 16) b = 8 * count (retained 16) a := by decide

end LeanBwt.WorkerRoutes
