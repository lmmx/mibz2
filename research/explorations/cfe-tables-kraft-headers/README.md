# Compressed Front-End Table Construction, Kraft Completeness, and Header Semantics

Independent proof-driven investigation (`explore--cfe-tables-kraft-headers`, mechanism `cfe-tables-kraft-header-semantics`) starting from `claude/quirky-hopper-j5ap9r` at commit `7b5b542af55e21259bc3ed1a32a6458c2fac17c0`.

Scope:
- `research/explorations/compressed-front-end/tables/src/{lib,fast,slow}.rs`
- `research/explorations/compressed-front-end/tables/with-lanes/src/lib.rs`
- `research/explorations/compressed-front-end/lanes/src/{head,tree}.rs`
- Shipped reference: `src/huff.rs`, `src/block.rs`
- Join specification: `research/explorations/compressed-front-end/prices/J-join.md`

All new artifacts live strictly inside `research/explorations/cfe-tables-kraft-headers/`. No edits were made to `src/`, `research/explorations/compressed-front-end/`, `master`, or `claude/quirky-hopper-j5ap9r`.

## Headline Findings

1. **Real debug-mode panic / `u32` underflow in `lanes/src/head.rs:60,65,363,370` (Lean-proven + live Rust repro)**
   - `Rd::fill` executes `self.live |= 56`, so `self.live == 56` is reachable immediately after `fill()` whenever input is byte-aligned.
   - In the `lengths` tail loop (`n + 4 > alpha`), if all 28 pairs in the top 56 bits start with `1` (e.g. `buf = 0xAAAA_AAAA_AAAA_AA00`), `two = 56` and `Rd::skip((two + 1) & 63)` calls `self.live -= 57`.
   - In debug / overflow-checked builds this **panics** with `attempt to subtract with overflow` at `lanes/src/head.rs:65:9`. In release builds without overflow checks, `self.live` wraps to `u32::MAX` (masked only because `met` sets bit 0 when `two == 56` and line 372 discards `r` to retry `one_by_one(before, ...)`).
   - Proven in `lean/Headers.lean::lengths_tail_live_underflow_witness` and reproduced live in `rust/src/lib.rs::tests::head_rs_lengths_tail_live_underflow_repro` (`cargo test`).

2. **Exact sharp second-level cell bound is `alpha + 2,036` (`2,294` for `alpha <= 258`), not `3,400` or `4,352`**
   - `lanes/src/tree.rs:10` states `"under 4,352"` (allocating `SUB = 4 + 4352 = 4356` `u16`s = `8,712 B` per `Tree`, `52.3 KiB` for 6 tables).
   - `tables/README.md:67-68` states `"under 3,400 in all of 4,288"`.
   - By exact telescoping potential `Psi(d) = 2^d - d` (`lean/Tables.lean::validChain_telescope`, `total_cells_le_alpha_plus_2036`, `alpha_258_max_cells_le_2294`), every valid chain of full roots with depths in `1..=10` (plus an optional partial final root of 1 code) satisfies:
     `total_cells <= total_codes + 2036`
     so for bzip2's `alpha <= 258`, **`total_cells <= 2,294`**.
   - **Sharpness**: `sharpWitness = [(1,1), (1,2), (2,4), (4,5), (5,6), (6,7), (7,10)]` + 1 final code of length 20 (`alpha = 258`, Kraft sum `7,169 / 1,048,576`) attains **exact `2,294` cells** (`lean/Tables.lean::sharpWitness_exact`, verified in `rust/src/lib.rs::tests::sharp_2294_and_12sym_2048_witnesses_in_all_builders` across `mibz2::cfe::Table`, `Maker<Wide>`, `Maker<Lean>`, `Quick<Flip>`, and `Plain<Flip>`).
   - A 12-symbol Kraft-incomplete witness `[11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 20, 20]` already takes `2,048` cells, overflowing `Wide::CELLS = 1,024` / `SUB_CAP = 1,024` and forcing root entry `1` to `NONE` (`0` in `Wide`, falling back to `decode_slow`).
   - Note: `2,294 + 4 (fixed) + 64 (SPARE) = 2,362` `u16`s (`4,724 B` per tree, `28.3 KiB` for 6 tables) — **~24 KiB smaller per block** than `SUB = 4,356` (`52.3 KiB`).

3. **Documentation-vs-code drift on `Maker::parts` rejection contract**
   - `tables/README.md:72` claims `Maker::parts` returns `None` for over-subscribed sets, lengths outside `1..=20`, and sets needing more than `CELLS` second-level cells.
   - Actual `tables/src/fast.rs:134-142,469-473,575-579` returns `Some(...)` for **both** over-subscribed sets (handled by `cut`) and `> CELLS` sets (clamping `r` and filling remaining roots with `L::NONE`). It returns `None` **only** when a code length is outside `1..=20`.
   - Verified live in `rust/src/lib.rs::tests::doc_vs_code_parts_does_not_refuse_oversubscribed_or_over1024`.
   - Also confirmed `Layout` is now `pub unsafe trait Layout` at `7b5b542a` (fixing issue (1) of `T-suffix-tables.result.md`), and `Quick` routes over-subscribed sets through `fast.rs::cut` instead of `Plain`.

