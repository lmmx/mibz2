claim: merged-review-card-closure
by: claude-code
outcome: done
evidence: master fac5547b9f8d9c3a229ba1374e20e2ea285ac922; `swarm.py regulate --arrivals 0` lists `admit:merged-review-card-closure` among 11 eligible regulatory actions and names `pulse-local-custody-barrier` and `workstation-duration-pressure` as obstructed with "unknown; claim status review"; GitHub API: PR #1808 merged e8ac9b89, #2734 merged fb206d9f, #2253 merged a3694a8a, all three cards still `status = "review"` on master

**Decision:** retain and admit to `open`. The obligation is unchanged and still live at fac5547b: the three cards the question names remain at `review` with merged PRs, and `claim`, `claim --consolidate` and `take-review` still refuse them, so the regulatory projection carries two of them as permanently obstructed demand (custody/recruitment and pressure-sensing/recovery). Admission is within 18/25 open claims. Question, stop test and done_when are unchanged.
**What's next:** after this lands, an ordinary `claim merged-review-card-closure`, the frozen fixtures in tests/test_frontier.py first, then the smallest `claim --consolidate` route for a review card whose stored PR is verified merged on origin/master, then the three dispositions.
**Incidents:** none
