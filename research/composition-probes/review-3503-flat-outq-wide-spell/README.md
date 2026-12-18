# Independent review of PR #3503 (`flat-outq-wide-spell-lifetime`)

* **Target PR:** #3503 (`research/flat-outq-wide-spell-lifetime`)
* **Reviewed exact head:** `c519ca1c3aec60fc5ab3337c70b696ffc122c8ff`
* **GitHub review:** `6360317725` (`Verdict: NOT FIT TO QUEUE`, `Reviewer instance: 3f84bc8c9c3daf3a`) + addendum comment `7750097355`
* **Investigation reviewed:** `decoder-composition--flat-outq-wide-spell-lifetime`
* **Cooperative recipe:** `bench/cooperative/bench-flat-outq-wide-spell-lifetime-i9.json`
* **Registration digest:** `242ba8d385c5a3c279c0451508086e2e9be8ee7930b554fb11bd61ac40dc9cab`
* **Scope:** One bounded 1,200 s cooperative i9 `comparative-development` screen (2 batches × 10 measured rounds + 1 warmup, `batch_seconds = 600`). Independent review boundaries are preserved on the material blocking defects below: this review does not edit PR #3503 or self-certify a repair. No production adoption clearance is implied.

## Blocking defects (must fix on a new head before queueing)

1. **Missing `validate-bench-flat-outq-wide-spell-lifetime-i9` dry-run target (`bench/ab_recipe_ci.py` hard refusal):**
   * `python3 bench/ab_recipe_ci.py admit c519ca1c3aec60fc5ab3337c70b696ffc122c8ff bench-flat-outq-wide-spell-lifetime-i9 lmmx/mibz2` exits `1`:
     `bench-flat-outq-wide-spell-lifetime-i9 at c519ca1c3aec needs validate-bench-flat-outq-wide-spell-lifetime-i9 for its compiled A/B plan`
   * `frontier/tools/queue_rows.py` invokes the same check and refuses admission. Because no `validate-bench-flat-outq-wide-spell-lifetime-i9:` recipe exists in `.just/bench.just` or `Justfile`, the `ab-recipe-validation` CI job at `c519ca1c3aec` skipped PR #3503 completely and never validated its plan, executable digests, or `ab validate run` batch grids.
2. **`child.sh` fails `examples/ab.rs` arm validation with exit `2`:**
   * Since `b37700172`, `examples/ab.rs:3276-3289` (`RunArm::parse`) validates every `ARM@EXE` entry by running `<exe> validate --arms <name>` and requiring stdout `ab validate/1 parallel` (or `ab validate/1 serial`) with exit `0`.
   * `research/composition-probes/flat-outq-wide-spell-lifetime/child.sh:5` requires `[[ $# -ge 4 && $1 == child && $3 == 10 ]] || exit 2`. Verified directly at `c519ca1c3aec`: `bash child.sh validate --arms stock` exits `2`. On the workstation, `ab run` aborts before warmup round 0.

## B5 safety audit and documentation mismatch

* **Code safety verdict (sound):**
  * `e_wide` and `ber_wide` (`B + E_wide + R`) are 100% safe Rust (`#![forbid(unsafe_code)]` on `commit.rs` and `out_tail_tour.rs`; zero `unsafe` blocks touched).
  * `full_wide` (`B + C1 + C2 + E_wide + R`) adds zero new `unsafe` blocks or raw-pointer operations. All staged edits inside `src/runs.rs`'s existing `unsafe fn front_avx2` and `front_avx2_u8` are statically bounds-safe Rust (`in_use <= 256`, `(u >> 6) < 4`, `c < 256` from `seq_to_unseq`/`mtf` matching `cnt[c as usize]` on the preceding line, `cnt[c] <= 900_000 * 127 < u32::MAX`).
* **`B5.md` mismatch (fix in repair commit):** `B5.md` understates the staged `src/runs.rs` diff as "two identical statements" with `c: u8`. The actual diff from `patch_a5_flat_fused` modifies 8 sites across `unsafe fn front_avx2` and `front_avx2_u8`: 2 resets (`f.thin_valid = false; f.thin_est = [0; 256];`), 4 thick-count increments (`if total > 16 { f.thin_est[c as usize] += total as u32; }` in both `long!` and `emit!`, where `c: u64` from `u8 as u64`), and 2 `O(256)` `seq_to_unseq[..in_use]` injectivity bitset checks + `thin_est` subtraction + `f.thin_valid = inj`.

## Algorithmic, seam, and contract audit

