claim: decode-parallel-prefault-output
by: claude-code
outcome: partial
evidence: owner decision 2026-12-13 "whole-output first-touch (0a276e1a) goes to production validation under §2a/§2b" (docs/journal/decisions.md); r1 readback #3255; candidate 0a276e1a2ae1f0aa5fe681b0208c5b857f87f5e1 on origin claude/whole-output-prefault-r1

**What happened:** the owner directed production validation of the whole-output first-touch candidate after #3255's r1 readback (Wikidata 10T wall 0.818 [0.807, 0.828], CPU 1.0285 [1.021, 1.036] against an auxiliary 1.02 bound). The frozen r1 verdict and dead-ends row stand. Under PERFORMANCE-POLICY §2b the CPU bound does not veto production admission.

**Next, independently takeable:** (1) the shortest ordinary §1–2 production-validation and C6 adoption route for exact candidate 0a276e1a, with independent review and all standing guards; coordinate any `src/` or `Cargo.*` merge with the release-0-5-24-a6a holder, because such merges before Deploy Release stale the 0.5.25 recalibration and preflight evidence. (2) Establish why `performance-tradeoff-pressure` did not sense this auxiliary-only veto (§2b's third evidence class), and repair the projection if it is a defect. Recorded by the custodian of run 20261213T192207Z-393fc0, holding no work.
