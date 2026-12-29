/-!
# Fusing the prefix-group reader's two lookups into one command per visit

The reference reader of #4020 (run-text-fold, `predict.py`, `decode`) keeps an L row `q`. Each step looks up
the part containing `q`, which gives an origin `f q` and a word `W q`, then looks up the terminal containing
that origin, which gives a letter `c (f q)` and the next L row `g (f q)`. It emits `W q`, then the letter.

The decoder here keeps the origin instead. It stores, for every origin `y`, the next origin `f (g y)` and the
letter `c y`, and, at `f q`, the word `W q` of the part that produced it. Each origin is produced by exactly
one part (the queue consumes every origin unit once), so `f` is injective and that store is well defined.

`fused_eq_ref` says the two readers emit the same letters from the same start, step for step.
`fused_add` says a walk cut at any step is the concatenation of its two pieces, which is what the laned
walk relies on when it joins segments that end at rulers. `store_functional` is why the store is well defined.

Core Lean only. These are statements about the reader's model; they do not prove the Rust.
-/

namespace PrefixGroup

variable {Q Y α : Type}

/-- The reference reader: `k` steps from L row `q`. -/
def ref (f : Q → Y) (W : Q → List α) (c : Y → α) (g : Y → Q) : Nat → Q → List α
  | 0, _ => []
  | k + 1, q => W q ++ c (f q) :: ref f W c g k (g (f q))

/-- The fused reader: `k` steps from origin `y`, one command per step. -/
def fused (next : Y → Y) (win : Y → List α) (c : Y → α) : Nat → Y → List α
  | 0, _ => []
  | k + 1, y => win y ++ c y :: fused next win c k (next y)

/-- Writing `W q` at `f q` for every `q` stores one word per origin when `f` is injective. -/
theorem store_functional (f : Q → Y) (W : Q → List α) (inj : ∀ a b, f a = f b → a = b)
    (a b : Q) (h : f a = f b) : W a = W b := by
  rw [inj a b h]

/-- The fused reader emits exactly what the reference reader does, from the origin of its start. -/
theorem fused_eq_ref (f : Q → Y) (W : Q → List α) (c : Y → α) (g : Y → Q)
    (next : Y → Y) (win : Y → List α)
    (hnext : ∀ y, next y = f (g y)) (hwin : ∀ q, win (f q) = W q) :
    ∀ k q, fused next win c k (f q) = ref f W c g k q := by
  intro k
  induction k with
  | zero => intro q; rfl
  | succ k ih =>
    intro q
    simp only [fused, ref, hwin, hnext, ih]

/-- Iterating a step function. -/
def iter (next : Y → Y) : Nat → Y → Y
  | 0, y => y
  | k + 1, y => iter next k (next y)

/-- A walk of `a + b` steps is its first `a` steps, then `b` steps from where they stop. -/
theorem fused_add (next : Y → Y) (win : Y → List α) (c : Y → α) :
    ∀ a b y, fused next win c (a + b) y = fused next win c a y ++ fused next win c b (iter next a y) := by
  intro a
  induction a with
  | zero => intro b y; simp [fused, iter]
  | succ a ih =>
    intro b y
    rw [Nat.succ_add]
    simp only [fused, iter, ih, List.append_assoc, List.cons_append]

/-- Segments joined in ruler order: any list of segment lengths, consumed in order, rebuilds the walk. -/
def joined (next : Y → Y) (win : Y → List α) (c : Y → α) : List Nat → Y → List α
  | [], _ => []
  | a :: rest, y => fused next win c a y ++ joined next win c rest (iter next a y)

theorem joined_eq (next : Y → Y) (win : Y → List α) (c : Y → α) :
    ∀ (ls : List Nat) y, joined next win c ls y = fused next win c (ls.foldr (· + ·) 0) y := by
  intro ls
  induction ls with
  | nil => intro y; rfl
  | cons a rest ih =>
    intro y
    simp only [joined, List.foldr, fused_add, ih]

end PrefixGroup
