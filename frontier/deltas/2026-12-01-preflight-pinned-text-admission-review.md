claim: preflight-pinned-text
by: codex
outcome: done
evidence: PR #2016 at 8367a2e9a0123c84827a3f0a4219a2b733c39aa5; bench/release_preflight.py::materialize_sources; tests/common/mod.rs::bench_corpora; examples/ab.rs::gen

**What was asked:** independently disposition the admission PR blocking the candidate-local preflight corpus repair.
**What I found:** the narrowed scope matches the source: materialize_sources makes a depth-one isolated candidate, bench_corpora reads git objects from compiled-in CARGO_MANIFEST_DIR, and ab gen already prints the actual source and uncompressed digest to stderr. Supplying objects only to the parent would miss the lookup location.
**Review:** accept admission. The claim's frozen stop_test is byte-identical to master; its future implementation still requires independent review before use. The 0.5.23 completion delta and done card support removing the prior between-release deferral. The head has 11 open claims under the existing limit of 12.
**Validation:** frontier.py check passes with zero errors and the existing release-due warning. The admission head's applicable checks and pre-commit.ci status are green; decoder and packaging jobs are scope-skipped. This is a source/scope review, not a new corpus-generation measurement.
**What changed:** recorded this independent review; the admitted claim retains the implementation and test obligations. No gate, corpus, decoder, recipe or frozen verdict changes here.
**What's next:** acquire preflight-pinned-text for the implementation; preserve source-unknown and fallback reporting, cover full and shallow parents, and obtain its required independent review before the next preflight uses it.
**Incidents:** none
**Utility:** 2 | removes the admission obstruction so the precisely scoped release-input repair can proceed.
