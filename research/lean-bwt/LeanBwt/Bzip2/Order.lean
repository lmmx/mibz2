module

public import Mathlib.Order.Defs.LinearOrder

/-!
# Shared Diamond-Free `LinearOrder UInt8` Instance

Single canonical `LinearOrder UInt8` instance shared across `LeanBwt.Routes`,
`LeanBwt.BackEnd`, `LeanBwt.Settlement`, and `LeanBwt.EndToEnd`, reusing Lean core's
`LE`, `LT`, `Min`, `Max`, `Ord`, and decidable comparison instances so there are no
order diamonds when instantiating `LeanBwt.BWT` / `LeanBwt.Inversion` on `UInt8`.
-/

@[expose] public section

namespace LeanBwt.Bzip2

/-- Diamond-free `LinearOrder UInt8` reusing Lean core's `LE`, `LT`, `Min`, `Max`, `Ord`,
and decidable comparison instances. -/
instance instLinearOrderUInt8 : LinearOrder UInt8 where
  le_refl a := Nat.le_refl a.toNat
  le_trans _ _ _ h1 h2 := Nat.le_trans h1 h2
  lt_iff_le_not_ge a b := by
    rw [UInt8.lt_iff_toNat_lt, UInt8.le_iff_toNat_le, UInt8.le_iff_toNat_le]; omega
  le_antisymm _ _ h1 h2 := UInt8.toNat_inj.mp (Nat.le_antisymm h1 h2)
  le_total a b := Nat.le_total a.toNat b.toNat
  toDecidableLE := inferInstance
  toDecidableEq := inferInstance
  toDecidableLT := inferInstance
  min := min
  max := max
  min_def _ _ := rfl
  max_def _ _ := rfl
  compare := compare
  compare_eq_compareOfLessAndEq _ _ := rfl

end LeanBwt.Bzip2
