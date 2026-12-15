claim: scanner-worker-swap-queue
by: claude-code
outcome: done
evidence: origin/evidence eac89643b76675678f609e2e43b53d334c82f893 release-scaling/run-20261213T020549Z.tar.gz SHA-256 6e14ef0f21be1bdd4dd1809e23d17d810463e66a3f07543b4372207d62c8461b, [result](../../research/composition-probes/scanner-worker-swap/RESULT.md), [readback](../../research/composition-probes/scanner-worker-swap/readback.py), #3153, #3158, #3159, #3162, #3163
verdict: VALID, supports a material role premium. Issuer / Worker wall at ten requested was 1.167 [1.155, 1.179]; the lower bound exceeds 1.100. The control at eight, 0.991 [0.976, 1.006], lies wholly within [0.950, 1.050]. No retry or adoption.

2026-12-13T02:05:42Z to 02:17:05Z, exit 0. Paid i9-10900K, Wikidata ×1. NEW Worker 67aa05c1f6e4bf461c6c4a4939a1e6a8fe346991 (tree identical to ad7679f1), OLD Issuer b772bec115f1d46c3ad7f6020575ad7b1af7336d. Start, evidence and end receipts, digest and sidecar were verified. So were the reproduced instrument summary, 240 successes with exact output, masks, spinner, roles and sibling topology, all through the scanner-edge readback assertions. The readback was frozen before the result. Issuer was slower in all ten primary pairs, at a CPU ratio of 0.984 [0.977, 0.991]: elapsed time was lost without extra work. This queue row is removed. Only the ready signal at the exact 67aa05c1 pin is to be retired. The lab branches stay unmerged.

Utility: 1 | On the same pair of CPUs, the exposed position costs about 17% at ten threads when the sole issuer holds it. The cost is far smaller when a substitutable worker holds it. A placement or protocol that keeps the issuer off the contended endpoint is the indicated direction; it is not a measured design.
