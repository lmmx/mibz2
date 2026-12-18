claim: decoder-composition--review-3397-compact-b5
by: claude-code
outcome: done
evidence: PR #3397 candidate `15eba6fb0f63a789e8aa4dc2d5509713b4d21f25`; master `d5957d1a`; [review record](../../research/composition-probes/review-3397-compact-b5/README.md); PR Miri run 49515971036

**What was asked:** independent B5 review of #3397's changed aarch64 dispatch, MTF and runs fronts (compact symbols), including the new unsafe boundaries.
**What I found:** sound on the safety question for that scope; nothing blocks merge. Each bound was re-derived: store guards against `max`, the move tables and second-level rows, bitmap capacity and slack words, the unaligned bitmap read, record slots and count overflow, the compact adapter's `pos256` handling. The performance claim is not part of this verdict.
**What changed:** the review record only. No source change.
**Evidence:** aarch64 under qemu with PMULL present: mtf 4/4, runs 35/35, crc 5/5, rle 9/9, kernels 1/1. My own Miri run of the compact MTF tests passes. Two mutants were caught: the weakened 64-byte store guard (Miri UB) and a removed bitmap slack word (the builders' length assertion).
**What's next:** the author can integrate #3397 under the ordinary gates once its remaining checks and the frozen stop test allow it. The CRC and RLE1 kernels rest on the earlier review (6348124162); they were not re-reviewed.
**Caveats:** qemu and Miri, no physical aarch64; no fuzzing beyond the PR's own; one mutant is caught by a `debug_assert` rather than a memory error.
**Incidents:** unpersisted: this session's `gh` token is invalid, so the review could not be posted on #3397 or a PR opened for this record; the branch is pushed for the custodian.
**Utility:** 2 | removes the pending independent-review gate on #3397.
