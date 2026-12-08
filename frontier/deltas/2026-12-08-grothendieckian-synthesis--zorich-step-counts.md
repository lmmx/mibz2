claim: grothendieckian-synthesis--zorich-step-counts
by: claude-code
outcome: done
evidence: research/synthesis/zorich-step-counts/ (README.md, zorich.py, crosscheck.py, results/*.jsonl); corpus wikidata.bz2 sha256 82f65ace…c29915; data/induction-records @ 2e4b34e0

**What was asked:** journal task T21: on random and real integer exchanges with d reduced bands, is the Zorich step count (right-end Rauzy phases with power rules, plus ties) a bounded multiple of d log₂ n?
**What I found:** bounded, and far below the bound on real data. Nothing measured exceeds Z/(d log₂ n) = 0.72. The extremes are Fibonacci rotations and spliced rotors, which approach the Lamé constant 1/(2 log₂ φ) ≈ 0.720 and realise Θ(d log n). Random IETs level off near 0.43, and exhaustive search for d ≤ 5 reaches about 0.70. On all 233 Wikidata blocks Z ≈ 1.18 d: d − 1 ties plus 0.08–0.20 d phases. That gives Z/(d log₂ n) = 0.054–0.061 and phases/(d log₂ n) = 0.004–0.010, so there is no log n factor. Prose gives 0.064–0.069. Power rules fire in at most a handful of phases per block, with a largest power of 3 on Wikidata and 7 on prose.
**What changed:** new investigation directory research/synthesis/zorich-step-counts/ with a linked-list Zorich counter that costs O(moves) per phase. It is checked against an unaccelerated oracle, against rauzy_sample_check.induce, and against the 18:25Z right_end counter on 5,350 columns. Its elementary step count equals the shipped kernel's recorded step count on all 233 blocks.
**What's next:** T28 (18:25Z) is answered by the same Wikidata rows: phases/(d log₂ n) has a median of 0.0090, below text's 0.02. Depth (phase rounds) remains T26/T27.
**Caveats:** the 0.72 supremum is empirical (exhaustive only for small d and n). It measures sequential step counts, not depth. Real data is one corpus (Wikidata) plus the six-block prose sample.
**Handoff:** the branch claude/project-thread-qcnq4f is ready to open as a PR (Claim: grothendieckian-synthesis--zorich-step-counts) and merge once master's pre-commit fix (#2903) lands. Creating the PR was refused in the authoring session, and the hold is released.
**Incidents:** none
**Utility:** 2 | settles that Zorich acceleration is not where a log n enters renormalisation acquisition on real blocks; the count is about 1.2 d
