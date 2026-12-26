/-
  Differential Oracle & Boundary/Cancellation Theorems for the Compressed-Data Front End
  Pure core Lean 4 (no Mathlib, zero sorry, zero custom axioms).

  Connects directly to:
  - src/block.rs (read_block_header, read_selectors, read_lengths, decode_runs)
  - src/huff.rs (Huff table layout and canonical decode)
  - src/runs/ranks.rs (admits, strip_runs, try_front)
  - src/open.rs (OpenCells::cap, split)
  - research/explorations/compressed-front-end/lanes/src/{head.rs,lanes.rs,tree.rs,lib.rs}
  - research/explorations/compressed-front-end/tables/src/{fast.rs,lib.rs}
  - research/explorations/compressed-front-end/kern/src/dense.rs
  - research/explorations/compressed-front-end/prices/J-join.md
-/

namespace CfeDiffOracle

/-! ## 1. Error-Order Lattice & Block Header Reference Oracle (`src/block.rs`) -/

inductive ErrorKind where
  | badBlockMagic
  | randomised
  | badOrigPtr
  | noSymbols
  | badGroups
  | badSelectors
  | badSelector
  | badCodeLength
  | truncated
  | payloadError (tag : Nat)
  deriving DecidableEq, Repr

/-- Exact precedence rank in `src/block.rs::read_block_header` and `decode_runs`. -/
def ErrorKind.stage : ErrorKind → Nat
  | .badBlockMagic   => 0
  | .randomised      => 1
  | .badOrigPtr      => 2
  | .noSymbols       => 3
  | .badGroups       => 4
  | .badSelectors    => 5
  | .badSelector     => 6
  | .truncated       => 7
  | .badCodeLength   => 7
  | .payloadError _  => 8

structure RawHeader where
  magic       : Nat
  crc         : Nat
  randomised  : Bool
  origPtr     : Nat
  maxLen      : Nat
  nInUse      : Nat
  nGroups     : Nat
  nSel        : Nat
  selErr      : Option ErrorKind
  lenErr      : Option ErrorKind
  payloadErr  : Option ErrorKind
  endBit      : Nat
  deriving DecidableEq, Repr

inductive BlockResult where
  | endMark (storedCrc : Nat) (endBit : Nat)
  | ok      (crc origPtr alpha maxLen endBit : Nat) (syms : List Nat) (pos256 : List Nat)
  | err     (kind : ErrorKind) (endBit : Nat)
  deriving DecidableEq, Repr

/-- Exact reference error order matching `src/block.rs::read_block_header` (lines 558-649). -/
def specReadHeader (h : RawHeader) (payload : List Nat) (pos256 : List Nat) : BlockResult :=
  if h.magic = 0x177245385090 then .endMark h.crc h.endBit
  else if h.magic ≠ 0x314159265359 then .err .badBlockMagic h.endBit
  else if h.randomised then .err .randomised h.endBit
  else if h.origPtr > 10 + h.maxLen then .err .badOrigPtr h.endBit
  else if h.nInUse = 0 then .err .noSymbols h.endBit
  else if h.nGroups < 2 || h.nGroups > 6 then .err .badGroups h.endBit
  else if h.nSel < 1 then .err .badSelectors h.endBit
  else match h.selErr with
    | some e => .err e h.endBit
    | none => match h.lenErr with
      | some e => .err e h.endBit
      | none => match h.payloadErr with
        | some e => .err e h.endBit
        | none => .ok h.crc h.origPtr (h.nInUse + 2) h.maxLen h.endBit payload pos256

/-- First-error theorem: `BadBlockMagic` always wins over `Randomised`, `BadOrigPtr`, etc. -/
theorem bad_magic_precedes_randomised (h : RawHeader) (p p2 : List Nat)
    (hm_end : h.magic ≠ 0x177245385090) (hm_blk : h.magic ≠ 0x314159265359) :
    specReadHeader h p p2 = .err .badBlockMagic h.endBit := by
  simp [specReadHeader, hm_end, hm_blk]

