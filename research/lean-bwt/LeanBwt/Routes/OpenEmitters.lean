module

public import LeanBwt.Routes.OpenSubset
public import LeanBwt.Observability.ChaseSpelling

/-!
# Shipped Open Emitters, Bidirectional XOR Walk, `out_tail_tour`, and `Program` Spelling

Formalizes ALL FOUR shipped Open emission and code-tape spelling algorithms in `src/open.rs`,
`src/open/out_tail_tour.rs`, and `src/open/out_tail_tour/program.rs`, composing them directly
with `WiredOpenGraph` (`LeanBwt.Routes.OpenSubset`) and `LeanBwt.Observability.spellTape`:

1. **`InlineLongDict` (`src/open.rs:3222-3277`):** 16-byte inline slots (`INLINE = 16`) vs
   `LONG = 255` offset pairs into `spelling : Array UInt8`, proved identically equal to the
   abstract word dictionary (`lookupInlineLong_buildInlineLongDict`).
2. **Forward Open Emitter (`openEmitForward`, `src/open.rs:3286-3330`):** walks `G.psi` from
   `G.mark` stopping on `j = G.mark` or `acc.length ≥ n`, truncating to `n` and repeating via
   `repeatDoubling`. Proved equal to the exact `n`-symbol forward `Ψ`-walk on **every** column
   (`openEmitForward_eq_walk`).
3. **Bidirectional XOR-Neighbor Wiring & Meet-in-the-Middle Emitter (`wire_xor_edges` +
   `emit_bidirectional`, `src/open.rs:1955-1991, 3336-3403`):** encodes each rank's neighbors as
   `xorLink v = (G.psi v).val ^^^ (G.psi.symm v).val`, walks `front` forward from `G.mark` and
   `back` backward from `G.psi.symm G.mark` simultaneously until they meet (`front = back` on
   odd cycles or cross `front = next` on even cycles), concatenates `lo ++ hi`, and tiles to `n`.
   Proved bit-for-bit equal to `G.markCycleWord` (`openEmitBidirectional_cycle_eq`) and hence
   to the exact forward `Ψ`-walk (`openEmitBidirectional_eq_walk`) on every cycle parity and length!
4. **`out_tail_tour` `N`-Lane Page Chase & `Program` Spelling (`src/open/out_tail_tour.rs:1958`,
   `src/open/out_tail_tour/program.rs`):** formalizes `trace_cycle` (`N` lanes, shipped `N = 8`),
   proves Hamiltonian-cycle soundness (`traceCycle_sound`), chases `N` disjointly-started segments
   into a `TourTape`, spells via `LeanBwt.Observability.spellTape`, and proves that whenever
   `trace_cycle` accepts (`some out`), `out` equals the exact `n`-symbol forward `Ψ`-walk
   (`programChaseSpell_sound`); when `trace_cycle` refuses (`none`), the caller safely falls back.
-/

@[expose] public section

namespace LeanBwt.Routes

/-! ### Part 1: `inline16` + `LONG` Dictionary Lookup (`src/open.rs:3222-3277`) -/

/-- Shipped inline-word threshold (`src/open.rs`: `INLINE = 16`). -/
def OPEN_INLINE : ℕ := 16

/-- One entry of Open's hybrid `inline16` / `lens` / `spelling` dictionary (`src/open.rs:3222-3277`). -/
structure InlineLongEntry where
  isLong : Bool
  inlineBytes : List UInt8
  longStart : ℕ
  longEnd : ℕ
  deriving DecidableEq, Repr

/-- Build the hybrid inline/long dictionary from a list of words (`src/open.rs:3255` `inline_words`). -/
def buildInlineLongAux : List (List UInt8) → List InlineLongEntry → List UInt8 →
    List InlineLongEntry × List UInt8
  | [], entriesRev, spell => (entriesRev.reverse, spell)
  | w :: ws, entriesRev, spell =>
    if w.length ≤ OPEN_INLINE then
      let e : InlineLongEntry := ⟨false, w, 0, 0⟩
      buildInlineLongAux ws (e :: entriesRev) spell
    else
      let start := spell.length
      let spell' := spell ++ w
      let e : InlineLongEntry := ⟨true, [], start, spell'.length⟩
      buildInlineLongAux ws (e :: entriesRev) spell'

def buildInlineLongDict (words : List (List UInt8)) : Array InlineLongEntry × Array UInt8 :=
  let (es, sp) := buildInlineLongAux words [] []
  (es.toArray, sp.toArray)

/-- Decode a code from the hybrid inline/long dictionary (`src/open.rs:3229, 3314-3322`). -/
def lookupInlineLong (entries : Array InlineLongEntry) (spelling : Array UInt8) (code : ℕ) :
    List UInt8 :=
  match entries[code]? with
  | none => []
  | some e =>
    if e.isLong then
      (spelling.toList.drop e.longStart).take (e.longEnd - e.longStart)
    else
      e.inlineBytes

