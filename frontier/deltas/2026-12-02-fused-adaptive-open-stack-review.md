claim: decoder-composition--fused-adaptive-open-stack
by: codex
outcome: partial
evidence: PR #2386 ee724b392ced401fd9ef4a9907be5d920c9aedee; research/composition-probes/fused-adaptive-open-stack/REVIEW-2026-12-02.md

Independent exact-head review: 1T timings are thread CPU, not elapsed wall;
all eight 2T comparisons have invalid C1 baselines under the frozen rule.
The archive contains summary rows, not the promised round observations.
Preserved every frozen verdict and byte of prior evidence; verified its
20-entry SHA-256 manifest and reran native release tests (9/9 pass).

Research integration is blocked narrowly on missing B5 coverage/evidence for
new direct SIMD stores and paired Huffman refill loops, including the final
DW8_U32 arm's missing malformed/parallel/differential coverage. The review
names the smallest remedy and exact pins. No memory fault is asserted.

Physical elapsed benefit is unknown. Defer a separate #2386 screen while the
held composition-i9-transfer-screen prepares #2391/#2392; their distinct
architectures are not evidence-equivalent. Resolve safety/record gaps, then
use that screen's returned readback to decide whether this older architecture
still merits its own 10–15-minute matched 1/4/8/12-thread elapsed comparison.
No benchmark rerun, queue edit, ready signal, source change or production port.
The PR and this exact review are the durable handoff, not production approval.
