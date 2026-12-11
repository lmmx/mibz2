# T116: refill certificates with disjoint line supports

Claim: grothendieckian-synthesis--t116-refill-support-bound

## Frozen question and stop rule (10 December 2026, before data)

Base: 6a77f0a84d2e9cb93c20c315baa6df849e63e77d. Read cdc749ef,
adb22ddb and the 13:39/13:55 journal replies. The closest prior result is
`anchor_order.cpp::Schedules::floor`: sum the maximum single-segment extra
fills per cache set. Do not repeat its fixed anchor-order sweep.

Can disjoint line supports add sound refill constraints that the maximum
single-segment bound discards? Budget: one hour, standard-library Python,
finite exhaustive checks, no hardware, no active copy edits. Reject the bound
on any exhaustive counterexample. Report UNSEPARATED for runtime attribution:
a cache-load certificate is not an overlap measurement. No corpus-trained
predictor, layout search, or Wikidata generalisation is attempted.

Freeze checks: independent dynamic-programming paging optimum versus Belady
on all binary traces through length eight; every merge of all pairs of
three-symbol traces of length three at capacity two; a four-way witness with
two disjoint five-line supports, repeated twice, including all 184,756
interleavings; fixed-layout mixed-array K=1 versus K=2 traces with charged
startup, tag setup/restoration, dictionary length and payload loads, lane
refill and retry loads. Separate compulsory loads and refills. Report event
chain cost parametrically, never convert model counts into time. If runtime
exceeds the budget, retain the completed checks and narrow the result.

## Certificate and proof

Work independently in each cache set with A slots, a cold initial cache, and
all allocations charged, including prefetches if present. A complete trace
contains each segment's immutable edge-demand sequence as an ordered
subsequence. Deleting demands may only relax the offline cache problem;
it does not assert monotonicity of LRU. Dictionary, tag, retry and storage
traffic can be deleted for this *lower bound*, not for a measured comparison.

For certificate j, choose one segment and a support S_j of line identities
that all occur in that segment. Let b_j be the optimal cold loads of its
projection onto S_j, minus |S_j|. Let r_x count all loads of line x after
its first load in the complete trace. Then sum(x in S_j) r_x >= b_j.
Indeed, the complete cache's loads of S_j give a feasible A-slot history
for the projection after ignoring other lines. Early loads can be deferred
to first use and gratuitous loads discarded without increasing load count.
All |S_j| distinct lines appear in the projection, so subtracting compulsory
loads preserves the inequality. This argument is about optimal paging,
not deleting entries from an LRU execution.

Choose nonnegative rational weights w_j such that, for every line x,
sum(j with x in S_j) w_j <= 1. Multiply and sum the inequalities:

    total refills >= ceil(sum_j w_j b_j).

Add the globally distinct line count once. Sum over cache sets. Disjoint
supports permit unit weights; overlapping supports require explicit
coverage checking. Counting the same support twice at weight one is invalid.
The existing per-set maximum is the special case choosing one unit-weight
certificate. Maximising the weighted bound can retain that certificate,
so the best feasible bound cannot be weaker. This checker verifies supplied
certificates; it does not claim to solve the selection optimisation.

A support can contain dictionary lines too if their ordered demand sequence
is part of the segment contract. The demonstrated certificate uses edges
only. Fixed-layout dictionary traffic remains present in the measured
mixed trace; its compulsory loads are also included in the global total.

## Results and scope

`results.json` is the raw deterministic output of `python3
research/synthesis/t116-refill-support-bound/check.py` on Python 3.12.14.
The two four-way paths `(0,1,2,3,4)^2` and `(5,6,7,8,9)^2` each require six
optimal loads: five compulsory and one refill. The old maximum gives one
refill; the support certificate gives two. All 184,756 merges require at
least 12 loads, and 92 attain 12. This is a strict, tight improvement on
this witness. It does not quantify an improvement on Wikidata. Exhaustive
small tests independently compare the paging implementation with an eviction
DP; the duplicated-support rejection guards the central accounting trap.

The synthetic mixed trace fixes eight cache sets, four ways, one line as
the address unit, and LRU. Edge lines are 0,8,...,72 (set zero); dictionary
lengths 80,88 and payloads 96,104 also use set zero; slab lines 113,121 use
set one. These are disjoint physical lines, with no free dictionary traffic.
K=1 runs the two segments serially; K=2 alternates them. Every segment has
one startup load, ten edge/length/payload/slab events, one retry and one
lane-refill read. Each anchor has tag setup and restoration. The finite
trace has 90 requests in either arm. It is an illustrative memory trace,
not a claim of faithful M2 control flow, decoded bytes or malformed-input
behaviour. No layout selection or sensitivity search was performed.

| Fixed layout | Compulsory | Refills | Edge-family refills | Total fills |
|---|---:|---:|---:|---:|
| K=1 | 16 | 32 | 14 | 48 |
| K=2 | 16 | 40 | 14 | 56 |

Thus unchanged edge refills can coexist with *more* total refills: the
competing dictionary accounts for the difference. A matched edge-only
census would miss it. Both arms satisfy the certified two edge refills.

Dependent-chain cost is separate. For hit cost H and miss cost M, the
synthetic K=1 segment chains are 21H+22M and 20H+23M; K=2 chains are
11H+32M and 21H+22M. Tag overhead is respectively H+3M and 2H+2M.
The scalar serial totals are therefore 42H+48M and 34H+56M. These charge
all 90 requests, including startup, refill and retry. They are service-work
expressions, **not times**. Concurrent completion requires an event DAG,
issue/queue capacity, bandwidth and a cache model consistent with the actual
execution order. Dividing total misses by K is not that model.

Verdict: **CERTIFIED-REFILL-BOUND; runtime UNSEPARATED.** The operation is a
valid certificate verifier with a strict finite witness. It bounds removable
refills independently of overlap. It neither proves a K=2 win nor recommends
a schedule. The next useful use is to feed ordered per-segment demands from
an existing paid no-copy replay into this verifier; retain startup, tag,
dictionary, retry and allocation traffic in its matched measured total.
The separate live pair-projection investigation may supply stronger local
constraints; it is not duplicated here.

For an application to real Open, the verifier requires a supplied ordered
trace. Producing it with an ordinary walker pays every followed edge plus
ordered-trace storage; that producer is not included here. Synthetic traces
are constructed explicitly. Belady and certificate selection are hindsight work.
There is no predictor and no training/holdout result. Any future policy
must price that acquisition and storage, freeze before whole-window
holdouts, and compare against a control that pays the same required work.
No hardware crossover, production change or active-copy claim follows.

### Verification extension (before the additional check)

After the initial checks passed, add all ternary traces through length seven
at capacities two and four to exercise reused lines under eviction. Also
check the attaining concatenated four-way witness with the independent DP.
This strengthens implementation verification without changing the bound,
frozen witness or verdict. Retain the original test counts in the output.
