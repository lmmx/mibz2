/-
R5 band-record-floor: maximal-band minimality (core Lean 4, no Mathlib).
A record set is a split of the D-ordered row list into nonempty intervals on each of which the key
(translation I(x) - x, word W(x)) is constant.  `breaks l` counts adjacent unequal keys.  Any such split has
at least breaks l + 1 parts; the maximal-band split attains it, so P_G = breaks + 1 is the exact minimum.
-/
def breaks {α : Type} [DecidableEq α] : List α → Nat
  | a :: b :: t => (if a = b then 0 else 1) + breaks (b :: t)
  | _ => 0

def Const {α : Type} (p : List α) : Prop := ∀ x, x ∈ p → ∀ y, y ∈ p → x = y

theorem breaks_append {α : Type} [DecidableEq α] :
    ∀ (p q : List α), breaks (p ++ q) ≤ breaks p + 1 + breaks q := by
  intro p q
  induction p with
  | nil => simp [breaks]
  | cons a t ih =>
    cases t with
    | nil =>
      cases q with
      | nil => simp [breaks]
      | cons b u =>
        show (if a = b then 0 else 1) + breaks (b :: u) ≤ breaks [a] + 1 + breaks (b :: u)
        have : (if a = b then 0 else 1) ≤ 1 := by split <;> omega
        simp [breaks]; omega
    | cons b t' =>
      show (if a = b then 0 else 1) + breaks ((b :: t') ++ q)
          ≤ ((if a = b then 0 else 1) + breaks (b :: t')) + 1 + breaks q
      omega

theorem breaks_const {α : Type} [DecidableEq α] :
    ∀ (p : List α), Const p → breaks p = 0 := by
  intro p
  induction p with
  | nil => intro _; simp [breaks]
  | cons a t ih =>
    intro h
    cases t with
    | nil => simp [breaks]
    | cons b t' =>
      have hab : a = b := h a (by simp) b (by simp)
      have ht : Const (b :: t') := fun x hx y hy =>
        h x (List.mem_cons_of_mem a hx) y (List.mem_cons_of_mem a hy)
      have := ih ht
      show (if a = b then 0 else 1) + breaks (b :: t') = 0
      simp [hab, this]

/-- Any split of a list into constant pieces has at least `breaks + 1` pieces (for a nonempty list). -/
theorem split_lower_bound {α : Type} [DecidableEq α] :
    ∀ (parts : List (List α)), (∀ p, p ∈ parts → Const p) → parts ≠ [] →
      breaks parts.flatten + 1 ≤ parts.length := by
  intro parts
  induction parts with
  | nil => intro _ h; exact absurd rfl h
  | cons p ps ih =>
    intro hc _
    have hp : breaks p = 0 := breaks_const p (hc p (by simp))
    have hps : ∀ q, q ∈ ps → Const q := fun q hq => hc q (List.mem_cons_of_mem p hq)
    show breaks (p ++ ps.flatten) + 1 ≤ ps.length + 1
    cases ps with
    | nil => simp [hp]
    | cons q qs =>
      have h1 := ih hps (by simp)
      have h2 := breaks_append p (List.flatten (q :: qs))
      rw [hp] at h2
      simp only [List.length_cons] at h1 ⊢
      omega
