claim: decoder-composition--u8-handover-production
by: claude
outcome: partial
verdict: incomplete
evidence: bench-u8h-adopt-i9/20261215T043518Z-cad805c2070c-batch-0002 (evidence branch; SHA-256 8bddbb9bc6734fe9eff83d2a4788f53ff77b0a754cb734622dac39aa59e62946; pin cad805c2070c108bed4070a01288c8789a73439d)

**Read back:** the Wikidata panel of the u8 handover's i9 adoption confirmation (#3399; registration on master by #3409). It is valid: 3/3 batches, 360 samples, the expected output hash and no errors. Every cell is readable.
- **Wall:** 1T 0.996, 4T 0.992, 8T 1.011, **10T 0.962 [0.940, 0.985]**, 12T 0.978 [0.955, 1.001]. The 10T cell is a Wikidata gain beyond noise on the target machine; no cell is slower beyond noise.
- **CPU:** 10T −2.5% and 12T −2.8%, both beyond noise.
- **Peak RSS:** −0.9% to −5.5% at every thread count.

Full table in `research/composition-probes/u8-handover-production/README.md`.

**Verdict: incomplete, not a frozen verdict.** `adopt.py` scores the four panels together. This panel is read and dequeued, and the text panel (`bench-u8h-adopt-i9-text`) goes next under a fresh completion-row grant at the same pin and review, then runs and pattern.

Utility: 2 | First target-machine evidence for the u8 handover after two VM screens found nothing: a Wikidata gain at the principal workload's 10-thread cell.
