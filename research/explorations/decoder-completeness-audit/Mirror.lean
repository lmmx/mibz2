import Marked

/- A concrete mathematical input to the existing Anneal bridge. No
   premises about Rust memory, the receipt or trial execution are axioms. -/
namespace Audit.Mirror
open LeanBwt AnnealBridge RankGaps Labelled Pieces Slots
variable (s : WordIET ℕ Labelled.Id)

def number (a : Labelled.Id) := s.top.idxOf a + 1
def undo (i : ℕ) := s.top[i-1]?.getD (.gap false 0,0)

def entry : WordIETMirror.WordIET :=
  ⟨s.top.map (number s),s.bot.map (number s),s.width ∘ undo s,
    fun i => (s.word (undo s i)).map UInt8.ofNat⟩

abbrev view := toWordIET (entry s)

theorem labels (i : ℕ) (h : i ∈ (entry s).side0) : 1 ≤ i ∧ i ≤ s.top.length := by
  obtain ⟨a,ha,rfl⟩ := List.mem_map.mp h
  exact ⟨Nat.le_add_left _ _,List.idxOf_lt_length_iff.mpr ha⟩

theorem restore (i : Labelled.Id) (h : i ∈ s.top) : undo s (number s i) = i := by
  simp [undo,number,List.getElem?_idxOf h]

theorem legal (h : s.WellFormed) : (view s).WellFormed := by
  have nd : (view s).top.Nodup := h.1.map_on (by
    intro x hx y hy e
    exact (restore _ x hx).symm.trans ((congrArg (undo s) e).trans (restore _ y hy)))
  have p : (view s).top.Perm (view s).bot := h.2.2.1.map _
  refine ⟨nd,p.nodup nd,p,?_⟩
  intro i hi
  obtain ⟨a,ha,rfl⟩ := List.mem_map.mp hi
  change 0 < s.width (undo s (number s a))
  rw [restore _ _ ha]; exact h.2.2.2 a ha

theorem preserve {l : List Labelled.Id} (sub : l ⊆ s.top) {m : ℕ}
    (b : Boundary s.width l m) :
    Boundary (view s).width (l.map (number s)) m := by
  obtain ⟨p,q,rfl,rfl⟩ := b
  refine ⟨_,_,List.map_append,?_⟩
  rw [List.map_map]
  exact congrArg List.sum (List.map_congr_left fun a ha => congrArg s.width
    (restore s a (sub (List.mem_append_left _ ha))))

private theorem search (l : List Labelled.Id) (sub : l ⊆ s.top) (i : ℕ) :
    locate (view s).width (l.map (number s)) i =
      (locate s.width l i).map (fun p => (number s p.1,p.2)) := by
  induction l generalizing i with
  | nil => rfl
  | cons a l ih =>
    have matchWidth : (view s).width (number s a) = s.width a :=
      congrArg _ (restore s a (sub (List.mem_cons_self ..)))
    rw [List.map_cons,locate,locate,matchWidth]
    split
    · rfl
    exact ih (fun _ h => sub (List.mem_cons_of_mem _ h)) _

theorem row (h : s.WellFormed) (i : ℕ) :
    (view s).eval i = s.eval i ∧ (view s).wordAt i = (s.wordAt i).map UInt8.ofNat := by
  have top : (view s).top = s.top.map (number s) := rfl
  have bot : (view s).bot = s.bot.map (number s) := rfl
  rw [WordIET.eval,WordIET.wordAt,top,search s s.top (List.Subset.refl _) i]
  cases loc : locate s.width s.top i with
  | none => simp [WordIET.eval,WordIET.wordAt,loc]
  | some pr =>
    obtain ⟨a,j⟩ := pr
    obtain ⟨mem,off,_⟩ := (locate_eq_some_iff s.width h.1 i a j).mp loc
    have orig := locate_startOf_add s.width h.2.1 (h.2.2.1.mem_iff.mp mem) off
    have atBot : locate (view s).width (view s).bot (startOf s.bot s.width a + j) =
        some (number s a,j) := by
      rw [bot,search s s.bot (fun _ hx => h.2.2.1.mem_iff.mpr hx),orig]
      rfl
    have eq := ((locate_eq_some_iff _ (legal s h).2.1 _ _ _).mp atBot).2.2
    simp only [WordIET.eval,WordIET.wordAt,loc,Option.map_some]
    exact ⟨eq.symm,congrArg (fun p => (s.word p).map UInt8.ofNat) (restore _ _ mem)⟩

theorem loop (m : ℕ) (h : s.WellFormed) :
    toWordIET ((entry s).elimToWidth m) = (elimToWidth m (view s) (legal s h)).1 :=
  toWordIET_elimToWidth _ _ ((toWordIET_wellFormed_iff _).mp (legal s h))
    (fun i hi => (labels s i hi).1)


