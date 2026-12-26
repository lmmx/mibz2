import CfeLanes.BitStream

/-!
# Bit-Reservoir Transitions, Exact `k`-Budget Bounds, and Tight Counterexample

Formalizes the exact bit-reservoir transitions of `lanes/src/lanes.rs`, `lanes/src/lanes.s`,
and `lanes/src/three.s`:
1. `laneGo s at` (`lanes.rs:190-193`): initializes `buf = word64(at/8) <<< (at%8)`,
   `inp = at/8 + 7`, `k = 7 + (at%8)`. Proves `ValidBuf`, `laneBitPos = at`, and `7 ≤ k ≤ 14`.
2. `laneShift buf inp k len` (`shlx buf, buf, len`): preserves `ValidBuf` and advances
   `laneBitPos` by `len` (provided `k + len ≤ 63`).
3. `laneRefill s buf inp k` (`REFILL` / `REFILL3`): preserves `ValidBuf`, upgrades to
   `ExactBuf`, preserves `laneBitPos`, and reduces `k` to `k % 8 ≤ 7`.
4. `laneRunEndReload s inp k` (`RUNEND` / `RUNEND3` lines 78-81): reloads from `inp - 8`,
   `add buf, buf; shlx buf, buf, k`. Proves `ValidBuf` (with bits `0..k` strictly zero!)
   and preserves `laneBitPos`.
5. Tight batch `k`-budget theorem:
   - Starting from `go` (`k ≤ 14`), normal lookup 3 (`k ≤ 17`), or `ODD` `11..16` (`k ≤ 23`),
     the batch always has `k ≤ 23` at step 0, `k ≤ 33` at step 1, `k ≤ 43` at step 2,
     and `k ≤ 53` at step 3 (leaving `63 - 53 = 10` valid bits — tight!).
   - In every step of the batch, `k_before + bits ≤ 63` (zero overflow into bit 6!).
   - In `ODD`, entry always has `k ≤ 7`, so `d ≤ 10` sub-table bits are all valid
     (`63 - 7 - 10 = 46 ≥ 10`), and `REFILL` after `len ≤ 20` has `k + len ≤ 27 ≤ 63`.
6. Machine-checked tightness counterexample: if `ODD`'s `cmp ebp, 64 + 17` threshold were
   relaxed by even 1 bit (to `64 + 18`, skipping refill at `len = 17`), entering at `k = 7`
   followed by three 10-bit root lookups yields `k = 54`, leaving only `9 < 10` valid bits
   at step 3!
7. Safety bound: `header_min_bits = 192` (`24` bytes), so `inp ≥ 31 ≥ 8` always, and
   `inp - 8` never underflows.
-/

namespace CfeLanes

/-- Exact `lanes.rs:190-193` (`go`) reservoir initialization at bit offset `at`. -/
structure ResState where
  inp : Nat
  k : Nat
  buf : BitVec 64

def laneGo (s : BitStream) (pos : Nat) : ResState :=
  let byte := pos / 8
  let r := pos % 8
  { inp := byte + 7
    k := 7 + r
    buf := word64 s byte <<< r }

/-- `go` establishes `ValidBuf`, exact bit position `pos`, and `7 ≤ k ≤ 14`. -/
theorem laneGo_spec (s : BitStream) (pos : Nat) :
    let st := laneGo s pos
    ValidBuf s st.inp st.k st.buf ∧
    laneBitPos st.inp st.k = pos ∧
    7 ≤ st.k ∧ st.k ≤ 14 := by
  dsimp [laneGo]
  let byte := pos / 8
  let r := pos % 8
  have hr : r < 8 := Nat.mod_lt pos (by omega)
  have hpos : laneBitPos (byte + 7) (7 + r) = pos := by
    unfold laneBitPos; omega
  refine ⟨⟨by omega, by omega, ?_, ?_⟩, hpos, by omega, by omega⟩
  · intro i hgt hlt
    rw [testBit_shiftLeft_64 _ _ _ hlt]
    have hri : pos % 8 ≤ i := by omega
    simp only [hri, decide_true, Bool.true_and]
    rw [word64_getLsbD s (pos / 8) (i - pos % 8) (by omega)]
    congr 1; omega
  · intro i hle
    have hlt : i < 64 := by omega
    rw [testBit_shiftLeft_64 _ _ _ hlt]
    by_cases hri : pos % 8 ≤ i
    · right
      simp only [hri, decide_true, Bool.true_and]
      rw [word64_getLsbD s (pos / 8) (i - pos % 8) (by omega)]
      congr 1; omega
    · left; simp [hri]

