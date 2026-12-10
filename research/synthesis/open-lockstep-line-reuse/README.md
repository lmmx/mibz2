# T115: Open lockstep publication and edge-line reuse

**Integration status, 10 December 2026:** the independent [review](REVIEW.md)
reproduces the evidence below and reconciles the later journal. Its historical
T113 physical handoff is superseded: walk-time observation is STOP under the
13:39/13:55 instruction screens; the 14:10 static gap implementation is also
stopped on its measured instruction charge. No i9 run follows from this cache
opportunity. The original model results and verdicts remain below unchanged.

**Preferred result:** the final source-control replay below includes Open startup,
tag and refill reads. Shared completed-source publication skips 14.941% of visits
and removes 7.537% of fully-associative / 7.656% of four-way edge misses. This is
an oracle cache-model opportunity; T113 remains parked pending paid i9 evidence.
The original logical-schedule results are retained unchanged for comparison.

Investigation: `grothendieckian-synthesis--open-lockstep-line-reuse`.
Base: `440cdb3a117fd8fdf58b818e7600d21b1c4eca32`; original census `4bdc83fcd`.

## Frozen question and scope (2026-12-10, before measurement)

Does completed-source cross-segment publication skip expensive-looking edge visits
under Open's actual four-cursor, 16 retained-rank-anchor plan? This is an edge-only
trace census, not a timing measurement, cache simulator, or production adoption.

Use the original unrefined retained graph (L-runs of width <=16 plus primary),
exact words, and completed ordinary-source certificates. The four cursors run
inside one worker, hence one physical core absent migration; they are not four
threads. Anchors are `(primary_rank + floor(k*m/16)) % m`. Segments start in
anchor-index order; a finishing lane takes the next anchor, and exhausted lanes
are swap-removed. One dispatch (ordinary visit or jump) per active lane per tick;
lane-index order resolves publication availability within a tick. This abstracts
Open's startup/tag checks and variable-duration spill code; it preserves anchor
selection, lane refill and the per-worker cache-sharing domain.

Compare ordinary traversal, segment-local certificates, and a shared block table.
A jump must remain in its destination segment and its complete source must have
been ordinarily walked. Audit every skipped rank, successor landing and copied
byte. Sources reset after every jump and at segment boundaries. Publication and
probe counts, dispatches, copied bytes and deferred job counts stay separate.

Pack edges as actual `uint32_t` storage and obtain the 64-byte line from its
allocated address. Record allocation alignment; test all 16 possible aligned
u32 offsets separately if alignment changes a conclusion. Count pair boundary
crossings explicitly. Exact distinct-line reuse is the LRU stack distance (other
distinct edge lines touched since last demand), with unseen separate and >=4096
as an edge-only fully-associative 256-KiB threshold. Four cursor demands share
one stack; a future separate-core variant would require separate stacks.

Report all baseline visits and the baseline visits selected by each skip policy,
split into same/cross-segment donor, alongside the counterfactual distance at
jump issue in the modified trace. Omitted visits do not warm the modified stack.
These answer different questions: baseline classification asks which original
misses were selected; dispatch classification asks what is resident at issue.
No one start distance is assigned to a whole jump.

Decision: report whether cross-segment publication increases the number and
fraction of baseline cold/far visits selected, and whether edge-only miss count
falls. No percentage is a hardware latency conclusion. Keep boundary/cold/far
splits and all cost ledgers even if negative. Finite budget: one implementation,
small exhaustive/generated correctness tests, 233 pinned Wikidata blocks, up to
three diagnostic repairs or alignment/scheduling sensitivity runs; <=2 core-hours.
Production code, i9 queue and T113 remain out of scope. A useful result is a
reproducible census plus explicit physical-measurement handoff.

## Diagnostic amendment after the primary census

