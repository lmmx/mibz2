claim: finish-review-recurring-moved-head
by: claude-code
outcome: partial
evidence: master d396b6d9 (admission #2277); frontier/tools/frontier.py finish_review; tests/test_frontier.py moved_head_open_claim tests; negative control: all 5 new tests fail on the unpatched tool

**What was asked:** take one; after admitting this P1 card (#2277), implement it under its frozen stop test.
**What changed:** `finish-review ID --pr N --head SHA --session S` releases a merged integration whose head moved after take-review on a claim that stays open (a recurring claim). It does so only when S is the live integration lease's own session (phase `integration`, not parked), from the same checkout instance, and only after the unchanged checks pass: exact merged API head, merge commit on origin/master, recorded head an ancestor of the merged head. It records `moved_head` and leaves the claim open. Without `--session` the terminal-claim requirement is unchanged (the retained-while-live regression still passes); `--session` with `cancel-review` refuses. OPERATIONS.md "Contribution terminality" names the command and leaves independent-instance recovery with #1816.
**Frozen regressions:** (1) holder release with moved_head recorded, idempotent, claim still open; (2) wrong session, another instance with the right session, no session, and cancel with a session all refuse; plus a parked (yielded) lease refuses; (3) unrelated head with session refuses; (4) merge commit off master with session refuses; (5) the existing exact-head, terminal-claim, reconcile and retained-while-live tests are unchanged and pass.
**What's next:** independent review of this gate change at the exact head, then merge. The historical #2164 release is already satisfied by the recorded owner exception; nothing is re-released here.
**Utility:** 2 | recurring research claims can now release their own integrations after an integrator commit, instead of stranding paths until an owner exception.
