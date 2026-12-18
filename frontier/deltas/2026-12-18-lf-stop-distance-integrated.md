claim: decoder-composition--lf-stop-distance
by: claude-code
outcome: partial
evidence: PR #3509 merged at exact head 6672431cec8cfab90df8cbe67ec9a8d4b002f10a as de3cab4c153a5cf18ea3452aa8518b8f68f54b5f; [record](../../research/composition-probes/lf-stop-distance/README.md), [transfer](../../research/composition-probes/lf-stop-distance/TRANSFER.md), [recipe](../../bench/cooperative/bench-lf-stop-distance-i9.json)

Took the sensed integration remedy for #3509 and merged it under the
ordinary gates: head-sha before and after, Actions validation success at
the exact head, mergeable clean, no new or changed `unsafe`, research,
recipe registration, one validate recipe and a delta only.

The investigation's verdict is unchanged and still partial (2026-12-15
delta): random and records improved at 1T in the cloud, text at 1T and 4T
inconclusive, and the separate memory series reversed 1T records to
1.146 [1.012,1.298].

Open obligation, not taken here: an independent exact-head review of
`bench/cooperative/bench-lf-stop-distance-i9.json` and its child build
(LIFECYCLE.md: `Verdict: FIT TO ...` by a reviewer outside this
investigation's hold history, which now includes this session). Only
after that, recheck the strongest baseline and release order, then
request at most one cooperative completion row behind release work.
Hold released; nothing queued.
