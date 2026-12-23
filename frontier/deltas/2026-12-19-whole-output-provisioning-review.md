claim: whole-output-provisioning
by: claude-code
outcome: partial
evidence: PR #3709 review 6422759041 at b670927f2e035b00e21bf86bd1e46c2d02cbe002 (Verdict: FIT TO QUEUE, Reviewer instance a2146a8b8209dc63); `i9/score.py --carry b670927f…` → registration 6407a2fc569858df55b26838fd36e9c28af543a9cfb218048dae8db6730ec910; `i9/validate.py` PASS at b670927f

**What was asked:** an independent review of PR #3709 and its `bench-direct-prefault-i9` registration. In particular, does its pre-fault arm re-test the first-touch helper that already ships (#3294, then #3366) or the owner's 13 December production direction for r1 (`0a276e1a`)?
**What I found:**
- **It does not re-test production.** That helper is in `whole::assemble`, the fallback `decode_parallel_shaped`. The measured cell (i9, 10T, unpinned) takes the direct contiguous route (#3486), which reserves its destination with `try_zeroed` and pre-faults nothing. B1 is worker-side `MADV_POPULATE_WRITE` with no second thread. Dead-ends row 169 names that as a distinct, unregistered idea.
- **The recipe is fit to queue.** Pins carry, the scorer fails closed on route, hashes and arm assignment, and the staged smoke is byte-exact.
- **The PR had one integration defect.** It conflicted with master in `frontier/dead-ends.tsv`. Resolving that by merging master in would have broken `--carry`, which needs the pin's `src/` to equal candidate `1f2f51c8`, so the recipe could never have been queued.
**What changed:**
- I pushed `b670927f`, which removes only the branch's two appended dead-ends rows. `src/` and the harness are unchanged.
- This PR adds those two rows verbatim to `frontier/dead-ends.tsv`.
- I posted the exact-head review.
- I took no hold, because the reviewer must stay off the investigation's hold history.
**What's next:** a different instance re-acquires `whole-output-provisioning` and merges #3709 at exactly `b670927f` under the ordinary gates, once CI is green there. It then reserves the completion row with `--queue-row bench-direct-prefault-i9 --pin b670927f2e035b00e21bf86bd1e46c2d02cbe002 --pr 3709 --review 6422759041`, then runs `queue_rows.py --write whole-output-provisioning=15m`. The pin is the PR head, not the merged master commit. Instance `a2146a8b8209dc63` must not do this, or its review becomes ineligible.
**Caveats:** the README's Part 4 says `mpw_min_cap = 0` for the plain arm, while the staged code passes `usize::MAX` as the threshold and reports 0. Part 5 says the Arm (c) API shape is already in `needs_louis`, but the card defers it. `sys_s` and `minflt` include the input's 4× expansion in both arms.
**Incidents:** none
**Utility:** 2 | unblocks a CODE RED admission obstruction (#3709 unmergeable) and leaves an exact handoff for the queue row.
