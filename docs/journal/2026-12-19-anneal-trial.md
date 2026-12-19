# Anneal trial on elimination-chain V6 (PR #3724)

*19 December 2026. Trial of Google's Anneal (`cargo-anneal v0.2.0-alpha.19`, Lean 4.35.0) against the unsafe arena and tape kernels of PR #3724 (`8f9c9d8f`, `src/open/endpoint/out_scratch_flat.rs`). Research only; no `src/` changes on `master`. Verified artifact and untainted receipt live on branch `research/anneal-elimination-chain-v6` (`5507ed396`).*

## 1. Setup and toolchain

- **Anneal CLI**: `cargo-anneal v0.2.0-alpha.19` (built from `github.com/google/anneal`).
- **Pinned omnibus toolchain**: `anneal-toolchain-30f745ebcf00-1f7a3997b2e7f11c` (`anneal-toolchain-linux-x86_64.tar.zst`, 917,156,147 bytes, `sha256:1f7a3997b2e7f11c...`):
  - `rustc 1.98.0-nightly (f8a08b688 2026-05-30)`
  - `Lean 4.35.0` (`eb6cafb7290e8bd5f2937522d8d804f58f02bafc`, Release)
- **Sandbox**: `bubblewrap 0.9.0-1ubuntu0.3` (`ExecSeal` Tier 1, `linux_bwrap`).
- **Baseline sanity checks**: two bundled examples ran untainted before touching `mibz2`:
  - `scalar` (`zero`): 53.95 s, 2,006 replayed declarations, axioms `[propext]`.
  - `profile_v2` (`load_u32`): 2m 26.74 s, 4,798 replayed declarations, axioms `[propext]`.

## 2. What was proved

Unmodified `mibz2` PR #3724 cannot be captured directly by Anneal (Section 5). To measure what Anneal can actually machine-check on these unsafe kernels, the 11 leaf and helper functions from `src/open/endpoint/out_scratch_flat.rs` were extracted into a standalone `#![no_std]` crate at `research/explorations/elimination-chain-production/anneal/` on branch `research/anneal-elimination-chain-v6` (`5507ed396`):

- **All 9 `NarrowArena` unsafe methods**: `half`, `prev`, `next`, `set_prev`, `set_next`, `width`, `set_width`, `word`, `set_word`.
- **`inline_join`**: 16-byte unaligned tape reads and writes (`ptr::read_unaligned` / `ptr::write_unaligned` via `u128`/two-chunk byte transfers) plus bit-packed `(len << 19) | off` word construction.
- **`flush_exit`**: writing both sentinel `prev` links and conditionally updating tail widths via internal calls to `set_prev` and `set_width`.

### Specifications (`proof/Spec.lean`)

Two memory/type invariants encode PR #3724's Invariant I:

- **`NarrowArenaInv`**: `base` points into a live mutable allocation of at least `16 * nodes` bytes (`1 <= nodes <= 65536`, 4-byte aligned, no 64-bit address wrap), every node's four 16-bit link halves (`prev`/`next` for both sides) satisfy `link < nodes`, and every node's packed 32-bit word satisfies `(word / 2^19 <= 16) ∧ (word % 2^19 <= limit)` (or `len = 0`).
- **`TapeInv`**: `v` points into a live mutable byte allocation of length `len` with `stop <= limit` and `limit + 32 <= len` (no 64-bit address wrap).

Preconditions require `NarrowArenaInv` (or `TapeInv`) plus index bounds (`id < nodes`, `side < 2`, `to < nodes` for link writes; `mx, my <= 16`, `stop + mx + my <= limit`, `px, py <= limit` for `inline_join`).

### Machine-checked theorem and receipt

`Proof.verify : Expected.claim` proves both `Trusted.MirSemantics.UnitTheoremV2` and `CallSiteSafetyV2` across all 11 selected bodies (`panic = "unwind"`, `overflow-checks = false`):

1. **Bounds and alignment**: every unchecked pointer offset (`ptr::add`) and dereference (2-byte aligned `u16` link halves, 4-byte aligned `u32` width/word fields, 16-byte unaligned tape loads and stores) lies within the live allocation and satisfies its alignment requirement.
2. **No panics and no UB**: every body terminates normally with a well-typed return value and zero traps, panics, or uninitialized reads under Profile v2 MIR semantics.
3. **Internal call-site safety**: `flush_exit`'s calls to `set_prev` (twice) and `set_width` (conditionally on `x != 0` and `y != 0`) satisfy each callee's `safetyPre` (`CallSiteSafetyV2`).
4. **Invariant-I preservation and behavioral postconditions**: `prev`/`next` return values strictly less than `nodes`; `word` returns packed words respecting `limit`; every mutating operation (`set_prev`, `set_next`, `set_width`, `set_word`, `flush_exit`) preserves `NarrowArenaInv` across the whole arena; and `inline_join` preserves `TapeInv` and returns the updated `(packed_word, new_stop)`.

Receipt summary (`research/explorations/elimination-chain-production/anneal/receipt.json` on `research/anneal-elimination-chain-v6`):

| Field | Value |
|---|---|
| Schema / Verdict | Receipt v3, `selected_unit_verified [QUALIFIED]` |
| Receipt SHA-256 | `48d4ed62c11e0b98eb85f1529a3b1b7b061f2c726e694eb37f3bedde02ed2adc` |
| Taint / Containment | `untainted`, `linux_bwrap` (`ExecSeal` Tier 1) |
| Selected scope | `selected_unit` (11/11 target bodies verified; 31 census items) |
| Independent replay | Multi-kernel (`passed=con-ron`, 6,950 declarations, 0 `sorry`) |
| Axioms reported | `[Classical.choice, Quot.sound, propext]` |
| Digests | request `e568f0c9fcc6`, capture `74acc5238866`, spec `bb5573c23bec`, model `b177c9e8b7f5` |

## 3. What was axiomatised or assumed, and why

