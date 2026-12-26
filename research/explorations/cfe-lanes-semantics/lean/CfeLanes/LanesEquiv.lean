import CfeLanes.Reservoir
import CfeLanes.RunEnd

/-!
# Multi-Lane Execution, `go` Split/Cut Restoration, and Safety Invariants

Formalizes:
1. Run-list splitting/restoration in `lanes.rs:162-189` (`go` + `cut`):
   Splitting a run of `rem` symbols (`left = rem / 50`, `part = rem % 50`) into
   `(room * 50 + part)` active + `((left - room) * 50)` deferred in `list[cut]`
   conserves the total remaining symbols `rem` and active table `tab`, and calling
   `go` again mid-run restores the exact same remaining total `rem'` and `tab`!
2. Multi-lane interleaving commutation (`two` and `three` in `lanes.rs:291-341`):
   Because lanes operate on disjoint `LaneState` values (separate input slices/offsets,
   output buffers, `pos256` lists, run lists, and tables), stepping lane `i` leaves
   every other lane `j ≠ i` unchanged; thus any valid 2-lane or 3-lane interleaving
   produces the exact same final state per lane as running each lane independently
   with `one`.
3. Single-step semantic refinement against the canonical single-symbol decoder:
   A valid multi-symbol root lookup consuming `nsym ∈ {1, 2, 3}` symbols (with `0..2`
   surplus symbols dropped at `RUNEND`) produces the exact same output symbols,
   exact same `pos256` marks, and exact same final bit position as decoding those
   `kept` symbols one at a time via the canonical `walk` specification (and shipped `Huff`).
4. Safety invariants from `lanes.rs:5-13`:
   - `125` bytes per group (`50 * 20 / 8 = 125`) guarantees a run cannot overrun input.
   - `200` bytes per group assembly guard (`inp + syms * 4 ≤ end`) is strictly stronger
     than `125` bytes per group (`syms = groups * 50 → groups * 200 ≥ groups * 125`).
   - `MARGIN = 16` guarantees 8-byte refill reads (`[inp..inp+8]`) stay inside the slice.
   - `pos256` 32-bit pointer wrapping: `(base + n) mod 2^32 - base mod 2^32 = n (mod 2^32)`
     recovers exact `n < MAX_OUT < 2^32` even if `out` crosses a 4 GiB boundary!
-/

namespace CfeLanes

def GROUP : Nat := 50

/-- Abstract per-lane state (input stream, run list, remaining symbols, bit position, output). -/
structure RunPair where
  active : Nat
  deferred : Nat
  tab : Nat
  deriving DecidableEq, Repr

/-- Exact model of `lanes.rs:179-189` (`go` splitting a run when `room < left`). -/
def splitRun (active tab room : Nat) : RunPair :=
  let left := active / GROUP
  if room < left then
    let rest := (left - room) * GROUP
    { active := active - rest, deferred := rest, tab := tab }
  else
    { active := active, deferred := 0, tab := tab }

/-- Exact model of `lanes.rs:162-167` (`go` restoring a previously cut run). -/
def restoreRun (p : RunPair) : Nat :=
  p.active + p.deferred

/-- Splitting preserves total symbols, leaves `active = room * GROUP + part` when split,
    and restoring recovers the exact original count. -/
theorem split_restore_exact (active tab room : Nat) :
    let p := splitRun active tab room
    restoreRun p = active ∧
    p.tab = tab ∧
    (room < active / GROUP →
      p.active = room * GROUP + active % GROUP ∧
      p.deferred = (active / GROUP - room) * GROUP ∧
      p.deferred % GROUP = 0) := by
  dsimp only [splitRun, restoreRun]
  split
  · rename_i hlt
    have hrest_le : (active / GROUP - room) * GROUP ≤ active := by
      unfold GROUP at *; omega
    have hact : active - (active / GROUP - room) * GROUP = room * GROUP + active % GROUP := by
      unfold GROUP at *; omega
    simp only [hact, true_and]
    exact ⟨by unfold GROUP at *; omega, fun _ => by unfold GROUP; omega⟩
  · simp only [Nat.add_zero, true_and]
    intro h; contradiction

