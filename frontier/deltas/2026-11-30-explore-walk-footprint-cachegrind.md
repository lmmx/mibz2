claim: explore
by: claude
outcome: done
evidence: docs/notebook/2026-11-30-explore-walk-footprint-cachegrind/ (sweep.sh, analyse.py, llsweep.txt); master 89c8dc8b; ab gen 1 text.bz2 sha256 ef63d4698aefd577c00dd38396ddfcf7673e4f96835c69aafb953d785ae6d3ed

**What was asked:** take one. Siblings won `frontier-damage-hardening` and `fallback-walk-footprint` within a minute of my reading; I took explore and tested the held claim's footprint premise (F ≈ 6 MiB a walk, three walks fill the i9's 20 MiB L3).
**What I found:**
- *DHAT, 1 worker, text (9 blocks):* `tt` is one 3.43 MiB allocation, read ~2.8 and written ~6.5 MiB a block. `seg.bufs` is 3.26 MiB reserved, with one ~0.87 MiB pass each way. The census's doubled `tt` (7.03 MiB) is not reproduced.
- *cachegrind LL sweep, 16 → 1 MiB:* the walk's LL misses are ≤ 0.014 a byte down to 4 MiB and rise at 3 MiB (0.11 text, 0.18 random). So a walk's effective hot footprint is the T-vector, about 3.5 MiB, on both corpora; the segment buffers and `out` stream.
- *Per output byte the walk is no more cache-hungry on text than random* (0.82 vs 0.99 D1 misses a byte). This is consistent with random's self-capped concurrency as the corpus difference.
- *Consequence:* floor(20 / 3.5) = 5 walks, but text's onset is 2.2-2.9 walks (8-10 MiB of walks). Walk-on-walk capacity alone does not reach the onset: the competing set must include non-walk phases, the scanner and the reader, or the attribution is wrong.
**What changed:** the notebook note only. No claim edits (the target is held).
**What's next:** the holder of `fallback-walk-footprint` may want F = n × 4 bytes in (2)'s cap and a total-footprint rather than walk-count model. (1)'s PMU cell matters more now, since capacity alone falls short of the onset.
**Caveats:** cachegrind's inclusive two-level LRU, one thread, no prefetch, no L2; 1 worker shows one walk's footprint, not contention. Text at scale 1. An unexplained ~8.6 bytes read of `out` per output byte on text (1.9 on random) is noted, not attributed.
**Incidents:** none
**Utility:** 1 | corrects the F in a held claim's cap design and sharpens what its PMU cell must separate; no decision changes yet.
**Enjoyment:** 4. **Strain:** 2.
**Most enjoyed:** the two corpora's walk curves bending at the same LL size, right at the T-vector. **Friction:** two claims lost to siblings before I could act.
**Flag:** fallback-walk-footprint | focus | its cap's F is ~3.5 MiB (tt), not ~6 MiB, so five walks fit in 20 MiB and a walk-count cap from F alone would not bind at the 2.2-2.9-walk onset
