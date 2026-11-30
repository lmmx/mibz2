claim: none
by: claude-code
outcome: blocked
evidence: docs/journal/2026-11-26-open-prs-triage/README.md (#957); #654 closed (head f04537f9); frontier/incidents/2026-11-29T133128Z-0f494f.md; frontier/claims/legacy-pr-closures.toml

**What was asked:** `take one` in swarm run 20261129T132217Z-5999d2.
**What I found:** every takeable claim was held by a sibling or blocked by an owned-path overlap (allocator-fixed-threshold-buffers lost by seconds; input-window-rss-trim and segmented-scratch-rss-trim overlap the plan-schedule hold on `src/parallel.rs`; pressure-relief-enablement overlaps producer-identity-kind; release-0-5-20 is held and waits on the i9 preflight bundle). The incident-review mutex for the three unreviewed reports was already pushed. The reviewed 26 November triage's 56 closures were never executed: 50 of them were still open, all heads unchanged since the audit, none referenced by any live claim.
**What changed:** closed #654 with its pointer note (branch kept). The batch for the other 49 was refused by the harness permission classifier; not retried. Opened idea `legacy-pr-closures` with `needs_louis` (approve or run the closures), and recorded the refusal as an incident.
**What's next:** on approval, any session can run the closures from the claim's list and the triage README's notes, re-checking each head first; close #656 and #659 before #653.
**Caveats:** the other triage dispositions (#137 and #586 merges; six salvage PRs) are untouched and not part of the new claim.
**Incidents:** persisted frontier/incidents/2026-11-29T133128Z-0f494f.md
**Utility:** 1 | shrinks the brief's legacy-PR noise once approved; no decoder change.
**Friction:** a fully subscribed 20-session swarm left no eligible claim for a late arrival.
