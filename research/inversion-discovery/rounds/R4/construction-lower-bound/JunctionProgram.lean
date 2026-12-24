/-
R4 construction-lower-bound: the junction bound for ARBITRARY word programs (core Lean 4, no Mathlib).

A word program is any sequence of steps, each producing a new word from earlier ones:
  atom a        -- an input atom (strip, R-block, I-gap)
  factor i d t  -- any factor (substring) of an earlier word: free (covers splits, copies, LZ-style reuse)
  cat i j       -- concatenation of two earlier words (a composition event)
Any construction order, any sharing (words are referenced by index any number of times) and any number of
free factor/atom steps are allowed. Theorem `program_bound`: the number of DISTINCT bigrams occurring in any
words the program produces is at most the number of `cat` steps. Each cat creates at most one new bigram (its
junction); atoms and factors create none.
-/
namespace JunctionProgram

variable {α : Type}

def bigrams : List α → List (α × α)
  | a :: b :: rest => (a, b) :: bigrams (b :: rest)
  | _ => []

theorem bigrams_cons_sub (x : α) : ∀ (l : List α) (p : α × α), p ∈ bigrams l → p ∈ bigrams (x :: l)
  | [], p, h => by simp [bigrams] at h
  | y :: l, p, h => by
    show p ∈ (x, y) :: bigrams (y :: l)
    exact List.mem_cons.mpr (Or.inr h)

