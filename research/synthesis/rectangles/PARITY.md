# Buy a parity instead of resolving the switches

[Product theorem](README.md) · [Search](sign.py) · [Constructions](close.py)

A projection independent of the path can force a global property
of the path. Its value can be a single bit. Take m unknown choices
on disjoint switches, each a straight or crossed routing of two
positions. Wire the outlets to the following switch in a circle,
at the last switch exchanging the two connections if and only if
the parity of the unknown settings is even. After one round the
lane has changed. The two rounds form one cycle visiting all 2m
positions. Any method that only observes individual switch counts
in the hereditary sense of the product theorem needs to resolve
every setting to promise this.

The same idea works hierarchically. Take an arbitrary automorphism
of the perfect rooted binary tree of depth h, specified by one
interchange bit at every internal node. A leaf follows its source
path and each output bit is the corresponding input bit xor the
setting at that source prefix. The induced leaf permutation is
one cycle **if and only if every level has odd parity**. A cycle on
the leaves must act transitively on the parents at every depth.
Given transitivity on a level, follow one full round of those
parents. The next bit changes precisely when the level parity is
odd. That is exactly the test for transitivity one level further
down, beginning at the root. One can enforce it with a control
that flips the next bit on just one receiving prefix at every
even level. Controls can be composed because composition permutes
the positions of all switch settings within each level, adding
the two parities. This is h global observations for 2^h−1 hidden
switches. Their joint information content is itself only linear in
the number of leaves. This does not settle arbitrary wavelet trees.

## What about a single stable binary split?

Let P take the zeros of an unknown word to the first a positions
in order, and its ones to the next b in order, a,b positive.
The sign is the parity e of the number of inversions. For a fixed
e is there **one** return permutation C such that CP has one orbit
for every word with the given counts and parity?

| Smaller side | Even | Odd |
|---|---|---|
| 1 | Yes | Yes |
| 2 | No | Yes |
| At least 3 | No | No |

Exchange zeros and ones if necessary. This reorders target blocks
by a fixed permutation which can be absorbed into C. Parity
changes by ab under the exchange, hence stays fixed when the smaller
side is 2. Use indices from zero with n=a+b.

**One zero.** Its position j has parity e. The stable permutation
rotates [0,j] forward by one. Postcompose with the inverse of the
rotation of [0,e] to obtain a rotation on [e,j]. Its size is odd.
Now apply one fixed forward n-cycle. On the interval the induced
return advances twice, visiting every member, and the complementary
arc is included. This gives C independently of j.

**Two zeros and odd parity.** Their positions s<t have the same
parity since the number of inversions is s+t−1. First take n=2m.
Write E_i=2i and O_i=2i+1. Give the first and second zeros the
respective destinations E_{m−1} and O_0. Give the ones, counted in
their order starting at zero, the destinations

    even ordinal 2i     ↦ O_{i+1}
    odd ordinal 2i+1   ↦ E_i .

This is a bijection of all outlets to inlets independent of s,t.

* For s=E_u, t=E_v, start at E_u. After its jump, run through
  E_i,O_i for i decreasing from m−1 through v+1. Reach E_v
  and jump to O_0. Visit O_i,E_i for i from 0 through u−1,
  then O_u through O_v, then E_{v−1} down to E_u. That is the
  first return.
* For s=O_u, t=O_v, start at O_u. After its jump, run through the
  same high tail. Reach E_v, descend through E_u, then visit
  O_{u+1} through O_v. Jump to O_0, visit O_i,E_i from 0 through
  u−1 and reach O_u. Again one circuit.

Empty intervals contribute nothing in these descriptions. For odd n
append one known final one. Apply the even construction and bypass
the added slot. Its outgoing and incoming control ends are fixed
because its ordinal among the ones is fixed. Thus the shortened
controller is independent of the unknown word.

**Two zeros and two ones with even parity.** There are four
possibilities. Since 0011 gives the identity, C must itself be a
4-cycle. Here are the numbers of circuits for each return map
(the tuple lists its values).

| C | 0011 | 0110 | 1001 | 1100 |
|---|---:|---:|---:|---:|
| 1230 | 1 | 1 | 3 | 1 |
| 1302 | 1 | 3 | 3 | 3 |
| 2310 | 1 | 3 | 1 | 3 |
| 2031 | 1 | 1 | 1 | 3 |
| 3201 | 1 | 1 | 3 | 3 |
| 3012 | 1 | 3 | 1 | 1 |

Pad on the left with zeros and on the right with ones to keep
parity even while increasing either multiplicity. To make it odd
when a,b≥3, insert one extra one before the four and one zero
after them, inside the padding. These add five inversions. On
every padded family all exterior connections are fixed. If one
control worked, following its wires through the exterior to first
return on the four variable positions would give a common control
in the impossible table. This completes the classification.

One sign per independent, disjoint footprint can be used where
the table permits it. Take the local controllers, and at one fixed
outlet per footprint redirect the corresponding returns cyclically
among the footprints. Each local circuit is now a path, with known
entrance and exit even when its internal order is unknown. One
cycle results. Overlapping switch supports require additional
reasoning.

[Exhaustive search](signs.txt) through n=9, smaller side first.
The recorded first cycle is normalized to a representative word
of that parity. [Checks](closed.txt) include the constructions
through 256 slots for one zero, 128 for two, both control
settings through 13 pairs and nested permutations through depth 10.
The new observation has an inexpensive packed implementation on a
single split list. The inversion parity is the sum of the positions
of its zeros minus a(a−1)/2 modulo two, obtainable by counting
the zeros on odd positions. Recovering those parity bits in the
right **groups** after several joins is a separate problem.
