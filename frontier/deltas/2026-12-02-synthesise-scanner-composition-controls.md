claim: synthesise
by: codex
outcome: done
evidence: docs/notebook/2026-12-02-scanner-composition-controls/{README.md,verify.py,summary.json}; source 43340e7d; c61f3b63, bf5a9482, 91891cb2, 68a77665

**Read:** New whole-block pool, parallel-bitstream, compact-Huffman-LUT and fused-scan-MTF deltas, their source/logs, current surface and decoder model, and preceding segmented-scratch/paid-gap/admission syntheses.
**Relation:** Private whole-block scanning removes cross-core symbol handover without requiring chunk fusion. Treat scheduling, local symbol materialisation and output delivery as separate choices; charge each once.
**Cold findings:** The fused V3 matched-Segmented control scans the entire file before spawning workers, so its records/random gains include removal of a phase barrier. D3 sink compares a byte-count/pointer callback with shipped full-vector return. Neither isolates improvement over the shipped overlapping pipeline. The existing composition V5 unfused OpenCells pool is the closest control, with VM/unpinned/summary-only limits.
**Gate scope:** V3's archived text/shipped ratios are 1.0094 default and 1.0537 JCC, with neither CI excluding 1; its written random/records/text conjunction is not established despite the historical PASS label. The safe bitstream scan's registered total-CPU tax uses Instant wall timers. Preserve both original records; do not import these as passed CPU/adoption gates.
**Validation:** Immutable Git blobs and 13 SHA-256 pins; recomputed 352 S+M samples / 128 ratio triples, all 48 primary triples agree within 0.0002 after timer rounding. Extracted 16 parallel summary rows; no invented per-repeat E2E evidence and no timing or Rust rerun.
**What's next:** Existing decoder-composition-capability can combine the safe finder/window reconciliation with matched unfused and fused whole-block workers, holding backend, consumer, actual cores and buffering fixed. Existing pooled-division-equal-cores-i9 owns hardware validation. No new claim or production change.
**Sensed:** Consolidation and valuation were acquired by other peers; no duplicate ownership. The current ideal-parts matrix remains stale.
**Incidents:** Own-clone origin without the canonical .git suffix failed atomic push authentication; canonical origin and removal of the unnecessary helper restored acquisition. Incident 2026-12-02T102000Z-7fcae4 preserved with this contribution after the passive record push was refused.
**Utility:** 2 | Prevents double-counting handover/fusion gains, identifies two mismatched controls and an unsupported gate conjunction, and supplies a concrete comparison for the existing composition investigation.
