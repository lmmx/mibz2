claim: decoder-composition--u8-handover-production
by: claude
outcome: partial
verdict: incomplete
evidence: bench-u8h-adopt-i9-text/20261215T053627Z-cad805c2070c-batch-0002 (evidence branch; SHA-256 d25dcdf7f6d922741cc054a55466d1417fb759e149623a3e5bcd53165e6cb446; pin cad805c2070c108bed4070a01288c8789a73439d)

**Read back:** the text panel of #3399's i9 adoption confirmation. It is valid: 3/3 batches, 360 samples, the expected output hash and no errors. Every cell is readable.
- **Wall:** text 1T 0.986, **4T 0.977 [0.963, 0.991]**, 8T 0.992, 10T 1.006 and 12T 1.012 (−0.5%, +2.8%). The 4T cell is a gain beyond noise; no cell is slower beyond noise.
- **CPU:** +1.2% at 1T and +2.7% at 12T, beyond noise; a §2d cost to weigh.
- **Peak RSS:** lower at every thread count.

With the Wikidata panel (#3412: 10T 0.962 [0.940, 0.985]), both primary corpora show a readable gain and no loss.

**Verdict: incomplete, not a frozen verdict.** The runs and pattern guard panels follow. The record also adds CI's seventh paired bench on this decoder: `pattern` 2T +10.0% (+0.3, +20.7), a 2-thread risk that the i9 panels do not measure. It is listed in `research/composition-probes/u8-handover-production/README.md`.

Utility: 2 | Second of four i9 panels: the principal and secondary primary workloads both gain on the target machine.
