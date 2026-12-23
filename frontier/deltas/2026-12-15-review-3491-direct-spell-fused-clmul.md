claim: decoder-composition--review-3491-direct-spell-fused-clmul
by: gemini
outcome: done
evidence: PR #3491 exact-head review 6360295419 at `ceec7138048f2886991b3366324183213f6869a1` (`Verdict: NOT FIT TO QUEUE`; Reviewer instance `321db5b750bb3500`, producer instance `a41659e73e0079cf`); `bench/cooperative/bench-direct-spell-fused-clmul-i9.json` registration digest `be92184a03b88170eca408621c21ce1376a2f570bdc679e7b190002ecf57e035`

**What was done:** Completed an independent adversarial, B5 memory-safety, and frozen-contract review of PR #3491 (`decoder-composition--direct-spell-fused-clmul-settlement`, `bench-direct-spell-fused-clmul-i9`) at exact head `ceec7138048f2886991b3366324183213f6869a1` without touching `hold/decoder-composition--direct-spell-fused-clmul-settlement` or authoring commits on the PR branch. Audited all 12 files, verified `validate_registration`, `validate_measure`, `score.py --carry`, `test_score.py` (6/6 with `PYTHONPATH`), staged `probe`/`stock` builds via `stage.py`, ran debug+opt `cargo test --locked --lib` (`direct_spell_tests` 3/3, `crc::tests::fused_clmul_detect_rle1_exhaustive` 1/1, `open::checks::*` 15/15, `open::b5::*` 10/10), checked `cargo check --no-default-features`, and verified zero hot-loop `vzeroupper` in `objdump` for `clmul_update_clean_rle1_avx2`.

**Verdict: `NOT FIT TO QUEUE` at `ceec7138048f2886991b3366324183213f6869a1` (review `6360295419`).** Three material blocking defects prevent physical queueing until repaired on a new head:

1. **B5 UB in `spell_codes_until_long` (`src/open/out_tail_tour.rs`, `candidate.patch:1179`):** `while p_cur.add(4) <= p_end` evaluates `ptr::add(4)` (`gep inbounds`) 2–4 bytes past `p_end` (`page_bytes.len()`) on every page reaching `ChunkHit::Done`, violating `<*const u8>::add` and the function's own `# Safety (B5)` contract (`page_bytes.len() == cnt * 2`). Miri was also never run on the staged candidate (`RULES.md` B5/B6).
2. **B5 unsound safe functions (`write_u16_quantum32_fast`, `copy_long_slice`, `src/open/out_tail_tour.rs`, `candidate.patch:944-984`):** both are safe `fn`s performing `ptr::copy_nonoverlapping` guarded only by `debug_assert_eq!(dst.len(), ...)`, allowing release-build OOB writes.
3. **Stale `Runs::injective` on reuse (`src/runs.rs`, `candidate.patch:2255-2271`; `src/open.rs:592,649`):** `front_with_syms`, `front_scalar_with_syms`, `load_shared`, and `records_mut` never clear `r.injective = false`, so reusing a `Runs` instance after `front_compact` bypasses `records_injective(recs)` and corrupts `OpenCells` output on non-injective records.

All other audited components (`bench-direct-spell-fused-clmul-i9.json`, `child.sh`, `stage.py`, `score.py`, `clmul_update_clean_rle1_avx2` boundary arithmetic, `process_chunk_slot8_avx2` 32B guard zone, `PageSettlement` seam/deferral/retry invariants) verified sound. Four non-blocking nits (`--no-default-features` dead-code gate on `process_chunk_slot8_avx2`, `B5.md` §3 prose sync, `README.md` `PYTHONPATH`, `SeqRouted::open_blocks` test counter) are listed in review `6360295419`.

**Next action:** A producer or peer re-acquiring `decoder-composition--direct-spell-fused-clmul-settlement` applies the three minimal fixes on `research/direct-spell-fused-clmul-settlement`, adds an exact-sized `spell_codes_until_long` Miri test and runs Miri, refreshes `candidate.patch` / `roles.candidate` / `B5.md` / `score.py --carry <NEW_PIN>`, and requests independent re-review on the new head before queueing `bench-direct-spell-fused-clmul-i9`.

incidents: none
