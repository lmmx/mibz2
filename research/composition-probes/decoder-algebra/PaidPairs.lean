import FlatPairs
import Program

/- The paid B4 representation. The empty-labelled exchange and the
   online tape step together. No lookahead or trace of future uses. -/
namespace Decoder.FlatPairs
open LeanBwt Observability

variable {α ι : Type*} [DecidableEq ι]

def Stored (m : Tape α ι) : Prop :=
  ∀ i, m.tag i ≤ m.issued ∧
    (m.tag i = 0 → refs (m.word i) = 0) ∧
    (m.tag i ≠ 0 → m.slots (m.tag i) = m.word i ∧ refs (m.word i) = 1)

theorem put_stored (t : ℕ) (m : Tape α ι) (h : Stored m) (x y d : ι) :
    Stored (put t m x y d) := by
  intro i
  unfold put
  dsimp only
  by_cases e : i = d
  · subst i
    split_ifs <;> simp only [Function.update_self]
    · exact h y
    · exact h x
    · simp [refs]
    · simp [refs]
  · have lt : m.tag i ≠ m.issued + 1 := Nat.ne_of_lt (Nat.lt_succ_of_le (h i).1)
    split_ifs <;> simp only [Function.update_of_ne e, Function.update_of_ne lt]
    · exact h i
    · exact h i
    · exact ⟨(h i).1.trans (Nat.le_succ _), (h i).2⟩
    · exact h i

theorem advance_stored (t : ℕ) (s : WordIET α ι) (m : Tape α ι) (h : Stored m) :
    Stored (advance t s m) := by
  cases s with
  | mk top bot width word =>
    cases top <;> cases bot <;> dsimp only [advance] <;> try exact h
    split_ifs <;> first | exact h | exact put_stored _ _ h _ _ _

-- Return the two orders and widths along with the view table.
def scan (t target : ℕ) : ℕ → WordIET α ι → Tape α ι → WordIET α ι × Tape α ι × ElimCost
  | 0, s, m => (s,m,.zero)
  | k+1, s, m =>
    if s.totalWidth ≤ target then (s,m,.zero)
    else
      let r := scan t target k (blank s.step) (advance t s m)
      let branch := match s.stepKind with
        | some kind => kind
        | none => .selfClose
      (r.1, r.2.1, .cons branch s.rowsRemoved r.2.2)

theorem scan_ok (t target : ℕ) (s : WordIET α ι) (wf : s.WellFormed)
    (m : Tape α ι) (h : Agree m s.word) (st : Stored m)
    (k : ℕ) (enough : s.totalWidth ≤ k) :
    let q := scan t target k (blank s) m
    q.1 = blank (elimToWidth target s wf).1 ∧
      q.2.1 = replay t target k (blank s) m ∧ Stored q.2.1 ∧
      q.2.2 = (elimToWidth target s wf).2 := by
  induction k generalizing s m with
  | zero =>
    have stop : s.totalWidth ≤ target := by omega
    simp only [scan, elimToWidth, replay, stop, ↓reduceDIte]
    exact ⟨trivial, trivial, st, trivial⟩
  | succ k ih =>
    dsimp only
    rw [scan, elimToWidth, replay, show (blank s).totalWidth = s.totalWidth from rfl]
    split_ifs with stop
    · exact ⟨rfl, rfl, st, rfl⟩
    have pos : 0 < s.totalWidth := by omega
    have top : s.top ≠ [] := fun ht => by simp [WordIET.totalWidth, ht] at pos
    have bot : s.bot ≠ [] := fun hb =>
      top (List.eq_nil_of_length_eq_zero (by rw [wf.2.2.1.length_eq, hb]; rfl))
    have less := (WordIET.step_totalWidth wf top bot).2
    obtain ⟨shape, words⟩ := advance_ok t s m h
    rw [shape]
    obtain ⟨a, b, c, d⟩ := ih s.step (WordIET.step_wellFormed wf) _ words
      (advance_stored _ _ _ st) (by omega)
    refine ⟨a, b, c, ?_⟩
    dsimp only
    rw [d]
    rfl

-- Distinguish flat labels from shared pair handles. No equality test on
-- strings. Two independently created pairs may have the same contents.
def key (m : Tape α ι) (i : ι) : ι ⊕ ℕ :=
  if m.tag i = 0 then .inl i else .inr (m.tag i)

def fetch (m : Tape α ι) : ι ⊕ ℕ → View α := Sum.elim m.word m.slots

omit [DecidableEq ι] in
theorem key_ok (m : Tape α ι) (h : Stored m) (i : ι) :
    fetch m (key m i) = m.word i ∧
    refs (m.word i) = if m.tag i = 0 then 0 else 1 := by
  unfold key
  split
  · rename_i e
    exact ⟨rfl, (h i).2.1 e⟩
  · rename_i e
    exact (h i).2.2 e

