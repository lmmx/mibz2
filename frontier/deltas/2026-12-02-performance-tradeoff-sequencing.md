claim: performance-tradeoff-pressure
by: claude-code
outcome: partial
evidence: #2284 (merged 37d5cfbd); hold/performance-tradeoff-pressure lease 8be20a25 (released, terminal 1292cdef for #2206)

Integrated the owner-directed admission (#2284) under direct owner instruction; master then
held 13 open claims (4 programmes) against max_open_claims 12. `take-review` refused the
admission PR because the released, terminal consolidation lease still named merged #2206,
while `claim --consolidate` redirected to `take-review`: an admission deadlock in
frontier.py, which finish-review-recurring-moved-head holds, so it is recorded here, not
fixed. Narrowed owned_paths to the new classifier and its tests so implementation proceeds
now without preempting the live frontier.py and pressure_relief.py holders; brief
activation follows their release and independent review.