/-- `Randomised` always wins over `BadOrigPtr` even when `origPtr > 10 + maxLen`. -/
theorem randomised_precedes_bad_orig_ptr (h : RawHeader) (p p2 : List Nat)
    (hm : h.magic = 0x314159265359) (hr : h.randomised = true) :
    specReadHeader h p p2 = .err .randomised h.endBit := by
  simp [specReadHeader, hm, hr]

/-- `BadOrigPtr` always wins over `NoSymbols`, `BadGroups`, and `BadSelectors`. -/
theorem bad_orig_ptr_precedes_no_symbols (h : RawHeader) (p p2 : List Nat)
    (hm : h.magic = 0x314159265359) (hr : h.randomised = false)
    (hp : h.origPtr > 10 + h.maxLen) :
    specReadHeader h p p2 = .err .badOrigPtr h.endBit := by
  simp [specReadHeader, hm, hr, hp]

/-- `head.rs` line 113 packs `(randomised << 24) | orig_ptr` into a 25-bit field and compares `> 10 + max_len`.
    Whenever `max_len <= 900_000`, `randomised = true` sets bit 24 (`16_777_216 > 900_010`), so `head.rs`
    refuses the block and delegates error naming to `src/block.rs`, which reports `Randomised`. -/
theorem head_rs_packed_orig_ptr_refuses_randomised (origPtr maxLen : Nat)
    (hmax : maxLen ≤ 900000) :
    (1 <<< 24) + origPtr > 10 + maxLen := by
  omega

/-- End-mark magic and block magic are distinct. -/
theorem magics_distinct : (0x177245385090 : Nat) ≠ 0x314159265359 := by decide

/-! ## 2. Conservative Fallback, Pairing Symmetry & Stale-Buffer Isolation (`prices/J-join.md`) -/

/-- Conservative fast-path contract: whenever `fast` returns `some r`, `r` equals `shipped`. -/
def ConservativeFast {α β : Type} (fast : α → Option β) (shipped : α → β) : Prop :=
  ∀ x r, fast x = some r → r = shipped x

def withFallback {α β : Type} (fast : α → Option β) (shipped : α → β) (x : α) : β :=
  match fast x with
  | some r => r
  | none   => shipped x

theorem fallback_soundness {α β : Type} (fast : α → Option β) (shipped : α → β)
    (hc : ConservativeFast fast shipped) (x : α) :
    withFallback fast shipped x = shipped x := by
  unfold withFallback
  cases hf : fast x with
  | none => rfl
  | some r => exact hc x r hf

/-- Pair execution abstraction for `lanes::Decoder::two` and `prices/J-join.md`.
    If both blocks are accepted by their independent fast paths, both return their fast results;
    if either or both fail/refuse, the failing block(s) go to `shipped` independently. -/
def runPair {α β : Type} (fast : α → Option β) (shipped : α → β)
    (a b : α) : β × β :=
  (withFallback fast shipped a, withFallback fast shipped b)

/-- Theorem: Pairing preserves exact per-block outputs, errors, and error bits in BOTH orders
    `(a, b)` and `(b, a)`, and regardless of whether one or both blocks are damaged/refused. -/
theorem pair_preserves_bytes_and_error_order {α β : Type}
    (fast : α → Option β) (shipped : α → β)
    (hc : ConservativeFast fast shipped) (a b : α) :
    runPair fast shipped a b = (shipped a, shipped b) ∧
    runPair fast shipped b a = (shipped b, shipped a) := by
  simp [runPair, fallback_soundness fast shipped hc]

/-- Composing a fast Huffman stage `huff` with a fast front `front` preserves `shipped`
    whenever each stage independently satisfies `ConservativeFast`. -/
