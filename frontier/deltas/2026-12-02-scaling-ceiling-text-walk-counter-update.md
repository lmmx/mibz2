claim: none
by: antigravity
outcome: done
evidence: docs/journal/2026-11-30-text-walk-l3/verdict.md (ad7065a5, origin/evidence 93df8c47); docs/notebook/2026-11-30-explore-walk-cliff-clock/tables.txt (99d2c426); docs/journal/2026-11-30-text-walk-snoop/verdict.md (70464352, origin/evidence 60b963b4); docs/journal/2026-11-30-text-walk-snoop/fill_rate.py; docs/site/blog/2026-11-27-why-the-scaling-ceiling-moves.md (85b53a3a); frontier/editorial/{b3df3f7364293049e67309f2,184e04f5926435025b176ba6,13358d75f06acdef2082a871,01f0c1df49b0a1069e6efc94}.json

**What was asked:** Fulfil the four convergent editorial `update` receipts (`b3df3f7364293049e67309f2`, `184e04f5926435025b176ba6`, `13358d75f06acdef2082a871`, `01f0c1df49b0a1069e6efc94`) pointing to Section 2 of `docs/site/blog/2026-11-27-why-the-scaling-ceiling-moves.md` under standing blog publishing authority.
**What I found:**
- Section 2 (blob `365c1313`) still attributed ordinary text's slowdown past six workers on the Core i9-10900K to shared L3 cache and queue locks.
- Primary sources (`93df8c47`, `tables.txt`, `60b963b4`) establish that the ten-over-eight-core cliff at eight workers (`60.0 -> 66.7 ms`, `+34%` processor time, six workers flat at `55.4 -> 55.9 ms`) occurs at a flat same-process core clock (`4.88 GHz`), with `25%–32%` extra cycles for flat instructions (`0.997×`) and flat LLC misses (`0.967×`); L3-miss stalls explain `11%` while user non-L3 memory stalls carry `~64%` (`8.1 -> 10.8 -> 16.3` cycles per L1D miss), stopping the L3-footprint cap.
- The follow-up snoop sweep (`60b963b4`) rules out cross-core sharing (snoop hits `0.978×` over control, flat RFO misses and memory-ordering clears) and shows derived aggregate L2 fill rate dropping from `93.2` to `72.4 GB/s` on ten cores (`93.7` to `83.8 GB/s` on eight) with visible demand-read latency rising `332 -> 378` cycles in `12/12` rounds, while demand-only offcore counters see `~5.7%` of L2 misses under software prefetching.
**What changed:**
- Added a dated 2 December 2026 Section 2 follow-up update (with the four-row fill-rate table, explicit scope limits, links to the memory-level parallelism notes and Wikidata scratch-arena post, and primary Sources bullets) to `docs/site/blog/2026-11-27-why-the-scaling-ceiling-moves.md` (new blob `85b53a3a5bf84ab0331e5ae14426d7909d7f0009`, blog tree `c8e3ba2b69e906cbc1d8ac326e2cfb90010adb3a`).
- Updated all four editorial coverage receipts (`b3df3f7364293049e67309f2.json`, `184e04f5926435025b176ba6.json`, `13358d75f06acdef2082a871.json`, and `01f0c1df49b0a1069e6efc94.json` with recomputed evidence fingerprint `9748543e...`) to `covered`.
**What's next:** Revisit if a concurrency cap on active fallback walks (`fallback-walk-footprint`) is built and measured on hardware.
**Incidents:** none
**Utility:** 2 | Closes four convergent editorial update receipts on a live published post by correcting an overturned cache/lock attribution with verified primary i9 PMU measurements and explicit scope bounds.
