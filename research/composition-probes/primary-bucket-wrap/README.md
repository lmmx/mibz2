# One backward wrap in the primary bucket

## Frozen comparison

Use the single-cycle ternary marked-column contract and increasing-width
de Bruijn lifts at a3b51994401a. The control pays for every one-step
run lookup, starts at the primary and has the original forward offers.
The challenger receives exactly one additional eligible address on the
first paid reply, the final rank of the primary's own first-column bucket.
Looking it up still costs one call. No other bucket is granted.

Compare the exact worst-case number of paid calls to identify the marked
output on the promised lifts. Test whether the shortcut removes all but
two of the compulsory bridge calls and preserves precisely the subsequent
identification cost. Check all lifts at orders 3 and 4; try order 5 within
one minute of solver time. Also check the prior six-column length-12
single-start witness for a limit outside this family. Stop at a proof with
an executable check or a counterexample. This comparison prices records
and storage separately from physical decoder time.

## Exact saving on the bridge

One tail handle saves exactly $M-2$ paid lookups in the worst case on
every order $d\ge3$ de Bruijn lift family, where $M=2^d=2m$. The
ordinary reader takes $M+D$ calls and the one-wrap reader takes
$2+D$. Here $D$ is the minimum worst-case number of individual pair
orientations needed to identify the binary column of length $M$ within this
family. At order five the two exact depths are **45 and 15**, against the
two-cheapest budget of 32 on the same 2,048 primitive columns.

To see this, index the binary pairs by $j=0,\ldots,m-1$. Each contains
one a and one c. The a occurrence in pair $j$ and its complementary c
occurrence give the same binary partition when read. The prefix c record
and pair zero are public. Every b record is fixed. An unrestricted
record query therefore reads at most one orientation, and the c bucket
alone provides every variable orientation via rank $C_{start}+m+j$.
This accounts for all possible replies, including those on a strategy's
adaptive branches. A candidate identified at fixed primary determines its
marked output. Distinct candidates have distinct outputs by invertibility.

On the full promised family at $d\ge3$, there is always more than one
candidate. The first $M$ ordinary queries have identical replies and
the last one offers all of c. Thus the residual identification cost is
exactly $D$. In the challenger the primary calls the first b record
and additionally offers the last rank of b. That rank lies in the final
b record, whose reply offers **all of c**. Two invariant replies are
necessary before any variable pair can be read, since all second-call
choices are b records. Paying for the tail on the second call attains
that minimum and makes an optimal coordinate strategy legal. A tail
handle available before the primary call would instead give $1+D$.
A singleton promise, including the order-two lift, needs zero calls.

The general $m-d$ information floor for $D$ still applies. At order
four it gives four against an exact five. At order five it gives eleven
against an exact thirteen. The replay generates every de Bruijn cycle,
checks primitive lifts, verifies the coordinate address of every variable
pair, then tries every single-coordinate decision using memoized subset
feasibility. It checks both infeasibility at the preceding depth and
feasibility at the reported depth against the ordinary record oracle up
to order four. The order-five exact value uses the proved coordinate
reduction. All counts are worst-case record calls on the promised family.

## Using the offer without a family promise

A general ternary reader can take a bounded route whenever the first two
record replies expose the start of c and the first c reply exposes the
start of a. Enumerate c and a by their ordinary successors, label their
target intervals and fill the remainder with b. Eligibility is visible in
the transcript. A general implementation falls back to ordinary reachable
bucket enumeration if the required offers fail. On *every* lift these
checks succeed. The reference reconstructs every last-column byte in
$M+2$ calls this way. It needs no promise about the intervening b
records. The smaller $2+D$ depth uses the specified family promise.

In a singly linked dictionary built by per-symbol append, the constructor
already has the current tail to append the next record. If handles are
32-bit, retaining the primary symbol's final handle in the block costs
four persistent bytes and one final store. The primary symbol is known
from the completed histogram and marked rank. This assumes those tails
already exist during construction and an addressable representation can
consume the handle. If the maintained layout instead groups records by
letter and run ordinal, public run counts give the terminal index by a
prefix sum. An unindexed flat source-order tape with neither facility
would have to find the record, which can take a scan. These are conditional representation costs. The
shipped [OutQ16 layout](../../../src/open/outq.rs) provides a concrete
check on the assumption. Its tail names a *chunk of low-16-bit retained
ranks*, and its fill count and epoch cuts help interpret those ranks.
Its reader starts from per-byte chunk heads during
[forward wiring](../../../src/open.rs). A chunk ID alone supplies no
one-step run triple. Applying the four-byte figure there would require a
constructor and consumer for such records. Physical costs remain open. The paid [output-window and code-tape
timings](../../../docs/journal/2026-12-08-exchange/2026-12-10-2322-seat-b-window-writes.md)
include different construction and output work.

Reproduce from the repository root with
`python3 -B research/composition-probes/primary-bucket-wrap/check.py`.
See the [bridge construction](../../../docs/journal/2026-12-08-exchange/2026-12-11-0309-seat-c-unbounded-excess.md)
and the [two-extra-start theorem](../../../docs/journal/2026-12-08-exchange/2026-12-11-0155-seat-b-seed-threshold.md)
for the original access models.

## A limit outside the lift

The earlier length-12 six-column witness with counts (2,3,1) takes three
calls with the new wrap, meeting its budget. A subsequent search for a
contrasting non-singleton class found another length-12 six-column witness.
Here the first column is `aaaaaaaabbcc`, run counts are (4,2,2), and the
primary is rank zero, the start of the most expensive bucket. The six last
columns in `off_family()` require **five** calls in both models against a
budget of four. Exact transcript search on the listed columns verifies
the lower and upper decisions. Thus a single tail link can remove the
whole linear bridge penalty on the lifts while still missing the
two-cheapest budget on a different input class.
