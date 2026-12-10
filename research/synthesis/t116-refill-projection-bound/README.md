# T116: two-stream compulsory-plus-refill certificates

## Frozen question and budget (2026-12-10, before implementation)

Claim: `grothendieckian-synthesis--t116-refill-projection-bound`.
Base: `6a77f0a84d2e9cb93c20c315baa6df849e63e77d`.

Can an exact minimum-paging calculation over two ordered segment projections
strengthen the single-segment refill floor without counting shared fills twice?
This is an independently checkable bound, not a scheduling policy or native
performance experiment. Budget: 90 minutes; finite exhaustive tiny checks plus
constructed four-way witnesses, no hardware and no production/copy changes.

Read first: the `cdc749ef` placement/cache account and `adb22ddb` opposite-order
witness, then the 13:39 instruction account and 13:55 independent check in
`docs/journal/2026-12-08-exchange/`. The closest prior is
`open_walk_skip/anchor_order.cpp::Schedules::floor`: maximum single-segment
refills per set plus global compulsory fills. The proposed distinction is an
exact *joint* two-stream lower bound, not another fixed anchor-order sweep.
The live `decoder-composition--t116-event-dag-bounds` investigation owns a
separate event-dependence question; this investigation changes no DAG model.

Decision rule: accept the theorem/tool only if a second exhaustive algorithm
agrees on every registered finite case, the bound never exceeds complete LRU
replays, and a witness strictly improves the existing singleton maximum.
Otherwise STOP with the failed witness. An accepted mathematical result still
leaves the physical lane-count crossover UNSEPARATED.

The input contract must include fixed byte addresses, line/set geometry,
ordered segment events and a complete observed trace. Charge startup, tags,
control/retry reads, dictionary lengths and words, slab and assembly traffic in
the observed ledger; a missing region is an explicit scope limit. Distinguish
requests, compulsory fills and refills. Retain cold entry and write allocation.
A projection lower bound may relax the ordering of overhead, but may never
label that relaxation an achievable schedule. No fitting or predictor is tested;
interior traces are supplied after walking and all optimisation is hindsight.
