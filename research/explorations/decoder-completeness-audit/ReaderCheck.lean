import LeanBwt.Parallel.OrderedOutput

/- Delivery for arbitrary block partitions, without assuming a completed schedule. -/
namespace Audit.Delivery
open LeanBwt.Parallel

def calls : List ℕ → ℕ
  | [] => 0
  | n :: ns => (if n = 0 then 0 else 1) + calls ns

def need (s : ReaderState) : ℕ :=
  s.remBytes.length + s.termErr.isSome.toNat

/-- A positive read that returns no bytes has reached clean EOF. -/
theorem empty_ok (s t : ReaderState) (k : ℕ) (ok : readStep s (k+1) = (.ok [],t)) :
    need s = 0 := by
  rcases s with ⟨xs,bs,e,f⟩
  cases f with
  | some _ => simp [readStep] at ok
  | none =>
    induction bs generalizing xs with
    | nil =>
      cases xs with
      | cons => simp [readStep] at ok
      | nil =>
        cases e
        · simp [need,ReaderState.remBytes]
        · simp [readStep] at ok
    | cons b bs ih =>
      cases xs with
      | cons => simp [readStep] at ok
      | nil =>
        rw [readStep] at ok
        simpa [need,ReaderState.remBytes] using ih b (by simpa using ok)

/-- Each positive call either pays for at least one byte or observes a
    pending error, until nothing is owed. Empty blocks are allowed. -/
theorem enough (s : ReaderState) (caps : List ℕ) (fresh : s.failed = none)
    (h : need s ≤ calls caps) :
    let r := runReadSchedule s caps
    r.2.1.isSome = true ∨ (r.2.2.remBytes = [] ∧ s.termErr = none) := by
  induction caps generalizing s with
  | nil =>
    right
    simp [calls,need] at h
    simpa [runReadSchedule] using h
  | cons c cs ih =>
    have spec := readStep_invariant s c fresh
    rw [runReadSchedule]
    cases step : readStep s c with
    | mk res t =>
      cases res with
      | error => exact .inl rfl
      | ok bs =>
        rw [step] at spec
        rcases spec with ⟨_,bytes,term,fresh'⟩
        change t.termErr = s.termErr at term
        have len : bs.length + need t = need s := by
          simp only [need,← bytes,term,List.length_append,Nat.add_assoc]
        have bound : need t ≤ calls cs := by
          cases c with
          | zero => simp [calls] at h; omega
          | succ k =>
            simp [calls] at h
            cases bs with
            | nil => have := empty_ok s t k step; omega
            | cons => simp only [List.length_cons] at len; omega
        simpa only [term] using ih t fresh' bound

/-- The aggregate observation under this bound is independent of how
    the prefix was split by ordinary blocks or a handover. -/
theorem drain (bs : List (List UInt8)) (e : Option BzError) (caps : List ℕ)
    (h : bs.flatten.length + e.isSome.toNat ≤ calls caps) :
    let r := runReadSchedule (ReaderState.ofStream bs e) caps
    r.1 = bs.flatten ∧ r.2.1 = e := by
  apply drainReader_to_completion_eq
  exact enough _ _ rfl (by simpa [ReaderState.ofStream,need,ReaderState.remBytes] using h)

/-- One capacity-two read distinguishes the two completion hypotheses. -/
theorem split :
    let one := runReadSchedule (ReaderState.ofStream [[65,66]] none) [2]
    let two := runReadSchedule (ReaderState.ofStream [[65],[66]] none) [2]
    one.1 = [65,66] ∧ one.2.2.remBytes = [] ∧
    two.1 = [65] ∧ two.2.2.remBytes = [66] := by decide +kernel

theorem delayed (e : BzError) :
    let one := runReadSchedule (ReaderState.ofStream [[65,66]] (some e)) [2,2]
    let two := runReadSchedule (ReaderState.ofStream [[65],[66]] (some e)) [2,2]
    one.2.1 = some e ∧ two.2.1 = none ∧ two.2.2.termErr = some e := by
  simp [runReadSchedule,ReaderState.ofStream,readStep]

theorem pending (e : BzError) :
    readStep (ReaderState.ofStream [] (some e)) 0 =
      (.ok [],ReaderState.ofStream [] (some e)) := by
  simp [ReaderState.ofStream,readStep]

end Audit.Delivery
#print axioms Audit.Delivery.drain
#print axioms Audit.Delivery.split
#print axioms Audit.Delivery.delayed
#print axioms Audit.Delivery.pending