/-- Exact `shlx buf, buf, len` transition consuming `len` bits. -/
def laneShift (st : ResState) (len : Nat) : ResState :=
  { inp := st.inp
    k := st.k + len
    buf := st.buf <<< len }

/-- `shlx` preserves `ValidBuf` and advances `laneBitPos` by `len`. -/
theorem laneShift_preserves (s : BitStream) (st : ResState) (len : Nat)
    (hv : ValidBuf s st.inp st.k st.buf) (hle : st.k + len ≤ 63) :
    let st' := laneShift st len
    ValidBuf s st'.inp st'.k st'.buf ∧
    laneBitPos st'.inp st'.k = laneBitPos st.inp st.k + len := by
  dsimp [laneShift]
  have hge := hv.2.1
  refine ⟨⟨hle, by omega, ?_, ?_⟩, by unfold laneBitPos; omega⟩
  · intro i hgt hlt
    rw [testBit_shiftLeft_64 _ _ _ hlt]
    have hli : len ≤ i := by omega
    simp only [hli, decide_true, Bool.true_and]
    rw [hv.2.2.1 (i - len) (by omega) (by omega)]
    congr 1; omega
  · intro i hle_i
    have hlt : i < 64 := by omega
    rw [testBit_shiftLeft_64 _ _ _ hlt]
    by_cases hli : len ≤ i
    · simp only [hli, decide_true, Bool.true_and]
      by_cases hprev : st.k < i - len
      · right; rw [hv.2.2.1 (i - len) hprev (by omega)]; congr 1; omega
      · rcases hv.2.2.2 (i - len) (by omega) with h0 | hs
        · left; exact h0
        · right; rw [hs]; congr 1; omega
    · left; simp [hli]

/-- Exact `REFILL` / `REFILL3` transition:
    `buf |= word64(inp) >>> (63 - k); inp += k / 8; k %= 8`. -/
def laneRefill (s : BitStream) (st : ResState) : ResState :=
  { inp := st.inp + st.k / 8
    k := st.k % 8
    buf := st.buf ||| (word64 s st.inp >>> (63 - st.k)) }

/-- `REFILL` upgrades `ValidBuf` to `ExactBuf`, preserves `laneBitPos`, keeps `inp` monotonic,
    and guarantees `k ≤ 7`. -/
theorem laneRefill_spec (s : BitStream) (st : ResState)
    (hv : ValidBuf s st.inp st.k st.buf) :
    let st' := laneRefill s st
    ExactBuf s st'.inp st'.k st'.buf ∧
    ValidBuf s st'.inp st'.k st'.buf ∧
    laneBitPos st'.inp st'.k = laneBitPos st.inp st.k ∧
    st.inp ≤ st'.inp ∧
    st'.k ≤ 7 := by
  dsimp [laneRefill]
  have hk : st.k ≤ 63 := hv.1
  have hge := hv.2.1
  have hsum : 8 * (st.inp + st.k / 8) + st.k % 8 = 8 * st.inp + st.k := by omega
  have hex : ExactBuf s (st.inp + st.k / 8) (st.k % 8)
      (st.buf ||| (word64 s st.inp >>> (63 - st.k))) := by
    refine ⟨by omega, by omega, ?_⟩
    intro i hi
    rw [BitVec.getLsbD_or, testBit_shiftRight_64, hsum]
    by_cases hgt : st.k < i
    · have hge_w : 64 ≤ i + (63 - st.k) := by omega
      rw [hv.2.2.1 i hgt hi, getLsbD_eq_false_of_ge _ _ hge_w, Bool.or_false]
    · have hlt_w : i + (63 - st.k) < 64 := by omega
      rw [word64_getLsbD s st.inp (i + (63 - st.k)) hlt_w]
      have hidx : 8 * st.inp + (63 - (i + (63 - st.k))) = 8 * st.inp + st.k - i := by omega
      rw [hidx]
      rcases hv.2.2.2 i (by omega) with h0 | hs
      · rw [h0, Bool.false_or]
      · rw [hs, Bool.or_self]
  refine ⟨hex, hex.toValidBuf, ?_, by omega, by omega⟩
  unfold laneBitPos
  rw [hsum]

