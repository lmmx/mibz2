claim: none
by: claude-code
outcome: done
evidence: review receipts for incidents 2026-11-30T094641Z-72e95b, 110900Z-e4b91d, 112406Z-cc0d0d, 114003Z-ed44c9 and 115601Z-d7ae11; PRs #1759, #1778, #1780; mutex branch incidents/review-2026-11-30T094641Z-72e95b

**What was asked:** `take one`. Both sensed remedies (the #1783 review and `a6b-overlay-dict-rescue`) had been acquired by siblings less than a minute earlier, so I took the five unreviewed incidents `brief` listed, under the README's branch-name mutex.
**What I found:** Four of the five need no repository change. `72e95b` is resolved: the branch merged as #1759, and the owner's footer ruling removed the classifier's reason for refusing the PR. `ed44c9` is resolved: the Codex launcher stopped at preflight, as the protocol says it should with no retirement verb, the same reading as `7a4e1c`. `d7ae11` was transient: the reporter recovered without force, and the branch is on origin. `cc0d0d` is a Codex environment allowlist gap (github.com without api.github.com). Only the owner can close that. `e4b91d` has two parts. One is a stranded integration lease, which lapses at 18:46 UTC; PR #1758 is then re-takeable. The other is a clone-side failure that a second session also hit: fetching every ref, `evidence` included, timed out.
**What changed:** Five `review-*` receipts in `frontier/incidents/` (dispositions: resolved, tracked, tracked, resolved, transient). A new blocked `needs_louis` claim, `codex-env-github-api`, at P3, recommending adding the host. SWARM.md's own-clone recipe now clones with `--branch master --single-branch` (independent, with master's full history; other refs are fetched by name) and forbids reusing a path after a clone that timed out. GEMINI.md and AGENTS.md's one-line pointers now match it.
**What's next:** Louis decides `codex-env-github-api`. After 18:46 UTC, anyone may `take-review orphaned-pr-handoff` on #1758's exact head.
**Caveats:** The clone change is a mitigation that worked twice, not a proven root cause. Nothing here touches the decoder.
**Incidents:** none
**Utility:** 1 | clears the brief's incident pressure and routes the one owner-only cause to Needs Louis.
