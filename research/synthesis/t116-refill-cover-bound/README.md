# Fractional certificates for unavoidable refills

## Frozen investigation

Question: can fractional line-cover certificates improve the single-segment
refill floor even when every pair of segment supports intersects? This is a
cache-traffic bound for T116, not a scheduling policy or a latency prediction.

Source: `cdc749ef67a1012a96ac6f17d8c664941780c7fd`,
`adb22ddbaac7ac79c0687f90a51f44df57995489`, and the 13:39/13:55 replies in
`docs/journal/2026-12-08-exchange/`. The closest prior bound takes the maximum
single-segment refill floor in each cache set. Concurrent investigations own
disjoint-support packing and exact two-segment projections; neither is
implemented here. This investigation uses fractional weights on overlapping
single-segment supports.

Before data: a positive result requires a proved bound, a standard-library
certificate checker, an independently exhaustive tiny-cache check, and a
strict improvement witness with pairwise intersecting supports. If these fail,
record STOP. Any conclusion about physical speed or the actual Wikidata
crossover remains UNSEPARATED without complete matched traces and latency
evidence. Budget: at most two hours, 100,000 tiny finite cases, no hardware,
production implementation, active-copy changes, or queue changes.

Use cold, set-associative caches with demand allocation, no bypass or
prefetch, fixed physical line mapping and fixed capacity per set. Single-stream
traces must be unavoidable ordered subsequences of every compared execution.
The checker charges every supplied event, including edge, dictionary, startup,
tag, refill-control and retry events. Omitting any of those from a *complete*
traffic comparison is forbidden; a projection lower bound may omit events
explicitly and remains a relaxation. Fixed-layout results precede any layout
sensitivity. Trace acquisition is offline analysis and receives no policy
credit. No scheduling predictor is fitted.

## Result: a fractional refill certificate

Fix one cache set of capacity a. Stream i has ordered line trace t_i, support
L_i, and cold optimal demand-paging cost O_i. Put r_i = O_i - |L_i|. The
existing bound is max_i r_i. Let F_l count all global fills of line l, and
R_l = F_l - 1 for every demanded line. For any execution containing each t_i
as an ordered subsequence,

    sum_{l in L_i} R_l >= r_i.

Proof: restrict the execution's cache history to L_i. Its loads provide a
feasible cache history for t_i with at most a slots, possibly with premature
loads made for other streams. Defer each premature load until its next
demand, discarding unused loads. This cannot increase loads or occupancy.
Deleting the other demands therefore leaves a feasible demand-paging history
for t_i with at most sum_{l in L_i} F_l loads. The offline optimum O_i is no
larger. Every line in L_i occurs globally, so subtract |L_i|. Additional
traffic, including dictionary, tags, retries or storage, cannot invalidate
this relaxation. It can make the certificate loose.

Choose rational y_i >= 0 satisfying, for each line l,

    sum_{i: l in L_i} y_i <= 1.

Multiply the inequalities by y_i and sum. Nonnegative R_l implies

    R_set >= ceil(sum_i y_i r_i).

Add the distinct demanded lines C and sum over cache sets. Thus
`fills >= C + sum_set ceil(sum_i y_i r_i)`. The checker uses exact rational
arithmetic, validates every line constraint and computes each O_i with
Belady's replacement rule. A certificate containing the optimum dual is not
required. The automatic candidate is either the best singleton or a uniform
weight equal to the reciprocal of maximum line incidence. It never asserts
dual optimality. An external solver can supply rational weights, which face
the same exact checks.

This specifically handles overlapping supports. With disjoint support one
can use unit weights, but that case belongs to the concurrent support-bound
investigation and is not this result. Pairwise overlap does not force weights
to choose just one stream: the triangle below supports weights of one half.

## Checked witnesses

The one-slot traces `0101`, `1212`, `2020` have pairwise-intersecting supports.
Each has two compulsory lines and two mandatory refills. Every line belongs
to exactly two supports, so y = (1/2, 1/2, 1/2) certifies three refills plus
three compulsory fills. The old maximum certifies only five total fills.
An independent finite dynamic program enumerating interleavings and eviction
choices finds a minimum of seven. This is a strict improvement, not a tight
answer. Naively summing all three r_i would claim nine fills and be false.
The checker rejects that double-counting certificate.

`self-test.json` records 3,298 exhaustive tiny-instance validations: every
pair of nonempty words of length at most three on three lines, at capacities
one and two, plus 256 seeded three-stream cases with varied set counts.
The exact reference enumerates every interleaving and eviction choice; it
shares neither Belady's implementation nor the dual calculation. This tests
the bound on finite instances; the proof establishes its general scope.

