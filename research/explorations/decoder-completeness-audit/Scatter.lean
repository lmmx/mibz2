import Slots

/- No conflict and no omitted destination in the logical queue drain. -/
open LeanBwt LeanBwt.RankGaps LeanBwt.BigLeaps
namespace Audit.Slots
variable (xs : List ℕ) (k o : ℕ)

/-- A physical address is not part of this relation. The triple records
    the byte, ordinal of the pop in that bucket, and payload rank. -/
def popAt (dst : ℕ → ℕ) (y : ℕ) (z : ℕ × ℕ × ℕ) :=
  (queueWireByte (retainedRuns (split k o 0 (runs xs))) z.1
    (fun c i => dst (start xs k o c + i)))[z.2.1]? = some (y,z.2.2)

def token (r : R xs k o) := (letter xs k o r,ordinal xs k o r,r.val)

theorem pop_iff (dst : ℕ → ℕ) (y : ℕ) (z : ℕ × ℕ × ℕ) :
    popAt xs k o dst y z ↔ ∃ r : R xs k o, z = token xs k o r ∧
      y = dst (lf (letter xs k o) r).val := by
  constructor
  · rcases z with ⟨c,j,v⟩
    let b := bucket xs k o c
    let f := fun p : (ℕ × ℕ) × ℕ => (dst (start xs k o c + p.2),p.1.2)
    intro h
    change (b.zipIdx.map f)[j]? = some (y,v) at h
    obtain ⟨hj,out⟩ := List.getElem?_eq_some_iff.mp h
    have lt : j < b.length := by simpa using hj
    have mb : b[j] ∈ b := List.getElem_mem _
    obtain ⟨inQ,sel⟩ := List.mem_filter.mp mb
    rw [tokens] at inQ
    obtain ⟨r,eq⟩ := List.mem_ofFn.mp inQ
    have hc : c = letter xs k o r := (beq_iff_eq.mp sel).symm.trans
      (congrArg Prod.fst eq.symm)
    have nd : b.Nodup := by
      apply List.Nodup.filter
      rw [tokens, List.nodup_ofFn]
      exact fun i l hh => Fin.ext (congrArg Prod.snd hh)
    have bucketHit : b[ordinal xs k o r]? = some (letter xs k o r,r.val) := by
      unfold b
      rw [hc]
      exact fifo_at xs k o r
    obtain ⟨_,hit⟩ := List.getElem?_eq_some_iff.mp bucketHit
    have jo : j = ordinal xs k o r := nd.getElem_inj_iff.mp (eq.symm.trans hit.symm)
    rw [List.getElem_map,List.getElem_zipIdx, ← eq] at out
    change (dst (start xs k o c + (0 + j)), r.val) = (y,v) at out
    obtain ⟨a,b'⟩ := Prod.mk.inj out
    rw [zero_add,jo,hc,position] at a
    exact ⟨r,by rw [jo,hc,← b']; rfl,a.symm⟩
  · rintro ⟨r,rfl,rfl⟩
    exact drain xs k o dst r

variable {B I : Type} [DecidableEq I]

noncomputable def destinations (t : WordIET B I) (wf : t.WellFormed)
    (size : t.totalWidth = (count k o xs).m) : Equiv.Perm (R xs k o) :=
  ((lf (letter xs k o)).trans (finCongr size.symm)).trans
    ((t.toPerm wf).trans (finCongr size))

theorem in_bounds (t : WordIET B I) (wf : t.WellFormed)
    (size : t.totalWidth = (count k o xs).m) {y z} (pop : popAt xs k o t.eval y z) :
    y < (count k o xs).m ∧ z.2.2 < (count k o xs).m := by
  obtain ⟨r,rfl,rfl⟩ := (pop_iff xs k o _ _ _).mp pop
  exact ⟨(destinations xs k o t wf size r).isLt,r.isLt⟩

/-- Exact width suffices for single assignment. Neither LF semantics
    of the auxiliary exchange nor reachability of y is required. -/
theorem once (t : WordIET B I) (wf : t.WellFormed)
    (size : t.totalWidth = (count k o xs).m) (y : R xs k o) :
    ∃! z, popAt xs k o t.eval y.val z := by
  let e := destinations xs k o t wf size
  let r := e.symm y
  have hit : e r = y := e.apply_symm_apply y
  refine ⟨token xs k o r,(pop_iff xs k o _ _ _).mpr ⟨r,rfl,congrArg Fin.val hit.symm⟩,?_⟩
  intro z hz
  obtain ⟨r',rfl,h⟩ := (pop_iff xs k o _ _ _).mp hz
  have other : e r' = y := Fin.ext h.symm
  exact congrArg _ (e.injective (other.trans hit.symm))

/-- The inverse destination map and ordered payload implement every pop. -/
theorem fill (t : WordIET ℕ I) (wf : t.WellFormed)
    (size : t.totalWidth = (count k o xs).m) :
    let e := destinations xs k o t wf size
    ∀ (c j : ℕ) (r y : R xs k o), popAt xs k o t.eval y.val (c,j,r.val) →
      e.symm y = r ∧ t.wordAt (lf (letter xs k o) (e.symm y)) ++
        [letter xs k o (e.symm y)] = t.wordAt (start xs k o c + j) ++ [c] := by

  intro e c j r y hp
  obtain ⟨r',pair,h⟩ := (pop_iff xs k o _ _ _).mp hp
  have hit : e.symm y = r' := e.symm_apply_eq.mpr (Fin.ext h)
  obtain ⟨hc,p⟩ := Prod.mk.inj pair
  obtain ⟨hj,hr⟩ := Prod.mk.inj p
  change c = letter xs k o r' at hc
  change j = ordinal xs k o r' at hj
  exact ⟨hit.trans (Fin.ext hr.symm),by simp only [hit,hc,hj,position]⟩

/-- Construct an actual logical successor permutation and word array
    satisfying every write required by Slots.read, from this sealed map. -/
theorem realize (t : WordIET ℕ I) (wf : t.WellFormed)
    (size : t.totalWidth = (count k o xs).m) :
    ∃ (next : Equiv.Perm (R xs k o)) (edge : R xs k o → List ℕ),
    ∀ (c j : ℕ) (r y : R xs k o), popAt xs k o t.eval y.val (c,j,r.val) →
      next y = r ∧ edge y = t.wordAt (start xs k o c + j) ++ [c] := by
  let e := destinations xs k o t wf size
  refine ⟨e.symm, fun y => t.wordAt (lf (letter xs k o) (e.symm y)) ++
    [letter xs k o (e.symm y)], ?_⟩
  exact fill xs k o t wf size

/-- The logical queue and exchange alone suffice. The constructed graph
    satisfies every pop and reads the marked column in forward order. -/
theorem assembled (valid : o < xs.length)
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
    : let t := (elimToWidth (count k o xs).m s wf).1
      ∃ (next : Equiv.Perm (R xs k o)) (edge : R xs k o → List ℕ),
        (∀ (c j : ℕ) (r y : R xs k o), popAt xs k o t.eval y.val (c,j,r.val) →
          next y = r ∧ edge y = t.wordAt (start xs k o c + j) ++ [c]) ∧
        ∀ i : Fin xs.length,
          (spell next edge ⟨(count k o xs).mark, ((admission xs k o).2.2.1.mpr valid)⟩
            xs.length)[i.val]? = some (xs.get ((lf xs.get).symm^[i.val+1] ⟨o,valid⟩)) := by
  intro t
  obtain ⟨next,edge,h⟩ := realize xs k o t (elimToWidth_spec _ s wf).1 (exactCut s wf ht hb)
  exact ⟨next,edge,h,read xs k o valid s wf ht hb entry exitRow strip next edge h⟩

end Audit.Slots
#print axioms Audit.Slots.pop_iff
#print axioms Audit.Slots.in_bounds
#print axioms Audit.Slots.once
#print axioms Audit.Slots.realize
#print axioms Audit.Slots.assembled
