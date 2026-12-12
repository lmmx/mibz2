# The first destination implements concatenation

12 December. [Aim](PLAN.md) · [Decoder](book.rs) · [Archive builder](adapt.py)

Consider an acyclic expression graph with empty value 0, terminals
1–256, binary products, and a root list. Eliminate multiplication by
0, where the operation is concatenation and 0 denotes the empty word.
A root list here is ordered by a marked circuit but the same operation
is valid on any stream of uses. There is no prior labelling by length,
lexicographic rank or interval.

A declaration z=xy initially holds its two child names. Entering a
cold z at output cursor i makes a pending instruction close(z,i),
executes x, then y. Closing at j replaces the whole declaration by
(i,j−i). A hot z only copies its earlier interval. The invariant is
that every closed cell represents a completed interval, the allocated
prefix is the final spelling of the visited leaves, and every active
cell represents a distinct pending ancestor. A child has a lower id.
There is no recursive call to an active cell, even in a square. Hence
an occurrence contains the first copy of everything cold below it and
reuses already closed subintervals exactly. This proves both spelling
and absence of any forward reference. Handles have no other
consumers. Once closed, they never need to recover their operands.

**Conservation.** Let D be the number of reachable binary declarations,
R the number of uses in the root list, L the number of individual leaf
writes and H the number of calls to already completed products. The
execution forest satisfies L+H=D+R. More strongly, in any visiting
order that finishes children before closing the parent, each terminal
edge of a reachable declaration makes one leaf write, each use of
a terminal root makes one, and each reachable product of positive
incoming multiplicity d in the graph including the root list causes
exactly d−1 back-copies of its *full* length. These costs are independent
of the emitting permutation. The order determines addresses and
reuse distances. A global best occurrence is unnecessary. A record
extension argument for arbitrary *nested slices* goes further on
that axis [in the independent inverse-design result](https://github.com/lmmx/mibz2/blob/7ddb55b0f/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1017-inverse-records.md).

## In the actual constructor

Substitute this algebra in the archived endpoint induction. Geometry
still establishes every ordered contact. The old product was a
concatenated 15-byte immediate or a long rule with length. At the end
it built a dictionary by hashing, copying and comparing. Here the only
product is a single u32 with two u16 names. The identity and power
operations have their ordinary meanings. The final order is yet to
be acquired. Each nonempty excursion with its terminal becomes **one
additional root product per band**, with no test of equality to a
different band. A singleton takes its byte directly. A consequence of
separating the raw product from its use is that an oversized ID can
be refused after elimination. Induction itself sees the full u32 id
and never reads this compressed child pair. The packed id is used
only under the final size guard.

The implementation converts the declarations to mutable 8-byte
cells before wiring overwrites the raw arena. This is extra movement.
The two forms respectively have high 32 bits zero or a positive
length. Length zero cannot occur at a nonempty product here. The
root table uses corresponding cells. No retained spelling or original
substitution dictionary is required. In the short experiment keep
a separate fixed-size 16-byte copy too, but only for a short root
upon its first execution. Speculative bytes past its true length
do not become part of the answer. A later read of a closed product
is inside the committed prefix. Each subsequent output interval
begins at or after that prefix. The final truncation and comparison
use only committed bytes.

The rest is the ordinary queued construction with forward links,
[segmented order](../replication/README.md), ordinary in-place RLE1,
CRC, lending and ordered fold. The baseline never reuses the bytes
of the edited result to implement a pre-edit call. All encoded
requests finish before the RLE1 mutation begins. The equality of
encoded total to n is tested **after** visiting the full m-permutation.
Induction partitions a subset of the n rows into disjoint returns.
No permutation of those returns can exceed n. A proper hidden
component would have positive omitted length, so cannot pass.
Failure of the cap, width, product count, sentinel, cycle or length
checks takes the existing Segmented fallback on preserved runs.
Repetitions on shorter cycles belong to that fallback. In particular
the experimental route makes no assertion of primitivity on input.
It has no use for the original excursion height diagnostics. This
is a research archive, only for the enabled build and pool driver.

## Charges before timing

[Instrumented borrow run](charges.csv) from compressed bytes, checked
against libbzip2. All 233 large blocks took this implementation once.
It accepted none of the remaining 198. Full pipeline timings include
those too. The following counts are for the large blocks only, x1.

| Quantity | Sum |
|---|---:|
| Internal products | 1,647,746 |
| Internal products evaluated | 1,647,746 |
| Nonliteral band products | 368,867 |
| Requests | 26,567,581 |
| Literal requests | 21,672,913 |
| Other fresh leaf writes | 1,594,599 |
| Reused internal products | 790,881 |
| Reused root products | 4,525,801 |
| Of these, length at most 16 | 2,924,534 |
| Copied bytes including internal copies | 186,430,150 |
| Total encoded bytes | 209,697,662 |

This realizes the forest identity with D=2,016,613, R=26,567,581,
L=23,267,512 and H=5,316,682. **No internal product was avoided.**
The largest observed depth in stack slots was 48, and the largest
root length 8,693. In this run maximum observed capacities at a
worker were 133,648 bytes of declarations, 32,768 bytes of roots and
512 bytes of stack. The segmented tour reached 1,867,776 bytes
capacity in a worker, excluding its headers. These are separate
maxima, allocation-dependent, and additional to ordinary storage.
