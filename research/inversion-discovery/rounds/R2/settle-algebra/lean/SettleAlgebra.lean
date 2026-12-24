/-
settle-algebra (R2): the two algebraic facts the word-level CRC construction rests on, in core Lean 4
(no Mathlib).  Stated over an abstract commutative semiring bundled locally (`CSR`), so they apply to
GF(2)[x]/P (bzip2's CRC ring) and to unreduced GF(2)[x]; a `Nat` instance shows the laws are satisfiable.

1. `horner_eq_terms`: the serial CRC register update over segments (acc := acc * x^len + c) equals the
   independent position-weighted sum  a * x^(total) + sum_i c_i * x^(bytes after segment i).
   Hence each visit's term can be formed independently (no serial dependency between visits).
2. `red_sum`: an additive reduction map (the quotient GF(2)[x] -> GF(2)[x]/P) commutes with the sum,
   so terms may be XOR-accumulated unreduced and reduced once per tile.
-/

structure CSR (R : Type) where
  zero : R
  one : R
  add : R → R → R
  mul : R → R → R
  add_assoc : ∀ a b c, add (add a b) c = add a (add b c)
  add_comm : ∀ a b, add a b = add b a
  zero_add : ∀ a, add zero a = a
  mul_assoc : ∀ a b c, mul (mul a b) c = mul a (mul b c)
  one_mul : ∀ a, mul one a = a
  mul_one : ∀ a, mul a one = a
  add_mul : ∀ a b c, mul (add a b) c = add (mul a c) (mul b c)

namespace CSR
variable {R : Type} (S : CSR R)

/-- x^k by repeated multiplication -/
def pow (x : R) : Nat → R
  | 0 => S.one
  | k + 1 => S.mul (pow x k) x

theorem pow_add (x : R) (a b : Nat) : S.pow x (a + b) = S.mul (S.pow x a) (S.pow x b) := by
  induction b with
  | zero => simp [pow, S.mul_one]
  | succ b ih => rw [← Nat.add_assoc, pow, ih, pow, S.mul_assoc]

/-- serial register update over (c, len) segments -/
def horner (x : R) (a : R) : List (R × Nat) → R
  | [] => a
  | (c, l) :: rest => horner x (S.add (S.mul a (S.pow x l)) c) rest

/-- total length of a segment list -/
def total : List (R × Nat) → Nat
  | [] => 0
  | (_, l) :: rest => l + total rest

/-- independent terms: each c_i weighted by x^(length of everything after it) -/
def terms (x : R) : List (R × Nat) → R
  | [] => S.zero
  | (c, _) :: rest => S.add (S.mul c (S.pow x (total rest))) (terms x rest)

theorem horner_eq_terms (x : R) (segs : List (R × Nat)) :
    ∀ a, S.horner x a segs = S.add (S.mul a (S.pow x (total segs))) (S.terms x segs) := by
  induction segs with
  | nil => intro a; simp only [horner, total, terms, pow]; rw [S.mul_one, S.add_comm, S.zero_add]
  | cons hd rest ih =>
    intro a
    obtain ⟨c, l⟩ := hd
    simp only [horner, total, terms]
    rw [ih, S.add_mul, S.mul_assoc, ← S.pow_add, S.add_assoc]

/-- one reduction per tile: an additive map commutes with the term sum -/
def sumList : List R → R
  | [] => S.zero
  | v :: vs => S.add v (sumList vs)

theorem red_sum (red : R → R) (h0 : red S.zero = S.zero)
    (hadd : ∀ a b, red (S.add a b) = S.add (red a) (red b)) :
    ∀ vs : List R, red (S.sumList vs) = S.sumList (vs.map red) := by
  intro vs
  induction vs with
  | nil => simp [sumList, h0]
  | cons v vs ih => simp [sumList, hadd, ih]

end CSR

/-- the laws are satisfiable: Nat is an instance -/
def natCSR : CSR Nat where
  zero := 0
  one := 1
  add := (· + ·)
  mul := (· * ·)
  add_assoc := Nat.add_assoc
  add_comm := Nat.add_comm
  zero_add := Nat.zero_add
  mul_assoc := Nat.mul_assoc
  one_mul := Nat.one_mul
  mul_one := Nat.mul_one
  add_mul := Nat.add_mul

example : natCSR.horner 10 0 [(3, 2), (4, 1), (5, 3)] = natCSR.terms 10 [(3, 2), (4, 1), (5, 3)] := by decide
