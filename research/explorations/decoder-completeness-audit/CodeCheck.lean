import OracleCheck

/- Canonical codes on the reachable part of a possibly oversubscribed table. -/
open LeanBwt LeanBwt.FrontEnd
namespace Audit.Codes

def sample : List UInt8 := [
  66, 90, 104, 49, 49, 65, 89, 38, 83, 89, 92, 80, 91, 210, 0, 0, 0, 4,
  0, 32, 0, 32, 0, 33, 48, 65, 23, 114, 69, 56, 80, 144, 92, 80, 91, 210]

def parsed :=
  match decodeBlockItemRef sample 32 1 with
  | .ok (.block h syms p) => some (h.selectors,h.tables.map HuffTable.lens,syms,p)
  | _ => none

theorem accepted :
    parsed = some ([0],[[2,1,1],[2,2,2]],[1,2],208) ∧
    Parallel.seqDecodePrefix Join.oracle sample = ([[65,65]],none) := by
  decide +kernel

theorem overfull :
    ¬ KraftValid [2,1,1] ∧ kraftSum [2,1,1] = 5 * 2^18 ∧ canonicalCode [2,1,1] 0 = 4 := by
  refine ⟨fun hv => ?_,by decide +kernel⟩
  exact (by decide +kernel : ¬ (kraftSum [2,1,1] ≤ 2^maxCodeLen)) hv.kraft

variable (ls : List ℕ) (hb : ∀ l ∈ ls, 1 ≤ l ∧ l ≤ maxCodeLen)

private theorem mono : Monotone (cumCount ls) := by
  exact monotone_nat_of_le_succ fun n => by rw [cumCount]; omega

include hb in
private theorem index (s i : ℕ) :
    (buildPerm ls)[i]? = some s ↔
      s < ls.length ∧ i = cumCount ls (ls.getD s 0) + rankInLen ls s := by
  constructor
  · intro h
    have hp := buildPerm_perm ls hb
    have hs : s < ls.length := List.mem_range.mp (hp.subset (List.mem_of_getElem? h))
    obtain ⟨_,a⟩ := List.getElem?_eq_some_iff.mp h
    obtain ⟨_,b⟩ := List.getElem?_eq_some_iff.mp (buildPerm_getElem_eq ls hb hs)
    exact ⟨hs,(hp.nodup_iff.mpr List.nodup_range).getElem_inj_iff.mp (a.trans b.symm)⟩
  · rintro ⟨h,rfl⟩
    exact buildPerm_getElem_eq ls hb h

include hb in
private theorem lookup (l b s : ℕ) (lo : firstCode ls l ≤ b)
    (hi : (b : ℤ) ≤ huffLimit ls l) :
    (HuffTable.ofLens ls).symbolAt l b = some s ↔
      s < ls.length ∧ ls.getD s 0 = l ∧ canonicalCode ls s = b := by
  change (if 0 ≤ (b:ℤ) - huffBase ls l ∧ (b:ℤ) - huffBase ls l < ls.length
    then (buildPerm ls)[((b:ℤ) - huffBase ls l).toNat]? else none) = some s ↔ _
  unfold huffLimit at hi
  unfold huffBase
  set i := ((b : ℤ) - (firstCode ls l - (cumCount ls l : ℤ))).toNat
  have bounds : cumCount ls l ≤ i ∧ i < cumCount ls (l+1) := by
    rw [cumCount]; unfold i; omega
  constructor
  · intro h
    split at h
    · obtain ⟨hs,eq⟩ := (index ls hb s i).mp h
      have hr := rankInLen_lt_lenCount ls hs
      have same : ls.getD s 0 = l := by
        by_contra! ne
        rcases ne.lt_or_gt with lt | gt
        · have step := mono ls lt
          rw [cumCount] at step
          omega
        · have step : cumCount ls (l+1) ≤ cumCount ls (ls.getD s 0) := mono ls gt
          omega
      rw [same] at eq
      refine ⟨hs,same,?_⟩
      unfold canonicalCode
      rw [same]
      unfold i at eq
      omega
    contradiction
  · rintro ⟨hs,same,code⟩
    unfold canonicalCode at code
    rw [same] at code
    have eq : i = cumCount ls (ls.getD s 0) + rankInLen ls s := by
      rw [same]; unfold i; omega
    have h := (index ls hb s i).mpr ⟨hs,eq⟩
    have lt : i < ls.length := by
      have a := (List.getElem?_eq_some_iff.mp h).1
      rwa [(buildPerm_perm ls hb).length_eq,List.length_range] at a
    split
    · exact h
    · unfold i at lt; omega

private theorem earlier (d : List UInt8) (p l m : ℕ) (lt : l < m)
    (h : firstCode ls m ≤ readBits d p m) : firstCode ls l + lenCount ls l ≤ readBits d p l := by
  have shift := firstCode_mono_shift ls l (m-l-1)
  rw [show l+(m-l-1)+1 = m by omega, show m-l-1+1 = m-l by omega] at shift
  have div := readBits_div_pow d p l (m-l)
  rw [show l+(m-l) = m by omega] at div
  rw [← div]
  exact (Nat.le_div_iff_mul_le (Nat.two_pow_pos _)).mpr (shift.trans h)

private theorem first_min : firstCode ls (minCodeLen ls) = 0 := by
  suffices ∀ n, n ≤ minCodeLen ls → firstCode ls n = 0 from this _ le_rfl
  intro n h
  induction n with
  | zero => rfl
  | succ n ih =>
    have missing : n ∉ ls := fun hn => Nat.not_lt.mpr (minCodeLen_le ls hn) h
    rw [firstCode,ih (by omega),lenCount,List.count_eq_zero_of_not_mem missing]

