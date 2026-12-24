# R7 cycle-certificate: a walk-free certificate that psi is one n-cycle (or k equal cycles)

State: SKELETON (started 2026-12-24, round R7, inventor). Build-free.

## Question
Every non-walk route (copy parses from runs, F2, the oracle-price-list row-1 allowance) is exact only if it
can certify, without walking, that psi is a single n-cycle through the primary row (or k equal cycles for a
periodic block): a crafted L with several psi cycles and a matching CRC must decode exactly as the reference
walk from the primary row does (or be detected and routed to the walk). What is the cheapest exact
certificate, and what does it cost (target <= ~1-3 ms x1)?

## Plan
1. Read R1 RANKING-1/2 seed, periodicity-cyclic, sadic-grammar, open-structure; R4 envelope + checks.
2. Derive candidate certificate classes: (a) first-return / partial induction on a small subinterval + covering
   argument; (b) parity/sign and other conjugacy invariants (necessary only); (c) counting identities on
   bands / first-return map; (d) output checksums a multi-cycle L cannot satisfy; (e) by-products of the
   route's own acquisition (F2 parse coverage).
3. Prove exactness; brute-force test on all small columns ({a,b} n<=12, {a,b,c} n<=8, all primary rows).
4. Count on >= 4 real blocks (fit + held-out), price with map/prices.md rows, apply P9/P10 realisation.
5. Verdict + replay.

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
