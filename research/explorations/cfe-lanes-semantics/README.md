# Formal Semantics & Differential Verification of Multi-Lane Huffman Decoding (`cfe-lanes-semantics`)

Independent proof-driven investigation of the two- and three-lane Huffman decoder and bit-reservoir synchronization in
`research/explorations/compressed-front-end/lanes/` (`src/lanes.rs`, `src/lanes.s`, `src/three.s`) versus shipped
`src/bits.rs`, `src/huff.rs`, and `src/block.rs`, starting from `claude/quirky-hopper-j5ap9r` at
`7b5b542af55e21259bc3ed1a32a6458c2fac17c0`.

Zero production files (`src/`, `research/explorations/compressed-front-end/`, `master`, `claude/quirky-hopper-j5ap9r`) were modified.

## Summary of Results

1. **Pure core Lean 4 v4.37.1 proof suite (zero Mathlib, zero `sorry`, zero custom axioms):**
   42 machine-checked theorems across 5 modules (`lean/CfeLanes/*.lean`), built cleanly in 15 jobs with zero warnings;
   `#print axioms` in `lean/Axioms.lean` confirms every theorem uses only standard axioms (`propext`, `Classical.choice`, `Quot.sound`).
   Exact output captured in [`lean-verify.txt`](lean-verify.txt).
2. **Rust semantic twin & real-corpus differential audit:**
   6/6 test suites pass (`twin/tests/semantic_twin.rs`), mirroring every Lean definition 1:1.
   Across all **675 real bzip2 blocks** in `wikidata.bz2`, `text.bz2`, `cargo.bz2`, and `librustc_driver.bz2`
   (**148,041,639 symbols**, **56,335 symbol-256 occurrences**, **5,823,619 `ValidBuf` checks**):
   - **0 `ValidBuf` failures**, **0 mismatches** vs shipped `mibz2::cfe::Stage` across `one` (675, `asked=0`), `two` (672), `three` (669), and **6,283 tail-truncation cases** (`36` sound-to-shipped, `0` delegated sound, `6,247` refused alike).
   - **Exact tightness confirmed empirically:** the worst-case Lean bound `k = 53` at Step 3 peek (leaving *exactly* 10 valid bits in the 63-bit reservoir) is **actually reached on real production data**: `text.bz2` (4×), `cargo.bz2` (1×), and `librustc_driver.bz2` (1×); `wikidata.bz2` reaches `k = 52` (3×).
   Exact output captured in [`twin-results.txt`](twin-results.txt).

## Key Formalized Invariants & Theorems

### 1. Bitstream & Reservoir Equivalence (`lean/CfeLanes/BitStream.lean`)
- **`ValidBuf s inp k buf`**: single invariant covering both `go` (where bits `r..k` already overlap the next stream byte `[inp..inp+8]`) and `RUNEND` (where bits `0..k` are strictly `0`), requiring `k ≤ 63`, `63 ≤ 8 * inp + k`, exact bits strictly above `k`, and either `0` or the exact stream bit at or below `k`.
- **`validBuf_peek_ext`**, **`validBuf_root10_eq`**, **`validBuf_sub_bit`**: any two `ValidBuf` states at the same `laneBitPos inp k = 8 * inp + k - 63` produce identical top-`n` lookups (`n ≤ 63 - k`), identical 10-bit root indices (`k ≤ 53`), and identical `d`-bit second-level offsets (`1 ≤ d ≤ 10`, `k ≤ 43`).
- **`lane_matches_shipped_peek`**, **`shippedRefill_spec`**, **`shippedSkip_spec`**: exact bit-level agreement between `(inp, k, buf)` and shipped `src/bits.rs` `Reg`.

