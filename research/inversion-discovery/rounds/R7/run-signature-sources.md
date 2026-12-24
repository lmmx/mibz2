# R7 run-signature-sources: copy sources discovered from Pass-1 run signatures, not from rows

State: SKELETON (started 2026-12-24). Author: R7 inventor (isolated, build-free).

## Question

R1 RANKING-2 S3: can repeated structure be discovered from the run stream itself (Pass 1 sees
records in row order = sorted-context order, with MTF ranks), so that an equality of record windows
in two different row ranges certifies that two row intervals co-travel (equal futures for k steps),
and the certified pairs remove >= 8.05 ms of work after their own full cost (hash at Pass-1 prices,
table, verification, seams, RLE1/CRC)? Target from RANKING-2: < 0.3 ns per visit.

## Plan

1. Read RANKING-2 S3, cylinder-copies (+check), identifier-core, census-text, R6 mtf-window.
2. Derive exactly what an equality of record windows (L-run patterns) certifies: theorem about
   LF/psi images of whole row intervals (co-travel of intervals), with the correct direction.
3. Count certified pairs and their coverage (rows/visits/bytes) on <= 8 blocks (fit + held-out).
4. Define the decoder use (which work it removes: visits, band constructions, spellings).
5. Charge: hashing, table, verification, seams, RLE1/CRC; apply P9/P10 realisation.
6. Verdict vs 8.05 ms bar.

## Mechanism or bound (exact)

(pending)

## Exactness

(pending)

## Counts

(pending; raw outputs in rounds/R7/run-signature-sources/)

## Charged budget

(pending)

## Verdict

(pending)

## Replay

(pending)
