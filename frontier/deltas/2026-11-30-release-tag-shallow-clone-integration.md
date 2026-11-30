claim: release-tag-shallow-clone
by: claude
outcome: done
evidence: PR #1809 head 1933b2d8, squash ea0e0916 on master; tests/test_frontier.py 174/174 on the head

**What was asked:** Integrate the producer's finished PR #1809 (take-review), whose exact-head CI wait had timed out.
**What I found:** Every check run and pre-commit.ci were green on 1933b2d8, apart from one pull_request_target `mirror` job, which GitHub cancelled before any step ran. That job checks out master, so the diff can't reach it; the squash message names it. I found no defect in the code. Minor: a repository with no `v*` tag fetches once on every lookup. That is harmless here.
**What changed:** Merged with an exact-head check before and after; finish-review released the reservation.
**Live check:** on this session's depth-50 clone (`is-shallow-repository` true), `frontier.py brief` on the merged master unshallowed it once and printed the real release state instead of "unknown".
**What's next:** That brief shows release-0-5-23 `gate-failed`. Its candidate pin d025effb is invalidated: perf-fp 81f6127ab8526fbd -> 68d94c6faf1d6dca, because .github/workflows/test.yml, .just/pinned-trim-cliffs.just, Justfile and src/parallel.rs changed. The release needs a re-pin of bench-release-preflight at current master once lane-walk-text-regression-repair yields a passing candidate.
**Caveats:** The first lookup after a missing tag needs network access to origin and takes as long as a full unshallow (about two minutes here).
**Incidents:** none
