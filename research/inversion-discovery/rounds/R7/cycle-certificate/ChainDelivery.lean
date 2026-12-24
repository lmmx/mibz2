/-
R7 cycle-certificate: the chain-delivery law behind the closure contract (core Lean, no Mathlib).

For ANY map f : α → α (psi of ANY column L, one cycle or many) and labelling g : α → β (row ↦ F-byte):
if every delivered record (start, len, stop, word) is a TRUE fact about f (stop = f^len start and
word = the forward word of start of that length) and the records are chained from p (each starts where
the previous one stopped), then the concatenated words equal the reference walk word of total length from p.
No single-cycle hypothesis is used: orbit-local records + chained (or stitch-checked) delivery reproduce the
reference walk on every (L, p), including multi-cycle and periodic psi.  A record fact that was derived by
single-text arithmetic is outside the hypothesis `allTrue`, which is exactly where a standalone certificate
would be needed.
-/

def iter {α : Type} (f : α → α) : Nat → α → α
  | 0, x => x
  | n + 1, x => iter f n (f x)

def walkWord {α β : Type} (f : α → α) (g : α → β) : Nat → α → List β
  | 0, _ => []
  | k + 1, x => g x :: walkWord f g k (f x)

theorem walkWord_add {α β : Type} (f : α → α) (g : α → β) :
    ∀ (a b : Nat) (x : α), walkWord f g (a + b) x = walkWord f g a x ++ walkWord f g b (iter f a x)
  | 0, b, x => by simp [walkWord, iter]
  | a + 1, b, x => by
    have h : a + 1 + b = (a + b) + 1 := by omega
    rw [h]
    simp only [walkWord, iter, List.cons_append]
    rw [walkWord_add f g a b (f x)]

structure Rec (α β : Type) where
  start : α
  len : Nat
  stop : α
  word : List β

def Rec.isTrue {α β : Type} (f : α → α) (g : α → β) (r : Rec α β) : Prop :=
  r.stop = iter f r.len r.start ∧ r.word = walkWord f g r.len r.start

def chained {α β : Type} : α → List (Rec α β) → Prop
  | _, [] => True
  | x, r :: rs => r.start = x ∧ chained r.stop rs

def allTrue {α β : Type} (f : α → α) (g : α → β) : List (Rec α β) → Prop
  | [] => True
  | r :: rs => r.isTrue f g ∧ allTrue f g rs

def totalLen {α β : Type} : List (Rec α β) → Nat
  | [] => 0
  | r :: rs => r.len + totalLen rs

def output {α β : Type} : List (Rec α β) → List β
  | [] => []
  | r :: rs => r.word ++ output rs

theorem chain_delivers {α β : Type} (f : α → α) (g : α → β) :
    ∀ (rs : List (Rec α β)) (x : α), chained x rs → allTrue f g rs →
      output rs = walkWord f g (totalLen rs) x
  | [], x, _, _ => by simp [output, totalLen, walkWord]
  | r :: rs, x, hc, ht => by
    obtain ⟨hs, hc'⟩ := hc
    obtain ⟨⟨hstop, hword⟩, ht'⟩ := ht
    have ih := chain_delivers f g rs r.stop hc' ht'
    simp only [output, totalLen]
    rw [walkWord_add, ih, hword, hstop, hs]

theorem iter_add {α : Type} (f : α → α) :
    ∀ (a b : Nat) (y : α), iter f (a + b) y = iter f b (iter f a y)
  | 0, b, y => by simp [iter]
  | a + 1, b, y => by
    have h : a + 1 + b = (a + b) + 1 := by omega
    rw [h]; simp only [iter]; exact iter_add f a b (f y)

/-- where the chain stops (its last record's stop row; x for the empty chain) -/
def lastStop {α β : Type} : α → List (Rec α β) → α
  | x, [] => x
  | _, r :: rs => lastStop r.stop rs

/-- Closure: the chain's final stop row is f^(total length) of its start.  So "the chain is back at p after
    total length c" is a TRUE statement psi^c(p) = p: the walk from p is c-periodic and the reference output
    is W^inf cut at n (W = the chain's output), whatever the cycle structure of psi.  The closure compare
    (lastStop = p, totalLen = c) is therefore an exact certificate for this delivery, at one compare. -/
theorem chain_closure {α β : Type} (f : α → α) (g : α → β) :
    ∀ (rs : List (Rec α β)) (x : α), chained x rs → allTrue f g rs →
      iter f (totalLen rs) x = lastStop x rs
  | [], x, _, _ => by simp [totalLen, iter, lastStop]
  | r :: rs, x, hc, ht => by
    obtain ⟨hs, hc'⟩ := hc
    obtain ⟨⟨hstop, _⟩, ht'⟩ := ht
    have ih := chain_closure f g rs r.stop hc' ht'
    simp only [totalLen, lastStop]
    rw [iter_add, ← hs, ← hstop, ih]
