import Settlement

/- Minimality is extensional, with arbitrary reachable incoming states and
right continuations. It says nothing about the size of an encoding, or
about a restricted language of inputs from a particular encoder. -/
namespace Decoder.Lane

private theorem test_one (q : Phase) (c : ℕ) :
    pending (act [c,c,c] q).exit = true ↔ q = .one c := by
  cases q <;> simp [act, empty, thenDo, byte, pending] <;> split_ifs <;>
    simp_all [eq_comm]

private theorem test_two (q : Phase) (c : ℕ) :
    pending (act [c,c] q).exit = true ↔ q = .two c := by
  cases q <;> simp [act, empty, thenDo, byte, pending] <;> split_ifs <;>
    simp_all [eq_comm]

private theorem test_three (q : Phase) (c : ℕ) :
    pending (act [c] q).exit = true ↔ q = .three c := by
  cases q <;> simp [act, byte, pending] <;> split_ifs <;>
    simp_all [eq_comm]

def legal (allowed : ℕ → Prop) (xs : List ℕ) := ∀ x ∈ xs, allowed x

def valid (allowed : ℕ → Prop) : Phase → Prop
  | .idle => True
  | .one x | .two x | .three x | .count x => allowed x

theorem valid_exit {α : ℕ → Prop} {xs : List ℕ} (h : legal α xs) (q : Phase)
    (hq : valid α q) : valid α (act xs q).exit := by
  induction xs generalizing q with
  | nil => exact hq
  | cons c xs ih =>
    have hc := h c (by simp)
    apply ih (fun x hx => h x (List.mem_cons_of_mem _ hx)) (byte c q).exit
    cases q <;> simp only [byte] <;> try split_ifs
    all_goals first | exact hc | trivial

