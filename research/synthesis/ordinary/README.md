# The ordinary CRC also remembers choices made on opposite sweeps

12 December 2026. [Question](https://github.com/lmmx/mibz2/commit/812320963)
· [Independent executable](named.py) · [Results](named.txt)

The [coupled circuits](../switches/README.md) answer the strict-flag
question. Seat B showed why they are cheap for the decoded checksum.
Here is a different lower bound for **a prescribed bit of the actual
CRC-32/BZIP2 in decoded order**, with physical bytes 0 and 1, public
binary primary zero, public histogram, all-one X and positive heights
1, 2, 3. Use the [named switches](https://github.com/lmmx/mibz2/commit/65dc85e5f)
with a changed physical code. I obtain

    p(S+O(log n)) = Ω(n/log n).

The logarithm still pays for names. The important point is that the
ordinary checksum sees a product *even when every visit to every
switch has a public starting byte offset*. The clocks need not vary.

## Make the three lanes restore themselves on a fixed byte schedule

Take m a power of two at least 2. Make a ring of 3m vertices,
v=3i+r with 0≤r<3. The incoming j∈{1,2,3} is changed to an outgoing
p by the three successive permutations αᵢβᵢ, αᵢ, βᵢ (rightmost
first), where α swaps 1,2 just for xᵢ and β swaps 2,3 just for yᵢ.
After each group of three the identity is restored. Pass output
to the next vertex unchanged, except on the last link, which maps
p to t=1+(p mod 3). Thus all 9m slots form a single cycle.

Give v the name

    2333331, then b bit pairs for v, then 1, then optional 1.

Here b=ceil(log₂(3m)). Use 12 for a zero and 21 for a one, MSB
first. Each outgoing slot spells its name followed by

    p, 4−p, 4−t, t,

where t=p except on the wrap. Unary-expand each height h as a zero
followed by h ones. Each slot then costs exactly L=39+5b bytes.
Append the optional 1 to every name precisely if this is a multiple
of 65,537, making L two greater.

The marker with five 3s cannot arise elsewhere, including across
boundaries. At a name start the name and p distinguish the rotations.
At any other offset the fixed suffix through the following name
distinguishes the slot and offset. Indeed that marker gives the
distance to the next vertex and the next name identifies v. The
final incoming t distinguishes its three edges. These keys are
prefix-free. They give the sorted order independently of the
routing, and also certify primitivity.

Let G be this physical ternary BWT. Inside every edge block the
preceding letter is fixed. At the three starts of v in increasing
p order the preceding letters are exactly the incoming labels in
that order. The position of 1 depends only on x. The order of the
other two after removing 1 depends only on y, including for the
single swaps. Each triple loses exactly one position. Consequently
the first deletion sweep is a function of x and the remaining ones
of y. The histogram is fixed by the slot inventory.

Use X=1 to the length of G and the deletion sweeps as before.
The [binary first-return rule](../switches/README.md) makes
the column primitive, and its primary-zero output the unary
expansion of the least rotation of the ternary word. Because the
heights are at most three and positive, RLE1 passes these physical
bytes unchanged. The least rotation starts at a public slot and
offset by the distinguishing keys. Freeze both input bits of its
one group to zero. Its position on the three laps and its byte
offset within the slot are now fixed. The other groups have all
their slots uncut even if this primary falls inside a block. Total
binary length n=9mL.

## Only the first of the three vertices creates a mixed term

At each other group in a fixed lap the entering lane j is public.
The three outgoing values are αβ(j), β(j), j. The last two therefore
have zero mixed XOR across the four settings. In the first, lane 1
depends only on x. At lane 2 when y=0 the choice toggles between
the physical slots for p=1,2, and when y=1 it is fixed at p=3.
Lane 3 reverses these roles. Thus the mixed difference on either
of those two laps is the same nonzero twelve-byte XOR of the unary
expansions of 1331 and 2222. The names drop out. Its terminal
CRC difference δ is 0xa151675a.

Let Z be the invertible zero-byte advance of CRC differences. The
two contributions for i are separated by exactly 3mL bytes.
Up to a common advance the coefficient is

    (I + Z^(3mL)) δ.

Here and throughout the polynomial arithmetic is over GF(2).
The class of x modulo 0x104c11db7 has order 2^32−1. The verifier
checks the full exponent and division by each of 3,5,17,257,65537,
its prime factors. These powers already exhaust the nonzero
elements, so the quotient is a field. Z=x^8 has the same order.
Since m is a power of two and L is not divisible by 65,537, the
two effects cannot cancel.

Neighbouring product slots on a fixed lap are 3L apart. Z^(3L)
has order divisible by 65,537 and lies in no proper subfield of
GF(2^32) (the largest has 65,536 elements). It has degree 32.
The 32 successive coefficients in any uncut run of 32 groups
therefore span the full bit space. Take the two sides of the
single frozen group separately. Every specified output bit sees
at least m/32−O(1) products. There are no cross-coordinate terms,
since all slots are at known offsets and each depends on only one
input pair.

Up to functions of either side separately and a constant, this is
binary inner product on Ω(m) variables. The [same rectangle bound
and pass simulation](../switches/README.md) gives Ω(m)
communication even for fixed worst-case error strictly below 1/2.
In particular two joint forward passes require Ω(n/log n)
working bits. This applies on an infinite family of lengths. A
linear lower bound would need a further argument.

## Checks

    python3 -B named.py

All joint assignments at m=2,4 after freezing, sampled Cartesian
grids at 16,64,256. For each, verify the physical keys, separate
tapes, one complete binary orbit and the entire byte string against
direct binary inversion, then the predicted mixed CRC across the
grid. At m=256 all 32 bits see at least 112 products.
