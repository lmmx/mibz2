claim: decoder-composition--direct-spell-fused-clmul-settlement
by: antigravity
outcome: partial
evidence: candidate c577982b1603809d07b38bfa79cd8d19243c2c93 on 0.5.31 baseline 682f189a82e3dad5a4899b9e09965ac04320da85; [README](../../research/composition-probes/direct-spell-fused-clmul-settlement/README.md); [B5](../../research/composition-probes/direct-spell-fused-clmul-settlement/B5.md); [recipe](../../bench/cooperative/bench-direct-spell-fused-clmul-i9.json); [validate.py](../../research/composition-probes/direct-spell-fused-clmul-settlement/validate.py)

Repaired all three blocking B5/correctness defects and all four non-blocking nits from
independent exact-head review `321db5b750bb3500` on PR #3491 (`ceec7138048f`), rebased/merged
onto 0.5.31 `origin/master` (`682f189a`), composed with 0.5.31 `placed::contiguous` direct
placement, and upgraded the physical qualification package for public `decode_parallel`
Wikidata x4 + 4 guard corpora:

- **B5 & soundness fixes:**
  1. Eliminated past-the-end GEP UB in `spell_codes_until_long` (`pair_end = p_cur.add(((cnt - start_wi) & !1) * 2); while p_cur < pair_end`); added `miri_spell_codes_until_long_exact_even_and_odd_slices` over exact zero-slack `Box<[u8]>` buffers.
  2. Made `write_u16_quantum32_fast` take `&mut [u8; 64]` and enforced `assert_eq!(dst.len(), len)` in `copy_long_slice`.
  3. Cleared `Runs::injective = false` in every `Runs` mutator (`load_shared`, `records_mut`, `front_with_syms`, `front_scalar_with_syms`, `front_avx2`, `front_compact_with_syms`, `front_scalar_compact_with_syms`, `front_avx2_u8`) and set it on completion; added `miri_runs_reuse_resets_injective_flag`.
  4. Resolved all four review nits: gated `process_chunk_slot8_avx2` on `feature = "out-scratch-flat"` (`cargo check --locked --no-default-features` zero warnings), aligned `B5.md` §3 prose with `src/crc.rs`, fixed `SeqRouted::invert_and_unrle_runs` `open_blocks` test counter on `NotHandled`, and fixed `PYTHONPATH` in `README.md`.
- **0.5.31 direct-placement composition & compiled-child qualification:**
  - Wired `invert_and_unrle_runs` into `src/placed/contiguous.rs` (`Decoder::plan` + `Buffer::finish`, zero new `unsafe`) so `unfused` and `fused` bypass `rle::plan` and `Buffer::finish` RLE1/CRC while `direct` isolates C1+E1+E2 on stock `rle::plan + finish`.
  - Updated `driver.rs`, `stage.py`, `child.sh`, `validate.py`, `score.py`, `test_score.py`, `.just/bench.just` (`validate-bench-direct-spell-fused-clmul-i9`), and `bench-direct-spell-fused-clmul-i9.json` to compare unmodified 0.5.31 `decode_parallel` (`stock`, 4.868 GB/s) against `direct`, `unfused`, and `fused` at 10T unpinned across `wikidata-x4.concat` (`838,800,784 B`) plus `wikidata`, `text-x8`, `text`, and `random` guards (`2 x 8` pairs + 1 warmup, `batch_seconds = 1000`, `budget_seconds = 2000`, `expect=34m`).
  - `child.sh` handles both `validate --arms` and `child`, cleans `-p mibz2` inside its shared Cargo target-dir, asserts `stock-child != probe-child`, and executes untimed `check-direct-spell-x4` on both binaries once per cache.
- **Verification:**
  - Real nightly Miri passed 6/6 B5 witnesses (`miri_open_kernel_small_columns`, `miri_slot8_default_a6a_parity_and_batch_straddle_mark`, `miri_clmul_detect_rle1_boundaries`, `miri_runs_reuse_resets_injective_flag`, `miri_spell_codes_until_long_exact_even_and_odd_slices`, and `-C target-feature=+avx2` `miri_slot8_avx2_and_injective_boundaries`).
  - Debug-assert `cargo test --locked --lib`: 289 passed, 0 failed; `cargo check --locked --no-default-features`: 0 warnings.
  - Compiled-child `validate.py`: 2/2 batches PASS, `test_score.py`: 8/8 PASS, `test_cooperative.py` + `test_coop_measure.py` + `test_ab_validation.py` + `test_release_plan_validate.py`: 62/62 PASS; live hashes exact on 6/6 checked-in corpora and exact error parity on 6/6 malformed fixtures; 0 hot-loop `vzeroupper` in `objdump`.

Next action: obtain fresh independent exact-head review (`Verdict: FIT TO QUEUE` + `Reviewer instance: <16 hex>`) at the new PR #3491 head (instance `29fc245faee09101` is producer on hold history), then merge PR #3491 under ordinary gates, acquire `--queue-row bench-direct-spell-fused-clmul-i9`, verify `ab_recipe_ci.py signal` per #3555, and dispatch on physical i9-10900K.

incidents: none
