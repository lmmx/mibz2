/-
R4 construction-lower-bound: the junction lemma (core Lean 4, no Mathlib).

A construction in the interval-composition model builds every piece's atom word by binary
concatenation (`Comp.cat`), starting from atoms (strips, R-blocks, I-gaps). Splitting/restricting a
piece never changes its word, so the words of all emitted pieces are words of `Comp` terms.

`bigram_mem_juncs`: every adjacent pair of atoms in a derived word is the junction
(last atom of the left part, first atom of the right part) of some composition node.
`juncs_length`: a term has exactly one junction per composition node.
`distinct_bigrams_le_nodes`: for any finite collection of composition nodes closed under taking
children (a DAG with sharing, listed once per node), the number of DISTINCT bigrams occurring in the
words of the nodes is at most the number of composition nodes in the collection.
So #compositions >= #distinct junctions in the emitted words = d_2 (the E-overlay piece count).
-/
namespace JunctionBound

inductive Comp (α : Type) where
  | atom : α → Comp α
  | cat : Comp α → Comp α → Comp α

namespace Comp
variable {α : Type}

def word : Comp α → List α
  | atom a => [a]
  | cat u v => u.word ++ v.word

def first : Comp α → α
  | atom a => a
  | cat u _ => u.first

def last : Comp α → α
  | atom a => a
  | cat _ v => v.last

/-- junctions of all composition nodes, with multiplicity (tree unfolding) -/
def juncs : Comp α → List (α × α)
  | atom _ => []
  | cat u v => u.juncs ++ v.juncs ++ [(u.last, v.first)]

def nodes : Comp α → Nat
  | atom _ => 0
  | cat u v => u.nodes + v.nodes + 1

/-- junction of a node, if it is a composition -/
def junc? : Comp α → Option (α × α)
  | atom _ => none
  | cat u v => some (u.last, v.first)

theorem word_cons (t : Comp α) : ∃ l, t.word = t.first :: l := by
  induction t with
  | atom a => exact ⟨[], rfl⟩
  | cat u v ihu _ =>
    obtain ⟨l, hl⟩ := ihu
    exact ⟨l ++ v.word, by simp [word, first, hl]⟩

theorem word_snoc (t : Comp α) : ∃ l, t.word = l ++ [t.last] := by
  induction t with
  | atom a => exact ⟨[], rfl⟩
  | cat u v _ ihv =>
    obtain ⟨l, hl⟩ := ihv
    exact ⟨u.word ++ l, by simp [word, last, hl]⟩

theorem juncs_length (t : Comp α) : t.juncs.length = t.nodes := by
  induction t with
  | atom a => rfl
  | cat u v ihu ihv => simp [juncs, nodes, ihu, ihv]; omega

end Comp

def bigrams {α : Type} : List α → List (α × α)
  | a :: b :: rest => (a, b) :: bigrams (b :: rest)
  | _ => []

theorem bigrams_snoc_cons {α : Type} (l : List α) (a b : α) (r : List α) :
    bigrams (l ++ [a] ++ (b :: r)) = bigrams (l ++ [a]) ++ [(a, b)] ++ bigrams (b :: r) := by
  induction l with
  | nil => simp [bigrams]
  | cons x xs ih =>
    cases xs with
    | nil => simp [bigrams]
    | cons y ys =>
      have h : bigrams ((x :: y :: ys) ++ [a] ++ (b :: r))
          = (x, y) :: bigrams ((y :: ys) ++ [a] ++ (b :: r)) := by simp [bigrams]
      rw [h, ih]
      simp [bigrams]

open Comp in
theorem bigram_mem_juncs {α : Type} (t : Comp α) (p : α × α) (h : p ∈ bigrams t.word) :
    p ∈ t.juncs := by
  induction t with
  | atom a => simp [word, bigrams] at h
  | cat u v ihu ihv =>
    obtain ⟨l, hl⟩ := u.word_snoc
    obtain ⟨r, hr⟩ := v.word_cons
    have hw : (Comp.cat u v).word = l ++ [u.last] ++ (v.first :: r) := by
      simp [word, hl, hr]
    rw [hw, bigrams_snoc_cons] at h
    simp only [List.mem_append, List.mem_singleton] at h
    simp only [juncs, List.mem_append, List.mem_singleton]
    rcases h with (h | h) | h
    · exact Or.inl (Or.inl (ihu (by rw [hl]; exact h)))
    · exact Or.inr h
    · exact Or.inl (Or.inr (ihv (by rw [hr]; exact h)))