### 2. Packed 64-bit `acc` Register Identities (`lean/CfeLanes/PackedAcc.lean`)
Formalizes `packAcc place k = BitVec.ofInt 64 (place * 64 + k)` for every x86-64 operation in `lanes.s` and `three.s`:
- `packAcc_and_63` (`and acc, 63 = k`)
- `packAcc_andn_neg1_low6` (`andn rbx, acc, -1` mod 64 = `63 - k`)
- `packAcc_rorx3_and7` (`rorx ebx, accd, 3; and ebx, 7 = k / 8`)
- `packAcc_and_neg57` (`and acc, -57 = packAcc place (k % 8)`, valid for negative and non-negative `place`)
- `packAcc_sarx_6` (`sarx rbx, acc, 6 = place`)
- `packAcc_isNeg` (`test acc, acc; js` iff `place < 0`)
- `packAcc_add` & `packAcc_add_carry_iff` (unsigned `CF = 1` iff `place + nsym ≥ 0`, with zero bit-5→bit-6 carry when `k + bits < 64`)
- `packAcc_sub_syms`, `packAcc_runend_sub_k`, `packAcc_surplus_lt_64`, `packAcc_surplus_lt_128`, `packAcc_odd_256`.

### 3. Reservoir Transitions, Tight `k`-Budget & Counterexample (`lean/CfeLanes/Reservoir.lean`)
- **`laneGo_spec`**: `go` establishes `ValidBuf`, `laneBitPos = pos`, and `7 ≤ k ≤ 14`.
- **`laneShift_preserves`**: `shlx buf, buf, len` preserves `ValidBuf` and advances `laneBitPos` by `len`.
- **`laneRefill_spec`**: `REFILL` / `REFILL3` upgrades `ValidBuf` to `ExactBuf` (all 64 bits exact), preserves `laneBitPos`, advances `inp` monotonically, and reduces `k` to `k % 8 ≤ 7`.
- **`laneRunEndReload_spec`**: `RUNEND` reload (`add buf, buf; shlx buf, buf, k_new` from `[inp - 8]`) establishes `ValidBuf` with bits `0..k_new` strictly zero.
- **`batch_k_budget`**, **`go_k_within_batch_budget`**, **`odd_short_long_within_budget`**, **`odd_refill_within_63`**:
  - Batch entry `k ≤ 23` → step 0 `k ≤ 33` → step 1 `k ≤ 43` → step 2 `k ≤ 53` → step 3 peek has `63 - k ≥ 10` (tight!).
  - Post-step-3 `REFILL` leaves `k ≤ 7` (normal step 3 exits at `k ≤ 17`).
  - `ODD` enters at `k ≤ 7`; `len ∈ 11..16` (no refill) exits at `k ≤ 23`; `len ∈ 17..20` and `sym = 256` reach `k ≤ 27 ≤ 63` before `REFILL` and exit at `k ≤ 7`.
- **Tightness counterexample (`odd_len17_no_refill_counterexample`)**:
  If `cmp ebp, 64 + 17` (`lanes.s:115`, `three.s:118`) were relaxed by even 1 bit (to `64 + 18`, skipping refill for `len = 17`), then `k_odd = 7`, `len = 17`, followed by three 10-bit root lookups yields `k = 54`, leaving only **9 < 10 valid bits** at step 3 (and forcing bit 9 of the root index to `0` — concrete mismatch tested in `valid_buf_transitions_and_k53_tightness`).
- **`header_ensures_inp_ge_8`**, **`runend_inp_sub_8_safe`**: minimum valid bzip2 header is `192` bits (24 bytes), so `inp ≥ 31` initially and `inp - 8 ≥ 23` always.

### 4. `RUNEND` Giveback Exactness & `ODD` Safety (`lean/CfeLanes/RunEnd.lean`)
- **`runEndGiveback_exact`**: proves for all 6 valid carrying `(place, nsym)` pairs (`(-1,1)`, `(-1,2)`, `(-1,3)`, `(-2,2)`, `(-2,3)`, `(-3,3)`) that `bswap` + `neg/shl/shrx` + `cmovb 64/128` yields the exact sum of surplus symbols' code lengths, `gb ≤ bits ≤ k_after`, and `k_before ≤ k_after - gb ≤ 53`.
- **`odd_runend_giveback_zero`**: when `ODD` jumps to `RUNEND` (`lanes.s:120`, `three.s:124`), `surplus = 0` and `k_after ≤ 27 < 64`, so both `cmovb` fire and giveback is `0` regardless of `eax` (even with stale `eax` in `lanes.s`).
- **`runend_len_lookup_in_bounds`**: `len[al]` and `len[ah]` are always `< 256` before `cmovb`.