include hb in
/-- Successful symbol decoding is exactly canonical-code matching, even on
    tables that violate Kraft. readBits zero-pads past EOF, so the caller
    must additionally check v ≤ 8 * d.length for physical consumption. -/
theorem decode_iff (d : List UInt8) (p s v : ℕ) :
    (HuffTable.ofLens ls).decodeSlow d p = .ok (s,v) ↔
    s < ls.length ∧ v = p + ls.getD s 0 ∧ canonicalCode ls s = readBits d p (ls.getD s 0) := by
  let w := ls.getD s 0
  have mem (hs : s < ls.length) : w ∈ ls := by
    simp [w,List.getD_eq_getElem?_getD,hs,List.getElem_mem]
  have bound (hs : s < ls.length) : w ≤ maxCodeLen := (hb _ (mem hs)).2
  have step (fuel l : ℕ) (enough : maxCodeLen < fuel + l)
      (lo : firstCode ls l ≤ readBits d p l) :
      (HuffTable.ofLens ls).decodeSlowLoop d p fuel l = .ok (s,v) ↔
      s < ls.length ∧ l ≤ w ∧ v = p + w ∧ canonicalCode ls s = readBits d p w := by
    induction fuel generalizing l with
    | zero =>
      constructor
      · intro h; cases h
      · rintro ⟨hs,h,_⟩
        have := bound hs
        omega
    | succ k ih =>
      rw [HuffTable.decodeSlowLoop]
      split
      · constructor
        · intro h; cases h
        · rintro ⟨hs,h,_⟩
          have := bound hs
          omega
      dsimp only
      split
      next lim =>
        change (readBits d p l : ℤ) ≤ huffLimit ls l at lim
        refine Iff.trans (b := (HuffTable.ofLens ls).symbolAt l (readBits d p l) = some s ∧
          v = p + l) ?_ ?_
        · cases (HuffTable.ofLens ls).symbolAt l (readBits d p l) <;> simp [eq_comm]
        rw [lookup ls hb l _ s lo lim]
        constructor
        · rintro ⟨⟨hs,he,hc⟩,hv⟩
          exact ⟨hs,he.ge,by simpa only [show w = l from he] using hv,
            by simpa only [show w = l from he] using hc⟩
        · rintro ⟨hs,hw,hv,hc⟩
          have he : w = l := by
            by_contra ne
            have hlt := lt_of_le_of_ne hw (Ne.symm ne)
            have ge : firstCode ls w ≤ readBits d p w := by rw [← hc]; exact Nat.le_add_right _ _
            have := earlier ls d p l w hlt ge
            unfold huffLimit at lim
            omega
          rw [he] at hc hv
          exact ⟨⟨hs,he,hc⟩,hv⟩
      next lim =>
        change ¬ (readBits d p l : ℤ) ≤ huffLimit ls l at lim
        unfold huffLimit at lim
        have advance : firstCode ls (l+1) ≤ readBits d p (l+1) := by rw [readBits,firstCode]; omega
        rw [ih (l+1) (by omega) advance]
        constructor
        · rintro ⟨hs,h,rest⟩
          exact ⟨hs,by omega,rest⟩
        · rintro ⟨hs,h,hv,hc⟩
          have hr : rankInLen ls s < lenCount ls w := rankInLen_lt_lenCount ls hs
          have grow : l+1 ≤ w := by
            by_contra bad
            have he : w = l := by omega
            change firstCode ls w + rankInLen ls s = readBits d p w at hc
            rw [he] at hc hr
            omega
          exact ⟨hs,grow,hv,hc⟩
  unfold HuffTable.decodeSlow
  rw [step _ _ (by omega) (by change firstCode ls (minCodeLen ls) ≤ _; rw [first_min]; omega)]
  exact ⟨fun ⟨a,_,b⟩ => ⟨a,b⟩,fun ⟨a,b⟩ => ⟨a,minCodeLen_le ls (mem a),b⟩⟩

/-- Exact public single-symbol LUT contract for any table read by the
    frontend. The symbol input need not be the table input. -/
def Exact (t : HuffTable) := ∀ (extra : ℕ → ℕ) (d : List UInt8) (p s v : ℕ),
  t.decodeRootLut1 extra d p = .ok (s,v) ↔
  s < t.lens.length ∧ v = p + t.lens.getD s 0 ∧
    canonicalCode t.lens s = readBits d p (t.lens.getD s 0)

theorem tables (d : List UInt8) (a n p : ℕ) (acc ts : List HuffTable) (q : ℕ)
    (pre : ∀ t ∈ acc, Exact t) (ok : readAllTables d a n p acc = .ok (ts,q)) :
    ∀ t ∈ ts, Exact t := by
  induction n generalizing p acc with
  | zero =>
    simp only [readAllTables,Except.ok.injEq,Prod.mk.injEq] at ok
    exact fun t h => pre t (List.mem_reverse.mp (ok.1.symm ▸ h))
  | succ n ih =>
    rw [readAllTables] at ok
    cases hr : readLengthsRef d p a with
    | error => rw [hr] at ok; cases ok
    | ok pair =>
      obtain ⟨lens,p'⟩ := pair
      rw [hr] at ok
      refine ih p' (HuffTable.ofLens lens :: acc) ?_ ok
      intro t h
      rcases List.mem_cons.mp h with rfl | h
      · intro extra data pos sym e
        rw [decodeRootLut1_eq_decodeSlow]
        exact decode_iff lens (readLengthsRef_bounds d p a hr) data pos sym e
      exact pre t h

end Audit.Codes
#print axioms Audit.Codes.accepted
#print axioms Audit.Codes.overfull
#print axioms Audit.Codes.decode_iff
#print axioms Audit.Codes.tables