open scoped Classical
/-- Exactly the same destinations and word bytes at every retained image
    slot. No positive-word premise, intersection test or unit-gap encoding. -/
theorem sealed (xs : List ℕ) (k o : ℕ) :
    let m := (count k o xs).m
    let trial := toWordIET ((entry (build (parts xs k o))).elimToWidth m)
    trial.totalWidth = m ∧ ∀ i : Fin m,
      trial.eval i = (Marked.sealedMap xs k o).eval i ∧
      trial.wordAt i = ((Marked.sealedMap xs k o).wordAt i).map UInt8.ofNat := by
  let ps := parts xs k o
  let u := build ps
  let w := wf xs k o
  let m := (count k o xs).m
  let L (x : Fin xs.length) := UInt8.ofNat (xs.get x)
  have a : Boundary (view u).width (view u).top m :=
    preserve u (List.Subset.refl _) (cuts ps).1
  have b : Boundary (view u).width (view u).bot m :=
    preserve u (fun _ hx => w.2.2.1.mem_iff.mpr hx) (cuts ps).2
  dsimp only
  rw [loop _ _ w]
  refine ⟨exactCut _ _ a b,fun i => ?_⟩
  obtain ⟨x,rfl⟩ := (slot xs k o).surjective i
  obtain ⟨old,wordOld⟩ := band (lf xs.get) xs.get (S xs k o) u w (cuts ps).1 (cuts ps).2
    (rank xs k o) x (slot xs k o x) (terminals xs k o x).1
    (fun z => (terminals xs k o z).2) (strip xs k o)
  have project (i j : ℕ) (v : List ℕ) (r : u.eval i = j ∧ u.wordAt i = v) :
      (view u).eval i = j ∧ (view u).wordAt i = v.map UInt8.ofNat :=
    ⟨(row u w i).1.trans r.1,(row u w i).2.trans (congrArg _ r.2)⟩
  obtain ⟨dest,wordNew⟩ := band (lf xs.get) L (S xs k o) (view u) (legal u w) a b
    (rank xs k o) x (slot xs k o x) (project _ _ _ (terminals xs k o x).1)
    (fun z => project _ _ _ (terminals xs k o z).2) (fun z h => project _ _ _ (strip xs k o z h))
  refine ⟨dest.trans old.symm,?_⟩
  have letters := congrArg (List.map UInt8.ofNat) wordOld
  rw [List.map_append] at letters
  apply List.append_cancel_right (bs := [L x.val])
  rw [wordNew]
  exact (by simp only [returnWord,List.map_reverse,List.map_ofFn] at letters; exact letters.symm)

/-- Discharge the pure clauses of ArenaRepresentsWordIET with
    left = n and one additional node for the sentinel. -/
theorem initial (xs : List ℕ) (k o : ℕ) :
    let st := entry (build (parts xs k o))
    let c := count k o xs
    st.WellFormed ∧ (∀ u ∈ st.side0, 1 ≤ u ∧ u < c.nodes+1) ∧
      st.totalWidth = c.m + xs.length := by
  let ps := parts xs k o
  let s := build ps
  have axisWidth : ((axis false ps).map size).sum = xs.length := by
    have a := congrArg List.length (projection false ps)
    have b := congrArg List.length (locations xs k o)
    simp only [List.length_map,Labelled.length] at a
    simp only [List.length_map,List.length_range] at b
    exact a.trans b
  have imageWidth : thin (image ps) = thin ps := ((List.mergeSort_perm ps _).map _).sum_eq
  refine ⟨(toWordIET_wellFormed_iff _).mp (legal s (wf xs k o)),fun i hi => ?_,?_⟩
  · have a := labels s i hi
    exact ⟨a.1,Nat.lt_succ_of_le (a.2.trans_eq (census xs k o))⟩
  · rw [← toWordIET_totalWidth]
    change ((s.top.map (number s)).map (view s).width).sum = _
    have widths : (s.top.map (number s)).map (view s).width = s.top.map s.width := by
      rw [List.map_map]
      exact List.map_congr_left fun x hx => congrArg s.width (restore s x hx)
    rw [widths]
    change ((initials (axis true (image ps)) ++ axis false ps).map size).sum = _
    rw [List.map_append,List.sum_append,axisWidth,mass,imageWidth]
    rfl

end Audit.Mirror
#print axioms Audit.Mirror.labels
#print axioms Audit.Mirror.row
#print axioms Audit.Mirror.loop
#print axioms Audit.Mirror.sealed
#print axioms Audit.Mirror.initial
