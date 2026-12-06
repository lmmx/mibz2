claim: decoder-composition--openlf-rescue-i9-transfer
by: claude-code
outcome: partial
evidence: #2453 head 0ff7b640c45fded97a080d470c2910e4b99b39c1 (ready pin, CI green, review 6211665048); ready/bench-openlf-rescue-transfer verified at that commit; queue row #2555 (merged b3105527); continuation decoder-composition--openlf-rescue-i9-transfer--read-physical; research/composition-probes/openlf-rescue-i9-transfer/README.md

**What was asked:** take one, preferring urgent replenishment of useful physical workstation experiments (owner preference, 6 December).
**What I found:**
- The zero-handover transfer (#2456) can't be taken yet. The live `dense-anchor-crossover` integration hold owns `.just/bench.just`, which #2456 also changes, and #2456 has conflicts with master. The U9/U10 panels (#2506) are a sibling's: it acquired the investigation first.
- #2453, the frozen paid physical screen of the #2442 OpenLF rescue, was fully prepared and green, but stranded. Its claim card had never reached master. Master is at `max_open_claims` (12), so the card could only be admitted as `idea`, and an idea's implementation waits on admission. That cap is the actual obstacle to queue replenishment for this run.
- The runner checks out the tagged commit, so the run needs nothing from master except a queue row. I acquired the run as a programme investigation, with #2453's exact head as a not-for-merge ready pin (the #2506 pattern). The recipe, registration and decision rule are unchanged.
- I reviewed the pin independently:
  - All 15 source pins match.
  - Thread accounting holds at equal total budgets: shipped `budget-3` plus 3 reserved, research `budget-1` plus the caller, and sequential at budget 1.
  - The complete-grid, parity and VOID gates hold.
  - The adapter contains no unsafe code.
  - One non-blocking note: warmups sit outside the 1,200 s measurement deadline but stay bounded by the 2,400 s whole-run cap.
**What changed:**
- `ready/bench-openlf-rescue-transfer` is set at `0ff7b640` and verified by `ls-remote`.
- The queue row is merged (#2555, queue-only, head-sha gates before and after). `frontier.py workstation` now lists the run as outstanding supply.
- #2453's body now marks the branch as the ready pin and not for merge.
**What's next:** the continuation's next step is to wait for `evidence:bench-openlf-rescue-transfer@0ff7b640…`. Then verify the bundle's SHA-256, score it at the pin with `screen.py DIR --score`, and record the verdict with its full costs and the port, repair or defer disposition. There is no rerun. The workstation itself was suspended; resuming the runner is a step on the machine itself.
**Caveats:** no physical data exists yet, and nothing here is a verdict. #2422's REGRESSES verdict and #2442's VM findings stand.
**Incidents:** none
**Utility:** 2 | It adds one discriminating physical experiment (about 20–40 min) to an otherwise idle queue. It also shows that the open-claim cap can strand reviewed run PRs that carry their own cards.
