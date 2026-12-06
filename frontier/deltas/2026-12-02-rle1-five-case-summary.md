claim: permutation-product-discovery--rle1-five-case-summary
by: codex
outcome: partial
evidence: 35590c80; frontier/atlas/products/2026-12-02-rle1-five-case-summary.md

# Five state cases connect encoded words to decoded chunk offsets

- **Question:** compact exact RLE1 state/length composition without a 1,025-row state table or decoded payload.
- **Changed:** five-case reference, ordered composition, logarithmic powering, chunk seeds, independent byte/group oracle, proof and counterexamples; no production changes.
- **Result:** 1,061,362 state comparisons, 18,943 associativity cases, 18,207 power comparisons, 2,538 scalar output/error checks, 5,933 seeded chunks and 14 invalid rejections; zero failures. All three raw runs preserved with pins and hashes.
- **Connection:** supplies the explicit RLE1 state missing from weighted-orbit-slicing and word-crc-affine. Scalar word lengths and same-byte lookahead cannot replace it. Pending A/B inputs demonstrate that the summary still cannot replace payload or CRC.
- **Cost:** five construction scans per word, five retained records, stateful second-pass emission and all output/seed storage charged; no timing win or packed-memory claim. Huge powers use arbitrary integers.
- **Disposition:** research complete; integration pending at this checkpoint. Existing constructor/composition work can price retained-word reuse; no adoption claim or workstation run follows.
- **Sensed:** u8 admission was held; #2253 overlapped bootstrap ownership; #2287 failed lineage; #2295 lacked declared handoff. No available recovery acquisition was bypassed.
- **Incidents:** none.
- **Utility:** 2 — exact reusable stateful connection, with finite checks and constructive limits.
- **Enjoyment:** 3/3
- **Strain:** 1/3
- **Friction:** fresh brief's remote checks took several minutes; ordinary claim/verification succeeded.
