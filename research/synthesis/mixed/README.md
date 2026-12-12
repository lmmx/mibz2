# A linear lower bound for the actual decoded checksum

12 December 2026. [Question](https://github.com/lmmx/mibz2/commit/812320963)
· [Before testing](PLAN.md) · [Few-message lemma](COMMUNICATION.md)
· [Physical experiment](layers.py) · [Receipts](results.txt)

**In the two-stream model, a prescribed bit of the ordinary decoded
CRC-32/BZIP2 requires Ω(n) working bits at any fixed number p of joint
forward passes.** This holds for primitive binary columns with public
histogram, all-one first stream, primary zero, three positive occupied
heights 1, 2, 3, and error bounded below 1/2 by a fixed constant.
The output bytes have values zero and one. RLE1 passes them unchanged.
In particular the answer for p=2 is Θ(n), since storing the two
inputs and a visited bitset is enough if arbitrary recomputation is
allowed. All lower bounds here apply along an infinite family of
lengths, equivalently to worst case up to a size bound.

This is a restriction on *how the information is accessed*. It
does not bound a decoder with random access to auxiliary arrays by
a number of instructions, and the model does not provide a CRC
answer via header metadata. It asks for the computed checksum of
the spelled word. There is no uncounted writable or readable
output tape on which to store intermediate answers. The conclusion
applies even before charging the cost of getting the two streams from
entropy symbols.

## Change what a name carries

The [named compensated switches](../ordinary/README.md) put a
single product under a name of logarithmic length. Keep the names.
Let them name a *permutation of a subset*. For fixed p let t=2p−1
and l=2t−1. Choose m a growing power of two. Take l permutations
π₁ through π_l on m positions, owned alternately by Alice and Bob
starting with Alice. Bob also owns two bit vectors v,u. Write
π=π_l … π₁. Each position i has three lanes j=1,2,3.

Make s=2l+5 layers of m triples. From each layer to the next take
the following fixed list of operations.

1. Swap lanes 1,2 if v_i.
2. Apply π₁ through π_l to the index on successive layers.
3. Swap lanes 2,3 if u at the current index.
4. On the central layer repeat that same swap to undo it.
5. Apply the inverse index permutations in reverse order.
6. Undo the first lane swap.
7. Advance the original pair (lane,index) cyclically in lexicographic
   order and return to layer zero.

Apart from the last step this is the identity. Thus every possible
input gives one circuit through all 3ms positions. Each layer is
owned by the party controlling the outgoing permutation there.
Assign the fixed final step to Alice. The vertex name at the centre
is visited **between** the two swaps in 3 and 4.

## A physical ternary word with independently computable sweeps

Spell the successive vertex names starting at (layer 0,index 0,
lane 1). A name consists in order of

* 111112, a leading marker,
* the fixed-width layer number, MSB first, using 12 for zero and
  21 for one,
* a fixed symbol 2, with one possible public adjustment below,
* the fixed-width index and the two-bit lane minus one,
* the same layer code as above and a final 2.

For the index and lane use 12,21 on Alice's layers and **23,32**
on Bob's. All physical name lengths in ternary symbols are identical.
Every symbol h in this word will ultimately give the binary spelling
0 followed by h ones. The expansion lengths of 12 and 21 are both
five, of 23 and 32 both seven. Thus every name within a layer costs
the same number of binary bytes. Let D be the sum of these lengths
for one name from each layer. If divisible by 65,537, change the
fixed 2 in the third item at layer zero to 3. This adds one to D
and leaves all physical name lengths equal. Now n=3mD=Θ(m log m).

The marker is the only run of five ones and is followed by 2. The
least rotation is the advertised start. The names are unique.
A rotation at a boundary is distinguished by its name. Every
interior rotation is distinguished by its remaining suffix through
the entire **next** name because that name has exactly one
predecessor and the marker fixes the offset. The keys are prefix
free. Hence the physical word is primitive. Its sorted histogram
is public because it uses each vertex exactly once.

Call the physical last column G. **It matters how the interior
rows sort.** At a name start the preceding symbol is always 2.
For an interior offset, group rotations with the same remaining
name suffix and the same layer of origin. Such a group is a
contiguous, fixed-size interval at a fixed rank. Its prefix through
the next marker and leading layer code fixes that layer, because
layer succession is cyclic and fixed. No other offset has the
same position of the next complete marker. The multiset of these
prefixes comes from the fixed vertex set. Within the group the
order is exactly by the next name, a function of the owner of
the departing layer. The preceding symbol of each row is either
fixed for that layer and offset, or one of 1,2 for Alice and 2,3
for Bob. The multiset of these preceding symbols in the group is
fixed. Consequently

* the first deletion sweep [G>1] is Alice's alone,
* after deleting all 1s the remaining sequence, hence the second
  sweep [G>2] there and the closing zeros, is Bob's alone.

This holds for *arbitrary* permutations. Neither party needs to
communicate the order of the other's edges.

As in the [earlier return construction](../switches/README.md),
set X to |G| ones and the second stream Y to the consecutive
deletion sweeps. Processing survivors in stable order gives first
return on the zero bucket equal to Ψ of G. Every other binary row
is on an intervening path. The binary column therefore has one
orbit. The interval from a zero to the next contains the height
of its sorted row in ones. Since the least physical rotation begins
at the designated origin, the ordinary primary-zero output is
exactly the binary expansion above. There are no four equal bytes.
The block length and every layer's byte clock are public.

## Extract a routed inner product

Run the same checksum experiment at (v,u), (v,0), (0,u), (0,0)
keeping all π_j fixed. XOR the four outputs. Initialization and
complement disappear. In a fixed lane and index all names start
at public byte positions. The only field depending on both v and
u is the central lane. The index at that layer is π(i), independent
of the vectors.

For initial lane 1, if v_i=0 the second swap has no effect. If
v_i=1 the choice is between central labels 2 and 3. Initial lane
2 has the complementary dependence. Lane 3 never depends on v_i.
The mixed XOR is therefore v_i u_{π(i)} times the same difference
of lane spellings, on lanes 1 and 2. The terminal CRC difference
for the two-bit lane field alone is **0xa48911b9**, a nonzero
constant before the layer suffix. The two copies differ in
position by exactly mD.

As in [the shift proof](../ordinary/README.md), the zero-byte
advance Z has order 2^32−1 in the polynomial field. The power mD
is not divisible by its factor 65,537. The copies cannot cancel.
Consecutive coefficients differ by an advance or inverse advance
of D bytes. Z^D has degree 32 since its order retains that factor.
Every 32 consecutive products thus span all 32 checksum bits.

Fix the requested bit. Its nonzero coefficient set J is public,
of size d≥floor(m/32). Take the input permutations to act arbitrarily
within J and as identities outside it. Allow arbitrary query bits
on J, zero elsewhere. The four answers recover

    uᵀ A_l … A₁ v   on d coordinates over GF(2),

where A_j e_i=e_{π_j(i)}. The [communication lemma](COMMUNICATION.md)
requires Ω(d log d)=Ω(n) bits in t alternating messages starting
with Alice and ending with Bob as receiver. In particular for two
passes the hard routing has five permutation layers on each trip.

In the two-stream model Alice simulates until the end of the first
deletion sweep, Bob to the end of a pass, with the state returned
on a joint rewind. Both know all of X and can simulate its head at
any point. This costs t messages of S+O(log n) bits. Amplify to
error at most 1/16 by a fixed number of copies if necessary. The
four settings and all copies run in parallel *within the same
messages*, with a constant factor in bits. The recovered bit has
error at most 1/4. Thus S=Ω(n) for each fixed p.

## Checks and remaining design question

    python3 -B layers.py

Through m=2,p=2 enumerate all 512 assignments, comparing an
independent cyclic sort, the entire binary permutation orbit,
both raw-stream factorizations, the decoded bytes and the predicted
mixed CRC. Larger tests use Cartesian grids, with independent
dense checks on the indicated subset, through m=128 and 654,336
binary rows. Also test p=1 and p=3. The [results](results.txt)
give the number of deep checks separately. These finite checks
test the reduction. The entropy argument is mathematical.

The construction can force linear information to be retained even
though every name occurs once, every boundary clock is public, the
origin is fixed, the return route is an inverse, and validation is
only a single bit. The hard part in this access model is deciding
*which subset to move* before the information that determines it
has arrived. A prospective fast decoder has to exploit cheap
simultaneous representations of those moves, allow other access
patterns, or exploit that most of the real input lacks this freedom.
