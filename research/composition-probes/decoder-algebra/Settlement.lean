import Laws

/- An exact right-context observer for settlement. The incoming CRC and
already placed bytes are parameters. Forget stale last when streak = 0. -/
namespace Decoder.Lane

inductive Phase where
  | idle | one (c : ℕ) | two (c : ℕ) | three (c : ℕ) | count (c : ℕ)
  deriving DecidableEq, Repr

structure Effect where
  out : List ℕ
  exit : Phase
  deriving DecidableEq, Repr

abbrev Transfer := Phase → Effect

def byte (c : ℕ) : Transfer
  | .idle => ⟨[c], .one c⟩
  | .one d => ⟨[c], if c = d then .two c else .one c⟩
  | .two d => ⟨[c], if c = d then .three c else .one c⟩
  | .three d => ⟨[c], if c = d then .count c else .one c⟩
  | .count d => ⟨List.replicate c d, .idle⟩

def empty : Transfer := fun q => ⟨[], q⟩
def thenDo (a b : Transfer) : Transfer := fun q =>
  let l := a q
  let r := b l.exit
  ⟨l.out ++ r.out, r.exit⟩

theorem assoc (a b c : Transfer) :
    thenDo (thenDo a b) c = thenDo a (thenDo b c) := by
  funext q
  simp [thenDo, List.append_assoc]

@[simp] theorem unit_left (a : Transfer) : thenDo empty a = a := by
  funext q
  simp [thenDo, empty]

@[simp] theorem unit_right (a : Transfer) : thenDo a empty = a := by
  funext q
  simp [thenDo, empty]

def act : List ℕ → Transfer
  | [] => empty
  | c :: xs => thenDo (byte c) (act xs)

theorem append (xs ys : List ℕ) :
    act (xs ++ ys) = thenDo (act xs) (act ys) := by
  induction xs with
  | nil => simp [act]
  | cons c xs ih => simp only [List.cons_append, act, ih, assoc]

def phase (s : Sink) : Phase :=
  match s.streak with
  | 0 => .idle
  | 1 => .one s.last
  | 2 => .two s.last
  | 3 => .three s.last
  | _ => .count s.last

def project (s : Sink) : Effect := ⟨s.bytes, phase s⟩
def applyTo (u : Transfer) (e : Effect) : Effect :=
  let a := u e.exit
  ⟨e.out ++ a.out, a.exit⟩

theorem one_step (s : Sink) (c : ℕ) (h : s.streak ≤ 4) :
    (settle s c).streak ≤ 4 ∧
    project (settle s c) = applyTo (byte c) (project s) ∧
    (settle s c).crc = (byte c (phase s)).out.foldl crcByte s.crc := by
  rcases s with ⟨l,i,xs,r⟩
  change i ≤ 4 at h
  have : i = 0 ∨ i = 1 ∨ i = 2 ∨ i = 3 ∨ i = 4 := by omega
  rcases this with rfl | rfl | rfl | rfl | rfl <;> by_cases he : c = l <;>
    simp [settle, project, phase, emit, byte, applyTo, he]

theorem implements (s : Sink) (xs : List ℕ) (h : s.streak ≤ 4) :
    (xs.foldl settle s).streak ≤ 4 ∧
    project (xs.foldl settle s) = applyTo (act xs) (project s) ∧
    (xs.foldl settle s).crc = (act xs (phase s)).out.foldl crcByte s.crc := by
  induction xs generalizing s with
  | nil => simp [act, empty, applyTo, h]
  | cons c xs ih =>
    obtain ⟨hc,hp,hr⟩ := one_step s c h
    obtain ⟨ht,hx,hy⟩ := ih _ hc
    have ph : phase (settle s c) = (byte c (phase s)).exit := congrArg Effect.exit hp
    refine ⟨ht, ?_, ?_⟩
    · rw [List.foldl_cons, hx, hp]
      simp only [act, applyTo, thenDo, List.append_assoc]
    · rw [List.foldl_cons, hy, ph, hr]
      simp only [act, thenDo, List.foldl_append]

def pending : Phase → Bool
  | .count _ => true
  | _ => false

def observe (e : Effect) : Option (List ℕ) :=
  if pending e.exit then none else some e.out

def check (expected : UInt32) : Option (List ℕ) → Result
  | none => .error .unfinished
  | some xs =>
    let crc := ~~~(xs.foldl crcByte 0xffffffff)
    if crc = expected then .ok (xs, crc) else .error .crc

