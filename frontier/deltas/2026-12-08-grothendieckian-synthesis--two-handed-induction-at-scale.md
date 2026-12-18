claim: grothendieckian-synthesis--two-handed-induction-at-scale
by: claude-code
outcome: done
evidence: research/synthesis/two-handed-induction-at-scale/ (README.md, checker/two_handed.rs, checker/left_step_check.py, checker/summarise.py, checker/run.sh, data/; protocol frozen at edbbbb7c4c before any checker code; `sh checker/run.sh` regenerates data/, counts deterministic)

**What was asked:** `take one`, preferring journal swarm task T13 in docs/journal/2026-12-08-routing-and-spelling (two-handed induction at scale): add flush-left moves to the largest-cell schedule; does U fall measurably below 0.059r, and at what cost in kernel complexity? Run 20261208T181813Z-ab99f2.
**What I found:**
- **Exact control.** The transcribed free-first largest-cell schedule reproduces the recorded `reducing_then_largest_cell` steps, floor and tests on 233/233 blocks; every arm ends in a rotation of the block. The left move matches the journal's mirror construction on 11,293 small-column moves.
- **MEASURABLE (frozen rule).** Two-handed free and paid moves (T2) lower U from 0.0585r to 0.0455r (−22%; S 1.2788r → 1.2658r). Free left moves alone (F2) give 0.0490r and beat the control on 232/233 blocks; paying left-handed helps in aggregate but hurts 13 blocks.
- **Structural, not a wake repair (post-data arms).** Adding Proposition 4's participant wake lowers the right-handed U only to 0.0566r; two-handed with the wake reaches 0.0439r (1.2642r, 3.6% above the floor).
- **Kernel cost, counted:** a start-of-tile index for both tilings (holes separate starts from ends), +9% coincidence tests and heap pushes per step, simulation 13–19% slower per block. Break-even needs ≤1.0% extra per step, so the paper verdict is not worth building into the kernel; production runs the right-end order anyway.
**What changed:** research/synthesis/two-handed-induction-at-scale/, this delta, one outcome line in the programme claim. No decoder, `src/`, examples or queue change (the checker is copied into examples/ only while it runs).
**What's next:** nothing for the kernel. Mathematically: per-atom k_d under T2 against R (joins T11's fragmentation census) would say which atoms the left hand lets leave whole; an exact two-handed optimum on a few blocks would bound the remaining 0.044r.
**Caveats:** greedy schedules only; the ns column is indicative and hash-map bound, not the Cells kernel. The Wikidata dump of 20261019 is no longer served; the corpus was rebuilt from the bench-data branch windows (SHA-256 checked).
**Sensed:** the ab99f2 launcher holds custody. Sibling T11 (fragmentation census) is live and distinct.
**Incidents:** none
**Utility:** 2 | Answers T13 with an exact control: the left hand removes a fifth of the greedy excess, and the counted cost shows it is mathematics rather than a decoder lever.
**Enjoyment:** 4. **Strain:** 1.
