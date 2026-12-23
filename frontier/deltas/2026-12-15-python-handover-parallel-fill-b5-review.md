claim: python-decompress-shrink-behind
by: claude-code
outcome: partial
evidence: B5 review on #3405 at 0b5ba185 (review 6347783338); test-only correction at 2f2e0ae4; CI miri job at 0b5ba185 ran all three handover::b5::miri_* tests

**What was done:** I took #3405's integration reservation (`take-review`) and, having had no part in the claim, wrote its B5 independent adversarial review. **I found no safety defect.** The only `unsafe` (`bytes_from_vec`'s raw slice) is unchanged. Its obligation, that every byte of `dst` is written before `obj` returns and that nothing else reaches it, still holds:
- the per-step pieces tile `tail` and `from` exactly;
- copiers write disjoint `&mut` subslices and are joined before `src` is truncated;
- a refused `spawn_scoped` (an EAGAIN or pids limit) returns `Err`, and its piece is written after the join.

My own mutations were caught: skipping the fallback, offsetting it by a piece, and dropping the calling thread's last piece. An equivalent reordering passed, as it should. The review found one non-blocking defect, in test hygiene. The process-wide `REFUSE_SPAWNS` static leaked into the copiers test when libtest ran the two tests together, so coverage of the real copier path, under Miri's race detector too, was nondeterministic. I replaced it with a `thread_local!`. This is test-only, and the skip-fallback mutation now fails only the refusal test.
**What's next:** merge #3405 at the exact head after 0.5.28 publishes at the waived pin `bb6d710c` (RELEASING §2a; #3420), for 0.5.29. I hold the reservation.
**Incidents:** none. A `pre-commit` job at 2f2e0ae4 failed installing clippy (a rustup component conflict), before any lint ran; it was rerun by this push.
**Utility:** 2