### 5. Multi-Lane Execution, Split/Cut & Safety (`lean/CfeLanes/LanesEquiv.lean`)
- **`split_restore_exact`** & **`mid_run_reentry_exact`**: `go`'s run splitting (`room < left`) and mid-run `cut` restoration (`y.go(y.at())` in `two`/`three`) conserve total remaining symbols and active table identically across arbitrary pause/resume/resplit sequences.
- **`disjoint_lane_commute`**: disjoint lane updates commute, so any 2- or 3-lane interleaving yields the same per-lane final state as `one`.
- **`root_entry_equiv_seq`**: multi-symbol root lookup plus `RUNEND` giveback matches sequential single-symbol decoding of the kept prefix identically.
- **`group_max_bytes_eq`**, **`assembly_guard_implies_go_bound`**, **`pos256_wrapping_sub_exact`**, **`store_u32_within_slack`**, **`three_lane2_recover_place`**:
  - `50 * 20 / 8 = 125` bytes/group; `RUNEND`'s `inp + syms * 4 ≤ end` (200 bytes/group) strictly implies `125` bytes/group.
  - `pos256`'s 32-bit truncated pointers recover exact `n < MAX_OUT = 900_100 < 2^32` via `wrapping_sub` even across a 4 GiB boundary.
  - `SLACK = 4` covers every 4-byte `STEP` store at `place < 0`.
  - `three.s:58` recovers `place ∈ {-3, -2, -1}` via 32-bit subtraction `rbx.truncate 32 - stop.truncate 32` even across a 4 GiB boundary.

## Real-Corpus Empirical Audit

Run via `CARGO_TARGET_DIR=.../target/cfe-twin cargo run --release --bin audit_corpora` (full output in [`twin-results.txt`](twin-results.txt)):