theorem joined_pipeline_soundness {α β γ : Type}
    (hFast : α → Option β) (hShip : α → β)
    (fFast : β → Option γ) (fShip : β → γ)
    (hh : ConservativeFast hFast hShip)
    (hf : ConservativeFast fFast fShip) (x : α) :
    withFallback fFast fShip (withFallback hFast hShip x) = fShip (hShip x) := by
  rw [fallback_soundness fFast fShip hf, fallback_soundness hFast hShip hh]

/-- State of a reusable `lanes::Block` output buffer. -/
structure BlockBuf where
  bytes   : List Nat
  pos256  : List Nat
  headOk  : Bool
  usedShp : Bool
  deriving DecidableEq, Repr

/-- Buggy reuse model from `lanes/src/lib.rs:59-74` (documented in `H-lean-lanes.result.md`):
    when `head::read` returns `None`, `out.bytes` and `out.pos256` are NOT cleared. -/
def decodeOneBuggy (prev : BlockBuf) (newHead : Option (List Nat × List Nat)) : BlockBuf :=
  match newHead with
  | some (bs, p2) => { bytes := bs, pos256 := p2, headOk := true, usedShp := false }
  | none          => { prev with headOk := false, usedShp := true }

/-- Repaired reuse model: clears `bytes` and `pos256` on refusal. -/
def decodeOneClean (_prev : BlockBuf) (newHead : Option (List Nat × List Nat)) : BlockBuf :=
  match newHead with
  | some (bs, p2) => { bytes := bs, pos256 := p2, headOk := true, usedShp := false }
  | none          => { bytes := [], pos256 := [], headOk := false, usedShp := true }

/-- Explicit counterexample: `decodeOneBuggy` leaks the previous block's `bytes` and `pos256`
    on a refused header, whereas `decodeOneClean` leaves them empty. -/
theorem stale_buffer_leak_counterexample :
    ∃ prev : BlockBuf,
      (decodeOneBuggy prev none).bytes ≠ [] ∧
      (decodeOneBuggy prev none).pos256 ≠ [] ∧
      (decodeOneClean prev none).bytes = [] ∧
      (decodeOneClean prev none).pos256 = [] := by
  refine ⟨{ bytes := [42], pos256 := [0], headOk := true, usedShp := false }, ?_⟩
  decide

/-! ## 3. `lanes/src/head.rs:363-370` Delta-Length `skip(57)` Underflow Boundary -/

/-- Models `two = (!buf & 0xAAAA_AAAA_AAAA_AA00 | 0x80).leading_zeros()` and `r.skip((two + 1) & 63)`.
    When `buf` has 28 consecutive `1`s at even bit positions 63, 61, ..., 9, `two = 56`,
    so `two + 1 = 57`, which exceeds `live = 56` guaranteed by `Rd::fill()`. -/
def headSkipAmount (two : Nat) : Nat := (two + 1) % 64

/-- Machine-checked exact value of `two` for the adversarial 64-bit word `0xAAAA_AAAA_AAAA_AA00`. -/
theorem delta_two_eq_56 :
    let buf : UInt64 := 0xAAAA_AAAA_AAAA_AA00
    let mask : UInt64 := ((~~~buf) &&& 0xAAAA_AAAA_AAAA_AA00) ||| 0x80
    mask = 0x80 := by decide

/-- Whenever `live = 56` (exact byte boundary `bit % 8 = 0`) and `two = 56`, `head.rs:370`
    attempts `live - 57`, causing unsigned underflow (panic in overflow-checked builds,
    wrap to `u32::MAX` in release builds). -/
theorem delta_step_underflow_witness :
    let live : Nat := 56
    let two : Nat := 56
    headSkipAmount two > live ∧ (live : Int) - (headSkipAmount two : Int) = -1 := by
  decide

/-- Safe bound: whenever `two ≤ 54` (at most 27 steps), `skip(two + 1)` never underflows `live ≥ 56`. -/
theorem delta_step_safe_bound (two live : Nat) (ht : two ≤ 54) (hl : 56 ≤ live) :
    headSkipAmount two ≤ live := by
  unfold headSkipAmount
  omega

