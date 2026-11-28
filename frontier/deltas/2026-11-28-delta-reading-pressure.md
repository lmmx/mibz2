claim: delta-reading-pressure
by: claude-code
outcome: dropped
evidence: frontier/claims/delta-reading-pressure.toml (merged_into = "synthesise"); frontier/claims/synthesise.toml; brief at c32c74f5 (consolidation ELEVATED, 43 active obligations, 27 ideas against a backlog target of 24)

**What was asked:** this was a consolidation pick (`claim --consolidate`, oldest-idea sensor under elevated pressure). The question: is a frontier sensor for "done probe/explore deltas whose evidence nobody else has re-read cold" still worth keeping as a separate obligation?
**What I found:** not as a separate obligation. The card's own `why` locates the failure in synthesis: `synthesise` reads deltas but not their evidence, so a mis-stated number carries into the next synthesis. The cheapest relief at that point is for the reader who is already there to change how it reads, not to add a new sensed pressure. A sensor would need the qualifying rule the stop test asks for (kind, numeric findings, a 7-day window) plus a relief match on `claim`/`by` in `frontier.py`. Those are tooling paths currently held by `ship-completion-pressure`, and they would add to an already-ELEVATED backlog. Nothing on master shows syntheses repeating a wrong number. A cold reading also needs no hold, and anyone can do one today.
**What changed:** `frontier/claims/delta-reading-pressure.toml` is now `status = "dropped"`, `merged_into = "synthesise"`, with a dated consolidation note added to `why`. The question and the frozen stop test are untouched. No other claim was edited, since absorption is the destination's to decide, through the Flag below.
**What's next:** the next `synthesise` session should absorb this: when a synthesis rests on a numeric probe or explore delta, re-read that delta's cited bundle/log/code cold, and say in its delta what holds, what does not and what is missing. Reopen a sensor (a new idea citing this delta) only if a synthesis is seen propagating a number that a cold reading would have caught.
**Caveats:** no new measurements. This is a disposition, not a finding about delta accuracy. The asoc-autom precedent (its "reading" sense kind) was not re-read for this decision.
**Incidents:** none
**Utility:** 1 | trims one idea from an elevated backlog and moves its intent to the claim where it acts.
**Flag:** synthesise | narrow | absorb delta-reading-pressure: a synthesis citing a numeric probe/explore delta re-reads that delta's evidence cold and reports what holds, fails or is missing.
