claim: decoder-composition--packed-quantum-uninit-spell
by: antigravity
outcome: partial
evidence: PR #3501 branch `research/packed-quantum-uninit-spell` candidate `6f9d7321663d6dc89b12e95f66ad70ac06292ec9` over post-#3577 `origin/master` `aef9da47f400679f83a2e221342494921e258cba`; prior independent review 6380484240 at `9f0dd1222336`; `research/composition-probes/packed-quantum-uninit-spell/B5.md` §4

Remediated both blocking defects from independent exact-head review 6380484240 (`9f0dd1222336`) after #3577 (`631ac4bf`) merged direct-page spelling and 8 KiB fused CLMUL/RLE1 settlement onto `origin/master` and #3502 completed:

1. **Composed directly onto post-#3577 `origin/master` (`aef9da47f400`):**
   - Updated `stage.py` for `construct_first_slot8(..., avx2)`, cleared `slot16_ready` on `!INDUCE` `inline_words`, and dispatched inside `Kernel::try_run_with_settle` so `ab-recipe-validation` stays green on `origin/master` and no mechanism is bypassed.
   - Added `process_chunk_uninit_avx2`, `ensure_uninit_cap`, `PageSettlementUninit<true>`, and `try_walk_u16_settle_uninit<true>` in `uninit_out.rs`, plus `PackedQuantumArena::try_walk_settle` in `packed_quantum.rs` (B5 proofs in `B5.md` §4).
   - Extended `tests.rs` with `settled_rle1_expansion_shrink_and_decode_parallel_10t` (dirty `0xA5` poison, RLE1 expansion/reallocation, zero-count shrink, and 4T/10T `decode_parallel` via `placed::contiguous`).
2. **Release-relevant complete contiguous `decode_parallel` physical i9 registration (`bench-packed-quantum-uninit-spell-i9`):**
   - Replaced `mibz2-inmem-lent` with complete contiguous public `mibz2::decode_parallel(&data, 10)` returning one `Vec<u8>` (838,800,784 B on `wikidata-x4.concat`, untimed `check-pq-x4` SHA-256 `02949df2...` across all four compiled binaries) plus four guard corpora (`wikidata`, `text-x8`, `text`, `random`; 2 batches × 8 rounds = 16 pairs, `batch_seconds = 1000`, `budget_seconds = 2000`).
   - Four standalone zero-dispatch fat-LTO arms over post-#3577 `origin/master`: `stock` (unmodified #3577), `u_only` (`UninitOut`), `u_o` (`UninitOut + ord_regw_pre`), and `p_u_s_o` (`PackedQuantumV4 + UninitOut + SelfDesc16/InlineLong + ord_regw_pre` driving `PageSettlementUninit<true>`).
   - Updated `score.py` to validate whole-output fields (`api_s`, `read_s`, `verify_s`, `wall`, `cpu`, `rss_kb`) without streaming-only `last_byte_s`.

**Local verification (serialized under `/tmp/mibz2-antigravity-1001-heavy.lock`):**
- `cargo test --locked --lib open::` (debug assertions + overflow checks): `66 passed; 0 failed; 5 ignored`.
- `valgrind --tool=memcheck --error-exitcode=99 --track-origins=yes` on `packed_quantum_uninit_tests` (4 tests, 108,825 allocs / 828 MB): **0 errors from 0 contexts**.
- `validate.py`: cold-built 4 distinct zero-dispatch fat-LTO binaries (`50e4f155...`, `abd9032b...`, `4466d9d5...`, `37d935d4...`), passed `ab validate run` on both batches, rejected `unknown_arm` with exit `2`, passed live 4-arm `smoke` JSONL -> `score.validate_sample_timing` (identical hash, no `last_byte_s`), and passed `test_score.py` (`10/10`, including full 5-corpus `score.verify()`).
- `bench/test_cooperative.py` + `bench/test_coop_measure.py` + `tests/test_experiment_lifecycle.py`: `72/72` OK; `score.py --carry HEAD` PASS; `frontier.py check`: `0 errors, 0 warnings`.

Next: await CI green on PR #3501 and obtain fresh independent exact-head B5 + workstation review (repairer cannot self-certify), then integrate, acquire `--queue-row bench-packed-quantum-uninit-spell-i9`, and signal ready.

incidents: none
