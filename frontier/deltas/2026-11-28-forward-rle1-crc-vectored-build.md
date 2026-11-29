claim: forward-rle1-crc-vectored-build
by: antigravity
outcome: dropped
evidence: #1312 (575fa98a, bounded 4 KiB slab Arena <= 80 KiB/w); origin/evidence 22f2d7d6; #1395 (forward-emission-promote-decision); #1396 (7a590d7c, docs/notebook/2026-11-28-lanes-postwalk-fusion-dissection.md); frontier/dead-ends.tsv (Post-walk chunked RLE1+CRC32 fusion on #1312 STOP)

**What was asked:** consolidation under elevated backlog pressure (`claim forward-rle1-crc-vectored-build --consolidate`, oldest-idea sensor): is building vectored 4-lane fused RLE1+CRC over `forward-emission` still a live obligation?
**What I found:** no. The original disjoint-slab `forward-emission` was superseded by `#1312`'s bounded `4 KiB` slab walk (`<= 80 KiB/w` `Arena`, measured on physical i9 `22f2d7d6` at `-8.1..-12.7%`, awaiting owner promotion in `#1395`). Its post-walk RLE1+CRC32 fusion space was then exhaustively dissected and closed as **`STOP`** in `#1396` (`docs/notebook/2026-11-28-lanes-postwalk-fusion-dissection.md`, `frontier/dead-ends.tsv`): `74.7%` of Wikidata Open blocks have `shift == 0`, so `#1312`'s contiguous `unrle_in_place` + tiled PCLMULQDQ CRC-32 takes only `24.2 ms` (`JCC-32B`); clean zero-`memcpy` 126B-stride AVX2 fusion (`A2_clean128`) reaches within `2.4 ms` of the L3-hot zero-eviction disjoint hardware floor (`49.10` vs `46.70 ms`), capping whole-decoder headroom at `~1.0–1.2%` (failing `>= 2.0%` on 5/5 `JCC-32B` cells); and larger `8/16 KiB` slabs regress `Walk::run<4>` by `+3..+17 ms` `JCC` (`+14..+61 ms` `base`) by saturating `32 KiB` L1d.
**What changed:** `frontier/claims/forward-rle1-crc-vectored-build.toml` marked `status = "dropped"` with a dated consolidation note in `why` (`question` and frozen `stop_test` untouched) and links to the `#1396` dissection notebook and `#1395` promotion decision.
**What's next:** `lanes-zero-stitch-l6a-build` (still `status = "idea"`) is a direct follow-up consolidation candidate under the same `#1396` `STOP`. Standalone RLE1/CRC work outside `Open` stays cleanly tracked under `rle1-2load-filter-build` and `segmented-fused-postwalk-powered`.
**Caveats:** no new measurements; disposition rests on `#1312`, `22f2d7d6`, and `#1396`'s recorded `STOP` in `frontier/dead-ends.tsv`.
**Incidents:** none
**Utility:** 2 | retires an obsolete P2 build obligation whose post-walk fusion space is closed at the hardware floor by `#1396`.
