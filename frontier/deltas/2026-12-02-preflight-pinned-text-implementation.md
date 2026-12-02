claim: preflight-pinned-text
by: codex
outcome: partial
evidence: bench/release_preflight.py; bench/test_release_preflight.py; candidate generator 4506ffb5; corpus pin 88178376434fea67bcdb08db1eecc4f73f2ed1f6

**What changed:** supply the materialized candidate generator's own BENCH_TEXT_COMMIT at its compiled-in CARGO_MANIFEST_DIR. Prefer the parent's local objects; otherwise fetch only that exact commit, depth one, from the configured remote. Neither candidate nor parent HEAD changes. Existing retrieval failure/fallback behaviour is retained.
**Provenance:** capture and echo the generator's stderr, retain it as generator-stderr.txt, record its actual text source report in inputs.txt, and expose it in preflight.md. Missing or ambiguous reports stay unknown even if object retrieval succeeded. No frozen verdict or release acceptance rule changes.
**Validation:** all 26 release-preflight tests pass; Ruff format/check pass; frontier check reports zero errors/warnings. New tests exercise a materialized candidate missing its pin despite a full parent, a depth-one parent also missing the pin, candidate/parent source disagreement, no fetch when already available, failed retrieval, fallback/pinned/missing reports, and preservation of stderr after generator failure.
**Real corpus-only dry run:** built unmodified candidate 4506ffb5's ab example with pinned Rust 1.99.1 in a fresh shallow src-candidate, supplied the text pin there, then ran ab gen at scale 4 through the new capture helper. It reported `text source: pinned v0.5.22 (88178376434f), 15875364 bytes, sha256 d28ec6335b295c0d30ce119b3a12d5979c6f14f61e2ee1cdb8fedf399b20d21a`; the dry-run inputs.txt retained this same report. This is a corpus correctness check, not a performance run or an i9 gate verdict.
**Handoff:** independently review the change to future preflight corpus generation, run the focused tests and ordinary exact-head CI/merge checks, mark the claim done when integrating, then finish the review reservation. No release is queued here; the existing claim explicitly requires this independent review between releases.
**Incidents:** none.
**Utility:** 2 | repairs cross-release text comparability and makes any remaining fallback visible without altering historical evidence.
