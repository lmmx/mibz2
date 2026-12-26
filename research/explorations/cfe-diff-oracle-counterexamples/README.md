# Differential Oracle and Boundary/Cancellation Counterexamples for the Compressed-Data Front End

Investigation: `explore--cfe-diff-oracle-counterexamples`  
Mechanism: `cfe-differential-oracle-counterexamples`  
Base revision: `7b5b542af55e21259bc3ed1a32a6458c2fac17c0` (`claude/quirky-hopper-j5ap9r`)  
Research branch: `research/cfe-diff-oracle-counterexamples`  
Scope: pure core Lean 4.37.1 formal oracle (`lean/DiffOracle.lean`), Rust semantic twin and corpus audit crate (`twin/`), read-only against `src/`, `research/explorations/compressed-front-end/`, `master`, and `claude/quirky-hopper-j5ap9r`.

## Summary of Findings

This investigation audited the three new compressed-data front-end components (`lanes/`, `tables/`, `tables/with-lanes`, `kern/src/dense.rs`) and the frozen join specification (`prices/J-join.md`) against the shipped decoder (`src/block.rs`, `src/huff.rs`, `src/runs/ranks.rs`, `src/open.rs`) using:

1. **Pure core Lean 4.37.1** ([lean/DiffOracle.lean](lean/DiffOracle.lean), [lean/verify.txt](lean/verify.txt)): **28 machine-checked theorems**, zero errors, zero warnings, zero `sorry`, zero custom axioms (every main theorem verified with `#print axioms`).
2. **Executable Rust differential twin tests** ([twin/src/lib.rs](twin/src/lib.rs), [twin/test-output.txt](twin/test-output.txt)): **9 passed, 0 failed** in debug mode (with overflow checks enabled).
3. **Full multi-stream corpus & damaged-copy audit** ([twin/src/bin/audit.rs](twin/src/bin/audit.rs), [twin/audit-output.txt](twin/audit-output.txt)): **675 real corpus blocks** across all 4 pinned corpora (`wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, `cargo.bz2`, `librustc_driver.bz2`, `text.bz2`), **240 `J-join.md` full-block pairs tested in both orders (480 pair executions)**, **223 mixed triples**, **5,268 Huffman tables** (`3,260` corpus + `2,008` synthetic/oversubscribed/incomplete), and **3,800 single-bit-flipped damaged copies**.

### Confirmed Bugs, Safety Hazards, and Counterexamples

| # | Severity | Location | Finding | Lean 4 Theorem | Rust Reproduction |
|---|---|---|---|---|---|
| 1 | **CRITICAL (join safety)** | `kern/src/dense.rs:238` | `Dense::attempt` omits `runs::ranks::admits()` checks: `!pos256.is_empty()`, `seq_is_injective`, `sym_open_compact`, `MIN_SHARE`, and `max_len == 0`. Calling `Dense::front` without first gating on `admits()` **silently accepts real `librustc_driver.bz2` block 149** (`bit=437529766, eob=257, syms=185918, n=899981, m=211547, runs=99896, strips=6253, orig_ptr=471137, admits=false`), treating symbol-`256` stand-in bytes as literal rank 254 instead of refusing. Also accepts synthetic non-injective `seq`. | `dense_without_admits_violates_conservative` | **Live corpus hit**: `[DENSE_ONLY] librustc_driver.bz2 blk=149` + `tests::dense_without_admits_accepts_invalid_syms` |
| 2 | **HIGH (panic / fuzz failure)** | `lanes/src/head.rs:363-370` | In `lengths` tail loop (`alpha == 3`), 28 consecutive `10` pairs starting at a byte boundary (`live == 56`) give `two == 56`, so `r.skip((two + 1) & 63)` calls `r.skip(57)` and executes `live -= 57` -> **unsigned underflow**. Wraps in release (still falls back to `one_by_one`), **panics in debug / overflow-checked fuzz builds**. | `delta_two_eq_56`, `delta_step_underflow_witness`, `delta_step_safe_bound`, `delta_two_56_forces_fallback_mask` | **Live panic**: `panicked at lanes/src/head.rs:65:9: attempt to subtract with overflow` in `tests::head_skip57_counterexample_runs_and_matches_shipped` |
| 3 | **MEDIUM (API isolation)** | `lanes/src/lib.rs:59-74` | When `head::read` returns `None` on a refused header, `Decoder::one` (and `two`/`three`) does not clear `out.bytes` or `out.pos256`, leaking the previous block's symbols in public fields. | `stale_buffer_leak_counterexample` | **Live reproduction**: `tests::refused_header_leaves_stale_block_fields` (retains `[2, 3, 2, 3]` after refused header) |

### Refuted Hypothesis (Saved by Executable Differential Twin)

- **Initial hypothesis**: `src/runs/ranks.rs:137` (`strip_runs`) always performs `.saturating_sub(1)`, whereas `kern/src/dense.rs:290` (`counted`) subtracts `opening` and `last` booleans — naively suggesting a false-decline divergence at `internal = NARROW_STRIPS + 1` (`21,845`) when the trailing literal's run is short (`≤ 16` rows).
- **Actual behavior**: `src/runs/ranks.rs` zero-pads `lit` past `m_syms` (`words = m_syms / 64 + 3`), so `!at(l, 5)` is **always `1`** for the final literal regardless of whether its run is short or a strip. Therefore `strip_runs` always counts `internal + 1` and `.saturating_sub(1)` always cancels the trailing literal.
- **Confirmed**: `tests::strip_runs_vs_dense_counted_boundary_exact_agreement` verified exact admission and `Canon` agreement across all 6 boundary combinations at `NARROW_STRIPS` (`21,844`) and `NARROW_STRIPS + 1` (`21,845`). Lean 4 `strip_count_exact_cancellation` proves the corrected theorem; `strip_runs_unpadded_model_would_diverge` retains the explanation of why an unpadded model would mislead.

### Verified Invariants (Zero Mismatches)

- **Header error ordering & `J-join.md` pair symmetry**: All 12 header error kinds (`BadBlockMagic`, `Randomised`, `BadOrigPtr`, `NoSymbols`, `BadGroups` (1 & 7), `BadSelectors` (0), `BadSelector`, `BadCodeLength` (0 & 21), `Truncated`, `END`) checked in `(good, bad)`, `(bad, good)`, `(bad, bad)` through `lanes::Decoder<Quick>::two` match `mibz2::cfe::Stage::read` identically (bytes, error string, end bit). Note: `head.rs:113` packs `(randomised << 24) | orig_ptr` into 25 bits and compares `> 10 + max_len`, so `randomised = true` always delegates error naming to `src/block.rs` (`Randomised` precedes `BadOrigPtr` for `max_len ≤ 900_000`; proved in Lean `head_rs_packed_orig_ptr_refuses_randomised`).
- **Selector limit (`MAX_SELECTORS = 18,002`) & byte-by-byte truncation**: Exact match for `extra_sel ∈ {0, 17998, 17999, 18000, 18001, 18005, 18050}` and every byte truncation of a valid block header + payload.
- **Symbol `256` & `EOB` at group boundaries**: Exact match for `alpha = 258` with symbol `256` at positions `0, 1, 48, 49, 50, 99, 100, 149` in both `one` and `two` lanes.
- **Epoch crossings (`m = 65535, 65536, 65537, 131071, 131072`) & primary row inside strips**: Exact `Canon` match across opening-strip splits (`p = 0, 1, 15, 16, 17, 30, 31, 32`) and batch-boundary epoch crossings. Lean 4 proves both soundness (`dense_epoch_lift_exact`) for `Δm < 65536` and necessity (`dense_epoch_lift_fails_if_batch_too_big`: `m = 65536, mStrip = 131073 → denseLift = 65537`).
- **`more_records()` bracket & split cancellation**: Lean 4 proves `∑ (⌈w_i/127⌉ - 1) ≤ (n - m + 1) / 127` (`dense_more_records_sound_bracket`) and verifies the primary-row split cancellation witness (`ceilDiv127 1 + ceilDiv127 1 = 2 ≠ 1 = ceilDiv127 3`, `ceilDiv127 127 + ceilDiv127 127 = 2 ≠ 3 = ceilDiv127 255`).
- **`tables::fast::Maker::cut` Kraft completeness**: Lean 4 proves `cutLoop 1 0 counts ≤ 1 <<< 20` (`table_cut_kraft_complete_20`), and Rust verifies **2,008** synthetic tables (`424` oversubscribed, `232` saturating `Wide`'s 1,024-cell `sub_lut`) with zero `Wide` vs `Huff` mismatches and zero `Flip`/`Tree` bounds violations.

## Real-Corpus Differential Audit Results

From `cargo run --release --bin audit` ([twin/audit-output.txt](twin/audit-output.txt)), scanning all concatenated bzip2 streams:

| Corpus | Bytes | Blocks (full / tiny) | `total_syms` | `blocks_with_pos256` (count) | Lanes `one` exits (`looked, guard, split, careful`) | `J-join` pairs (both orders) | Mixed triples | Tables checked (`wide_sat`, `flip_sat`, max cells) | Front (`admits / ship_ok / dense_ok / plain_ok / dense_only`) | Damaged bit-flips (`lane / pair / front_checked / mism`) |
|---|---:|---:|---:|---:|---|---:|---:|---|---|---|
| `wikidata.bz2` | 11,854,933 | 431 (238 / 193) | 24,978,868 | 0 (0) | 429, 13, 8, 2 (0 mism, 0 fb) | 119 (0 mism) | 143 (0 mism) | 1,796 (`190`, `0`, max 1,024) | 233 / 232 / 232 / 232 / 0 | 2,000 (0 / 0 / 1,632 / 0) |
| `cargo.bz2` | 13,477,234 | 39 (39 / 0) | 19,874,469 | 34 (15,225) | 38, 11, 5, 1 (0 mism, 0 fb) | 19 (0 mism) | 13 (0 mism) | 234 (`0`, `0`, max 332) | 4 / 3 / 3 / 3 / 0 | 600 (0 / 0 / 446 / 0) |
| `librustc_driver.bz2` | 56,023,872 | 170 (170 / 0) | 86,388,332 | 148 (41,110) | 169, 12, 7, 1 (0 mism, 0 fb) | 85 (0 mism) | 56 (0 mism) | 1,020 (`0`, `0`, max 336) | 22 / 21 / **22** / 21 / **1** | 600 (0 / 0 / 445 / 0) |
| `text.bz2` | 7,763,112 | 35 (35 / 0) | 16,799,970 | 0 (0) | 34, 7, 2, 1 (0 mism, 0 fb) | 17 (0 mism) | 11 (0 mism) | 210 (`0`, `0`, max 240) | 0 / 0 / 0 / 0 / 0 | 600 (0 / 0 / 409 / 0) |

Additional corpus observations:
- **Zero** real blocks across all 4 corpora have `max_len < 65_536`.
- **Zero** lane fallbacks (`blk.shipped.is_some()`) occurred on any valid corpus block across all 675 blocks.
- **Zero** `Flip` table cell saturations occurred on any corpus (`flip_sat = 0`, max `1,024` vs `CELLS = 4,288`); `Wide` (`SUB_CAP = 1,024`) saturated on `190 / 1,796` (`10.6%`) Wikidata tables identically to shipped `src/huff.rs`.
- **193 of 431** Wikidata blocks (`44.8%`) are tiny (`≤ 200` symbols), confirming the importance of `prices/J-join.md`'s rule to skip tiny blocks when pairing.
- In `audit.rs`, `dense_plain` was guarded by `if adm` (`plain_ok = 21` on `librustc_driver.bz2`); `Dense::default()` was called unconditionally to surface missing `admits()` guards and caught block 149 immediately.

## Integration & Safety Recommendations for the Join

1. **MUST FIX before joining `kern/src/dense.rs`**: Always gate `Dense::front` with `runs::ranks::admits(&b, k)` — and defense-in-depth, add `!s.pos256().is_empty()`, `seq_is_injective(&s.seq(), s.eob())`, `sym_open_compact`, `MIN_SHARE`, and `max_len == 0` checks inside `Dense::attempt` itself. Failure to do so causes **silent wrong output on real `librustc_driver.bz2` block 149**.
2. **MUST FIX before landing `lanes/src/head.rs`**: In `lengths` (`head.rs:370`), guard `two == 56` before calling `r.skip(two + 1)` (e.g., immediately fall back to `one_by_one(before, &mut lens[..alpha])` when `two >= 56`, or ensure `r.skip(two)` + `r.skip(1)` / saturating skip) so overflow-checked and fuzz builds never panic on damaged code-length runs.
3. **SHOULD FIX in `lanes/src/lib.rs`**: Clear `out.bytes` and `out.pos256` whenever `head::read` returns `None` (or keep `bytes`/`pos256` private behind `Option`) so reused `Block` values never expose stale symbols from a previous block.
4. **KEEP `tables::fast::Maker` (`Quick`) on `Flip`/`Tree`**: `Quick` avoids calling `Plain::build` on oversubscribed inputs, matches `Huff` root/arrays on all 5,268 tested tables, never violates `Tree` bounds, and never saturates `Flip`'s 4,288 cells on any corpus.
5. **Re-run this differential oracle against the actual joined decoder branch** once implemented — specifically covering:
   - `librustc_driver.bz2` block 149 (`eob = 257`, `pos256` non-empty)
   - `head_skip57` under `--cfg debug_assertions` / overflow checks
   - `J-join.md` pairing with tiny blocks interleaved, odd tail blocks, and one-damaged-block pairs in both orders
   - `short_of_rows` blocks (`max_len = 900_000` with short real payload)

## Reproducing

```bash
# 1. Shipped harness copy
python3 research/explorations/compressed-front-end/shipped/make.py HEAD target/cfe-shipped/head

# 2. Lean 4 verification (pure core Lean 4.37.1, no Mathlib)
/home/antigravity/.elan/bin/lean research/explorations/cfe-diff-oracle-counterexamples/lean/DiffOracle.lean

# 3. Rust differential twin tests (debug, overflow checks on)
CARGO_TARGET_DIR=$PWD/target/cfe-twin cargo test \
  --manifest-path research/explorations/cfe-diff-oracle-counterexamples/twin/Cargo.toml -- --nocapture

# 4. Full multi-stream corpus & damaged-copy audit (release)
CARGO_TARGET_DIR=$PWD/target/cfe-twin cargo run --release \
  --manifest-path research/explorations/cfe-diff-oracle-counterexamples/twin/Cargo.toml --bin audit
```