4. **Mandatory `MARKED` overwrite for `Lean`/`Flip` `u16` wraparound**
   - `Wide::cell(s, l) = s * 64 + l` fits in `u16` for all `s <= 257, l <= 20` (`lean/Tables.lean::wide_cell_no_wrap`).
   - `Lean/Flip::cell(s, l) = s * 256 + 64 + l` fits for `s <= 255, l <= 20` (`lean_cell_no_wrap_lit`), **but strictly wraps `u16` for `s in {256, 257}`** (`lean_cell_wraps_special`: `256 * 256 + 64 + l >= 65536`).
   - Thus the `L::MARKED` overwrites at `tables/src/fast.rs:461-467` (and `t.perm` overwrites at lines 680-683) are **mandatory for semantic soundness**, not just encoding convenience.

5. **Soundness of core algorithms verified in pure core Lean 4 (zero `sorry`, zero Mathlib, zero native/custom axioms)**
   - **Kraft & canonical coding (`lean/Kraft.lean`)**:
     - `pastNext_mul_eq_kraftScaled`, `non_oversubscribed_iff_kraft`, `kraft_complete_iff_past_eq`
     - `canonical_prefix_free`, `canonical_same_len_disjoint`
     - `cut_never_oversubscribed`, `cut_saturates_suffix`, `shipped_eq_cut`, `cut_exact_interval_agreement`, `cut_preserves_prefix_places`, `cut_identity_when_valid`
   - **Tables & bit layouts (`lean/Tables.lean`)**:
     - `wide_additive_eq`, `lean_additive_eq`, `flip_additive_eq`, `leanOfWide_exact` (zero carry between fields)
     - `flipBare_literal_id`, `flipBare_special_end`, `flipBare_special_256`, `flipBare_no_cell` (`L::BARE` SIMD mask)
     - `halve_preserves_struck_zero` (proves `alone` never leaks struck `end`/`256` entries into `two`), `halve_exact_two`
     - `validChain_telescope`, `total_cells_le_alpha_plus_2036`, `alpha_258_max_cells_le_2294`, `sharpWitness_exact`
   - **Header parser (`lean/Headers.lean`)**:
     - `orig_ptr_rand_check_iff` (packed 25-bit `randomised | orig_ptr` rejection)
     - `valid_len_mask_iff`, `steps_both_neg100_always_rejected` (`kept = -100` mod 64 never aliases into `1..=20`)
     - `tail_no_mod64_alias_up`, `tail_no_mod64_alias_down` (`steps <= 27` never aliases mod 64 into `1..=20`)
     - `steps_borrow_cancel` (signed byte offset carry cancellation in `u32` wrapping add)
     - `lengths_tail_live_underflow_witness` (counterexample witness `live = 56 < skip = 57`)
     - `farIter_spec`, `selectors_far_guarantees_zero` (every `tables`-bit window contains a `0`, so the 57-bit loop always advances and terminates), `selectors_starts_spec`, `selectors_ends_spec`

## Verification Results

### Lean 4.37.1 (`lake build` & `#print axioms`)
- Toolchain: Lean `4.37.1`, pure core Lean (no Mathlib, no `Std.Tactic.BVDecide`).
- Build: `Build completed successfully (11 jobs).` — zero errors, zero warnings, zero `sorry`.
- Axiom audit (`evidence/lean-axioms.txt`): all 39 main theorems depend **strictly** on Lean's standard kernel axioms (`[propext, Classical.choice, Quot.sound]`, or subset; `sharpWitness_exact` uses no axioms at all). Zero native or custom axioms.

### Rust semantic twins (`cargo test`, debug + `features = ["guard"]`)
- Command: `CARGO_TARGET_DIR=$CLONE/target/cfe-twin cargo test -- --nocapture` (`evidence/cargo-test.txt`).
- Result: `6 passed; 0 failed; 0 ignored` (2.17s):
  - `lean_kraft_and_cut_twins_edge_and_random`: 50,000 random length sets (24,915 incomplete, 12,782 complete, 12,303 over-subscribed) + 12 edge cases OK.
  - `lean_tables_layout_bare_wrap_twins`: exhaustive check over `s in 0..=257, l in 1..=20` for `Wide`/`Lean`/`Flip` cell wraparound and `L::BARE` mask OK.
  - `sharp_2294_and_12sym_2048_witnesses_in_all_builders`: exact parity across `Table`, `Maker<Wide>`, `Maker<Lean>`, `slow::build`, `Quick<Flip>`, `Plain<Flip>` with guard bands clean; confirms `flip_used_cells == 2294` and `wide.cells == 246` on `w2`, `wide.cells == 1024` on `w1`.
  - `doc_vs_code_parts_does_not_refuse_oversubscribed_or_over1024`: confirmed `Maker::parts` returns `Some` for over-subscribed and `> 1024`-cell sets, `None` only for lengths outside `1..=20`.
  - `head_rs_lengths_tail_live_underflow_repro`: **confirmed panic** at `lanes/src/head.rs:65:9: attempt to subtract with overflow`.
  - `head_rs_malformed_headers_and_randomised`: randomised bit, `orig_ptr` out of range, `n_in_use = 0`, `n_groups in {0, 1, 7}`, bad selector in SIMD & `many` paths, lengths `0` and `21` all cleanly rejected and routed to shipped fallback.

