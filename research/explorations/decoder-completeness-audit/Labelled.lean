import PieceOrder

/- Give the gaps occurrence identities and share each strip across axes.
   Erasing occurrence labels recovers RankGaps.arena verbatim. -/
namespace Audit.Labelled
open LeanBwt RankGaps Pieces

abbrev Id := Node × ℕ
abbrev Token := Id × ℕ
def size (a : Id) := width a.1
def hole (a : Id) := terminal a.1
def word (a : Id) : List ℕ := match a.1 with
  | .gap .. => []
  | .strip p => [p.byte]

def tag (q : ℕ) (a : Node) : Id := (a, if terminal a then q else 0)

def label : ℕ → List Node → List Id
  | _, [] => []
  | q, a :: as => tag q a :: label (q+1) as

def axis (s : Bool) (ps : List Piece) := label 0 (order true s 0 0 ps)
def initials (a : List Id) := a.filter hole

def build (ps : List Piece) : WordIET ℕ Id :=
  let a := axis false ps
  let b := axis true (image ps)
  ⟨initials b ++ a,initials a ++ b,size,word⟩

theorem forget (ns : List Node) (q : ℕ) : (label q ns).map Prod.fst = ns := by
  induction ns generalizing q with
  | nil => rfl
  | cons n ns ih => simp [label,tag,ih]

private theorem filtered (as : List Id) :
    (initials as).map Prod.fst = (as.map Prod.fst).filter terminal := by
  rw [List.filter_map]
  rfl

theorem erase (ps : List Piece) (r : Bool) :
    ((build ps).top.map Prod.fst,(build ps).bot.map Prod.fst) = arena r ps := by
  have eq : arena r ps = arena true ps := by cases r; exact arena_eq _; rfl
  rw [eq]
  simp [build,List.map_append,filtered,axis,forget,arena]

def expandId (a : Id) := (List.range (size a)).map (Prod.mk a)
def tokens (a : List Id) := a.flatMap expandId
def isGap (t : Token) := hole t.1
def hide (t : Token) : Option Token := if isGap t then none else some t
def pin (c : Cell) : Token := ((.strip c.1,0),c.2-c.1.pos)
def mask (c : Cell) : Option Token := if keptCell c then none else some (pin c)

private def ink : Node → List (Option Token)
  | .gap _ w => List.replicate w none
  | .strip p => (List.range p.width).map fun i => some ((.strip p,0),i)

private theorem names (ns : List Node) (q : ℕ) :
    (tokens (label q ns)).map hide = ns.flatMap ink := by
  induction ns generalizing q with
  | nil => rfl
  | cons n ns ih =>
    change ((expandId (tag q n)) ++ tokens (label (q+1) ns)).map hide = _
    rw [List.map_append,ih,List.flatMap_cons]
    cases n <;> simp [tag,ink,hide,isGap,hole,expandId,size,width,terminal,Function.comp_def]

private theorem showGap (s : Bool) (w : ℕ) :
    (gap s w).flatMap ink = List.replicate w none := by
  by_cases h : w = 0 <;> simp [gap,h,ink]

private theorem paint (s : Bool) (ps : List Piece) (a b : ℕ) (ab : a ≤ b) :
    (order true s a b ps).flatMap ink =
      List.replicate (b-a) none ++ (line ps).map mask := by
  induction ps generalizing a b with
  | nil => simp [order,line,showGap]
  | cons p ps ih =>
    change _ = _ ++ (unitRows p ++ line ps).map mask
    rw [List.map_append]
    cases h : p.keep with
    | false =>
      have u : (unitRows p).map mask = ink (.strip p) := by
        simp [unitRows,mask,keptCell,h,ink,pin,Function.comp_def,List.range'_eq_map_range]
      simp only [order,h,Bool.false_eq_true,↓reduceIte,List.flatMap_append,showGap,
        List.flatMap_cons,ih b b le_rfl,Nat.sub_self,List.replicate_zero,List.nil_append,u]
    | true =>
      have u : (unitRows p).map mask = List.replicate p.width none := by
        simp [unitRows,mask,keptCell,h,Function.comp_def]
      rw [order,ite_eq_left h,u,ih a _ (by omega),←List.append_assoc,←List.replicate_add,
        show b-a+p.width = b+p.width-a by omega]

/-- At full resolution an axis marks exactly the retained cells as gaps.
    Every other row has its actual strip label and within-strip offset. -/
theorem projection (s : Bool) (ps : List Piece) :
    (tokens (axis s ps)).map hide = (line ps).map mask := by
  rw [axis,names,paint s ps 0 0 le_rfl]; rfl

theorem gaps (a : List Id) : tokens (initials a) = (tokens a).filter isGap := by
  induction a with
  | nil => rfl
  | cons x xs ih =>
    by_cases h : hole x <;>
      simp [initials,tokens,expandId,List.filter_map,isGap,Function.comp_def,h] at ih ⊢ <;>
        exact ih

theorem length (a : List Id) : (tokens a).length = (a.map size).sum := by
  simp [tokens,List.length_flatMap,expandId]

theorem mass (s : Bool) (ps : List Piece) :
    ((initials (axis s ps)).map size).sum = thin ps := by
  have eq := congrArg (fun l => (l.filter Option.isNone).length) (projection s ps)
  simp only [List.filter_map,List.length_map,Function.comp_def] at eq
  have h : ∀ t, (hide t).isNone = isGap t := by intro t; unfold hide; split <;> simp_all
  have v : ∀ c, (mask c).isNone = keptCell c := by intro c; unfold mask; split <;> simp_all
  simp only [h,v] at eq
  rw [←length,gaps,eq,←List.length_map (f := Prod.snd),retained]
  simp only [rows,thin,List.length_flatMap]
  congr 2
  funext p
  split <;> simp

theorem cuts (ps : List Piece) :
    Boundary size (build ps).top (thin ps) ∧ Boundary size (build ps).bot (thin ps) := by
  have perm : thin (image ps) = thin ps := ((List.mergeSort_perm ps _).map _).sum_eq
  exact ⟨⟨_,_,rfl,(mass true _).trans perm⟩,⟨_,_,rfl,mass false _⟩⟩

theorem lookup (a : List Id) (i : ℕ) :
    locate size a i = (tokens a)[i]? := by
  induction a generalizing i with
  | nil => rfl
  | cons x xs ih =>
    rw [locate]
    change _ = (expandId x ++ tokens xs)[i]?
    split
    next h =>
      rw [List.getElem?_append_left (by simpa [expandId] using h)]
      simp [expandId,h]
    next h =>
      rw [List.getElem?_append_right (by simpa [expandId] using not_lt.mp h),ih]
      simp [expandId]

end Audit.Labelled