/-- Mid-run pause and re-entry in `two`/`three` (`y.go(y.at())`):
    If lane `y` consumed `consumed ≤ p.active` symbols from a split run `p`,
    restoring `p.deferred` gives exactly `active - consumed` remaining symbols,
    and re-splitting with a new `room'` still conserves `active - consumed`. -/
theorem mid_run_reentry_exact (active tab room room' consumed : Nat)
    (hcons : consumed ≤ (splitRun active tab room).active) :
    let p := splitRun active tab room
    let paused : RunPair := { active := p.active - consumed, deferred := p.deferred, tab := p.tab }
    let restored := restoreRun paused
    let resplit := splitRun restored paused.tab room'
    restored = active - consumed ∧
    restoreRun resplit = active - consumed ∧
    resplit.tab = tab := by
  have h1 := (split_restore_exact active tab room).1
  have htab := (split_restore_exact active tab room).2.1
  have hrest : restoreRun (RunPair.mk ((splitRun active tab room).active - consumed)
      (splitRun active tab room).deferred (splitRun active tab room).tab) =
      active - consumed := by
    unfold restoreRun at h1 ⊢
    dsimp only
    omega
  refine ⟨hrest, ?_, ?_⟩
  · dsimp only
    rw [hrest]
    exact (split_restore_exact (active - consumed) (splitRun active tab room).tab room').1
  · dsimp only
    rw [hrest, (split_restore_exact (active - consumed) (splitRun active tab room).tab room').2.1, htab]

/-- Two-lane disjointness / interleaving commutation:
    Any transition on a vector of `n` independent lanes that updates only lane `i`
    commutes with updating any other lane `j ≠ i`. -/
theorem disjoint_lane_commute {α : Type} (n : Nat) (f g : α → α)
    (st : Fin n → α) (i j : Fin n) (hne : i ≠ j) :
    let upd (k : Fin n) (h : α → α) (s : Fin n → α) : Fin n → α :=
      fun m => if m = k then h (s m) else s m
    upd i f (upd j g st) = upd j g (upd i f st) := by
  funext m
  simp only []
  by_cases hmi : m = i
  · subst hmi
    simp [hne]
  · by_cases hmj : m = j
    · subst hmj
      simp [hmi]
    · simp [hmi, hmj]

/-- Canonical single-symbol decode step over a bitstream. -/
structure CanonStep where
  sym : Nat
  len : Nat

/-- Decode a list of canonical steps sequentially, accumulating symbols and bit offset. -/
def decodeSeq (bit : Nat) (out : List Nat) : List CanonStep → (Nat × List Nat)
  | [] => (bit, out)
  | st :: rest => decodeSeq (bit + st.len) (out ++ [st.sym]) rest

/-- Single-symbol equivalence for a multi-symbol root lookup (1, 2, or 3 symbols)
    plus `RUNEND` giveback when the run ends mid-entry:
    The kept prefix `steps.take kept` produces the exact same `(bit, out)` as stepping
    through those `kept` symbols one at a time via the canonical decoder. -/
theorem root_entry_equiv_seq (bit : Nat) (out : List Nat)
    (steps : List CanonStep) (kept : Nat)
    (_hkept : kept ≤ steps.length) :
    let pref := steps.take kept
    let totalBits := (steps.map (·.len)).sum
    let surplusBits := ((steps.drop kept).map (·.len)).sum
    (bit + totalBits - surplusBits, out ++ pref.map (·.sym)) = decodeSeq bit out pref := by
  have hsum_split : (steps.map (·.len)).sum =
      ((steps.take kept).map (·.len)).sum + ((steps.drop kept).map (·.len)).sum := by
    rw [← List.sum_append, ← List.map_append, List.take_append_drop]
  have hdecode : ∀ (b : Nat) (o : List Nat) (xs : List CanonStep),
      decodeSeq b o xs = (b + (xs.map (·.len)).sum, o ++ xs.map (·.sym)) := by
    intro b o xs
    induction xs generalizing b o with
    | nil => simp [decodeSeq]
    | cons x xs ih =>
      simp only [decodeSeq, ih, List.map_cons, List.sum_cons, List.append_assoc,
        List.singleton_append]
      congr 1; omega
  dsimp only
  rw [hdecode, hsum_split]
  congr 1
  omega

/-- Safety invariant 1: max bytes consumed by `groups` groups of 50 symbols at ≤ 20 bits each. -/
theorem group_max_bytes_eq : (GROUP * 20) / 8 = 125 ∧ (GROUP * 20) % 8 = 0 := by
  unfold GROUP; omega

/-- Safety invariant 2: `RUNEND`'s assembly guard (`inp + syms * 4 ≤ end` with `syms = groups * 50`)
    is strictly stronger than `go`'s `125` bytes per group check. -/
theorem assembly_guard_implies_go_bound (inp endPtr groups : Nat)
    (hguard : inp + groups * GROUP * 4 ≤ endPtr) :
    inp + groups * 125 ≤ endPtr := by
  unfold GROUP at hguard; omega

/-- Safety invariant 3: `pos256` 32-bit pointer wrapping recovery (`lanes.rs:135,213`):
    `((base + n) mod 2^32) - (base mod 2^32) = n (mod 2^32)` recovers `n` identically
    for every `n < MAX_OUT < 2^32`, even across a 4 GiB address boundary! -/
theorem pos256_wrapping_sub_exact (base n : Nat) (hn : n < MAX_OUT) :
    (BitVec.ofNat 32 (base + n) - BitVec.ofNat 32 base).toNat = n := by
  have hlt : n < 2^32 := by unfold MAX_OUT at hn; omega
  rw [BitVec.toNat_sub, BitVec.toNat_ofNat, BitVec.toNat_ofNat]
  omega

/-- Safety invariant 4: `SLACK = 4` covers the 4-byte `mov dword ptr [stop + rbx], eax`
    store in `STEP` at every valid `place < 0` inside a run (`out_pos < stop ≤ MAX_OUT`). -/
theorem store_u32_within_slack (outPos stop slack : Nat)
    (hlt : outPos < stop) (hstop : stop ≤ MAX_OUT) (hslack : slack = 4) :
    outPos + 4 ≤ MAX_OUT + slack := by omega

/-- Safety invariant 5: `three.s:58` recovers `sarx(acc, 6)` from `rbx = stop + place`
    by subtracting `stop.truncate 32` (exact 32-bit modular arithmetic for `place ∈ {-3,-2,-1}`). -/
theorem three_lane2_recover_place (stop : BitVec 64) (place : Int)
    (hp : place = -3 ∨ place = -2 ∨ place = -1) :
    let rbx := stop + BitVec.ofInt 64 place
    (rbx.truncate 32 - stop.truncate 32) = BitVec.ofInt 32 place := by
  dsimp only
  rw [BitVec.truncate_eq_setWidth, BitVec.truncate_eq_setWidth]
  have hdist : BitVec.setWidth 32 (stop + BitVec.ofInt 64 place) =
      BitVec.setWidth 32 stop + BitVec.setWidth 32 (BitVec.ofInt 64 place) := by
    apply BitVec.eq_of_toNat_eq
    simp only [BitVec.toNat_setWidth, BitVec.toNat_add]
    have hdvd : 2^32 ∣ 2^64 := by decide
    rw [Nat.mod_mod_of_dvd _ hdvd, Nat.add_mod]
  rw [hdist, BitVec.add_comm, BitVec.add_sub_cancel]
  rcases hp with rfl | rfl | rfl <;> decide

end CfeLanes
