# How much of a stable matching does a one-cycle certificate reveal?

12 December · [Before the test](PLAN.md) · [Beyond counts](PARITY.md)
· [Comparison](check.py) · [Pinned data](metrics.cpp)

The [new reduction to wavelet decoding](https://github.com/lmmx/mibz2/tree/e4f60f243/research/foundations/choices)
pairs an unknown permutation with a random control. It can ask
the inverter about columns that have more than one cycle. Could a
reduction to a **primitive** inverter choose the control using
information short of the matching? In [the token experiment](../couples/README.md)
the letter totals in each of a few regions specified the codes at
both ends, even before the occurrences had been matched.

**For hereditary counts, a control guaranteed to close all remaining
possibilities into one orbit already has enough information to
determine the matching.** The limitation is about the observation,
even with arbitrary computation. The ambiguity has an exact product
form, and the parity of the matching is particularly cheap to
compute outside this class. [A global bit](PARITY.md) changes what
a control can do.

## Two trees and a table

There are m ordered source slots and a target alphabet with known
multiplicities totalling m. Write one target letter at each source
slot. The resulting permutation P sends that slot to the next
unused position in its letter's bucket, in source order. The buckets
are in a fixed order. With unit multiplicities this includes all
permutations. Allow repeated letters, including a one-letter case.
Use any ordered full binary partition tree X of the positions and
one Y of the letters. Each node represents the interval of leaves
under it. The two leaf orders can be chosen in advance. Stability
uses X order. A fixed permutation of the target buckets enters the
choice of return map.

For two internal nodes u,v, a measurement is the 2×2 table of counts
in the children of u against those of v. Require the set D of
measured pairs to be **closed under taking ancestors in either
coordinate**. A query may depend on all the preceding counts.
Initial margins are given by source lengths and the histogram.
Each new table after its predecessors has known margins. It costs
one scalar, with precisely

    1 + min(row0,row1,col0,col1)

possible integral values before the query. Indeed the top-left
entry lies from max(0,row0−col1) through min(row0,col0).
A forced answer needs no observation. These are logical access
conditions. A packed implementation could observe many scalars
inside an instruction.

## The whole fibre

For each internal v of Y put a frontier in X. Start at the root
and descend to both children at u exactly when (u,v) belongs to D.
Stop otherwise. Each frontier member a has a known number of
occurrences belonging to each of the two children of v. At root a,
use the global histogram. Otherwise use the table at its parent
against v. The frontier at v is at least as fine as the one at
any descendant of v.

**Product theorem.** The source words consistent with the answers
are in bijection with the independent choices, for every v and
every member a of its frontier, of a binary word having those
two counts. In particular the size is the product of the binomial
coefficients. Empty factors contribute one.

Start with all source positions, in order, at the root of Y. At v
and within each a, distribute arriving positions stably according
to the chosen word. The numbers arriving are right by induction.
The parent used an equal or finer partition. The table at each
measured u,v is the sum over the corresponding frontier members.
At a Y leaf assign its letter to the arriving source positions.
This recovers the desired word. Conversely, record the sides taken
by the arriving positions in each a. This inverts the construction.
Any adaptive transcript gives the same sequence of questions for
all the resulting words. The proof also supplies feasibility of
the local table values above. One can cut a fixed-weight word
between prescribed marginal lengths in every allowed way.

An adjacent 01→10 in **one factor** exchanges two source positions
of different ultimate letters. They were adjacent among arrivals
in v within a, so each is assigned exactly the ordinal in the
opposite child formerly occupied by the other. All subsequent
stable slots on the two paths use their original decisions.
Every other source slot is unaffected. In particular the stable
target positions of the two exchanged items are exactly swapped,
even with repeated letters. These moves and their reversals connect
the entire fibre. It follows also that the absolute difference
between the numbers of even and odd permutations is the product
over factors with z zeros and k ones of

    0                                   if z and k are both odd
    choose(floor((z+k)/2), floor(z/2))  otherwise.

For a direct cancellation pair up the positions of each factor
starting at its left end. Switch the first unequal pair. Survivors
have equal pairs and possibly a forced final letter. Their inversion
numbers are all even. Each change by one adjacent exchange changes
the sign of P, so the parity of the sum of the factor inversions
gives the sign up to a fixed offset.

## Consequences and limits

Let C be **any** return bijection from the target slots to the
source slots, chosen from the transcript. Even a fixed network of
extra positions between the two lists has such a first return if
it is to lie on a single orbit. A transposition changes the number
of cycles of CP by one. If two different words survive then at
least one ambiguity factor allows such a change. No control based
on this transcript can guarantee a single cycle. Conversely once P
is determined a control exists by composing a cycle with P⁻¹.
This converse makes no statement about the cost of finding P or
writing a control in BWT coordinates. It also says nothing against
calling a suitable oracle on a column of *unknown* validity with
a safe method of checking and retrying. The arbitrary-column
reduction already has its own method to account for small cycles.

The ancestry requirement matters. On six slots group successive
pairs in both trees. Ask just the three diagonal 2×2 tables for
the pairs against themselves. Fix the right member of each pair
to its own target and forbid the left member from going to its own
pair. There are exactly two assignments, the two ways of cycling
the left members. Swap left and right in every pair on return.
Both assignments now give one full cycle. Cross counts suffice
without full ancestry. Larger examples can splice these disjoint
circuits by exchanging fixed return destinations between gadgets.

With m=2^b, balanced dyadic trees and the bit-reversal permutation,
there is a sharp scalar bill. At depths d,e with d+e=b−1 each
intersection has exactly two points, one in each row and column
of the child table. Exchanging those two destinations cannot be
seen by a hereditary transcript omitting that node. Any query
separating the two in both coordinates must descend from the
omitted node. Thus all bm/2 of these active tables are necessary.
All shallower ones are active too and required by ancestry.
At depths adding to b the intersections have just one point.
So the exact number of active tables on this input is

    sum over j=0,...,b−1 of (j+1)2^j = (b−1)2^b + 1.

This does not lower-bound word RAM work. The last layer can even
be read as a bank of single bits for an appropriate representation.

## An independent count on real matches

A cell is active when it has both child directions present on each
axis. Equivalently it is the pair of lowest common ancestors of
some two of the points (use different children in both coordinates).
For a fixed v filter the source positions to v, marking their sides.
The active cells are exactly the branching nodes of the induced X
tree whose subtrees see both sides. Contract its maximal monochromatic
subtrees. What remains has one more leaf than active nodes. A leaf
covers consecutive positions in the filtered order. The number of
side changes in that order is therefore a lower bound on the
active count. This is the alternation statistic of a fixed search
tree. The argument does not turn a search-tree bound into a
bound on arbitrary BWT decoders.

[Measured](totals.txt) on the same 233 large retained lists as
[the queue experiment](../couples/README.md). One copy, 26,567,581
slots, 14,291,364 maximal equal-letter runs after restriction.
Complete dyadic trees with empty directions suppressed. For the Y
letter variants use the raw byte, its rank among present bytes,
or the midpoint (rounded down) of its target interval in the
stable permutation. The rank experiment instead gives each
**individual stable target** an independent leaf, forgetting the
extra constraints from stability. This changes the tree and the
admissible assignments. The run version of X groups each maximal
run under its own vertex with all the same original positions below.
It uses the actual run breaks. Counts apply to the resulting trees
held fixed, with no additional promise on the completions.

| X | Y | Changes | Active | Two possible values | Range bits |
|---|---|---:|---:|---:|---:|
| Ordinal | Byte | 28,703,054 | 51,296,457 | 27,449,316 | 100,701,517 |
| Ordinal | Midpoint | 29,001,370 | 51,209,546 | 27,266,565 | 101,195,795 |
| Ordinal | Individual stable rank | 55,708,642 | 105,964,304 | 63,387,972 | 188,643,449 |
| Run | Byte | 28,703,054 | 44,519,501 | 22,553,840 | 91,545,942 |
| Run | Individual stable rank | 55,708,642 | 99,350,252 | 58,481,221 | 179,855,988 |

Range bits sum ceil(log₂(number of possible values)) at the actual
margins. No representation overhead, initial margins, tree costs
or routing work counted. The estimator reads the supplied letter
list once per branching Y level, including 183.63M such arrivals in
the first row. Its price as a decoder would be poor. The comparison
shows why switching to unrestricted rank permutations can be a
large change of problem. A useful primitive reduction would exploit
a different observation than these counts.

[Checks](checks.txt) enumerate all ordered tree shapes and every
hereditary transcript family for up to four slots and positive
multiplicities, plus larger comparisons through six slots (sampled
families for large tables). Every assignment, fibre count, sign
imbalance, permitted adjacent exchange and a random composition for
each exchange are checked. For the [C++ measurement](metrics.cpp)
an independent quadratic enumeration of all pairs followed by
direct counting agrees on [5,040 cases](small.txt). [Per block](metrics.csv).
Run here with g++ 14.2 and [the supplied bands](../couples/README.md).

~~~sh
bash replay.sh "$w" "$data"
~~~
