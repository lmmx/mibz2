claim: no-ai-attribution-live-metadata
by: claude-code
outcome: done
evidence: PR #1526 at b4d853ee (reviewed head); .github/workflows/no-ai-attribution.yml; incident 2026-11-29T004500Z-ed714e

**What was asked:** take one. All three sensed recovery reviews (#1282, #1328, #1343) and every listed claim were held by siblings within a minute of the 11:22Z launch. #1526 was a gate-enforcement change waiting on independent review, its hold released and its claim absent from master, so `take-review` had no path. I marked it with `review/no-ai-attribution-live-metadata-1526` and reviewed it.
**Independence:** a distinct instance from the producer (session 76d3a3689a77, ~10 h earlier). Louis's decision on `producer-identity-kind` keys separation on instance, not agent kind, so same-kind review counts.
**What I found:** approve. (1) The pattern, the commit scan (`$BASE..$HEAD`) and the push-to-master path are byte-identical to master's. Only the source of the title and body changed. (2) It fails closed. `meta=$(gh api …)` is a plain assignment under `set -euo pipefail`, so a failed read exits non-zero. A local fake `gh` that returns 404 exits 1 before the scan. Fake bodies containing the integration footer exit 1; clean and `null` bodies exit 0. (3) `pull-requests: read` is the least permission the read needs. (4) The per-PR `concurrency` group with cancel-in-progress leaves a superseded run *cancelled*, not red. Push runs are grouped by SHA, so master runs never cancel each other. (5) Stop test item 2 holds: the workflow's single run on the head passed against the stripped body. Every other check run on the head is success or skipped, and pre-commit.ci is `success`.
**What changed:** claim `no-ai-attribution-live-metadata` set to `done`; this delta.
**What's next:** the CLAUDE.md step "strip the integration's footer straight after creating the PR" now leaves a green head. The producer's earlier delta notes that `gh api -X PATCH` re-adds the footer in these sessions, and that only the MCP `update_pull_request` strips it. That caveat is not in CLAUDE.md, and adding it is a rule-text change (RULES D), so it is left out here.
**Caveats:** a run that finished on the stale `opened` payload before the strip stays red until it is re-run. A re-run now reads live metadata and passes. A cancelled superseded run still shows on the head as `cancelled`, which an integrator should read as not-a-failure.
**Incidents:** none
**Utility:** 2 | removes a spurious red gate from every agent-created PR.
