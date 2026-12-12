# Infer all output phases at once from an envelope of available ends

12 December. [Linear solver](value.hpp) · [Boolean oracle](check.cpp)
· [Checks](checks.txt) · [Previous fixed-seam construction](../cadence/README.md)

The [spectrum reply](https://github.com/lmmx/mibz2/commit/09a489e7b)
buys a source of a k-window at every rank. If k is the delivery
width W that suffices for one source per cell. Can k be smaller?
Instead of choosing phrases or even cell boundaries in advance, take
the envelope of *all still available spelling intervals*. It has a
canonical monotone reparameterization. This supplies a test for
every phase together, a deterministic selector and an explanation of
why a locally good choice of continuations can fail.

## Model

Lift a cyclic answer of length n>0 to integer coordinates. Each
permitted source spells some contiguous interval exactly. Subintervals
including suffixes can be used. The available end T(i) is the farthest
exclusive end of any allowed piece beginning at i, capped at i+B.
Assume i<T(i) and T(i+n)=T(i)+n. T is nondecreasing by suffix closure.
A cell starting at z must issue one instruction with start in
[z,z+W). Its responsibility ends at the next start, in the cell
beginning z+W. We ask for a bi-infinite schedule for every grid
phase modulo W. No coherence across phases is required initially.
This tests reusable material. A finite block with a known primary
and free last cell is a different, weaker question at the far end.

## An exact condition and one selector for every phase

The condition is, for every i and q≥1,

    T^q(i) − i ≥ (q−1)W + 1.

Choose the grid making i the last point of a cell. By monotonicity,
even starting at i the q-th subsequent start can be no later than
T^q(i). The earliest permitted point of that cell is i+(q−1)W+1.

Conversely define

    d(i) = sup over q≥0 of qW − (T^q(i)−i)
    y(i) = i − d(i) = inf over q≥0 of T^q(i) − qW.

The condition is exactly d≤W−1 everywhere. When true, y is integer,
nondecreasing, commutes with translation by n, lies between i−W+1
and i, and satisfies y(T(i))≥y(i)+W by shifting the infimum. Put

    S(z) = least i with y(i)≥z.

Then z≤S(z)<z+W and S(z+W)≤T(S(z)). Thus the same monotone function
works for all phases, independently of which preceding starts were
evaluated. It even gives the earliest possible start that can support
an infinite future from that cell. Indeed a feasible i has
T^q(i)≥z+qW for all q, so y(i)≥z. There is no placement scan in
the consumer given this function and a spelling origin. There can
be considerable work to *acquire* either.

The recursion d(i)=max(0,W−(T(i)−i)+d(T(i))) takes the least
nonnegative solution. On the finite functional graph modulo n this
is a largest prefix sum including the empty prefix. Peel the trees
towards the cycles. A positive-total cycle gives infinity. Otherwise
one circuit suffices at a chosen cycle vertex. Propagate backwards
around the cycle and through the peeled trees. This is linear time
and space in the node count. It does not assume a primitive orbit.

**Ends and costs.** Insisting on start zero for an infinite forward
schedule at phase zero adds d(0)=0. If B≥2W−1 one private source
at the primary spelling through min(n,2W−1) suffices instead.
Use S(W), S(2W), … and stop before the first chosen position ≥n.
When that first position is in a partial final cell, the preceding
start already covers through n. Omit that instruction or supply an
extra legal start at the partial cell's beginning and truncate.
For a single block coordinates never wrap in the destination.
A physical donor needs guard bytes for any speculative read. The
[last-writer rule](../validation/README.md) then gives an aligned
final value, hence one disjoint store with a contribution to the CRC,
from adjacent instructions. A periodic theorem on *encoded* bytes
does not handle RLE1. It can apply to final-byte intervals, or
separately to the construction of an encoded spelling supply.

## Specialization to spectrum strips

Suppose 1≤k<W and B≥2W−1. Pick one spelling location for each
distinct k-gram in de Bruijn trails. Mark b when that location
does not continue directly to the chosen location of the gram at
b+1. Interpret a trail boundary as a break. Every i up to and
including the next break b can then spell through b+k exclusively.
Use exactly these certificates, ignoring any accidental extra
matches outside a trail. This is an *overlap* of k−1 bytes even
at a break. With no breaks the answer is immediate given adequate
periodic material.

Remove the cap B in the test. This is exact because two starts
in successive cells are at most 2W−1 apart. For the uncapped
map T(i)=b+k let c be the first break at or after b+k on the
integer lift. Then

    d(i) = max(0,d(b) − (b−i))    for next break b
    d(b) = W−k + E(b)
    E(b) = max(0, W−(c−b) + E(c)).

The first identity follows from the constant endpoint through b
and W>k. In the second E(b)=d(b+k). The third is the first applied
at b+k. Consequently the exact test is

    E(b) ≤ k−1 at every break.

For feasible data capping does not alter the least d. Capping
can only increase d. Where the cap changes T the new recursive
term is at most W−B+W−1≤0 on the uncapped solution. That solution
therefore still satisfies the equations. It is enough to work
on **breaks only**. In that order successors are found with one
monotone pointer. In rank coordinates the relevant operation is
a k-shift followed by first return to the marked set. Obtaining
this sparse action and the cell origins cheaply is open.

For example at W=4,k=3 breaks every three bytes give a deficit
of just one per step, yet are impossible. Breaks with cyclic gaps
3,3,6 have the same worst local pair and do work. With a single
gap 3, arbitrarily many gaps 4 and one gap 5 the debt can be paid arbitrarily late.
Average spacing alone does not suffice either. Gaps 3,3,3,7 have
average 4 but need three units of E and allow only two. All such
examples are tests of *certified intervals*, without assuming
a particular trail constructor emits them.

## Independent test

    g++ -O3 -std=c++17 -Wall -Wextra -Werror check.cpp -o /tmp/reachcheck
    /tmp/reachcheck

For every phase up to translation, compose Boolean relations of
legal starts from cell to cell through lcm(n,W) bytes. Check for
any cycle in that relation, allowing schedules with longer periods.
Compare with the full formula, with the break formula where
applicable, and verify the selector at every integer for feasible
cases. All masks of periods 1 through 10, W=2…7, 1≤k<W and
three caps, plus 50,000 arbitrary periodic interval collections
including small caps. 128,898 + 50,000 cases agree.