* **`commit.rs` (`#![forbid(unsafe_code)]`):** `settle_slice` / `settle` right-shift by `h = max(0, max_k D_k)` preserves `dst + x_k + 4 <= next + 5` (no unread overwrite); `end > buf.len()` postpones unchanged without mutating `raw`/`dest`/`at`/`fed`/`reg`; `carry = carry.min(end - src)` preserves split-quartet seams; short-cycle, `> 2n`, and terminal-error paths transition to `Status::Rebuild` and replay from immutable `&Runs`.
* **`tour_wide_settle.rs` (`#![forbid(unsafe_code)]`):** `d + cnt * INLINE <= safe_top` and `end + (cnt - wi - 1) * INLINE <= safe_top` on `LONG` preserve `split_at_mut(safe_top)` disjointness; in `spell_evac_packed_u16`, bijective LF single-cycle total word length `<= raw_n` keeps `d + INLINE <= out.len()` throughout the 16-code fast loop.
* **`construct_first_flat` (`C1`) and `pooled.rs` (`B`):** `+34 B` per-bucket guard covers `+1` retained row for `orig_ptr` inside a thick strip plus 16-rank `write_iota16` overshoot (`2 * thin_est[a] + 32 < 2 * thin_est[a] + 34`); `flat_take_thick` checks `p` and `EPOCH` unconditionally even when merging past `end_i`; `small_free` is bounded by `window`.
* **Batch budget (`batch_seconds = 600`):** 4 arms × 1 thread × 1 file × 11 rounds (1 warmup + 10 measured) = 44 child calls/batch (`~92.4 s` settle+prespin + `30 s` initial settle + `~11 s` decode + 4 cold builds on batch 0), fitting comfortably within `batch_seconds = 600` (consistent with `bench-osf-page-settlement-i9` receipts: `batch-0000` 205.6 s, `batch-0001` 139.4 s).
* **Advisory cleanups for the repair commit:**
  * `stage.py` (`stage_ab_arm`): load `standalone_confirm.py`, `commit.rs`, and `tour_wide_settle.rs` from `dest` (extracted by `git archive HEAD`) rather than `ROOT`/`HERE` for strict hermeticity.
  * `score.py` (`decision()`): `ADVANCE-BER-WIDE-SAFE` does not check `ber_wide` against `e_wide` (unlike `ADVANCE-FULL-WIDE` vs `ber_wide`); clarify or tighten before re-pinning.

## Independent verification executed

Run on a clean detached checkout of `c519ca1c3aec60fc5ab3337c70b696ffc122c8ff` (`rustc 1.100.0`):

* `bench/ab_recipe_ci.py admit c519ca1c3aec60fc5ab3337c70b696ffc122c8ff bench-flat-outq-wide-spell-lifetime-i9 lmmx/mibz2`: FAIL (exit 1, missing `validate-bench-flat-outq-wide-spell-lifetime-i9`).
* `bash child.sh validate --arms stock`: FAIL (exit 2).
* `score.py --carry c519ca1c3aec60fc5ab3337c70b696ffc122c8ff`: PASS (digest `242ba8d385c5a3c279c0451508086e2e9be8ee7930b554fb11bd61ac40dc9cab`).
* `child.sh` SHA-256: verified `69a81fb6880f0dac529a733a8adaf2aa9d6a4fbf06887d0f63481e42257bc63c` matches registration.
* `test_score.py`: 6/6 OK; `bench/test_cooperative.py`: 19/19 OK.
* `stage.py --ab` + `cargo check --locked --example ab`: PASS for all 4 arms (`stock`, `e_wide`, `ber_wide`, `full_wide`).
* Staged `full_wide` `cargo test --locked --lib`: `open::` 58/58 passed (5 white-box stock-only ignored, including `open::commit::tests::all_binary_seams_both_paths`, `front_limit_postpones_cleanly`, `open::b5::*`, `open::checks::*`, `open::spirals::off_cycle_thick_strip_is_exact`); `runs::` + `pooled::` + `whole::` + `read::` + `rle::` + `open::commit::` 42/42 passed.
* Exact-head CI at `c519ca1c3aec`: all non-macOS checks green; cancelled `macos (macos-15, aarch64)` job `152782383125` verified via Actions API (`runner_id: 0`, `steps: []`, OPERATIONS exception). `roles.baseline` (`9a8eecd7db23`) matches current `origin/master` on `src/` and `examples/ab.rs`.

## Required remediation

1. Handle `validate --arms <name>` in `child.sh` (accepting `stock|e_wide|ber_wide|full_wide`, printing `ab validate/1 parallel` with exit `0`, rejecting unknown arms with exit `2`).
2. Update `measure.builds["research/composition-probes/flat-outq-wide-spell-lifetime/child.sh"]` and `roles.candidate` in `bench/cooperative/bench-flat-outq-wide-spell-lifetime-i9.json`, confirming `score.py --carry <NEW_HEAD>` passes.
3. Add `validate-bench-flat-outq-wide-spell-lifetime-i9:` in `.just/bench.just` plus a dry-run validator script exercising `ab validate run` over both batches, `m["builds"]` digests, `coop.validate` / `cm.validate_measure`, and `test_score.py`, and verify `ab-recipe-validation` passes in CI at the new head.
4. Update `B5.md` to match all 8 staged `src/runs.rs` sites (`c: u64` from `u8 as u64`), then request a fresh exact-head independent review.
