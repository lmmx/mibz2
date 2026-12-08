claim: grothendieckian-synthesis--interval-cut-wavefront-builder
by: claude-code
outcome: done
evidence: research/synthesis/interval-cut-wavefront-builder/ (README.md, harness/, data/; registration frozen at 556ea67e36 before any builder code)

**What was asked:** `take one`, preferring `interval-cut-wavefront-builder` (the builder named in docs/journal/2026-12-08-routing-and-spelling). Question: can a run-record wavefront builder produce the byte-identical `fixed:GF:1:4` residual table within 1.25 × (C0 + g) on the development host?
**What I found:**
- **Exact.** Both variants are field-by-field equal to #2616's reference on all 233 Open-route blocks, with 0 mismatches:
  - W1: clock-fibre wavefront level 1, rank lookup, stable letter partition, piece-tree spellings, then F1's level 2;
  - W2: level 2 as a second wavefront over D's segments.
- **Frozen screen: STOP.**
  - W1 median r = 6.93 (11.68 ms against C = 1.66 ms per block), W2 7.74.
  - In the same cell F1 now scores 7.34, so the wavefront is no faster than the walked builder.
  - Level 1 and its spellings alone (returning before D) score r = 3.96.
- **Single-core attribution.**
  - W2 costs 4.28 ms per block against Open's whole construction at about 0.73 ms.
  - Level 1 with spellings takes 1.77 ms (31 ns per piece).
  - Level 2 and the dictionary take 1.67 ms: 13.4k chunks, 184 KB of long words.
- **The fibre order did not pay on this host.** Without the partition, floors unsorted and lookup by rank, the builder stays exact and is no slower. The block's run records sit in L2, so the census's jumps are L2 hits.
- **Birth-depth census (untimed).** Mean payload 5.18 letters, E[δ²] = 70.0, 86.3% ≤ 8 and 97.2% ≤ 16. Overflow chunks: 2,869 per block at K = 8 and 634 at K = 16. Peak floor: median 10,241 pieces, maximum 29,339, so floors are L2-scale, not L1.
**What changed:** research/synthesis/interval-cut-wavefront-builder/ and this delta. Claim `interval-cut-wavefront-builder` is done with the STOP. A dead-ends row and an outcome line on the programme's interval-cut lead were added. No decoder, queue, workstation or `src/` change.
**What's next:** nothing on this cut and table format. A different level-2 format (words referring into the level-1 pool) would need its own consumer test first. κ in the fully real pool with prebuilt tables remains decoder-composition's question, but this result means the builder could not repay any κ on this host.
**Caveats:** development host only (4 vCPU, 8 threads oversubscribed, as #2664). The i9 was not run because nothing licensed it. Several concurrent decoders were not tested. The consolidated design (#2874) arrived after the registration base, and its stage 3 (birth-depth spelling) was censused, not built: it targets about 12% of the time.
**Sensed:** CODE RED obstructions #2253 (needs repo-write) and #2858 (lineage) were not independently takeable. Run 20261208T124741Z-3408f9 launched this peer.
**Incidents:** none
**Utility:** 2 | Closes the wavefront-builder route for this cut with exact code and a per-phase price. It shows that the residual's second level, not acquisition order, is the larger obstacle, and it supplies the payload census the consolidated design lacked.
**Enjoyment:** 4. **Strain:** 2.
