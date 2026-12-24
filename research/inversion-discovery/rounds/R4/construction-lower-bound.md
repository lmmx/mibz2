# R4 construction-lower-bound: a lower bound on band-construction events across all construction orders

Status: SKELETON (2026-12-24, worker R4 "construction-lower-bound"). Build-free.

## Question

Three exact constructions of Open's 827,858 sealed bands and words exist (x1):
- Open right-end Rauzy elimination: 2,668,970 node steps, 32,908,218 tape bytes;
- R2 cut-orbit-bands backward tower: 9,767,342 pieces, 6,040,140 compressed events;
- P8 forward simulation: 11,244,755 dependent steps = 12,072,613 word bytes.
R2 streaming-induction proved an impossibility for Open's own order only. Changed premise: bound ALL
construction orders. Define a model broad enough to contain all three, derive a lower bound on events, count it
exactly on fresh blocks, decide whether Open's 2.67M is within a small constant of the bound.

## Plan
1. Model: interval-operation algorithms on the strip/piece IET (split, translate, compare, emit), output = band
   boundaries + I-starts + words (Open's seal format).
2. Candidate bounds: (a) output-size: bands + distinct word-suffix nodes (trie); (b) cut-propagation classes
   (landed traces / break sources); (c) image-cut crossings; (d) Rauzy-type P0 - P_K.
3. Count exactly on 8 fresh blocks (fit + held-out), compare with Open steps per block.
4. Price: bound x realised per-event price (P9).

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
