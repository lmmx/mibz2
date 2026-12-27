import CodeCheck

/- A bit-level grammar for the payload following a successful header.
   No executable lookup, Kraft premise or zero padding in the grammar. -/
open LeanBwt.FrontEnd
namespace Audit.Payload

def Token (t : HuffTable) (d : List UInt8) (p s q : ℕ) : Prop :=
  s < t.lens.length ∧ q = p + t.lens.getD s 0 ∧ q ≤ 8*d.length ∧
    canonicalCode t.lens s = readBits d p (t.lens.getD s 0)

/-- The index n is the number of slots left in this group. -/
inductive Group (t : HuffTable) (d : List UInt8) : ℕ → ℕ → Bool → List ℕ → ℕ → Prop
  | full {p} : p ≤ 8*d.length → Group t d 0 p false [] p
  | last {n p q} : Token t d p t.eob q → Group t d (n+1) p true [t.eob] q
  | more {n p q v s b ss} : Token t d p s q → s ≠ t.eob → Group t d n q b ss v →
      Group t d (n+1) p b (s::ss) v

/-- Only a final EOB licenses ignoring the unused selector suffix. -/
inductive Body (ts : List HuffTable) (d : List UInt8) : List ℕ → ℕ → List ℕ → ℕ → Prop
  | stop {g rest t p ss q} : ts[g]? = some t → Group t d 50 p true ss q →
      Body ts d (g::rest) p ss q
  | next {g rest t p ss q ys v} : ts[g]? = some t → Group t d 50 p false ss q →
      Body ts d rest q ys v → Body ts d (g::rest) p (ss ++ ys) v

variable {d : List UInt8} {t : HuffTable} {ts : List HuffTable}

theorem Group.bounds {n p b ss v} (h : Group t d n p b ss v) :
    p ≤ v ∧ v ≤ 8*d.length := by
  induction h with
  | full a => exact ⟨le_rfl,a⟩
  | last a => exact ⟨a.2.1 ▸ Nat.le_add_right _ _,a.2.2.1⟩
  | more a _ _ ih => exact ⟨le_trans (by rw [a.2.1]; exact Nat.le_add_right _ _) ih.1,ih.2⟩

theorem Body.bounds {gs p ss v} (h : Body ts d gs p ss v) :
    p ≤ v ∧ v ≤ 8*d.length := by
  induction h with
  | stop _ g => exact g.bounds
  | next _ g _ ih => exact ⟨g.bounds.1.trans ih.1,ih.2⟩

private theorem lookup (ht : Codes.Exact t) (p s q : ℕ) :
    t.decodeSlow d p = .ok (s,q) ∧ q ≤ 8*d.length ↔ Token t d p s q := by
  have law := ht (fun _ => 0) d p s q
  rw [decodeRootLut1_eq_decodeSlow] at law
  rw [law,Token]
  tauto

theorem Group.run (ht : Codes.Exact t) {n p b ss v} (h : Group t d n p b ss v)
    (a : List ℕ) : decodeTableCount t d n p a = .ok (b,a.reverse ++ ss,v) := by
  induction h generalizing a with
  | full => simp [decodeTableCount]
  | last m => simp [decodeTableCount, ((lookup ht _ _ _).mpr m).1]
  | more m ne _ ih =>
    rw [decodeTableCount,((lookup ht _ _ _).mpr m).1]
    simpa only [ne,↓reduceIte,List.reverse_cons,List.append_assoc,List.singleton_append]
      using ih (_ :: a)

theorem group (ht : Codes.Exact t) (n p : ℕ) (b : Bool) (a ss : List ℕ) (v : ℕ)
    (h : decodeTableCount t d n p a = .ok (b,ss,v)) (hv : v ≤ 8*d.length) :
    ∃ ys, ss = a.reverse ++ ys ∧ Group t d n p b ys v := by
  induction n generalizing p a with
  | zero =>
    simp only [decodeTableCount,Except.ok.injEq,Prod.mk.injEq] at h
    obtain ⟨rfl,rfl,rfl⟩ := h
    exact ⟨[],(List.append_nil _).symm,.full hv⟩
  | succ n ih =>
    rw [decodeTableCount] at h
    split at h
    · contradiction
    next s q hit =>
      split at h
      next he =>
        simp only [Except.ok.injEq,Prod.mk.injEq] at h
        obtain ⟨rfl,rfl,rfl⟩ := h
        subst s
        exact ⟨_,List.reverse_cons,.last ((lookup ht _ _ _).mp ⟨hit,hv⟩)⟩
      next ne =>
        obtain ⟨ys,rfl,g⟩ := ih _ _ h
        refine ⟨s::ys,by simp, .more ?_ ne g⟩
        exact (lookup ht _ _ _).mp ⟨hit,g.bounds.1.trans hv⟩