/-- Exact `RUNEND` / `RUNEND3` reload (`lanes.s:78-81`):
    `buf = (word64(inp - 8) + word64(inp - 8)) <<< k_new`.
    Note `add buf, buf` is identically `buf <<< 1`. -/
def laneRunEndReload (s : BitStream) (inp kNew : Nat) : ResState :=
  let w := word64 s (inp - 8)
  { inp := inp
    k := kNew
    buf := (w + w) <<< kNew }

theorem add_self_eq_shiftLeft_1 (w : BitVec 64) : w + w = w <<< 1 := by
  apply BitVec.eq_of_toNat_eq
  simp only [BitVec.toNat_add, BitVec.toNat_shiftLeft]
  omega

/-- `RUNEND` reload establishes `ValidBuf` (with bits `0..kNew` strictly zero!)
    whenever `8 ≤ inp` and `kNew ≤ 63`. -/
theorem laneRunEndReload_spec (s : BitStream) (inp kNew : Nat)
    (hinp : 8 ≤ inp) (hk : kNew ≤ 63) :
    let st := laneRunEndReload s inp kNew
    ValidBuf s st.inp st.k st.buf ∧
    (∀ i : Nat, i ≤ kNew → st.buf.getLsbD i = false) ∧
    laneBitPos st.inp st.k = 8 * inp + kNew - 63 := by
  dsimp [laneRunEndReload]
  rw [add_self_eq_shiftLeft_1]
  have hzero : ∀ i : Nat, i ≤ kNew → (((word64 s (inp - 8) <<< 1) <<< kNew).getLsbD i = false) := by
    intro i hle
    rw [testBit_shiftLeft_64 _ _ _ (by omega)]
    by_cases h1 : kNew ≤ i
    · have heq : i = kNew := by omega
      subst heq
      simp only [Nat.le_refl, decide_true, Bool.true_and, Nat.sub_self]
      rw [testBit_shiftLeft_64 _ _ _ (by omega)]
      simp
    · simp [h1]
  refine ⟨⟨hk, by omega, ?_, fun i hle => Or.inl (hzero i hle)⟩, hzero, rfl⟩
  intro i hgt hlt
  rw [testBit_shiftLeft_64 _ _ _ hlt]
  have hki : kNew ≤ i := by omega
  simp only [hki, decide_true, Bool.true_and]
  rw [testBit_shiftLeft_64 _ _ _ (by omega)]
  have h1 : 1 ≤ i - kNew := by omega
  simp only [h1, decide_true, Bool.true_and]
  rw [word64_getLsbD s (inp - 8) (i - kNew - 1) (by omega)]
  congr 1; omega

/-- Tight batch `k`-budget theorem for `lanes.s` and `three.s`:
    If a 4-lookup batch enters with `k0 ≤ 23`, and each root lookup consumes `l0, l1, l2, l3 ≤ 10`
    bits:
    - Step 0 peeks 10 bits with `63 - k0 ≥ 40 ≥ 10` and ends at `k1 ≤ 33`.
    - Step 1 peeks 10 bits with `63 - k1 ≥ 30 ≥ 10` and ends at `k2 ≤ 43`.
    - Step 2 peeks 10 bits with `63 - k2 ≥ 20 ≥ 10` and ends at `k3 ≤ 53`.
    - Step 3 peeks 10 bits with `63 - k3 ≥ 10` (tight at `k3 = 53`!).
    - After Step 3's `REFILL`, `k3_ref ≤ 7`.
      - On a normal entry (`l3 ≤ 10`), next batch enters with `k_next ≤ 17 ≤ 23`.
      - On an `ODD` entry (`l3 = 0`), `ODD` starts with `k_odd ≤ 7`:
        - Sub-table lookup reads `d ≤ 10` bits after root 10: `63 - k_odd - 10 ≥ 46 ≥ 10`.
        - If `len ≤ 16` (no refill): next batch enters with `k_next ≤ 7 + 16 = 23` (tight!).
        - If `len ∈ [17, 20]` (refill): `k_odd + len ≤ 27 ≤ 63`, after refill `k_next ≤ 7 ≤ 23`.
        - If `sym = 256` (`len ∈ [11, 20]`, refill): `k_odd + len ≤ 27 ≤ 63`, after refill `k_next ≤ 7 ≤ 23`. -/