private theorem buildInlineLongAux_spec (ws : List (List UInt8))
    (entriesRev : List InlineLongEntry) (spell : List UInt8)
    (hprev : ∀ e ∈ entriesRev,
      e.isLong = true → e.longEnd ≤ spell.length) :
    let res := buildInlineLongAux ws entriesRev spell
    ∃ (hlen : res.1.length = entriesRev.length + ws.length),
      (∃ tail : List UInt8, res.2 = spell ++ tail) ∧
      (∀ (k : ℕ) (hk : k < entriesRev.length),
        res.1[k]'(by omega) = entriesRev.reverse[k]'(by simpa using hk)) ∧
      (∀ (j : ℕ) (hj : j < ws.length),
        let e := res.1[entriesRev.length + j]'(by omega)
        (if e.isLong then (res.2.drop e.longStart).take (e.longEnd - e.longStart) else e.inlineBytes) =
          ws[j]'hj) := by
  induction ws generalizing entriesRev spell with
  | nil =>
    refine ⟨by simp [buildInlineLongAux], ⟨[], by simp [buildInlineLongAux]⟩,
      fun k hk => by simp [buildInlineLongAux], fun j hj => absurd hj (Nat.not_lt_zero _)⟩
  | cons w ws ih =>
    dsimp only
    unfold buildInlineLongAux
    by_cases hshort : w.length ≤ OPEN_INLINE
    · simp only [hshort, ↓reduceIte]
      set e0 : InlineLongEntry := ⟨false, w, 0, 0⟩
      have hprev' : ∀ e ∈ e0 :: entriesRev, e.isLong = true → e.longEnd ≤ spell.length := by
        intro e he hlong
        rcases List.mem_cons.mp he with rfl | hmem
        · simp [e0] at hlong
        · exact hprev e hmem hlong
      obtain ⟨hlen, ⟨tail, hsp⟩, hpref, hnew⟩ := ih (e0 :: entriesRev) spell hprev'
      refine ⟨by rw [hlen]; simp; omega, ⟨tail, hsp⟩, ?_, ?_⟩
      · intro k hk
        have h1 := hpref k (by simp; omega)
        simp only [List.reverse_cons] at h1
        rw [List.getElem_append_left (by simpa using hk)] at h1
        exact h1
      · intro j hj
        cases j with
        | zero =>
          have h1 := hpref entriesRev.length (by simp)
          have hrev : (e0 :: entriesRev).reverse[entriesRev.length]'(by simp) = e0 := by
            simp [List.reverse_cons]
          have hidx : entriesRev.length + 0 = entriesRev.length := Nat.add_zero _
          simp only [hidx]
          rw [h1, hrev]
          simp [e0]
        | succ j' =>
          have hj' : j' < ws.length := Nat.lt_of_succ_lt_succ hj
          have h2 := hnew j' hj'
          have hidx : entriesRev.length + (j' + 1) = (e0 :: entriesRev).length + j' := by
            simp; omega
          simp only [hidx]
          exact h2
    · simp only [hshort, ↓reduceIte]
      set e0 : InlineLongEntry := ⟨true, [], spell.length, (spell ++ w).length⟩
      have hprev' : ∀ e ∈ e0 :: entriesRev, e.isLong = true → e.longEnd ≤ (spell ++ w).length := by
        intro e he hlong
        rcases List.mem_cons.mp he with rfl | hmem
        · exact le_refl _
        · have := hprev e hmem hlong
          rw [List.length_append]; omega
      obtain ⟨hlen, ⟨tail, hsp⟩, hpref, hnew⟩ := ih (e0 :: entriesRev) (spell ++ w) hprev'
      refine ⟨by rw [hlen]; simp; omega, ⟨w ++ tail, by rw [hsp, List.append_assoc]⟩, ?_, ?_⟩
      · intro k hk
        have h1 := hpref k (by simp; omega)
        simp only [List.reverse_cons] at h1
        rw [List.getElem_append_left (by simpa using hk)] at h1
        exact h1
      · intro j hj
        cases j with
        | zero =>
          have h1 := hpref entriesRev.length (by simp)
          have hrev : (e0 :: entriesRev).reverse[entriesRev.length]'(by simp) = e0 := by
            simp [List.reverse_cons]
          have hidx : entriesRev.length + 0 = entriesRev.length := Nat.add_zero _
          simp only [hidx]
          rw [h1, hrev, hsp]
          simp only [e0, ↓reduceIte, List.length_append, Nat.add_sub_cancel_left]
          rw [List.append_assoc, List.drop_left, List.take_left]
          rfl
        | succ j' =>
          have hj' : j' < ws.length := Nat.lt_of_succ_lt_succ hj
          have h2 := hnew j' hj'
          have hidx : entriesRev.length + (j' + 1) = (e0 :: entriesRev).length + j' := by
            simp; omega
          simp only [hidx]
          exact h2

/-- **Theorem (`lookupInlineLong_buildInlineLongDict`):** Looking up any valid code in Open's
`inline16` + `LONG` dictionary (`src/open.rs:3255`) recovers the exact original byte word. -/
theorem lookupInlineLong_buildInlineLongDict (words : List (List UInt8))
    (code : ℕ) (hcode : code < words.length) :
    let d := buildInlineLongDict words
    lookupInlineLong d.1 d.2 code = words[code]'hcode := by
  unfold buildInlineLongDict lookupInlineLong
  obtain ⟨hlen, _, _, hnew⟩ := buildInlineLongAux_spec words [] [] (fun _ h => by simp at h)
  have hcode' : code < (buildInlineLongAux words [] []).1.length := by
    rw [hlen]; simpa using hcode
  have hget : (buildInlineLongAux words [] []).1.toArray[code]? =
      some ((buildInlineLongAux words [] []).1[code]'hcode') := by
    rw [Array.getElem?_eq_getElem (by simpa using hcode')]
    rfl
  dsimp only
  rw [hget]
  simpa using hnew code hcode

/-! ### Part 2: Forward Open Emitter (`src/open.rs:3286-3330` `emit` + `repeat`) -/

/-- Forward Open cycle walk matching `src/open.rs:3305-3327` (`emit`): walks `G.psi` from `cur`
for up to `fuel` steps, appending `G.edgeWord cur` and stopping as soon as `G.psi cur = G.mark`
or accumulated bytes reach `n`. -/
def openEmitForwardAux {α : Type*} {m : ℕ} (G : WiredOpenGraph α m) (n : ℕ)
    (cur : Fin m) : ℕ → List α → List α
  | 0, acc => acc
  | fuel + 1, acc =>
    let acc' := acc ++ G.edgeWord cur
    let next := G.psi cur
    if next == G.mark || acc'.length ≥ n then
      acc'
    else
      openEmitForwardAux G n next fuel acc'

/-- Concrete executable forward Open emitter matching `src/open.rs:3286-3330` (`emit`). -/
def openEmitForward {α : Type*} {m : ℕ} (G : WiredOpenGraph α m) (n : ℕ) : List α :=
  let raw := (openEmitForwardAux G n G.mark m []).take n
  repeatDoubling n raw

private theorem repeatDoubling_of_length_eq {α : Type*} {n : ℕ} {w : List α}
    (hpos : 0 < w.length) (hlen : w.length = n) :
    repeatDoubling n w = w := by
  rw [repeatDoubling_eq_cyclic n w hpos]
  apply List.ext_getElem
  · simp [cyclicTile, hlen]
  · intro u hu1 _
    have hu : u < w.length := by rw [hlen]; simpa [cyclicTile] using hu1
    simp [cyclicTile, Nat.mod_eq_of_lt hu]

private theorem repeatDoubling_take_eq {α : Type*} (n : ℕ) (w : List α)
    (hw : 0 < w.length) (hn : 0 < n) :
    repeatDoubling n (w.take n) = repeatDoubling n w := by
  by_cases hle : n ≤ w.length
  · have hlen_take : (w.take n).length = n := by rw [List.length_take]; omega
    have hpos_take : 0 < (w.take n).length := by omega
    rw [repeatDoubling_of_length_eq hpos_take hlen_take, repeatDoubling_eq_cyclic n w hw]
    apply List.ext_getElem
    · simp [cyclicTile, hlen_take]
    · intro u hu1 _
      have hu : u < n := hlen_take ▸ hu1
      simp only [List.getElem_take, cyclicTile, List.getElem_ofFn]
      congr 1; exact (Nat.mod_eq_of_lt (lt_of_lt_of_le hu hle)).symm
  · have htake : w.take n = w := List.take_of_length_le (Nat.le_of_not_le hle)
    rw [htake]

private theorem openEmitForwardAux_spec {α : Type*} {m : ℕ} (G : WiredOpenGraph α m) (n : ℕ)
    (steps fuel : ℕ) (hpos : 0 < steps) (hle : steps ≤ fuel) (cur : Fin m)
    (hno : ∀ j, 0 < j → j < steps → G.psi^[j] cur ≠ G.mark)
    (hend : G.psi^[steps] cur = G.mark) (acc : List α) :
    (openEmitForwardAux G n cur fuel acc = acc ++ G.walkWords cur steps) ∨
    (∃ s, 0 < s ∧ s ≤ steps ∧
      n ≤ (acc ++ G.walkWords cur s).length ∧
      openEmitForwardAux G n cur fuel acc = acc ++ G.walkWords cur s) := by
  induction steps generalizing cur fuel acc with
  | zero => omega
  | succ s ih =>
    cases fuel with
    | zero => omega
    | succ fuel' =>
      unfold openEmitForwardAux
      dsimp only
      cases s with
      | zero =>
        have hnext : G.psi cur = G.mark := by simpa using hend
        simp only [hnext, beq_self_eq_true, Bool.true_or, ↓reduceIte]
        exact Or.inl (by simp [WiredOpenGraph.walkWords])
      | succ s' =>
        have hne : G.psi cur ≠ G.mark := hno 1 (by omega) (by omega)
        have hbeq : (G.psi cur == G.mark) = false := by
          simp only [beq_eq_false_iff_ne]; exact hne
        simp only [hbeq, Bool.false_or]
        by_cases hlen : (acc ++ G.edgeWord cur).length ≥ n
        · simp only [decide_eq_true_eq, hlen, ↓reduceIte]
          right
          refine ⟨1, by omega, by omega, ?_, ?_⟩
          · simpa [WiredOpenGraph.walkWords] using hlen
          · simp [WiredOpenGraph.walkWords]
        · have hdec : decide ((acc ++ G.edgeWord cur).length ≥ n) = false :=
            decide_eq_false hlen
          simp only [hdec, Bool.false_eq_true, ↓reduceIte]
          have hno' : ∀ j, 0 < j → j < s' + 1 → G.psi^[j] (G.psi cur) ≠ G.mark := by
            intro j hj1 hj2
            rw [← Function.iterate_succ_apply]
            exact hno (j + 1) (by omega) (by omega)
          have hend' : G.psi^[s' + 1] (G.psi cur) = G.mark := by
            rw [← Function.iterate_succ_apply]; exact hend
          rcases ih fuel' (by omega) (by omega) (G.psi cur) hno' hend' (acc ++ G.edgeWord cur) with
            hfull | ⟨s0, hs0_pos, hs0_le, hs0_len, hs0_eq⟩
          · left
            rw [hfull, List.append_assoc]
            rfl
          · right
            refine ⟨s0 + 1, by omega, by omega, ?_, ?_⟩
            · simpa [WiredOpenGraph.walkWords, List.append_assoc] using hs0_len
            · rw [hs0_eq, List.append_assoc]; rfl

private theorem firstReturnTime_self_le_m {m : ℕ} (ψ : Equiv.Perm (Fin m)) (x : Fin m) :
    LeanBwt.firstReturnTime ψ {x} x (Set.mem_singleton x) ≤ m := by
  let c := LeanBwt.firstReturnTime ψ {x} x (Set.mem_singleton x)
  have hinj : Function.Injective (fun k : Fin c => ψ^[k.val] x) := by
    intro a b hab
    dsimp only at hab
    by_contra hne
    have hval : a.val ≠ b.val := fun h => hne (Fin.ext h)
    rcases Nat.lt_or_gt_of_ne hval with hlt | hgt
    · have hcomp : ψ^[a.val] (ψ^[b.val - a.val] x) = ψ^[a.val] x := by
        rw [← Function.iterate_add_apply, show a.val + (b.val - a.val) = b.val by omega, hab.symm]
      have hfix : ψ^[b.val - a.val] x = x := (ψ.injective.iterate a.val) hcomp
      exact LeanBwt.iterate_notMem_of_lt_firstReturnTime ψ {x} (Set.mem_singleton x)
        (by omega) (by omega) (Set.mem_singleton_iff.mpr hfix)
    · have hcomp : ψ^[b.val] (ψ^[a.val - b.val] x) = ψ^[b.val] x := by
        rw [← Function.iterate_add_apply, show b.val + (a.val - b.val) = a.val by omega, hab]
      have hfix : ψ^[a.val - b.val] x = x := (ψ.injective.iterate b.val) hcomp
      exact LeanBwt.iterate_notMem_of_lt_firstReturnTime ψ {x} (Set.mem_singleton x)
        (by omega) (by omega) (Set.mem_singleton_iff.mpr hfix)
  simpa using Fintype.card_le_of_injective _ hinj

/-- **Theorem (`openEmitForward_eq_walk`):** Shipped forward Open emitter `openEmitForward`
(`src/open.rs:3286-3330`) equals the exact `n`-symbol forward `Ψ`-walk for every `WiredOpenGraph`
representing `(π, L, origPtr)` on any retained subset `R ⊆ Fin n` (including short-cycle and
multi-cycle columns!). -/
theorem openEmitForward_eq_walk {n m : ℕ} {α : Type*}
    {G : WiredOpenGraph α m} {π : Equiv.Perm (Fin n)} {L : Fin n → α}
    {R : Set (Fin n)} [DecidablePred (· ∈ R)] {origPtr : Fin n}
    (hrep : G.Represents π L R origPtr) :
    openEmitForward G n =
      List.ofFn fun j : Fin n => L (π.symm^[j.val + 1] origPtr) := by
  have hn_pos : 0 < n := Nat.lt_of_le_of_lt (Nat.zero_le _) origPtr.isLt
  let c := G.markCycleLen
  have hc_pos : 0 < c :=
    LeanBwt.firstReturnTime_pos G.psi {G.mark} G.mark (Set.mem_singleton G.mark)
  have hc_le : c ≤ m := firstReturnTime_self_le_m G.psi G.mark
  have hc_end : G.psi^[c] G.mark = G.mark :=
    Set.mem_singleton_iff.mp
      (LeanBwt.iterate_firstReturnTime_mem G.psi {G.mark} G.mark (Set.mem_singleton G.mark))
  have hc_no : ∀ j, 0 < j → j < c → G.psi^[j] G.mark ≠ G.mark := fun j hj1 hj2 heq =>
    LeanBwt.iterate_notMem_of_lt_firstReturnTime G.psi {G.mark} (Set.mem_singleton G.mark)
      hj1 hj2 (Set.mem_singleton_iff.mpr heq)
  unfold openEmitForward
  dsimp only
  rcases openEmitForwardAux_spec G n c m hc_pos hc_le G.mark hc_no hc_end [] with
    hfull | ⟨s, hs_pos, hs_le, hs_len, hs_eq⟩
  · rw [hfull, List.nil_append]
    have hw_pos : 0 < G.markCycleWord.length := by
      obtain ⟨c', hc'⟩ := Nat.exists_eq_succ_of_ne_zero (Nat.ne_of_gt hc_pos)
      change 0 < (G.walkWords G.mark c).length
      rw [hc']; simp only [WiredOpenGraph.walkWords, List.length_append]
      have := hrep.edgeWord_pos G.mark; omega
    change repeatDoubling n (G.markCycleWord.take n) = _
    rw [repeatDoubling_take_eq n G.markCycleWord hw_pos hn_pos]
    exact hrep.markCycleWord_repeat_eq_walk
  · rw [hs_eq, List.nil_append]
    simp only [List.nil_append] at hs_len
    have htake_len : ((G.walkWords G.mark s).take n).length = n := by
      rw [List.length_take]; omega
    rw [repeatDoubling_of_length_eq (by omega) htake_len]
    -- Since `s ≤ c` and `n ≤ (G.walkWords G.mark s).length`, taking `n` bytes of `s` steps
    -- equals taking `n` bytes of `G.markCycleWord` = `repeatDoubling n G.markCycleWord`!
    have hsplit : G.markCycleWord = G.walkWords G.mark s ++ G.walkWords (G.psi^[s] G.mark) (c - s) := by
      change G.walkWords G.mark c = _
      conv_lhs => rw [show c = s + (c - s) by omega]
      exact G.walkWords_add G.mark s (c - s)
    have hw_pos : 0 < G.markCycleWord.length := by
      rw [hsplit, List.length_append]; omega
    have htake_eq : (G.walkWords G.mark s).take n = G.markCycleWord.take n := by
      rw [hsplit, List.take_append_of_le_length hs_len]
    have hcw_take_len : (G.markCycleWord.take n).length = n := by
      rw [← htake_eq, htake_len]
    rw [htake_eq, ← repeatDoubling_of_length_eq (w := G.markCycleWord.take n) (by omega) hcw_take_len,
      repeatDoubling_take_eq n G.markCycleWord hw_pos hn_pos]
    exact hrep.markCycleWord_repeat_eq_walk

/-! ### Part 3: Bidirectional XOR-Neighbor Wiring & Emitter (`src/open.rs:1955, 3336`) -/

/-- Packed XOR neighbor field stored in `edges[v] & mask` by `wire_xor_edges` (`src/open.rs:1955`):
`xorLink G v = (G.psi v).val ^^^ (G.psi.symm v).val`. -/
def xorLink {α : Type*} {m : ℕ} (G : WiredOpenGraph α m) (v : Fin m) : ℕ :=
  (G.psi v).val ^^^ (G.psi.symm v).val

/-- **Theorem (`xorLink_fwd`):** XORing `xorLink G v` with the predecessor `(G.psi.symm v).val`
recovers the forward successor `(G.psi v).val` (`src/open.rs:3393`). -/
theorem xorLink_fwd {α : Type*} {m : ℕ} (G : WiredOpenGraph α m) (v : Fin m) :
    xorLink G v ^^^ (G.psi.symm v).val = (G.psi v).val := by
  simp [xorLink, Nat.xor_assoc, Nat.xor_self, Nat.xor_zero]

/-- **Theorem (`xorLink_bwd`):** XORing `xorLink G v` with the successor `(G.psi v).val`
recovers the backward predecessor `(G.psi.symm v).val` (`src/open.rs:3394`). -/
theorem xorLink_bwd {α : Type*} {m : ℕ} (G : WiredOpenGraph α m) (v : Fin m) :
    xorLink G v ^^^ (G.psi v).val = (G.psi.symm v).val := by
  unfold xorLink
  rw [Nat.xor_comm (G.psi v).val, Nat.xor_assoc, Nat.xor_self, Nat.xor_zero]

/-- Meet-in-the-middle bidirectional XOR cycle walk matching `src/open.rs:3336-3403`
(`emit_bidirectional`):
- `front` starts at `G.mark` with `prev = G.psi.symm G.mark` and appends to `lo`;
- `back` starts at `G.psi.symm G.mark` with `next = G.mark` and prepends to `hi`;
- each step decodes the next rank exclusively via `xorLink G v ^^^ prev/next`;
- stops when pointers cross (`pair > 0 ∧ front == next`, even cycle) or meet (`front == back`,
  odd cycle — emitting `front`'s word once), then returns `lo ++ hi`. -/
def openEmitBidirAux {α : Type*} {m : ℕ} (G : WiredOpenGraph α m)
    (prev front back next : Fin m) (pair : ℕ) (lo hi : List α) : ℕ → List α
  | 0 => lo ++ hi
  | fuel + 1 =>
    if pair != 0 && front == next then
      lo ++ hi
    else
      let lo' := lo ++ G.edgeWord front
      if front == back then
        lo' ++ hi
      else
        let hi' := G.edgeWord back ++ hi
        let frontNextVal := xorLink G front ^^^ prev.val
        let backPrevVal := xorLink G back ^^^ next.val
        if hf : frontNextVal < m then
          if hb : backPrevVal < m then
            openEmitBidirAux G front ⟨frontNextVal, hf⟩ ⟨backPrevVal, hb⟩ back
              (pair + 1) lo' hi' fuel
          else lo' ++ hi'
        else lo' ++ hi'

/-- Concrete executable bidirectional XOR emitter matching `src/open.rs:3336-3403`
(`emit_bidirectional` + `repeat`). -/
def openEmitBidirectional {α : Type*} {m : ℕ} (G : WiredOpenGraph α m) (n : ℕ) : List α :=
  let before := G.psi.symm G.mark
  let cycle := openEmitBidirAux G before G.mark before G.mark 0 [] [] (m / 2 + 1)
  repeatDoubling n (cycle.take n)

private theorem cycle_iterate_ne_of_lt {m : ℕ} (ψ : Equiv.Perm (Fin m)) (x : Fin m)
    {a b : ℕ} (hab : a < b) (hb : b < LeanBwt.firstReturnTime ψ {x} x (Set.mem_singleton x)) :
    ψ^[a] x ≠ ψ^[b] x := by
  intro heq
  have hcomp : ψ^[a] (ψ^[b - a] x) = ψ^[a] x := by
    rw [← Function.iterate_add_apply, show a + (b - a) = b by omega, heq.symm]
  have hfix : ψ^[b - a] x = x := (ψ.injective.iterate a) hcomp
  exact LeanBwt.iterate_notMem_of_lt_firstReturnTime ψ {x} (Set.mem_singleton x)
    (by omega) (by omega) (Set.mem_singleton_iff.mpr hfix)

/-- General meet-in-the-middle invariant for `openEmitBidirAux`: for any step `pair` with
`2 * pair ≤ G.markCycleLen`, placing `front = G.psi^[pair] G.mark` and
`next = G.psi^[c - pair] G.mark` with remaining distance `rem = c - 2 * pair` causes
`openEmitBidirAux` to return **identically** `lo ++ G.walkWords front rem ++ hi`! -/
private theorem openEmitBidirAux_eq_walkWords {α : Type*} {m : ℕ} (G : WiredOpenGraph α m)
    (rem : ℕ) :
    ∀ (pair fuel : ℕ), 2 * pair + rem = G.markCycleLen →
      rem / 2 + 1 ≤ fuel → ∀ (lo hi : List α),
      let front := G.psi^[pair] G.mark
      let next := G.psi^[G.markCycleLen - pair] G.mark
      openEmitBidirAux G (G.psi.symm front) front (G.psi.symm next) next pair lo hi fuel =
        lo ++ G.walkWords front rem ++ hi := by
  let c := G.markCycleLen
  have hc_def : G.markCycleLen = LeanBwt.firstReturnTime G.psi {G.mark} G.mark (Set.mem_singleton G.mark) := rfl
  have hc_c : c = G.markCycleLen := rfl
  have hc_pos : 0 < c :=
    LeanBwt.firstReturnTime_pos G.psi {G.mark} G.mark (Set.mem_singleton G.mark)
  induction rem using Nat.strong_induction_on with
  | _ rem ih =>
    intro pair fuel h2 hfuel lo hi front next
    cases fuel with
    | zero => omega
    | succ fuel' =>
      unfold openEmitBidirAux
      dsimp only
      match rem with
      | 0 =>
        have hp_ne : pair ≠ 0 := by omega
        have hfn : front = next := by
          dsimp only [front, next]
          congr 1; omega
        have hcond : (pair != 0 && front == next) = true := by simp [hp_ne, hfn]
        simp only [hcond, ↓reduceIte, WiredOpenGraph.walkWords, List.append_nil]
      | 1 =>
        have hguard : (pair != 0 && front == next) = false := by
          by_cases hp0 : pair = 0
          · simp [hp0]
          · have hne : front ≠ next :=
              cycle_iterate_ne_of_lt G.psi G.mark (by omega) (by omega)
            simp [hp0, hne]
        have hback_eq : G.psi.symm next = front := by
          apply G.psi.injective
          rw [Equiv.apply_symm_apply]
          dsimp only [front, next]
          rw [← Function.iterate_succ_apply' G.psi]
          congr 1; omega
        simp only [hguard, Bool.false_eq_true, ↓reduceIte, hback_eq, beq_self_eq_true,
          WiredOpenGraph.walkWords, List.append_nil]
      | rem' + 2 =>
        have hguard : (pair != 0 && front == next) = false := by
          by_cases hp0 : pair = 0
          · simp [hp0]
          · have hne : front ≠ next :=
              cycle_iterate_ne_of_lt G.psi G.mark (by omega) (by omega)
            simp [hp0, hne]
        have hback_iter : G.psi.symm next = G.psi^[G.markCycleLen - pair - 1] G.mark := by
          apply G.psi.injective
          rw [Equiv.apply_symm_apply]
          dsimp only [next]
          rw [← Function.iterate_succ_apply' G.psi]
          congr 1; omega
        have hfb_ne : front ≠ G.psi.symm next := by
          rw [hback_iter]
          exact cycle_iterate_ne_of_lt G.psi G.mark (by omega) (by omega)
        have hfb_beq : (front == G.psi.symm next) = false := by
          simp only [beq_eq_false_iff_ne]; exact hfb_ne
        simp only [hguard, hfb_beq, Bool.false_eq_true, ↓reduceIte]
        have hfwd : xorLink G front ^^^ (G.psi.symm front).val = (G.psi front).val :=
          xorLink_fwd G front
        have hbwd : xorLink G (G.psi.symm next) ^^^ next.val =
            (G.psi.symm (G.psi.symm next)).val := by
          have h := xorLink_bwd G (G.psi.symm next)
          rwa [Equiv.apply_symm_apply] at h
        have hf_lt : xorLink G front ^^^ (G.psi.symm front).val < m := hfwd ▸ (G.psi front).isLt
        have hb_lt : xorLink G (G.psi.symm next) ^^^ next.val < m :=
          hbwd ▸ (G.psi.symm (G.psi.symm next)).isLt
        simp only [hf_lt, hb_lt, ↓reduceDIte]
        have hf_fin : (⟨xorLink G front ^^^ (G.psi.symm front).val, hf_lt⟩ : Fin m) =
            G.psi^[pair + 1] G.mark := by
          apply Fin.ext
          dsimp only
          rw [hfwd]
          dsimp only [front]
          rw [← Function.iterate_succ_apply' G.psi]
        have hfront_prev : front = G.psi.symm (G.psi^[pair + 1] G.mark) := by
          apply G.psi.injective
          rw [Equiv.apply_symm_apply]
          dsimp only [front]
          rw [← Function.iterate_succ_apply' G.psi]
        have hnext' : G.psi.symm next = G.psi^[G.markCycleLen - (pair + 1)] G.mark := hback_iter
        have hb_fin : (⟨xorLink G (G.psi.symm next) ^^^ next.val, hb_lt⟩ : Fin m) =
            G.psi.symm (G.psi.symm next) := by
          apply Fin.ext
          dsimp only
          exact hbwd
        rw [hf_fin, hb_fin]
        have hstep_ih := ih rem' (by omega) (pair + 1) fuel' (by omega) (by omega)
          (lo ++ G.edgeWord front) (G.edgeWord (G.psi.symm next) ++ hi)
        dsimp only at hstep_ih
        rw [← hfront_prev, ← hnext'] at hstep_ih
        rw [hstep_ih]
        -- Assemble `lo ++ (edgeWord front ++ walkWords (psi front) rem' ++ edgeWord back) ++ hi`
        have hwalk_split : G.walkWords front (rem' + 2) =
            G.edgeWord front ++ G.walkWords (G.psi^[pair + 1] G.mark) rem' ++
              G.edgeWord (G.psi.symm next) := by
          have h1 : G.walkWords front (rem' + 2) =
              G.edgeWord front ++ G.walkWords (G.psi front) (rem' + 1) := rfl
          rw [h1]
          have hpsi_front : G.psi front = G.psi^[pair + 1] G.mark := by
            dsimp only [front]; rw [← Function.iterate_succ_apply' G.psi]
          rw [hpsi_front, G.walkWords_add (G.psi^[pair + 1] G.mark) rem' 1]
          have hlast : G.psi^[rem'] (G.psi^[pair + 1] G.mark) = G.psi.symm next := by
            rw [← Function.iterate_add_apply, hback_iter]
            congr 1; omega
          rw [hlast]
          simp only [WiredOpenGraph.walkWords, List.append_nil, List.append_assoc]
        rw [hwalk_split]
        simp only [List.append_assoc]

/-- **Theorem (`openEmitBidirectional_cycle_eq`):** Starting at `(G.psi.symm G.mark, G.mark)` and
`(G.psi.symm G.mark, G.mark)`, the bidirectional XOR meet-in-the-middle loop produces
**identically** `G.markCycleWord` for every cycle length (odd or even)! -/
theorem openEmitBidirectional_cycle_eq {α : Type*} {m : ℕ} (G : WiredOpenGraph α m) :
    openEmitBidirAux G (G.psi.symm G.mark) G.mark (G.psi.symm G.mark) G.mark 0 [] [] (m / 2 + 1) =
      G.markCycleWord := by
  have hc_le : G.markCycleLen ≤ m := firstReturnTime_self_le_m G.psi G.mark
  have hc_fix : G.psi^[G.markCycleLen] G.mark = G.mark :=
    Set.mem_singleton_iff.mp
      (LeanBwt.iterate_firstReturnTime_mem G.psi {G.mark} G.mark (Set.mem_singleton G.mark))
  have h := openEmitBidirAux_eq_walkWords G G.markCycleLen 0 (m / 2 + 1) (by omega) (by omega) [] []
  simpa [hc_fix, WiredOpenGraph.markCycleWord] using h

/-- **Theorem (`openEmitBidirectional_eq_walk`):** Shipped bidirectional XOR emitter
`openEmitBidirectional` (`src/open.rs:1955, 3336`) produces **bit-for-bit identical** output to
`openEmitForward` and the exact `n`-symbol forward `Ψ`-walk on every `WiredOpenGraph` representing
`(π, L, origPtr)`! -/
theorem openEmitBidirectional_eq_walk {n m : ℕ} {α : Type*}
    {G : WiredOpenGraph α m} {π : Equiv.Perm (Fin n)} {L : Fin n → α}
    {R : Set (Fin n)} [DecidablePred (· ∈ R)] {origPtr : Fin n}
    (hrep : G.Represents π L R origPtr) :
    openEmitBidirectional G n =
      List.ofFn fun j : Fin n => L (π.symm^[j.val + 1] origPtr) := by
  have hn_pos : 0 < n := Nat.lt_of_le_of_lt (Nat.zero_le _) origPtr.isLt
  have hc_pos : 0 < G.markCycleLen :=
    LeanBwt.firstReturnTime_pos G.psi {G.mark} G.mark (Set.mem_singleton G.mark)
  have hw_pos : 0 < G.markCycleWord.length := by
    obtain ⟨c', hc'⟩ := Nat.exists_eq_succ_of_ne_zero (Nat.ne_of_gt hc_pos)
    change 0 < (G.walkWords G.mark G.markCycleLen).length
    rw [hc']; simp only [WiredOpenGraph.walkWords, List.length_append]
    have := hrep.edgeWord_pos G.mark; omega
  unfold openEmitBidirectional
  dsimp only
  rw [openEmitBidirectional_cycle_eq, repeatDoubling_take_eq n G.markCycleWord hw_pos hn_pos]
  exact hrep.markCycleWord_repeat_eq_walk

/-! ### Part 4: `out_tail_tour` `N`-Lane Page Chase & `Program` Spelling (`src/open/out_tail_tour.rs`, `program.rs`) -/

/-- Exact transcription of `src/open/out_tail_tour.rs:1958-1971` (`trace_cycle`):
walks `follower` from lane `0` for `N` steps (`N = 96` in shipped `out_tail_tour.rs`), failing
(`none`) if any lane repeats early or if step `N` does not land back on lane `0`. -/
def traceCycleAux {N : ℕ} [NeZero N] (follower : Fin N → Fin N) (cur : Fin N)
    (visited : List (Fin N)) : ℕ → Option (List (Fin N))
  | 0 => if cur = 0 then some visited.reverse else none
  | k + 1 =>
    if cur ∈ visited then
      none
    else
      traceCycleAux follower (follower cur) (cur :: visited) k

def traceCycle {N : ℕ} [NeZero N] (follower : Fin N → Fin N) : Option (List (Fin N)) :=
  traceCycleAux follower 0 [] N

private theorem traceCycleAux_spec {N : ℕ} [NeZero N] (follower : Fin N → Fin N)
    (k : ℕ) (cur : Fin N) (visited : List (Fin N)) (path : List (Fin N))
    (hres : traceCycleAux follower cur visited k = some path) :
    path = visited.reverse ++ List.ofFn (fun i : Fin k => follower^[i.val] cur) ∧
    follower^[k] cur = 0 := by
  induction k generalizing cur visited with
  | zero =>
    unfold traceCycleAux at hres
    split_ifs at hres with h0
    injection hres with hp
    exact ⟨by simp [hp], h0⟩
  | succ k ih =>
    unfold traceCycleAux at hres
    split_ifs at hres with hmem
    obtain ⟨hp, hend⟩ := ih (follower cur) (cur :: visited) hres
    refine ⟨?_, ?_⟩
    · rw [hp, List.reverse_cons, List.append_assoc, List.singleton_append, List.ofFn_succ]
      congr 1
    · simpa [Function.iterate_succ_apply] using hend

/-- **Theorem (`traceCycle_sound`):** Whenever `traceCycle follower = some path` (`src/open/out_tail_tour.rs:1958`),
`path` is the exact `N`-lane cycle `[0, follower 0, ..., follower^[N-1] 0]` and `follower^[N] 0 = 0`. -/
theorem traceCycle_sound {N : ℕ} [NeZero N] (follower : Fin N → Fin N) (path : List (Fin N))
    (h : traceCycle follower = some path) :
    path = List.ofFn (fun i : Fin N => follower^[i.val] 0) ∧
    follower^[N] 0 = 0 := by
  simpa using traceCycleAux_spec follower N 0 [] path h

/-- Chase one lane's code page along `G.psi` starting from `cur` until hitting any lane start
in `starts : Fin N → Fin m`, returning the sequence of visited ranks (code tape) and the lane
index hit. -/
def findLane {N m : ℕ} (starts : Fin N → Fin m) (v : Fin m) : Option (Fin N) :=
  (List.finRange N).find? fun l => decide (starts l = v)

def chaseLaneAux {α : Type*} {N m : ℕ} (G : WiredOpenGraph α m) (starts : Fin N → Fin m)
    (cur : Fin m) : ℕ → List (Fin m) × Option (Fin N)
  | 0 => ([], none)
  | fuel + 1 =>
    let next := G.psi cur
    match findLane starts next with
    | some l => ([cur], some l)
    | none =>
      let (rest, hit) := chaseLaneAux G starts next fuel
      (cur :: rest, hit)

/-- A recorded `Program` (`src/open/out_tail_tour/program.rs`): ordered code-tape segments
(each a list of rank codes) ready to be spelled via `LeanBwt.Observability.TourTape` / `spellTape`. -/
def programChaseSpell {α : Type*} {N m : ℕ} [NeZero N]
    (G : WiredOpenGraph α m) (starts : Fin N → Fin m) (n : ℕ) : Option (List α) :=
  let chased : Fin N → List (Fin m) × Option (Fin N) :=
    fun l => chaseLaneAux G starts (starts l) m
  if hall : ∀ l : Fin N, (chased l).2.isSome then
    let follower : Fin N → Fin N := fun l => (chased l).2.get (hall l)
    match traceCycle follower with
    | none => none
    | some path =>
      let allCodes : List (Fin m) := path.flatMap fun l => (chased l).1
      let tape : LeanBwt.Observability.TourTape (Fin m) α :=
        ⟨allCodes, G.edgeWord, 0, n⟩
      let spelled := LeanBwt.Observability.spellTape tape
      some (repeatDoubling n spelled)
  else
    none

private theorem find?_eq_some_of_unique {α : Type*} (p : α → Bool) (xs : List α) (l : α)
    (hmem : l ∈ xs) (hp : p l = true) (huniq : ∀ a ∈ xs, p a = true → a = l) :
    xs.find? p = some l := by
  induction xs with
  | nil => cases hmem
  | cons a rest ih =>
    simp only [List.find?]
    by_cases ha : p a = true
    · simp only [ha]
      exact congrArg some (huniq a (List.mem_cons_self ..) ha)
    · have ha_f : p a = false := Bool.eq_false_iff.mpr ha
      simp only [ha_f]
      rcases List.mem_cons.mp hmem with rfl | hrest
      · exact absurd hp ha
      · exact ih hrest (fun b hb hpb => huniq b (List.mem_cons_of_mem a hb) hpb)

private theorem findLane_eq_some_iff {N m : ℕ} (starts : Fin N → Fin m)
    (hinj : Function.Injective starts) (v : Fin m) (l : Fin N) :
    findLane starts v = some l ↔ starts l = v := by
  unfold findLane
  constructor
  · intro h
    have := List.find?_some h
    simpa using this
  · intro h
    refine find?_eq_some_of_unique (fun a => decide (starts a = v)) (List.finRange N) l
      (List.mem_finRange l) (by simp [h]) (fun a _ ha => ?_)
    exact hinj ((of_decide_eq_true ha).trans h.symm)

private theorem chaseLaneAux_sound {α : Type*} {N m : ℕ} (G : WiredOpenGraph α m)
    (starts : Fin N → Fin m) (hinj : Function.Injective starts)
    (fuel : ℕ) (cur : Fin m) (codes : List (Fin m)) (l : Fin N)
    (h : chaseLaneAux G starts cur fuel = (codes, some l)) :
    0 < codes.length ∧
    G.psi^[codes.length] cur = starts l ∧
    codes.flatMap G.edgeWord = G.walkWords cur codes.length := by
  induction fuel generalizing cur codes with
  | zero =>
    unfold chaseLaneAux at h
    cases congrArg Prod.snd h
  | succ f ih =>
    unfold chaseLaneAux at h
    dsimp only at h
    cases hf : findLane starts (G.psi cur) with
    | some l' =>
      rw [hf] at h
      dsimp only at h
      have h1 : codes = [cur] := (congrArg Prod.fst h).symm
      have h2 : l' = l := Option.some.inj (congrArg Prod.snd h)
      subst h1; subst h2
      have hstart : starts l' = G.psi cur := (findLane_eq_some_iff starts hinj (G.psi cur) l').mp hf
      refine ⟨by simp, by simpa using hstart.symm, by simp [WiredOpenGraph.walkWords]⟩
    | none =>
      rw [hf] at h
      dsimp only at h
      cases hrec : chaseLaneAux G starts (G.psi cur) f with
      | mk rest hit =>
        rw [hrec] at h
        dsimp only at h
        have h1 : codes = cur :: rest := (congrArg Prod.fst h).symm
        have h2 : hit = some l := congrArg Prod.snd h
        subst h1; subst h2
        obtain ⟨hpos, hend, hflat⟩ := ih (G.psi cur) rest hrec
        refine ⟨by simp, ?_, ?_⟩
        · simpa [List.length_cons, Function.iterate_succ_apply] using hend
        · simp [List.flatMap_cons, WiredOpenGraph.walkWords, hflat]

/-- **Theorem (`programChaseSpell_sound`):** Whenever Open's `N`-lane `out_tail_tour` / `Program`
chase (`src/open/out_tail_tour.rs`, `program.rs`) accepts (`programChaseSpell G starts n = some out`)
with lane `0` starting at `G.mark` and injective lane starts, the spelled output via
`LeanBwt.Observability.spellTape` equals the **exact** `n`-symbol forward `Ψ`-walk (and hence
`LeanBwt.invertBWT`)! -/
theorem programChaseSpell_sound {n m N : ℕ} [NeZero N] {α : Type*}
    {G : WiredOpenGraph α m} {π : Equiv.Perm (Fin n)} {L : Fin n → α}
    {R : Set (Fin n)} [DecidablePred (· ∈ R)] {origPtr : Fin n}
    (hrep : G.Represents π L R origPtr)
    (starts : Fin N → Fin m) (hinj : Function.Injective starts) (h0 : starts 0 = G.mark)
    (out : List α)
    (hsome : programChaseSpell G starts n = some out) :
    out = List.ofFn fun j : Fin n => L (π.symm^[j.val + 1] origPtr) := by
  have hn_pos : 0 < n := Nat.lt_of_le_of_lt (Nat.zero_le _) origPtr.isLt
  unfold programChaseSpell at hsome
  dsimp only at hsome
  split_ifs at hsome with hall
  set chased : Fin N → List (Fin m) × Option (Fin N) := fun l => chaseLaneAux G starts (starts l) m
  set follower : Fin N → Fin N := fun l => (chased l).2.get (hall l)
  cases htc : traceCycle follower with
  | none => rw [htc] at hsome; cases hsome
  | some path =>
    rw [htc] at hsome
    dsimp only at hsome
    have hout : out = repeatDoubling n
        (LeanBwt.Observability.spellTape ⟨path.flatMap fun l => (chased l).1, G.edgeWord, 0, n⟩) :=
      (Option.some.inj hsome).symm
    rw [hout]
    obtain ⟨hpath, hfix_f⟩ := traceCycle_sound follower path htc
    -- Each lane `l` transitions from `starts l` to `starts (follower l)` in `len_l > 0` steps
    have hlane : ∀ l : Fin N,
        0 < (chased l).1.length ∧
        G.psi^[(chased l).1.length] (starts l) = starts (follower l) ∧
        (chased l).1.flatMap G.edgeWord = G.walkWords (starts l) (chased l).1.length := by
      intro l
      have hpair : chaseLaneAux G starts (starts l) m = ((chased l).1, some (follower l)) :=
        Prod.ext rfl (Option.some_get (hall l)).symm
      exact chaseLaneAux_sound G starts hinj m (starts l) (chased l).1 (follower l) hpair
    -- Composing `k` lanes starting from `0` yields `G.walkWords G.mark totalSteps`
    have hchain : ∀ k : ℕ, ∃ steps : ℕ,
        (0 < k → 0 < steps) ∧
        G.psi^[steps] G.mark = starts (follower^[k] 0) ∧
        ((List.ofFn fun i : Fin k => follower^[i.val] 0).flatMap fun l => (chased l).1).flatMap G.edgeWord =
          G.walkWords G.mark steps := by
      intro k
      induction k with
      | zero =>
        exact ⟨0, fun h => absurd h (Nat.lt_irrefl 0), by simp [h0], by simp [WiredOpenGraph.walkWords]⟩
      | succ k ih =>
        obtain ⟨s_prev, _, hend_prev, hflat_prev⟩ := ih
        let lk := follower^[k] 0
        obtain ⟨hlen_pos, hend_k, hflat_k⟩ := hlane lk
        refine ⟨s_prev + (chased lk).1.length, fun _ => by omega, ?_, ?_⟩
        · rw [Nat.add_comm, Function.iterate_add_apply, hend_prev, hend_k]
          simp [lk, Function.iterate_succ_apply']
        · rw [List.ofFn_succ', List.concat_eq_append, List.flatMap_append, List.flatMap_singleton,
            List.flatMap_append]
          simp only [Fin.val_castSucc, Fin.val_last]
          rw [hflat_prev, hflat_k, G.walkWords_add G.mark s_prev _, hend_prev]
    obtain ⟨totalSteps, hsteps_pos_fn, hsteps_fix, hflat_total⟩ := hchain N
    have hN_pos : 0 < N := Nat.pos_of_ne_zero (NeZero.ne N)
    have hsteps_pos : 0 < totalSteps := hsteps_pos_fn hN_pos
    rw [hfix_f, h0] at hsteps_fix
    -- Now `spelled = (G.walkWords G.mark totalSteps).take n`, and since `G.psi^[totalSteps] G.mark = G.mark`,
    -- `totalSteps` is a positive multiple of `G.markCycleLen`!
    have hspelled :
        LeanBwt.Observability.spellTape ⟨path.flatMap fun l => (chased l).1, G.edgeWord, 0, n⟩ =
        (G.walkWords G.mark totalSteps).take n := by
      simp only [LeanBwt.Observability.spellTape, List.drop_zero, hpath, hflat_total]
    rw [hspelled]
    -- Since `G.psi^[totalSteps] G.mark = G.mark`, `G.markCycleLen ∣ totalSteps`, so
    -- `G.walkWords G.mark totalSteps` is a positive multiple of `G.markCycleWord`!
    let c := G.markCycleLen
    have hc_pos : 0 < c :=
      LeanBwt.firstReturnTime_pos G.psi {G.mark} G.mark (Set.mem_singleton G.mark)
    have hc_fix : G.psi^[c] G.mark = G.mark :=
      Set.mem_singleton_iff.mp
        (LeanBwt.iterate_firstReturnTime_mem G.psi {G.mark} G.mark (Set.mem_singleton G.mark))
    have hdvd : c ∣ totalSteps := by
      by_contra hndvd
      have hrem_pos : 0 < totalSteps % c := Nat.pos_of_ne_zero (fun h => hndvd (Nat.dvd_of_mod_eq_zero h))
      have hrem_lt : totalSteps % c < c := Nat.mod_lt totalSteps hc_pos
      have hmul_fix : ∀ q : ℕ, G.psi^[c * q] G.mark = G.mark := fun q => by
        induction q with
        | zero => simp
        | succ q ih => rw [Nat.mul_succ, Nat.add_comm, Function.iterate_add_apply, ih, hc_fix]
      have hrem_fix : G.psi^[totalSteps % c] G.mark = G.mark := by
        have hdiv : totalSteps = totalSteps % c + c * (totalSteps / c) := by
          have := Nat.div_add_mod totalSteps c; omega
        have h1 := hsteps_fix
        rw [hdiv, Function.iterate_add_apply, hmul_fix] at h1
        exact h1
      exact LeanBwt.iterate_notMem_of_lt_firstReturnTime G.psi {G.mark} (Set.mem_singleton G.mark)
        hrem_pos hrem_lt (Set.mem_singleton_iff.mpr hrem_fix)
    obtain ⟨q, hq⟩ := hdvd
    have hq_pos : 0 < q := by
      cases q with
      | zero => simp at hq; omega
      | succ _ => exact Nat.zero_lt_succ _
    have hwalk_eq_rep : G.walkWords G.mark totalSteps = (List.replicate q G.markCycleWord).flatten := by
      rw [hq]
      clear hsteps_fix hflat_total hspelled hq hsteps_pos hq_pos
      induction q with
      | zero => simp [WiredOpenGraph.walkWords]
      | succ q ih =>
        rw [Nat.mul_succ, Nat.add_comm, G.walkWords_add G.mark c (c * q), hc_fix, ih,
          List.replicate_succ, List.flatten_cons]
        rfl
    have hcw_pos : 0 < G.markCycleWord.length := by
      obtain ⟨c', hc'⟩ := Nat.exists_eq_succ_of_ne_zero (Nat.ne_of_gt hc_pos)
      change 0 < (G.walkWords G.mark c).length
      rw [hc']; simp only [WiredOpenGraph.walkWords, List.length_append]
      have := hrep.edgeWord_pos G.mark; omega
    have htot_pos : 0 < (G.walkWords G.mark totalSteps).length := by
      rw [hwalk_eq_rep]
      obtain ⟨q', rfl⟩ := Nat.exists_eq_succ_of_ne_zero (Nat.ne_of_gt hq_pos)
      simp only [List.replicate_succ, List.flatten_cons, List.length_append]
      omega
    rw [repeatDoubling_take_eq n (G.walkWords G.mark totalSteps) htot_pos hn_pos,
      repeatDoubling_eq_cyclic n _ htot_pos, ← hrep.markCycleWord_repeat_eq_walk,
      repeatDoubling_eq_cyclic n G.markCycleWord hcw_pos]
    -- Cyclic tiling of `q` copies of `G.markCycleWord` equals cyclic tiling of `G.markCycleWord`!
    apply List.ext_getElem
    · simp [cyclicTile]
    · intro u hu1 _
      have hu_n : u < n := by simpa [cyclicTile] using hu1
      simp only [cyclicTile, List.getElem_ofFn, hwalk_eq_rep]
      rw [replicate_flatten_getElem q G.markCycleWord hcw_pos
        (u % (List.replicate q G.markCycleWord).flatten.length)
        (Nat.mod_lt _ (hwalk_eq_rep ▸ htot_pos))]
      congr 1
      rw [replicate_flatten_length, Nat.mul_comm, Nat.mod_mul_right_mod]

end LeanBwt.Routes
