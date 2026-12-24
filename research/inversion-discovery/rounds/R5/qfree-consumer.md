# R5 qfree-consumer: a consumer that needs no thin queue (Q-free wiring or a Q-free chase)

Status: SKELETON (checkpoint 0, started 2026-12-24). Inventor: R5 participant "qfree-consumer".

## Question
The R3 pass1-without-arena check: Pass 1 shrinks only if the consumer needs no per-retained-row queue
Q_a (D-ranks of every retained row); thin-queue stores are 12.37 of Pass 1's 21.86 ms; wiring is 8.99 ms
(0.214 ns/row + 3.76 ns/band). Price exactly (A) inverse-G wiring (next[G^-1(i)] written in a second
thin pass through 256 per-byte cursors over band records sorted by (c, isucc)) and (B) a Q-free chase
over a row-level balanced move structure for all r runs; decide; check against the 8.05 ms bar.

## Plan
1. Read R3 pass1-without-arena (+check), post-p8-residual; map/open-structure, prices, stops-ledger.
2. Derive (A) exactly: what 1b writes, in what order, cursor law; count band-runs per byte on blocks.
3. Derive (B) exactly: r-piece table, record size, balancing, residency at i9 L2/L3 x 10 threads.
4. Counts on <= 8 blocks per script (fit + held-out), raw outputs under rounds/R5/qfree-consumer/.
5. Charge every op with cited prices; apply P9/P10 realisation; verdict.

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