`mixed.json` is a synthetic four-way, four-set address fixture. It repeats
two of three four-line groups in each stream. Each group contains two edge
lines and two dictionary lines. All start in set zero at the fixed primary
layout. Its 48 address operations charge 24 dictionary reads, 12 ordinary
edge reads, and three each labelled startup, tag, refill-control and retry.
These labels audit inclusion only: this fixture is not claimed to be an
Open execution or a BWT input. Every operation is included in the same
cache; there is no free dictionary or free control stream.

| Address fixture | Compulsory | Old refill floor | Fractional refill floor |
|---|---:|---:|---:|
| Fixed primary layout | 12 | 4 | 6 |
| Dictionary base shifted by one line | 12 | 0 | 0 |

The second row is a sensitivity after the primary result, with the same
events and only the dictionary base shifted 64 bytes. It shows why an
edge-only bound cannot stand in for fixed-layout mixed traffic. The zero
floor is not a claim of zero actual refills. Assembly stores, dirty
writebacks, physical set hashing, prefetch and allocation are not supplied
by this fixture and are not priced. Such omissions preclude a full-cost
claim; they do not invalidate the explicit projection lower bound.

## T116 interpretation and UNSEPARATED receipt

For a matched baseline with F0 fills, this certificate caps the number of
removable fills at `F0 - C - certified_refills`, provided baseline and
candidate contain the same certified projections, start cold, and use the
same cache model and layout. A lower observed refill count is evidence of
fewer modeled transfers. Neither the lower bound nor unchanged transfer
counts establish how dependent reads overlap. Address ordering, lane
startup and retry dependencies, instruction throughput and finite memory
resources remain needed for that distinction.

**UNSEPARATED for actual Open lane counts and physical speed.** No new
Wikidata trace was collected and no K = 1/2/4/8/16 ranking is asserted. The
certificate is an independently checkable cache-side limit that can consume
the mandatory per-segment traces from that comparison. Do not include a
schedule-specific retry sequence as mandatory for another schedule without
proving the projection relation. Conversely, a complete measured comparison
must pay all startup, tags, retries, dictionary, slab and assembly traffic,
even if the lower-bound certificate drops some of it.

Dependent-chain cost is **unknown**, not zero. These offline traces are
analysis inputs, not a pre-walk catalogue or predictor. Acquiring them online
would read the interior and must be charged. No training, oracle-selected
policy, anchor sweep, target measurement, or hardware queue action occurred.
The remaining useful connection is to feed source-verified mandatory mixed
traces into this verifier while the matched lane replay records its own full
traffic and dependency ledger. The certificate may still be too loose on
Wikidata, as the prior single-segment bound was.

### New journal readback at the integration checkpoint

The 14:10 reply, `2026-12-10-gap-catalogue-chatgpt.md` at
`f5a6a26855acb0006303d4200a27974bb1fdd95b`, now supplies a matched five-width
M2 replay on 233 blocks. At K = 4 versus 8 it reports 19,895,493 versus
21,313,493 total fills: **1,418,000 extra fills** at eight lanes. Its
P = 4 service-round surrogate falls by 1,085,613 rounds. Those are prior
source results, not reruns here. They reinforce the distinction: the modeled
eight-lane benefit cannot be described as fewer total transfers. The surrogate
still excludes hit dependencies and other physical costs. The saved aggregate
CSVs do not contain the ordered line-support projections required by this
certificate, so importing those counts cannot establish a new Wikidata bound.
No bound or verdict above is changed by this readback.

## Reproduce

Python 3, standard library only, assertions enabled:

```sh
d=research/synthesis/t116-refill-cover-bound
python3 "$d/check.py" > /tmp/refill-self-test.json
cmp /tmp/refill-self-test.json "$d/self-test.json"
python3 "$d/check.py" "$d/mixed.json" > /tmp/refill-mixed.json
cmp /tmp/refill-mixed.json "$d/mixed-result.json"
python3 "$d/check.py" "$d/mixed-shift-one.json" > /tmp/refill-shift.json
cmp /tmp/refill-shift.json "$d/mixed-shift-one-result.json"
```

An input event contains a region, byte offset, optional positive byte size
(default one), and audit kind. Region bases are byte addresses. Range reads
expand to every intersecting line; repeated operations remain repeated.
The checker never trusts the audit kind to decide hits. Its optional
`weights` maps each set number to rational strings, one per stream. Input
traces and their source-level inevitability remain a caller obligation.