**Zero custom Lean axioms and zero `unsafe(axiom)` declarations were used.** Anneal `0.2.0-alpha.19` does not implement a Rust `unsafe(axiom)` construct. Its stub mechanism (`--assume-stub` / `#[anneal::assume_stub]`) marks bodies `isExternal = true`, which causes Profile v2's evaluator to fault conservatively with `.unsupported` when called directly inside `UnitTheoremV2` (it is intended for unreachable stubs or separate `Link` composition). The verified receipt depends solely on Lean's standard logical foundation (`Classical.choice`, `Quot.sound`, `propext`).

What *is* assumed sits at the boundary outside the verified unit and inside Anneal's Stage-0 Profile v2 trust base:

1. **Extraction correspondence**: the proof checks the standalone `#![no_std]` crate `elim_narrow_anneal`, not `src/open/endpoint/out_scratch_flat.rs` directly. One body-level edit was needed: `u32::from(val)` in `prev`/`next` was written as `val as u32` (identical `CastKind::IntToInt` MIR) because Profile v2 refuses `core::convert::From<u16> for u32`.
2. **Entry preconditions**: `NarrowArenaInv` and `TapeInv` are assumed at function entry. The proof does not verify that `FlatSlice::node`, `append_to`, `close`, and the runtime `assert!` checks before the loop establish them.
3. **Unverified surrounding code**: the outer register-resident `eliminate_narrow` loop, `put_cold`, and the slice-to-raw-pointer bridge (`as_mut_ptr` / `from_raw_parts_mut`) are outside the selected unit.
4. **Profile v2 semantic model assumptions** (recorded explicitly in `receipt.json`):
   - **No aliasing model**: neither Stacked Borrows nor Tree Borrows is modeled; raw-pointer arguments are assumed to carry provenance permitting the accesses made through them.
   - **Correspondence qualification**: `correspondence=inapplicable` — bundled Pass 2 locked correspondence certifies arbitrary targets under Profile v1 only; Profile v2 is covered only by finite canary replays in the Anneal repository.
   - **Baseline Stage-0 TCB**: faithful pinned compiler capture, Lean kernel and admitted foundation, intact host environment.

## 4. Size of specs and proofs

| Artifact | Lines | Bytes | Role |
|---|---:|---:|---|
| `src/lib.rs` | 122 | 4,776 | Extracted `#![no_std]` crate (11 unsafe functions) |
| `Captured.lean` (generated) | 1,162 | 87,980 | Anneal Profile v2 MIR AST for the 11 bodies |
| `proof/Spec.lean` | 320 | 12,302 | `NarrowArenaInv`, `TapeInv`, 11 preconditions, 11 postconditions |
| `proof/ElimCore.lean` | 1,595 | 78,632 | Shared stepping combinators, bit-vector/offset arithmetic, load/store preservation lemmas, `CallGuard` helpers |
| `proof/Proof.lean` | 3,685 | 201,986 | Symbolic execution proofs for `body_0`–`body_10`, `all_bodies_verified`, `spec_property_ok`, `Proof.verify` |
| **Total handwritten Lean** | **5,600** | **292,920** | **45.9x proof-to-code ratio** (2.6x spec, 43.3x core + proof) |

Proof-hygiene constraints met:

- `set_option maxHeartbeats 200000` in both `ElimCore.lean` and `Proof.lean` (default 200,000 in `Spec.lean`).
- Shared MIR stepping, memory-update, and invariant-preservation lemmas factored into `ElimCore.lean`.
- Large blocks split into named sublemmas (`inline_join_bb0` at 56 statements, `inline_join_bb1_bb7`, `inline_join_bb8` at 40 statements, `flush_exit_after_bb6`, and per-callee `*_exec` helpers).
- Zero `sorry`, zero warnings, zero Mathlib (Anneal forbids Mathlib and monolithic `import Init`, allowing only `prelude`, targeted `Init.*` modules, and bundled `Anneal.*`).

## 5. Time taken

| Phase | Wall time | Notes |
|---|---:|---|
| Build & install `cargo-anneal v0.2.0-alpha.19` | 2m 21s | From `google/anneal` source |
| Download & unpack pinned omnibus toolchain | 1m 32.4s | 917 MB archive via `cargo anneal setup --local-archive` |
| Verify bundled examples (`scalar`, `profile_v2`) | 3m 20.7s | 53.95 s + 2m 26.74 s |
| Capture probes on unmodified PR #3724 & extraction | ~25m | Diagnosing all 5 refusals + 140-BB raw-loop probe |
| Authoring `Spec.lean`, `ElimCore.lean`, `Proof.lean` | ~2h 15m | Including flattening `FrameState` updates and removing `truncateBits` `whnf` bottlenecks to stay under `200,000` heartbeats |
| Final untainted `cargo anneal verify` | **9m 14.0s** | Receipt `timing_ms`: capture 2,451 ms, proof & sandboxed audit 551,043 ms (of which multi-kernel `con-ron` replay is 42,798 ms), total 553,720 ms |
| `cargo anneal inspect` + `cargo check` | 0.1s | Policy validation (`--allow-anneal-unstable=capture_alpha,mir_ast,mir_semantics`) and Rust compile check |

## 6. What Anneal couldn't handle

### Specification ergonomics vs doc-comment workflow

Anneal `0.2.0-alpha.19` does not support doc-comment specifications, type-invariant attributes, or `unsafe(axiom)`:

- Specs live in standalone Lean (`Spec.lean`, `SpecsV2`) written directly against generated MIR value/memory types (`Val`, `PtrVal`, `ScalarVal`, `MemoryState`).
- The experimental untrusted `tools/anneal-spec` attribute front-end supports `#[anneal::spec(...)]` only and rejects `#[anneal::invariant(...)]` with `E_ANNEAL_UNSUPPORTED_ATTRIBUTE`.
- Without Mathlib or a MIR symbolic-execution tactic library, proofs must step through MIR statements and terminators explicitly.

### Five fail-closed capture refusals on unmodified PR #3724

Attempting to capture `mibz2` PR #3724 directly (under both Profile v2 and experimental Profile v3 `--experimental-tree-borrows`) hit five separate refusals:

1. **Ambient `std` intrinsics**: linking `std` pulls in `std::any::TypeId::of` / `type_name` CTFE ambient-intrinsic refusals across the crate, forcing `#![no_std]` extraction.
2. **Mutable references to structs holding references**: `&mut FlatSliceElim<'_, '_, Narrow>` and `&mut FlatSlice<'_>` are refused in both Profile v2 and experimental Profile v3.
3. **Profile v2 no-mix rule and slice/pointer bridges**: functions cannot mix references and non-fake raw pointers in the same body, and `<[T]>::as_mut_ptr` and `core::slice::from_raw_parts_mut` are rejected.
4. **Unsupported core trait call**: `u32::from(u16)` (`core::convert::From<u16> for u32`) in `NarrowArena::prev`/`next` is refused (replacing it with `as u32` captures cleanly).
5. **Crate-wide scope with `#[derive(Clone)]`**: `--scope crate` refuses `<NarrowArena as Clone>::clone(&self)` because `&NarrowArena` is a reference to a struct containing a raw pointer; `--scope selected_unit` is required to omit `Clone::clone`.

### Scaling and kernel-reduction limits

- **Full loop size**: a raw-pointer-only extraction of the full `eliminate_narrow` loop captures into Profile v2, producing **140 basic blocks and 4,002 lines of `Captured.lean`**. Without loop-invariant automation or symbolic-execution tactics, proving the full loop by manual MIR stepping would require an order-of-magnitude larger proof and break on every register-allocation or branch-ordering tweak.
- **Heartbeat cliffs**: naive `{ f with ... }` record updates across 40–56 statement basic blocks and letting `rfl` reduce `truncateBits` on concrete `BitVec` literals hit the `200,000`-heartbeat cap immediately. Staying under `200,000` heartbeats required flattening `FrameState` constructor stepping in `ElimCore.lean` and routing scalar truncation through explicit arithmetic lemmas.

## 7. Can Anneal replace or reduce B5 review for kernels like this?

**Replace B5 review: no.** Even with an untainted Tier-1 receipt and 5,600 lines of zero-`sorry` Lean, the verified artifact leaves the hardest B5 questions outside the proof boundary:

- correspondence between the extracted `#![no_std]` crate and production `src/open/endpoint/out_scratch_flat.rs`,
- the outer `eliminate_narrow` loop and `put_cold` establishing and maintaining the preconditions at every iteration,
- aliasing soundness under Stacked Borrows / Tree Borrows (unmodeled in Profile v2),
- functional equivalence against the reference implementation and malformed-input parity.

For PR #3724, the manual B5 audit (hand derivation of Invariant I, branch-by-branch equivalence, 70,000 differential cases, Miri under both Stacked and Tree Borrows, and 420 s of fuzzing) covered the real code and all of those risk dimensions in less time than authoring the extracted leaf proof alone.

**Reduce B5 review: not yet for hot loops, and only marginally for stable leaf kernels.** At `0.2.0-alpha.19`, a ~46x proof-to-code ratio, a ~9-minute verification cycle for 122 lines of Rust, and mandatory `#![no_std]` extraction make Anneal impractical for actively iterated hot loops in `mibz2`. The one niche where it could pay back today is a **small, frozen, `#![no_std]` pointer/bit-packing helper module** whose layout arithmetic is subtle and rarely changes—where machine-checked bounds and invariant preservation can turn repeat audits into a cached receipt check.

For Anneal to meaningfully offload B5 review across `mibz2`'s unsafe kernels, four upstream changes are needed:

1. **Direct capture of `std` crates and `&mut` structs holding slices/references**, plus slice-to-raw-pointer bridges (`as_mut_ptr`), so verification runs on unmodified `src/` with zero extraction gap.
2. **A verified aliasing model** (Profile v3 Tree Borrows) and locked Pass-2 correspondence for Profile v2/v3.
3. **Reusable MIR symbolic-execution tactics and loop-invariant automation** to bring the proof-to-code ratio down from ~46x toward ~2–5x and make multi-block hot loops tractable.
4. **In-source specification ergonomics** (including struct invariants) that track refactoring without manual AST index chasing.

## 8. Receipt coverage, `Expected.claim`, and parked loop-proof plan

*Scope settled: the outer `eliminate_narrow` loop proof is parked here as a starting specification for a future attempt.*

### Receipt coverage (`receipt.json`, `5507ed396`)

- **Verdict and scope**: `selected_unit_verified [QUALIFIED]` (`correspondence=inapplicable`), `scope.kind = "selected_unit"`, `taint_reasons = []`, sandbox `linux_bwrap` (`ExecSeal` Tier 1), multi-kernel replay `passed=con-ron` (`6,950` declarations, `0` `sorry`, axioms `[Classical.choice, Quot.sound, propext]`).
- **Crate census (`31` items in `elim_narrow_anneal`)**:
  - **11 / 20 required bodies verified (`selected: true`)**:
    - `body_0` (`def_id: 8`): `NarrowArena::half`
    - `body_1` (`def_id: 9`): `NarrowArena::prev`
    - `body_2` (`def_id: 10`): `NarrowArena::next`
    - `body_3` (`def_id: 11`): `NarrowArena::set_prev`
    - `body_4` (`def_id: 12`): `NarrowArena::set_next`
    - `body_5` (`def_id: 13`): `NarrowArena::width`
    - `body_6` (`def_id: 14`): `NarrowArena::set_width`
    - `body_7` (`def_id: 15`): `NarrowArena::word`
    - `body_8` (`def_id: 16`): `NarrowArena::set_word`
    - `body_9` (`def_id: 17`): `inline_join`
    - `body_10` (`def_id: 22`): `flush_exit`
  - **9 required bodies unverified (`selected: false`)**: 4 module constants (`INLINE`, `NARROW_NODES`, `FLAT_SPACE`, `FLAT_MASK`), 4 anonymous array-length constants (`inline_join::{constant#0..3}`), and `<NarrowArena as core::clone::Clone>::clone` (omitted because `&NarrowArena` is refused by Profile v2).
  - **5 required owners unverified (`selected: false`)**: `NarrowArena` struct, inherent `impl NarrowArena`, `impl TrivialClone for NarrowArena`, `impl Clone for NarrowArena`, `impl Copy for NarrowArena`.
  - **6 non-required items**: root mod, `extern crate core`, `{use#0}`, etc.
