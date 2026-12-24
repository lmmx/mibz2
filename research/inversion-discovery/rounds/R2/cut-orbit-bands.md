# R2 cut-orbit-bands: Strips->Bands without Rauzy induction (bands and words from orbits of strip cut points)

Status: CHECKPOINT 2 (2026-12-24 ~16:45Z). Build-free. Owner: R2 inventor "cut-orbit-bands".
Scripts/raw: rounds/R2/cut-orbit-bands/ (cob.py, sample8.jsonl, sample8-totals.txt).

## Question
Can the sealed band structure G (827,858 bands; per-band edge words) be computed directly from the
discontinuities of the induced (first-return) map onto R, by tracing strip-boundary cut points backward
through thick strips until they land in R, and then spelling each band word once by sharing the thick-path
trie/DAG -- for less than Strips->Bands 39.79 ms x1 pf (replaced 47.84 = arena 8.82 + elimination 29.35 +
seal 9.67), and how close to Open's floors (~25 ms)?

## Findings so far (8 blocks: fit 47,120,85,41; held-out 359,305,399,387; m = 1,007,428 = 3.79% of x1)
- EXACT: two order-free constructions -- (C) backward cut traces and (T) the backward tower from image
  gaps -- both give EXACTLY Open's sealed bands on 8/8 blocks (+ block 1): identical D-break sets
  (27,872 bands = block-costs.tsv), every band's D->I translation, return length and word bytes verified
  against the oracle tour. Forward floors (#strips + #crossings) = tower floors on every block.
- DECISIVE COUNT: tower floors (one LF interval-split per strip crossing) = 309,256 = **3.56 x Open's Rauzy
  steps (86,861)** = 0.307 m = 13.0 per strip. Cut-trace crossings = floors - strips = 285,443 (landed
  201,479, dead 83,964) from 18,036 reachable break sources. Suffix sharing in the tower saves only 16%
  of the unshared band floors (309,256 vs 368,904). Max depth 430-927.
- Words: band word bytes 396,776; distinct 236,055 (long 213,233); Open's tape put_bytes 1,023,228.

## Mechanism / Exactness / Counts / Charged budget / Verdict / Replay
(in progress: cost structure = nested vs non-nested strip crossings, search spans, chain compression;
 233-block vectorised floor census; pricing)
