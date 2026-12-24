/-
kempa-lz: arithmetic core of the lanes lemma for fixed-power (Psi^tau) walks. Core Lean 4, no Mathlib.

Setting. The labelled walk of Kempa s5.1 / #4007 must reach the rows of the sample times 0, tau, 2tau, ...
(the multiples of tau below n), starting from the only row of known time, the primary row (time 0).
A lane started at an anonymous row of (unknown) time s and advanced by Psi^tau visits the times
s, s + tau, s + 2tau, ... (before wrapping at n). We show: such a lane visits a needed time iff
s % tau = 0, and then every one of its steps is needed; otherwise none is. So a decoder that cannot read
s % tau either follows one dependent chain from time 0 (ceil(n/tau) - 1 dependent steps) or pays for lanes
of which only those with s % tau = 0 contribute: with starts of unknown residue the useful fraction of lane
work is the fraction of starts with residue 0, not a design choice.
-/

theorem lane_residue (s j tau : Nat) : (s + j * tau) % tau = s % tau :=
  Nat.add_mul_mod_self_right s j tau

theorem lane_hits_needed_iff (s j tau : Nat) :
    (s + j * tau) % tau = 0 ↔ s % tau = 0 := by
  rw [lane_residue]

/-- number of needed (multiple-of-tau) times among the first `len` steps of a lane started at time `s` -/
def neededCount (s tau : Nat) : Nat → Nat
  | 0 => 0
  | k + 1 => neededCount s tau k + (if (s + k * tau) % tau = 0 then 1 else 0)

theorem neededCount_eq (s tau len : Nat) :
    neededCount s tau len = if s % tau = 0 then len else 0 := by
  induction len with
  | zero => simp [neededCount]
  | succ k ih =>
    simp only [neededCount, ih, lane_residue]
    by_cases h : s % tau = 0 <;> simp [h]

/-- a lane whose start residue is not 0 contributes nothing to the sampled walk, however long it runs -/
theorem lane_useless (s tau len : Nat) (h : s % tau ≠ 0) : neededCount s tau len = 0 := by
  rw [neededCount_eq]; simp [h]

/-- the single-chain alternative: reaching sample k from time 0 by Psi^tau steps takes k dependent steps,
    so the last of the ceil(n/tau) samples sits at depth ceil(n/tau) - 1 -/
def chainDepth (k : Nat) : Nat := k

theorem chain_depth_last (n tau : Nat) (_ht : 0 < tau) :
    chainDepth ((n + tau - 1) / tau - 1) = (n + tau - 1) / tau - 1 := rfl
