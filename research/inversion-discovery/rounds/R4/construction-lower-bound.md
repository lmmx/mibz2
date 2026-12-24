# R4 construction-lower-bound: a lower bound on band-construction events across all construction orders

Status: IN PROGRESS (2026-12-24, worker R4 "construction-lower-bound"). Build-free.

Checkpoint 1 (counts landed): junction bound d_2 = r2E (rauzy-census formula) = Open's distinct junctions on 8/8 fresh
blocks (7, 57, 103, 160 fit; 240, 277, 323, 405 held-out); Open steps / bound = 1.396-1.575 (pooled 1.4735); Open's
excess = duplicate junction creations exactly; delta-bound max_k d_k/(k-1) peaks at k = 2 on every block;
simulation subclass (forward trie) >= 1.92x Open steps, tower 3.45x, P8 4.16x. Raw: construction-lower-bound/fresh8.jsonl.
Checkpoint 2: all 233 blocks from existing records (R2 overlay = d_2 with bucket-split roots; block-costs steps):
steps/d_2 min 1.315, median 1.440, p90 1.545, max 2.031 (block 270), pooled 1.448 (1.4575 vs census r2E 1,831,217).
Private-junction refinement (root of each final word must sit on a junction no other final word uses, else a
duplicate): LB = d_2 + ceil(B0/2), B0 = 2,545 of 28,616 final nodes on fresh 8 -> +2.1%; steps/LB 1.443.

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
