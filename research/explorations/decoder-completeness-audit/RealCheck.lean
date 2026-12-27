import OracleCheck
import ParallelCheck
import ReachCheck

/- Actual BZh1 fixture from cases.py, without using a toy block format. -/
namespace Audit.Real
open LeanBwt LeanBwt.Parallel Audit.Join

def truncated : List UInt8 :=
  [66,90,104,49,49,65,89,38,83,89,129,176,45,139,0,0,0,4,0,32,0,32,0,33]

def single : List UInt8 :=
  truncated ++ [1,2,23,114,69,56,80,144,129,176,45,139]

theorem length_error :
    FrontEnd.readLengthsRef truncated 188 3 = .ok ([2,2,2],196) ∧
    FrontEnd.readLengthsRef truncated 196 3 = .error .badCodeLength ∧
    (FrontEnd.parseBlockHeaderRaw truncated 32 1).2 = 188 ∧
    oracle.parseAndDecode truncated 32 1 = .error .badCodeLength := by
  decide +kernel

theorem a1 : oracle.parseAndDecode single 32 1 =
    .ok (.block 208 0x81b02d8b (.ok [65])) := by decide +kernel

theorem a2 : oracle.parseAndDecode single 32 2 =
    .ok (.block 208 0x81b02d8b (.ok [65])) := by decide +kernel

theorem lastItem : oracle.parseAndDecode single 208 1 =
    .ok (.endStream 0x81b02d8b 288) := by decide +kernel

theorem impossible (pool : SpecPool oracle single) : ¬ pool.IsCompleteFor := by
  intro h
  exact (by decide : (1 : ℕ) ≠ 2) (Audit.Parallel.level_unique h a1 a2)

def only : SpecPool oracle single where
  cands := [32]
  results p := if p = 32 then some ⟨208,1,[65],0x81b02d8b⟩ else none
  pool_sound := by
    intro p r h
    split at h
    next hp => subst p; cases h; exact a1
    contradiction

private theorem initial : parseStreamHeader single 0 = some 1 := by decide +kernel
private theorem finalHeader : parseStreamHeader single 36 = none := by decide +kernel

private theorem states {p s} (h : Chain.Reach oracle single p s) :
    match (generalizing := false) s with
    | none => p = 0 ∨ p = 288
    | some (l,c) => l = 1 ∧ ((p = 32 ∧ c = 0) ∨ (p = 208 ∧ c = 0x81b02d8b)) := by
  induction h with
  | start => exact .inl rfl
  | header _ hdr _ ih =>
    rcases ih with rfl|rfl
    · rw [show 0 / 8 = 0 from rfl, initial] at hdr
      cases hdr
      exact ⟨rfl,.inl ⟨rfl,rfl⟩⟩
    · rw [show 288 / 8 = 36 from rfl, finalHeader] at hdr
      contradiction
  | block _ ok ih =>
    rcases ih with ⟨rfl,⟨rfl,rfl⟩|⟨rfl,rfl⟩⟩
    · rw [a1] at ok
      cases ok
      exact ⟨rfl,.inr ⟨rfl,by decide⟩⟩
    · rw [lastItem] at ok
      cases ok
  | footer _ ok ih =>
    rcases ih with ⟨rfl,⟨rfl,rfl⟩|⟨rfl,rfl⟩⟩
    · rw [a1] at ok
      cases ok
    · rw [lastItem] at ok
      cases ok
      exact .inr rfl

theorem localCover : Chain.Covers only := by
  intro p l c e f bs h ok
  rcases states h with ⟨rfl,⟨rfl,rfl⟩|⟨rfl,rfl⟩⟩
  · exact ⟨by decide, ⟨_,rfl,rfl⟩⟩
  · rw [lastItem] at ok
    cases ok

theorem valid : seqDecodePrefix oracle single = ([[65]],none) := by
  have hd : single.length = 36 := rfl
  rw [seqDecodePrefix, seqDecodeAux]
  simp only [hd, Nat.zero_div, initial]
  rw [seqDecodeAux, a1]
  simp only [hd]
  rw [seqDecodeAux, lastItem]
  simp only [hd]
  rw [seqDecodeAux]
  rfl

theorem accepts : walkChain oracle single only = .accepted [[65]] := by
  rw [Chain.accepts _ localCover (by rw [valid]),valid]

end Audit.Real
#print axioms Audit.Real.length_error
#print axioms Audit.Real.impossible
#print axioms Audit.Real.localCover
#print axioms Audit.Real.accepts
