import Labelled

/- An explicit, well-formed interpretation of the initial unlabelled lists. -/
namespace Audit.Labelled
open LeanBwt RankGaps Pieces

private def strips (ps : List Piece) :=
  (ps.filter fun p => !p.keep).map (fun p => ((Node.strip p,0) : Id))

private theorem positive (k o x : ℕ) (rs : List (ℕ × ℕ)) :
    ∀ p ∈ split k o x rs, p.keep = false → 0 < p.width := by
  induction rs generalizing x with
  | nil => simp [split]
  | cons q rs ih =>
    obtain ⟨c,w⟩ := q
    have last := ih (x+w)
    simp only [split]
    split
    · simp only [List.mem_cons]
      rintro p (rfl|hp) h
      · contradiction
      exact last p hp h
    split
    next inside =>
      split <;> split <;>
        simp only [List.nil_append,List.singleton_append,List.forall_mem_cons] <;>
        repeat' first | exact last | constructor | (intro h; first | contradiction | omega)
    · simp only [List.mem_cons]
      rintro p (rfl|hp) h
      · simp only; omega
      exact last p hp h

private theorem real (xs : List ℕ) (k o : ℕ) :
    (strips (parts xs k o)).Nodup ∧ ∀ a ∈ strips (parts xs k o), 0 < size a := by
  have pos := positive k o 0 (runs xs)
  constructor
  · have l := (List.pairwise_flatMap.mp (increasing xs k o)).2
    apply List.Nodup.map
    · exact fun _ _ e => Node.strip.inj (congrArg Prod.fst e)
    refine (l.filter _).imp_of_mem ?_
    intro p q hp _ rel eq
    subst q
    obtain ⟨m,c⟩ := List.mem_filter.mp hp
    have h : (p,p.pos) ∈ unitRows p := by
      simp [unitRows,pos p m (by simpa using c)]
    exact lt_irrefl _ (rel _ h _ h)
  · intro a h
    obtain ⟨p,hp,rfl⟩ := List.mem_map.mp h
    obtain ⟨m,c⟩ := List.mem_filter.mp hp
    exact pos p m (by simpa using c)

private theorem unique (q : ℕ) (ns : List Node) :
    (initials (label q ns)).Nodup ∧ ∀ a ∈ initials (label q ns), q ≤ a.2 := by
  induction ns generalizing q with
  | nil => simp [initials,label]
  | cons n ns ih =>
    obtain ⟨nd,lb⟩ := ih (q+1)
    change ((tag q n :: label (q+1) ns).filter hole).Nodup ∧
      ∀ a ∈ (tag q n :: label (q+1) ns).filter hole, _
    by_cases yes : hole (tag q n)
    · rw [List.filter_cons_of_pos yes]
      have here : (tag q n).2 = q := ite_eq_left yes
      refine ⟨List.nodup_cons.mpr ⟨fun h => ?_,nd⟩,?_⟩
      · have := lb _ h; omega
      · intro a ha
        rcases List.mem_cons.mp ha with rfl|mem
        · exact here.symm.le
        · exact le_trans (Nat.le_succ _) (lb _ mem)
    · rw [List.filter_cons_of_neg yes]
      exact ⟨nd,fun a ha => le_trans (Nat.le_succ _) (lb a ha)⟩

private theorem side (s : Bool) (ps : List Piece) (x : Id)
    (mem : x ∈ initials (axis s ps)) : ∃ w, x.1 = .gap s w ∧ 0 < w := by
  have m : x.1 ∈ (order true s 0 0 ps).filter terminal := by
    obtain ⟨m,c⟩ := List.mem_filter.mp mem
    refine List.mem_filter.mpr ⟨?_,c⟩
    rw [←forget (order true s 0 0 ps) 0]
    exact List.mem_map_of_mem m
  have aux (l : List Piece) (i j : ℕ)
      (h : x.1 ∈ (order true s i j l).filter terminal) :
      ∃ w, x.1 = .gap s w ∧ 0 < w := by
    have gapOk (w : ℕ) (inG : x.1 ∈ (gap s w).filter terminal) :
        ∃ v, x.1 = .gap s v ∧ 0 < v := by
      by_cases z : w = 0
      · simp [gap,z] at inG
      exact ⟨w,by simpa [gap,z] using (List.mem_filter.mp inG).1,Nat.pos_of_ne_zero z⟩
    induction l generalizing i j with
    | nil => exact gapOk _ h
    | cons p l ih =>
      rw [order] at h
      split at h
      · exact ih _ _ h
      · simp only [↓reduceIte,List.filter_append,List.filter_cons,terminal,Bool.false_eq_true,
          List.mem_append] at h
        exact h.elim (gapOk _) (ih _ _)
  exact aux _ _ _ m

