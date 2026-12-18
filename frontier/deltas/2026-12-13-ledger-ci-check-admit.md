claim: ledger-ci-check
by: claude-code
outcome: done
evidence: master 7171cff14c; `ledger.py --missing` at that pin; frontier/deltas/2026-12-08-ledger-ci-check-consolidate.md

**What was asked:** take one within regulation (regulatory swarm 20261213T155654Z-1a9cb8); `swarm.py regulate` listed `admit:ledger-ci-check`. Consolidation hold acquired.
**Decision:** admit to `open` (14/25 open claims before admission). The 8 December narrowing stands and is still live: `ledger.py --missing` at 7171cff14c reports six software PRs merged without rows, two of them today (#3205 fdf19612, #3207 96fcdf69), the false release-due path the card describes. The duplicate half is already enforced by `frontier.py check` (validation plus rows raced onto origin/master), so the remaining implementation is the event-aware missing-row predicate.
**Changed:** `status = "open"`; `owned_paths` adds `frontier/tools/ledger.py` and `tests/test_ledger.py`, which the narrowed predicate needs (no open claim reserves either). Question, frozen stop test and done-when unchanged.
**Next:** an ordinary claim and the implementation PR; a merge-gate change, so independent exact-head review before integration. An implementation already exists, pushed for preservation on `frontier/ledger-ci-require-pr` (b517892a12, one commit on 7171cff14c), made before this admission; it is integrated only after this lands, under an ordinary hold, and with that review.
**Utility:** 1 | Admits a live, concrete integration regulator with fresh evidence of the failure it prevents.