Master `c8acabb572` added a serial-text-order 1024-set/4-way LRU model while this
investigation was running. Keep the original fully-associative/distinct-line
results frozen at `5241a2e559`; add the same 1024x4 edge-only model beside them on
the same lockstep trace, with line number modulo 1024 as the set index. This is a
mapping assumption, not recovered physical page addresses. The question is
whether associativity changes the qualitative local/shared difference, not
whether either model predicts elapsed time. Run aligned and offset-60 layouts.
No further parameter fitting or hardware work is admitted by this amendment.

## Result: cross-segment publication changes the selected miss population

All 233 pinned blocks pass. They contain **209,697,662 encoded bytes** and
**26,567,581 retained ranks**. Full encoded output after deferred copies agrees
with the reference text in both forward and reverse job order. This is before
RLE1 expansion (the benchmark's decoded byte count is 209,700,196).

| Four-lane, 16-rank-anchor policy | Ordinary visits | Skipped visits | Jobs | Copied bytes | Fully associative misses | 1024x4 misses |
|---|---:|---:|---:|---:|---:|---:|
| Baseline | 26,567,581 | 0 | 0 | 0 | 7,762,668 | 7,931,944 |
| Segment-local publication | 23,662,787 | 2,904,794 | 205,059 | 27,997,959 | 7,533,834 | 7,680,910 |
| Shared block publication | 22,598,125 | 3,969,456 | 355,533 | 40,462,849 | 7,176,973 | 7,324,318 |

Shared publication removes **14.941% of visits**, **7.545% of fully-associative
edge misses**, and **7.660% of four-way edge misses**. Local publication removes
10.934% of visits and 2.948% / 3.165% of modelled misses. The new local policy's
anchors and interleave differ from the old serial-text-order 0.8% model; this is
not a reproduction or correction of its stated configuration.

This answers T115's availability question for completed-source certificates:
162,062 cross-segment jobs arrive in time and skip 1,339,892 visits. Shared
publication changes the schedule: its 193,471 same-segment jobs skip 2,629,564
visits, fewer than the local policy. Do not add the cross jobs to an unchanged
local result.

### Which visits were selected?

Here cold and far mean baseline unseen or at least 4096 *distinct other edge
lines* since the previous touch. Near means the complementary baseline class.
The all-visit split uses the segment of rank x-1 as potential donor for x;
rank zero has no left neighbour and is excluded from these two denominator rows
(233 visits in all). Selected rows use the actual published donor's segment.

| Baseline population | Visits | Cold | Far | Cold+far share |
|---|---:|---:|---:|---:|
| All, neighbour in same segment | 9,982,993 | 385,546 | 1,563,462 | 19.52% |
| All, neighbour in another segment | 16,584,355 | 1,275,020 | 4,538,575 | 35.05% |
| Selected by local policy | 2,904,794 | 14,630 | 224,153 | 8.22% |
| Selected by shared policy, same segment | 2,629,564 | 14,401 | 171,403 | 7.07% |
| Selected by shared policy, cross segment | 1,339,892 | 1,524 | 417,412 | 31.27% |

Thus the cross-segment visits selected are substantially more miss-prone than
the selected same-segment visits in this model. Both selected classes remain
less miss-prone than their corresponding all-visit class. The shared policy
selects 604,740 baseline cold/far visits (2.276% of all visits), but saves only
585,695 misses: **19,045 additional misses occur among retained visits**. For
local publication the corresponding difference is 9,949. Deleting cache refreshes
can change later misses; the selected-miss count is not the net saving.

At jump issue in the modified trace, without pretending omitted reads warm the
cache, shared-policy skipped visits include 196,398 same-segment and 485,627
cross-segment cold/far queries. These are 7.47% and 36.24% of the respective
skipped classes. They are counterfactual dispatch snapshots, not a second miss
count. Every rank is queried separately; an entire jump never inherits its
first source's distance.

### Packed lines, boundary pairs and alignment

The census stores forward edges in actual contiguous `uint32_t` storage and
computes each line with `(uintptr_t(&edges[x]) / 64)`. The primary arena is
aligned to 64 bytes; the sensitivity arena starts 60 bytes into a line. This is
the actual packed layout of the census's oracle graph, not a capture of a
production allocation or its physical page mapping. Full addresses are
process-specific and are not used as durable identities.

In the aligned baseline, 623,728 same-segment and 1,036,618 cross-segment adjacent
pairs straddle a line (6.25% overall). Shared skips include 164,656 same-segment
and 83,926 cross-segment boundary pairs. Neighbouring ranks therefore do not
always share a line. All 1,660,579 baseline lines are eventually demanded in all
three policies: the policies do not eliminate this model's compulsory misses.

At offset 60, fully-associative misses are 7,763,191 / 7,533,586 / 7,177,465 for
baseline/local/shared, respectively. The shared saving remains 7.545%. The
qualitative conclusion does not change, so the frozen conditional full alignment
sweep was not triggered. This is a two-layout sensitivity check, not proof of
alignment independence.

### Cost ledger and physical handoff

The shared policy performs 670,276 publications, 22,953,658 table probes (one per
dispatch), 355,533 job records and 40,462,849 bytes of deferred copying (19.296%
of encoded bytes). The local policy performs 754,188 publications, 23,867,846
probes and 27,997,959 copied bytes. Broad candidate hits are 14,356,338 in both;
the implementation deliberately counts the actual unconditional lookup as well
as this mask. It does **not** implement or price the proposed narrower Q mask.
After charging one dispatch per jump, shared logical visit credit is 13.603%,
local 10.162%. These are operation counts, not interchangeable time units.

The graph, word-equivalence flags and source coordinates are supplied by an
oracle. Graph/flag acquisition, publication metadata traffic, flag/membership
checks, dictionary loads, tags, slab flushes, copy fix-up, output permutation,
RLE1 and CRC are not paid in either cache model. The schedule assigns one unit
per dispatch and ignores variable instruction/spill costs. The startup and
refill **order** follows Open; startup/tag-load timing is abstracted. These
omissions preclude a production speedup verdict or direct comparison to the
27 October wall-time result.

All four lanes share a worker's physical core in the model. Work on another
physical core never warms this private L2. SMT sharing, migration, other data
streams and LLC/DRAM contention would need explicit treatment in a physical
experiment; an undifferentiated global worker touch history would be wrong.

**Disposition:** T115 has a reproducible positive *model opportunity* for
cross-segment completed-source publication. The 0.8% serial/local result does
not settle this configuration. T113 remains parked: any follow-up must measure
matched i9 visit cost and charge flag acquisition/probes, publication, job
logging and fix-up separately, then compare the fully paid path. No production
files or workstation queue entries were changed.

## Reproduction and checks

See `reproduce.sh WINDOWS_DIR OUTPUT_DIR`; windows must match `bench/wikidata.json`.
`data/provenance.json` pins original windows, compiler and code versions. CSVs
retain one row per block and policy; `summarise.py` pools integers. Primary
fully-associative evidence is `data/aligned.csv` and `data/offset60.csv` at
`5241a2e559`. Four-way columns were added prospectively at `b312b63a0c`;
`data/fourway-*.csv` retain the identical primary counters plus those columns.

`check.cpp` verifies 100,000 reuse queries against a literal MRU list and 100,000
four-way queries against an independent four-entry list. It then exhausts binary
columns through length 13, every primary, limits 1/4/16, anchor counts 1/2/4/16,
and alignments 0/60. Nonprimitive cycles are explicitly excluded, as in this
census contract. **778,560 primitive policy cases and 96,856 deferred jobs** pass
rank, byte, segment-boundary and landing audits. The full corpus additionally
checks every copied byte and both fix-up orders. Compilation passes
`-Wall -Wextra -Werror`; no production unsafe code is introduced.

## Final diagnostic amendment: source-control ordering (before its run)

Independent review `5a7c20e08291c841c4d0517cf387470d652d804c`
(`research/synthesis/open-edge-trace-review`, PR #3002) proves the logical tick
model can differ from shipped startup/refill emission order. Its interpreter
matches 128 instrumented shipped-loop fixtures. Add one final, aligned diagnostic
using that event contract: tag-set/clear touches; immediate anchor emission and
successor probe in `start`; all-K reads before a tag abort; boundary `hit` probes;
refill and swap-remove; and the final short-budget tag check.

For the hypothetical skip extension, before a non-aborted batch issue a serial
metadata prepass closes existing source observations and selects already-ready
jumps, in lane order. Only then issue every non-skipped lane's edge load, followed
by word completion. A publication during word completion cannot undo a load.
A jump consumes one dispatch slot and does not issue its landing until the next
batch. Anchor entries have no eligible right-neighbour certificate under this
policy. Total logical steps include skipped steps. This prepass is a specified
candidate extension, not code already present in Open; its physical cost remains
unpriced. Baseline no-skip control follows the reviewed source interpreter.

Keep old models and verdicts. Compare full source-level edge references including
control/tag touches, and separate their misses from emitted-visit misses. A
changed opportunity is reported, never silently substituted. This is the final
schedule diagnostic within the original bounded budget; no hardware admission.


## Final source-control result (preferred diagnostic)

The no-skip simulator's complete read/emission event sequence matches the
independent reviewed interpreter in **128/128 fixtures**: 83,964 reads including
tag mutations and 64,544 emissions. This reuses the independently instrumented
source contract at `5a7c20e08291c841c4d0517cf387470d652d804c`; it does not claim
that source-level loads equal optimized machine loads. Run `trace_check.py`
after fetching that branch/pin to repeat the comparison.

| Source-control policy, aligned storage | Visits | Skips | Jobs | Control/tag references | Total FA misses | Total 1024x4 misses |
|---|---:|---:|---:|---:|---:|---:|
| Baseline | 26,567,581 | 0 | 0 | 38,196 | 7,765,676 | 7,935,242 |
| Local | 23,662,787 | 2,904,794 | 205,059 | 38,212 | 7,536,972 | 7,684,313 |
| Shared | 22,598,091 | 3,969,490 | 355,532 | 38,212 | 7,180,411 | 7,327,729 |

Shared saves **7.537% / 7.656%** of total model misses; local saves
**2.945% / 3.162%**. Of those totals, control/tag misses are respectively
10,634 / 10,984 / 11,001 (FA) and 10,786 / 11,143 / 11,040 (four-way).
The qualitative opportunity survives. Local skip counts are unchanged; shared
skips 34 more visits and issues one fewer job than the logical tick schedule.

The shared policy has 193,472 same-segment jobs and 162,060 cross-segment jobs.
Its selected baseline cold/far visits are 185,737 of 2,629,579 same-segment
(7.063%) and 418,622 of 1,339,911 cross-segment (31.243%). The corresponding
all-visit classes are 19.508% and 35.018%. At issue the counterfactual cold/far
queries are 196,344 same-segment and 485,458 cross-segment. All CSVs preserve
cold separately from far and provide the full distance buckets.

The 604,359 selected baseline emitting misses yield 585,265 fewer **total** FA
misses. The 19,094 difference now includes retained emission and control-reference
externalities, since the candidate adds 16 control references over all blocks.
It is not attributed solely to retained emissions. Actual edge loads already
issued before a publication are never counted as avoided.

The final shared operation ledger is 670,277 publications, 22,953,623 probes,
355,532 jobs, and 40,462,869 copied encoded bytes. The model's metadata prepass
is an explicit hypothetical extension; startup/refill source-order fidelity
alone does not pay for it, other memory streams, or repair. The copy source
contains only ordinary writes and every source byte is available before issue.
T113 remains parked and the full-cost physical handoff above is unchanged.

`data/source-control-aligned.csv` and its summary retain all 233 block results.
Code was pushed at `b7864ec83f` before that run. A further 778,560 primitive
source-control cases and 97,000 jobs pass in `data/check-source-control.txt`;
the 778,560 original logical cases still pass. Both repair orders remain exact
on every real block. The original two-layout result and diagnostic evidence
remain separately pinned, rather than being relabelled as source-faithful.
