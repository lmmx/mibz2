import Slots

/- Stable sorting of split pieces agrees at every row with stable sorting
   of the original column, and also on the retained subsequence. -/
namespace Audit.Pieces
open LeanBwt RankGaps Slots

abbrev Cell := Piece × ℕ
def unitRows (p : Piece) := (List.range' p.pos p.width).map (Prod.mk p)
def line (ps : List Piece) := ps.flatMap unitRows
def byte (a : Cell) := a.1.byte
def keptCell (a : Cell) := a.1.keep
def lex (a b : Cell) := byte a < byte b ∨ (byte a = byte b ∧ a.2 < b.2)

theorem retained (ps : List Piece) :
    ((line ps).filter keptCell).map Prod.snd = rows ps := by
  simp only [line, unitRows, List.filter_flatMap, List.map_flatMap, rows]
  congr 1
  funext p
  by_cases q : p.keep <;> simp [List.filter_map, Function.comp_def,keptCell,q]

private theorem locs (k o x : ℕ) (rs : List (ℕ × ℕ)) :
    (line (split k o x rs)).map Prod.snd = List.range' x (rs.map Prod.snd).sum := by
  induction rs generalizing x with
  | nil => rfl
  | cons p rs ih =>
    obtain ⟨c,w⟩ := p
    have chunk (p : Piece) (r : List Piece) :
        (line (p::r)).map Prod.snd = List.range' p.pos p.width ++ (line r).map Prod.snd := by
      simp [line,unitRows,Function.comp_def]
    rw [List.map_cons,List.sum_cons,←List.range'_append,one_mul]
    simp only [split]
    split
    · rw [chunk,ih]
    split
    next h =>
      let l := o-x
      let r := x+w-(o+1)
      have left : (List.range' x l ++ [o]) ++ List.range' (o+1) r = List.range' x w := by
        have a : x+l = o := by unfold l; omega
        have b : l + 1 + r = w := by unfold l r; omega
        rw [show [o] = List.range' (x+1*l) 1 by simp [a], List.range'_append,
            show o+1 = x+1*(l+1) by omega, List.range'_append,b]
      rw [← left]
      clear left
      split <;> split <;> simp only [List.nil_append,List.singleton_append,chunk,ih] <;>
        simp [l,r, *,List.append_assoc]
    · rw [chunk,ih]

private theorem letters (k o x : ℕ) (rs : List (ℕ × ℕ)) :
    (line (split k o x rs)).map byte = expand rs := by
  have chunk (p : Piece) (r : List Piece) :
      (line (p::r)).map byte = List.replicate p.width p.byte ++ (line r).map byte := by
    simp [line,unitRows,Function.comp_def,byte]
  induction rs generalizing x with
  | nil => rfl
  | cons p rs ih =>
    obtain ⟨c,w⟩ := p
    change _ = List.replicate w c ++ expand rs
    simp only [split]
    split
    · rw [chunk,ih]
    split
    next h =>
      split <;> split <;> simp only [List.nil_append,List.singleton_append,chunk,ih,
        ←List.append_assoc,←List.replicate_add] <;> congr 2 <;> omega
    · rw [chunk,ih]

theorem perm (ps : List Piece) : (line (image ps)).Perm (line ps) :=
  (List.mergeSort_perm ps _).flatMap (fun _ _ => List.Perm.refl _)

theorem sorted (ps : List Piece) (h : (line ps).Pairwise (fun x y => x.2 < y.2)) :
    (line (image ps)).Pairwise lex := by
  let le := fun (p q : Piece) => decide (p.byte ≤ q.byte)
  have tr : ∀ a b c, le a b → le b c → le a c := by
    simp only [le, decide_eq_true_eq]
    exact fun _ _ _ => Nat.le_trans
  have tot : ∀ a b, le a b || le b a := by
    simp only [le,Bool.or_eq_true,decide_eq_true_eq]
    exact fun _ _ => Nat.le_total _ _
  have nd : (line (image ps)).Pairwise (fun a b => byte a ≤ byte b) := by
    apply List.pairwise_flatMap.mpr
    constructor
    · intro p _
      simp [unitRows,byte,List.pairwise_iff_get]
    · apply (List.pairwise_mergeSort tr tot ps).imp
      intro p q hp
      simp [unitRows,byte]
      intros
      exact of_decide_eq_true hp
  have tie (c : ℕ) :
      ((line (image ps)).filter (fun a => decide (byte a = c))) =
      ((line ps).filter (fun a => decide (byte a = c))) := by
    let pick := fun p : Piece => decide (p.byte = c)
    have same (qs : List Piece) :
        (line qs).filter (fun a => decide (byte a = c)) = line (qs.filter pick) := by
      induction qs with
      | nil => rfl
      | cons p qs ih =>
        by_cases a : p.byte = c <;>
          simp [line,unitRows,List.filter_map,Function.comp_def,byte,pick,a] at ih ⊢ <;> exact ih
    rw [same,same]
    have ord : (ps.filter pick).Pairwise (fun a b => le a b) := by
      rw [List.pairwise_iff_forall_sublist]
      intro a b hab
      have ha := (List.mem_filter.mp (hab.subset (by simp : a ∈ [a,b]))).2
      have hb := (List.mem_filter.mp (hab.subset (by simp : b ∈ [a,b]))).2
      simp only [pick,le,decide_eq_true_eq] at *
      exact le_of_eq (ha.trans hb.symm)
    have sub := (List.sublist_mergeSort tr tot ord List.filter_sublist).filter pick
    rw [List.filter_filter] at sub
    simp only [Bool.and_self] at sub
    exact congrArg line (sub.eq_of_length ((List.mergeSort_perm ps le).filter pick).length_eq.symm).symm
  rw [List.pairwise_iff_forall_sublist]
  intro a b hab
  have ab := List.pairwise_iff_forall_sublist.mp nd hab
  rcases lt_or_eq_of_le ab with lt|eq
  · exact .inl lt
  have s := hab.filter (fun r => decide (byte r = byte b))
  rw [tie] at s
  simp only [List.filter_cons,eq,decide_true,↓reduceIte,List.filter_nil] at s
  exact .inr ⟨eq, List.pairwise_iff_forall_sublist.mp (h.filter _) s⟩


/-- One argument handles both the full and retained stable permutations. -/
theorem action {n : ℕ} {a b : List Cell} (L : Fin n → ℕ)
    (dom : a.map byte = List.ofFn L) (inc : a.Pairwise (fun x y => x.2 < y.2))
    (ord : b.Pairwise lex) (permAB : b.Perm a) (i : Fin n) :
    b[(lf L i).val]? = a[i.val]? := by
  have size : a.length = n := by simpa using congrArg List.length dom
  let f (j : Fin n) := a[j.val]'(j.isLt.trans_eq size.symm)
  have eq : a = List.ofFn f := by
    apply List.ext_getElem
    · simpa
    · intros; rw [List.getElem_ofFn]
  have val (j : Fin n) : byte (f j) = L j := by
    rw [eq,List.map_ofFn] at dom
    exact congrFun (List.ofFn_injective dom) j
  have strict : StrictMono (fun j => (f j).2) := by
    intro x y xy
    exact List.pairwise_iff_getElem.mp inc _ _ _ _ xy
  let inv := (lf L).symm
  have eq' : b = List.ofFn (f ∘ inv) := by
    refine List.Perm.eq_of_pairwise ?_ ord ?_ ?_
    · intro x y _ _ xy yx
      unfold lex at xy yx
      omega
    · rw [List.pairwise_iff_getElem]
      intro x y hx hy xy
      rw [List.getElem_ofFn,List.getElem_ofFn]
      let u : Fin n := ⟨x,by simpa using hx⟩
      let v : Fin n := ⟨y,by simpa using hy⟩
      have q : lf L (inv u) < lf L (inv v) := by simpa [inv] using (show u < v from xy)
      rw [lf_lt_lf_iff] at q
      change lex (f (inv u)) (f (inv v))
      rwa [lex,val,val,show (f (inv u)).2 < (f (inv v)).2 ↔ inv u < inv v from strict.lt_iff_lt]
    · refine permAB.trans ?_
      rw [eq]
      have inj : Function.Injective f := fun _ _ h => strict.injective (congrArg Prod.snd h)
      apply (List.perm_ext_iff_of_nodup (List.nodup_ofFn.mpr inj)
        (List.nodup_ofFn.mpr (inj.comp inv.injective))).mpr
      intro c
      simp only [List.mem_ofFn,Function.comp_apply]
      exact ⟨by rintro ⟨j,rfl⟩; exact ⟨inv.symm j, by rw [inv.apply_symm_apply]⟩,
             by rintro ⟨j,rfl⟩; exact ⟨inv j,rfl⟩⟩
  rw [eq,eq',List.getElem?_ofFn,List.getElem?_ofFn]
  simp [inv]

variable (xs : List ℕ) (k o : ℕ)
abbrev parts := split k o 0 (runs xs)
abbrev dom := line (parts xs k o)
abbrev img := line (image (parts xs k o))

theorem locations : (dom xs k o).map Prod.snd = List.range xs.length := by
  rw [dom,parts,locs,total,List.range_eq_range']

theorem increasing : (dom xs k o).Pairwise (fun x y => x.2 < y.2) := by
  rw [←List.pairwise_map (f := Prod.snd),locations,List.range_eq_range']
  exact List.pairwise_lt_range' 1

theorem whole (x : Fin xs.length) :
    (img xs k o)[(lf xs.get x).val]? = (dom xs k o)[x.val]? :=
  action xs.get (by rw [dom,parts,letters,runs_ok,List.ofFn_get]) (increasing xs k o)
    (sorted _ (increasing xs k o)) (perm _) x

theorem head_at (x : Fin xs.length) :
    ∃ c, (dom xs k o)[x.val]? = some c ∧ c.2 = x.val ∧ byte c = xs.get x := by
  have h : ((dom xs k o).map byte)[x.val]? = some (xs.get x) := by
    rw [dom,parts,letters,runs_ok,List.getElem?_eq_getElem x.isLt]
    rfl
  rw [List.getElem?_map,Option.map_eq_some_iff] at h
  obtain ⟨c,atc,eq⟩ := h
  refine ⟨c,atc,?_,eq⟩
  have loc := congrArg (fun l : List ℕ => l[x.val]?) (locations xs k o)
  simpa [atc,x.isLt] using loc

theorem subset_at (r : R xs k o) :
    ∃ c, ((dom xs k o).filter keptCell)[r.val]? = some c ∧
      (dom xs k o)[(row xs k o r).val.val]? = some c ∧
      keptCell c = true ∧ byte c = letter xs k o r := by
  let x := (row xs k o r).val
  have hit : (((dom xs k o).filter keptCell).map Prod.snd)[r.val]? = some x.val := by
    rw [dom,retained]
    exact List.getElem?_eq_getElem (show r.val < (kept xs k o).length from
      r.isLt.trans_eq (admission xs k o).2.1.symm)
  rw [List.getElem?_map,Option.map_eq_some_iff] at hit
  obtain ⟨c,hc,pos⟩ := hit
  obtain ⟨mem,keep⟩ := List.mem_filter.mp (List.mem_of_getElem? hc)
  obtain ⟨i,hi,he⟩ := List.mem_iff_getElem.mp mem
  have ix : i = x.val := by
    have q := congrArg (fun l : List ℕ => l[i]?) (locations xs k o)
    have lt : i < xs.length := by
      have := congrArg List.length (locations xs k o)
      simp only [List.length_map,List.length_range] at this
      omega
    simpa [List.getElem?_eq_getElem hi,he,pos,lt] using q.symm
  have a : (dom xs k o)[x.val]? = some c := by
    rw [←ix,List.getElem?_eq_getElem hi,he]
  obtain ⟨d,hd,_,byteEq⟩ := head_at xs k o x
  rw [a] at hd
  cases hd
  exact ⟨c,hc,a,keep,byteEq⟩

theorem retained_image (x : S xs k o) :
    ((img xs k o).filter keptCell)[(slot xs k o x).val]? =
      ((dom xs k o).filter keptCell)[(rank xs k o x).val]? := by
  have sel : ((dom xs k o).filter keptCell).map byte = List.ofFn (letter xs k o) := by
    have len : ((dom xs k o).filter keptCell).length = (count k o xs).m := by
      simpa only [List.length_map] using
        (congrArg List.length (retained (parts xs k o))).trans (admission xs k o).2.1
    apply List.ext_getElem
    · simp [len]
    intro i hi hj
    let r : R xs k o := ⟨i,by simpa using hj⟩
    obtain ⟨c,hc,_,_,eq⟩ := subset_at xs k o r
    rw [List.getElem_map,List.getElem_ofFn,(List.getElem?_eq_some_iff.mp hc).choose_spec]
    exact eq
  exact action _ sel ((increasing xs k o).filter _) ((sorted _ (increasing xs k o)).filter _)
    ((perm _).filter _) (rank xs k o x)

end Audit.Pieces
#print axioms Audit.Pieces.whole
#print axioms Audit.Pieces.retained_image
