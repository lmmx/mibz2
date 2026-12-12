# The order can cost more than the vector even when both directions arrive

12 December 2026. [Question](https://github.com/lmmx/mibz2/blob/3cb436037/docs/journal/2026-12-08-exchange/2026-12-12-1233-seat-b-permutation-rounds.md)
· [Family](../mixed/README.md) · [Experiment](hinge.py) · [Receipt](results.txt)

**In one sweep of either owner's literal tape, applying one index
permutation to a known bit vector takes Ω(m log m) bits in the worst
case.** This includes all lanes, both directions of the permutation,
public group boundaries and free computation. It holds for the same
public vector for all settings of a given size, even allowing a
constant advantage over guessing on each requested bit. A requested
coordinate can be supplied at the separation point. The result
includes producing the entire vector. Storing one copy of each index
mask is enough for the matching upper bound.

This is the particular transport subquestion. It does **not** settle
three passes for the checksum of the five-permutation family. In
particular the first pass could remember the query used here, and
the checksum is a scalar. Advice from a previous pass is a different
resource from a public vector.

## What the sweep supplies

Fix all other permutations and switches. If the variable map is
x→y, the forward layer supplies the next bit of x in order of y
within each class of x modulo 2^l, for every l from zero through
log₂ m − 1. The reverse layer does the same with x,y exchanged.
The physical bit is complemented. Each group occurs in three lane
copies. These are the only variable groups. Within an index pair
the second symbol determines the first. At the boundary of a
complete pair the next name resolves ties, first by the destination
index, then the unchanged lane. At the lanes themselves the order
is independent of the index permutation.

Cut the physical sweep just before the suffix keys beginning with
the two pairs encoding 11. For l≥2, every copy of a group is
**late** precisely when the two most significant of its l residue
bits are 11. This works separately with 12/21 and 23/32. The
first two levels will be fixed. Keys of other layers and constant
groups can interleave arbitrarily, since all lengths are public.

## An ordered answer with an unordered key

All logarithms below are binary. Put m=16·2^p. Parameters K=2^t
and h are powers of two, S=hK≤m/32, with S=Θ(m) and t=Θ(log m).
Their explicit choice follows. Let P be any permutation of [0,S)
preserving residues modulo h. There are (K!)^h choices.
Take a separate query k in [0,K].

Use these two source rows and two destination sets for 0≤i,j<S.

    x(a,i) = a m/2 + 3m/8 + 4i + 3        a = 0,1
    y(j)   = 8j + 3
    z(i)   = m/2 + 8D(i) + 7

D is an injection into the p-bit integers. Set a_i = [i≥kh].
Send x(a_i,i) to y(P(i)), and the other source to z(i).
The public vector indicated by x<m/2 delivers at y(j) the bit

    [ floor(P⁻¹(j)/h) < k ].

Complete the map publicly. Pair all remaining sources ending in 11
to unguarded destinations ≥m/2. Pair all remaining destinations
ending in 11 to unguarded sources below 3m/8. Both pools suffice,
since 3m/8 and 9m/32 exceed m/4. Finish arbitrarily.
Consequently no static source with low bits 11 interleaves the
active y's in forward order, and no static destination with low
bits 11 interleaves the two moving rows in reverse order.

* Forward, the low source bits are independent of k. The top source
  bit is in a late group on the moving rows. Its two entries for
  fixed i come in active then dummy order, independent of P.
* Reverse, the two low bits are fixed. The next bit separates
  active from dummy in a late group and depends only on k. After
  that split, active destinations occur in increasing i, with
  labels P(i), irrespective of k. The dummy destinations come in
  the cyclic order kh,…,S−1,0,…,kh−1.
* A naive D(i)=i leaks the query on early groups of the reverse
  layer. This extra representation is the reason to code D.

## Rotate freely on all early groups at once

Divide the p low-to-high code positions into r=⌊p/3⌋ consecutive
triples and leftover positions. Call a triple successful when its
first two low-to-high bits are 11. Reserve the third bit of the
first t successful triples as key bits. For large p take
t=⌊r/8⌋. Under uniform codes the number of successes is binomial
with mean r/4. The proportion with at least t successes tends to
one. Each pattern of the remaining free bits admits exactly K keys,
since the success indicators never use the reserved bits.

Take the largest power of two h no greater than the number of
admissible patterns with key zero. This makes S=hK=2^(p−1) for
large p. Take the first h such base codes in numerical order.
D(qh+u) is base u with key q written in the reserved positions,
low bit first.

Fix an early reverse group on the dummies. In each key block,
the subsequence at its low residue consists of exactly the same
ordered base patterns or is empty. Indeed the low residue determines
which earlier positions are reserved and what prefix of the key
has to match. The next bit cannot be reserved since its two
predecessors would be 11. Thus the emitted word is identical
in every contributing block. A rotation by whole blocks preserves
it, including in the presence of the fixed exterior. The extra
high separating bit of z is constant. This proves independence of
**the entire prefix** from k.

## Count the late information in the two directions together

For fixed k, only t index levels in each direction can see P,
at positions log h through log S−1 in i or j. Lower bits agree
because P preserves residue. Higher bits are fixed. The forward
active sequence is P⁻¹ in j order and the reverse sequence is P
in i order. In each level the parts within the groups have fixed
lengths. They occupy contiguous subwords by the public completion.
Of the S active entries exactly S/4 are late at each such level
when h≥4. The lane repetitions add no entropy. These two sets of
late words are independent of k. No other late information depends
on P.

Fix those at most St/2 bits to a common value by counting.
There remains a class of at least

    (K!)^h · 2^(−St/2) ≥ 2^(St/2−O(S))

data permutations. The whole prefix depends only on the data and
the whole suffix only on the query, with the class public.

One message at the cut must distinguish this many data choices.
For bounded error, take P uniform in the class. Its entropy equals
the entropy of all t-bit integers floor(P⁻¹(j)/h) together, since
their low remainders are public. Given the more significant bits
of any one integer, a single threshold at the midpoint of the
remaining interval reads its next bit. Amplify by a constant
number of independent copies to error ε with binary entropy
H₂(ε)<1/4. Conditional on the public coins, message and earlier
bits, each next bit has entropy at most H₂(ε) by binary Fano.
The chain rule leaves Ω(St) information in the message. An
early final-output buffer with a presence bit for each position
costs only O(m) more to include. As in the checksum bound this
allows no uncharged auxiliary output stream used as scratch.

## Checks

Run `python3 -B hinge.py`. For m=512 and 1,024 it enumerates all
banks and all thresholds. The 256 banks of the second case leave
four suffix classes of 64 each. The larger sampled sweeps check
both full mask orders through m=65,536. The small examples take
t explicitly, including finite cases where a stronger success
threshold is convenient. The asymptotic proof uses the choice
above.

A separate check constructs the actual ternary spelling, sorts
rotations by the remaining name and its successor, forms the
physical tapes and cuts at the actual pair key. On 2,896,896
binary rows per instance, two different banks in one suffix class
and all three thresholds give two prefixes and three suffixes on
each owner's tape. Replacing D with consecutive labels gives four
prefixes. This is a loss of the needed independence even though the
answer on the active positions is unchanged. No host performance
or pinned-distribution bound follows from these adversarial inputs.
