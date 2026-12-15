# Do width deadlines buy elapsed time on real lanes?

Frozen before any timing, 13 December 2026. Investigation `decoder-composition--width-deadline-execution`.

## Why this question

[Width deadlines](../width-deadlines/README.md) proved that a copy may raise its date up to a width-derived deadline without deepening the block. In the eight-worker byte model with exclusive ownership of written lines this removes a large part of the service: in [I's line-date constructor](https://github.com/lmmx/mibz2/tree/d5234fd9f044f532ac46c6a9de5d716f69a80e59/research/synthesis/line_dates) the earliest dates D cost 42,481,940–42,547,306 modelled bytes, the width remainder A 26,014,296–26,022,055 and the v remainder R 24,981,618–24,989,542 (aligned, `result.txt`). The only timing so far was one worker, where the date decision cost +1.2% and the parallel advantage had "no measured parallel counterpart". [Line rendezvous](../line-rendezvous/README.md) has a real four-thread executor, but only for the online O dates. Nobody has executed D, A or R dates on actual lanes.

## Contract

Source: line_dates `stream.hpp` at d5234fd9 and inverse-floor at 97e537db, unchanged except one added mode `D` whose date is the definition's readiness (`t = ready`). Corpus `corpora/wikidata.bz2`, SHA-256 82f65ace…, 431 blocks, alignment 0. All arms use the same walk, the same 1,962,331 deferred copies of 186,630,309 bytes (identical `d,s,n` sequence, asserted) and identical seeds. Only each copy's date and lane differ.

Lane assignment `G` (charged): per block and date, union every copy sharing a 64-byte line in which some copy of that date writes (write/write or read/write), then place whole components on four lanes longest first, keeping issue order inside a lane. O alone also has its own online worker (fold j mod 4, as in line rendezvous), which needs no pass.

Arms, all with schedule S (one block at a time, the team meets after every nonempty block date):

- **D** earliest dates + G
- **A** width remainder `max(ready, 1+(origin/64) mod (13−w))`, mod 11 for a use from the root, set when the definition closes, + G (the width-deadlines rule as this constructor implements it, mode `A`)
- **R** v remainder `max(ready, 1+(origin/64) mod (12−v))` at each use, mode `R`, + G
- **O** online masks, online worker
- **P** online masks + G

An independent validator must accept every arm's plan (strict earlier date for every source byte, no line shared with another lane's writer within a date) and reject a collapsed plan. Every execution is compared with the decoded block outside timing.

## Measurement

One process, one persistent OpenMP team of four on four distinct allowed CPUs, active waiting, as in line rendezvous. Before each execution restore seeds and poison deferred bytes outside the clock. Clock from the start barrier to the last meeting (CLOCK_MONOTONIC_RAW). One warm round, then twelve scored rounds; round k uses the arm order DARO P rotated by k mod 5, reversed on even k. Every sample kept.

Charged construction: during supply, for every block, run the walk and then G for each arm in an order rotated by block, timing each (thread CPU and wall, single thread). Report per-arm totals.

Also report the four-lane model bound (sum over block dates of the largest lane's bytes) for each arm.

## Decision rule

- **P1** R vs D. Execution wall paired R/D median below 0.90 with at least 10 of 12 below one: materially cheaper execution. The reciprocal (D/R) rule: material cost. Otherwise unresolved at this scale.
- **P2** A vs D, the same rule.
- **Net charge.** A supported arm keeps its saving only if its total walk+G time minus D's is smaller than the median paired execution saving (D−arm). Otherwise the saving is spent on date computation.
- Descriptive: O and P against R, O against P (online lane choice versus grouping), measured ratio against the four-lane model ratio.

## Budget and limits

One local measurement run (about 10 minutes of CPU), one audit run. A defect found by validation may be fixed once before timing; no repeat of timing to change a verdict. Local four-CPU VM, GCC 13.3. Excludes entropy decoding, run preparation, output delivery and CRC. No i9 request, decoder adoption or production claim.