variable (ht : ∀ t ∈ ts, Codes.Exact t)
include ht

theorem Body.run {gs p ss v} (h : Body ts d gs p ss v) (a : List ℕ) :
    decodeGroupsRef ts d gs p a = .ok (a ++ ss,v) := by
  induction h generalizing a with
  | stop get gr =>
    have g := gr.run (ht _ (List.mem_of_getElem? get)) []
    rw [decodeGroupsRef,get]
    simp only [groupSize,g,List.reverse_nil,List.nil_append, not_lt.mpr gr.bounds.2,↓reduceIte]
  | next get gr _ ih =>
    have g := gr.run (ht _ (List.mem_of_getElem? get)) []
    rw [decodeGroupsRef,get]
    simp only [groupSize,g,List.reverse_nil,List.nil_append,not_lt.mpr gr.bounds.2,↓reduceIte]
    rw [← List.append_assoc]
    exact ih _

theorem groups (gs : List ℕ) (p : ℕ) (a ss : List ℕ) (v : ℕ)
    (h : decodeGroupsRef ts d gs p a = .ok (ss,v)) :
    ∃ ys, ss = a ++ ys ∧ Body ts d gs p ys v := by
  induction gs generalizing p a with
  | nil => contradiction
  | cons g gs ih =>
    rw [decodeGroupsRef] at h
    split at h
    · contradiction
    next t get =>
      have law := ht t (List.mem_of_getElem? get)
      split at h
      · contradiction
      next xs q run =>
        split_ifs at h
        next bound =>
          obtain ⟨ys,eq,gr⟩ := group law _ _ _ _ _ _ run (le_of_not_gt bound)
          simp only [List.reverse_nil,List.nil_append] at eq
          subst xs
          obtain ⟨rfl,rfl⟩ := Prod.mk.inj (Except.ok.inj h)
          exact ⟨ys,rfl,.stop get gr⟩
      next xs q run =>
        split_ifs at h
        next bound =>
          obtain ⟨ys,eq,gr⟩ := group law _ _ _ _ _ _ run (le_of_not_gt bound)
          simp only [List.reverse_nil,List.nil_append] at eq
          subst xs
          obtain ⟨zs,rfl,body⟩ := ih _ _ h
          exact ⟨ys++zs,List.append_assoc ..,.next get gr body⟩

theorem group_iff (gs : List ℕ) (p : ℕ) (ss : List ℕ) (v : ℕ) :
    decodeGroupsRef ts d gs p [] = .ok (ss,v) ↔ Body ts d gs p ss v := by
  constructor
  · intro h
    obtain ⟨ys,rfl,r⟩ := groups ht _ _ _ _ _ h
    exact r
  · intro h; exact h.run ht []

omit ht

theorem header (p l : ℕ) (h : BlockHeader) (s z : ℕ)
    (ok : parseBlockHeaderRaw d p l = (.ok (.inr (h,s)),z)) :
    z = s ∧ (∀ t ∈ h.tables, Codes.Exact t) ∧ (∀ t ∈ h.tables, t.eob = h.eob) := by
  simp only [parseBlockHeaderRaw] at ok
  split_ifs at ok <;> try simp only [Prod.mk.injEq, reduceCtorEq, false_and, Except.ok.injEq] at ok
  split at ok
  · simp at ok
  next xs p₅ hm =>
    split_ifs at ok <;> try simp only [Prod.mk.injEq, reduceCtorEq, false_and] at ok
    split at ok
    · simp at ok
    next sels p₈ hs =>
      split at ok
      · simp at ok
      next tabs p₉ r =>
        simp only [Prod.mk.injEq, Except.ok.injEq,Sum.inr.injEq] at ok
        obtain ⟨⟨rfl,rfl⟩,rfl⟩ := ok
        refine ⟨rfl,Codes.tables _ _ _ _ _ _ _ (by simp) r,fun t m => ?_⟩
        exact (readAllTables_spec _ _ _ _ _ _ _ (by simp) r t m).2.1

/-- Successful block decoding is equivalent to the published raw header
    and physical canonical code groups up to the first EOB. -/