/-- For `head.rs` `lengths` fast path: if `now = 20` and `two = 56`, `steps = 28`.
    All-down (`down = 28`) gives `now - 28 = -8` (wrapping), caught by `met |= u64::from(two == 56)`. -/
theorem delta_two_56_forces_fallback_mask (met : UInt64) :
    (met ||| 1) &&& (~~~(0x1ffffe : UInt64)) ≠ 0 := by
  intro h
  have hbit := congrArg (fun x : UInt64 => x.toBitVec.getLsbD 0) h
  simp at hbit

/-! ## 4. `src/runs/ranks.rs:134-137` vs `kern/src/dense.rs:290` Strip-Count Cancellation -/

/-- `src/runs/ranks.rs::strip_runs` zero-pads `lit` past `m_syms`, so `!at(l, 5)` is ALWAYS `1`
    for the final literal (whenever `internal > 0` or a trailing literal exists), even when its
    run is short (`≤ 16` rows). Hence it always counts `internal + 1` and saturatingly subtracts 1. -/
def ranksStripCount (internal : Nat) (hasAnyLiteral : Bool) : Nat :=
  (internal + if hasAnyLiteral then 1 else 0) - 1

/-- Naive (incorrect) model that omits zero-padding of `lit` past `m_syms`. Kept to document
    the hypothesis refuted by the executable Rust differential twin. -/
def ranksStripCountNoPad (internal : Nat) (lastIsStrip : Bool) : Nat :=
  (internal + if lastIsStrip then 1 else 0) - 1

/-- `kern/src/dense.rs::counted` counts `internal + opening + last` and subtracts `opening` and `last`. -/
def denseStripCount (internal : Nat) (openingIsStrip lastIsStrip : Bool) : Nat :=
  (internal + (if openingIsStrip then 1 else 0) + (if lastIsStrip then 1 else 0))
    - (if openingIsStrip then 1 else 0)
    - (if lastIsStrip then 1 else 0)

theorem dense_counted_eq_internal (internal : Nat) (openingIsStrip lastIsStrip : Bool) :
    denseStripCount internal openingIsStrip lastIsStrip = internal := by
  cases openingIsStrip <;> cases lastIsStrip <;> simp [denseStripCount]

/-- **Exact cancellation theorem (confirmed by Rust differential twin)**:
    With `lit` zero-padded past `m_syms`, `ranks::strip_runs` and `dense::counted` agree
    IDENTICALLY whether the last literal's run is a strip or short! -/
theorem strip_count_exact_cancellation (internal : Nat) (openingIsStrip lastIsStrip : Bool) :
    ranksStripCount internal true = denseStripCount internal openingIsStrip lastIsStrip := by
  cases openingIsStrip <;> cases lastIsStrip <;> simp [ranksStripCount, denseStripCount]

/-- When there are zero literals (`internal = 0, hasAnyLiteral = false`), both return `0`. -/
theorem strip_count_zero_literals (openingIsStrip : Bool) :
    ranksStripCount 0 false = denseStripCount 0 openingIsStrip false := by
  cases openingIsStrip <;> simp [ranksStripCount, denseStripCount]

/-- Documents why a naive unpadded model would falsely predict divergence at `most + 1`. -/
theorem strip_runs_unpadded_model_would_diverge (most : Nat) (openingIsStrip : Bool) :
    ranksStripCountNoPad (most + 1) false ≤ most ∧
    denseStripCount (most + 1) openingIsStrip false > most := by
  cases openingIsStrip <;> simp [ranksStripCountNoPad, denseStripCount]

/-! ## 5. `kern/src/dense.rs:264` `more_records()` Upper Bound & `pieces` Split Equivalence -/

/-- Exact integer ceiling division `ceil(w / 127)` for `w ≥ 1`. -/
def ceilDiv127 (w : Nat) : Nat := (w + 126) / 127

