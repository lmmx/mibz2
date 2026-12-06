claim: decoder-composition--derived-origptr-transport
by: claude-code
outcome: done
evidence: research/composition-probes/derived-origptr-transport/ (registration.md frozen first; run-output.txt; findings.tsv)

**What was asked:** derived-BWT campaign lead 8: turn the primary-index transport theorem into a property test against libbzip2, required before any derived path enters `src/`.
**What I found:** PASS on every frozen exactness rule. A `#![forbid(unsafe_code)]` reference derived path (derived column from L at a context, its own stable LF, transported (π_W, δ_W), disjoint-cycle fallback, RLE1) matches libbzip2 1.0.8 on streams whose CRCs come from the derived output: 27,587 exhaustive small columns at every origPtr and context (23,972 disjoint fallbacks, 11,878 walks stopping mid-lap, 4,980 rejections agreed), 4,000 random blocks (half malformed), 1,282 libbzip2-encoded blocks including periodic x^q, and the 116 held-out Wikidata blocks. Theorem 1's internals held throughout; the disjoint case never occurred on a valid column. The encoder names first, middle and last copies in periodic blocks; no tie rule is needed. A negative control caught 997/997 off-by-one transports.
**What changed:** new probe crate research/composition-probes/derived-origptr-transport/ only; no `src/`, root `Cargo.*`, `tests/` or bench edit (`tests/common` is reused read-only by `#[path]`).
**What's next:** any derived path proposed for `src/` re-points `check_block` at itself and must pass this suite (S4 with `MIBZ2_WIKIDATA`). Acquisition (leads 2–5) remains the binding gap; this removes correctness, not cost, from the path to adoption.
**Caveats:** exactness only, no timing. Rejection parity is on acceptance; the two rejected classes are those libbzip2 refuses outright.
**Incidents:** none
**Utility:** 2 | a reusable libbzip2-backed gate for every future derived-column decoder path; settles the theorem's production statement.
