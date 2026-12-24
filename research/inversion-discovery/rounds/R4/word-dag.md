# R4 word-dag: band words as a shared suffix DAG built directly from the strip IET

Status: CHECKPOINT 1 (2026-12-24). Worker: R4 inventor "word-dag". Counts on 8 fresh blocks done; pricing and
like-for-like comparisons in progress.

## Question

Band words total 12,072,613 B x1 (P8/R2 exact); Open's tape puts 32,908,218 B; distinct long words 206,078
(7.5 MB). R2 cut-orbit-bands measured that a content-level suffix trie shares ~50% of per-band spelling steps
(184,834 trie nodes vs 368,904 band floors on 8 blocks) but "needs the words first". Changed premise: build the
trie/DAG without the words, from the strip IET itself (runs + primary row). Characterise shared suffix nodes in
run/piece space, give an algorithm creating each distinct node once, count its events on fresh blocks, say how
spelling reads a word (contiguous or segment list; inline16/long), and charge it against Strips->Bands (39.79 pf).

## Findings so far (8 fresh blocks: fit 7, 93, 162, 208; held-out 240, 279, 341, 421)

- Content suffix trie = label quotient of R2's backward tower (child content = (strip byte, parent content)).
  Exact: on 9/9 blocks (47 + 8 fresh) the content-id partition of bands equals the word-bytes partition, and the
  node count equals R2's word-built suffix trie (block 47: 19,867 = 19,867).
- The quotient has no row-space meaning: Z_u (rows whose residual word is u) lies inside SA(u) but SA(u) holds
  5.76x as many rows (41.48M vs 7.20M); only 32.8% of content nodes have Z_u = SA(u); merging adjacent pieces
  of one content id removes only 9.0% of pieces (269,509 vs 296,020), and only 0.3% keep one D->I translation.
- The mirror (prefix, "same past") structure is row-space: the forward tower (R-blocks pushed forward by psi,
  split at F-segment boundaries, J-part -> bands) reproduces Open's bands exactly (9/9) with 182,238 pieces vs
  296,020 backward pieces and 334,347 P8 steps; with forward chain compression 132,660 events vs R2-definition
  backward 182,225; Open steps 82,689.

(sections below are being filled)

## Mechanism or bound (exact)

(pending)

## Exactness

(pending)

## Counts

(pending; raw: rounds/R4/word-dag/fresh8.jsonl, check47.jsonl; script wdag.py)

## Charged budget

(pending)

## Verdict

(pending)

## Replay

```
cd /home/user/mibz2/research/inversion-discovery/rounds/R4/word-dag
python3 wdag.py 47 > check47.jsonl                                   # regression vs R2 (0.2 s)
python3 wdag.py 7 93 162 208 240 279 341 421 > fresh8.jsonl          # fresh blocks (~2 s)
```
