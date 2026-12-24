# R6 mtf-window: MTF ranks as free local side information (what Pass 1 can decide in a small MTF-record window)

Status: SKELETON (checkpoint 0, started 2026-12-24). Inventor: R6 mtf-window. Build-free.

## Question

RANKING-2 seed W3-5. At Pass-1 time the decoder holds, per MTF run record, the MTF index (rank),
the byte, the width (cut at 127), the running MTF list, and possibly global byte counts. MTF ranks are
a deterministic function of the L prefix, so the question is LOCALITY: which downstream decisions that
Open now makes in arena / elimination / seal / wiring are functions of an O(1) window of records plus
O(1) per-byte state, so that Pass 1 can emit them for ~O(1) uops per record? Decisions to measure:
strip F-bucket position, thin-queue order, band starts, identifier/literal-streak membership, C-thin
selection. STOP if no decision has a bounded window or the removable work is below the 8.05 ms bar.

## Plan

1. Establish exactly what the decoder has at Pass-1 time (src/ MTF/RLE2 decode, Pass 1 inputs; file:line).
2. Define each decision as a function of the L-run sequence; derive whether it is window-local.
3. Count on <= 8 blocks (fit + held-out) the window needed per decision.
4. Price the Pass-1 increment (pass1 rows, map/prices.md) and the downstream work removed.
5. Exactness on primary-row, periodic and RLE1-seam cases; verdict.

## Mechanism or bound (exact)

(pending)

## Exactness

(pending)

## Counts

(pending; raw outputs in rounds/R6/mtf-window/)

## Charged budget

(pending)

## Verdict

(pending)

## Replay

(pending)
