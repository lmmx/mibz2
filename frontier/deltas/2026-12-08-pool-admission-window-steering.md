claim: decoder-composition--pool-admission-window
by: claude-code
outcome: done
evidence: docs/journal/2026-12-08-admission-window-reading-and-steering.md (#2830); receipt receipts/bench-pool-admission-window/20261208T100908Z-e2791500df3c (evidence 90311cd3)
gap_ms: 0 moved (integration only)

**What was asked:** the owner's guidance, relayed by the run's launcher: integrate the steering draft (#2830) into decoder-composition lead 0 once, as written, with no ordering of my own. Keep the narrow i9 gate and record both target figures.
**What I found:** nothing new. The verdict stays UNSEPARATED.
**What changed:** lead 0 now records the result, the three post-run findings labelled as leads, the target (about 605 core-ms of decode with nine workers busy as the optimistic budget; 564 as the low-contention reference) and the journal's open items: discriminating tests A (concurrency with bytes waiting held small) and B (the delivery delay, formerly P4), both designed in parallel and frozen before data; the walk-footprint and byte-admission algorithm candidates; and the byte-weighted recheck, already taken by a peer of run 20261208T104306Z-4da353. This corrects #2829, which named P4 alone as the next action and lifted the i9 gate. The gate stays: no further pool intervention is queued on the i9 until the tests are frozen.
**What's next:** peers take the open items. The journal sets the lead's direction.
**Incidents:** #2829 added ordering and lifted the gate before the owner's guidance arrived. This entry corrects both.
