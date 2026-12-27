import Admission
import Open

/- Discharge the domain and stable-image indexing hypotheses for the
   mathematical queue. This file has no machine words or packing. -/
open LeanBwt LeanBwt.RankGaps LeanBwt.BigLeaps
namespace Audit.Slots
variable (xs : List ℕ) (k o : ℕ)

def kept := rows (split k o 0 (runs xs))
def S : Set (Fin xs.length) := {i | i.val ∈ kept xs k o}
abbrev R := Fin (count k o xs).m
def Q := buildFlatQ (retainedRuns (split k o 0 (runs xs))) 0

private theorem size : (kept xs k o).length = (count k o xs).m :=
  (admission xs k o).2.1

private theorem bound (i : ℕ) (h : i ∈ kept xs k o) : i < xs.length := by
  have a := (coverage k o 0 (runs xs)).1.subset h
  rw [total, List.mem_range'] at a
  obtain ⟨j,hj,eq⟩ := a
  omega

def row (r : R xs k o) : S xs k o :=
  let j : Fin (kept xs k o).length := ⟨r.val, r.isLt.trans_eq (size xs k o).symm⟩
  ⟨⟨_,bound _ _ _ _ (List.get_mem _ j)⟩,List.get_mem _ j⟩

theorem increasing : StrictMono (row xs k o) := by
  intro i j h
  exact List.pairwise_iff_get.mp (admission xs k o).1 _ _ h

noncomputable def enumeration : R xs k o ≃ S xs k o :=
  Equiv.ofBijective (row xs k o) ⟨(increasing xs k o).injective, by
    intro x
    obtain ⟨j,hj⟩ := List.mem_iff_get.mp (show x.val.val ∈ kept xs k o from x.property)
    exact ⟨⟨j.val,j.isLt.trans_eq (size xs k o)⟩, Subtype.ext (Fin.ext hj)⟩⟩

noncomputable def rank := (enumeration xs k o).symm

theorem mark (h : o < xs.length) :
    ∃ x : S xs k o, x.val.val = o ∧ (rank xs k o x).val = (count k o xs).mark := by
  obtain ⟨lt,eq⟩ := List.getElem?_eq_some_iff.mp ((admission xs k o).2.2.2 h)
  let i : R xs k o := ⟨_,lt.trans_eq (size xs k o)⟩
  exact ⟨enumeration xs k o i,eq,congrArg Fin.val (Equiv.symm_apply_apply _ i)⟩

def letter (r : R xs k o) := xs.get (row xs k o r).val

noncomputable def slot := (rank xs k o).trans (lf (letter xs k o))

theorem order (x y : S xs k o) :
    slot xs k o x < slot xs k o y ↔ lf xs.get x.val < lf xs.get y.val := by
  have mono : StrictMono (enumeration xs k o) := increasing xs k o
  have inverse : ∀ z, enumeration xs k o (rank xs k o z) = z := fun _ =>
    Equiv.apply_symm_apply _ _
  have letter' (z : S xs k o) : letter xs k o (rank xs k o z) = xs.get z.val := by
    change xs.get (enumeration xs k o (rank xs k o z)).val = _
    rw [inverse]
  unfold slot
  rw [Equiv.trans_apply, Equiv.trans_apply, lf_lt_lf_iff, lf_lt_lf_iff, letter', letter',
    ← mono.lt_iff_lt, inverse, inverse]
  rfl

theorem tokens :
    Q xs k o = List.ofFn (fun r : R xs k o => (letter xs k o r, r.val)) := by
  rw [Q, fifo]
  change ((kept xs k o).map _).zipIdx = _
  apply List.ext_getElem
  · simp [size]
  intro i hi hj
  have h : (kept xs k o)[i]'(by simpa using hi) < xs.length :=
    bound xs k o _ (List.getElem_mem _)
  rw [List.getElem_zipIdx, List.getElem_map, List.getElem?_eq_getElem h, List.getElem_ofFn]
  simp only [Option.getD_some, Nat.zero_add]
  rfl

end Audit.Slots
#print axioms Audit.Slots.mark
#print axioms Audit.Slots.order
#print axioms Audit.Slots.tokens

namespace Audit.Slots
variable (xs : List ℕ) (k o : ℕ)

def start (c : ℕ) := ((Q xs k o).filter fun p => decide (p.1 < c)).length
def bucket (c : ℕ) := (Q xs k o).filter fun p => p.1 == c
def ordinal (r : R xs k o) :=
  ((bucket xs k o (letter xs k o r)).filter fun p => decide (p.2 < r.val)).length

private theorem measure (p : ℕ × ℕ → Bool) :
    ((Q xs k o).filter p).length =
      (Finset.univ.filter fun r : R xs k o => p (letter xs k o r,r.val) = true).card := by
  rw [tokens, List.ofFn_eq_map, List.filter_map, List.length_map,
    ← List.toFinset_card_of_nodup ((List.nodup_finRange _).filter _),
    List.toFinset_filter, List.toFinset_finRange]
  rfl

theorem position (r : R xs k o) :
    start xs k o (letter xs k o r) + ordinal xs k o r = (lf (letter xs k o) r).val := by
  unfold start ordinal bucket
  rw [List.filter_filter, measure, measure, lf_val_eq_count]
  simp only [Bool.and_eq_true, decide_eq_true_eq, beq_iff_eq]
  exact congrArg (_ + ·) (congrArg Finset.card (Finset.filter_congr fun _ _ => and_comm))

private theorem at_rank (q : List (ℕ × ℕ)) (a r : ℕ)
    (ord : q.Pairwise (fun x y => x.2 < y.2)) (hit : (a,r) ∈ q) :
    q[(q.filter fun p => decide (p.2 < r)).length]? = some (a,r) := by
  obtain ⟨l,t,rfl⟩ := List.mem_iff_append.mp hit
  obtain ⟨_,right,cross⟩ := List.pairwise_append.mp ord
  have A : (l.filter fun p => decide (p.2 < r)) = l :=
    List.filter_eq_self.mpr fun i h => decide_eq_true (cross i h (a,r) (by simp))
  have B : (((a,r)::t).filter fun p => decide (p.2 < r)) = [] := by
    apply List.filter_eq_nil_iff.mpr
    simp only [decide_eq_true_eq, List.mem_cons]
    rintro i (rfl|h)
    · exact lt_irrefl _
    exact not_lt.mpr ((List.pairwise_cons.mp right).1 _ h).le
  rw [List.filter_append, A,B,List.append_nil,List.getElem?_append_right le_rfl]
  simp

theorem fifo_at (r : R xs k o) :
    (bucket xs k o (letter xs k o r))[ordinal xs k o r]? =
      some (letter xs k o r,r.val) := by
  apply at_rank
  · apply List.Pairwise.filter
    rw [tokens, List.pairwise_iff_getElem]
    intro i j hi hj h
    simpa using h
  · rw [bucket, tokens]
    exact List.mem_filter.mpr ⟨List.mem_ofFn.mpr ⟨r,rfl⟩,beq_self_eq_true _⟩

/-- The destination of each queue pop is the sealing map at the *global*
    stable image slot. Its payload is the original retained rank. -/
theorem drain (dst : ℕ → ℕ) (r : R xs k o) :
    let ps := split k o 0 (runs xs)
    let b := letter xs k o r
    let result := queueWireByte (retainedRuns ps) b (fun c i => dst (start xs k o c + i))
    result[ordinal xs k o r]? = some (dst (lf (letter xs k o) r).val, r.val) := by
  let q := bucket xs k o (letter xs k o r)
  let f := fun p : (ℕ × ℕ) × ℕ => (dst (start xs k o (letter xs k o r) + p.2), p.1.2)
  obtain ⟨le,atR⟩ := List.getElem?_eq_some_iff.mp (fifo_at xs k o r)
  change ((q.zipIdx).map f)[ordinal xs k o r]? = _
  apply List.getElem?_eq_some_iff.mpr
  refine ⟨by simpa [q] using le, ?_⟩
  simp only [List.getElem_map, List.getElem_zipIdx, q, atR, f, Nat.zero_add, position]

end Audit.Slots
#print axioms Audit.Slots.position
#print axioms Audit.Slots.fifo_at
#print axioms Audit.Slots.drain

namespace Audit.Slots
variable (xs : List ℕ) (k o : ℕ) {I : Type} [DecidableEq I]

/-- The hypotheses on the auxiliary record now use *derived* rank, mark
    and slot. The only output hypothesis is implementing each indexed write
    prescribed by queueWireByte and its corresponding piece word. -/
theorem read (valid : o < xs.length)
    (s : WordIET ℕ I) (wf : s.WellFormed)
    (ht : Boundary s.width s.top (count k o xs).m)
    (hb : Boundary s.width s.bot (count k o xs).m)
    (entry : ∀ x : S xs k o, s.eval (slot xs k o x) =
      (count k o xs).m + (lf xs.get x.val).val ∧ s.wordAt (slot xs k o x) = [])
    (exitRow : ∀ x : S xs k o, s.eval ((count k o xs).m + x.val.val) = rank xs k o x ∧
      s.wordAt ((count k o xs).m + x.val.val) = [])
    (strip : ∀ x : Fin xs.length, x ∉ S xs k o →
      s.eval ((count k o xs).m + x.val) = (count k o xs).m + (lf xs.get x).val ∧
      s.wordAt ((count k o xs).m + x.val) = [xs.get x])
    (next : R xs k o → R xs k o) (edge : R xs k o → List ℕ)
    (writes : ∀ (c j : ℕ) (r y : R xs k o),
      let ps := split k o 0 (runs xs)
      let t := (elimToWidth (count k o xs).m s wf).1
      let dst := fun b i => t.eval (start xs k o b + i)
      (queueWireByte (retainedRuns ps) c dst)[j]? = some (y.val,r.val) →
        next y = r ∧ edge y = t.wordAt (start xs k o c + j) ++ [c])
    (i : Fin xs.length) :
    (spell next edge ⟨(count k o xs).mark, ((admission xs k o).2.2.1.mpr valid)⟩ xs.length)[i.val]? =
      some (xs.get ((lf xs.get).symm^[i.val+1] ⟨o,valid⟩)) := by
  classical
  let t := (elimToWidth (count k o xs).m s wf).1
  have scatter (x : S xs k o) (y : R xs k o) (h : t.eval (slot xs k o x) = y.val) :
      next y = rank xs k o x ∧ edge y = t.wordAt (slot xs k o x) ++ [xs.get x.val] := by
    let r := rank xs k o x
    let c := letter xs k o r
    have pop := drain xs k o t.eval r
    change _ = some (t.eval (slot xs k o x), r.val) at pop
    rw [h] at pop
    have u := writes c (ordinal xs k o r) r y pop
    have byte : c = xs.get x.val := congrArg (fun z : S xs k o => xs.get z.val)
      ((enumeration xs k o).apply_symm_apply x)
    rw [show start xs k o c + ordinal xs k o r = (slot xs k o x).val from position xs k o r,
        byte] at u
    exact u
  obtain ⟨x,origin,loc⟩ := mark xs k o valid
  have eq : x.val = ⟨o,valid⟩ := Fin.ext origin
  have rankEq : rank xs k o x = ⟨(count k o xs).mark, (admission xs k o).2.2.1.mpr valid⟩ :=
    Fin.ext loc
  rw [← rankEq, ← eq]
  exact open_read (lf xs.get) xs.get (S xs k o) s wf ht hb (rank xs k o) (slot xs k o)
    entry exitRow strip next edge scatter x i

end Audit.Slots
#print axioms Audit.Slots.read
