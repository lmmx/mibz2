# The stop that chooses a donor also places the old word

[Question](STATE.md) · [Routing](../stops/README.md) · [Owner calculation](transfer.hpp) · [Placement](place.hpp) · [Reader trial](../valuation/README.md)

12 December. Start with an ordered network of stable packets, labels
in forward spelling, with its step order in LF orientation. One
[conditional contraction](https://github.com/lmmx/mibz2/tree/512c983fa5a2c20ee16e297272d7db05b3b4f81a/research/inverse-floor)
makes a new word per pair of error packet and next stop. Without
reading these words, one can arrange to place **each old word once
across all the new spellings**. Each new word needs at most one
other slice, from a better candidate. Even that slice can be replaced
by a group of values. The location of the slice follows from the same
two depths that give the new word its length. These depths can be
measured on the final bytes. Empty words are allowed.

This is a joint contraction, direct-placement and sparse-edit
algorithm. It also exposes a large gap between eliminating references
on paper and eliminating actual work. On the direct route from a
letter graph, four rounds handle 24.85M old and new packet names over
one copy. Constructing the program is still **several seconds** on
this VM.

## The meeting that matters

After the temporary lift a vertex v represents **one old packet**.
All incoming occurrences have the same old word F(v) of length f(v).
Only the error packet at the start of a trajectory need be named.
Its first old word is F(v), where v is that error's target. Then take
the defaults up the tree until the next stop z. The path includes
F(z). Define D(root)=0 and D(v)=D(parent)+f(parent). In LF order the
request visits v, parent, ..., z. The output word q contains the same
labels in **reverse order**, each label in forward spelling. Thus

    length(q) = f(v) + D(v) − D(z).

For any visited u the start of F(u) in q is D(u)−D(z). For every q
choose one site for its spelling, provisionally named by q. Traverse
the same forest in postorder. At u consider all words beginning their
LF path at u and the winners passed up by the children. Choose the one
whose stop is nearest the root, breaking ties by a fixed total order
of IDs. For stops of candidates at u this is exactly greatest
postorder number, even if a long suffix is empty in bytes.

**Claim.** At every u this gives the best of **all** words containing
its occurrence, and places F(u) exactly once. If u has a default,
the winner takes it. Indeed the default has positive traffic. Some
word must use it, and hence reaches a strict ancestor. That beats all
words stopping here. A word losing earlier on a branch cannot be best
at u, since the one beating it travels at least as far and is preferred
everywhere they meet. This proves the claim by induction, including
existence at every leaf. Importantly these winners range over **all**
incoming realizations of the old packet, even when the conditional
lift made several copies of its label.

Each q privately owns an initial part in LF order. At its first loss
at u the rest is a prefix of its **forward** spelling of length

    b = f(u) + D(u) − D(z_q).

Copy that prefix from winner w, starting at D(z_q)−D(z_w) in w.
That interval ends exactly at the end of F(u) in w. Both offsets
are already known, without reading any interior letters. q can lose
only once. A never-losing q must be a root winner and conversely.
So for Q new packets and C roots there are **exactly Q−C losses**,
some of zero cost. The private suffixes partition all old words
once. A losing prefix cites a strictly better candidate. The
winner it cites may need its own prefix, but only at a later loss
in the climb. Executing losses in reverse order of detection works.
The checker batches all immediate losses first and then the losses
of child winners at their parents in child postorder. A winner at a
parent cannot lose before that parent's own return.

Only top-level slots are individually linked. Start at the projected
mark and follow one full orbit, assigning addresses from the end of
output to the beginning. Each repeated top label can use its first
site. Carry the rotation as a circular displacement equal to the
negative accumulated shift of the mark. Descend through private
placements. Write the base labels into their final slots. Execute
the deferred copies from low level to high, with top-level repeats
last. No source ever relies on a forthcoming write. All semantic
writes have disjoint destinations. Whole copies are in forward byte
order. Splitting at the physical seam suffices.

## When spelling does not repeat

For each lift vertex u keep the first W bytes in LF traversal,
represented as the right-aligned tail of the actual forward
spelling to the root, with an arbitrary extension if short. One
register for F(u) and one from its parent suffice. If f(u)≥W use
the last W bytes of F(u). Otherwise shift in the last W−f(u) bytes
from the parent before F(u). For **any** q starting here, the last
min(W,length(q)) bytes are in that register. There is just one
calculation for all possible stops. No equality between different
words is tested. This is closely related to the register mechanism
in the [two-stack endpoints construction](https://github.com/lmmx/mibz2/blob/6355e3bfe/research/foundations/endpoints/README.md).
Here one register per vertex suffices, and all displacement and
dependency decisions follow from one winner.

Dispense with locations for all words of length ≤W. A longer old
word must have a longer private parent. Any loss of more than W bytes
must cite a longer donor. Thus none of the remaining links needs the
missing short addresses. Across each longer word group consecutive
private short labels up to W bytes at a time in LF order. A final
short loss can be part of that group. Its whole byte value, with
the labels in the right order, is a suffix of the register at the
group's **first** vertex. Postorder presents these constituents in
the required order. This issues one literal instead of the individual
placements. Longer private children still get one address each.
Each long loss reserves more than W output bytes. At the top, short
slots receive literal values. A base label longer than W is a direct
literal placement. At W=0 only empty locations disappear.

The implementation computes the register recurrence independently
in reverse postorder. The literal groups need not be adjacent in
the global list of commands. Their addresses still follow from the
winning label. Consecutive writes can be merged by flipping endpoints
in a bitvector, as in the [reader experiment](../valuation/PLAN.md).
The value count alone overstates the saving. At W=16 on the raw
graph we form 397.64 MB of logical register values over the levels,
including the updated per-packet registers. These are valuable only
if one can avoid materializing most of them or arrange for the
machine to evaluate them economically.

## Initial data and edits

[Compiler](base.hpp). Use the marked L runs from the pinned coded
fixtures. Optionally acquire the other investigator's left-special
graph at order 8 or 32 first. Fall back to the order-zero graph on
lost active mass, 175 and 197 of 431 blocks respectively, all small.
The base graph gets one literal spelling per packet. Run the
[diagonal](../diagonal/DIAGONAL.md) calculation on the original
input. Move each accepted count row forward by LF through the
recorded spectrum bridges in exactly the same way as the primary.
If a row moved d steps to its next retained position, its byte
is at offset d in the **forward** spelling of the incoming occurrence
there. The same coordinate is independently used for the [sparse
alarm method](https://github.com/lmmx/mibz2/blob/44b1a4afc/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1235-inverse-alarms.md).
Here counts are already resolved. Split the base packet at touched
occurrences and rewrite only those labels. Adjust the primary's
delay by edits at lower offsets ending at its same position.
After this point *all* active lengths, placements and the primary
shift are in final bytes. No post-walk RLE1 scan is required. This
reference uses linear searches in the bridge lists. The field
`probes` charges the actual interval tests. Neither edited bytes nor
addresses come from the answer.

## Checks and prices

[Driver](trial.cpp) · [Full results](measurements.csv) · [Aggregate](totals.txt).
From here run `bash replay.sh DIR DATA` with a fresh absolute
directory and the [fixture root](../diagonal/replay.sh), g++ 14.2.
The only adaptation to the insertion code exposes its postorder.
The code constructs all intermediate lifts and compressed graphs.
The final graph alone receives individual links. No supplied route
or dictionary. The supplied objects in the next experiment are
serialized results from this computation.

[Generated trials](tiny.log) include all binary columns through 10,
ternary through 7, all marks, manufactured long equalities and every
count value. For complete parses compare with dense inversion and
scalar RLE1 or check refusal on short orbits. 144,756 single-cycle
successes, 407,220 short-cycle refusals. Cases with an unfinished
token are excluded before construction. The test is for the full-lap
route. A general decoder still owes ordinary repetition, truncation
and fallback. [Real data](pinned.log) give all 431 blocks at all 12
settings. Each execution checks every byte against the reference
with its block CRC verified, and independently records readiness of
every source byte, absence of double writes and eventual coverage.

One copy. Action counts here precede normalization. The first two
columns choose the initial depth and register width. The literal MB
are actual requests, omitting table sizes. Times in ms are sums
of single calls on one VM thread, fixed order, **diagnostics**.
Initial acquisition includes the diagonal and optional spectrum,
reused in the four W comparisons. Route includes the four lifts
and stop programs or until fixed mass. Owner includes initial
Net copy, registers and grouping. Placement includes ordering and
writing an address-resolved list of commands and byte values.
Execution includes allocating and filling one answer. No entropy,
MTF, delivery, timed CRC or deallocation of completed programs here.

| k | W | Top visits | Copies | Literal writes | Literal MB | Initial | Route | Owner | Place | Execute |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 0 | 3,392,332 | 14,843,184 | 24,442 | .029 | 389 | 4,227 | 900 | 140 | 147 |
| 0 | 16 | 3,392,332 | 1,973,748 | 3,399,564 | 24.30 | 389 | 3,855 | 1,323 | 124 | 69 |
| 0 | 32 | 3,392,332 | 1,444,608 | 3,131,712 | 36.43 | 389 | 3,801 | 1,299 | 123 | 74 |
| 8 | 16 | 83,883 | 1,403,715 | 2,487,032 | 32.13 | 7,560 | 772 | 353 | 48 | 47 |
| 32 | 16 | 10,812 | 910,576 | 1,733,771 | 57.11 | 10,275 | 466 | 192 | 36 | 40 |

Thus the ownership identity and registers do eliminate lower-layer
placement work. At W=16 from the raw graph, only 497,740 individual
long child placements survive. That is 4.33% of the W=0 count.
But issuing all the antecedent records loses by a large margin.
The initial graph can make this worse even when it greatly reduces
the final order. The next research question is which actions can
be grouped by the actual input encoding, before making a full set
of conditioning decisions.
