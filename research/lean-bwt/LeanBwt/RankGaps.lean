module

public import LeanBwt.Cost

/-!
# Constructing the two initial orders in retained coordinates

The rows of a thick strip travel together. On either axis its start is
the sum of the preceding retained and thick widths. Only the former is
needed to recover all nonempty terminal gaps. The same calculation works
in domain order and in stable byte order, including split primaries.
-/

@[expose] public section

namespace LeanBwt.RankGaps

/-- One piece of a split run. `pos` is the original row and identifies
a thick strip on both axes, even when its byte and width are repeated. -/
structure Piece where
  pos : ℕ
  byte : ℕ
  width : ℕ
  keep : Bool
  deriving Repr, DecidableEq

/-- Given an axis, identify each terminal by its side and its position
among the gaps on that side. Thick pieces carry their shared identity. -/
inductive Node where
  | gap (side : Bool) (width : ℕ)
  | strip (p : Piece)
  deriving Repr, DecidableEq

/-- Empty terminal gaps do not become nodes. -/
def gap (side : Bool) (w : ℕ) : List Node :=
  if w = 0 then [] else [.gap side w]

/-- Build one order by subtracting the previous end from the current
start. In retained coordinates a strip advances neither cursor. -/
def order (retained side : Bool) (prev x : ℕ) : List Piece → List Node
  | [] => gap side (x - prev)
  | p :: ps =>
    if p.keep then order retained side prev (x + p.width) ps
    else
      let y := if retained then x else x + p.width
      gap side (x - prev) ++ .strip p :: order retained side y y ps

/-- The transformation preserves each labelled node, including the first
and last gaps. No positivity, monotonicity of bytes or BWT origin needed. -/
theorem order_eq (side : Bool) (ps : List Piece) (u v h : ℕ) :
    order false side (u + h) (v + h) ps = order true side u v ps := by
  induction ps generalizing u v h with
  | nil => simp [order, Nat.add_sub_add_right]
  | cons p ps ih =>
    cases hk : p.keep with
    | true =>
      simp only [order, hk, ↓reduceIte]
      rw [show v + h + p.width = v + p.width + h by omega, ih]
    | false =>
      simp only [order, hk, Bool.false_eq_true, ↓reduceIte, Nat.add_sub_add_right]
      rw [Nat.add_assoc v h p.width, ih v v (h + p.width)]

/-- Filter on the other axis before closing the two lists. -/
def terminal : Node → Bool
  | .gap .. => true
  | .strip _ => false

/-- Same-byte ties keep their domain order. -/
def image (ps : List Piece) : List Piece :=
  ps.mergeSort fun a b => decide (a.byte ≤ b.byte)

/-- Both lists, with the opposite terminals prepended in order. -/
def arena (retained : Bool) (ps : List Piece) : List Node × List Node :=
  let a := order retained false 0 0 ps
  let b := order retained true 0 0 (image ps)
  (b.filter terminal ++ a, a.filter terminal ++ b)

/-- Equality of both inputs to elimination, up to the choice of physical
node numbers. The theorem applies to every split threshold and primary. -/
theorem arena_eq (ps : List Piece) : arena false ps = arena true ps := by
  unfold arena
  rw [order_eq false ps 0 0 0, order_eq true (image ps) 0 0 0]

/-- Thin width of a sequence of pieces. -/
def thin (ps : List Piece) : ℕ :=
  (ps.map fun p => if p.keep then p.width else 0).sum

/-- The stable byte bucket prefix and the thin count of this byte seen
by the producer give the number of retained rows preceding the strip.
The three lists are the lower buckets, the preceding same-byte prefix
and the rest. -/
theorem image_rank (lower same : List Piece) :
    thin (lower ++ same) = thin lower + thin same := by
  simp [thin]

private def leByte (p q : Piece) := decide (p.byte ≤ q.byte)

private theorem leByte_trans : ∀ a b c, leByte a b → leByte b c → leByte a c := by
  simp only [leByte, decide_eq_true_eq]
  exact fun _ _ _ => Nat.le_trans

private theorem leByte_total : ∀ a b, leByte a b || leByte b a := by
  simp only [leByte, Bool.or_eq_true, decide_eq_true_eq]
  exact fun a b => Nat.le_total a.byte b.byte

private def below (c : ℕ) (p : Piece) := decide (p.byte < c)
private def same (c : ℕ) (p : Piece) := decide (p.byte = c)
private def above (c : ℕ) (p : Piece) := decide (c < p.byte)

private theorem stable (ps : List Piece) (c : ℕ) :
    (image ps).filter (same c) = ps.filter (same c) := by
  have hp : (ps.filter (same c)).Pairwise (fun a b => leByte a b) := by
    rw [List.pairwise_iff_forall_sublist]
    intro a b hab
    have ha := (List.mem_filter.mp (hab.subset (by simp : a ∈ [a, b]))).2
    have hb := (List.mem_filter.mp (hab.subset (by simp : b ∈ [a, b]))).2
    simp only [same, leByte, decide_eq_true_eq] at *
    exact le_of_eq (ha.trans hb.symm)
  have hs := (List.sublist_mergeSort leByte_trans leByte_total hp List.filter_sublist).filter
    (same c)
  rw [List.filter_filter] at hs
  simp only [Bool.and_self] at hs
  exact (hs.eq_of_length (((List.mergeSort_perm ps leByte).filter (same c)).length_eq.symm)).symm