structure Bill where
  eager : ℕ
  deferred : ℕ
  emitted : ℕ
  sealed : ℕ
  entries : ℕ
  reads : ℕ
  active : ℕ
  hits : ℕ
  copies : ℕ
  deriving DecidableEq, Repr

-- Counts are logical bytes. Escape prefixes and vector overstores are
-- paid in the kernel price. No claim that these count cache lines.
structure Bytes where
  payload : ℕ
  tableReads : ℕ := 0
  tableWrites : ℕ := 0
  nodeReads : ℕ := 0
  nodeWrites : ℕ := 0
  deriving DecidableEq, Repr

def Bill.charge (b : Bill) : Bytes :=
  ⟨b.emitted + b.sealed, 8 * (b.reads + b.hits), 8 * (b.entries + b.copies),
    4 * b.active, 4 * b.hits⟩

def Bill.eagerCharge (b : Bill) : Bytes := {payload := b.eager}

theorem balance (b : Bill) (ok : b.emitted + b.deferred = b.eager) :
    b.charge.payload + b.deferred = b.eagerCharge.payload + b.sealed := by
  simp only [Bill.charge, Bill.eagerCharge]
  omega

def settlePairs (s : WordIET α ι) (m : Tape α ι) : WordIET α ι × Bill :=
  let ids := s.bot.map (key m)
  let out := resolve ids (fetch m)
  let touches := fun a => refs (fetch m a)
  ({s with word := fun i => value (out.1 (key m i))},
    ⟨m.eager, m.deferred, m.emitted, out.2, m.issued, m.reads,
     s.bot.length, (ids.map touches).sum, ∑ i ∈ ids.toFinset, touches i⟩)

theorem seal_eq (s : WordIET α ι) (m : Tape α ι)
    (st : Stored m) (link : ∀ i, value (m.word i) = s.word i) :
    (settlePairs (blank s) m).1 = s ∧
    (settlePairs (blank s) m).2.sealed =
      ∑ i ∈ (s.bot.map (key m)).toFinset, due (fetch m i) ∧
    (settlePairs (blank s) m).2.copies =
      ∑ i ∈ (s.bot.map (key m)).toFinset, refs (fetch m i) := by
  have h (i : ι) : value (fetch m (key m i)) = s.word i := by
    rw [(key_ok m st i).1, link]
  refine ⟨?_, (seal_view s (key m) (fetch m) h).2, rfl⟩
  have eq : (fun i => value ((resolve (s.bot.map (key m)) (fetch m)).1 (key m i))) = s.word := by
    funext i
    rw [(seal_ok _ _).1]
    split
    · simpa only [value, pieces, List.flatten_cons, List.flatten_nil, List.append_nil] using h i
    · exact h i
  simp only [settlePairs, blank, eq]

def result (t target : ℕ) (s : WordIET α ι) : WordIET α ι × Bill :=
  let start : Tape α ι := {word := fun i => .flat (s.word i)}
  let q := scan t target s.totalWidth (blank s) start
  settlePairs q.1 q.2.1

theorem paid (t target : ℕ) (s : WordIET α ι) (wf : s.WellFormed) :
    let r := result t target s
    r.1 = (elimToWidth target s wf).1 ∧
    r.2.emitted + r.2.deferred = r.2.eager ∧
    r.2.charge.payload + r.2.deferred = r.2.eagerCharge.payload + r.2.sealed ∧
    r.2.eager ≤ elimPutBytes target s wf := by
  let start : Tape α ι := {word := fun i => .flat (s.word i)}
  have ok : Agree start s.word := by simp [start, Agree, value, pieces]
  have st : Stored start := by simp [start, Stored, refs]
  obtain ⟨shape, words, stored, _⟩ := scan_ok t target s wf start ok st _ (le_refl _)
  obtain ⟨link, cost, total⟩ := audit t target s wf
  dsimp only [result]
  rw [shape, words]
  rw [words] at stored
  refine ⟨(seal_eq _ _ stored link).1, cost, balance _ cost, ?_⟩
  exact (Nat.le_add_right _ _).trans total.le

-- Any visit order of the active names, including the worker's
-- two-ended assignment, pays and exposes exactly the same values.
omit [DecidableEq ι] in
theorem order {κ : Type*} [DecidableEq κ] (a : κ → View α) {xs ys : List κ}
    (perm : xs.Perm ys) :
    resolve xs a = resolve ys a ∧
      (xs.map (fun i => refs (a i))).sum = (ys.map (fun i => refs (a i))).sum := by
  refine ⟨Prod.ext ?_ ?_, (perm.map _).sum_eq⟩
  · funext i
    rw [(seal_ok _ _).1, (seal_ok _ _).1]
    simp only [perm.mem_iff]
  · have eq : xs.toFinset = ys.toFinset := by ext; simp [perm.mem_iff]
    rw [(seal_ok _ _).2, (seal_ok _ _).2, eq]

