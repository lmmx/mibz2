claim: decoder-composition--run-streak-swar-parse
by: claude-code
outcome: done
evidence: research/composition-probes/run-streak-swar-parse/{README.md,findings.tsv,census.json,census.py}; frontier/dead-ends.tsv; claim decoder-composition lead 0 II-T1/II-T2

**What was asked:** Transfer II-T1: does a broadword RUNA/RUNB streak parse with no table growth remove material scanner and run-builder work on Wikidata x4? Count before building.
**What I found:** No. An independent parser over the 431 bench blocks reproduces the binding census exactly (24.98M symbols, 9.83M RUN digits, 4.29M runs). Only 34.7% of RUN digits sit in groups whose two RUN codes have equal length, and half the streaks are a single digit, so the shipped 10-bit, three-symbol table already takes most streaks in one lookup (2.09 symbols a step). An ideal equal-length streak step removes 0.95% of Huffman steps; any streak-step parser at most 3.27%. At 1.50 ns a step that is about 0.2 ms (0.7 ms) of the 16 ms pool gap, before the select, which would sit on every step's chain or mispredict on 1.07M steps of which 14% gain.
**What changed:** New probe research/composition-probes/run-streak-swar-parse/; dead-ends row; II-T1 result and a bound on II-T2 in the brief.
**What's next:** Line II as a whole is worth at most about 2.6 ms with both halves free (this count plus 6a's supplied run shape, 1.6-1.9 ms unresolved). II-T2 needs a producer costing well under that. Effort is better spent on line I (pool residency and traffic) and III.
**Caveats:** Step counts, not timings; pricing assumes scan cost is proportional to lookups on the dependent chain.
**Incidents:** none
**Utility:** 2 | closes a transfer at the count stage and bounds line II, so no build or i9 run is spent on it.
