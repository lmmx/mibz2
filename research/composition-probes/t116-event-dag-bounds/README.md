# T116: a conditional overlap certificate, and why miss streaks do not suffice

**PASS for the finite accounting certificate; UNSEPARATED for Open/Wikidata
latency.** This contribution supplies a small checkable bound and counterexample,
not a lane-count performance result. It changes no decoder, copy experiment or
hardware queue. Registration: [REGISTER.md](REGISTER.md). Source baseline:
`6a77f0a84d2e9cb93c20c315baa6df849e63e77d`.

The requested predecessors are [placement/refills at cdc749ef](../../../docs/journal/2026-12-08-exchange/2026-12-10-fold-placement-chatgpt.md),
[anchor indistinguishability at adb22ddb](../../../docs/journal/2026-12-08-exchange/2026-12-10-anchor-offer-chatgpt.md),
and the subsequent [instruction screen](../../../docs/journal/2026-12-08-exchange/2026-12-10-inband-cost-chatgpt.md)
and [Callgrind reply](../../../docs/journal/2026-12-08-exchange/2026-12-10-ir-floor-claude.md).
The latter asks for consecutive miss-chain lengths per lane. Those are useful
statistics, but are not the weighted dependency critical path: hits, dictionary
reads, joins, startup and retries can connect separated runs of misses.

## A ledger and a bound that keep the mechanisms separate

Fix an arm, its complete demand sequence, layout, initial cache state, cache
policy and classification rule. For each disjoint region r count requests N_r,
first fills C_r and later fills R_r. A first access under a cold write-allocate
model is a compulsory fill even if it is a tag store; distinguish read/write
requests when pricing a different write policy. Then hits H_r=N_r-C_r-R_r.
A skipped request and an avoided refill are different facts. A control reread
is charged even if it does not advance a lane. Shared dictionary fills belong to
the same cache as edges and slabs. Classifying edges in isolation answers a
different question.

Now supply a DAG of the required precedence between *these events*, including
address, data and control dependencies. Give node v a nonnegative service cost
w_v. A common toy contract gives hit cost h, fill cost l, and separately charged
non-memory cost U, so total serial work is

    W = U + sum_r [N_r h_r + (C_r + R_r)(l_r - h_r)].

The longest weighted path is computable by D(v)=w_v+max D(parent), with empty
maximum zero; let L=max D(v). For the minimum completion time T* over non-preemptive executions respecting
this DAG and supplying at most P identical event-service slots,

    max(L, W/P) <= T* <= W.

Every such execution obeys the lower bound. The upper bound is the explicitly
available fully serial topological schedule, **not** an upper bound on an
arbitrary stalled implementation. The lower bound follows from each path
being serial and from total service capacity. With unlimited independent
resources, starting each ready event immediately attains L. No machine cycles,
MSHR count or bandwidth is implied by P. To make this a physical lower bound,
all w_v must be valid lower service costs and all edges real mandatory
precedence; an upper bound additionally needs a realizable schedule and upper
service costs. Neither is established for the i9 here.

For a chosen fully specified model schedule with length B, define overlap
credit O=W-B. In a bulk-synchronous model of serialized per-lane visits,
B=setup+sum_round max_lane(weighted visit)+cleanup. This is an attainable
unlimited-resource schedule in that model. At matched parameters and layout,

    B_new - B_old = (W_new - W_old) - (O_new - O_old).

This identity separates additional demand/refill service from overlap credit.
Expand the W difference by region into delta N, delta C, delta R and delta U;
do not call a decrease in B a refill saving when delta R is positive. Conversely,
a refill reduction need not outweigh extra startup, control or emission work.
With heterogeneous resource classes replace W/P by the separate necessary
resource-work/capacity bounds, taking their maximum with L. Do not sum those
lower bounds: they may describe concurrent work.

## An executable witness at one fixed layout, then offsets

[check.py](check.py) produces [results.json](results.json) with Python 3 alone.
Its witness is a small abstract no-copy demand DAG, **not a claimed bzip2 block
or a source-faithful Open trace**. Cold four-way LRU uses 1,024 sets and 64-byte
lines (addresses are already line numbers). It explicitly pays tag writes,
startup checks, dictionary initialization, slab initialization, visits,
control retries and tag restoration. Each visit is edge -> dictionary length
-> dictionary payload -> slab. There is a barrier between rounds. No startup
cache contents are supplied free. Costs are arbitrary units: hit 1, fill 10.

Two lanes have two visits each. After paid setup, the edge outcomes are either
(M,H)/(M,H), or (M,H)/(H,M). Every visit also has three dependent hits. Both
arms have identical category/reason/hit/compulsory/refill counts, total work,
per-lane visit cost 17, and maximum consecutive visit miss streak [1,1]. Yet the
aligned arm overlaps the two expensive visits in one round; the opposed arm
has an expensive visit in both rounds. The raw certificate shows the exact
nine-unit difference: work 100 in both, critical path 83 aligned and 92 opposed,
and overlap credit 17 versus 8. No lines are saved; it is entirely overlap in this DAG.

This does not repeat the anchor-order sweep. It changes ordered outcomes, and
makes no scheduling policy. The same counterexample holds for every l>h with
a difference l-h. It establishes that counts, per-lane cumulative work, and
maximum miss streaks cannot determine a barrier-dependent cost. Removing the
barrier makes both independent lane paths cost 17, emphasizing that the
source/control dependency matters as much as miss classification.

Only after the fixed layout is checked does the script rotate dictionary sets
by 341 and 683. This witness has enough associativity that its conclusion is
unchanged. A separate six-demand check has four competing edge lines plus one
dictionary line in one set: the repeated edge is a refill at offset zero and a
hit after the dictionary rotation. That is a minimal check that dictionary
traffic and layout can change the edge refill ledger; it is not Wikidata
layout sensitivity evidence.

The checker independently enumerates every root-to-node path for the witness
DAG, and every choice of a lane per round for 5,050 binary visit-cost matrices
with one to four lanes and one to three rounds. It verifies the weighted-path
recurrence, the batch formula and capacity bounds. Output is deterministic:

```sh
p=research/composition-probes/t116-event-dag-bounds
python3 "$p/check.py" > /tmp/t116-event-dag.json
cmp /tmp/t116-event-dag.json "$p/results.json"
```

## Where the certificate stops

Cache classification is supplied by canonical replay order, then held fixed
while this DAG is priced. A changed issue/completion order can change cache
residency, merge outstanding same-line requests, or change replacement order.
Therefore an arbitrary DAG scheduling result cannot be coupled to a sequential
LRU trace and called a realizable cache execution without another proof or a
joint cache/service replay. Our toy witness has no capacity evictions and its
shared dictionary accesses are already resident, so its classifications are
stable under the displayed schedules. That is not established for Open.

The next matched T116 lane-count comparison should export a source-faithful
ordered event tape for K=1,2,4,8,16: tag setup/restoration, anchor startup and
lookahead, batched edge requests (including aborted batches), control scans,
refills, dictionary requests, slabs, assembly and any malformed-input fallback.
State which source dependencies are mandatory and which model barriers are
conservative assumptions. Report both the longest weighted path and consecutive
miss streaks, plus compulsory/refill counts, instruction overhead and resource
bounds. Compute all arrays in one fixed layout before offsets. Trace extraction
is diagnostic work, not a free runtime scheduling predictor; any eventual
predictor must pay learning and use whole-window holdouts. Until those costs and
ordering assumptions are supplied, a physical lane-count crossover is
**UNSEPARATED**, even when a histogram or an oracle suggests headroom.
