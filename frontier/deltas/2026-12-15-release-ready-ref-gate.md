claim: release-ready-ref-gate
by: claude-code
outcome: done
evidence: merged #3433 at 0fe811fd (independent review 6350369958 at 00dbbd9f, no blocking findings); bench/run_requests.py check_release_refs; bench/test_run_requests.py ReleaseRefGate (87 tests green); .github/workflows/run-signal.yml; bench/workstation-queue.txt refs= pins

**What was asked:** make every issuer of a `ready/<recipe>` tag refuse, fail-closed, unless the release references the recipe's queue row names exist on origin at the expected commit (owner direction, 15 December 2026).
**What I found:** the 0.5.28 race (ready tag issued 8 s before Deploy Release created `v0.5.28`) is closed mechanically at both issuers that exist: the `run-signal.yml` manual `ready` path and `run_requests.py reconcile`. No release-workflow step issues a ready tag; §5 queueing goes through the manual path.
**What changed:** `refs=<tag>@<40-hex peeled commit>` is a new queue column beside `args=`/`expect=`, so `run-queue.sh`, `await-submit.sh` and `receipt.sh` parse rows unchanged. `check_release_refs` refuses an absent tag, a tag at another commit (annotated tags compare by peeled commit, not tag object), an unpinned `args=` release tag and a malformed pin; an unreadable origin is `Unavailable`, never a pass. The three 0.5.28 release rows carry their pins; RELEASING §5.1, OPERATIONS and the queue header name the ordering. 11 new tests cover the race, wrong commit, lightweight and annotated tags, the tag-object pin, unpinned and malformed pins, and the `check-refs` command.
**What's next:** the next release's §5 queueing must add `refs=` pins in its queue-only PR; the gate then applies without further steps. Confirm after merge that a manual `ready` dispatch for a release recipe runs `check-refs` on the runner.
**Caveats:** only release-shaped `args=` tokens (`[prefix-]vN.N.N`) are treated as references; bare commit args are not checked. The workflow step is exercised through the tested CLI, not a live dispatch.
**Incidents:** none
