claim: grothendieckian-synthesis--band-neutral-recompression-wikidata
by: claude-code
outcome: done
evidence: research/synthesis/band-neutral-recompression-wikidata/ (README.md, checker/neutral.cpp, checker/reference.py, checker/summarise.py, checker/tail.py, checker/run.sh, data/; protocol frozen at e0d3fe6911 before any Wikidata block was run; `sh checker/run.sh WINDOWS_DIR WORK_DIR` regenerates data/ byte for byte)

**What was asked:** `take one`, preferring journal swarm task T14 (band-neutral recompression on Wikidata) in docs/journal/2026-12-08-routing-and-spelling, under the 18:12Z correction to observable-attached bands. Run 20261208T181813Z-ab99f2.
**What I found:**
- **Exact.** A compiled port of observable_recompression_check.run, with conditional-expectation bipartitions, agrees with the committed module's own functions on 60 of 60 small (observable, policy, case) runs. Guards: Σ n = 209,697,662, Σ r = 15,141,602, and Σ (r₂ − 1) = 18,477,468 equals the recorded floor exactly.
- **Q1 NEUTRAL:** max_t d_t = d₀ = r on all 233 blocks.
- **Q2 NOT LOGARITHMIC:** R = 1,319 to 6,045 (median 2,710 = 137 log₂ n, 0.045r). d halves within 2 rounds; then a tail of a median 94% of the rounds removes about 2.3 bands each, because few corner-adjacent atoms remain. This is the two-storey mechanism, seen on real data.
- **Productions:** 1.842r (1.51 × the r₂ − 1 floor, 1.44 × the recorded 1.279r schedule).
- **Unrestricted rounds** (every P→Q atom) are also band-neutral on every block, finish in 23 to 27 rounds (1.2 log₂ n), and need fewer productions (1.735r). On real blocks the c ≥ 1 rule only lengthens the tail. Return-time bands behave like itinerary bands.
**What changed:** research/synthesis/band-neutral-recompression-wikidata/ and this delta; one outcome line in the grothendieckian-synthesis claim. No decoder, timing or queue change.
**What's next:** T22's stretch policy is the test of whether a rule with a proven price keeps the unrestricted policy's logarithmic depth; T15 should price rounds at the full policy's Σ d_t ≈ 3.4r, not the c ≥ 1 policy's 147r.
**Caveats:** one deterministic bipartition rule (conditional expectations, index order, P on ties); unrestricted neutrality is empirical on 233 blocks of one corpus, and constructed inputs (the 18:12Z certificates) can break it; itineraries are compared by two 61-bit hashes.
**Sensed:** CODE RED obstruction #2253 (external, needs repo-write) was not independently takeable.
**Incidents:** none
**Utility:** 2 | Answers T14 at production scale, and redirects the neutral-recompression line: real blocks keep d ≤ d₀ without the c ≥ 1 rule, and the rule is what makes the depth linear.
**Enjoyment:** 4. **Strain:** 1.
