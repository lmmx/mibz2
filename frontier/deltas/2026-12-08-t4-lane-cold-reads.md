claim: none
by: claude-code
outcome: done
evidence: docs/journal/2026-12-08-routing-and-spelling/lane_cold_reads/ (census, per-block rows, summary); data/induction-records (10 Wikidata, 6 prose blocks)

**What was asked:** swarm task T4 of the routing-and-spelling entry (run 20261208T181813Z-ab99f2): in a lane-parallel free-first schedule, how often does a lane's next step touch a letter it has not touched in its last k steps (k = 1, 4, 16), and does that let the worklist's priced 150 instructions a run come down to the sweep's 115?
**What I found:** every schedule, the sweep included, touches a cold letter at essentially every step, so the step-level frequency separates nothing. Per run, free-first lanes touch fewer cold letters than the sweep (2.06 to 2.17 against 2.77 at k = 16 on Wikidata). They change segment at 0.28 to 0.35 r, against the record's worklist at 0.96 r. Under the record's pricing the worklist falls from 150 to about 120 to 137 on Wikidata, not 115. The remainder is corner tests: about 2.5 a run or fewer would be needed. Prose does not come down (169 to 173 against 117). By-product for T3: paying only at global quiescence leaves lanes 0.705 busy at four and 0.478 at eight; letting a stalled lane pay fills them (1.000, 0.990) for +0.2% and +1.0% steps.
**What changed:** a journal record with its census script, per-block rows and a small-column check; a result line under T4.
**What's next:** price the corner test (T5's counters on the workstation; a cheaper wake set than this census's 4.5 tests a run), and a ready-corner fetch-ahead queue for the 0.47 to 0.53 r cold reads that fall at segment changes.
**Caveats:** counts on 16 recorded blocks with the record's estimated instruction prices, not a kernel or a clock; this simulator's lane policy is not T3's own.
**Incidents:** none
