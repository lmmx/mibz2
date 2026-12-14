claim: grothendieckian-synthesis--binary-family-at-scale
by: claude-code
outcome: done
evidence: research/synthesis/binary-family-at-scale/ (README.md with protocol frozen at its first commit before the scaling runs, checker/scale.py, checker/trace.py, checker/switch.py, checker/phase.py, data/; pointer at docs/journal/2026-12-08-routing-and-spelling/results/T17/; journal scripts imported unmodified from docs/journal/2026-12-08-routing-and-spelling at 04e37daf33)

**What was asked:** `take one`, preferring journal swarm task T17 (binary family at scale) in docs/journal/2026-12-08-routing-and-spelling, with the 18:12Z correction to observable-attached bands. Run 20261208T181813Z-ab99f2.
**What I found:**
- **binary_family_check beyond k = 25 (to 200):** every structural assert holds (single cycle, r = 2k + 2, n = (k+1)(k+2), spectrum {2k+1, …, 3} ∪ {1}^{k+1}); the k = 25 figures reproduce. Free-first largest-cell induction pays U ≈ 0.48 k log₂ k (U/(k log₂ k) = 0.466 → 0.479 from k = 26 to 200), against U_min = k − 1 known for k ≤ 4. Disjoint rounds stay ≈ 1.8k.
- **T17 answer: no for the corrected rule.** c ≥ 1 neutral recompression on itinerary-attached bands takes median 22 → 162.5 rounds from k = 16 to 200 (log–log slope 0.92, frozen verdict **polynomial**), through a long window of pair rounds with corner-adjacent mass μ_t < 0.1 (up to 105 of 258 rounds at k = 200). The number of such rounds grows with k, so D(0.1, C) fails for any constant C on this family. Return-time bands: same (slope 0.97).
- With translation-reduced bands the same rule looks logarithmic (≈ 3.2 log₂ k, slope 0.27, frozen verdict inconclusive): the 17:24Z reading was the band-model artefact the 18:12Z correction flagged.
- Stretch and full policies on attached bands fit ≈ 6.5 log₂ k − 11 (R/log₂ k within 1.37×) but slope 0.36 at this range: frozen verdict inconclusive. Stretch costs ≈ 1.5× c1's productions; productions/(r₂ − 1) rise with k in every attached arm (to 2.4–3.8 at k = 200). d never exceeded 1.11 d₀.
- Phase rounds (`phase_rounds.py`, added on the run's 18:25Z steer, same decision rule): 12 → 25 rounds from k = 16 to 200, ≈ 3.5 log₂ k (R/log₂ n = 1.63 at k = 200), slope 0.276, so inconclusive by a hair; the most nearly logarithmic attached-band schedule, with fewer productions than stretch.
- Post-hoc (exploratory): the 18:01Z switching rule at μ* = 0.25 removes the window with at most 3 switched rounds (0–3 on itinerary, 0–2 on height), max d/d₀ = 1.00, and flat median productions (per-seed −90 to +56), leaving slope 0.39.
**What changed:** research/synthesis/binary-family-at-scale/, docs/journal/2026-12-08-routing-and-spelling/results/T17/README.md, and this delta. No decoder, timing or queue change.
**What's next:** T26 and T22 (phase and stretch rounds on Wikidata) decide whether those policies are logarithmic at production scale; T20 should expect unbounded C on inputs like L_k. Open: does U_min stay k − 1 on L_k for k > 4?
**Caveats:** eight seeds, k ≤ 200 (n ≤ 40,602); fits are descriptive over k ∈ [16, 200]; the frozen β ≤ 0.25 threshold is strict for a + b log k with a negative intercept, so "inconclusive" there is not "polynomial".
**Sensed:** CODE RED obstruction #2253 (external, needs repo-write) was not independently takeable.
**Incidents:** none
**Utility:** 2 | Turns the 17:24Z logarithmic impression into a binary witness against c ≥ 1 neutral recompression on attached bands, and points to the stretch policy.
**Enjoyment:** 4. **Strain:** 1.
