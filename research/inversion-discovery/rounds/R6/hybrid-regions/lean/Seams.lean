/-!
R6 hybrid-regions: seam composition is exact (core Lean 4, no Mathlib).

A hybrid decoder computes, for each retained row x, the successor and the word by a
class-specific mechanism (a router `P` picks the mechanism per run).  If every mechanism
agrees with the true first-return map `g` and word map `w` on the rows it is routed, then
the glued maps agree with `(g, w)` on the whole retained set `S` (closed under `g`), so the
tour from the primary row and the spelled output are identical.  The seam (a successor in
another class) needs no special handling in shared coordinates; a mechanism that works in
private coordinates is the conjugate `dec ∘ d ∘ enc`, exact when `dec (enc x) = x`, and the
conversion is the seam's price.  Class-specific band structures (different retained sets per
region) reduce to this by the tower law (lean-bwt FirstReturn.lean, firstReturn_subset_*).
-/

namespace Seams

def iter {α : Type} (f : α → α) : Nat → α → α
  | 0, a => a
  | n + 1, a => iter f n (f a)

def spell {α β : Type} (w : α → List β) (f : α → α) : Nat → α → List β
  | 0, _ => []
  | n + 1, a => w a ++ spell w f n (f a)

def glue {α : Type} (P : α → Bool) (d1 d2 : α → α) : α → α :=
  fun x => if P x then d1 x else d2 x

def glueW {α β : Type} (P : α → Bool) (w1 w2 : α → List β) : α → List β :=
  fun x => if P x then w1 x else w2 x

theorem glue_agrees {α : Type} (S : α → Prop) (P : α → Bool) (g d1 d2 : α → α)
    (h1 : ∀ x, S x → P x = true → d1 x = g x)
    (h2 : ∀ x, S x → P x = false → d2 x = g x) :
    ∀ x, S x → glue P d1 d2 x = g x := by
  intro x hx
  unfold glue
  cases hp : P x with
  | true => simp; exact h1 x hx hp
  | false => simp; exact h2 x hx hp

theorem glueW_agrees {α β : Type} (S : α → Prop) (P : α → Bool) (w w1 w2 : α → List β)
    (h1 : ∀ x, S x → P x = true → w1 x = w x)
    (h2 : ∀ x, S x → P x = false → w2 x = w x) :
    ∀ x, S x → glueW P w1 w2 x = w x := by
  intro x hx
  unfold glueW
  cases hp : P x with
  | true => simp; exact h1 x hx hp
  | false => simp; exact h2 x hx hp

/-- Tour equality: maps that agree on an invariant set have the same orbit from inside it. -/
theorem iter_eq_on {α : Type} (S : α → Prop) (g h : α → α)
    (hS : ∀ x, S x → h x = g x) (hc : ∀ x, S x → S (g x)) :
    ∀ n a, S a → iter h n a = iter g n a ∧ S (iter g n a) := by
  intro n
  induction n with
  | zero => intro a ha; exact ⟨rfl, ha⟩
  | succ k ih =>
    intro a ha
    have e : h a = g a := hS a ha
    have hg : S (g a) := hc a ha
    obtain ⟨h1, h2⟩ := ih (g a) hg
    refine ⟨?_, ?_⟩
    · show iter h k (h a) = iter g k (g a)
      rw [e]; exact h1
    · exact h2

/-- Output equality: the spelled text from the primary row is the same. -/
theorem spell_eq_on {α β : Type} (S : α → Prop) (g h : α → α) (w v : α → List β)
    (hS : ∀ x, S x → h x = g x) (hW : ∀ x, S x → v x = w x) (hc : ∀ x, S x → S (g x)) :
    ∀ n a, S a → spell v h n a = spell w g n a := by
  intro n
  induction n with
  | zero => intro a _; rfl
  | succ k ih =>
    intro a ha
    show v a ++ spell v h k (h a) = w a ++ spell w g k (g a)
    rw [hW a ha, hS a ha]
    exact congrArg (w a ++ ·) (ih (g a) (hc a ha))

/-- The hybrid: routed mechanisms, exact per class, spell exactly the true text. -/
theorem hybrid_exact {α β : Type} (S : α → Prop) (P : α → Bool) (g d1 d2 : α → α)
    (w w1 w2 : α → List β)
    (h1 : ∀ x, S x → P x = true → d1 x = g x) (h2 : ∀ x, S x → P x = false → d2 x = g x)
    (k1 : ∀ x, S x → P x = true → w1 x = w x) (k2 : ∀ x, S x → P x = false → w2 x = w x)
    (hc : ∀ x, S x → S (g x)) (p : α) (hp : S p) (n : Nat) :
    spell (glueW P w1 w2) (glue P d1 d2) n p = spell w g n p :=
  spell_eq_on S g (glue P d1 d2) w (glueW P w1 w2)
    (glue_agrees S P g d1 d2 h1 h2) (glueW_agrees S P w w1 w2 k1 k2) hc n p hp

/-- Private coordinates: a conjugated mechanism is exact when decode ∘ encode = id. -/
theorem conj_agrees {α γ : Type} (S : α → Prop) (g : α → α) (enc : α → γ) (dec : γ → α)
    (d : γ → γ) (hd : ∀ x, S x → dec (d (enc x)) = g x) :
    ∀ x, S x → (fun y => dec (d (enc y))) x = g x := hd

end Seams
