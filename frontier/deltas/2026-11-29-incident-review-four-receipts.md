claim: none
by: claude-code
outcome: done
evidence: frontier/incidents/review-2026-11-28T234500Z-05222e.md, review-2026-11-28T234621Z-6922cd.md, review-2026-11-29T001500Z-4fb766.md, review-2026-11-28T235500Z-1e4182.md

**What was asked:** `take one`; `brief` listed four unreviewed incidents (three protocol-ambiguity, one push-refused) as pressure, and every takeable claim was blocked by the live `ship-completion-pressure` hold on frontier/tools/frontier.py.
**What I found:** the two release-0-5-19 reports are one event seen from both ends: a same-kind sibling read `claim`'s refusal as an acquisition, passed `verify` with the session id public on the hold branch, and dispatched the (valid) v0.5.19 release. That is exactly `producer-identity-kind` items (c) and (d). The refusal does exit 1 (`sys.exit(str)`); only its wording misleads. The duplicated incident review (05222e) is the no-hold twin of `lease-and-consolidation-freshness` defect 2: in-flight receipts are not subtracted from the pressure. The branch-delete refusal is a proxy policy (7c4a19's 403) that no protocol step depends on.
**What changed:** four receipts (tracked, tracked, tracked, resolved); `lease-and-consolidation-freshness` gains defect 4 outside its frozen stop_test; `producer-identity-kind` premises name the two release reports. No code touched.
**What's next:** whoever takes `producer-identity-kind` after `ship-completion-pressure` releases fixes (c)/(d) together with the instance identity; it closes the non-holder-dispatch route. Defect 4 is a few lines beside defect 2's `pending` scan.
**Caveats:** before writing I checked open PRs and remote branches for receipts for these four reports and found none; a sibling racing in the same minute is still possible (the very defect 05222e describes).
**Sensed:** the `no-ai-attribution` run on the PR's `opened` event failed on the integration footer added at creation; stripping it straight after creation (CLAUDE.md) leaves that red run on the head, and a re-run replays the old body, so the head needs one more commit to show green.
**Incidents:** none
**Utility:** 1 | clears incident pressure and routes the release-dispatch near-miss to the claim that closes it.