/-- subterm relation (reflexive) -/
inductive Sub {α : Type} : Comp α → Comp α → Prop where
  | refl (t : Comp α) : Sub t t
  | left {t u v : Comp α} : Sub t u → Sub t (Comp.cat u v)
  | right {t u v : Comp α} : Sub t v → Sub t (Comp.cat u v)

theorem mem_juncs_sub {α : Type} (t : Comp α) (p : α × α) (h : p ∈ t.juncs) :
    ∃ u v, Sub (Comp.cat u v) t ∧ p = (u.last, v.first) := by
  induction t with
  | atom a => simp [Comp.juncs] at h
  | cat u v ihu ihv =>
    simp only [Comp.juncs, List.mem_append, List.mem_singleton] at h
    rcases h with (h | h) | h
    · obtain ⟨a, b, hs, hp⟩ := ihu h
      exact ⟨a, b, Sub.left hs, hp⟩
    · obtain ⟨a, b, hs, hp⟩ := ihv h
      exact ⟨a, b, Sub.right hs, hp⟩
    · exact ⟨u, v, Sub.refl _, h⟩

/-- A collection `ns` of nodes is closed under children. -/
def Closed {α : Type} (ns : List (Comp α)) : Prop :=
  ∀ u v, Comp.cat u v ∈ ns → u ∈ ns ∧ v ∈ ns

theorem closed_sub {α : Type} (ns : List (Comp α)) (hc : Closed ns) :
    ∀ s t, Sub s t → t ∈ ns → s ∈ ns := by
  intro s t hs ht
  induction hs with
  | refl => exact ht
  | left _ ih => exact ih (hc _ _ ht).1
  | right _ ih => exact ih (hc _ _ ht).2

/-- core list lemma: a duplicate-free list contained in `M` is no longer than `M` -/
theorem nodup_length_le {β : Type} [DecidableEq β] :
    ∀ (L M : List β), L.Nodup → (∀ x ∈ L, x ∈ M) → L.length ≤ M.length
  | [], _, _, _ => Nat.zero_le _
  | x :: xs, M, hnd, hsub => by
    have hx : x ∈ M := hsub x (by simp)
    have hnd' : xs.Nodup := (List.nodup_cons.mp hnd).2
    have hnx : x ∉ xs := (List.nodup_cons.mp hnd).1
    have hsub' : ∀ y ∈ xs, y ∈ M.erase x := by
      intro y hy
      have hyM : y ∈ M := hsub y (List.mem_cons_of_mem _ hy)
      have hyx : y ≠ x := fun e => hnx (e ▸ hy)
      exact (List.mem_erase_of_ne hyx).mpr hyM
    have ih := nodup_length_le xs (M.erase x) hnd' hsub'
    have hlen : (M.erase x).length = M.length - 1 := List.length_erase_of_mem hx
    have hpos : 0 < M.length := List.length_pos_of_mem hx
    simp only [List.length_cons]
    omega

/-- The junction bound: distinct bigrams of the words of a closed node collection are at most the
number of composition nodes in it (each composition contributes its one junction). -/
theorem distinct_bigrams_le_nodes {α : Type} [DecidableEq α] (ns : List (Comp α)) (hc : Closed ns)
    (D : List (α × α)) (hnd : D.Nodup) (hD : ∀ p ∈ D, ∃ t ∈ ns, p ∈ bigrams t.word) :
    D.length ≤ (ns.filterMap Comp.junc?).length := by
  apply nodup_length_le D _ hnd
  intro p hp
  obtain ⟨t, ht, hb⟩ := hD p hp
  have hj := bigram_mem_juncs t p hb
  obtain ⟨u, v, hs, hpe⟩ := mem_juncs_sub t p hj
  have hin : Comp.cat u v ∈ ns := closed_sub ns hc _ _ hs ht
  rw [List.mem_filterMap]
  exact ⟨Comp.cat u v, hin, by simp [Comp.junc?, hpe]⟩

theorem filterMap_junc_le {α : Type} (ns : List (Comp α)) :
    (ns.filterMap Comp.junc?).length ≤ ns.length := List.length_filterMap_le _ _

end JunctionBound