theorem item_iff (p l : ℕ) (h : BlockHeader) (ss : List ℕ) (v : ℕ) :
    decodeBlockItemRef d p l = .ok (.block h ss v) ↔
      ∃ s, parseBlockHeaderRaw d p l = (.ok (.inr (h,s)),s) ∧
        Body h.tables d h.selectors s ss v := by
  constructor
  · intro ok
    unfold decodeBlockItemRef at ok
    cases hr : parseBlockHeaderRaw d p l with
    | mk res z =>
      rw [hr] at ok
      dsimp only at ok
      split_ifs at ok
      cases res with
      | error => contradiction
      | ok it =>
        rcases it with ⟨c,e⟩ | ⟨hdr,s⟩
        · simp at ok
        obtain ⟨rfl,law,_⟩ := header _ _ _ _ _ hr
        dsimp only at ok
        split at ok
        · contradiction
        next ys q g =>
          split_ifs at ok
          cases ok
          exact ⟨z,rfl,(group_iff law _ _ _ _).mp g⟩
  · rintro ⟨s,hr,body⟩
    have run := (group_iff (header _ _ _ _ _ hr).2.1 _ _ _ _).mpr body
    obtain ⟨a,b⟩ := body.bounds
    simp only [decodeBlockItemRef,hr,run,not_lt.mpr (a.trans b),not_lt.mpr b,↓reduceIte]

theorem Group.shape {n p b ss v} (h : Group t d n p b ss v) :
    (b = false ∧ ss.length = n ∧ t.eob ∉ ss) ∨
    (b = true ∧ ∃ ys, ss = ys ++ [t.eob] ∧ ys.length < n ∧ t.eob ∉ ys) := by
  induction h with
  | full => simp
  | last => exact .inr ⟨rfl,[],rfl,Nat.succ_pos _,by simp⟩
  | @more n p q v s b ss _ ne _ ih =>
    rcases ih with ⟨rfl,len,ex⟩ | ⟨rfl,ys,rfl,len,ex⟩
    · exact .inl ⟨rfl,by simp [len],by simp [ex,Ne.symm ne]⟩
    · exact .inr ⟨rfl,s::ys,rfl,by simpa using len,by simp [ex,Ne.symm ne]⟩

theorem Body.terminal {gs p ss v e} (h : Body ts d gs p ss v)
    (common : ∀ t ∈ ts, t.eob = e) :
    ∃ ys, ss = ys ++ [e] ∧ e ∉ ys ∧ ys.length < 50*gs.length := by
  induction h with
  | stop get gr =>
    obtain ⟨_,ys,rfl,len,ex⟩ := gr.shape.resolve_left (by simp)
    rw [← common _ (List.mem_of_getElem? get)]
    exact ⟨ys,rfl,ex,by rw [List.length_cons]; omega⟩
  | @next g rest t p prefix₁ q ss v get gr _ ih =>
    obtain ⟨_,len,ex⟩ := gr.shape.resolve_right (by simp)
    obtain ⟨ys,rfl,no,lt⟩ := ih
    rw [common _ (List.mem_of_getElem? get)] at ex
    refine ⟨prefix₁ ++ ys,(List.append_assoc ..).symm,by simp [ex,no],?_⟩
    rw [List.length_append,List.length_cons]
    omega

theorem no_suffix (p l : ℕ) (h : BlockHeader) (ss : List ℕ) (v : ℕ)
    (ok : decodeBlockItemRef d p l = .ok (.block h ss v)) :
    ∃ ys, ss = ys ++ [h.eob] ∧ h.eob ∉ ys ∧ ys.length < 50*h.selectors.length := by
  obtain ⟨_,hr,body⟩ := (item_iff _ _ _ _ _).mp ok
  exact body.terminal (header _ _ _ _ _ hr).2.2

end Audit.Payload
#print axioms Audit.Payload.item_iff
#print axioms Audit.Payload.no_suffix

namespace Audit.Payload
open LeanBwt

/-- The disagreement at the first possible flag byte survives whole-stream
    framing. No choice of backend body can make the two APIs agree even
    on whether they fail as Truncated at block 0, bit 32. -/
theorem whole_flag :
    Parallel.seqDecode Join.oracle Items.F.flag = .error ⟨.randomised,some 0,some 32⟩ := by
  decide +kernel

theorem no_body :
    ¬ ∃ body, ∀ data,
      BackEnd.decodeBzip2Streams body data = .error ⟨.truncated,some 0,some 32⟩ ↔
      Parallel.seqDecode Join.oracle data = .error ⟨.truncated,some 0,some 32⟩ := by
  rintro ⟨body,agree⟩
  have h := (agree _).mp (Items.truncated_flag body).2
  rw [whole_flag] at h
  cases h

end Audit.Payload
#print axioms Audit.Payload.no_body
