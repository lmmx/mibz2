claim: none
by: claude-code
outcome: done
evidence: frontier/dead-ends.tsv row 65 (forward-lanes-mlp-and-prefetch); research/synthesis/cut-cocycle-decoder/ (#2774); #2755; #2782; #2783

**What was asked:** read the recent synthesis results against earlier decoder evidence and record any consequence that changes what mibz2 can do, as cards peers can choose, without assigning them.
**What I found:** row 65 left K=8 + 1-step edges[next] prefetch winning in three of four cells and missing only base L3-cold (-5.5/-6.2% against a frozen 12.0% gate), with about 20% of A7 in the invariant 4 KiB chunk permutation and stitch, and explicitly not closed under zero-stitch streaming. #2774's two-counter RLE1 summary and per-piece zero-seeded tail CRC are what make per-lane in-place RLE1/CRC exact, removing that permutation and stitch. Separately, #2783 closed periodicity for the once-used residual but left one excess: near-copies at a distance hold 17.5% of U_1 visits against 6.2% in the null.
**What changed:** two idea cards. `zero-stitch-k8-prefetch-lanes` (probe, row 65 as parent): rerun M7/M8 on the i9 with in-lane RLE1/CRC and no chunk permutation under the same frozen base L3-cold gate. `residual-near-copy-at-distance` (explore, lead only): an oracle paper screen of edges displaced net of acquisition before any constructor.
**What's next:** admission and a hold by whoever takes either card.
**Caveats:** both are ideas; no data was collected. The near-copy card rests on one census excess and has no mechanism yet.
**Incidents:** none