theorem bigrams_append_left : ∀ (u v : List α) (p : α × α), p ∈ bigrams u → p ∈ bigrams (u ++ v)
  | [], _, p, h => by simp [bigrams] at h
  | [_], _, p, h => by simp [bigrams] at h
  | x :: y :: u, v, p, h => by
    have h' : p = (x, y) ∨ p ∈ bigrams (y :: u) := List.mem_cons.mp h
    show p ∈ (x, y) :: bigrams (y :: (u ++ v))
    rcases h' with h' | h'
    · exact List.mem_cons.mpr (Or.inl h')
    · exact List.mem_cons.mpr (Or.inr (bigrams_append_left (y :: u) v p h'))

theorem bigrams_append_right : ∀ (u v : List α) (p : α × α), p ∈ bigrams v → p ∈ bigrams (u ++ v)
  | [], _, _, h => h
  | x :: u, v, p, h => bigrams_cons_sub x (u ++ v) p (bigrams_append_right u v p h)

/-- junction of a concatenation u ++ v -/
def jn (u v : List α) : List (α × α) :=
  match u.getLast?, v.head? with
  | some a, some b => [(a, b)]
  | _, _ => []

theorem jn_length (u v : List α) : (jn u v).length ≤ 1 := by
  unfold jn
  split <;> simp

theorem bigrams_append : ∀ (u v : List α) (p : α × α), p ∈ bigrams (u ++ v) →
    p ∈ bigrams u ∨ p ∈ bigrams v ∨ p ∈ jn u v
  | [], v, p, h => Or.inr (Or.inl h)
  | [x], [], p, h => by simp [bigrams] at h
  | [x], y :: v, p, h => by
    have h' : p = (x, y) ∨ p ∈ bigrams (y :: v) := List.mem_cons.mp h
    rcases h' with h' | h'
    · exact Or.inr (Or.inr (by simp [jn, h']))
    · exact Or.inr (Or.inl h')
  | x :: y :: u, v, p, h => by
    have h' : p = (x, y) ∨ p ∈ bigrams (y :: (u ++ v)) := List.mem_cons.mp h
    rcases h' with h' | h'
    · exact Or.inl (List.mem_cons.mpr (Or.inl h'))
    · rcases bigrams_append (y :: u) v p h' with h1 | h1 | h1
      · exact Or.inl (List.mem_cons.mpr (Or.inr h1))
      · exact Or.inr (Or.inl h1)
      · have hl : (x :: y :: u).getLast? = (y :: u).getLast? := by simp [List.getLast?_cons_cons]
        refine Or.inr (Or.inr ?_)
        unfold jn at h1 ⊢
        rw [hl]
        exact h1

theorem bigrams_factor (w : List α) (d t : Nat) (p : α × α) (h : p ∈ bigrams ((w.drop d).take t)) :
    p ∈ bigrams w := by
  have h1 : p ∈ bigrams ((w.drop d).take t ++ (w.drop d).drop t) := bigrams_append_left _ _ p h
  rw [List.take_append_drop] at h1
  have h2 : p ∈ bigrams (w.take d ++ w.drop d) := bigrams_append_right _ _ p h1
  rw [List.take_append_drop] at h2
  exact h2

def nth : List (List α) → Nat → List α
  | [], _ => []
  | w :: _, 0 => w
  | _ :: ws, n + 1 => nth ws n

theorem nth_mem : ∀ (ws : List (List α)) (i : Nat), nth ws i ∈ ws ∨ nth ws i = []
  | [], _ => Or.inr rfl
  | w :: _, 0 => Or.inl (by simp [nth])
  | _ :: ws, n + 1 => by
    rcases nth_mem ws n with h | h
    · exact Or.inl (by simp [nth, h])
    · exact Or.inr (by simp [nth, h])

inductive Step (α : Type) where
  | atom : α → Step α
  | factor : Nat → Nat → Nat → Step α
  | cat : Nat → Nat → Step α

def newWord (ws : List (List α)) : Step α → List α
  | .atom a => [a]
  | .factor i d t => ((nth ws i).drop d).take t
  | .cat i j => nth ws i ++ nth ws j

def newJ (ws : List (List α)) : Step α → List (α × α)
  | .cat i j => jn (nth ws i) (nth ws j)
  | _ => []

def catCount : List (Step α) → Nat
  | [] => 0
  | .cat _ _ :: rest => catCount rest + 1
  | _ :: rest => catCount rest

def exec : List (Step α) → List (List α) → List (α × α) → List (List α) × List (α × α)
  | [], ws, js => (ws, js)
  | st :: rest, ws, js => exec rest (ws ++ [newWord ws st]) (js ++ newJ ws st)

def Inv (ws : List (List α)) (js : List (α × α)) : Prop := ∀ w ∈ ws, ∀ p ∈ bigrams w, p ∈ js

theorem nth_bigram (ws : List (List α)) (js : List (α × α)) (hI : Inv ws js) (i : Nat) (p : α × α)
    (h : p ∈ bigrams (nth ws i)) : p ∈ js := by
  rcases nth_mem ws i with hm | hm
  · exact hI _ hm p h
  · rw [hm] at h; simp [bigrams] at h

theorem inv_step (ws : List (List α)) (js : List (α × α)) (st : Step α) (hI : Inv ws js) :
    Inv (ws ++ [newWord ws st]) (js ++ newJ ws st) := by
  intro w hw p hp
  rcases List.mem_append.mp hw with hw | hw
  · exact List.mem_append.mpr (Or.inl (hI w hw p hp))
  · have hw' : w = newWord ws st := List.mem_singleton.mp hw
    subst hw'
    cases st with
    | atom a => simp [newWord, bigrams] at hp
    | factor i d t =>
      exact List.mem_append.mpr (Or.inl (nth_bigram ws js hI i p (bigrams_factor _ d t p hp)))
    | cat i j =>
      rcases bigrams_append _ _ p hp with h | h | h
      · exact List.mem_append.mpr (Or.inl (nth_bigram ws js hI i p h))
      · exact List.mem_append.mpr (Or.inl (nth_bigram ws js hI j p h))
      · exact List.mem_append.mpr (Or.inr h)

theorem exec_inv : ∀ (prog : List (Step α)) (ws : List (List α)) (js : List (α × α)), Inv ws js →
    Inv (exec prog ws js).1 (exec prog ws js).2
  | [], _, _, h => h
  | st :: rest, ws, js, h => exec_inv rest _ _ (inv_step ws js st h)

theorem exec_len : ∀ (prog : List (Step α)) (ws : List (List α)) (js : List (α × α)),
    (exec prog ws js).2.length ≤ js.length + catCount prog
  | [], _, _ => by simp [exec, catCount]
  | st :: rest, ws, js => by
    have ih := exec_len rest (ws ++ [newWord ws st]) (js ++ newJ ws st)
    cases st with
    | atom a =>
      simp only [exec, catCount, newJ, List.append_nil] at ih ⊢
      exact ih
    | factor i d t =>
      simp only [exec, catCount, newJ, List.append_nil] at ih ⊢
      exact ih
    | cat i j =>
      have hj := jn_length (nth ws i) (nth ws j)
      simp only [exec, catCount, newJ, List.length_append] at ih ⊢
      omega

theorem nodup_length_le {β : Type} [DecidableEq β] :
    ∀ (L M : List β), L.Nodup → (∀ x ∈ L, x ∈ M) → L.length ≤ M.length
  | [], _, _, _ => Nat.zero_le _
  | x :: xs, M, hnd, hsub => by
    have hx : x ∈ M := hsub x (by simp)
    have hnd' : xs.Nodup := (List.nodup_cons.mp hnd).2
    have hnx : x ∉ xs := (List.nodup_cons.mp hnd).1
    have hsub' : ∀ y ∈ xs, y ∈ M.erase x := by
      intro y hy
      have hyM : y ∈ M := hsub y (by simp [hy])
      have hyx : y ≠ x := fun e => hnx (e ▸ hy)
      exact (List.mem_erase_of_ne hyx).mpr hyM
    have ih := nodup_length_le xs (M.erase x) hnd' hsub'
    have hlen : (M.erase x).length = M.length - 1 := List.length_erase_of_mem hx
    have hpos : 0 < M.length := List.length_pos_of_mem hx
    simp only [List.length_cons]
    omega

/-- The junction bound for arbitrary word programs: distinct bigrams in the produced words <= #cat steps. -/
theorem program_bound [DecidableEq α] (prog : List (Step α)) (D : List (α × α)) (hnd : D.Nodup)
    (hD : ∀ p ∈ D, ∃ w ∈ (exec prog [] []).1, p ∈ bigrams w) : D.length ≤ catCount prog := by
  have hI := exec_inv prog [] [] (by intro w hw; simp at hw)
  have hl := exec_len prog [] []
  have hsub : ∀ p ∈ D, p ∈ (exec prog [] []).2 := by
    intro p hp
    obtain ⟨w, hw, hb⟩ := hD p hp
    exact hI w hw p hb
  have := nodup_length_le D _ hnd hsub
  simp at hl
  omega

end JunctionProgram