private theorem keep_strips (s : Bool) (ps : List Piece) :
    ((axis s ps).filter fun a => !hole a) = strips ps := by
  have tags (q : ℕ) (ns : List Node) :
      ((label q ns).filter fun a => !hole a) =
        (ns.filter fun n => !terminal n).map (fun n => (n,0)) := by
    induction ns generalizing q with
    | nil => rfl
    | cons n ns ih =>
      cases n <;> simp [label,hole,tag,terminal] at ih ⊢ <;> exact ih _
  have none (w : ℕ) : ((gap s w).filter fun n => !terminal n) = [] := by
    by_cases z : w = 0 <;> simp [gap,z,terminal]
  rw [axis,tags]
  suffices ∀ i j, ((order true s i j ps).filter fun n => !terminal n).map
      (fun n => (n,0)) = strips ps from this 0 0
  induction ps with
  | nil => simp [order,none,strips]
  | cons p ps ih =>
    intro i j
    cases keep : p.keep
    · simp only [order,keep,Bool.false_eq_true,↓reduceIte,List.filter_append,none,
        List.nil_append]
      rw [List.filter_cons_of_pos (p := fun n => !terminal n) (by rfl),List.map_cons,ih]
      simp [strips,keep]
    · exact (by simpa [order,keep,strips] using ih i (j+p.width))

private theorem decomposition (s : Bool) (ps : List Piece) :
    (axis s ps).Perm (initials (axis s ps) ++ strips ps) := by
  rw [←keep_strips s ps]
  exact (List.filter_append_perm _ _).symm

theorem wf (xs : List ℕ) (k o : ℕ) : (build (parts xs k o)).WellFormed := by
  let ps := parts xs k o
  let a := axis false ps
  let b := axis true (image ps)
  let s := build ps
  have top : s.top.Perm ((initials b ++ initials a) ++ strips ps) := by
    rw [List.append_assoc]; exact (decomposition false ps).append_left _
  have bot : s.bot.Perm ((initials a ++ initials b) ++ strips (image ps)) := by
    rw [List.append_assoc]; exact (decomposition true (image ps)).append_left _
  have order : s.top.Perm s.bot :=
    top.trans ((List.perm_append_comm.append
      (((List.mergeSort_perm ps _).symm.filter _).map _)).trans bot.symm)
  have pair : (initials b ++ initials a).Nodup := by
    refine List.nodup_append.mpr ⟨(unique _ _).1,(unique _ _).1,?_⟩
    intro u hu v hv eq
    obtain ⟨_,e,_⟩ := side true _ u hu
    obtain ⟨_,f,_⟩ := side false _ v hv
    rw [eq,f] at e
    cases e
  obtain ⟨nd,pos⟩ := real xs k o
  have gapAt (u : Id) (h : u ∈ initials b ++ initials a) :
      hole u = true ∧ 0 < size u := by
    rcases List.mem_append.mp h with hb|ha
    · obtain ⟨_,e,p⟩ := side true _ u hb
      simp [size,width,hole,e,terminal,p]
    · obtain ⟨_,e,p⟩ := side false _ u ha
      simp [size,width,hole,e,terminal,p]
  have distinct : s.top.Nodup := by
    apply top.symm.nodup
    refine List.nodup_append.mpr ⟨pair,nd,?_⟩
    intro u hu v hv eq
    obtain ⟨_,_,rfl⟩ := List.mem_map.mp hv
    have := (gapAt u hu).1
    rw [eq] at this
    contradiction
  refine ⟨distinct,order.nodup distinct,order,?_⟩
  intro u hu
  exact (List.mem_append.mp (top.mem_iff.mp hu)).elim (fun h => (gapAt u h).2) (pos u)

/-- Active nodes exclude the zero sentinel of a one-based representation. -/
theorem census (xs : List ℕ) (k o : ℕ) :
    (build (parts xs k o)).top.length = (count k o xs).nodes := by
  let ps := parts xs k o
  have gaps (s : Bool) (qs : List Piece) :
      (initials (axis s qs)).length = gapCount (order true s 0 0 qs) := by
    have a := congrArg (fun l => (l.filter terminal).length) (forget (order true s 0 0 qs) 0)
    rw [List.filter_map,List.length_map] at a
    exact a
  have splitLen := (decomposition false ps).length_eq
  rw [List.length_append,gaps] at splitLen
  change (initials (axis true (image ps)) ++ axis false ps).length = _
  rw [List.length_append,gaps,splitLen]
  simp only [strips,List.length_map,Counts.nodes,count,ps,parts]
  omega

end Audit.Labelled
#print axioms Audit.Labelled.wf
