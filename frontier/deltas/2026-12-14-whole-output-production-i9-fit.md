claim: decoder-composition--whole-output-first-touch-production
by: claude-code
outcome: partial
evidence: #3294 at d67a3c7b (FIT TO QUEUE, review 6328172967, reviewer instance b5e637e25dd9becd; earlier FIT TO QUEUE at 1bbc9159: 6323373963, 6323376434); CI green at d67a3c7b

**What was asked:** carry whole-output first-touch (#3294) to production for 0.5.26 (owner direction #3311, item 2).
**What changed:** the re-pin to the shipped `4 x input` first epoch was reviewed independently at the exact head and found FIT TO QUEUE. The recipe plan lives on #3294's branch, so the completion-row grant needs a master registration; this adds the waiting run card `whole-output-production-i9-queue` naming the recipe, the investigation and the reviewed pin d67a3c7b, as #3302 did for the pool.
**What's next:** take the completion row (`renew ... --queue-row bench-whole-output-production-i9 --pin d67a3c7b... --pr 3294 --review 6328172967`), land the one queue row, dispatch the ready signal (~28 min run), read back with `score.py`, record the rule 4 and §2d weighing, then merge master into #3294, carry test against 3bb09293, CI paired bench at the integration head, ledger row and gated merge.
**Also this session:** independent C6 review of #3312 (pinned-4 lazy 3/12): FIT TO MERGE (review 6328068709; code identical to #2703, evidence bundle re-verified, production builds the measured `mibz2-occ-3-12` arm, touched tests pass). I declined to review #3313, since it relaxes the release preflight's memory gate that #3294 relies on.
**Incidents:** none
