import Std
set_option autoImplicit false

/- Conditional bridge to the forward walk in LeanBwt.Inversion.  A local
   certificate at every original row supplies both its digit and next row.
   No primitivity or coverage assumption. -/
namespace Radix

variable {n : Nat} (a b : Nat) (next : Fin n → Fin n) (digit : Fin n → Nat)

def bias : Nat → Nat
  | 0 => 0
  | k + 1 => a * bias k + b

def finish (x : Fin n) : Nat → Fin n
  | 0 => x
  | k + 1 => next (finish x k)

def code (x : Fin n) : Nat → Nat
  | 0 => 0
  | k + 1 => a * code x k + digit (finish next x k)

theorem folded
    (cert : ∀ x, a * x.val + b = n * digit x + (next x).val)
    (x : Fin n) (k : Nat) :
    a ^ k * x.val + bias a b k =
      n * code a next digit x k + (finish next x k).val := by
  induction k with
  | zero => simp [bias, code, finish]
  | succ k ih =>
    rw [Nat.pow_succ, bias, code, finish]
    have step := cert (finish next x k)
    calc
      _ = a * (a ^ k * x.val + bias a b k) + b := by grind
      _ = _ := by rw [ih]; grind

theorem decode
    (cert : ∀ x, a * x.val + b = n * digit x + (next x).val)
    (x : Fin n) (k : Nat) :
    let z := a ^ k * x.val + bias a b k
    (z / n, z % n) = (code a next digit x k, (finish next x k).val) := by
  dsimp
  rw [folded a b next digit cert, Nat.add_comm]
  have h := (finish next x k).isLt
  rw [Nat.add_mul_div_left _ _ (Nat.zero_lt_of_lt h), Nat.div_eq_of_lt h,
      Nat.zero_add, Nat.add_mul_mod_self_left, Nat.mod_eq_of_lt h]

theorem lastDigit (hd : ∀ x, digit x < a) (x : Fin n) (k : Nat) :
    (code a next digit x (k+1) / a, code a next digit x (k+1) % a) =
      (code a next digit x k, digit (finish next x k)) := by
  rw [code, Nat.add_comm]
  have h := hd (finish next x k)
  rw [Nat.add_mul_div_left _ _ (Nat.zero_lt_of_lt h), Nat.div_eq_of_lt h,
      Nat.zero_add, Nat.add_mul_mod_self_left, Nat.mod_eq_of_lt h]

/-- Stable adjacent positions in a constant L run advance together.
    Two agreements in that same run force slope one. -/
theorem onePerRun (x y q d : Nat) (ha : 1 < a) (hd : 0 < d)
    (left : a*x + b = n*q + y)
    (right : a*(x+d) + b = n*q + (y+d)) : False := by
  have bigger := Nat.mul_lt_mul_of_pos_right ha hd
  rw [Nat.one_mul] at bigger
  rw [Nat.mul_add] at right
  omega
end Radix

namespace Radix
/-- Even if two different quotient digits can name the same label, consecutive
    matching rows of a single run must be far apart. Here s = slope - 1. -/
theorem repeatedLabelGap {n x y b q q' d s : Nat}
    (hs : 0 < s) (hd : 0 < d)
    (left : (s+1)*x + b = n*q + y)
    (right : (s+1)*(x+d) + b = n*q' + (y+d)) :
    n ≤ s*d := by
  rw [Nat.mul_add, Nat.succ_mul s d] at right
  have pos := Nat.mul_pos hs hd
  have rise : q < q' := by
    apply Nat.lt_of_not_le
    intro h
    have := Nat.mul_le_mul_left n h
    omega
  have step := Nat.mul_le_mul_left n (show q + 1 ≤ q' from rise)
  rw [Nat.mul_succ] at step
  omega
end Radix
