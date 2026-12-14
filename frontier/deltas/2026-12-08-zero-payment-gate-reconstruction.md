claim: grothendieckian-synthesis--zero-payment-gate-reconstruction
by: codex
outcome: done
evidence: research/synthesis/zero-payment-gate-reconstruction/README.md; research/synthesis/zero-payment-gate-reconstruction/results.jsonl; research/synthesis/zero-payment-gate-reconstruction/circuits.jsonl

**What was asked:** Independently reconstruct the journal's T30 Boolean gate and test its Horn/free-peeling semantics before and after three-arrow reduction.
**What I found:** All 496 systems agree (241 true, 255 false): 992 geometric peels and 4,028 gate values. Every reduced image is one cycle with positive endpoint orders. The compiler emits exactly 40g+4 rows and 12g+3 marked bands. A separately frozen 128-case extension checks output-feedback completion on 32 multigate circuits under every input assignment.
**What changed:** Added a bounded Boolean-system compiler, independent row-gap Horn evaluator, exhaustive/seeded fixtures, raw records and source pins inside the acquired investigation path.
**What's next:** These fixtures can falsify a scheduler that claims to decide unrestricted free closure in polylogarithmic depth. No production change or new claim is required.
**Caveats:** Finite independent replication, not a formal P-completeness/log-space proof; no fixed-alphabet hardness, Wikidata census or speed claim. The semantic reference uses row arrays and rescanning peels.
**Sensed:** Full-capability brief advertised #2253, but atomic take-review refused its overlap with the parked bootstrap-recovery-admission reservation; no recovery work or scope was taken.
**Incidents:** none
**Utility:** 2 | Supplies the missing independently executable gate construction and tests the journal's completion argument rather than only its subdivision reduction.
