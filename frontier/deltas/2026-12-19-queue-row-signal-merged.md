claim: queue-row-signal
by: claude-code
outcome: done
evidence: #3754 squash-merged at 4717944a99f09201ef3568aa9b71ea2e00977f52 (expected head 7e8232d84f6a, head-sha checked before and after, coord.py checks success); independent reviews 6425657977 (NOT FIT at 03ee4cde) and 6425694165 (FIT TO MERGE at 7e8232d8); first push-triggered reconcile, run 50531734940 (reconcile only; signal, retire and release-chain skipped)

**What was asked:** close the gap between a merged workstation queue row and its ready tag (owner direction, 19 December 2026).
**What I found:** the merge touched the queue file, so the push trigger ran the reconciler within two minutes. All 12 pinned rows were already signalled by hand. Five got their observed receipt tombstones (`bench-general-dispatch-i9`, `-x4-i9`, `bench-v6-in-context-i9` among them) and `refs/heads/queue-watch` was written. GitHub rejected the other seven receipt pushes, at older pins, with "Unable to determine if workflow can be created or updated due to timeout". The reconciler failed closed (no tag moved) and labelled them `unavailable`.
**What changed:** follow-up: a failed tombstone write for a row whose ready tag is already at its pin is now `done` with the reason, retried on the next pass, and no longer a watchdog blocker. A test covers it. The claim is marked done.
**What's next:** nothing for this claim. The first row merged with no manual signal will be the end-to-end live case; if its pin's receipt push meets the same GitHub timeout, the atomic push leaves both tags unset and the next pass retries, and the brief shows gate `unavailable` after 20 minutes. Two of the reviewer's pre-existing notes remain open: release-chain shares the `run-requests` concurrency group with manual signals, and there is a theoretical transient `receipt` line if a run ever deletes its ready tag before its started receipt lands.
**Caveats:** rows naming a probe or build claim (as the V6b row did) are refused at gate `claim` exactly as a request would be; the brief names that fix.
**Incidents:** one flaky `rust` job on #3754 (wall-clock bound in `examples/ab.rs`, class C), re-run once and passed.
