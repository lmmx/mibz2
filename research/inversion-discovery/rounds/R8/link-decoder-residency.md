# R8 inventor: link-decoder-residency (R5 W6-3: B2-type residency closure for link-array decoders)

Status: CHECKPOINT 1 (2026-12-24). Build-free. Scripts and raw outputs: `rounds/R8/link-decoder-residency/`.

## Question
W6-3: does every decoder that builds per-row links from runs and chases them (Open's class) pay >= 1 L2-missing
dependent event per maximal run / per first visit when the per-block link structure exceeds the i9's 256 KiB L2?
If yes, Links->Output is closed at 10 GB/s by residency. Differs from R6 identifier-io-bound: R6 asked for an
ideal-cache I/O-complexity floor (free reorganisation, sorting allowed), which is tiny. Here the model is the
chase itself: a dependent load per retained row at a layout fixed before the chase, on the i9 cache geometry.

## Progress so far
- census.py -> census.out (all 233 blocks, from block-costs.tsv + manifest): Open 4 B links median 398 KiB,
  p90 660, max 905; > 256 KiB on 232/233 blocks. Packed successor ceil(log2 m_b) bits: median 212 KiB, > L2 on
  52/233. Nothing fits 32 KiB L1 (min m_b 65,112).
- sim_links.py calibration on block 9 reproduces sim_b2 (D4 lane1 LRU 256K 0.20085). Block 9: at 2.25 B/row the
  chain is fully L2-resident (compulsory 2.25/64); first visits of thin runs miss 0.31 (others 0.10): the per-run
  law fails pointwise; tiled chase re-fetches 0.41-0.99 lines/step vs natural order 0.20 misses/step.

## Mechanism or bound (exact)
(pending)
## Exactness
(pending)
## Counts
(pending)
## Charged budget
(pending)
## Verdict
(pending)
## Replay
(pending)
