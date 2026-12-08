claim: decoder-composition--phi-literal-chain-units
by: claude-code
outcome: done
evidence: research/composition-probes/phi-literal-chain-units/README.md, registration.md (frozen 6798d316), data/ (SHA256SUMS)

**What was asked:** #2772's next question, in its cheaper form: if consecutive Φ-copy literals on a head's reading are collapsed into one jump each (chain ends built in a batch from the run records), does the corrected table self-location count fall below OpenCells' 0.130 n on held-out Wikidata?
**What I found:** yes, as an oracle lower bound. Literals cluster far beyond their base rate: 77.8% of literal steps are chain-internal (1.67M chains, mean 4.5, longest 96; the prediction was about 22%). Frozen arm C: D_C = F_C + T + S + O = 0.0952 n (ROOM, 100 of 116 blocks under); secondary Cn, which also skips chain-internal lookups, 0.1026 n. Parity with #2772 A2 reproduced exactly; exhaustive small-column run clean. But D is an operation count, and the uncharged construction is 0.577 n with the registered pointer doubling, 0.200 n at best (one compact step per chain-internal literal plus scan and links): collapsing moves the literal steps onto an r-entry successor array (about 210 KB a block) instead of removing them.
**What changed:** new probe research/composition-probes/phi-literal-chain-units/ (registration, census crate, per-arm TSVs and summaries, manifest). No src/, catalogue or queue change.
**What's next:** a timing question with an exact break-even: a literal step on the compact successor array must cost below 0.62 of an LF step on the n-entry array (chain walk only charged) or below 0.174 (all construction charged) for the Φ-copy route to earn a paid constructor comparison against OpenCells.
**Caveats:** counts only; construction, head detection (0.105 n), copied positions, ranking and table memory uncharged; held-out Wikidata only.
**Incidents:** none
**Utility:** 3 | overturns the expectation that literals are scattered, puts the Φ-copy route's dependent count under 0.130 n for the first time, and turns the remaining gap into one measurable locality ratio.