-- The logical eager denominator is independent of the cutoff. It counts
-- both nonempty operands, before any deferral and after empty forwarding.
theorem put_eager (t : ℕ) (m : Tape α ι) {w : ι → List α} (h : Agree m w)
    (x y d : ι) :
    (put t m x y d).eager = m.eager +
      if (w x).isEmpty then 0 else if (w y).isEmpty then 0
      else (w x).length + (w y).length := by
  simp only [put, h.1]
  split_ifs <;> rfl

theorem advance_eager (t u : ℕ) (s : WordIET α ι) (m r : Tape α ι)
    (h : Agree m s.word) (h' : Agree r s.word) (eq : m.eager = r.eager) :
    (advance t (blank s) m).eager = (advance u (blank s) r).eager := by
  cases s with
  | mk top bot width word =>
    cases top <;> cases bot <;> dsimp only [blank, advance] <;> try exact eq
    split_ifs
    · exact eq
    all_goals rw [put_eager _ _ h, put_eager _ _ h', eq]

theorem replay_eager (t u target k : ℕ) (s : WordIET α ι) (m r : Tape α ι)
    (h : Agree m s.word) (h' : Agree r s.word) (eq : m.eager = r.eager) :
    (replay t target k (blank s) m).eager = (replay u target k (blank s) r).eager := by
  induction k generalizing s m r with
  | zero => exact eq
  | succ k ih =>
    rw [replay, replay]
    split_ifs with stop
    · exact eq
    rw [(advance_ok t s m h).1]
    exact ih s.step _ _ (advance_ok t s m h).2 (advance_ok u s r h').2
      (advance_eager _ _ s _ _ h h' eq)

theorem same_base (t u target : ℕ) (s : WordIET α ι) (wf : s.WellFormed) :
    (result t target s).2.eager = (result u target s).2.eager := by
  let start : Tape α ι := {word := fun i => .flat (s.word i)}
  have h : Agree start s.word := by simp [start, Agree, value, pieces]
  have st : Stored start := by simp [start, Stored, refs]
  dsimp only [result, settlePairs]
  rw [(scan_ok t target s wf start h st _ (le_refl _)).2.1,
      (scan_ok u target s wf start h st _ (le_refl _)).2.1]
  exact replay_eager _ _ _ _ _ _ _ h h rfl

inductive Cut where
  | k17 | k33 | k65
  deriving DecidableEq, Repr

def threshold : Cut → ℕ
  | .k17 => 17
  | .k33 => 33
  | .k65 => 65

noncomputable section
def engine : Option Cut → Inductor
  | none => eager
  | some c => fun xs t =>
    ⟨(result (threshold c) t (pass1 xs.get)).1,
      (paid _ _ _ (WordIET.ofColumn_represents xs.get).wf).1⟩

def pipeline (mode : Option Cut) (d : Producer) (c : Consumer) (o : Bool) (t : ℕ) (b : Block) :=
  if o then ((pass d b).map (fun z => unpack z.1)).bind (runWith (engine mode) c t b)
  else decode false t b

theorem pipeline_eq (mode : Option Cut) (d : Producer) (c : Consumer) (o : Bool)
    (t : ℕ) (b : Block) : pipeline mode d c o t b = program d c o t b := by
  unfold pipeline
  rw [inductor_eq (engine mode)]
  rfl

theorem through_crc (mode : Option Cut) (d : Producer) (c : Consumer) (o : Bool)
    (t : ℕ) (b : Block) : pipeline mode d c o t b = decode o t b := by
  rw [pipeline_eq, correct]

end

-- Equal contents, two different descriptors, one forwarded alias.
-- The alias must be resolved once. A nonempty use forces a flat result.
private def sample : Tape ℕ ℕ :=
  {word := fun i =>
    .flat (if i = 0 then [] else List.replicate (if i = 1 then 16 else 17) 7)}
private def examples := put 33 (put 33 (put 33 sample 1 2 3) 0 3 4) 1 2 5
#guard examples.tag 3 == examples.tag 4 && examples.tag 3 != examples.tag 5
#guard (resolve ([3,4,5].map (key examples)) (fetch examples)).2 == 66
#guard (put 33 examples 3 4 4).tag 4 == 0 && (put 33 examples 3 4 4).reads == 2

end Decoder.FlatPairs
