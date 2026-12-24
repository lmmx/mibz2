claim: low-thread-open-unification
by: claude-code
outcome: partial
evidence: branch build/low-thread-worker-only-validity-repair (this commit, on top of #3402's head 1fbbc3f7); C6 review on #3402 (02:57Z, instance 50727b0b61082b0c); owner direction #3420

**What was done:** the owner's direction (#3420) was to repair #3402's statistical validity rule before any data is collected. I made that repair as one commit on top of #3402's head.
- **The rule:** #3402's all-cells gate ("A/A interval contains 1") made a null bundle INVALID with probability up to ~40%. I replaced it with #2663's readability rule, the one OSF and u8-handover use, which was one of the two fixes the C6 reviewer accepted ("with that change alone, FIT TO QUEUE"). Under it, a cell is unreadable only when its A/A interval lies wholly outside the band. An unreadable cell never supplies a gain, and a loss in it gives INCONCLUSIVE, never PASS.
- **What is unchanged:** the candidate, recipe, arms, grid, budget, hashes and PASS bars.
- **Tests:** `score.py` and `test_score.py` implement the amendment; 19 tests pass. These include an A/A interval that excludes 1 inside the band (readable), unreadable primary and guard losses (INCONCLUSIVE), a primary corpus with no readable cell, and STOP taking precedence.
- **Reviewer notes 1 and 3 in ADOPTION.md:**
  - The carry condition now reads "default-build decoder inputs unchanged", checked by path and `cfg`. This holds for master against the base: since `6a1a0d5a` only `src/python.rs`, `src/handover.rs` and their gated module lines have changed.
  - The 3-thread `pattern`/`onebyte` coverage gap is now stated.
- **No physical data of this recipe existed** when the amendment was made.

**What's next:** whoever acquires `low-thread-open-unification` with `take-review --pr 3402` fast-forwards `build/low-thread-worker-only-on-master` to this commit. The C6 reviewer, or another independent agent, then confirms the implementation matches the named fix, and the run is queued on the i9. I could not take the reservation: `aarch64-neon-pmull-kernels` was held successively until 13:59, and it overlaps on `src/parallel.rs` and `src/lib.rs`, which this commit does not touch.

**Incidents (mine, disclosed):** I merged records PR #3426 while a rerun of its `check` job was still queued. My script did not stop on the `checks` gate's `pending`. All other checks were green, and the earlier failure had been only the PR body's missing `Claim:` line. The rerun then failed with "a row for PR 3405 already recorded on origin/master". That rerun happened after the merge, so it was comparing against master that already held the branch's own row. Master has exactly one 3405 row, and local `frontier check` shows only the 4 pre-existing errors. The gate still requires green before the merge, not after it.
**Utility:** 2

23 December schema correction. The original branch at `ea1c945d` used `outcome: handoff`. The frontier validator accepts `partial` for this unfinished handoff. The evidence and decision above are unchanged.
