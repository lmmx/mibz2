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

## Distinct extension, frozen before its data

The joint total-fill bound passed the initial finite checks. Its limitation is
that total fills do not identify edge refills. Add a 0/1 weighted version of the
same recurrence: edge-line loads cost one, other lines cost zero but occupy the
same cache. Check it against enumeration of replacement histories (not Belady,
which is optimal only for equal load costs), on binary streams through length
three and both nonzero 0/1 line-weight assignments. A mixed four-way witness
must show a strictly higher edge floor when the dictionary is present. Failure
leaves edge attribution UNSEPARATED; retain the total-fill result unchanged.

## Result: BOUND_VERIFIED; physical crossover UNSEPARATED

The checker agrees with two independent finite methods: 4,800 unweighted
merge/paging cases, 1,350 weighted cases, and 20,833 complete LRU replays. Its
constructed mixed-cache witness has 24 requests, 12 compulsory fills and 12
refills. The singleton floor is 13 fills; the pair floor is 14. Thus *at most*
10 of the observed refills can be removed within that trace contract. This is
strictly stronger than the previous singleton maximum on this witness.

A separate four-way witness forces an **edge** refill solely through dictionary
competition: edge demands `0,1,2,3`, dictionary demand `4`, edge demands
`0,1,2,3`. Edge-only optimum is four fills; the weighted mixed-cache optimum
is five edge fills, with four compulsory. Giving dictionary fills zero weight
in the objective does not give the dictionary zero cache occupancy. The
unweighted mixed objective prices its fill as well. The witness is one fixed
set layout. There is no layout search or sensitivity claim.

These are abstract address-trace witnesses, not constructed BWT blocks and not
Wikidata measurements. The complete observed witness ledger explicitly counts
startup, tag setup/restoration and retry reads. No slab or assembly events occur
in the witness. A full Open application must supply them. The input API accepts
all region/kind demands in one cache and supports any fixed geometry; it does
not silently invent an absent dictionary or storage trace. This finite result
neither quantifies the old 233-block floor's improvement nor chooses K.

## Bound and proof

Fix cold entry, line addresses, set mapping, associativity w, and mandatory
ordered event streams P_s. Every admissible execution must contain every P_s in
order. Events may be reads or write-allocating writes. Include dictionary,
metadata and storage accesses in the same set mapping. The exact replay pays
all events, including ownerless control/setup/retry events; the bound relaxes
the ordering of those ownerless events, retaining their compulsory lines.

For set z and chosen owner pair (s,t), let U_z be the lines in their projection.
Let O_z(s,t) be the minimum fills over **every** merge of the two streams and
**every** legal eviction history in a w-slot cache. Let D_z(s,t)=|U_z|. With D
all distinct lines in the complete trace, every admissible execution has

    fills >= D + sum_z max_{singletons and pairs} (O_z(s,t)-D_z(s,t)).

Consequently, if a fully charged observed run has F fills, its possible refill
saving is at most F minus this floor. That is a ceiling on savings, not an
attainable schedule. Different sets' minimisers may demand incompatible global
orders, which only makes the bound more optimistic.

Proof: restrict any full execution to one pair's demand projection in set z.
Each full residence interval of a line can supply at most one projected load:
ignore loads unused by the projection and defer other loads to their first
projected demand. Evict by the full execution's residence endpoints. The
result uses at most w slots and no more loads of any line than the full
execution. Hence O_z <= sum_{l in U_z} F_l. Subtract one compulsory load per
line in U_z, and add the full execution's compulsory loads outside U_z. Its
refill count is therefore at least O_z-D_z. Take the maximum of valid floors
inside a set, then sum disjoint sets. **Do not sum pairs or owners in a set.**
Two identical `(01234)^2` streams at w=4 each need six fills; together also need
six. Adding their individual refill minima would incorrectly assert seven.

The same proof works with nonnegative line costs. For the checked 0/1 variant,
set cost one on edge lines and zero on other lines: O then lower-bounds edge
fills **while every dictionary demand still allocates and competes for slots**.
Subtract the number of distinct edge lines in the pair and add all compulsory
edge lines in the full trace. Minimise the weighted objective directly;
furthest-next-use eviction is not an optimiser for arbitrary line weights.

## Exact operation and cost

`optimum(a,b,ways,costs)` is a Bellman recurrence on consumed prefix lengths
(i,j) and the unordered resident set C. At each state choose either next demand.
A hit advances its prefix at no fill cost. A miss pays its line's cost and
tries each resident victim, or the free slot. Terminal value is zero. Every
merge/replacement history has exactly one such transition path, proving the
recurrence exact by reverse induction on remaining demands. The code's equal
cost checker separately enumerates all merges and applies Belady to each;
the weighted checker separately enumerates forward replacement histories.

For lengths p,q and d distinct lines in a set there are at most
(p+1)(q+1) sum_{i=0}^w binomial(d,i) states, each with at most 2w transitions.
This is deliberately an expensive hindsight diagnostic. Materialising the
interior trace costs the walk and its dictionary address discovery plus trace
writes; solving it is additional work and storage. No free producer, online
policy, predictor, elapsed-time estimate or instruction saving is inferred.
A bounded prefix/subsequence is also a valid but weaker projection; record
what was dropped. This implementation targets small projections and Python's
recursion/memory limits, not full 233-block computation.

## Reproduce and use

From the repository root (Python 3, standard library only):

```sh
python3 research/synthesis/t116-refill-projection-bound/check.py > /tmp/t116-bound.json
cmp /tmp/t116-bound.json research/synthesis/t116-refill-projection-bound/results.json
```

`--input FILE.json` accepts `events`, `ways`, `sets`, `line_bytes`. Each event
has a nonnegative byte `address`, a `kind` for the ledger, and an `owner` string
(or null for relaxed-order overhead). Supply one event per actual line demand,
not one per high-level copy. The observed event list is replayed in its given
order with one shared LRU cache. Owner projections are extracted in that order;
owner labels must identify dependencies preserved by the proposed comparison.
Do not label a rescheduled lane as an invariant segment without proving it.
Weighted query use is directly through `optimum`, with a 0/1 dictionary keyed by
every line in both streams.

For T116's K comparison, retain identical demanded bytes, constructor, layout
and cache state. Supply startup, tags, refills, aborted-batch retries, dictionary
lengths/words and storage events. Report the observed request/compulsory/refill
ledger separately from this floor and from a dependency-cost model. A lower
critical path with unchanged or higher fills is an overlap hypothesis; the
paging bound cannot convert that hypothesis to wall time. No hardware queue or
active copy implementation was changed. The smallest next use is to run this
operation on bounded per-set projections from a complete mixed no-copy replay,
then report how far observed refills remain above the certified floor.

## Fresh-state checkpoint

While this work was being integrated, `f5a6a268` published the 14:26 lane-scale
reply (`2026-12-10-gap-catalogue-chatgpt.md`). Its mixed four-lane count is
11,486,397 edge fills; the 8- and 16-lane totals rise while ideal miss-service
rounds fall. This does not invalidate the projection theorem: it reinforces the
need to keep refill quantity and overlap separate. That report supplies the
empirical K comparison; this contribution supplies only the independent paging
operation. Its instruction/round inequalities are not calibrated by this work,
and this work makes no claim to have reproduced that new corpus replay.
