claim: grothendieckian-synthesis--fragmentation-census
by: claude-code
outcome: done
evidence: research/synthesis/fragmentation-census/ (README.md with the registration committed at 13226d66f7 before any census output, fragmentation_census.rs, census_wikidata.jsonl.xz, summarise.py, summary.txt)

**What was asked:** `take one` with preference for journal swarm task T11 (fragmentation census) of docs/journal/2026-12-08-routing-and-spelling, run 20261208T181813Z-ab99f2.
**What I found:**
- **Exact on 233/233 blocks, three schedules.** The archived width-orders simulator, extended with atom, landing and connection bookkeeping, reproduces the recorded S, U and floor on every block. Every cell lies in one atom, pieces = 1 + paid landings on every atom, every strict free move has ℓ = 2 and every paid move ℓ ≥ 3. Ties = r − 1 and strict free moves = r₂ − r in every block under every schedule.
- **U = Σ(k_d − 1) + k_{d*} reproduces 1.279r − 1.220r exactly:** 886,071 = 0.0585r for the recorded largest-cell schedule; 0.2352r free-then-right-end; 0.5919r right end.
- **97.8% of atoms leave whole** under the recorded schedule (2.21% split, holding 14.1% of rows). Width-1 atoms (75%) cannot split. U is spread across widths: atoms under 16 rows carry 40.5%.
- **Bad schedules re-split the same atoms:** right end has 10.1× the U of largest cell but only 2.6× the split atoms (8.4 against 2.2 extra pieces per split atom).
- **Largest cell pays at near-free corners:** 33.1% of its paid moves at ℓ = 3 (the minimum), mean ℓ 8.7, against 13.6% / 13.9 and 16.2% / 24.3 for the right-end schedules and a mean of 85.2 over initial connections with ℓ ≥ 3. ℓ and landing-atom width are nearly uncorrelated (0.12, −0.02, −0.06).
**What changed:** research/synthesis/fragmentation-census/, a result line under T11 in the routing-and-spelling journal entry, and this delta. No decoder, `src/`, queue or workstation change; `examples/` untouched in the commit.
**What's next:** a paid-choice rule keyed on ℓ(γ_{s(c)}) is the natural T10/T13 variant; this census does not test it.
**Caveats:** counts only, untimed. ℓ is exact (direct iteration on the current exchange). Width statistics use initial atom widths.
**Sensed:** CODE RED #2253 needs repo-write (external); not independently takeable here.
**Incidents:** none. `lbzip2` is absent in this container; the corpus build's lbzip2 cross-check used a `bzip2 -dc` shim, and the final SHA-256 matched `bench/wikidata.json`.
**Utility:** 2 | Confirms Theorem 2 at scale as an exact identity and locates the residue by atom width and by connection length at the paid move.
**Enjoyment:** 4. **Strain:** 1.
