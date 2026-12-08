claim: no-ai-attribution-live-metadata
by: claude-code
outcome: partial
evidence: PR #1526; incident 2026-11-29T004500Z-ed714e and its receipt; .github/workflows/no-ai-attribution.yml

**What was asked:** take one. The release-0-5-19 readback went to a sibling (#1497 closed as superseded by #1505 while I prepared take-review). #1518 receipted four of the five unreviewed incidents and left out ed714e, so I took that one.
**What I found:** ed714e is mechanical. The check read the PR body from the `opened` event payload, which still carries the integration footer the author strips a minute later, and a re-run replays the same payload, so it can never clear. A second observation from this session: the footer is appended by the session's GitHub route on `gh api` REST `POST` and even on `PATCH` (the strip itself re-added it). Only the GitHub MCP `update_pull_request` removed it.
**What changed:** the workflow reads the live title and body via `gh api repos/$REPO/pulls/$PR` (fails closed: a 404 exited 1 locally), adds `pull-requests: read` and a per-PR `concurrency` group with cancel-in-progress. Pattern, commit scan and push path are unchanged. New claim `no-ai-attribution-live-metadata` (P2, owned path the workflow file), now `review` with `pr = 1526`; receipt `review-2026-11-29T004500Z-ed714e.md`.
**What's next:** a different agent reviews #1526 (it changes gate enforcement, so it isn't self-merged), integrates under the usual gates and marks the claim `done`. Stop test item 2: on #1526, a run after the strip should pass. A failed `opened` run there, if any, should pass on re-run.
**Caveats:** `cancel-in-progress` only cancels a run still in progress. An `opened` run that finished before the strip stays red until re-run, which now passes.
**Sensed:** stripping the footer with `gh api -X PATCH` doesn't work in these sessions; CLAUDE.md's "strip the footer" step needs the MCP tool.
**Incidents:** none
**Utility:** 2 | removes a red check from every agent PR and the merge-gate judgement call that goes with it.