- **Deferred**: `["complete review-surface reporting", "source-to-deployed-binary correspondence"]`.

### Exact `Expected.claim`

Generated verbatim in `Expected.lean`:

```lean
namespace Expected
def claim : Prop :=
  _root_.Trusted.MirSemantics.UnitTheoremV2
    (_root_.Trusted.MirSemantics.CrateV2.mk _root_.Captured.program _root_.Spec.specs)
end Expected
```

Unfolding `UnitTheoremV2` and `Spec.specs = ⟨Spec.safetyPre, Spec.property⟩`, `Expected.claim` asserts:

1. `Captured.program.scope = .unit`;
2. static admissibility and `BodyVerifiedWithCallSafetyV2` for each of the 11 bodies (`body_0`–`body_10`) under `Spec.safetyPre` (UB-freedom, non-panic, and `CallSiteSafetyV2` for `flush_exit`'s internal calls to `set_prev` and `set_width`); and
3. `Spec.property Captured.program`, the 11-way conjunction `halfPost ∧ linkReadPost 1 ∧ linkReadPost 2 ∧ linkWritePost 3 ∧ linkWritePost 4 ∧ widthPost ∧ setWidthPost ∧ wordPost ∧ setWordPost ∧ inlineJoinPost ∧ flushExitPost`.

This covers **only the eleven helpers**: `NarrowArenaInv` and `TapeInv` each quantify over `limit` independently per helper, and `eliminate_narrow` is outside the verified unit.

### Parked loop-proof plan for `eliminate_narrow`

A future attempt to prove `eliminate_narrow`'s `while left != 0 && !failed` loop end-to-end needs three components on top of the 11 helpers:

- **A. Coupled loop invariant with disjoint allocations and one shared `limit`**:
  - Two distinct live mutable allocations (`a.allocId ≠ v.allocId`), providing the frame property that arena stores preserve `TapeInv` and tape writes preserve `NarrowArenaInv`.
  - One shared `limit` (with `limit < FLAT_SPACE = 2^19`, `1 <= nodes <= 65536`, `4 * nodes <= a_len`, `limit + 32 <= len`) carried across both `NarrowArenaInv mem a nodes limit` and `TapeInv mem v len limit stop`. (If ruling out panics inside `put_cold` on long/`FLAT_ESC` words rather than only UB-freedom, strengthen the arena-word invariant so every non-zero word's payload—and 4-byte length prefix at `p - 4..p` for `FLAT_ESC`—lies inside `v[..stop]`.)
  - Loop-carried register invariants: `x < nodes`, `y < nodes`, `wx & FLAT_MASK <= limit`, and `wy & FLAT_MASK <= limit` (seeded from `a.prev(0, _)` and `a.word(_)` at entry and maintained across all four step branches `x == y`, `aw < bw`, `aw > bw`, `aw == bw`).
  - Termination and exit: `w = aw.min(bw)` with `if w.wrapping_sub(1) >= left { break; }` implies `1 <= w <= left`, so `left -= w` strictly decreases `left` without underflow; on exit the invariant directly discharges `flush_exit(a, x, y, aw, bw)`, while the post-loop `step_out_of_range()` branch requires either `EffectMaskV2` permitting unwind or a stronger well-formed-list invariant proving `left == 0 || failed`.
- **B. Inline branch (`m <= INLINE && n <= INLINE && end <= limit`) discharging `inline_join`'s preconditions**:
  - From `wx, wy : u32`, `m = wx >> 19 <= 8191` and `n = wy >> 19 <= 8191`; together with `p = stop <= limit < 2^19`, `end = p + m + n` cannot wrap `usize`, so `end <= limit` gives the mathematical bound `stop + m + n <= limit`.
  - `m <= INLINE` and `n <= INLINE` give the two length bounds directly; `wx & FLAT_MASK <= limit` and `wy & FLAT_MASK <= limit` come from the coupled shared-`limit` loop invariant; `TapeInv mem v len limit stop` comes from the loop invariant.
  - `inlineJoinPost` returns `(word, end)` with `end <= limit`, `TapeInv mem' v len limit end`, and (since `stop <= limit < FLAT_SPACE`) `word & FLAT_MASK = p = stop <= limit`. Together with `a.allocId ≠ v.allocId` framing `NarrowArenaInv`, this re-establishes the preconditions of `a.set_word` and the loop invariant for the next iteration.
- **C. Handling `put_cold` separately**:
  - `put_cold` reconstructs `FlatSlice { v: slice::from_raw_parts_mut(v, len), ... }` and calls `FlatSlice::put`, both refused by Profile v2 (`from_raw_parts_mut`, `&mut FlatSlice`), while bare `--assume-stub` faults with `.unsupported` inside `UnitTheoremV2`.
  - Two routes exist: (1) verify `put_cold` as a separate compositional contract via Anneal's `MirEnvelope`/`Link` mechanism (assuming `TapeInv mem v len limit stop` and `a.allocId ≠ v.allocId`, guaranteeing `TapeInv mem' v len limit s`, `a` untouched, and `word & FLAT_MASK <= limit`), or (2) rewrite `FlatSlice::put`'s slice operations into raw-pointer byte copies in the `#![no_std]` crate so `put_cold` is verified inside the same Profile v2 unit. In either case, the non-aliasing obligation of `from_raw_parts_mut(v, len)` stays outside Profile v2 until an aliasing model (Tree Borrows / Profile v3) is supported.

## 9. Full `eliminate_narrow` loop proof (Plans A–C) and `WordIET` bridge statement

*Research branch updated at `ad6bd04c0` (`research/anneal-elimination-chain-v6`). **Scope note:** elimination-chain V6 is **not** in `master`'s `src/` (PR #3724 received a `STOP` verdict on the i9 and merged with no `src/` change), so this proof covers shipped code only if V6 merges.*

### What was proved

Extending the `#![no_std]` raw-pointer extraction `elim_narrow_anneal` (`research/explorations/elimination-chain-production/anneal/src/lib.rs`) to include `put_cold_raw`, `join_word`, the four branch helpers (`step_same_node`, `step_aw_lt_bw`, `step_aw_gt_bw`, `step_aw_eq_bw`), and the full `eliminate_narrow_raw` loop, Anneal verified all **18/18** callable bodies (`body_0`–`body_17`) under `UnitTheoremV2` with `0` `sorry`, `0` custom axioms, and `set_option maxHeartbeats 200000` in every module:

- **Plan A — Coupled loop invariant and `step_out_of_range()` unreachability theorem (`Spec.lean`, `ElimLoop.lean`, `Proof.lean`)**:
  - `CoupledInv` couples the arena and tape through disjoint live allocations (`a.allocId ≠ v.allocId`), one shared `limit < FLAT_SPACE` (`524288`), `NarrowArenaInv`, `TapeInv`, `ArenaWordsValid` (`WordInTape` for every node's encoded word, including the 4-byte `FLAT_ESC` length prefix at `off - 4..off` inside `v[..stop]`), valid cursors `x < nodes` and `y < nodes`, and `left` as the strictly decreasing strong-induction measure.
  - `ElimListsInv` (factored into `ElimLoop.lean`) maintains that every active node in `1..nodes` has positive logical width (`w > 0`), both side-0 and side-1 cyclic lists are duplicate-free permutations of the same active node set, and each list splits into prefix `P` (width sum `m`) and active suffix `Q` (width sum `left`, total `m + left`). From this, `elimLists_step_bounds` proves **`0 < w ∧ w ≤ left`** at every loop head with `left > 0`, so `w.wrapping_sub(1) < left` always holds, the early `break` is never taken on valid input, the loop exits only with `left' = 0 ∨ failed' = true`, and the post-loop `step_out_of_range()` (`panicAbort`) branch is proved **unreachable** (relevant because `mibz2`'s sequential decode path does not catch panics).
  - Loop preservation is factored into four named per-branch lemmas (`coupled_preserve_same_node`, `coupled_preserve_aw_lt_bw`, `coupled_preserve_aw_gt_bw`, `coupled_preserve_aw_eq_bw`), composed into `elim_loop_iter`, `elim_loop_run` (strong induction on `left`), `elim_loop_exit` (discharging `flush_exit`), and `body17_summary`.
- **Plan B — Inline branch discharging `inline_join` (`ElimSteps.lean`, `join_word`, `body_12`)**:
  - On the fast path `m <= INLINE && n <= INLINE && end <= limit`, `body12_summary` proves `stop + m + n` does not wrap `usize`, discharges `inline_join`'s `CallSiteSafetyV2` precondition from the shared `limit` and `WordInTape` invariants, and re-establishes `TapeInv`, `WordInTape` for the new word, and `TapeOnlyAfterStop` (framing existing tape bytes before `stop`).
- **Plan C — `put_cold_raw` raw-pointer rewrite (`ElimSteps.lean`, `body_11`)**:
  - Rewrote `FlatSlice::put` into straight-line raw-pointer operations (`core::ptr::read_unaligned`, `core::ptr::write_unaligned`, `core::ptr::copy`) inside the same Profile v2 unit rather than using an external contract stub. Proved UB-freedom, non-panic, `TapeInv`, `WordInTape` (for both inline and `FLAT_ESC` length-prefixed words), and `TapeOnlyAfterStop` across both the overflow (`failed = true`) and write paths.
- **Statement-only `WordIET` bridge (`proof/Bridge.lean`, excluded from `request.json`)**:
  - Separate file clearly marked **statement only (unproved, with `sorry`)** and not imported by `Proof.lean`, so `receipt.json` stays `0` `sorry` and untainted.
  - Defines `ArenaRepresentsWordIET` mapping the arena's cyclic side-0/side-1 links, active widths, and tape-backed words (`decodeTapeWord`) to a `WordIET` state (matching `research/lean-bwt/LeanBwt/Elimination.lean`), states `wordIET_step_four_branches` and `step_totalWidth`, and states `eliminate_narrow_iter_refines_wordIET_step` asserting that one non-failing loop iteration performs one `WordIET.step` across all four branches (`x = y`, `aw < bw`, `bw < aw`, `aw = bw`). Typechecks standalone with only the 3 intended `sorry` warnings.

### Sizes

| File | Lines | Bytes | Role |
|---|---:|---:|---|
| `src/lib.rs` | 371 | 11,966 | Raw-pointer `#![no_std]` extraction (18 verified functions) |
| `proof/request.json` | 49 | 1,405 | Anneal verification request (18 roots, 6 Lean modules) |
| `proof/Spec.lean` | 641 | 26,735 | Type invariants, `CoupledInv`, `ElimListsInv`, all 18 specs |
| `proof/ElimCore.lean` | 2,257 | 116,749 | Shared memory, frame, `WordInTape`, and arithmetic lemmas |
| `proof/ElimLoop.lean` | 2,944 | 151,853 | List-width invariant (`ElimListsInv`) and 4-branch preservation |
| `proof/ElimHelpers.lean` | 4,587 | 244,165 | Proofs for `body_0`–`body_10` (arena accessors, `inline_join`, `flush_exit`) |
| `proof/ElimSteps.lean` | 3,697 | 296,231 | Proofs for `body_11`–`body_16` (`put_cold_raw`, `join_word`, 4 step helpers) |
| `proof/Proof.lean` | 2,201 | 204,222 | `body_17` (`eliminate_narrow_raw`), `all_bodies_verified`, `Proof.verify` |
| **Verified Lean total** | **16,327** | **1,039,955** | **44.0x** Rust extraction lines (`0` `sorry`, `maxHeartbeats 200000`) |
| `proof/Bridge.lean` | 301 | 13,429 | Statement-only `WordIET` refinement bridge (`3` `sorry`, outside request) |

### Verification time and memory note

Running `cargo anneal verify` with default Lean memory (`-M2048`) elaborated all six Lean modules cleanly inside `linux_bwrap`, then hit Lean's default 2048 MiB interpreter cap during the `audit` phase (total compiled `.olean` + `.olean.private` footprint was ~113 MiB). Passing `--lean-memory-mb 6144 --max-inspector-output-bytes 268435456 --child-timeout-secs 900` (none of which taint the receipt) completed untainted in **18m 47.9s** (`1,127,533 ms` wall clock across 22 single-threaded `linux_bwrap` subprocesses):

| Phase | Time (ms) | Share |
|---|---:|---:|
| Capture (`rustc` MIR extraction) | 2,655 | 0.2% |
| Headers + spec preflight | 4,673 | 0.4% |
| Lean elaboration (`Spec`..`Proof`, `-j1`) | 693,484 | 61.5% |
| Proof / expected NDJSON export | 111,975 | 9.9% |
| Trusted boundary audit (`TrustedBoundaryEntry`) | 207,069 | 18.4% |
| Independent kernel replay (`con-ron`, 7,890 decls) | 61,827 | 5.5% |
| Other orchestration / pin checks | 45,850 | 4.1% |
| **Total** | **1,127,533** | **100%** |

### Receipt (`receipt.json`, `ad6bd04c0`)

- **Branch & commit**: `research/anneal-elimination-chain-v6` at `ad6bd04c06062521ff2571cbf2544fb714f10ca6`.
- **Receipt SHA-256**: `9cc652baa60e03e966d8bd85d8a04f3f2fb9a47f6dc5bfbda1d45ec71f7a8d05`.
- **Verdict & assurance**: `selected_unit_verified [QUALIFIED]` (`correspondence=inapplicable`), `taint_reasons = []` (**untainted**), containment `linux_bwrap` (`ExecSeal` Tier 1), multi-kernel replay `passed=con-ron` (`7,890` replayed declarations, `0` `sorry`, axioms `[Classical.choice, Quot.sound, propext]`).
- **Digests**: `request=39a8d0a85987`, `capture=6ba40c08b516`, `capture_bin=b6142a33b781`, `model=b177c9e8b7f5`, `specification=debbe53cecc8`.
- **Coverage**: `18/28` required crate bodies verified (all 18 callable functions `body_0`–`body_17`, including `put_cold_raw`, `join_word`, the four step helpers, and `eliminate_narrow_raw`); the remaining `10` unselected required bodies are 5 module constants (`INLINE`, `NARROW_NODES`, `FLAT_SPACE`, `FLAT_MASK`, `FLAT_ESC`), 4 anonymous array-length constants (`inline_join::{constant#0..3}`), and `<NarrowArena as Clone>::clone`, plus 5 struct/impl owners (`39` census items total).

## 10. Proved `WordIET` refinement bridge and loop-level `elimToWidth` consequence

*Anneal proof branch updated at `c0ead177d` (`research/anneal-elimination-chain-v6`); `lean-bwt` equivalence proof added on `master` under `research/lean-bwt/LeanBwt/`. **Scope note:** this proof covers **V6's extracted `#![no_std]` copy** (`research/explorations/elimination-chain-production/anneal/src/lib.rs`, extracted from `src/open/endpoint/out_scratch_flat.rs` in PR #3724), not `master`'s `src/`.*

### Crossing the Anneal ↔ `lean-bwt` toolchain gap

Anneal's verification sandbox forbids Mathlib (and currently runs Lean `4.35.0` with no external Lake dependencies), whereas `research/lean-bwt` builds on Mathlib under Lean `4.37.1` (`Equiv.Perm`, `Finset`, `List.Nodup`, `WordIET.Represents`). Three options exist for crossing that gap:

1. **Rewrite `lean-bwt`'s `WordIET` / `Represents` theory without Mathlib** — duplicates cycle-permutation, `Finset`, and `List.Nodup` proofs across two trees.
2. **Trust an unproved side-by-side translation by inspection** — leaves a formal gap between Anneal's specification and `lean-bwt`'s mathematical model.
3. **Byte-identical Mathlib-free mirror seam (`WordIETMirror.lean`) + Mathlib equivalence proof (`AnnealBridge.lean`)** *(chosen)* — isolate the exact discrete state machine (`WordIET`, `WordIET.step`, `WordIET.elimLoop`, `WordIET.elimToWidth`, `WordIET.totalWidth`, `WordIET.WellFormed`) into a 140-line, zero-dependency Lean file importing only `Init.Prelude`, `Init.Data.List.Basic`, and `Init.Data.UInt.Basic`.

We chose Option 3 because the seam is minimal (`140` lines, `5,200` bytes), cryptographically pinned inside Anneal's receipt on one side, and mechanically proved equivalent to Mathlib's `WordIET` on the other:

- **Anneal side (`proof/WordIETMirror.lean` on `research/anneal-elimination-chain-v6`)**: registered with `"role": "specification"` in `proof/request.json`, so Anneal binds its exact SHA-256 (`15228800904b040890710bc9dbe469022c8d2a16228664839a668c596a133070`) verbatim into `receipt.json` (`Spec.specs`, 2 spec modules, `specification=fd0691931f09`).
- **`lean-bwt` side (`research/lean-bwt/LeanBwt/WordIETMirror.lean` + `LeanBwt/AnnealBridge.lean`)**: holds the **byte-for-byte identical** `WordIETMirror.lean` (verified by `sha256sum`) and proves in `LeanBwt.AnnealBridge` (`366` lines, `lake build` with `0` `sorry`, axioms `[propext, Classical.choice, Quot.sound]`):
  - `toWordIET_step`: `toWordIET st.step = (toWordIET st).step`
  - `toWordIET_elimToWidth`: `toWordIET (st.elimToWidth target) = (toWordIET st).elimToWidth target`
  - `mirror_step_represents`: if `toWordIET st` represents `(π, L)`, then `toWordIET st.step` represents `(π, L)` (via `WordIET.step_represents`)
  - `mirror_elimToWidth_represents`: if `toWordIET st` represents `(π, L)`, then `toWordIET (st.elimToWidth target)` represents `(π, L)` (via `WordIET.elimToWidth_represents`).

The only cross-toolchain check required across Lean `4.35.0` and `4.37.1` is confirming that the two copies of `WordIETMirror.lean` share the exact SHA-256 recorded in `receipt.json`.

### What was proved on the Anneal side

All three `sorry`s from Section 9's `Bridge.lean` were discharged, `Bridge` was added to `proof/request.json` and imported by `Proof.lean`, and the loop-level `elimToWidth` refinement was conjoined into `Spec.property` (`Expected.claim`):

- **Tape byte-concatenation refinements (`ElimCore.lean`, `ElimHelpers.lean`, `ElimSteps.lean`)**:
  - Added `tapeOnlyAfterStop_preserves_decodeTapeWord` in `ElimCore.lean`, exact concatenated byte-slice postconditions in `ElimHelpers.lean::inline_join_exec`, and exact concatenated byte-slice postconditions in `ElimSteps.lean::put_cold_raw_exec` and `join_word_exec` (covering both inline `m + n < FLAT_ESC` and cold `FLAT_ESC` length-prefixed words), plus exact cursor link/width postconditions in `ElimHelpers.lean::flush_exit_exec`.
- **All three `Bridge.lean` `sorry`s discharged (`0` `sorry`, `maxHeartbeats 200000`)**:
  - `Bridge.wordIET_step_four_branches` (axioms `[propext, Quot.sound]`): characterizes `WordIETMirror.WordIET.step` across all four branches (`x = y`, `aw < bw`, `bw < aw`, `aw = bw`).
  - `Bridge.step_totalWidth` (axioms `[propext, Quot.sound]`): proves `st.step.totalWidth = st.totalWidth - min (st.width x) (st.width y)` for every well-formed positive-width state.
  - `Bridge.eliminate_narrow_iter_refines_wordIET_step` (axioms `[propext, Classical.choice, Quot.sound]`): proves that one non-failing loop iteration of `eliminate_narrow_raw` preserves `Spec.ArenaRepresentsWordIET` and advances the represented `WordIET` state by exactly `st.step` across all four branches (`x = y`, `aw < bw`, `bw < aw`, `aw = bw`).
- **Loop-level `elimToWidth` consequence (`Bridge.lean`, `Spec.lean`, `Proof.lean`)**:
  - `Bridge.eliminate_narrow_run_refines_elimToWidth`: by strong induction on `left`, any non-failing run of the `eliminate_narrow_raw` loop starting from a state satisfying `ArenaRepresentsWordIET` for `st` (with `st.totalWidth = m + left`) exits the loop at `bb31` with an arena and loop registers satisfying `ArenaRepresentsWordIET` for `st.elimToWidth m`.
  - `Spec.elimLoopBridgePost` (inside `Spec.property` / `Expected.claim`, proved via `Bridge.arenaRep_flush_exit`, `Bridge.arenaFlushedRep_extractCaller`, and `Bridge.body17_summary` in `Proof.verify`): when `eliminate_narrow_raw` returns `(left', taken', stop', failed')` with `failed' = false` after running `flush_exit`, the caller's arena and tape allocations satisfy `Spec.ArenaFlushedRepresentsWordIET` for `st.elimToWidth m` — every active node's cyclic side-0/side-1 links, widths, and decoded tape byte slices match `st.elimToWidth m`.

### Sizes and ratio vs. 44.0x

| File | Lines | Bytes | Role |
|---|---:|---:|---|
| `src/lib.rs` | 371 | 11,966 | Raw-pointer `#![no_std]` extraction (18 verified functions) |
| `proof/request.json` | 51 | 1,567 | Anneal verification request (18 roots, 8 Lean modules: 2 spec + 6 proof) |
| `proof/WordIETMirror.lean` | 140 | 5,200 | Mathlib-free `WordIET` mirror (`role: specification`, hashed in receipt) |
| `proof/Spec.lean` | 747 | 32,046 | Invariants, `ArenaRepresentsWordIET`, `ArenaFlushedRepresentsWordIET`, `elimLoopBridgePost` |
| `proof/ElimCore.lean` | 2,457 | 125,854 | Shared memory, frame, `WordInTape`, `decodeTapeWord` preservation |
| `proof/ElimLoop.lean` | 2,944 | 151,853 | List-width invariant (`ElimListsInv`) and 4-branch preservation |
| `proof/ElimHelpers.lean` | 4,730 | 253,484 | Proofs for `body_0`–`body_10`, `inline_join` byte concat, `flush_exit` exact postconditions |
| `proof/ElimSteps.lean` | 3,824 | 303,944 | Proofs for `body_11`–`body_16`, `put_cold_raw` and `join_word` byte concat |
| `proof/Bridge.lean` | 3,990 | 306,137 | 4-branch `WordIET.step` refinement, `elimToWidth` loop induction, `flush_exit` bridge, `body17_summary` |
| `proof/Proof.lean` | 309 | 20,409 | Top-level `all_bodies_verified` and `Proof.verify : Expected.claim` |
| **Verified Anneal Lean total** | **19,141** | **1,198,927** | **51.6x** Rust extraction lines (up from **44.0x** / 16,327 lines; `0` `sorry`) |
| `research/lean-bwt/LeanBwt/AnnealBridge.lean` | 366 | 16,093 | Mathlib equivalence (`toWordIET_step`, `toWordIET_elimToWidth`, `Represents` bridge) |
| **Combined non-duplicated Lean total** | **19,507** | **1,215,020** | **52.6x** Rust extraction lines (`+3,180` lines / `+8.6x` over Section 9's safety-only proof) |

*(Note: `research/lean-bwt/LeanBwt/WordIETMirror.lean` is the exact byte-identical copy of `proof/WordIETMirror.lean` and is counted once in the combined total; `Proof.lean` shrank from 2,201 to 309 lines because `body_17`'s coupled + bridge loop induction was consolidated into `Bridge.lean`.)*

### Verification time and `con-ron` fuel note

Running `cargo anneal verify --request proof/request.json --receipt-out receipt.json --lean-memory-mb 6144 --max-inspector-output-bytes 268435456 --child-timeout-secs 900` completed untainted in **19m 31.1s** (`1,171,068 ms` across 24 single-threaded `linux_bwrap` subprocesses) — **+43.5s (+3.9%)** over Section 9's `18m 47.9s`:

| Phase | Section 9 (ms) | Section 10 (ms) | Share | Delta |
|---|---:|---:|---:|---:|
| Capture (`rustc` MIR extraction) | 2,655 | 2,764 | 0.2% | +109 |
| Headers + spec preflight | 4,673 | 5,499 | 0.5% | +826 |
| Lean elaboration (`-j1`, 6 → 8 modules) | 693,484 | 710,693 | 60.7% | +17,209 |
| Proof / expected NDJSON export | 111,975 | 117,175 | 10.0% | +5,200 |
| Trusted boundary audit (`TrustedBoundaryEntry`) | 207,069 | 227,382 | 19.4% | +20,313 |
| Independent kernel replay (`con-ron`, 7,890 → 8,104 decls) | 61,827 | 60,633 | 5.2% | -1,194 |
| Other orchestration / pin checks | 45,850 | 46,922 | 4.0% | +1,072 |
| **Total** | **1,127,533** (`18m 47.9s`) | **1,171,068** (`19m 31.1s`) | **100%** | **+43,535 (+3.9%)** |

An initial `cargo anneal verify` run passed elaboration, export, and trusted boundary audit, then hit `con-ron: error: fuel exhausted: whnfCore` at declaration 6,698 (`inline_join_exec._proof_11`). The culprit was two `omega` sub-proofs (`ElimHelpers.lean` and `ElimSteps.lean`) deducing `a = 0` from `a * 524288 + b = 0`; replacing both with `Nat.mul_eq_zero.mp (Nat.add_eq_zero_iff.mp h).1` and `cases` eliminated the large-multiplier reduction, after which `con-ron` replayed all `8,104` declarations in `60.6s`.

### Receipt (`receipt.json`, `c0ead177d`)

- **Branch & commit**: `research/anneal-elimination-chain-v6` at `c0ead177d9d876f5e3b97d5b10f100faf3d9ad42`.
- **Receipt SHA-256**: `9f031a35a61df34ab000e97476e4b4bed6aa62899231947fe3127ffa191d5e11`.
- **Mirror SHA-256 (pinned in receipt & `lean-bwt`)**: `15228800904b040890710bc9dbe469022c8d2a16228664839a668c596a133070`.
- **Verdict & assurance**: `selected_unit_verified [QUALIFIED]` (`correspondence=inapplicable`), `taint_reasons = []` (**untainted**), containment `linux_bwrap` (`ExecSeal` Tier 1), multi-kernel replay `passed=con-ron` (`8,104` replayed declarations, `0` `sorry`, axioms `[Classical.choice, Quot.sound, propext]`).
- **Digests**: `request=558793ed20ba`, `capture=b03cfac8fadf`, `capture_bin=b6142a33b781`, `model=b177c9e8b7f5`, `specification=fd0691931f09`.
- **Coverage**: `18/28` required crate bodies verified (all 18 callable functions `body_0`–`body_17`, now including `Spec.elimLoopBridgePost` inside `Expected.claim`).

### Scope: V6's extracted copy vs. covering `src/` after V6b's i9 readback

This proof covers **V6's extracted `#![no_std]` copy** (`research/explorations/elimination-chain-production/anneal/src/lib.rs`, extracted from `src/open/endpoint/out_scratch_flat.rs` in PR #3724). Meanwhile, V6b (PR #3747, `v6-in-context`; i9 readback landed in PR #3764, evidence `867786a1`, verdict **KEEP** with the `src/` merge decision in `needs_louis`) keeps `eliminate_narrow` and all four branch helpers identical to V6 and changes only `FlatSliceElim::node()` to replace `self.a[at..at + L::STRIDE - 2].fill(0)` (which lowered to ~1.8M libc `memset` calls per decode) with direct zero stores (`self.a[at] = 0; self.a[at + 1] = 0;`, plus `at + 2`/`at + 3` when `STRIDE == 6`).

If V6b merges into `src/`, extending this proof from V6's extracted copy to production `src/` would require three pieces:

1. **Arena construction and output readback outside the loop**: verify `FlatSliceElim::node()` (with V6b's direct-store zeroing), `append_to`, `close`, and `init` — establishing `CoupledInv`, `ElimListsInv`, and the initial `ArenaRepresentsWordIET` from the BWT/LF cycle representation — plus the post-loop output readback that extracts the surviving cyclic word(s) from the flushed arena and tape.
2. **Eliminating the manual `#![no_std]` extraction gap**: either upstream Anneal support for `std`/workspace dependencies, `&mut FlatSliceElim`/`&mut FlatSlice` slice-to-raw-pointer bridges (`slice::from_raw_parts_mut`, `as_mut_ptr`), and generic layout trait items (`L::STRIDE`, `From<u16>`), or factoring `eliminate_narrow_raw` and its helpers into a shared `#![no_std]` submodule compiled verbatim by both `mibz2` and Anneal so the verified MIR comes directly from the shipped source file.
3. **Aliasing and correspondence closure**: Profile v3 aliasing semantics (Stacked or Tree Borrows) to discharge the raw-pointer provenance and disjointness assumptions across `from_raw_parts_mut` and `&mut` arena/tape borrows, together with locked Pass-2 source-to-binary correspondence for Profile v2/v3 captures.
