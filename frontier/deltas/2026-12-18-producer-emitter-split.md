claim: producer-emitter-split
by: claude-code
outcome: done
evidence: research/explorations/producer-emitter-split/SCREEN.md; inputs research/distillate/results/i9-l3-curve.tsv and i9-m1-cycles.tsv (#3666), research/composition-probes/walk-phase-admission/README.md (#3672), research/explorations/reconcile-screens/results/cg/ (#3674); frontier/dead-ends.tsv row
verdict: KILL on paper (no build, no spend)

**What was asked:** the owner asked for a re-screen once the i9 L3 latency curve had landed, using the measured latency and the corrected spill price, with a prototype registered only if it passed. The screen had to deal with the three emitters as the bottleneck and with the never-priced hand-off of each Program between cores.

**What I found:** it fails on its own figures before any correction.
- **Throughput.** Ten cores sharing producer and emitter work per block run at 34.2 blocks a ms. The frozen arms 8P+2E and 7P+3E run at 15.0 and 22.5, which is 0.44× and 0.66×. The best integer split, 5P+5E, reaches 0.92× before the hand-off is paid.
- **Hand-off.** Each Program is about 230–285 KiB, written by one core and read again by another, roughly 15–20 µs a block. That is as large as the whole 18 µs a block that specialisation was projected to save.
- **The saving itself.** Most of that 18 µs was priced as DRAM fills. #3666 shows a fill costs about 3 cycles a line, not about 53.
- **Re-scheduling.** #3672 bounds what any re-scheduling of the walk can recover at 2.8–6.5% of the call.
- **The copy.** The copy B4 removes is already gone on the i9's direct path (#3486).

**What changed:** SCREEN.md, this delta, a dead-ends row, and the claim marked done in the prototype batch 2 registration.

**What's next:** nothing here. It re-opens only if worker-resident-decode's i9 counts show that keeping `out` out of a worker's footprint saves more per block than the hand-off plus 8.5%. That evidence would come through worker-resident-decode-followup.

**Caveats:** the screen is paper arithmetic on the claim's and Neon's own per-block figures plus the three returned results. The hand-off cost is an estimate from streaming bandwidth, not a measurement. The verdict does not depend on it: both frozen arms lose on balance alone.

**Incidents:** none

**Utility:** 2 | Closes a blocked prototype without Rust or i9 time. It records that a role split relocates work rather than removing it, so it needs a per-block saving above the hand-off to win.
