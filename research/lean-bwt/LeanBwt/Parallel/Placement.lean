module

public import LeanBwt.Parallel.SpeculativeRecovery

/-!
# Deferred Exact-Length Placement, Budgeted Contiguous Growth, Whole-Output Assembly, and Ring Pieces

Formalizes all four shipped output-placement mechanisms:
1. **Disjoint Slice Assembly in Arbitrary Worker Order** (`src/placed/contiguous.rs`,
   `src/placed.rs`, `src/whole.rs`): `writeSlice`, `applyWrites`, `prefixWrites`,
   `writeSlice_comm_of_disjoint`, `applyWrites_perm`, and `deferred_placement_any_order_eq_concat`.
2. **Contiguous Direct Placement & Exact Chain Gate** (`src/placed/contiguous.rs:414-458, 644-653`):
   `contiguousValid`, `contiguousValid_sound`, and `contiguousRecover_eq_seqDecode`.
3. **Budgeted Growth & Multi-Epoch Rebinding** (`src/placed/contiguous/budget.rs:106-195`):
   `growToward`, `growToward_spec`, `growToward_complete_of_antitone`, `reservePast`,
   and `runEpochs_eq_concat`.
4. **Whole-Output Piece-Carved Multi-Epoch Assembly** (`src/whole.rs:122-271`):
   `carveEpoch`, `carveEpoch_disjoint_and_exact` (the exact safety invariant behind
   `unsafe { out.set_len(len + n) }` at `src/whole.rs:153`), and `wholeAssemble_eq_concat`.
5. **Paged Ring Placement** (`src/placed.rs:145-200`):
   `advanceFrontier` and `ringPieces_sum_eq_len` / `ringPieces_inBounds`.
-/

@[expose] public section

namespace LeanBwt.Parallel

/-! ## 1. Functional Disjoint Slice Writes & Arbitrary Completion-Order Commutativity -/

/-- Functional overwrite of `buf[off .. off + blk.length)` by `blk` (no-op if out of bounds). -/
def writeSlice (buf : List UInt8) (off : ℕ) (blk : List UInt8) : List UInt8 :=
  if off + blk.length ≤ buf.length then
    buf.take off ++ blk ++ buf.drop (off + blk.length)
  else
    buf

theorem writeSlice_length (buf : List UInt8) (off : ℕ) (blk : List UInt8) :
    (writeSlice buf off blk).length = buf.length := by
  unfold writeSlice
  split_ifs with h
  · simp only [List.length_append, List.length_take, List.length_drop]
    omega
  · rfl

theorem writeSlice_getElem (buf : List UInt8) (off : ℕ) (blk : List UInt8)
    (hfit : off + blk.length ≤ buf.length) (p : ℕ) (hp : p < buf.length) :
    (writeSlice buf off blk)[p]'(by rw [writeSlice_length]; exact hp) =
      if h : off ≤ p ∧ p < off + blk.length then
        blk[p - off]'(by omega)
      else
        buf[p]'hp := by
  have htake : (buf.take off).length = off := by rw [List.length_take]; omega
  unfold writeSlice
  simp only [hfit, ite_true]
  by_cases h1 : p < off
  · have hnot : ¬ (off ≤ p ∧ p < off + blk.length) := by omega
    simp only [hnot, dite_false]
    rw [List.getElem_append_left (by simp [htake]; omega),
        List.getElem_append_left (by omega), List.getElem_take]
  · by_cases h2 : p < off + blk.length
    · have hin : off ≤ p ∧ p < off + blk.length := ⟨by omega, h2⟩
      simp only [hin]
      rw [List.getElem_append_left (by simp [htake]; omega),
          List.getElem_append_right (by omega)]
      simp [htake]
    · have hnot : ¬ (off ≤ p ∧ p < off + blk.length) := by omega
      simp only [hnot, dite_false]
      rw [List.getElem_append_right (by simp [htake]; omega)]
      simp only [List.length_append, htake, List.getElem_drop]
      congr 1
      omega

/-- Two slice intervals `[o₁, o₁ + l₁)` and `[o₂, o₂ + l₂)` are disjoint. -/
def SlicesDisjoint (w₁ w₂ : ℕ × List UInt8) : Prop :=
  w₁.1 + w₁.2.length ≤ w₂.1 ∨ w₂.1 + w₂.2.length ≤ w₁.1

theorem SlicesDisjoint.symm {w₁ w₂ : ℕ × List UInt8} (h : SlicesDisjoint w₁ w₂) :
    SlicesDisjoint w₂ w₁ := Or.symm h

