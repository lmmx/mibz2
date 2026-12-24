/-! R4 offset-rule-visits: list-level law behind rigid-image fusion (RIF).
Along the time-ordered tour from the kept start p, every removed row's word is appended to the open composite
of the preceding kept row. The contracted tour spells the same text, and it makes exactly
1 + (number of kept rows after p) visits (Open's `taken == m` test becomes `taken == m*`). -/
namespace RIF

def cat {α : Type} : List (List α) → List α
  | [] => []
  | w :: ws => w ++ cat ws

/-- `acc` is the open composite word; `true` = kept row, `false` = removed row. -/
def go {α : Type} (acc : List α) : List (List α × Bool) → List (List α)
  | [] => [acc]
  | (w, true) :: rest => acc :: go w rest
  | (w, false) :: rest => go (acc ++ w) rest

theorem cat_go {α : Type} (acc : List α) (l : List (List α × Bool)) :
    cat (go acc l) = acc ++ cat (l.map Prod.fst) := by
  induction l generalizing acc with
  | nil => simp [go, cat]
  | cons hd rest ih =>
    obtain ⟨w, b⟩ := hd
    cases b with
    | true => simp [go, cat, ih]
    | false => simp [go, cat, ih, List.append_assoc]

/-- The contracted tour from p spells exactly what the full tour spells. -/
theorem contracted_spells {α : Type} (p : List α) (l : List (List α × Bool)) :
    cat (go p l) = cat (p :: l.map Prod.fst) := by
  simp [cat_go, cat]

/-- Visit count of the contracted tour: the start plus every kept row. -/
theorem length_go {α : Type} (acc : List α) (l : List (List α × Bool)) :
    (go acc l).length = 1 + (l.filter (fun x => x.2)).length := by
  induction l generalizing acc with
  | nil => simp [go]
  | cons hd rest ih =>
    obtain ⟨w, b⟩ := hd
    cases b with
    | true => simp [go, ih] <;> omega
    | false => simp [go, ih]

/-- Heads whose chains carry equal part sequences get equal composite words (one code per group). -/
theorem composite_eq_of_parts {α : Type} (a b : List (List α)) (h : a = b) : cat a = cat b := by
  rw [h]

end RIF