theorem observable {α : ℕ → Prop} (zero : α 0) (one' : α 1)
    (a b : Effect) (va : valid α a.exit) (vb : valid α b.exit)
    (h : ∀ ys, legal α ys → ys.length ≤ 3 →
      observe (applyTo (act ys) a) = observe (applyTo (act ys) b)) : a = b := by
  have p (ys : List ℕ) (hy : legal α ys) (len : ys.length ≤ 3) :
      pending (act ys a.exit).exit = pending (act ys b.exit).exit := by
    have test (e : Effect) : (observe e).isNone = pending e.exit := by
      unfold observe
      cases pending e.exit <;> rfl
    have t := congrArg Option.isNone (h ys hy len)
    rw [test, test] at t
    exact t
  have p0 : pending a.exit = pending b.exit := p [] (by simp [legal]) (by decide)
  have outs : a.out = b.out := by
    cases ha : a.exit <;> cases hb : b.exit <;>
      simp [ha,hb,pending] at p0
    all_goals
      first
      | simpa [observe, applyTo, act, empty, pending, ha, hb] using h [] (by simp [legal]) (by decide)
      | simpa [observe, applyTo, act, byte, pending, ha, hb] using h [0] (by simp [legal,zero]) (by decide)
  have one (c : ℕ) (hc : α c) : a.exit = .one c ↔ b.exit = .one c := by
    rw [← test_one, ← test_one, p [c,c,c] (by simp [legal,hc]) (by simp)]
  have two (c : ℕ) (hc : α c) : a.exit = .two c ↔ b.exit = .two c := by
    rw [← test_two, ← test_two, p [c,c] (by simp [legal,hc]) (by simp)]
  have three (c : ℕ) (hc : α c) : a.exit = .three c ↔ b.exit = .three c := by
    rw [← test_three, ← test_three, p [c] (by simp [legal,hc]) (by simp)]
  have exits : a.exit = b.exit := by
    cases ha : a.exit with
    | idle =>
      cases hb : b.exit with
      | idle => rfl
      | one c => exact ha.symm.trans ((one c (by simpa only [hb,valid] using vb)).mpr hb)
      | two c => exact ha.symm.trans ((two c (by simpa only [hb,valid] using vb)).mpr hb)
      | three c => exact ha.symm.trans ((three c (by simpa only [hb,valid] using vb)).mpr hb)
      | count => simp [ha,hb,pending] at p0
    | one c => exact ((one c (by simpa only [ha,valid] using va)).mp ha).symm
    | two c => exact ((two c (by simpa only [ha,valid] using va)).mp ha).symm
    | three c => exact ((three c (by simpa only [ha,valid] using va)).mp ha).symm
    | count c =>
      cases hb : b.exit <;> simp [ha,hb,pending] at p0
      simpa [observe, applyTo, act, byte, pending, ha, hb, outs] using h [1] (by simp [legal,one']) (by decide)
  cases a
  cases b
  simp_all only

def reach : Phase → List ℕ
  | .idle => []
  | .one c => [c]
  | .two c => [c,c]
  | .three c => [c,c,c]
  | .count c => [c,c,c,c]

theorem reaches (q : Phase) : (act (reach q) .idle).exit = q := by
  cases q <;> simp [reach, act, thenDo, empty, byte]

private theorem check_separates (a b : Option (List ℕ))
    (h : ∀ expected, check expected a = check expected b) : a = b := by
  cases a with
  | none =>
    cases b with
    | none => rfl
    | some xs => simpa [check] using h (~~~(xs.foldl crcByte 0xffffffff))
  | some xs =>
    specialize h (~~~(xs.foldl crcByte 0xffffffff))
    cases b with
    | none => simp [check] at h
    | some ys =>
      simp only [check, ↓reduceIte] at h
      split at h
      · cases h; rfl
      · contradiction

-- The *actual* checked decoder observes only a block's bytes + CRC or
-- its error. Neither intermediate bytes nor a lane exit is in the observer.
theorem coarsestFor {α : ℕ → Prop} (zero : α 0) (one : α 1)
    (xs ys : List ℕ) (hx : legal α xs) (hy : legal α ys) :
    (∀ q, valid α q → act xs q = act ys q) ↔
    ∀ pre post expected, legal α pre → pre.length ≤ 4 → legal α post → post.length ≤ 3 →
      consume expected (pre ++ xs ++ post) = consume expected (pre ++ ys ++ post) := by
  constructor
  · intro h pre post crc hp _ _ _
    simp only [consume_eq, append, thenDo, h _ (valid_exit hp .idle trivial)]
  · intro h q hq
    apply observable zero one _ _ (valid_exit hx q hq) (valid_exit hy q hq)
    intro post ht lt
    have hp : legal α (reach q) := by
      cases q <;> simp [valid, reach, legal] at * <;> assumption
    have lp : (reach q).length ≤ 4 := by cases q <;> simp [reach]
    have t := check_separates (observe (act (reach q ++ xs ++ post) .idle))
      (observe (act (reach q ++ ys ++ post) .idle))
      (fun crc => by simpa only [consume_eq] using h (reach q) post crc hp lp ht lt)
    simp only [append, thenDo, reaches, observe] at t
    simp only [observe, applyTo]
    split_ifs at t ⊢ <;> simp_all

theorem coarsest (xs ys : List ℕ) :
    act xs = act ys ↔ ∀ pre post expected,
      consume expected (pre ++ xs ++ post) = consume expected (pre ++ ys ++ post) := by
  constructor
  · intro h pre post crc
    simp only [consume_eq, append, h]
  · intro h
    funext q
    have t := coarsestFor (α := fun _ => True) trivial trivial xs ys
      (fun _ _ => trivial) (fun _ _ => trivial)
    exact t.mpr (fun a b r _ _ _ _ => h a b r) q (by cases q <;> trivial)

theorem bytes_coarsest (xs ys : List ℕ)
    (hx : legal (· < 256) xs) (hy : legal (· < 256) ys) :
    (∀ q, valid (· < 256) q → act xs q = act ys q) ↔
    ∀ pre post expected, legal (· < 256) pre → pre.length ≤ 4 →
      legal (· < 256) post → post.length ≤ 3 →
      consume expected (pre ++ xs ++ post) = consume expected (pre ++ ys ++ post) :=
  coarsestFor (by decide) (by decide) _ _ hx hy

-- B7's fixed-length collision also agrees on the fresh exit. That still
-- fails when a count is pending. Crossing a cut is not a block reset.
def left := [0,0,0,0,0,0,0,0,0,1]
def right := [0,0,0,0,1,0,0,0,0,0]

theorem fresh_insufficient :
    left.length = right.length ∧ act left .idle = act right .idle ∧
    observe (act left (.count 1)) ≠ observe (act right (.count 1)) := by decide

theorem order_matters : thenDo (act [1]) (act [2]) ≠ thenDo (act [2]) (act [1]) := by
  intro h
  have t := congrFun h .idle
  exact absurd t (by decide)

-- Full segments and segments subject to arbitrary later clipping have
-- different observers. Every next byte is recoverable from consecutive
-- prefix effects, including a count of zero (which clears pending).
private theorem nonempty_byte (q : Phase) (c : ℕ) : byte c q ≠ empty q := by
  cases q <;> simp [byte, empty]

private theorem injective_byte (q : Phase) (c d : ℕ) (h : byte c q = byte d q) : c = d := by
  have t := congrArg Effect.out h
  cases q <;> simpa [byte] using t

theorem prefix_rigid (xs ys : List ℕ) (q : Phase)
    (h : ∀ n, act (xs.take n) q = act (ys.take n) q) : xs = ys := by
  induction xs generalizing ys q with
  | nil =>
    cases ys with
    | nil => rfl
    | cons y ys => exact absurd (by simpa [act] using (h 1).symm) (nonempty_byte q y)
  | cons x xs ih =>
    cases ys with
    | nil => exact absurd (by simpa [act] using h 1) (nonempty_byte q x)
    | cons y ys =>
      have head := injective_byte q x y (by simpa [act] using h 1)
      subst y
      congr 1
      apply ih ys (byte x q).exit
      intro n
      have u := h (n+1)
      simp only [List.take_succ_cons, act, thenDo, Effect.mk.injEq,
        List.append_cancel_left_eq] at u
      exact (congrArg₂ Effect.mk u.1 u.2)

theorem clipped_bytes (xs ys : List ℕ)
    (hx : legal (· < 256) xs) (hy : legal (· < 256) ys) :
    xs = ys ↔ ∀ n pre post expected, legal (· < 256) pre → pre.length ≤ 4 →
      legal (· < 256) post → post.length ≤ 3 →
      consume expected (pre ++ xs.take n ++ post) =
      consume expected (pre ++ ys.take n ++ post) := by
  constructor
  · rintro rfl
    intros
    rfl
  · intro h
    apply prefix_rigid xs ys .idle
    intro n
    exact (bytes_coarsest (xs.take n) (ys.take n)
      (fun x hx' => hx x (List.mem_of_mem_take hx'))
      (fun y hy' => hy y (List.mem_of_mem_take hy'))).mpr (h n) .idle trivial

end Decoder.Lane
