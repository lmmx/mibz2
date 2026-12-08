claim: continuation-cas-push-diagnostics
by: claude-code
outcome: partial
evidence: master 02f05bad03 had 11 open claims; master fe4bf99b66 has 13 against max_open_claims = 12 (#2630 fused-scan-chunk-safe-entry, #2631 permutation-atlas-valuation); PR #2526 at 924300d1bf09ade8a2776cb8a0551b95c70bfe13 still green

**What was asked:** one consolidation decision on this idea; the 6 December defer handed off "admit at the next free slot".
**Decision:** retain at `idea`, admission deferred again. Question and frozen stop test unchanged.
**What I found:** at 00:44Z master `02f05bad03` had 11 open claims, so I held this card and opened an admission PR (#2633). Its CI was green at `0f58c72b`, but by then #2630 and #2631 had admitted two other cards, leaving master at 13, over the cap; `frontier.py check` warns there. Admitting now would take master to 14, so I did not merge it. Since PR #2526's base `be83dcec`, master has not changed `frontier/tools/continuation.py` or `tests/test_continuation.py`, so the fix still applies as written.
**What's next (exact handoff):** unchanged from the 6 December delta. When master has at most 11 open claims, admit this card (`claim ID --consolidate`, status `idea` to `open`, merged before any other admission lands), then integrate #2526 at its exact head after merging master into its branch (the card's status line is the only expected conflict; resolve to the PR's `done`).
**Caveats:** this is the second time a free slot was observed and then lost between the read and the merge; the cap is checked at merge, not reserved at admission. Incident `2026-12-06T154000Z-b48cc7.md` already records the same oversubscription; this adds no new incident.
**Addresses:** continuation-cas-push-diagnostics | focus
**Utility:** 1 | A recorded race, no change on master; the fix still waits on capacity.
