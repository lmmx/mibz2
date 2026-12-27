import LabelWF
import Scatter

/- Recover the label and offset seen at each of the three kinds of row. -/
namespace Audit.Labelled
open LeanBwt RankGaps Pieces Slots

private theorem survives {X : Type} {xs : List X} {i : ℕ} {x : X} (p : X → Bool)
    (h : xs[i]? = some x) (hp : p x) :
    (xs.filter p)[((xs.take i).filter p).length]? = some x := by
  have cut : xs = xs.take i ++ x :: xs.drop (i+1) := by
    obtain ⟨lt,e⟩ := List.getElem?_eq_some_iff.mp h
    conv_lhs => rw [← List.take_append_drop i xs,List.drop_eq_getElem_cons lt,e]
  conv_lhs => arg 1; rw [cut,List.filter_append,List.filter_cons_of_pos hp]
  rw [List.getElem?_append_right le_rfl]
  simp

private theorem same_index {X : Type} {xs : List X} {i j : ℕ} {x : X}
    (nd : xs.Nodup) (a : xs[i]? = some x) (b : xs[j]? = some x) : i = j := by
  obtain ⟨_,a'⟩ := List.getElem?_eq_some_iff.mp a
  obtain ⟨_,b'⟩ := List.getElem?_eq_some_iff.mp b
  exact nd.getElem_inj_iff.mp (a'.trans b'.symm)

private theorem seen (s : Bool) (ps : List Piece) {i : ℕ} {c : Cell}
    (h : (line ps)[i]? = some c) :
    ∃ t, (tokens (axis s ps))[i]? = some t ∧ hide t = mask c := by
  have atI := congrArg (fun l => l[i]?) (projection s ps)
  simpa [List.getElem?_map,h,Option.map_eq_some_iff] using atI

theorem uncovered (s : Bool) (ps : List Piece) {i : ℕ} {c : Cell}
    (h : (line ps)[i]? = some c) (strip : keptCell c = false) :
    locate size (axis s ps) i = some (pin c) := by
  rw [lookup]
  obtain ⟨t,atI,eq⟩ := seen s ps h
  simp [mask,strip,hide] at eq
  rwa [←eq.2]

theorem covered (s : Bool) (ps : List Piece) {i j : ℕ} {c : Cell}
    (nd : (line ps).Nodup) (h : (line ps)[i]? = some c)
    (atJ : ((line ps).filter keptCell)[j]? = some c) :
    ∃ t, locate size (axis s ps) i = some t ∧
      locate size (initials (axis s ps)) j = some t ∧ word t.1 = [] := by
  have keep := (List.mem_filter.mp (List.mem_of_getElem? atJ)).2
  obtain ⟨t,atI,eq⟩ := seen s ps h
  have gapT : isGap t := by simpa [hide,mask,keep] using eq
  have jeq := same_index (nd.filter _) atJ (survives _ h keep)
  have lens := congrArg (fun l => ((l.take i).filter Option.isNone).length) (projection s ps)
  have left : ∀ v, (hide v).isNone = isGap v := by intro v; unfold hide; split <;> simp_all
  have right : ∀ v, (mask v).isNone = keptCell v := by intro v; unfold mask; split <;> simp_all
  simp only [← List.map_take,List.filter_map,List.length_map,Function.comp_def,left,right] at lens
  refine ⟨t, (lookup _ _).trans atI,?_,?_⟩
  · rw [lookup,gaps,jeq,←lens]
    exact survives _ atI gapT
  · unfold word
    cases e : t.1.1
    · rfl
    · simp [isGap,hole,e,terminal] at gapT

theorem route {ps : List Piece} (wf : (build ps).WellFormed)
    {i j : ℕ} {t : Token} (a : locate size (build ps).top i = some t)
    (b : locate size (build ps).bot j = some t) :
    (build ps).eval i = j ∧ (build ps).wordAt i = word t.1 := by
  rcases t with ⟨t,d⟩
  have loc := ((locate_eq_some_iff size wf.2.1 j t d).mp b).2.2
  change locate (build ps).width (build ps).top i = some (t,d) at a
  rw [WordIET.eval,WordIET.wordAt,a]
  exact ⟨loc.symm,rfl⟩

variable (xs : List ℕ) (k o : ℕ)

private theorem front {a b : List Id} {i m : ℕ} {t : Token}
    (mass : (a.map size).sum = m) (lt : i < m) (h : locate size a i = some t) :
    locate size (a ++ b) i = some t := by
  rwa [locate_append,mass,ite_eq_left lt]