private theorem buckets (c : ℕ) (ps : List Piece)
    (h : ps.Pairwise (fun a b => leByte a b)) :
    ps = ps.filter (below c) ++ (ps.filter (same c) ++ ps.filter (above c)) := by
  induction ps with
  | nil => simp
  | cons p ps ih =>
    obtain ⟨hhead, htail⟩ := List.pairwise_cons.mp h
    have e := congrArg (List.cons p) (ih htail)
    simp only [leByte, decide_eq_true_eq] at hhead
    rcases Nat.lt_trichotomy p.byte c with lo | eq | hi
    · simpa [below, same, above, lo, Nat.ne_of_lt lo, Nat.not_lt.mpr lo.le] using e
    · have hn : ps.filter (below c) = [] :=
        List.filter_eq_nil_iff.mpr fun a ha => by
          simp [below, ← eq, Nat.not_lt.mpr (hhead a ha)]
      simp only [hn, List.nil_append] at e
      simp only [List.filter_cons, hn]
      simpa [below, same, above, eq] using e
    · have hn : ps.filter (below c) = [] :=
        List.filter_eq_nil_iff.mpr fun a ha => by
          simp [below, Nat.not_lt.mpr (hi.le.trans (hhead a ha))]
      have hm : ps.filter (same c) = [] :=
        List.filter_eq_nil_iff.mpr fun a ha => by
          simp [same, Nat.ne_of_gt (hi.trans_le (hhead a ha))]
      simp only [hn, hm, List.nil_append] at e
      simp only [List.filter_cons, hn, hm]
      simpa [below, same, above, hi, Nat.ne_of_gt hi, Nat.not_lt.mpr hi.le] using e

/-- A stable scatter can emit the image coordinate without reconstructing
a thick count. Its bucket base is the retained width of all smaller bytes,
and its within-bucket rank is exactly the producer's same-byte counter
before this occurrence. Pieces need not have distinct bytes or widths. -/
theorem scatter_rank (pre post : List Piece) (p : Piece) :
    let ps := pre ++ p :: post
    ∃ left right, image ps = left ++ p :: right ∧
      thin left = thin (ps.filter fun q => decide (q.byte < p.byte)) +
        thin (pre.filter fun q => decide (q.byte = p.byte)) := by
  let ps := pre ++ p :: post
  let c := p.byte
  let lo := (image ps).filter (below c)
  let hi := (image ps).filter (above c)
  refine ⟨lo ++ pre.filter (same c), post.filter (same c) ++ hi, ?_, ?_⟩
  · have h := buckets c (image ps) (List.pairwise_mergeSort leByte_trans leByte_total ps)
    rw [stable] at h
    have k : ps.filter (same c) = pre.filter (same c) ++ p :: post.filter (same c) := by
      simp [ps, same, c]
    rw [k, List.append_assoc (pre.filter _), List.cons_append] at h
    exact h.trans (List.append_assoc _ _ _).symm
  · have h : thin lo = thin (ps.filter (below c)) :=
      by
        unfold thin
        apply List.Perm.sum_eq
        apply List.Perm.map
        exact (List.mergeSort_perm ps leByte).filter (below c)
    rw [image_rank, h]
    rfl

/-- Run lengths in input order. -/
def runs (xs : List ℕ) : List (ℕ × ℕ) :=
  xs.foldr (fun c rs => match rs with
    | [] => [(c, 1)]
    | (d, w) :: ds =>
      if c = d then (d, w + 1) :: ds else (c, 1) :: (d, w) :: ds) []

/-- Never reclassify a thick fragment by its shortened width. The
primary is the only retained row in a split thick run. -/
def split (limit primary x : ℕ) : List (ℕ × ℕ) → List Piece
  | [] => []
  | (c, w) :: rs =>
    let rest := split limit primary (x + w) rs
    if w ≤ limit then ⟨x, c, w, true⟩ :: rest
    else if x ≤ primary ∧ primary < x + w then
      let left := primary - x
      let right := (x + w) - (primary + 1)
      (if left = 0 then [] else [⟨x, c, left, false⟩]) ++
      ⟨primary, c, 1, true⟩ ::
      ((if right = 0 then [] else [⟨primary + 1, c, right, false⟩]) ++ rest)
    else ⟨x, c, w, false⟩ :: rest

/-- Count the quantities priced by the two constructors for one column. -/
structure Counts where
  n : ℕ
  rawRuns : ℕ
  cap127 : ℕ
  rawStrips : ℕ
  thinRuns : ℕ
  m : ℕ
  mark : ℕ
  strips : ℕ
  domainGaps : ℕ
  imageGaps : ℕ
  widest : ℕ
  deriving Repr, DecidableEq

/-- Nodes excluding the sentinel. -/
def Counts.nodes (c : Counts) := c.strips + c.domainGaps + c.imageGaps

/-- Number of nonempty terminal gaps on one axis. -/
def gapCount (xs : List Node) := (xs.filter terminal).length

/-- Emit the model counts for the primary split. -/
def count (limit primary : ℕ) (xs : List ℕ) : Counts :=
  let rs := runs xs
  let ps := split limit primary 0 rs
  let a := order true false 0 0 ps
  let b := order true true 0 0 (image ps)
  let width : Node → ℕ
    | .gap _ w => w
    | .strip p => p.width
  ⟨xs.length, rs.length, (rs.map fun r => (r.2 + 126) / 127).sum,
    (rs.filter fun r => decide (r.2 > limit)).length, (ps.filter (·.keep)).length,
    thin ps, (ps.map fun p => if p.keep then min p.width (primary - p.pos) else 0).sum,
    (ps.filter fun p => !p.keep).length, gapCount a, gapCount b,
    ((a ++ b).map width).foldl max 0⟩

end LeanBwt.RankGaps
