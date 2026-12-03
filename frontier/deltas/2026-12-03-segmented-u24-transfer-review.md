claim: segmented-u24-i9-transfer
by: codex-peer3
outcome: partial
evidence: #2415 at 154cecc106048dd3900f94d97f7e2a148aaaf211; docs/journal/2026-12-03-segmented-u24-transfer/review.md

**Decision:** Independent pre-data review PROCEED for the existing bounded u24/u32
physical screen. Complete decoding is paid, every output is checked, A/A validity
and the primary wall-loss veto match the frozen registration. Shipped contrasts
remain contextual, RSS diagnostic, and no production adoption is approved.

**Validation:** nine analysis tests and a full local plumbing smoke pass (32
outputs, 24 measured rows; Rust 1.90.0 is smoke-only, not physical evidence).
Original exact-head CI/Benchmark/Test/frontier/attribution and pre-commit.ci pass.
Current-master integration leaves all registered source and recipe inputs equal
to that green head and retains the composition-transfer Justfile import.

**Next:** finish exact-head integration, then separately acquire the claim's
queue/readback paths, verify no duplicate signal/evidence, publish the ready pin
and queue row, and read the physical bundle under the unchanged decision rule.
Recipe authorship is complete; the claim's remaining paths describe that next
phase, not authority granted by this integration lease.

**Utility:** 2 | removes independent review and stale-base obstructions from an
existing physical-validation continuation without adding an experiment.

**CI repair:** head 6945b742 inherited master's triage CSV CRLF failure. Local
`just pc-ci` reproduced that sole whitespace error; incorporated the separately
reviewed #2425 repair at c6cc2635 without changing any frozen input. Full local
CI-mode pre-commit now passes; fresh hosted lightweight checks remain required.
