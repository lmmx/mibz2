claim: decoder-composition--packed-word-physical-screen
by: codex
outcome: partial
evidence: research/composition-probes/packed-word-physical-screen/{registration.md,src/main.rs,screen.py,test_screen.py}; repaired source c70915b1bb9dd27d294d0d3f9f11f757908f8f00

Implemented the #2396 P1 versus matched C2 physical wall-time screen, including a same-control A/A arm, 1/4/8/12-thread Wikidata and text, six guards at 1/8, frozen full-input hashes, byte parity, per-process peak RSS, balanced pairs, complete-matrix validation and a 20-minute cap (expected 10–15 minutes). It reuses the existing log-ratio paired confidence interval and preserves every primary/guard result. Any credible valid primary loss vetoes transfer, without a minimum-loss allowance. A/A or guard invalidity prevents TRANSFERS. Diagnostic transfer does not adopt production code or waive policy secondary/memory gates.

The adapter links repaired #2404 dependencies; the #2396 source and those dependencies are checked against the frozen source at runtime. It does not include #2398 or duplicate #2408. No decoder changes, queue edits or i9 timings were made. Physical benefit remains unknown.

Validation: safe Rust release parity unit test passes across both arms and A/A at 1/4/8/12; seven Python input/scorer regression tests pass (including missing non-winning primary coverage, arbitrarily small credible primary loss, A/A drift, invalid guards, duplicate/nonpositive data and parity drift); end-to-end local smoke completed 18 fresh-process samples at 1/4/8. Cargo fmt, clippy with warnings denied, Python compile and bash syntax pass. Local compiler is 1.90.0; these are correctness/smoke checks, not pinned-toolchain performance evidence. The physical recipe enforces 1.99.1.

The ordinary successor packed-word-i9-transfer-screen admits the recipe wiring and execution/readback obligation outside the investigation's scope. It excludes the held workstation-queue mechanism. Next: integrate this adapter, acquire that run claim, add the root just recipe, publish an exact reviewed green ready pin and queue row after legitimate queue acquisition, then read and disposition the archived bundle. Queueing alone leaves that obligation open.

Utility: 3 | replaces a review-only handoff with a bounded executable exact-pair screen and actionable ordinary publication path.
Incidents: none
