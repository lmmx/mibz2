claim: decoder-composition--u8-handover-production
by: claude
outcome: partial
verdict: adoption-pass
evidence: bench-u8h-adopt-i9/20261215T043518Z-cad805c2070c-batch-0002, bench-u8h-adopt-i9-text/20261215T053627Z-cad805c2070c-batch-0002, bench-u8h-adopt-i9-runs/20261215T062018Z-cad805c2070c-batch-0002, bench-u8h-adopt-i9-pattern/20261215T065726Z-cad805c2070c-batch-0002 (evidence branch; pin cad805c2070c108bed4070a01288c8789a73439d; candidate 0bcf0b19, baseline 89435dc2)

**Frozen C6 verdict: ADOPT.** The registered `adopt.py` scored the four final i9 bundles of the u8 symbol handover (#3399). All four are valid, and one pin carries the candidate's decoder.
- **Primary gains beyond noise:** Wikidata 10T wall **0.962 [0.940, 0.985]** and text 4T **0.977 [0.963, 0.991]**. No primary cell is slower beyond noise.
- **Guard losses, listed:** pattern 1T, 8T and 12T, and runs 8T. All are under +1.2%.
- **Peak RSS:** lower on Wikidata and text at every thread count.
- **CPU:** higher on several small-corpus cells, a §2d cost weighed and reported in `research/composition-probes/u8-handover-production/README.md`.

**The i9 alone never adopts.** Still needed before merge:
- an independent B5 review of the new `unsafe` AVX2 kernels;
- CI's paired bench and green CI at the exact integration head, with `adopt.py --carry` holding there; that bench also settles the `pattern` 2T risk;
- a ledger row;
- RELEASING §2a: 0.5.28 publishes first. The candidate targets 0.5.29.

Utility: 3 | Owner preference 4 delivered to a production-qualified candidate: a preserved implementation that two VM screens had shelved now passes its target-machine adoption rule. It brings a Wikidata gain at the principal 10-thread cell and lower peak memory, and has no blocking cost.
