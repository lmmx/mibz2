# Audit of the 12:21 skipped-visit reuse estimator

Claim: grothendieckian-synthesis--open-skip-gap-audit

## Frozen question and budget (10 December 2026, before audit runs)

Source: `4bdc83fcd77be130e06ac7697fcd1c28f59d10ee:docs/journal/2026-12-08-routing-and-spelling/open_walk_skip/retained_skip_gap.cpp`.
The published 96.5% near-source statistic weights the first source rank's age by
all visits in its jump. Does this equal individual source-rank age at the jump?
If not, is there a directional bound? Which implications about cache lines and
private L2 follow without a real cache trace?

One source-level audit and instrumented replay at anchors 1 and 16 over the
existing 12 Wikidata windows, up to 20 CPU minutes and one hour of investigation.
If canonical input is unavailable, retain executable synthetic witnesses and
explicitly leave the corpus result unknown. No physical timing, production edit,
new workstation run, or duplication of the held T115 lane simulation.

Freeze the original publication/jump decisions. At every jump enumerate its
skipped destination ranks `u`, check `vt[u-1] >= 0`, and compare individual
`tick-vt[u-1]` with the original `tick-vt[x-1]`. Check the proposed identity
`vt[u-1] == vt[x-1] + j` for zero-based visit j. Emit both histograms and count
threshold crossings. The decision is exact estimator equality/inequality, not
speed. Keep the historical source and its results unchanged.

For packed u32 edges, separately demonstrate source/destination cache-line
boundary exceptions and counterexamples to treating visit count as distinct-line
reuse or other-core warmth. These are structural witnesses, not measured miss
rates. Actual addresses and schedule remain T115's question.

## Results

Pending the frozen replay.
