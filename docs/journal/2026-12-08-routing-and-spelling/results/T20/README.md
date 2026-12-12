# T20 — exceptional windows on Wikidata

The record, script and output are in [`research/synthesis/exceptional-windows-wikidata/`](../../../../../research/synthesis/exceptional-windows-wikidata/README.md):
the checker is `checker/windows.cpp` with its Python reference `checker/reference.py`, and the output is in `data/`
(`summary.txt` for the verdicts).

- **C SPREAD.** With itinerary bands, neutral (c ≥ 1) rounds have no exceptional windows on the 233 blocks:
  μ_t falls below 0.1 by pair round 11–19 and stays below 0.1 for 96.8%–99.2% of remaining pair rounds (98.2%–99.5% of
  all pair rounds occur from that crossing onward). The smallest C with D(0.1, C) has median 2,797 and range
  864–6,896, about R itself.
- **SWITCHING PAYS** at μ\* = 0.05, 0.1 and 0.25. Rounds fall 95–97.5% (median 105 at 0.1, 71 at 0.25),
  productions fall about 3%, d never exceeds d₀, and each block has 2–8 switched rounds.
- Exploratory: the unrestricted policy takes 40 rounds with the same bipartitions, at 2.01r productions. Compare
  T14's 23–27 rounds with conditional-expectation bipartitions.
