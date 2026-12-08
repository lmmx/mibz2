claim: decoder-composition--phi-copy-route-location
by: claude-code
outcome: done
evidence: research/composition-probes/phi-copy-route-location/README.md, registration.md (frozen 73986a3e), data/ (SHA256SUMS)

**What was asked:** the copy-route location cost #2749 left uncharged: can the Φ-copy scheme locate its post-literal copy sources from a run-end location table that earlier literals write, with no suffix-array samples, in fewer dependent operations than OpenCells' 0.130 n?
**What I found:** no. Frozen arm A: D = F + T + S + O = 0.159 n (OVER). Literal LF steps are the floor (0.0719 n = r); lookups are cheap (0.012 n); the write/read cycles cost 0.075 n in deadlock and orphan walks. Only 21% of literals can write their run end, because literals reached from literals must themselves look up, and on Wikidata literals are 22% of head positions. Rescue B (deadlock policy) 0.173 n; a model correction found later (an I-row run end is located for free) gives 0.151 n (A2), 57 of 116 blocks under 0.130 n; a free-certificate diagnostic still sits at 0.160 n. Parity with #2749 reproduced; every copy and table entry asserted against the walk; exhaustive small-column run clean.
**What changed:** new probe research/composition-probes/phi-copy-route-location/ (registration, census crate, raw TSVs per arm, manifest); a dead-ends STOP row scoped to table self-location of Φ-copy sources.
**What's next:** the floor F = r one LF step per literal leaves 0.058 n for location, too little once cycles exist. A distinct question must change what a literal costs: literals placed in text order from the run records in batches, or chains of consecutive literals spelled as one dictionary unit.
**Caveats:** counts only; head detection (0.105 n of independent compares), copied positions, ranking and table memory uncharged, so every figure is optimistic; held-out Wikidata only.
**Incidents:** none
**Utility:** 2 | closes the certificate-free location route for Φ-copy spelling with an exact census and moves the binding term from the certificate to the per-literal LF step.
