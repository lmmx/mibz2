# Open strict deferred suffix price

Claim: decoder-composition--open-strict-suffix-price

Frozen before measurements, 2026-12-10. Baseline master
cae52bc5cc3cff0d8d35d90b2b90c19ef5249499; src/open/endpoint.rs unchanged.
Question: on actual Open (not Cells) Narrow Wikidata execution, how many distinct
strict losers occur before a full-turn seam, tie, reversal, common-tail removal,
arena growth or remaining-row exhaustion, and how many packed link stores can
strict-only deferred suffix materialization avoid against explicit scalar updates?

Use all 12 SHA-256-pinned bench/wikidata.json windows. A copied baseline crate is
instrumented without changing joins, words, rule IDs, list updates or routing.
Rust 1.99.1. Decode every whole block via Open and compare complete bytes and CRC
to Plain. Exclude Wide records from Narrow totals but report route coverage.
Instrumentation is not timed and is not a generated-code or decoder speed claim.

A phase has one direction/winner and distinct losers; close it at the full-turn
seam before the first loser repeats. Width ties, reversals, common tails and both
eliminate returns close the phase. Existing SPIRALS batching is a separate
boundary/event, not expanded or credited as deferred-splice savings.
For each scalar strict cut count 0 packed writes at adjacency, 4 with one middle
node and 5 otherwise. For the deferred phase count 0 at full turn, otherwise
6 - [k=1] - [one-node middle], with k distinct strict losers. This charges the
boundary materialization at every exit. Record per-block grouped raw counts by
side, exit, k, scalar stores and deferred stores, including singleton phases.
Widths, spelling handles, joins and spills are excluded and remain costs.

Decision rule: reject the opportunity if the exact schedule checks fail or if
aggregate packed stores saved are nonpositive; otherwise report the measured
logical opportunity and the smallest paid strict-loop implementation to test.
No performance acceptance, production edit or i9 queue change is authorized by
this diagnostic. Finite budget: 90 minutes wall, one complete corpus census plus
one deterministic reproduction, existing exhaustive schedule checker, and one
small independently checked phase replay. Preserve a precise handoff if gates
cannot finish within that bound.

Prior evidence: 00:37 journal's 158,323 finite suffix checks establish geometry,
not a real trace census; phase_writer_checks prices marked W16 Cells proxies,
not Open; PR #2982 records pinned-compiler STOP for the distinct proper-tie
rewrite (+2.38% instructions/+1.29% stores), so source stores are not speedups.
The splice-contraction-step STOP concerns per-row retained-map evaluation rather
than endpoint strict induction and is not reopened here.