theorem consume_eq (xs : List ℕ) (expected : UInt32) :
    consume expected xs = check expected (observe (act xs .idle)) := by
  have ⟨hs,hp,hr⟩ := implements {} xs (by decide)
  let s := xs.foldl settle ({} : Sink)
  have ho : observe (project s) = observe (act xs .idle) := by
    change observe (project (xs.foldl settle {})) = _
    rw [hp]
    rfl
  have he : s.crc = s.bytes.foldl crcByte 0xffffffff := by
    have hb : s.bytes = (act xs .idle).out := congrArg Effect.out hp
    rw [hb]
    exact hr
  rw [← ho]
  change finish expected s = _
  have hi : pending (phase s) = true ↔ s.streak = 4 := by
    change s.streak ≤ 4 at hs
    have : s.streak = 0 ∨ s.streak = 1 ∨ s.streak = 2 ∨ s.streak = 3 ∨ s.streak = 4 := by omega
    rcases this with h | h | h | h | h <;> simp [phase, h, pending]
  simp only [finish, observe, project, hi, he]
  split <;> rfl

-- Uncomplemented BZip2 register. The transport for a known tail needs
-- its decoded length and the CRC contribution from zero, both derived.
def bit (s : UInt32) :=
  if s &&& 0x80000000 == 0 then s <<< 1 else (s <<< 1) ^^^ 0x04c11db7

theorem bit_linear (a b : UInt32) : bit (a ^^^ b) = bit a ^^^ bit b := by
  have test (s : UInt32) :
      s &&& 0x80000000 = 0 ↔ s.toBitVec.getLsbD 31 = false := by
    rw [← UInt32.toBitVec_inj, UInt32.toBitVec_and]
    change (s.toBitVec &&& BitVec.twoPow 32 31 = 0#32) ↔ _
    rw [BitVec.and_twoPow]
    cases s.toBitVec.getLsbD 31 <;> decide
  have shift : (a ^^^ b) <<< 1 = (a <<< 1) ^^^ (b <<< 1) := by
    rw [← UInt32.toBitVec_inj]
    exact BitVec.shiftLeft_xor_distrib a.toBitVec b.toBitVec 1
  simp only [bit, beq_iff_eq, test, UInt32.toBitVec_xor, BitVec.getLsbD_xor, shift]
  cases a.toBitVec.getLsbD 31 <;> cases b.toBitVec.getLsbD 31 <;> simp
  · ac_rfl
  · ac_rfl
  · have cancel (x y z : UInt32) : (x ^^^ z) ^^^ (y ^^^ z) = x ^^^ y := by
      calc
        _ = (x ^^^ y) ^^^ (z ^^^ z) := by ac_rfl
        _ = _ := by simp
    rw [cancel]

theorem bits_linear (n : ℕ) (a b : UInt32) :
    bit^[n] (a ^^^ b) = bit^[n] a ^^^ bit^[n] b := by
  induction n with
  | zero => rfl
  | succ n ih => simp only [Function.iterate_succ_apply', ih, bit_linear]

theorem crc_affine (xs : List ℕ) (a b : UInt32) :
    xs.foldl crcByte (a ^^^ b) =
    (crcByte · 0)^[xs.length] a ^^^ xs.foldl crcByte b := by
  induction xs generalizing a b with
  | nil => rfl
  | cons c xs ih =>
    have step : crcByte (a ^^^ b) c = crcByte a 0 ^^^ crcByte b c := by
      change bit^[8] ((a ^^^ b) ^^^ (c.toUInt32 <<< 24)) =
        bit^[8] (a ^^^ (Nat.toUInt32 0 <<< 24)) ^^^ bit^[8] (b ^^^ (c.toUInt32 <<< 24))
      rw [← bits_linear]
      congr 1
      rw [show (Nat.toUInt32 0 <<< 24) = 0 from rfl, UInt32.xor_zero, UInt32.xor_assoc]
    simp only [List.foldl_cons, step, ih, List.length_cons, Function.iterate_succ_apply]

theorem shift_crc (xs : List ℕ) (s : UInt32) :
    xs.foldl crcByte s = (crcByte · 0)^[xs.length] s ^^^ xs.foldl crcByte 0 := by
  simpa using crc_affine xs s 0

end Decoder.Lane