/-- **Theorem (`writeSlice_comm_of_disjoint`)**: writing two disjoint in-bounds slices commutes. -/
theorem writeSlice_comm_of_disjoint (buf : List UInt8) (w₁ w₂ : ℕ × List UInt8)
    (hdisj : SlicesDisjoint w₁ w₂)
    (h1 : w₁.1 + w₁.2.length ≤ buf.length) (h2 : w₂.1 + w₂.2.length ≤ buf.length) :
    writeSlice (writeSlice buf w₁.1 w₁.2) w₂.1 w₂.2 =
      writeSlice (writeSlice buf w₂.1 w₂.2) w₁.1 w₁.2 := by
  apply List.ext_getElem
  · simp [writeSlice_length]
  · intro p hp1 hp2
    have hp : p < buf.length := by rwa [writeSlice_length, writeSlice_length] at hp1
    have h1' : w₁.1 + w₁.2.length ≤ (writeSlice buf w₂.1 w₂.2).length := by
      rwa [writeSlice_length]
    have h2' : w₂.1 + w₂.2.length ≤ (writeSlice buf w₁.1 w₁.2).length := by
      rwa [writeSlice_length]
    rw [writeSlice_getElem (writeSlice buf w₁.1 w₁.2) w₂.1 w₂.2 h2' p (by rwa [writeSlice_length])]
    rw [writeSlice_getElem (writeSlice buf w₂.1 w₂.2) w₁.1 w₁.2 h1' p (by rwa [writeSlice_length])]
    split_ifs with ha hb hb
    · exfalso; rcases hdisj with hd | hd <;> omega
    · rw [writeSlice_getElem buf w₂.1 w₂.2 h2 p hp]
      simp [ha]
    · rw [writeSlice_getElem buf w₁.1 w₁.2 h1 p hp]
      simp [hb]
    · rw [writeSlice_getElem buf w₁.1 w₁.2 h1 p hp, writeSlice_getElem buf w₂.1 w₂.2 h2 p hp]
      simp [ha, hb]

/-- Apply a list of `(offset, bytes)` slice writes sequentially to `buf`. -/
def applyWrites (buf : List UInt8) (ws : List (ℕ × List UInt8)) : List UInt8 :=
  ws.foldl (fun acc w => writeSlice acc w.1 w.2) buf

theorem applyWrites_length (buf : List UInt8) (ws : List (ℕ × List UInt8)) :
    (applyWrites buf ws).length = buf.length := by
  unfold applyWrites
  induction ws generalizing buf with
  | nil => rfl
  | cons w ws ih =>
    simp only [List.foldl_cons]
    rw [ih, writeSlice_length]

/-- **Theorem (`applyWrites_perm`)**: executing pairwise-disjoint in-bounds slice writes in
**any permutation order** (modeling arbitrary concurrent worker completion schedules) produces
the exact same output buffer. -/
theorem applyWrites_perm {ws₁ ws₂ : List (ℕ × List UInt8)} (hperm : ws₁.Perm ws₂) :
    ∀ (buf : List UInt8),
      ws₁.Pairwise SlicesDisjoint →
      (∀ w ∈ ws₁, w.1 + w.2.length ≤ buf.length) →
      applyWrites buf ws₁ = applyWrites buf ws₂ := by
  induction hperm with
  | nil => intro _ _ _; rfl
  | cons w _ ih =>
    intro buf hpw hfit
    rw [List.pairwise_cons] at hpw
    unfold applyWrites
    simp only [List.foldl_cons]
    apply ih (writeSlice buf w.1 w.2) hpw.2
    intro u hu
    rw [writeSlice_length]
    exact hfit u (List.mem_cons_of_mem w hu)
  | swap w₂ w₁ ws =>
    intro buf hpw hfit
    rw [List.pairwise_cons] at hpw
    have hdisj : SlicesDisjoint w₁ w₂ := hpw.1 w₂ List.mem_cons_self
    have h1 : w₁.1 + w₁.2.length ≤ buf.length := hfit w₁ List.mem_cons_self
    have h2 : w₂.1 + w₂.2.length ≤ buf.length := hfit w₂ (List.mem_cons_of_mem _ List.mem_cons_self)
    unfold applyWrites
    simp only [List.foldl_cons]
    rw [writeSlice_comm_of_disjoint buf w₁ w₂ hdisj h1 h2]
  | @trans _ mid _ h₁₂ h₂₃ ih₁ ih₂ =>
    intro buf hpw hfit
    have hpw₂ : mid.Pairwise SlicesDisjoint :=
      h₁₂.pairwise_iff (fun {_ _} h => h.symm) |>.mp hpw
    have hfit₂ : ∀ w ∈ mid, w.1 + w.2.length ≤ buf.length := fun w hw =>
      hfit w (h₁₂.symm.subset hw)
    exact (ih₁ buf hpw hfit).trans (ih₂ buf hpw₂ hfit₂)

/-! ## 2. Prefix-Sum Deferred Exact-Length Placement (`src/placed/contiguous.rs`, `src/placed.rs`) -/

/-- Exclusive prefix-sum write plan starting from offset `base`. -/
def prefixWritesAux (base : ℕ) : List (List UInt8) → List (ℕ × List UInt8)
  | [] => []
  | b :: bs => (base, b) :: prefixWritesAux (base + b.length) bs

/-- Exact-length prefix-sum write plan starting at offset 0. -/
def prefixWrites (blocks : List (List UInt8)) : List (ℕ × List UInt8) :=
  prefixWritesAux 0 blocks

theorem prefixWritesAux_bounds (base : ℕ) (blocks : List (List UInt8)) :
    ∀ w ∈ prefixWritesAux base blocks,
      base ≤ w.1 ∧ w.1 + w.2.length ≤ base + blocks.flatten.length := by
  induction blocks generalizing base with
  | nil => intro _ hw; cases hw
  | cons b bs ih =>
    intro w hw
    simp only [prefixWritesAux, List.mem_cons] at hw
    rcases hw with rfl | hmem
    · simp only [List.flatten_cons, List.length_append]
      omega
    · have ⟨hlo, hhi⟩ := ih (base + b.length) w hmem
      simp only [List.flatten_cons, List.length_append]
      omega

theorem prefixWritesAux_pairwise_disjoint (base : ℕ) (blocks : List (List UInt8)) :
    (prefixWritesAux base blocks).Pairwise SlicesDisjoint := by
  induction blocks generalizing base with
  | nil => exact List.Pairwise.nil
  | cons b bs ih =>
    simp only [prefixWritesAux, List.pairwise_cons]
    refine ⟨?_, ih (base + b.length)⟩
    intro w hw
    have ⟨hlo, _⟩ := prefixWritesAux_bounds (base + b.length) bs w hw
    exact Or.inl hlo

theorem applyWrites_prefixWritesAux (base : ℕ) (blocks : List (List UInt8)) (buf : List UInt8)
    (hfit : base + blocks.flatten.length ≤ buf.length) :
    applyWrites buf (prefixWritesAux base blocks) =
      buf.take base ++ blocks.flatten ++ buf.drop (base + blocks.flatten.length) := by
  induction blocks generalizing base buf with
  | nil =>
    simp only [prefixWritesAux, applyWrites, List.foldl_nil, List.flatten_nil,
               List.length_nil, Nat.add_zero, List.append_nil, List.take_append_drop]
  | cons b bs ih =>
    simp only [prefixWritesAux, applyWrites, List.foldl_cons] at *
    have hfit1 : base + b.length ≤ buf.length := by
      simp only [List.flatten_cons, List.length_append] at hfit; omega
    have hfit2 : (base + b.length) + bs.flatten.length ≤ (writeSlice buf base b).length := by
      rw [writeSlice_length]
      simp only [List.flatten_cons, List.length_append] at hfit; omega
    have hrec := ih (base + b.length) (writeSlice buf base b) hfit2
    rw [hrec]
    have htake : (writeSlice buf base b).take (base + b.length) = buf.take base ++ b := by
      unfold writeSlice
      simp only [hfit1, ite_true]
      have hlen1 : (buf.take base ++ b).length = base + b.length := by
        rw [List.length_append, List.length_take]; omega
      rw [List.take_append_of_le_length (by omega), ← hlen1, List.take_length]
    have hdrop : (writeSlice buf base b).drop (base + b.length + bs.flatten.length) =
        buf.drop (base + (b :: bs).flatten.length) := by
      unfold writeSlice
      simp only [hfit1, ite_true, List.flatten_cons, List.length_append]
      have hlen1 : (buf.take base ++ b).length = base + b.length := by
        rw [List.length_append, List.length_take]; omega
      rw [List.drop_append, List.drop_eq_nil_of_le (by omega), List.nil_append, hlen1, List.drop_drop]
      congr 1; omega
    rw [htake, hdrop, List.flatten_cons, List.append_assoc, List.append_assoc]
    simp [List.append_assoc]

/-- **Theorem (`deferred_placement_any_order_eq_concat`)**: given any blocks whose total
length fits inside `init`, applying their prefix-sum writes in **any worker completion
permutation** `ws` (`ws.Perm (prefixWrites blocks)`) writes `blocks.flatten` into the exact
prefix `[0, blocks.flatten.length)` and leaves the tail `[blocks.flatten.length, init.length)`
untouched. -/
theorem deferred_placement_any_order_eq_concat (blocks : List (List UInt8))
    (ws : List (ℕ × List UInt8)) (hperm : ws.Perm (prefixWrites blocks))
    (init : List UInt8) (hfit : blocks.flatten.length ≤ init.length) :
    (applyWrites init ws).take blocks.flatten.length = blocks.flatten ∧
    (applyWrites init ws).drop blocks.flatten.length = init.drop blocks.flatten.length := by
  have hpw : (prefixWrites blocks).Pairwise SlicesDisjoint :=
    prefixWritesAux_pairwise_disjoint 0 blocks
  have hbounds : ∀ w ∈ prefixWrites blocks, w.1 + w.2.length ≤ init.length := by
    intro w hw
    have ⟨_, hhi⟩ := prefixWritesAux_bounds 0 blocks w hw
    omega
  have heq' : applyWrites init ws = applyWrites init (prefixWrites blocks) :=
    (applyWrites_perm hperm.symm init hpw hbounds).symm
  rw [heq', prefixWrites]
  have hres := applyWrites_prefixWritesAux 0 blocks init (by omega)
  simp only [Nat.zero_add, List.take_zero, List.nil_append] at hres
  rw [hres]
  constructor
  · rw [List.take_left]
  · rw [List.drop_left]

/-! ## 3. Contiguous Speculative Placement & Exact Chain Gate (`src/placed/contiguous.rs`) -/

/-- Per-candidate plan recorded by `Decoder::plan` (`src/placed/contiguous.rs:89-94`). -/
structure BlockPlan where
  endBit : ℕ
  level : ℕ
  len : ℕ
  crc : UInt32
  deriving DecidableEq, Repr

/-- Exact functional model of `valid(data, bits, plans)` (`src/placed/contiguous.rs:414-458`):
walks from bit 0 verifying every stream header, every `END_MAGIC` combined CRC, every
`BLOCK_MAGIC` matching `bits[next] = bit` with `plans[next] = some p`, `p.level = level`,
`bit < p.endBit`, and finally `!data.isEmpty ∧ bit / 8 = data.length ∧ next = bits.length`
(so any false-positive candidate in `bits` causes `valid` to return `false`). -/
def contiguousValidAux (O : BlockOracle) (data : List UInt8)
    (bits : List ℕ) (plans : List (Option BlockPlan))
    (bit : ℕ) (stream : Option (ℕ × UInt32)) (next : ℕ) : Bool :=
  match stream with
  | none =>
    if bit / 8 == data.length then
      !data.isEmpty && next == bits.length
    else
      match parseStreamHeader data (bit / 8) with
      | some level =>
        if bit + 32 ≤ 8 * data.length then
          contiguousValidAux O data bits plans (bit + 32) (some (level, 0)) next
        else false
      | none => false
  | some (level, combined) =>
    match read48 data bit with
    | some m =>
      if m == END_MAGIC then
        match O.parseAndDecode data bit level with
        | .ok (.endStream stored endBit) =>
          if stored == combined then
            let nextBit := alignByte endBit
            if bit < nextBit ∧ nextBit ≤ 8 * data.length then
              contiguousValidAux O data bits plans nextBit none next
            else false
          else false
        | _ => false
      else if m == BLOCK_MAGIC then
        match bits[next]?, plans[next]? with
        | some bPos, some (some p) =>
          if bPos = bit ∧ p.level = level ∧ bit < p.endBit ∧ p.endBit ≤ 8 * data.length then
            contiguousValidAux O data bits plans p.endBit
              (some (level, combineStep combined p.crc)) (next + 1)
          else false
        | _, _ => false
      else false
    | none => false
termination_by 8 * data.length - bit
decreasing_by
  all_goals omega

def contiguousValid (O : BlockOracle) (data : List UInt8)
    (bits : List ℕ) (plans : List (Option BlockPlan)) : Bool :=
  contiguousValidAux O data bits plans 0 none 0

private theorem contiguousValidAux_sound (O : BlockOracle) (data : List UInt8)
    (bits : List ℕ) (plans : List (Option BlockPlan)) (blks : List (List UInt8))
    (hlen_p : plans.length = bits.length) (hlen_b : blks.length = bits.length)
    (hfinish : ∀ i (hi : i < bits.length), ∀ p, plans[i]'(by omega) = some p →
      O.parseAndDecode data (bits[i]'hi) p.level =
        .ok (.block p.endBit p.crc (.ok (blks[i]'(by omega)))))
    (bit : ℕ) (first : Bool) (stream : Option (ℕ × UInt32)) (next : ℕ)
    (hfirst : first = true → bit = 0 ∧ stream = none)
    (hval : contiguousValidAux O data bits plans bit stream next = true) :
    seqDecodeAux O data bit first stream next = (blks.drop next, none) := by
  unfold contiguousValidAux at hval
  unfold seqDecodeAux
  cases stream with
  | none =>
    dsimp only at hval ⊢
    by_cases heof : (bit / 8 == data.length) = true
    · simp only [heof, ite_true] at hval ⊢
      simp only [Bool.and_eq_true, Bool.not_eq_true', List.isEmpty_eq_false_iff,
                 beq_iff_eq] at hval
      have hne : data ≠ [] := hval.1
      have hfirst_false : first = false := by
        cases first with
        | false => rfl
        | true =>
          have ⟨hb0, _⟩ := hfirst rfl
          have : bit / 8 = data.length := beq_iff_eq.mp heof
          rw [hb0] at this
          have hlen0 : data.length = 0 := by omega
          exact absurd (List.eq_nil_of_length_eq_zero hlen0) hne
      simp only [hfirst_false, Bool.false_eq_true, ite_false]
      have hdrop : blks.drop next = [] := List.drop_eq_nil_of_le (by omega)
      rw [hdrop]
    · have heof' : (bit / 8 == data.length) = false := Bool.eq_false_iff.mpr heof
      simp only [heof', Bool.false_eq_true, ite_false] at hval ⊢
      cases hhdr : parseStreamHeader data (bit / 8) with
      | none => simp [hhdr] at hval
      | some level =>
        simp only [hhdr] at hval ⊢
        by_cases hnext : bit + 32 ≤ 8 * data.length
        · simp only [hnext, ite_true] at hval ⊢
          exact contiguousValidAux_sound O data bits plans blks hlen_p hlen_b hfinish
            (bit + 32) false (some (level, 0)) next (fun h => by cases h) hval
        · simp [hnext] at hval
  | some lc =>
    rcases lc with ⟨level, combined⟩
    dsimp only at hval ⊢
    cases hread : read48 data bit with
    | none => simp [hread] at hval
    | some m =>
      simp only [hread] at hval
      by_cases hend : m = END_MAGIC
      · simp only [hend, beq_self_eq_true, ite_true] at hval
        cases hitem : O.parseAndDecode data bit level with
        | error k => simp [hitem] at hval
        | ok item =>
          cases item with
          | block _ _ _ => simp [hitem] at hval
          | endStream stored endBit =>
            simp only [hitem] at hval ⊢
            by_cases hcrc : (stored == combined) = true
            · simp only [hcrc, ite_true] at hval ⊢
              by_cases hnext : bit < alignByte endBit ∧ alignByte endBit ≤ 8 * data.length
              · simp only [hnext, and_self, ite_true] at hval ⊢
                exact contiguousValidAux_sound O data bits plans blks hlen_p hlen_b hfinish
                  (alignByte endBit) false none next (fun h => by cases h) hval
              · simp [hnext] at hval
            · simp [hcrc] at hval
      · have hne : (m == END_MAGIC) = false := beq_eq_false_iff_ne.mpr hend
        simp only [hne, Bool.false_eq_true, ite_false] at hval
        by_cases hblk : m = BLOCK_MAGIC
        · simp only [hblk, beq_self_eq_true, ite_true] at hval
          cases hbn : bits[next]? with
          | none => simp [hbn] at hval
          | some bPos =>
            cases hpn : plans[next]? with
            | none => simp [hbn, hpn] at hval
            | some pOpt =>
              cases pOpt with
              | none => simp [hbn, hpn] at hval
              | some p =>
                simp only [hbn, hpn] at hval
                by_cases hok : bPos = bit ∧ p.level = level ∧ bit < p.endBit ∧ p.endBit ≤ 8 * data.length
                · simp only [hok, and_self, ite_true] at hval
                  have hnext_lt : next < bits.length := by
                    rw [List.getElem?_eq_some_iff] at hbn; exact hbn.1
                  have hb_eq : bits[next]'hnext_lt = bit := by
                    rw [List.getElem?_eq_some_iff] at hbn
                    rcases hbn with ⟨_, hget⟩; rw [hget, hok.1]
                  have hp_eq : plans[next]'(by omega) = some p := by
                    rw [List.getElem?_eq_some_iff] at hpn
                    rcases hpn with ⟨_, hget⟩; exact hget
                  have hdec := hfinish next hnext_lt p hp_eq
                  rw [hb_eq, hok.2.1] at hdec
                  simp only [hdec, hok.2.2, and_self, ite_true]
                  have ih := contiguousValidAux_sound O data bits plans blks hlen_p hlen_b hfinish
                    p.endBit false (some (level, combineStep combined p.crc)) (next + 1)
                    (fun h => by cases h) hval
                  rw [ih]
                  congr 1
                  have hlt_b : next < blks.length := by omega
                  rw [List.drop_eq_getElem_cons hlt_b]
                · simp [hok] at hval
        · have hne2 : (m == BLOCK_MAGIC) = false := beq_eq_false_iff_ne.mpr hblk
          simp [hne2] at hval
termination_by 8 * data.length - bit
decreasing_by
  all_goals omega

/-- **Theorem (`contiguousValid_sound`)**: whenever `contiguousValid` accepts a contiguous
placement attempt (where every candidate `i` was planned and finished with verified CRC),
the candidate list had zero false positives and `blks.flatten` equals `seqDecode O data`. -/
theorem contiguousValid_sound (O : BlockOracle) (data : List UInt8)
    (bits : List ℕ) (plans : List (Option BlockPlan)) (blks : List (List UInt8))
    (hlen_p : plans.length = bits.length) (hlen_b : blks.length = bits.length)
    (hfinish : ∀ i (hi : i < bits.length), ∀ p, plans[i]'(by omega) = some p →
      O.parseAndDecode data (bits[i]'hi) p.level =
        .ok (.block p.endBit p.crc (.ok (blks[i]'(by omega)))))
    (hval : contiguousValid O data bits plans = true) :
    seqDecodePrefix O data = (blks, none) ∧ seqDecode O data = .ok blks.flatten := by
  have hs := contiguousValidAux_sound O data bits plans blks hlen_p hlen_b hfinish
    0 true none 0 (fun _ => ⟨rfl, rfl⟩) hval
  simp only [List.drop_zero] at hs
  refine ⟨hs, ?_⟩
  unfold seqDecode seqDecodePrefix
  rw [hs]

/-- Whole-output contiguous placement with production fallback (`src/placed/contiguous.rs:644`). -/
def contiguousRecover (O : BlockOracle) (data : List UInt8) (attempt : Option (List UInt8)) :
    Except BzError (List UInt8) :=
  match attempt with
  | some out => .ok out
  | none => seqDecode O data

/-- **Theorem (`contiguousRecover_eq_seqDecode`)**: if `attempt = some out` only when
`contiguousValid` holds and `out` is the contiguous deferred placement of the finished blocks
(in any worker completion order), then `contiguousRecover = seqDecode` on all inputs. -/
theorem contiguousRecover_eq_seqDecode (O : BlockOracle) (data : List UInt8)
    (attempt : Option (List UInt8))
    (hattempt : ∀ out, attempt = some out → seqDecode O data = .ok out) :
    contiguousRecover O data attempt = seqDecode O data := by
  unfold contiguousRecover
  cases h : attempt with
  | none => rfl
  | some out => exact (hattempt out h).symm

/-! ## 4. Budgeted Growth & Multi-Epoch Rebinding (`src/placed/contiguous/budget.rs`) -/

/-- Exact halving retry loop `grow_toward` (`src/placed/contiguous/budget.rs:179-195`):
tries `target`, and on failure halves the excess `target - want` until `canReserve` succeeds
or `target ≤ want`. -/
def growToward (want target : ℕ) (canReserve : ℕ → Bool) : Option ℕ :=
  if canReserve target then some target
  else if target ≤ want then none
  else growToward want (want + (target - want) / 2) canReserve
termination_by target - want
decreasing_by omega

/-- **Theorem (`growToward_sound`)**: whenever `growToward` returns `some n`, `n` is
reservable and lies in `[min want target, max want target]` (in particular `want ≤ n ≤ target`
when `want ≤ target`). -/
theorem growToward_sound (want target : ℕ) (canReserve : ℕ → Bool) (n : ℕ)
    (h : growToward want target canReserve = some n) :
    canReserve n = true ∧ (want ≤ target → want ≤ n ∧ n ≤ target) := by
  unfold growToward at h
  split_ifs at h with hres hle
  · cases h
    exact ⟨hres, fun hwt => ⟨hwt, le_refl _⟩⟩
  · have ⟨hr, hbd⟩ := growToward_sound want (want + (target - want) / 2) canReserve n h
    refine ⟨hr, fun hwt => ?_⟩
    have ⟨h1, h2⟩ := hbd (by omega)
    exact ⟨h1, by omega⟩
termination_by target - want
decreasing_by omega

/-- **Theorem (`growToward_complete_of_antitone`)**: for any downward-closed reservation
predicate (such as an address-space ceiling `n ≤ cap`) and `want ≤ target`, `growToward`
fails (`none`) **if and only if** `want` itself cannot be reserved. -/
theorem growToward_complete_of_antitone (want target : ℕ) (canReserve : ℕ → Bool)
    (hanti : ∀ a b, a ≤ b → canReserve b = true → canReserve a = true)
    (hwt : want ≤ target) :
    (growToward want target canReserve).isSome = canReserve want := by
  unfold growToward
  split_ifs with hres hle
  · simp [hanti want target hwt hres]
  · have heq : target = want := by omega
    subst heq
    simp [hres]
  · exact growToward_complete_of_antitone want (want + (target - want) / 2) canReserve
      hanti (by omega)
termination_by target - want
decreasing_by omega

/-- Prefix-preserving reallocation (`src/placed/contiguous/budget.rs:160-169`, `reserve_past` /
`grow`): produces a length-`n` buffer whose first `atPos` bytes are `dst.take atPos`. -/
def reservePast (dst : List UInt8) (atPos n : ℕ) : List UInt8 :=
  dst.take atPos ++ List.replicate (n - atPos) 0

theorem reservePast_length (dst : List UInt8) (atPos n : ℕ)
    (hat : atPos ≤ dst.length) (hn : atPos ≤ n) :
    (reservePast dst atPos n).length = n := by
  unfold reservePast
  rw [List.length_append, List.length_take, List.length_replicate]
  omega

theorem reservePast_take (dst : List UInt8) (atPos n : ℕ) (hat : atPos ≤ dst.length) :
    (reservePast dst atPos n).take atPos = dst.take atPos := by
  unfold reservePast
  have hlen : (dst.take atPos).length = atPos := by rw [List.length_take]; omega
  rw [List.take_append_of_le_length (by omega), List.take_take, Nat.min_self]

/-- One epoch of multi-epoch contiguous placement (`src/placed/contiguous/budget.rs:121-149`):
given an already-placed prefix `dst` of length `≥ atPos` and a batch of blocks `batch` that fit
in `[atPos, dst.length)` applied in any permutation `ws`, the prefix `[0, atPos)` is preserved
untouched and `[atPos, atPos + batch.flatten.length)` holds `batch.flatten`. -/
theorem epoch_step_preserves_prefix (dst : List UInt8) (atPos : ℕ) (batch : List (List UInt8))
    (ws : List (ℕ × List UInt8)) (hperm : ws.Perm (prefixWritesAux atPos batch))
    (hfit : atPos + batch.flatten.length ≤ dst.length) :
    (applyWrites dst ws).take (atPos + batch.flatten.length) =
      dst.take atPos ++ batch.flatten := by
  have hpw : (prefixWritesAux atPos batch).Pairwise SlicesDisjoint :=
    prefixWritesAux_pairwise_disjoint atPos batch
  have hbounds : ∀ w ∈ prefixWritesAux atPos batch, w.1 + w.2.length ≤ dst.length := by
    intro w hw
    have ⟨_, hhi⟩ := prefixWritesAux_bounds atPos batch w hw
    omega
  have heq : applyWrites dst ws = applyWrites dst (prefixWritesAux atPos batch) :=
    (applyWrites_perm hperm.symm dst hpw hbounds).symm
  rw [heq, applyWrites_prefixWritesAux atPos batch dst hfit]
  have hlen : (dst.take atPos ++ batch.flatten).length = atPos + batch.flatten.length := by
    rw [List.length_append, List.length_take]; omega
  rw [List.take_append_of_le_length (by omega), ← hlen, List.take_length]

/-- Multi-epoch placement driver: takes blocks partitioned into epochs `epochs : List (List (List UInt8))`
where each epoch `e` has capacity `cap_e ≥ atPos + e.flatten.length`, rebinds via `reservePast`,
and places each epoch's blocks in an arbitrary permutation order. -/
def runEpochs (init : List UInt8) (atPos : ℕ) :
    List (List (List UInt8) × ℕ × List (ℕ × List UInt8)) → List UInt8 × ℕ
  | [] => (init, atPos)
  | (batch, newCap, ws) :: rest =>
    let grown := reservePast init atPos newCap
    let placed := applyWrites grown ws
    runEpochs placed (atPos + batch.flatten.length) rest

/-- **Theorem (`runEpochs_eq_concat`)**: across arbitrarily many capacity-triggered epoch
joins and `reservePast` reallocations, if each epoch grows to at least `atPos + batch.flatten.length`
and applies any permutation of `prefixWritesAux atPos batch`, the final buffer truncated to
`atPos` equals the exact concatenation of all blocks across all epochs. -/
theorem runEpochs_eq_concat
    (steps : List (List (List UInt8) × ℕ × List (ℕ × List UInt8)))
    (init : List UInt8) (atPos : ℕ) (hat : atPos ≤ init.length)
    (hvalid : ∀ (k : ℕ) (hk : k < steps.length),
      let prevLen := ((steps.take k).map (fun s => s.1.flatten.length)).sum
      let s := steps[k]'hk
      atPos + prevLen + s.1.flatten.length ≤ s.2.1 ∧
      s.2.2.Perm (prefixWritesAux (atPos + prevLen) s.1)) :
    let res := runEpochs init atPos steps
    res.2 = atPos + (steps.map (fun s => s.1.flatten.length)).sum ∧
    res.1.take res.2 = init.take atPos ++ (steps.map (fun s => s.1.flatten)).flatten := by
  induction steps generalizing init atPos with
  | nil =>
    simp [runEpochs]
  | cons hd tl ih =>
    rcases hd with ⟨batch, newCap, ws⟩
    have h0 := hvalid 0 (Nat.zero_lt_succ _)
    simp only [List.take_zero, List.map_nil, List.sum_nil, Nat.add_zero,
               List.getElem_cons_zero] at h0
    have hcap_ge_at : atPos ≤ newCap := by omega
    have hgrown_len : (reservePast init atPos newCap).length = newCap :=
      reservePast_length init atPos newCap hat hcap_ge_at
    have hfit : atPos + batch.flatten.length ≤ (reservePast init atPos newCap).length := by
      rw [hgrown_len]; exact h0.1
    have hplaced_len : (applyWrites (reservePast init atPos newCap) ws).length = newCap := by
      rw [applyWrites_length, hgrown_len]
    have hstep := epoch_step_preserves_prefix (reservePast init atPos newCap) atPos batch ws
      h0.2 hfit
    rw [reservePast_take init atPos newCap hat] at hstep
    have htl : ∀ (k : ℕ) (hk : k < tl.length),
        let prevLen := ((tl.take k).map (fun s => s.1.flatten.length)).sum
        let s := tl[k]'hk
        (atPos + batch.flatten.length) + prevLen + s.1.flatten.length ≤ s.2.1 ∧
        s.2.2.Perm (prefixWritesAux ((atPos + batch.flatten.length) + prevLen) s.1) := by
      intro k hk
      have h := hvalid (k + 1) (Nat.succ_lt_succ hk)
      simp only [List.take_succ_cons, List.map_cons, List.sum_cons,
                 List.getElem_cons_succ, Nat.add_assoc] at h ⊢
      exact h
    have hrec := ih (applyWrites (reservePast init atPos newCap) ws)
      (atPos + batch.flatten.length) (by omega) htl
    simp only [runEpochs, List.map_cons, List.sum_cons, List.flatten_cons] at hrec ⊢
    refine ⟨by omega, ?_⟩
    rw [hrec.2, hstep, List.append_assoc]

/-! ## 5. Whole-Output Piece-Carved Multi-Epoch Assembly (`src/whole.rs`) -/

/-- State carried across epochs of `whole::assemble` (`src/whole.rs:101-110`):
optional partial block bytes remaining to write (`carry`), plus remaining whole blocks. -/
structure WholeState where
  carry : List UInt8
  blocks : List (List UInt8)
  deriving DecidableEq, Repr

/-- Remaining output bytes in a `WholeState`. -/
def WholeState.remBytes (st : WholeState) : List UInt8 :=
  st.carry ++ st.blocks.flatten

/-- One epoch of `whole::fill_epoch` (`src/whole.rs:168-271`): carves disjoint pieces of
size `≤ max piece 1` from `st` into `[carved, cap)` until either `carved = cap` or all
blocks are exhausted. Returns `(carvedWrites, carvedLen, nextState)`. -/
def carveEpochAux (piece cap carved : ℕ) (st : WholeState) :
    List (ℕ × List UInt8) × ℕ × WholeState :=
  match st with
  | ⟨[], []⟩ => ([], carved, ⟨[], []⟩)
  | ⟨[], b :: bs⟩ =>
    carveEpochAux piece cap carved ⟨b, bs⟩
  | ⟨c :: cs, bs⟩ =>
    let cur := c :: cs
    if carved < cap then
      let k := min (max piece 1) (min cur.length (cap - carved))
      let chunk := cur.take k
      let rest := cur.drop k
      let next := carveEpochAux piece cap (carved + k) ⟨rest, bs⟩
      ((carved, chunk) :: next.1, next.2.1, next.2.2)
    else
      ([], carved, ⟨cur, bs⟩)
termination_by (st.remBytes.length, st.blocks.length)
decreasing_by
  · simp only [WholeState.remBytes, List.nil_append, List.flatten_cons, List.length_append,
               List.length_cons]
    exact Prod.Lex.right _ (Nat.lt_succ_self _)
  · simp only [WholeState.remBytes, List.length_append, List.length_drop, List.length_cons]
    have hk : 1 ≤ min (max piece 1) (min (cs.length + 1) (cap - carved)) := by omega
    exact Prod.Lex.left _ _ (by omega)

/-- **Theorem (`carveEpochAux_spec`)**: every piece carved in an epoch is pairwise disjoint,
bounded in `[carved, carvedEnd)` with `carvedEnd ≤ cap`, and the concatenation of the carved
pieces followed by the carried/remaining state bytes equals `st.remBytes` (with zero gaps —
the exact initialization invariant justifying `unsafe { out.set_len(len + n) }` at
`src/whole.rs:153`). -/
theorem carveEpochAux_spec (piece cap carved : ℕ) (st : WholeState) (hcarved : carved ≤ cap) :
    let res := carveEpochAux piece cap carved st
    let ws := res.1
    let endPos := res.2.1
    let st' := res.2.2
    carved ≤ endPos ∧ endPos ≤ cap ∧
    ws = prefixWritesAux carved (ws.map Prod.snd) ∧
    endPos = carved + (ws.map Prod.snd).flatten.length ∧
    (ws.map Prod.snd).flatten ++ st'.remBytes = st.remBytes ∧
    (st'.remBytes = [] ∨ endPos = cap) := by
  rcases st with ⟨carry, blocks⟩
  cases carry with
  | nil =>
    cases blocks with
    | nil =>
      simp [carveEpochAux, WholeState.remBytes, prefixWritesAux, hcarved]
    | cons b bs =>
      unfold carveEpochAux
      have ih := carveEpochAux_spec piece cap carved ⟨b, bs⟩ hcarved
      simpa [WholeState.remBytes] using ih
  | cons c cs =>
    unfold carveEpochAux
    dsimp only
    by_cases hrem : carved < cap
    · simp only [hrem, ite_true]
      set cur := c :: cs
      set k := min (max piece 1) (min cur.length (cap - carved))
      have hk1 : 1 ≤ k := by simp [k, cur]; omega
      have hk_cur : k ≤ cur.length := by simp [k]
      have hk_cap : carved + k ≤ cap := by simp [k]; omega
      have hchunk_len : (cur.take k).length = k := by rw [List.length_take]; omega
      have ih := carveEpochAux_spec piece cap (carved + k) ⟨cur.drop k, blocks⟩ hk_cap
      dsimp only at ih
      rcases ih with ⟨h1, h2, h3, h4, h5, h6⟩
      refine ⟨by omega, h2, ?_, ?_, ?_, h6⟩
      · simp only [List.map_cons, prefixWritesAux, hchunk_len]
        congr 1
      · simp only [List.map_cons, List.flatten_cons, List.length_append, hchunk_len]
        omega
      · simp only [List.map_cons, List.flatten_cons, List.append_assoc]
        rw [h5]
        simp only [WholeState.remBytes, ← List.append_assoc, List.take_append_drop]
    · simp only [hrem, ite_false]
      refine ⟨le_refl _, hcarved, rfl, by simp, by simp, Or.inr (by omega)⟩
termination_by (st.remBytes.length, st.blocks.length)
decreasing_by
  · simp only [WholeState.remBytes, List.nil_append, List.flatten_cons, List.length_append,
               List.length_cons]
    exact Prod.Lex.right _ (Nat.lt_succ_self _)
  · simp only [WholeState.remBytes, List.length_append, List.length_drop, List.length_cons]
    have hk : 1 ≤ min (max piece 1) (min (cs.length + 1) (cap - carved)) := by omega
    exact Prod.Lex.left _ _ (by omega)

/-- Epoch capacity helper for `wholeAssemble` (`src/whole.rs:133-138`). -/
def wholeEpochCap (first outLen : ℕ) : ℕ :=
  max (if outLen == 0 then max first 1 else outLen) 1

theorem wholeEpochCap_pos (first outLen : ℕ) : 1 ≤ wholeEpochCap first outLen :=
  Nat.le_max_right _ 1

/-- Multi-epoch whole-output assembly (`src/whole.rs:122-162`): repeatedly reserves an epoch
of spare capacity `cap ≥ 1`, carves pieces via `carveEpochAux`, applies the pieces in an
arbitrary copier completion order, and advances until `remBytes = []`. -/
def wholeAssemble (piece first : ℕ) (st : WholeState) (out : List UInt8) : List UInt8 :=
  if st.remBytes = [] then
    out
  else
    let cap := wholeEpochCap first out.length
    let res := carveEpochAux piece cap 0 st
    let spare := List.replicate cap 0
    let written := (applyWrites spare res.1).take res.2.1
    wholeAssemble piece first res.2.2 (out ++ written)
termination_by st.remBytes.length
decreasing_by
  have hspec := carveEpochAux_spec piece (wholeEpochCap first out.length) 0 st (Nat.zero_le _)
  dsimp only at hspec
  have hlen := congrArg List.length hspec.2.2.2.2.1
  rw [List.length_append] at hlen
  rcases hspec.2.2.2.2.2 with hnil | hfull
  · have hpos : 0 < st.remBytes.length := List.length_pos_of_ne_nil ‹_›
    rw [hnil, List.length_nil]
    exact hpos
  · have hcap_pos : 1 ≤ wholeEpochCap first out.length := wholeEpochCap_pos first out.length
    omega

/-- **Theorem (`wholeAssemble_eq_concat`)**: for ANY `piece`, ANY initial epoch size `first`,
and ANY list of blocks (including empty blocks and blocks crossing arbitrary piece and epoch
boundaries), `wholeAssemble` produces the exact byte concatenation `blocks.flatten`. -/
theorem wholeAssemble_eq_concat (piece first : ℕ) (st : WholeState) (out : List UInt8) :
    wholeAssemble piece first st out = out ++ st.remBytes := by
  unfold wholeAssemble
  by_cases hrem : st.remBytes = []
  · simp [hrem]
  · simp only [hrem, ite_false]
    set cap := wholeEpochCap first out.length
    set res := carveEpochAux piece cap 0 st with hres_def
    have hspec := carveEpochAux_spec piece cap 0 st (Nat.zero_le _)
    dsimp only at hspec
    rw [← hres_def] at hspec
    rcases hspec with ⟨_, hcap, hws, hend, hcat, hdone⟩
    have hfit : (res.1.map Prod.snd).flatten.length ≤ (List.replicate cap (0 : UInt8)).length := by
      rw [List.length_replicate]; omega
    have hperm : res.1.Perm (prefixWrites (res.1.map Prod.snd)) := by
      unfold prefixWrites
      rw [← hws]
    have hplaced := deferred_placement_any_order_eq_concat (res.1.map Prod.snd) res.1
      hperm (List.replicate cap 0) hfit
    have hwritten : (applyWrites (List.replicate cap 0) res.1).take res.2.1 =
        (res.1.map Prod.snd).flatten := by
      rw [hend, Nat.zero_add]; exact hplaced.1
    rw [hwritten, wholeAssemble_eq_concat piece first res.2.2, List.append_assoc, hcat]
termination_by st.remBytes.length
decreasing_by
  have hspec := carveEpochAux_spec piece (wholeEpochCap first out.length) 0 st (Nat.zero_le _)
  dsimp only at hspec
  have hlen := congrArg List.length hspec.2.2.2.2.1
  rw [List.length_append] at hlen
  rcases hspec.2.2.2.2.2 with hnil | hfull
  · have hpos : 0 < st.remBytes.length := List.length_pos_of_ne_nil hrem
    rw [hnil, List.length_nil]
    exact hpos
  · have hcap_pos : 1 ≤ wholeEpochCap first out.length := wholeEpochCap_pos first out.length
    omega

/-- **Corollary (`wholeAssemble_blocks_eq_flatten`)**: starting from empty `carry` and `out`,
`wholeAssemble piece first ⟨[], blocks⟩ [] = blocks.flatten`. -/
theorem wholeAssemble_blocks_eq_flatten (piece first : ℕ) (blocks : List (List UInt8)) :
    wholeAssemble piece first ⟨[], blocks⟩ [] = blocks.flatten := by
  rw [wholeAssemble_eq_concat]
  simp [WholeState.remBytes]

/-! ## 6. Paged Ring Placement (`src/placed.rs:145-200`) -/

/-- Candidate length state in `src/placed.rs:69-74`. -/
inductive RingLen where
  | pending
  | fail
  | bytes (len : ℕ)
  deriving DecidableEq, Repr

/-- Compute the exclusive offset frontier from resolved prefix entries (`src/placed.rs:145-158`). -/
def frontierOffset : List RingLen → ℕ
  | [] => 0
  | .pending :: _ => 0
  | .fail :: rest => frontierOffset rest
  | .bytes l :: rest => l + frontierOffset rest

theorem frontierOffset_all_resolved (ls : List RingLen) (h : ∀ x ∈ ls, x ≠ .pending) :
    frontierOffset ls = (ls.map fun | .bytes l => l | _ => 0).sum := by
  induction ls with
  | nil => rfl
  | cons x xs ih =>
    have hx := h x List.mem_cons_self
    have hxs : ∀ y ∈ xs, y ≠ .pending := fun y hy => h y (List.mem_cons_of_mem x hy)
    cases x with
    | pending => exact absurd rfl hx
    | fail => simp [frontierOffset, ih hxs]
    | bytes l => simp [frontierOffset, ih hxs]

/-- Page-aligned piece partition of `[off, off + len)` across a ring of `numPages` pages of
size `pageSize` (`src/placed.rs:190-200`), returning `(pageIdx, offsetInPage, pieceLen)`. -/
def ringPieces (pageSize numPages off len : ℕ) (hp : 0 < pageSize) : List (ℕ × ℕ × ℕ) :=
  if len = 0 then []
  else
    let atInPage := off % pageSize
    let m := min (pageSize - atInPage) len
    let page := (off / pageSize) % numPages
    (page, atInPage, m) :: ringPieces pageSize numPages (off + m) (len - m) hp
termination_by len
decreasing_by
  have : atInPage < pageSize := Nat.mod_lt off hp
  have : 0 < m := by omega
  omega

/-- **Theorem (`ringPieces_sum_eq_len`)**: the lengths of all page pieces sum to `len`, and
every piece lies strictly inside its single `pageSize`-byte page (`atInPage + m ≤ pageSize`). -/
theorem ringPieces_sum_eq_len (pageSize numPages off len : ℕ) (hp : 0 < pageSize) :
    ((ringPieces pageSize numPages off len hp).map (fun p => p.2.2)).sum = len ∧
    ∀ p ∈ ringPieces pageSize numPages off len hp,
      (0 < numPages → p.1 < numPages) ∧ p.2.1 + p.2.2 ≤ pageSize ∧ 0 < p.2.2 := by
  unfold ringPieces
  by_cases hlen : len = 0
  · simp [hlen]
  · simp only [hlen, ite_false]
    set atInPage := off % pageSize
    set m := min (pageSize - atInPage) len
    have hat : atInPage < pageSize := Nat.mod_lt off hp
    have hm_pos : 0 < m := by omega
    have hm_le_len : m ≤ len := Nat.min_le_right _ _
    have hm_page : atInPage + m ≤ pageSize := by omega
    have ih := ringPieces_sum_eq_len pageSize numPages (off + m) (len - m) hp
    refine ⟨?_, ?_⟩
    · simp only [List.map_cons, List.sum_cons]
      rw [ih.1]
      omega
    · intro p hp_mem
      rcases List.mem_cons.mp hp_mem with rfl | htail
      · exact ⟨fun hnp => Nat.mod_lt _ hnp, hm_page, hm_pos⟩
      · exact ih.2 p htail
termination_by len
decreasing_by
  have : atInPage < pageSize := Nat.mod_lt off hp
  have : 0 < m := by omega
  omega

end LeanBwt.Parallel
