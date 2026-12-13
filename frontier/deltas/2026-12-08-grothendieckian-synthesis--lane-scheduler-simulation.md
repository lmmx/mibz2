claim: grothendieckian-synthesis
by: claude-code
outcome: done
evidence: research/synthesis/lane-scheduler-simulation/ (lanes.rs, wikidata.jsonl, summary.txt, FROZEN.md); base 04e37daf33; corpus 82f65ace…c29915

**What was asked:** journal swarm task T3 (2026-12-08 routing and spelling): simulate L = 4 and 8 lanes over the Rauzy induction, free steps first then the largest ready paid cell; steps per run (target about 1.28) and busy-lane fraction.
**What I found:** they coexist if a lane that finds no free step pays the largest ready cell instead of waiting for global quiescence (g2): 1.2786 steps/run at 99.98% busy (L = 4), 1.2819 at 99.68% (L = 8), 1.2897 at 98.0% (L = 16), ticks within 5 to 8% of the one-handed floor (r₂ − 1)/L. Strict global free-first keeps 1.2769 steps/run but is only 76% busy at L = 4 and 54% at L = 8 (1.84× g2's ticks at L = 8). Replaying the sequential worklist order gives about 1.39× at any L. Row stripes with lane-local paying pay 1.5 to 2.2× g2's paid cells. L = 32 fails the frozen rule (g2 1.311 steps/run, 88.8% busy). The initial free closure reproduces ChatGPT's 0.8972 per run exactly; the floor is 1.2203 per run.
**What changed:** new investigation record research/synthesis/lane-scheduler-simulation/ only.
**What's next:** T4 (cold reads) should take g2's schedule, not the replay order; T5's counters price a g2 tick (ready heap plus conflict test), which this logical simulation does not charge. A kernel probe of g2 at L = 8 is the natural successor if T5 says overlap suffices.
**Caveats:** logical ticks at equal cost, no memory, selection or synchronisation cost; Wikidata only; one-handed largest-cell paid choice.
**Incidents:** none
**Utility:** 2 | settles that lane width and the 1.28 step count are compatible up to 16 lanes, and which policy gets it.
