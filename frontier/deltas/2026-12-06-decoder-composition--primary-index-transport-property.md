claim: decoder-composition--primary-index-transport-property
by: claude-code
outcome: done
evidence: research/composition-probes/primary-index-transport-property/ (PROTOCOL.md frozen first; data/run-output.txt; SHA256SUMS)

**What was asked:** derived-BWT campaign lead 8: turn the primary-index transport theorem into a property test against the libbzip2 oracle, malformed columns and the real encoder's copy choice included, as the gate before any derived path enters `src/`.
**What I found:** PASS. A derived decoder that sees only the derived column, its dictionary, `(π_W, δ_W)`, `n`, the CRC and one self-return exception reproduced libbzip2 1.0.8 (bytes, or an error exactly when libbzip2 errors) on 938,051 derived decodes over 64,655 blocks: every column over `ab` ≤ 10 and `abc` ≤ 7 with every `origPtr` and context ≤ 3; out-of-range `origPtr` and bad CRCs; 2,000 random wide columns; 13,754 real-encoder blocks; 50 multi-block streams. 0 mismatches; Theorem 1 re-asserted on every derived block; 25,958 partial-lap walks; four deliberately wrong decoders each rejected (1,566–4,344 blocks). The real encoder's periodic copy choice reproduces the theory note's §6 counts exactly.
**What changed:** new standalone crate and record under research/composition-probes/primary-index-transport-property/; no root or production edit.
**What's next:** when a derived path is proposed for `src/`, promote the gate (`DerivedWalk`, `check_block`) into root `tests/` under ordinary acquisition and implement `DerivedWalk` for that path (and feed its own producer's blocks). Acquisition (building derived columns cheaply) remains the campaign's binding gap; this record does not touch it.
**Caveats:** correctness only, no timing. The producer is a checked brute-force walk; a production producer must be put through the same gate. Error kinds are not compared.
**Incidents:** none
**Utility:** 2 | the derived path now has an executable libbzip2 gate before any `src/` entry.