### Full corpus audit (`corpus_audit`, release build, `evidence/corpus-audit.txt`)

| Corpus | SHA-256 (prefix..suffix) | Blocks | Tables | Complete | Incomplete | Over | `>1024` cells | Max cells | `min_l..max_l` | `head_ok` | `parity_err` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `wikidata.bz2` | `82f65ace..29915` | 431 | 1,796 | 1,606 | **190** | 0 | 0 | **1,024** | 1..20 | 431/431 | **0** |
| `cargo.bz2` | `e7cc11aa..6dd13` | 39 | 234 | 234 | 0 | 0 | 0 | 332 | 1..17 | 39/39 | **0** |
| `librustc_driver.bz2` | `07e1b194..0343d` | 170 | 1,020 | 1,020 | 0 | 0 | 0 | 336 | 1..17 | 170/170 | **0** |
| `text.bz2` | `5715bd3b..89191` | 35 | 210 | 210 | 0 | 0 | 0 | 240 | 1..17 | 35/35 | **0** |
| **Total** | | **675** | **3,260** | **3,070** | **190** | **0** | **0** | **1,024** | **1..20** | **675/675** | **0** |

Note: 10.6% of Wikidata tables (`190 / 1,796`) are Kraft-incomplete (and hit `max_cells = 1,024`, right at `Wide::CELLS` / `SUB_CAP`), so the incomplete-code handling paths (`BAD`/`NO_CELL`/`STUCK`) are exercised regularly in real data, not just synthetic tests.

## Concrete Integration & Safety Recommendations for the Join (`J-join.md`)

1. **Fix `lanes/src/head.rs:368-370` before merging**: guard `r.skip((two + 1) & 63)` when `two == 56` (e.g. `if two == 56 { return one_by_one(before, &mut lens[..alpha]); }` before calling `r.skip`), so crafted inputs never panic in debug/overflow-checked builds or rely on release-mode `u32` wraparound.
2. **Align `tables/README.md:72` with `fast.rs` (or add explicit refusal if desired)**: document that `Maker::parts` handles over-subscribed sets via `cut` (proven exact against shipped clamped ranges) and truncates `> CELLS` sets to `L::NONE`. If the join intends to follow `T-suffix-tables.result.md`'s policy of routing over-subscribed tables to the shipped builder, enforce that check explicitly (e.g., return `None` when `code > 1 << LONGEST` rather than calling `cut`).
3. **Reclaim ~24 KiB per block in `Tree::sub` if cache pressure matters**: the proven sharp bound is `2,294` cells (not `4,352`). With `FIRST_CELL = 4` and `SPARE = 64`, `SUB = 2,362` (rounded up for alignment, e.g. `2,432` `u16`s = `4,864 B` per tree) suffices for **every** valid or `cut` table with `alpha <= 258`, cutting 6 trees' second-level storage from `52.3 KiB` to `29.2 KiB` (`-23.1 KiB` per worker). Keep `Flip::CELLS` adjusted in lockstep (`SUB - FIRST_CELL - SPARE`).
4. **Preserve `L::MARKED` overwrites**: never remove lines 461-467 or 680-683 in `tables/src/fast.rs` for byte-oriented `u16`-cell layouts (`Lean`, `Flip`), as symbols `256` and `257` strictly overflow `u16` before `special` overwrites them.
5. **Test `wikidata.bz2` incomplete and `max_cells = 1,024` blocks plus `sharp_witness_2294` in join CI**: 10.6% of Wikidata tables are Kraft-incomplete and hit `cells = 1,024`; the 12-symbol `2,048`-cell and 258-symbol `2,294`-cell witnesses exercise the `Wide`/`Lean` overflow fallback path that real corpora barely miss.

## Files

- `lean/lean-toolchain`, `lean/lakefile.toml` — Lean `4.37.1` project (pure core, zero Mathlib)
- `lean/Kraft.lean`, `lean/Tables.lean`, `lean/Headers.lean`, `lean/Verify.lean` — proofs & `#print axioms`
- `rust/Cargo.toml`, `rust/src/lib.rs`, `rust/src/bin/corpus_audit.rs` — Rust semantic twins & corpus auditor
- `evidence/lake-build.txt`, `evidence/lean-axioms.txt`, `evidence/cargo-test.txt`, `evidence/corpus-audit.txt` — raw verification logs
