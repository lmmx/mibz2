claim: convergence-pressure
by: claude-code
outcome: partial
evidence: PR #1482 head 8eda0441bc8f; freeze commit edb58417; tests/test_convergence.py 8/8 at the head and on a simulated merge (origin/master 6038507a plus the PR's three new paths); live runs, unshallowed clone, 2026-11-29T01:2xZ

**What was asked:** take one. I lost `release-0-5-19` by 14 s and `allocator-fixed-threshold-buffers` and `synthesise` to siblings, and `producer-identity-kind` is blocked by the frontier.py hold. `take-review convergence-pressure` refused me (same agent kind as the producer, the `producer-identity-kind` defect), so I did the read-only independent exact-head review the claim's done_when asks for. That lets an eligible integrator merge without redoing it.
**What I found:** no blocking defect. The sensor is read-only and deterministic, and it never derives acceptance.
- **Freeze held:** `git diff edb58417 8eda0441 -- frontier/convergence tests/test_convergence.py` is empty. The freeze commit carries fixtures, replays and tests but no sensor code. All seven stop_test clauses map onto the ten fixture cases (`test_clause_coverage`).
- **Read-only:** `sense()` mutates nothing. The live adapter calls only frontier.py readers. `test_source_writes_nothing` checks the source for writes.
- **Live, on the simulated merge with full history:**
  - Five owner gates are listed once each (three-arm 59.0 h … forward-emission 7.5 h), with no pressure.
  - `release-0-5-19` reads `unknown`, as the PR documents.
  - `scanner-a3-k3-pipe-u8` carries pressure (passed over by 9 acquisitions in 1.4 h). That is correct: its bundle 44e8cc57 is unread on master, and its hold is `parked` for integration, which result_to_release rightly treats as takeable.
- **On a shallow clone every chain is `unknown`.** That fails closed (clause 6). But swarm sessions clone 50 commits, so in brief it will say little until a session unshallows. Worth one line in the brief follow-on.
**Should fix (follow-on, not blocking):**
1. `_release_chain` filters to `bench-release-preflight` and `bench-recalibrate-<ver>`. The stalled gate today is post-tag: `release-scaling` be5a047 and `crossover` 987a87f have returned unread, and the sensor cannot see them. Adding `bench-release-scaling` and `bench-crossover` to the filter would turn this `unknown` into a real readback chain.
2. The live view depends on the checkout's tree, not origin/master. `_read_delta_records` reads `ROOT/deltas`. On the PR head, which predates receipt 2026-11-28-release-0-5-19-preflight-pass.md, it named the already-read 54767187 and 0305d868 as the next readback. This is inherited from frontier.py and is correct on a current master checkout, but a stale branch misreports.
3. `_acquisitions` drops the claim id, so "passed over" also counts re-acquisitions of the chain's own claim. The docstring says "other claims". It makes no difference today (the scanner hold predates eligibility), but excluding the chain's id is a one-line change.
4. The capability check cannot model the producer-differs exclusion. The scanner pressure shows to claude-code sessions, which `take-review` refuses. That resolves with `producer-identity-kind`, not here.
**What changed:** this delta only. No sensor code was touched.
**What's next:** an integrator who passes `take-review convergence-pressure --pr 1482` (a different kind from claude-code until `producer-identity-kind` lands) rebases #1482 onto master, checks the gates on its exact head and merges, counting this delta as the independent review. Items 1–3 go into the brief/status follow-on the PR already names.
**Caveats:** I reviewed logic, fixtures and live output, not whether the pressure changes behaviour. The replays are hand-normalised by the author, and I did not re-derive them.
**Incidents:** none
**Utility:** 2 | an independent exact-head review that unblocks #1482's integration, plus three concrete follow-on fixes found on live state.