theorem batch_k_budget (k0 l0 l1 l2 l3 : Nat)
    (hk0 : k0 ≤ 23) (hl0 : l0 ≤ 10) (hl1 : l1 ≤ 10) (hl2 : l2 ≤ 10) (hl3 : l3 ≤ 10) :
    let k1 := k0 + l0
    let k2 := k1 + l1
    let k3 := k2 + l2
    let k3_ref := k3 % 8
    10 ≤ 63 - k0 ∧ k1 ≤ 33 ∧ k1 < 64 ∧
    10 ≤ 63 - k1 ∧ k2 ≤ 43 ∧ k2 < 64 ∧
    10 ≤ 63 - k2 ∧ k3 ≤ 53 ∧ k3 < 64 ∧
    10 ≤ 63 - k3 ∧ k3_ref ≤ 7 ∧
    k3_ref + l3 ≤ 17 ∧ k3_ref + l3 ≤ 23 ∧ k3_ref + l3 < 64 := by
  omega

/-- Entry `k` bound after `go` (`lanes.rs:193`): `7 + (pos % 8) ≤ 14 ≤ 23`. -/
theorem go_k_within_batch_budget (pos : Nat) : 7 + pos % 8 ≤ 23 := by omega

/-- `ODD` `k` bound after `len ∈ [11, 16]` (no refill): `k_odd + len ≤ 23` (tight!). -/
theorem odd_short_long_within_budget (kOdd len : Nat) (hk : kOdd ≤ 7) (hl : len ≤ 16) :
    kOdd + len ≤ 23 ∧ kOdd + len < 64 := by omega

/-- `ODD` `k` bound before `REFILL` for `len ∈ [17, 20]` or symbol `256` (`len ≤ 20`). -/
theorem odd_refill_within_63 (kOdd len : Nat) (hk : kOdd ≤ 7) (hl : len ≤ 20) :
    kOdd + len ≤ 27 ∧ kOdd + len ≤ 63 ∧ (kOdd + len) % 8 ≤ 7 := by omega

/-- Tightness counterexample: if `ODD` skipped `REFILL` for `len = 17` (i.e. if `cmp ebp, 64 + 17`
    in `lanes.s:115` / `three.s:118` were relaxed to `64 + 18`), then starting from `kOdd = 7`
    followed by three 10-bit root lookups yields `k3 = 54`, leaving only `9 < 10` valid bits
    for Step 3's 10-bit root lookup! -/
theorem odd_len17_no_refill_counterexample :
    ∃ (kOdd len l0 l1 l2 : Nat),
      kOdd ≤ 7 ∧ len = 17 ∧ l0 ≤ 10 ∧ l1 ≤ 10 ∧ l2 ≤ 10 ∧
      63 - (kOdd + len + l0 + l1 + l2) < 10 := by
  exact ⟨7, 17, 10, 10, 10, by omega⟩

/-- Minimum valid bzip2 block header length in bits (`head.rs:108-156`):
    48 (magic) + 32 (crc) + 25 (rand+origPtr) + 16 (row map) + 16 (≥1 row)
    + 3 (tables) + 15 (sels) + 1 (≥1 selector) + 36 (≥2 tables × 3 syms × (5+1)) = 192 bits. -/
def MIN_HEADER_BITS : Nat := 192

theorem header_ensures_inp_ge_8 (startBit headEnd : Nat)
    (h : headEnd ≥ startBit + MIN_HEADER_BITS) :
    headEnd / 8 + 7 ≥ 31 ∧ headEnd / 8 + 7 ≥ 8 := by
  unfold MIN_HEADER_BITS at h
  omega

/-- Because `inp` is monotone non-decreasing under `REFILL` and starts `≥ 31`,
    the `RUNEND` load `[inp - 8]` is always in bounds of the input slice. -/
theorem runend_inp_sub_8_safe (inp0 inp1 : Nat) (h0 : 31 ≤ inp0) (hmono : inp0 ≤ inp1) :
    8 ≤ inp1 ∧ 23 ≤ inp1 - 8 := by omega

end CfeLanes
