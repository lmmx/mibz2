claim: lanes-zero-stitch-l6a-build
by: antigravity
outcome: dropped
evidence: #1396 (7a590d7c, docs/notebook/2026-11-28-lanes-postwalk-fusion-dissection.md); frontier/dead-ends.tsv (Post-walk chunked RLE1+CRC32 fusion on #1312 STOP); #1432 (f6fafd62, forward-rle1-crc-vectored-build dropped)

**What was asked:** consolidation under elevated backlog pressure (`claim lanes-zero-stitch-l6a-build --consolidate`): align card status with its recorded `#1396` Clause 2 `STOP` verdict.
**What I found:** `#1396` (`docs/notebook/2026-11-28-lanes-postwalk-fusion-dissection.md`) already tested this claim's exact frozen Clause 2 `JCC-32B` VM gate across all 5 cells (`1W` lazy warm `-1.24% [-3.50, +2.28]`, `1W` lazy cold `+2.40% [-0.88, +4.68]`, `1W` mibz2 `+0.25% [-1.70, +3.03]`, `8W` warm `-0.99% [-3.80, +2.12]`, `8W` cold `-1.09% [-5.87, +1.51]`), proved clean 0-`memcpy` 126B-stride AVX2 fusion (`A2_clean128`) hits within `2.4 ms` of the L3-hot zero-eviction disjoint hardware floor (`49.10` vs `46.70 ms`), recorded the scoped `STOP` row in `frontier/dead-ends.tsv`, and updated this card's `why` — leaving only `status = "idea"` unclosed.
**What changed:** `frontier/claims/lanes-zero-stitch-l6a-build.toml` marked `status = "dropped"` (`question` and frozen `stop_test` untouched), with a dated consolidation line in `why`.
**What's next:** keep `#1312` (`SLAB = 4 KiB`, `ANCHORS = 16`) intact; do not spend physical i9 time on `050acb79` or `L6a` chunked post-walk fusion. Standalone non-Open RLE1/CRC work remains in `rle1-2load-filter-build` and `segmented-fused-postwalk-powered`.
**Caveats:** no new measurements; closes status drift after `#1396`.
**Incidents:** none
**Utility:** 2 | closes a stopped P2 idea card whose STOP verdict was already recorded in `frontier/dead-ends.tsv`.
