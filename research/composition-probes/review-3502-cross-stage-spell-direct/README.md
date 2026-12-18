# Independent Adversarial Review: PR #3502 (`bench-cross-stage-spell-direct-i9`)

- **Investigation:** `decoder-composition--review-3502-cross-stage-spell-direct`
- **Target PR / Investigation:** PR #3502 (`decoder-composition--cross-stage-whole-output-survival`)
- **Reviewed exact head:** `00c6424c7273da38a392b0f978c2fa28a205ba0c`
- **Canonical registration digest:** `bf1d8e2bcfe7023bc93841102ff626f02cc1158238d0805123f878ffb765197e`
- **GitHub review ID:** `6370061388` (`COMMENTED`, exact head `00c6424c7273da38a392b0f978c2fa28a205ba0c`)
- **Reviewer instance:** `115bb7d030cc375d` (disjoint from producer instances `28ed2e91928bdc28`, `82ae068421b7cf74`; never touched `hold/decoder-composition--cross-stage-whole-output-survival`)
- **Verdict:** `FIT TO QUEUE` (`purpose: "transfer-confirmation"`, no production adoption authority)

## 1. Safety & B5 Audit

1. **Stage E (`ws_b3movups.rs` + `open.rs`, `out_scratch_flat.rs`, `out_tail_tour.rs`):**
   - `diff -ru` between staged `stock/src` and `spell/src` confirms ONLY Stage E is applied (zero Stage C or Stage S code in `spell-ab`).
   - `ws_b3movups.rs` enforces `#![forbid(unsafe_code)]`; zero new `unsafe` anywhere in the Stage E diff.
   - `Band` stores `code` in bits `40..64` (24 bits); max short codes `<= 256 + 900_000 = 900_256 < TAG_LONG (1 << 20)` and max `long_spans.len() <= 900_000 < TAG_LONG`; remapping `c >= TAG_LONG` to `cut_long + (c - TAG_LONG)` cleanly partitions short (`0..cut_long`) and long (`cut_long..total_codes`).
   - `WIN_LEN = 4096 + 16 = 4112`: every short word in `slot16` has `1 <= s[15] <= 15` (`wlen <= 14`); max `off` across 256 short codes is `255 * 15 = 3825` before the final 16-byte write (`3825 + 16 = 3841 <= 4112`), so `off & 4095 == off` always holds.
   - `try_walk_movups` resizes `out` to `>= n + INLINE`, so tail short writes (`out_slice[d..d + INLINE]`) with `d < n` stay in bounds and are clamped by `finish_out(d, n, out)` (`out.truncate(d.min(n)); repeat(n, out)`).
   - `evacuate_packed_u16` writes at most `(m + 1) / 2 <= m = links.len()` `u32` words; unread tape in `out[safe_top..n]` is untouched prior to evacuation (`cur_d + 15 <= safe_top - 272 < safe_top <= base`).
   - Fallback path (`!try_walk_movups`) immediately calls `materialize_stock(&mut self.inline16, &mut self.lens)` before `lanes::fits` / `lanes::walk` / `walk_slices`; `open.rs` `wide` and `xor` checks use `__num_codes`.
2. **`#3528` placement overlay (`linear.rs`, `budget.rs`, `zero.rs`, `tests.rs`):**
   - SHA-256 verified by `transfer.py` and diffed against shipped 0.5.31 `origin/master` (`6c86a9648`): executable code (`attempt_budget`, `guarded`, `demand_zero::try_zeroed`, `decode_parallel_direct`) matches shipped 0.5.31 (`pool_workers_here(threads, Kernels::detect()).is_some()` passing requested `threads`, verified measured widths `10/10/8/8/3`, never `9`).
   - Confirmed `placed::contiguous` instantiates `Scratch<OpenCells>` and calls `invert_runs`, so `spell-direct` executes `ws_b3movups::spell_selfdesc16_movups` inside direct contiguous placement.
   - Sole `unsafe` (`zero.rs::try_zeroed`) already passed independent B5 review in `#3516` and `#3528`.

## 2. Independent Verification Executed on Detached `00c6424c7273da38a392b0f978c2fa28a205ba0c`

- `score.py --carry 00c6424c7273da38a392b0f978c2fa28a205ba0c`: PASS (`bf1d8e2bcfe7023bc93841102ff626f02cc1158238d0805123f878ffb765197e`).
- `validate.py` (`validate-bench-cross-stage-spell-direct-i9`): PASS across both batches and all 4 compiled external arms (`stock`, `direct`, `spell`, `spell-direct`) + `test_score.py` 6/6 PASS.
- Binary separation & codegen: `stock-ab` `0` `ws_b3movups` symbols; `spell-ab` `6` `ws_b3movups` symbols and `0` `vzeroupper` instructions in `ws_b3movups` (`objdump -d`).
- Live child execution (`mibz2-whole`, `10` threads): `stock-ab` and `spell-ab` returned exact FNV-1a hashes on `text.bz2` (`fc777964fd9417b8`), `text-x8.bz2` (`826eacf18008d332`), and `random.bz2` (`bb2c86aa2b3fdab2`) with `read_s + api_s + verify_s <= wall`.
- Staged `spell + #3528` release test suite (`cargo test --release --locked --features pooled-division`):
  - `--lib -- placed::contiguous open:: pooled:: rle::`: **85 passed, 0 failed** (5 stock white-box ignored).
  - `--test decode`: **14 passed, 0 failed**.
  - `--test corpus`: **2 passed, 0 failed**.
  - `--test service`: **10 passed, 0 failed**.
- Cooperative/admission checks against current `origin/master` (`682f189a82`, post-0.5.31, post-`#3555`):
  - `bench/test_cooperative.py` + `bench/test_coop_measure.py`: 40/40 PASS; `bench/test_ab_validation.py`: 8/8 PASS.
  - `git merge-tree --write-tree origin/master 00c6424c7273`: clean merge (zero conflicts).
  - `origin/master:bench/ab_recipe_ci.py` `refusal(...)` = `None` and `signal_refusal(...)` = `None`.
  - `queue_rows.green("lmmx/mibz2", "00c6424c7273da38a392b0f978c2fa28a205ba0c", "bench-cross-stage-spell-direct-i9")`: PASS.
  - `frontier.py` `queue_row_review_error` and `queue_row_independence_error` for review `6370061388`: both `None`.
- Budget calibration checked against `#3486` i9 receipts (`1,281.13 s` for 2 × 270 invocations): 2 × 180 invocations projects ~515–560 s Batch 0 (including shared-target cold build + `check-x4`) and ~440–460 s Batch 1 under `batch_seconds = 1000`, `budget_seconds = 2000`, `expect=34m`.

## 3. Non-Blocking Notes for Future Production Port

1. In `transfer.py` (`DIRECT_ROUTE`), the filename/width check executes inside `whole(..., |d| { ... })` (~10 ns; negligible), rather than strictly outside the API clock as phrased in `TRANSFER.md`.
2. Before porting `ws_b3movups.rs` into root `src/`, remove dead-code items (`spell_page_m2`, `spell_selfdesc16_m2`, unused `Arena::try_walk`) and materialize `strat` inside `#[cfg(feature = "ideal-construction")] construct_and_record` if `strat.active`.
3. `corpora/wikidata.bz2` is absent on cloud VMs; `x4.rs` and `check-x4` were audited statically and execute automatically on the i9 before timed samples in Batch 0.
