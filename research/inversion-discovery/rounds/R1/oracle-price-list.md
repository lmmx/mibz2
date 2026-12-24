# R1 oracle-price-list: price list of oracle representations (skeleton, 2026-12-24)

Status: RUNNING (skeleton). Owner of this file: oracle-price-list inventor. Raw outputs and scripts:
rounds/R1/oracle-price-list/.

## Question
For each representation a new decoder might take as input (LZ77, LZ-End, lex-parse, Phi-BMS (r
phrases), SA samples at run heads, phrase-end ranks, tour order of retained rows, band itineraries,
cylinder tables, an SLP of size g, anchors = time of every k-th retained row): (1) its exact value
as a free oracle against the hole budgets (the typed-hole valued LZ77 at 96.2 ms net on 10t_direct),
and (2) the maximum acquisition cost that still clears the 3% bar. Consumer specified explicitly
(copy loop with memcpy by length class, resume costs, RLE1+CRC+stores).

## Plan
1. Read map/prices.md (done), census-text, census-tour; holes.py copies() model for LZ77 96.2 ms.
2. Fix the consumer model per representation (what the decoder still pays given the oracle).
3. Census counts per representation (from map census or computed on 6-12 captured blocks, scaled).
4. Value = replaced-hole ms - consumer ms; max acquisition = budget - consumer ms (bar applied).
5. Table + verdict.

## Mechanism (exact)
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