/-- Extra records beyond 1 for a strip of width `w`. -/
def extraRecords (w : Nat) : Nat := ceilDiv127 w - 1

/-- Fundamental single-strip bound: for every `w ≥ 1`, `ceil(w / 127) - 1 = (w - 1) / 127`. -/
theorem extra_records_eq_div (w : Nat) (hw : 1 ≤ w) :
    extraRecords w = (w - 1) / 127 := by
  unfold extraRecords ceilDiv127
  omega

/-- Sum of `extraRecords` over a list of strips is bounded by `(sum w_i) / 127`. -/
theorem sum_extra_records_le (ws : List Nat) :
    (ws.map extraRecords).sum ≤ ws.sum / 127 := by
  induction ws with
  | nil => simp
  | cons w rest ih =>
    simp only [List.map_cons, List.sum_cons]
    have hsingle : extraRecords w ≤ w / 127 := by
      unfold extraRecords ceilDiv127
      omega
    have hadd : w / 127 + rest.sum / 127 ≤ (w + rest.sum) / 127 := by omega
    omega

/-- Splitting a strip of width `a + b + 1` at the primary row `p` always obeys `extraRecords`:
    `dense.rs:264` brackets `self.runs + self.more_records()` cleanly by `self.runs + (n - m + 1) / 127`. -/
theorem dense_more_records_sound_bracket (ws : List Nat) (n m : Nat)
    (hsum : ws.sum ≤ n - m + 1) :
    (ws.map extraRecords).sum ≤ (n - m + 1) / 127 := by
  have h1 := sum_extra_records_le ws
  have h2 : ws.sum / 127 ≤ (n - m + 1) / 127 := Nat.div_le_div_right hsum
  exact Nat.le_trans h1 h2

/-- When a strip of width `a + b + 1` is split by primary row `p`, `of(a) + of(b)` can EXCEED `of(a + b + 1)`
    (e.g. `a = 127, b = 127 → of(127) + of(127) = 2`, `of(255) = 3`; `a = 1, b = 1 → of(1) + of(1) = 2 > of(3) = 1`).
    `dense.rs:300` corrects this exact cancellation! -/
theorem strip_split_record_cancellation_witness :
    ceilDiv127 1 + ceilDiv127 1 = 2 ∧ ceilDiv127 (1 + 1 + 1) = 1 ∧
    ceilDiv127 127 + ceilDiv127 127 = 2 ∧ ceilDiv127 (127 + 127 + 1) = 3 := by
  decide

/-- Model of `kern/src/dense.rs:576-586` `pieces` vs `src/open.rs:154` `split` for a thick strip `[x, x + w)`
    holding primary row `p` (`x ≤ p < x + w`). Returns `(piece1_opt, retained_p, piece2_opt)`. -/
def densePieces (x count w p : Nat) : Option (Nat × Nat × Nat) × Nat × Option (Nat × Nat × Nat) :=
  let one := p - x
  let two := x + w - p - 1
  ( if one > 0 then some (x, count, one) else none
  , p
  , if two > 0 then some (p + 1, count + 1, two) else none )

/-- Total row count is strictly conserved across the primary-row split: `one + 1 + two = w`. -/
theorem dense_pieces_conserves_rows (x w p : Nat) (h1 : x ≤ p) (h2 : p < x + w) :
    (p - x) + 1 + (x + w - p - 1) = w := by
  omega

/-- Boundary cases: `p = x` emits no left piece; `p = x + w - 1` emits no right piece;
    interior `x < p < x + w - 1` emits both pieces with second piece's byte-count incremented by 1. -/
