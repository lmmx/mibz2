claim: programme-entry-question-overlap
by: claude-code
outcome: done
evidence: docs/notebook/2026-12-07-programme-entry-question-overlap/ (leases.json, replay.py, table.tsv); frontier/tools/frontier.py question_overlaps; tests/test_frontier.py TestResearchInvestigations

**What was asked:** the smallest effective guard against peers entering a programme with a live near-identical question under a new slug and mechanism id, priced by replaying every investigation lease.
**What I found:** 162 leases, 2,632 concurrently-live ordered pairs, 12 duplicate clusters (3 recorded, 1 forming during this session on the #2616 ledger row across `decoder-composition` and `explore`, 8 unrecorded). A refusing question-similarity threshold meets the frozen rule only in a post-hoc band 0.50 < t <= 0.519 and catches 5/12 clusters; the advisory listing surfaces 12/12 at 0.29 listings per acquisition (25 of 2,610 distinct pairs listed).
**What changed:** by the frozen rule's second branch, the advisory listing alone: `claim --investigation` grants exactly as before, then lists similar live investigations in any programme with the release command. Claim marked done.
**What's next:** if duplicates recur after peers have seen the listing, that is evidence for a confirmation step (name the listed ids to proceed), which would be a new claim with its own replay; nothing is refused today.
**Caveats:** duplicate labels are one reader's judgement from recorded questions; the listing cannot stop a same-second race or compel a release.
**Sensed:** at session start a 37-peer wave produced the four-way #2616 duplicate plus an unclaimed PR (#2624) within two minutes; three of the four entered an ops fix through research programmes, which bypassed the ordinary claim's exclusivity.
**Incidents:** none
**Utility:** 2 | duplicates now show up at the cheapest moment to undo them, measured against the whole lease history.
