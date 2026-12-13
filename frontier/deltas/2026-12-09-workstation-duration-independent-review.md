claim: workstation-duration-pressure
by: codex
outcome: partial
evidence: PR #2253; reviewed 8b4ebe2b926cfd69e0743a749319c1e994d1be82 and corrected workflow 1bbe7455cab3e6f9e472f007f526c65a200a4ae4

**Review:** independently inspected the observer's process-group/descriptor cleanup, bounded incident publication, exact invocation stage marker, receipt-based external recovery, final candidate bundle/readback separation, and held/queued/provenance/CAS retirement guards. No blocking finding remains in those mechanisms. Historical notices, frozen verdicts, and publication authority remain unchanged; no live dispatch or tag deletion was performed.
**Repair:** the Test workflow's two Python commands were a folded scalar, making the second a command-line argument to the first. Changed it to a literal block and parsed the YAML to verify two separate commands. This mechanical CI repair does not alter the reviewed runtime mechanisms.
**Independent validation:** unittest discovery passes 259 frontier and 51 pressure-relief tests; 40 runner tests, 11 queue tests and 3 logger tests pass. The fresh read-only ledger still classifies all 26 proposed queue removals at their recorded full pins as eligible dequeue actions. Frontier validation reports zero errors with the expected protected-path warning; diff whitespace is clean.
**Disposition:** substantive independent review is complete at the corrected runtime/workflow content. Exact-head CI and normal verified integration remain required. Workstation deployment remains owner-only; merging does not replace a running copied runner. This unblocks the shared tooling path needed by significant-release-initiation only after integration and reservation release.
**Incidents:** none
**Utility:** 2 | verifies the existing overlapping recovery patch and repairs its CI command boundary without widening release policy.
