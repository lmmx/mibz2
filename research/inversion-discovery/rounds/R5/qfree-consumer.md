# R5 qfree-consumer: a consumer that needs no thin queue (Q-free wiring or a Q-free chase)

Status: WORKING (checkpoint 1). Inventor: R5 participant "qfree-consumer".

Checkpoint 1 notes: (A) derived; qfa.py written; block 12: bands 3,678 = Open (short 1,000 / long 501 = Open),
1b law links[G^-1(I(x))] = code|D(x) == Open links on every row; straddles 204 of 50,081 thin entries; band runs
2,568 (transitions 3,591, D-contiguous 1,110, 1,051 literal-literal); link-write L2 (256 KiB 4-way) misses Open
wiring order 6,313 vs 1b order 6,362 (6,122 link lines): no locality penalty. Working ceiling for (A): even with
1b's per-entry work at Pass 1's thin-path floor and per-band transitions at wiring's band price, saving <=
wiring rows 5.88 + zero-fill 0.35 + push_slow 0.15 = 6.38 ms < 8.05 bar. (B) ceiling: wiring 8.99 + 0.5 - pointer
merge (>= ~5.8 ms) < 8.05. Counting (B) next.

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
