claim: decoder-composition--packed-quantum-uninit-spell
by: antigravity
outcome: partial
evidence: PR #3501 branch `research/packed-quantum-uninit-spell`, independent review 6382096268 (`NOT FIT TO QUEUE`) at `35d7f2638e17542b5ee4a6fd092ac036125f7d0d`, B5 aliasing repair commit `38b3746cdbcbe254d95fdf00c8f78bcf66b9d532`, pin commit `243e0d4fed85757aabbacda46c3c4b718ba997fc` (registration digest `26ad1263e3928e5c5edb54450ca57781c55e05ce9b52060cf3a44dd1a88d016a`), `research/composition-probes/packed-quantum-uninit-spell/B5.md` §4

Independent exact-head B5 review (`6382096268`, reviewer instance `63f3ddd9de06f8d8`) at `35d7f2638e17` found three Rust pointer-aliasing UB defects (Stacked Borrows / Tree Borrows) in the post-#3577 settlement tour and evacuated packed-quantum spellers (invisible to Valgrind and missed by root-only Miri CI), then re-acquired the investigation and repaired all three plus both hardening notes:

1. **`uninit_out.rs` (`try_walk_u16_settle_uninit`):** Replaced overlapping `out.as_ptr()` + `out.as_mut_ptr()` with `raw_uninit_slice(out, n + OUT_SLACK).split_at_mut(safe_top)` (disjoint `(head, tail)`, matching stock `src/open/out_tail_tour.rs:747-756`). Added raw-pointer write helpers (`write_slot16_ptr`, `write_bytes_ptr`, `write_long_inline_ptr`). Guarded `ensure_uninit_cap` in `PageSettlementUninit::settle` by `if top.is_none()` and added explicit `d + l <= ceiling` checks before short-word writes in `spell_evac_u16_settle_uninit`.
2. **`packed_quantum.rs` (`spell_phase2_settle`, `spell_phase2`, `spell_evac_quantum_tail*`, `spell_evac_page_from*`):** Scoped `raw_uninit_slice(out, n + OUT_SLACK).split_at_mut(safe_top)` per page before `st.page` in `spell_phase2_settle` and eliminated every `&mut [MaybeUninit<u8>]` / `out` / `buf.len()` reborrow while `dst_ptr` or `page_ptr` is live by caching `buf_len` up front and using `write_slot16_ptr` / `write_long_inline_ptr` / `write_bytes_ptr`. Updated `B5.md` §4.

**Local verification (serialized under `/tmp/mibz2-antigravity-1001-heavy.lock`):**
- Debug `cargo test --locked --lib open::` + `valgrind --tool=memcheck --error-exitcode=99 --track-origins=yes` on `packed_quantum_uninit_tests` (lock request `23:18:43Z`, acquired `23:21:28Z`, released `23:23:16Z`; two earlier 30s/60s lock attempts timed out under sibling contention): **66 passed, 0 failed, 5 ignored**; Valgrind **0 errors from 0 contexts** (106,550 allocs / 827 MB).
- `validate.py` at `243e0d4fed85` (lock request `23:28:27Z`, acquired `23:30:30Z`, released `23:37:40Z`; one earlier 240s lock attempt timed out): 4 distinct zero-dispatch fat-LTO binaries (`7589f982...`, `f1ce486d...`, `ced3e300...`, `1ef7b567...`), `ab validate run` PASS on both batches, `unknown_arm` rejected with exit 2, 4-arm compiled `smoke` JSONL -> `score.validate_sample_timing` PASS (identical hash, no `last_byte_s`), `test_score.py` 10/10 PASS.
- `score.py --carry HEAD` PASS (`26ad1263e3928e5c5edb54450ca57781c55e05ce9b52060cf3a44dd1a88d016a`); `frontier.py check` PASS.

Next: await CI green on the repaired PR #3501 head and obtain a fresh independent exact-head review (reviewer instance distinct from producers `1ad140ec`, `0001cfda`, `ae9d7a97` and repairer `63f3ddd9de06f8d8`), then exact-head squash-merge (preserving `research/packed-quantum-uninit-spell`), acquire `--queue-row bench-packed-quantum-uninit-spell-i9`, append behind release rows, and signal `ready/bench-packed-quantum-uninit-spell-i9`.

incidents: none
