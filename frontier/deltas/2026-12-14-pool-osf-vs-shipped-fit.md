claim: decoder-composition--pool-osf-vs-shipped
by: claude-code
outcome: partial
evidence: #3296 at aafed4f1 (FIT TO QUEUE, review 6323378283, reviewer instance d73c413dda7f0dff); #3297 at 58d23a6c (NOT FIT, 6323378343)

**What was asked:** one matched i9 comparison of the pool with OSF against the shipped decoder (#3288 b/c).
**What changed:** this supersedes the "conditional follow-up" parking recorded on #3296's branch, which assumed #3297 would run. The independent review found #3296 fit at its exact head and #3297 not fit, and #3297's author has departed. So #3296 is the one registration to queue. Added the waiting run card `pool-osf-vs-shipped-i9-queue` naming the recipe, the investigation and the reviewed pin aafed4f1, which the completion-row grant reads.
**What's next:** once CI is green at aafed4f1, take the completion row (`--queue-row bench-pool-osf-vs-shipped --pin aafed4f1... --pr 3296 --review 6323378283`), add one queue row behind the 0.5.25 work, and publish a run request. Then read back against the frozen rule. #3297 stays registered and unqueued, as the whole-Vec follow-up after #3294.
**Caveats:** #3296's own description and branch delta still carry the superseded conditional wording. Pushing a correction there would move the reviewed pin, so this delta on master is the authoritative record.
**Incidents:** none