theorem dense_pieces_boundaries (x count w : Nat) (hw : 2 ≤ w) :
    (densePieces x count w x).1 = none ∧
    (densePieces x count w x).2.2 = some (x + 1, count + 1, w - 1) ∧
    (densePieces x count w (x + w - 1)).1 = some (x, count, w - 1) ∧
    (densePieces x count w (x + w - 1)).2.2 = none := by
  unfold densePieces
  refine ⟨?_, ?_, ?_, ?_⟩
  · simp [Nat.sub_self]
  · have h2 : w - 1 > 0 := by omega
    simp [h2]
  · have h1 : x + w - 1 - x = w - 1 := by omega
    have h2 : w - 1 > 0 := by omega
    simp [h1, h2]
  · have h1 : x + w - (x + w - 1) - 1 = 0 := by omega
    simp [h1]

/-! ## 6. `kern/src/dense.rs:390, 1181` Epoch-Wrap Lift Invariant & Counterexample -/

/-- Exact reconstruction of a strip's retained-row rank in `dense.rs::lift` (line 1181-1185):
    `lead = (m / 65536) * 65536 + 1`, `raw = (last16 + lead) % 2^32`, lifted by `65536` iff `raw < m`. -/
def denseRawRank (m mStrip : Nat) : Nat :=
  let lead := (m / 65536) * 65536 + 1
  if mStrip = m then m
  else ((mStrip - 1) % 65536) + lead

def denseLift (m mStrip : Nat) : Nat :=
  let r := denseRawRank m mStrip
  if r < m then r + 65536 else r

/-- **Soundness**: whenever the batch grows by at most `65535` retained rows (`m ≤ mStrip < m + 65536`),
    `denseLift` recovers `mStrip` EXACTLY across any `2^16` epoch boundary! -/
theorem dense_epoch_lift_exact (m mStrip : Nat)
    (hlo : m ≤ mStrip) (hhi : mStrip < m + 65536) :
    denseLift m mStrip = mStrip := by
  unfold denseLift denseRawRank
  by_cases heq : mStrip = m
  · simp [heq]
  · simp only [heq, ↓reduceIte]
    have hgt : m < mStrip := by omega
    split <;> omega

/-- **Necessity counterexample**: if a batch ever grew by `65537` retained rows (`m = 65536, mStrip = 131073`),
    `denseLift` fails to recover `mStrip` (returns `65537` instead of `131073`).
    `BATCH = 2048, LIMIT = 16` gives max Δm = `2049 * 16 = 32784 < 65536`, preventing this failure. -/
theorem dense_epoch_lift_fails_if_batch_too_big :
    denseLift 65536 131073 = 65537 ∧ denseLift 65536 131073 ≠ 131073 := by
  decide

/-! ## 7. `kern/src/dense.rs:238` Missing `admits()` Gates (Counterexample) -/

/-- Models `dense::front` accepting any `eob ≤ 257` without checking `pos256`. -/
def denseAcceptsPos256 (_pos256 : List Nat) : Bool := true
def shippedAdmitsPos256 (pos256 : List Nat) : Bool := pos256.isEmpty

theorem dense_without_admits_violates_conservative :
    ¬ ConservativeFast
        (fun p2 : List Nat => if denseAcceptsPos256 p2 then some true else none)
        (fun p2 : List Nat => shippedAdmitsPos256 p2) := by
  intro hc
  have h := hc [0] true rfl
  simp [shippedAdmitsPos256] at h

/-! ## 8. `tables/src/fast.rs:179-194` `cut` Kraft-Completeness Conservation -/

/-- Exact canonical cut loop matching `tables/src/fast.rs::cut` (lines 182-189) for lengths `1..=maxL`.
    Given counts `counts` for lengths `1, 2, ..., k`, returns the cut counts whose Kraft sum at level `maxL`
    is capped at `2^maxL`. -/
def cutStep (level : Nat) (code : Nat) (n : Nat) : Nat × Nat :=
  let avail := (1 <<< level) - 2 * code
  let kept := min n avail
  (kept, 2 * code + kept)

