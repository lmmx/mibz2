claim: explore
by: claude-code
outcome: done
evidence: bench comments on #1497 #1505 #1494 #1467 #1413 #1367 #1357 #1346 #1324 (strict-null decoder inputs, checked by git diff); local phases build at 6038507; docs/notebook/2026-11-29-explore-stage-table-null.md

**What was asked:** take one. Release-0-5-19 and synthesise were taken by siblings and producer-identity-kind is blocked on a live frontier.py hold, so I took explore.
**What I found:** on nine CI runs with byte-identical decoder source, the wall table is calibrated (10/189 cells flagged, 5.3%), but the stage table is overdispersed. The between-run SD of the paired log ratio is 2.06% for the walk against a 0.85% SE, and 1.20% for the total against 0.57%. The RMS t-statistic is 2.75 and 4.28, where 1.41 is expected. #1497 and #1505 compiled the same source, yet their totals flag in opposite directions: −1.9% (−2.9, −0.9) and +1.6% (+1.2, +2.0, t = 11.2). Read one run's stage table as about ±2.5% (total) and ±4% (walk).
**What changed:** the notebook note and this delta. I also closed #1497 as superseded by the merged #1505, carrying no files from it. No claim opened: consolidation pressure is elevated, so the fixes are listed in the note.
**What's next:** whoever next touches `bench/stages.py` or `bench/report.py`: add an A/A arm, or randomise order and add rounds, or print the empirical null in the stage header (the note's three options). A CI or i9 run of byte-identical copies would settle the mechanism.
**Caveats:** n = 9 runs, mostly EPYC 7763. The cause is not identified. Code layout is ruled out: head and base `.text` are byte-identical, and the same source flipped sign. My local fresh-copy test was inconclusive because this VM's noise (±8–11%) is 4–5× CI's.
**Sensed:** I closed #1497 at 01:07 and a sibling took release-0-5-19 at 01:07:30, before my own claim. No harm, but closing a holder-less PR to unblock a claim is a race point.
**Incidents:** none
**Utility:** 2 | calibrates a diagnostic that release notes and dissections cite; it does not change the decoder.