| Corpus | Blocks | Symbols | `pos256` | Syms/lookup | `ODD` 11..16 | `ODD` 17..20 | `sym256` | `ODD→RUNEND` | Max `k` (step3 peek) | `k=53` hits | `min(inp-8)` | `ValidBuf` checks / fails | ASM `1`/`2`/`3` mismatches |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata` | 431 | 24,978,868 | 0 | 2.046 | 170,098 | 0 | 0 | 1,881 | 52 | 0 (`k=52`: 3) | 34 | 648,955 / 0 | 0 / 0 / 0 |
| `text` | 35 | 16,799,970 | 0 | 2.055 | 174,553 | 727 | 0 | 2,167 | **53** | **4** | 2,798 | 1,257,417 / 0 | 0 / 0 / 0 |
| `cargo` | 39 | 19,874,469 | 15,225 | 1.365 | 599,447 | 10 | 15,225 | 8,849 | **53** | **1** | 1,577 | 1,860,419 / 0 | 0 / 0 / 0 |
| `librustc_driver` | 170 | 86,388,332 | 41,110 | 1.405 | 3,045,454 | 71 | 41,110 | 43,784 | **53** | **1** | 2,110 | 2,056,828 / 0 | 0 / 0 / 0 |

`RUNEND` surplus distribution (`[surplus=0, surplus=1, surplus=2]`):
- `wikidata`: `[89398, 69840, 27573]` (51.6% overshoot by 1–2 symbols)
- `text`: `[63735, 53154, 28081]` (56.0% overshoot)
- `cargo`: `[122001, 43148, 17847]` (33.3% overshoot)
- `librustc_driver`: `[459765, 201833, 84331]` (38.4% overshoot)

Exit counts matched identically between the instrumented twin and `cfe-lanes` assembly on every corpus:
- `wikidata`: `looked=429, guard=13, split=8, careful=2` (isolated splits: 67)
- `text`: `looked=34, guard=7, split=2, careful=1` (isolated splits: 48)
- `cargo`: `looked=38, guard=11, split=5, careful=1` (isolated splits: 43)
- `librustc_driver`: `looked=169, guard=12, split=7, careful=1` (isolated splits: 27)

## Concrete Integration & Safety Recommendations for the Join (`prices/J-join.md`)

1. **Freeze `cmp ebp, 64 + 17` and `SHIFT = 54` as invariant constants with compile-time/comment cross-references.**
   The `k ≤ 53` budget has **zero slack** and is attained on `text.bz2`, `cargo.bz2`, and `librustc_driver.bz2`. Any change to root width, batch unroll count (4 lookups), or `ODD` refill threshold invalidates `ValidBuf` and will silently corrupt real blocks.
2. **Preserve `head::read`'s `r.bit() ≤ d.len() * 8` and `inp ≥ 8` preconditions (especially if changing the header reader).**
   `RUNEND` reads `[inp - 8]` unconditionally without bounds checks; safety depends on the 192-bit minimum header length keeping `inp ≥ 31`. Any shortcut in `head.rs` that bypasses magic/mapping/tables/length parsing must still enforce `bit ≥ 64`.
3. **Preserve `SLACK = 4` on output buffers and `pos256` capacity when `h.alpha > 257`.**
   `STEP` stores 4 bytes unconditionally even for odd entries (`eax = 0` or `far`), and `ODD` `_256` stores 32-bit truncated pointers recovered via `wrapping_sub`. Note `alpha == 257` correctly sets `eob = 256` so `pos256` stays zero-sized.
4. **Always call `y.go(y.at())` on paused lanes in `two`/`three` (and keep `cut` restoration before any `careful` fallback).**
   If the join swaps a finished block for a new block inside the `two`/`three` loop instead of draining to `one`, the surviving lane's `cut` index and `acc` remain consistent *only* if `go` runs before re-entering assembly or `careful`.
5. **Minor observation on `_256` refill:**
   `lanes.s:129-139` and `three.s:133-141` jump unconditionally from `_256` to `_long` (`REFILL`) even when `len(256) ≤ 16`. Across `cargo` (15,225 `sym256`) and `librustc_driver` (41,110 `sym256`), guarding on `len(256) ≥ 17` would preserve `ValidBuf` (same proof as `odd_short_long_within_budget`) and skip refills for any `≤ 16`-bit symbol 256. (Not measured for cycle impact; `sym256` lengths were not split in this audit.)
6. **Delegation boundary:**
   Blocks whose header ends past EOF (`r.bit() > d.len() * 8`) are safely delegated to the shipped decoder (`End::Bad` → `Stage::read`), preserving shipped acceptance on zero-padded truncated headers and exact error/bit parity on damaged inputs.

## Scope & Limits

- Proofs model the exact instruction-level semantics of `lanes.s`, `three.s`, `lanes.rs`, and shipped `src/bits.rs` in pure core Lean 4; raw x86-64 machine-code bytes were not mechanically lifted into Lean, so equivalence between the assembly text and the Lean model is bridged by the line-by-line Rust twin and differential execution of the real `cfe_lane_one`/`cfe_lane_two`/`cfe_lane_three` binaries.
- Table construction, Kraft completeness, and malformed header parsing (`tables/`, `lanes/src/head.rs`, `lanes/src/tree.rs`) are intentionally outside this hold (owned by direction 2).
- No cycle timing or i9 measurement was performed; `syms/lookup` and refill/exit counts are structural, not wall-clock benchmarks.

## Reproducing

```bash
# From repository root (after: python3 research/explorations/compressed-front-end/shipped/make.py HEAD target/cfe-shipped/head)
cd research/explorations/cfe-lanes-semantics/lean
lake build && lake env lean Axioms.lean

cd ../../../..
CARGO_TARGET_DIR=$PWD/target/cfe-twin cargo test --release --manifest-path research/explorations/cfe-lanes-semantics/twin/Cargo.toml
CARGO_TARGET_DIR=$PWD/target/cfe-twin cargo run --release --manifest-path research/explorations/cfe-lanes-semantics/twin/Cargo.toml --bin audit_corpora
```
