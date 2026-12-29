# A one-sided reservation needs its first free byte

**STOP before implementation.** With the stock hot path and no tape
growth at any prefix, a fresh reservation needs credit. In 148 of 213
held BM8 eliminations even the first tail append never occurs.
The [frozen screen](PLAN.md) already rules out the family before
estimating cycles. No alternative decoder, physical run or release change.

The question is narrower than [#3982](https://github.com/lmmx/mibz2/pull/3982).
Its 12.71% free and 2.79% paid observations are on different October
windows. Neither is a constant of BM8. These are fresh blocks from the
December 14 Wikidata dump. Both splits use the same shipped decoder at
b48edda38, default features and AVX2, with an observation at BM8 entry.
No extrapolation to the i9 or to whole decode.

| Quantity | Selection | Held |
|---|---:|---:|
| Complete blocks | 256 | 256 |
| BM8 eliminations | 194 | 213 |
| Stock nonempty joins | 1,499,617 | 1,699,041 |
| Stock payload vector-store bytes B | 104,003,296 | 115,799,264 |
| #3982 free donor statistic / B | 7.78332% | 6.40880% |
| Tail-only, fixed by selection, D / B | 0.03000% | 0.01025% |
| Best possible D / B with free per-block choice | 0.21049% | 0.05157% |
| Best possible S / B with free per-block choice | 0.03183% | 0.01493% |
| Best possible A with free per-block choice including abstention | 0 | 0 |

The free statistic chooses the fully consumed long operand, or the longer
one in a tie of widths. It is a comparison, not a theorem for tickets,
which can safely extend an aliased operand. The separate maxima include
all 24 unilateral policies, tail-only and abstention. Each block starts
empty, so for any fixed policy the sum of its scores is bounded by the
sum of per-block maxima. Equality is attainable for that metric with
clairvoyant block choices. Different metrics may need different choices.
The gross D ceiling alone misses the frozen 6% S threshold since S <= D.

## Counting every attempt

[Selection](select.txt) and [held](held.txt) contain all aggregate
rows followed by individual fixed-rule counts and maxima. Side codes
0, 1, 2, 3 denote right, left, continue, reverse. Rule n0 is tail-only.
The [selection](select.log) and [held](held.log) logs pin complete raw
CSV and trace digests. The winner was pushed at 97aec2d1a before held.

For example the largest held gross D among fixed reservation rules was
39,968 B (N=128, T=96, continue). This is a diagnostic, not reselection.
There were 77 tail appends, 81,401 probes, 33,189 purchases refused for
lack of credit and 759 issued. Of these 135 hit, 73 were displaced and
551 expired. Every issue is accounted for exactly once. The unused space
was 32 × 759 − 2,013 = 22,275 B. The tape saved 36,038 − 22,275 =
13,763 B. The two 128-entry tables cost 1,024 B peak plus a credit
counter separate from tape. Clear and update stores were 221,688 B
and probes read 325,604 B. S = −529,599. Even skipping table traffic
and treating every decision as free cannot close the gross gap.

For any prefix let L be stock allocation including the 256 atoms and
four-byte escape prefixes. Let J count issues, H be the sum of donated
logical lengths on tails and hits, and U the incoming lengths on ticket
hits. The cursor is L − H − U + 32J. A fresh issue spends 32 already
saved bytes, a tail saves the left length, a ticket hit saves both
lengths, and ordinary joins change neither difference. Thus credit =
H + U − 32J stays nonnegative at every step. Unused ticket capacity
32J − U includes partial use. Descriptor stores and link updates stay
one for one with stock. Existing arena bounds remain 524,288 bytes or
the smaller borrowed limit, with the same 32-byte guard. Two sides have
N four-byte slots each. Counters in the tracer are offline only.

BM8 issues a final overlapping 32-byte store even for an exact long
multiple of 32. A tail keeps the stock incoming copy, a ticket stores
one vector into its reservation. Each removes precisely V(donor) payload
store bytes. The score and decision ledger are defined in PLAN.md.
A charges cold predicates, ticket operations, clear and credit changes.
It is an optimistic abstract count, not an instruction or timing bound.
It omits e.g. address arithmetic, final shadow check, register pressure
and shifts to right-align a short prepend. The byte penalty S mixes
unused capacity and traffic intentionally. Neither the STOP nor the
gross upper bound depends on how those costs translate into cycles.

## Trace validity and alias argument

The safe observer clones the initial arena and records each non-self
join of the reference loop in forward order. The shipped BM8 call runs
on the original state. For every trace the observer checks equal steps,
remaining width, cursor and failure status. For success it traverses both
live lists comparing node order, width, descriptor, decoded length and
every word byte. All 512 decoded blocks matched bzip2 and all traced
eliminations succeeded. A trace record is six little-endian u32 fields.
The header holds event count, limit, final cursor, failure, steps and
twice the live count. Events hold offset and length for x, then y,
then the two widths. Identity joins consume no storage. Stock offsets
of nonempty fresh words are unique, so they identify logical results
even through identity aliases.

Inductively, two ordinary operands spell x then y. A tail append writes
only past the old cursor. A ticket names one fresh allocation by the
full ordinary descriptor and the side table. A hash collision can lose
the permission but cannot forge it. Only a fresh allocation issues a
ticket. Its reserved range is disjoint from all live ranges. Appending
at a tail can coexist with a left ticket because their writes are on
opposite sides. A right ticket prevents that allocation ending at the
tail. A ticket hit invalidates the sole permission, writes only inside
its reservation and leaves the original range untouched. New descriptors
cover x then y, including when a narrower view is still live or both
inputs alias. No other allocation can reuse that descriptor's start
and length. One can load the small operand before storing, right-aligning
for prepend within the reserved vector. This needs no read before the
source. Hot overstores end in unused space. No normalization or deferred
expansion is needed. Sealing, long-word comparison, metadata including
RLE1, spelling and error checks see unchanged logical input.

All 19 offset and 13 length bits remain available. Escapes allocate as
stock. At each cold entry the shadow cursor equals actual plus credit.
A hot run can cross the stock limit earlier than the physical limit.
The next cold entry or induction exit must discard such an attempt
before sealing and take stock fallback. Monotone stock growth makes
that test sufficient for the fallback decision. The physical bound
still applies to every put. This does not promise the identical failure
step if a hot run crosses the shadow limit. There were no such failures
in these data. Synthetic refusals exercise the offline stop accounting.
These are representation arguments and trace checks, not execution of
a modified decoder or malformed-input certification for a future kernel.

## Additional structural ceiling after STOP

[ceiling.py](ceiling.py) independently checks stock offsets, B and the
free statistic. Before the first cold long-left append at the tail,
offsets must equal stock. No prepaid room exists and the hot schedule
cannot issue a reservation. From that first eligible join onward, grant
the entire larger operand at **every** cold join, disregarding side,
alias, capacity, ownership and all charges. This relaxes the family to
arbitrary predictors and reservation sizes with the same first-credit
rule and at most one donated operand per cold join.

| Split | Unseeded | Cold joins at or after first chance | Generous D ceiling |
|---|---:|---:|---:|
| Selection | 86/194 | 41,905/100,285 | 4,571,584 B (4.39561%) |
| Held | 148/213 | 18,042/100,610 | 1,780,096 B (1.53723%) |

This explains the failure without relying on a particular table hash.
It does not rule out other sources of initial credit, reclaiming dead
storage, or a weaker constraint on final rather than prefix tape size.

## Reproduction

From the repo root on x86-64 AVX2 with Rust 1.99.1, Python 3 and bzip2,
use the following commands. The scripts archive the pinned source under
target and check three data chunks against bench/wikidata-distinct.json.
The cutter reports the expected partial block at the end of the 96 MiB
prefix. Both outputs are complete streams with recomputed combined CRCs.

```bash
set -euo pipefail
p=research/composition-probes/open-one-side
w=target/open-one-side
bash "$p/build.sh"
for split in select held; do
    bash "$p/run.sh" "$split" 2>&1 | tee "$w/$split.log"
    diff "$p/$split.txt" "$w/$split.txt"
    diff "$p/$split.log" "$w/$split.log"
done
diff "$p/winner" "$w/winner"
python3 "$p/test_bound.py" "$w"
python3 "$p/ceiling.py" "$w"/{select,held}.trace
```