private theorem back {a b : List Id} {i m : ℕ} {t : Token}
    (mass : (a.map size).sum = m) (h : locate size b i = some t) :
    locate size (a ++ b) (m+i) = some t := by
  rwa [locate_append,mass,ite_eq_right (by omega),Nat.add_sub_cancel_left]

private theorem top_mass (ps : List Piece) :
    ((initials (axis true (image ps))).map size).sum = thin ps :=
  (mass _ _).trans ((List.mergeSort_perm ps _).map _).sum_eq

private theorem distinct : (dom xs k o).Nodup := by
  apply List.Nodup.of_map Prod.snd
  rw [locations]
  exact List.nodup_range

/-- Both terminal identities are forced by filtering the same labelled
    axis in the same order. -/
theorem terminals (x : S xs k o) :
    let s := build (parts xs k o)
    let m := (count k o xs).m
    let u := (slot xs k o x).val
    let v := m + x.val.val
    (s.eval u = m + (lf xs.get x.val).val ∧ s.wordAt u = []) ∧
    (s.eval v = rank xs k o x ∧ s.wordAt v = []) := by
  let ps := parts xs k o
  let s := build ps
  obtain ⟨c,j,atRow,_,_⟩ := subset_at xs k o (rank xs k o x)
  change (dom xs k o)[(enumeration xs k o (rank xs k o x)).val.val]? = some c at atRow
  rw [show enumeration xs k o (rank xs k o x) = x from Equiv.apply_symm_apply _ _] at atRow
  obtain ⟨t,hd,ht,w⟩ := covered false ps (distinct xs k o) atRow j
  obtain ⟨t',he,hb,w'⟩ := covered true (image ps)
    ((perm ps).symm.nodup (distinct xs k o)) ((whole xs k o _).trans atRow)
    ((retained_image xs k o x).trans j)
  constructor
  · have e := route (wf xs k o)
      (front (top_mass ps) (slot xs k o x).isLt hb) (back (mass false ps) he)
    exact ⟨e.1,e.2.trans w'⟩
  · have e := route (wf xs k o)
      (back (top_mass ps) hd) (front (mass false ps) (rank xs k o x).isLt ht)
    exact ⟨e.1,e.2.trans w⟩

theorem strip (x : Fin xs.length) (out : x ∉ S xs k o) :
    let s := build (parts xs k o)
    let m := (count k o xs).m
    s.eval (m + x.val) = m + (lf xs.get x).val ∧ s.wordAt (m + x.val) = [xs.get x] := by
  let ps := parts xs k o
  obtain ⟨c,h,pos,v⟩ := head_at xs k o x
  have thick : keptCell c = false := by
    by_contra! ne
    apply out
    change x.val ∈ rows ps
    rw [←retained,←pos]
    exact List.mem_map_of_mem (List.mem_filter.mpr ⟨List.mem_of_getElem? h,by simpa using ne⟩)
  have e := route (wf xs k o)
    (back (top_mass ps) (uncovered false ps h thick))
    (back (mass false ps) (uncovered true (image ps) ((whole xs k o x).trans h) thick))
  exact ⟨e.1,e.2.trans (congrArg (fun c => [c]) v)⟩

/-- Arbitrary column, arbitrary threshold, valid primary. No supplied
    exchange, label hypotheses, write assumptions or orbit conditions. -/
theorem assembled (valid : o < xs.length) :
    let t := (elimToWidth (count k o xs).m (build (parts xs k o)) (wf xs k o)).1
    ∃ (next : Equiv.Perm (R xs k o)) (edge : R xs k o → List ℕ),
      (∀ (c j : ℕ) (r y : R xs k o), popAt xs k o t.eval y.val (c,j,r.val) →
        next y = r ∧ edge y = t.wordAt (start xs k o c + j) ++ [c]) ∧
      ∀ i : Fin xs.length,
        (spell next edge ⟨(count k o xs).mark,((admission xs k o).2.2.1.mpr valid)⟩ xs.length)[i.val]? =
          some (xs.get ((lf xs.get).symm^[i.val+1] ⟨o,valid⟩)) := by
  obtain ⟨a,b⟩ := cuts (parts xs k o)
  exact Slots.assembled xs k o valid _ (wf xs k o) a b
    (fun x => (terminals xs k o x).1) (fun x => (terminals xs k o x).2) (strip xs k o)

end Audit.Labelled
#print axioms Audit.Labelled.assembled