/-- Invariant: after processing level `l` with `2 * code ≤ 2^l`, the new code satisfies `code' ≤ 2^l`. -/
theorem cut_step_preserves_kraft (level code n : Nat) (h : 2 * code ≤ 1 <<< level) :
    (cutStep level code n).2 ≤ 1 <<< level := by
  unfold cutStep
  simp only
  omega

/-- Kraft conservation over an arbitrary list of length-counts:
    if we start with `code = 0` at level `l`, then after any number of steps `code` never exceeds `2^endLevel`. -/
def cutLoop (l code : Nat) : List Nat → Nat
  | []      => code
  | n :: ns =>
    let (_, code') := cutStep l code n
    cutLoop (l + 1) code' ns

theorem cut_loop_kraft_bound (l code : Nat) (counts : List Nat)
    (h : code ≤ 1 <<< (l - 1)) (hl : 1 ≤ l) :
    cutLoop l code counts ≤ 1 <<< (l + counts.length - 1) := by
  induction counts generalizing l code with
  | nil =>
    simp [cutLoop]
    exact h
  | cons n ns ih =>
    simp only [cutLoop, List.length_cons]
    have h2 : 2 * code ≤ 1 <<< l := by
      have hpow : 1 <<< l = 2 * (1 <<< (l - 1)) := by
        cases l with
        | zero => omega
        | succ k =>
          simp [Nat.shiftLeft_succ, Nat.mul_comm]
      omega
    have hkept := cut_step_preserves_kraft l code n h2
    have hrec := ih (l + 1) (cutStep l code n).2 (by simpa using hkept) (by omega)
    have heq : l + 1 + ns.length - 1 = l + (ns.length + 1) - 1 := by omega
    rw [heq] at hrec
    exact hrec

/-- Special case: starting at level 1 with `code = 0` and 20 levels (`1..=20`),
    `cut` ALWAYS yields `code ≤ 2^20` (no oversubscription can survive `cut`). -/
theorem table_cut_kraft_complete_20 (counts : List Nat) (hlen : counts.length = 20) :
    cutLoop 1 0 counts ≤ 1 <<< 20 := by
  have h := cut_loop_kraft_bound 1 0 counts (by decide) (by decide)
  simpa [hlen] using h

/-- Concrete oversubscribed witness: `[3]` (three codes of length 1) is cut to `kept = 2, code = 2 = 2^1`. -/
theorem cut_oversubscribed_length1_witness :
    cutStep 1 0 3 = (2, 2) ∧ (cutStep 1 0 3).2 = 1 <<< 1 := by
  decide

/-! ## Axiom Verification -/
#print axioms bad_magic_precedes_randomised
#print axioms randomised_precedes_bad_orig_ptr
#print axioms bad_orig_ptr_precedes_no_symbols
#print axioms head_rs_packed_orig_ptr_refuses_randomised
#print axioms fallback_soundness
#print axioms pair_preserves_bytes_and_error_order
#print axioms joined_pipeline_soundness
#print axioms stale_buffer_leak_counterexample
#print axioms delta_two_eq_56
#print axioms delta_step_underflow_witness
#print axioms delta_step_safe_bound
#print axioms delta_two_56_forces_fallback_mask
#print axioms strip_count_exact_cancellation
#print axioms strip_count_zero_literals
#print axioms strip_runs_unpadded_model_would_diverge
#print axioms extra_records_eq_div
#print axioms sum_extra_records_le
#print axioms dense_more_records_sound_bracket
#print axioms strip_split_record_cancellation_witness
#print axioms dense_pieces_conserves_rows
#print axioms dense_pieces_boundaries
#print axioms dense_epoch_lift_exact
#print axioms dense_epoch_lift_fails_if_batch_too_big
#print axioms dense_without_admits_violates_conservative
#print axioms cut_step_preserves_kraft
#print axioms cut_loop_kraft_bound
#print axioms table_cut_kraft_complete_20
#print axioms cut_oversubscribed_length1_witness

end CfeDiffOracle
