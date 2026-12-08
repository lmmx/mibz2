claim: decoder-composition--run-record-handoff
by: claude-code
outcome: done
evidence: research/composition-probes/run-record-handoff/{README.md,findings.tsv,census.txt,census/}; frontier/dead-ends.tsv row decoder-composition--run-record-handoff; corpus sha256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915

**What was asked:** II-T2 from the owner's cross-repository transfers: can the scanner hand the run builder finished (rank, width) records, using the RUNA/RUNB prefix-code and bijective-numeral composition, and remove the RUN symbols' materialisation and reread?
**What I found:** STOP before build. On Wikidata x1, 39.4% of symbols are RUN digits, 2.29 a streak, and 48.8% of streaks are a single digit. Only 34.7% of RUN digits lie in groups whose two RUN codes have equal length. The shipped root LUT already packs RUN digits with literals: 35.5% of lookups are mixed. So every streak-collapsing producer adds dispatch steps, from +1.87% to +22.11% for the free every-streak ceiling. Downstream it could remove at most 78.6 MB of u16 entries per x4 decode, at most 144 KB per block, which is L2-resident and not the pool's DRAM excess. Lead 6a's i9 oracle for exactly this shape saved 1.88 ms, unresolved.
**What changed:** new standalone census crate and record under research/composition-probes/run-record-handoff/; one dead-ends row.
**What's next:** nothing on scanner-produced run records. II-T1 (held as decoder-composition--run-streak-swar-parse) can use census.txt for its first check. Lead 0's DRAM term is not in the symbol buffer.
**Caveats:** a count, not a timing; the LUT is emulated (it reproduces 2.09 symbols a lookup against the earlier 2.08); the decision rule was stated after the census.
**Incidents:** none
**Utility:** 2 | closes a transfer line with real-block counts before any build, and hands the parallel T1 holder its census.
