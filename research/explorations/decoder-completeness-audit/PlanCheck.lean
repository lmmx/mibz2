import RealCheck
import MarkedCheck

/- Derive address and finish obligations from the worker reply, including
   refusal with a dirty private buffer. No postcondition on attempts. -/
namespace Audit.Place
open LeanBwt LeanBwt.Parallel

variable (O : BlockOracle) (d : List UInt8)

/-- Candidate positions and level guesses can be completely wrong. -/
def work (bits : List ℕ) (g : ℕ → ℕ) : SpecPool O d where
  cands := bits
  results i :=
    match O.parseAndDecode d i (g i) with
    | .ok (.block e c (.ok bs)) => some ⟨e,g i,bs,c⟩
    | _ => none
  pool_sound := by
    intro i v h
    split at h
    next ok => cases h; exact ok
    contradiction

def plan (r : Option SpecDone) : Option BlockPlan :=
  r.map fun b => ⟨b.endBit,b.level,b.bytes.length,b.crc⟩

def bytes (r : Option SpecDone) := (r.map SpecDone.bytes).getD []
def width (r : Option SpecDone) := ((plan r).map BlockPlan.len).getD 0
abbrev Job := ℕ × List UInt8

def assign (off : ℕ) : List (Option SpecDone) → List Job
  | [] => []
  | r :: rs => (off, bytes r) :: assign (off + width r) rs

theorem layout (rs : List (Option SpecDone)) (off : ℕ) :
    assign off rs = prefixWritesAux off (rs.map bytes) ∧
    (rs.map width).sum = (rs.map bytes).flatten.length := by
  induction rs generalizing off with
  | nil => exact ⟨rfl,rfl⟩
  | cons r rs ih =>
    have w : width r = (bytes r).length := by cases r <;> rfl
    obtain ⟨a,b⟩ := ih (off + (bytes r).length)
    simp only [assign, List.map_cons, prefixWritesAux, List.sum_cons,
      List.flatten_cons,List.length_append,a,b,w,and_self]

variable {O d} (pool : SpecPool O d)
def replies := pool.cands.map pool.results
def valid := contiguousValid O d pool.cands ((replies pool).map plan)

theorem chain (h : valid pool = true) :
    seqDecode O d = .ok ((replies pool).map bytes).flatten := by
  refine (contiguousValid_sound O d pool.cands ((replies pool).map plan)
    ((replies pool).map bytes) (by simp [replies]) (by simp [replies]) ?_ h).2
  intro i hi q hq
  simp only [replies,List.getElem_map] at hq ⊢
  cases r : pool.results pool.cands[i] with
  | none => rw [r] at hq; cases hq
  | some v =>
    rw [r] at hq
    cases hq
    exact pool.pool_sound _ _ r

/-- The scheduler permutes the jobs it receives. Addresses are computed
    from plans, with no assumption that they are the right prefix sums. -/
abbrev Schedule := ∀ jobs : List Job, { order // List.Perm order jobs }
variable (s : Schedule) (buf : List UInt8)
def used := ((replies pool).map width).sum
def scratch := applyWrites buf (s (assign 0 (replies pool))).val
def attempt :=
  if valid pool ∧ used pool ≤ buf.length then some ((scratch pool s buf).take (used pool))
  else none

theorem placed (ok : valid pool = true) (cap : used pool ≤ buf.length) :
    seqDecode O d = .ok ((scratch pool s buf).take (used pool)) ∧
    (scratch pool s buf).drop (used pool) = buf.drop (used pool) := by
  obtain ⟨a,b⟩ := layout (replies pool) 0
  rw [used,b,scratch,a]
  obtain ⟨p,t⟩ := deferred_placement_any_order_eq_concat ((replies pool).map bytes)
    _ (s _).property buf (b ▸ cap)
  exact ⟨(chain pool ok).trans (congrArg Except.ok p.symm),t⟩

def dispatch :=
  match attempt pool s buf with
  | some out => Except.ok out
  | none => pooledRecover O d pool

theorem recover : dispatch pool s buf = seqDecode O d := by
  unfold dispatch attempt
  split_ifs with h
  · exact (placed pool s buf h.1 h.2).1.symm
  · exact pooledRecover_eq_seqDecode _ _ _

/-- Even with missing candidates, arbitrary level guesses, order and
    capacity. Covers refusal, a second pooled attempt, and final replay. -/
theorem direct (k : ℕ) (d : List UInt8) (bits : List ℕ) (g : ℕ → ℕ) :
    dispatch (work (Marked.oracle k) d bits g) s buf =
      seqDecode Join.oracle d := by
  rw [recover,Marked.replace]

def backwards : Schedule := fun jobs => ⟨jobs.reverse, List.reverse_perm jobs⟩

/-- The gate is blind to the claimed length even on a real block. -/
theorem blind :
    contiguousValid Join.oracle Real.single [32] [some ⟨208,1,0,0x81b02d8b⟩] = true ∧
    attempt (work Join.oracle Real.single [32] (fun _ => 1)) backwards [204,204] =
      some [65] := by
  decide +kernel

/-- A duplicated magic hit writes two private A's. Only one may escape. -/
theorem duplicate :
    let pool := work Join.oracle Real.single [32,32] (fun _ => 1)
    scratch pool backwards [204,204] = [65,65] ∧
    attempt pool backwards [204,204] = none ∧
    dispatch pool backwards [204,204] = .ok [65] := by
  dsimp only
  rw [recover]
  refine ⟨by decide +kernel,by decide +kernel,?_⟩
  rw [seqDecode,Real.valid]
  rfl

/-- Even with one correct candidate and a successful parse, the wrong
    level will be rejected. This reaches the final sequential retry. -/
theorem wrong_level :
    let pool := work Join.oracle Real.single [32] (fun _ => 2)
    scratch pool backwards [204] = [65] ∧
    attempt pool backwards [204] = none ∧
    walkChain Join.oracle Real.single pool = .fellBack [] ∧
    dispatch pool backwards [204] = .ok [65] := by
  dsimp only
  rw [recover]
  refine ⟨by decide +kernel,by decide +kernel,by decide +kernel,?_⟩
  rw [seqDecode,Real.valid]
  rfl

end Audit.Place
#print axioms Audit.Place.layout
#print axioms Audit.Place.chain
#print axioms Audit.Place.placed
#print axioms Audit.Place.direct
#print axioms Audit.Place.blind
#print axioms Audit.Place.duplicate
#print axioms Audit.Place.wrong_level
