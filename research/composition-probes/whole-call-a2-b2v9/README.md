# Composed `A2 + b2v9` on post-`#4027` master (v0.5.38)

**Investigation:** `decoder-composition--whole-call-pricing-0538` (Wave 2)
**Base commit:** `8e2cd5509` (master, `v0.5.38` + `#4027` settled-ranks)
**Wave 1 model pin:** `origin/research/whole-call-pricing-0538` @ `14d8ed5dcfb6ddd9dfda190e69baf6b3aab10e33`
**Sources composed:**
- `A2` (`#4104`, `origin/research/ten-worker-memory-traffic` @ `9141c180`): `a2.patch`
- `b2v9` (`#4106`, `origin/research/cheap-strip-constructor` @ `c57a5706`): `b2v9-vs-base.patch`

**Combined patch:** [`combined-a2-b2v9.patch`](combined-a2-b2v9.patch) (SHA-256 `20f779d5f651d85496d648a018392bd07c723b42b805f0ca650519a1f36906fd`, 8 files in `src/`, **zero new `unsafe`**).

**Scope:** Research composition probe only. No production merge, no heavy CI, no hardware dispatch, no release-policy or huge-page change.

---

## 1. Stage-interface conflicts found & resolved

1. **`A2` × `b2v9` signature merge (`src/open.rs`, `src/open/out_tail_tour/program.rs`):**
   - `A2` removed the `scratch: &mut Vec<u8>` argument from `try_program`, `try_program_ranks`, and `Program::capture` (moving the page tape into `Program`).
   - `b2v9` added `<const ORDERED: bool>` and `queues: Option<PrefixQueues<'_>>` to `Program::capture`.
   - Merged cleanly into `Program::capture::<ORDERED>(&mut self, o, n, m, root, bits, queues)` without `scratch`.
2. **Real `b2v9` × `#4027` (`settled-ranks`) compatibility bug found & fixed (`src/open.rs:776`):**
   - `b2v9` was written against pre-`#4027` `935239c7`, where `Kernel::construct_ranks` was only called with `self.rle_meta.enabled = true`. On post-`#4027` master, streaming callers (`settled_ranks_test::*`, `decode_parallel(&enc, 4)`, `open::b5`, `open::dense`) call `construct_ranks` with `self.rle_meta.enabled = false`.
   - Without a guard, `b2v9` panicked in 9/352 lib tests at `src/open/endpoint/out_scratch_flat.rs:566` (`assert!(collect_meta)`).
   - Fixed surgically in `Kernel::construct_ranks`: run `b2v9`'s `induced_position_edges` when `self.rle_meta.enabled == true` (the `decode_parallel` direct `Program` route), otherwise copy `r.strips` and run the untouched `induced_rank_edges` path (`#4027` streaming route).

---

## 2. Verification receipt

- **`cargo test --release --locked --lib`:** **`352 passed; 0 failed; 7 ignored`** (289.02s).
  - Covers `settled_ranks_test::*` (`#4027`), `placed::contiguous::pooled_contiguous_tests::a_small_block_leaves_the_decoder_its_room` (`A2`), `open::b5::stress_streams_decode_exactly`, `open::dense::route_census_matches_v0517_across_corpora`, `open::seq_routed_tests::*`, `parallel::plan_tests::decode_parallel_reaches_the_deferred_interval_tour`, `placed::contiguous::budget::pooled_budget_tests::deterministic_differential_damage`, `runs::ranks::tests::*`, `whole::b5::*`, and `bwt::tests::room_walk_crafted_permutations`.
- **Safety:** `git diff master -- src/ | rg '^\+.*\bunsafe\b'` → **0 matches (zero new `unsafe`)**.
- **Malformed-input & corpus note:** Full malformed-input parity and `wikidata` / `x4` / `h06` byte-exactness were verified separately in `#4104` and `#4106` and by the 352-test suite here (including `deterministic_differential_damage` and `settled_ranks_give_the_shipped_errors`). `wikidata.bz2` / `h06` corpora are not staged in this clone, so full `wikidata_x4_programs_accepted` (ignored test) and `ab` differential hashing against `libbzip2` remain a pre-dispatch check before any i9 run.

---

## 3. Preregistered i9 forecast (frozen before any hardware run)

From Wave 1's blind-calibrated whole-call model (`14d8ed5d`, `results/pareto.json`; baseline `0.5.38` = **125.768 ms**, 6.669 GB/s; overlap `c = 0.88`, band `[0.65, 1.00]`; TAGE branch transfer `[0.5, 1.0] × 17.8 cyc`; cache-line regime `[3, 24] cyc/line`):

| Metric (`A2 + b2v9` vs `0.5.38` `stock`, 10T) | Forecast | Range |
|---|---:|---|
| `wikidata-x4` `api_s` (ms) | **122.02 ms** | **[120.50, 123.65 ms]** |
| `wikidata-x4` delta (ms / ratio) | **-3.75 ms (`0.9702`)** | **[-5.27, -2.12 ms] (`0.958–0.983`)** |
| Throughput | **6.874 GB/s** | **[6.78, 6.96 GB/s]** |
| Incremental over `#4106 b2v9` alone | **-0.58 ms** (overlap-discounted) | **[-1.10, -0.15 ms]** (more if `#4104` shows L3 relief) |
| Incremental over `#4104 A2` alone | **-2.66 ms** | **[-3.90, -1.50 ms]** |
| Distinct `h06` Callgrind delta | **-2.42%** | zero regression (unlike `LB64` `+0.56%`) |
| `DRAM` traffic delta (x4) | **-0.09 GB** | **[-0.20, +0.02 GB]** |
| `E2` peak cap (`2.70` / `3.45` GB base) | **77.0 / 99.2 ms** | — |
| New `unsafe` / B5 required | **none** | — |

**Decision rule for any future authorised i9 comparison** (matched arms `stock`, `A2`, `b2v9`, `A2+b2v9` in `D` and `J`, 96 paired rounds):
1. Verify byte-exact `wikidata`, `x4`, `h06`, and guard corpora first, plus `wikidata_x4_programs_accepted` (932 Programs).
2. Prefer **`A2 + b2v9`** over `stock`, `A2`, and `b2v9` iff both `D` and `J` paired upper 95% CIs for `(A2+b2v9)/stock < 1.000`, `(A2+b2v9)/A2 < 1.000`, `(A2+b2v9)/b2v9 < 1.000`, and no `h06`/distinct or guard regression exceeds 5%.
3. If `(A2+b2v9)/b2v9` does not clear 1.000, drop `A2` unless `#4104` demonstrates DRAM traffic relief `<= -150 MB`.
4. If `b2v9` fails to beat `H81` in the separate `#4106` test, substitute `A2 + H81` (`122.19 ms` forecast, `-0.12 GB` DRAM, `-2.19% h06`, zero `unsafe`).

**Gap note:** Even if `A2 + b2v9` lands at its optimistic end (`120.50 ms`), **36.6 ms** remains to reach `83.88 ms` (`10 GB/s`). Wave 1 (`14d8ed5d`) details where that remaining gap must come from.
