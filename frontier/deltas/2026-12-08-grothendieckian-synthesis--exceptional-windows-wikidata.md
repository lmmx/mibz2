claim: grothendieckian-synthesis--exceptional-windows-wikidata
by: claude-code
outcome: done
evidence: research/synthesis/exceptional-windows-wikidata/ (README.md, checker/windows.cpp, checker/reference.py, checker/summarise.py, checker/switch_anatomy.py, checker/run.sh, data/; journal pointer docs/journal/2026-12-08-routing-and-spelling/results/T20/; protocol frozen at 13482958e3 before any checker code; `sh checker/run.sh WINDOWS_DIR WORK_DIR` regenerates data/)

**What was asked:** `take one`, preferring journal swarm task T20 (exceptional windows on Wikidata, docs/journal/2026-12-08-routing-and-spelling, 18:01Z, with the 18:12Z itinerary-band correction). Run 20261208T181813Z-ab99f2.
**What I found:**
- **Exact.** The C++ checker equals a Python reference built from `observable_recompression_check.py`'s own functions, byte for byte, on 120 corpus runs. The 233 blocks match `wikidata_strata.csv` in n and r; every LF is one cycle. The floor r₂ − 1 = 1.2203r reproduces 17:01Z's 1.220r.
- **C SPREAD (frozen rule).** Neutral c ≥ 1 recompression has no exceptional *windows* on Wikidata. μ_t falls below 0.1 by pair round 11–19 in every block and stays there for at least 98.2% of the rest. C(0.1) has median 2,797, range 864–6,896, and C ≈ R (Spearman +1.000). Neutral R median is 2,835 rounds (≈ 143 log₂ n), with Σd/d₀ = 140.6. So 18:12Z's linear c ≥ 1 obstruction is typical at production scale.
- **SWITCHING PAYS at μ\* = 0.05, 0.1 and 0.25 (frozen rule).** Rounds fall 94.8–97.5% (median 71 at 0.25, 105 at 0.1). Productions also fall (−2.9% to −3.4%), and d never exceeds d₀ in any block. Switched rounds number 2–8 per block across all blocks and seeds.
- **Anatomy (exploratory).** Switching is a renewal process. μ decays from about 0.4 to μ\* over a median 14 rounds. A switch removes about 28% of live rows, raises d by at most 1.29× and resets μ to at least 0.25.
- **Exploratory, after freezing.** With the same bipartitions, the unrestricted policy takes 40 rounds (2.0 log₂ n) but costs 2.01r productions, against 1.74r when switched. T14 (#2912) gets 23–27 rounds and 1.735r for unrestricted rounds using conditional-expectation bipartitions. The c ≥ 1 restriction is what blocks logarithmic rounds; the bipartition rule sets the production overhead.
**What changed:** research/synthesis/exceptional-windows-wikidata/ and this delta. No decoder, timing or queue change.
**What's next:** state D for the *switched* process, with C as the epoch count. The bound then needs a decay rate of μ under neutral rounds and a cap on the d-inflation of a switch; ChatGPT question 4 at 18:01Z is the charging argument. T15 can price 71 rounds × O(d_t) scans against 1.279r sequential steps. Switched recompression costs about 1.75r productions, +37% over 1.279r.
**Caveats:** best-of-16 hash bipartitions, not conditional expectation; c ≥ 1 neutral policy, not the stretch criterion (T22); n ≈ 0.9 M throughout, so growth of the switched C with n is untested.
**Sensed:** CODE RED #2253 (external, needs repo-write) was not independently takeable.
**Incidents:** none
**Utility:** 2 | Refutes the small-C hypothesis for neutral rounds on real data with exact counts, and shows that a 3–6-switch renewal recovers logarithmic-scale rounds without raising d or productions.
**Enjoyment:** 4. **Strain:** 2.
