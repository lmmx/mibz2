# A pair of consecutive output tokens can be the address of the next token

12 December. [Hypothesis](PLAN.md) · [First revision](conditional.md)
· [Second revision](prewire.md) · [Paid test](../pair_reader/README.md)

Which part of an address can be acquired without matching a single
occurrence? There is a useful factorization through a small projection
of the unknown matching. The same observation determines where to
put an entire run of word codes, which states may share an address,
and how to compute a step using one memory operand of **16 bits**.
This applies to the real 26,567,581-visit program. It still needs
that many steps.

## The quotient of a matching

Let S be the chronological retained rows. T has the same rows ordered
stably by letter. Q maps T to S by occurrence selection. Induction of
the removed strips gives a different bijection B from T to S, a
translation on each band. The band comes with a word W(t) spelling
the forward action from B(t) to Q(t). Its last byte is the letter
defining the T group. It is possible to know the bands, the letter
counts and the two block marks without having any individual Q value
in memory. This note uses the [real bands](dump.rs) with a separate
supply of retained letters.

Take a colouring f of S by r values. Consider a forward orbit on T.
For every t let

    p(t) = f(B(t)),   q(t) = f(Q(t)),   F(t) = B⁻¹(Q(t)).

Then q(t)=p(F(t)). For the reverse product swap B,Q and invert F.
To start at a given s use B⁻¹(s) forward and Q⁻¹(s) backward.
There is no need for the chronological occurrences of a given
letter inside an f-interval to determine **all** p,q,W triples.
Record a count per letter and interval. For one letter, concatenate
the counts in chronological order as runs of the respective colours.
This is f∘Q exactly. The bands cut at the f-interval ends in S
give f∘B, with W attached. Intersect these two partitions of T.
If there are c nonempty counts, b bands and j intervals the resulting
part count is at most b+c+j. Indeed B has disjoint images and each
interval boundary splits at most one band internally. References to
Q below concern **delivery** after this acquisition.

## What a step reads and produces

Give t a low name L(t) in [0,M), with M=65536 and U=M/r.
Its quotient by U must be q(t). Require the state

    E(t) = M p(t) + L(t)

to distinguish the visits. Then a table at E(t) need contain only
L(F(t)). The next high bits are already in E(t). Consecutive low
names on a tape reproduce every E without a circuit search. So the
same tape is a spelling program if E determines W. The first trial
requires L alone to do this. Let H(p,q,w) count the visits with a
specified triple. Require one spelling entry for each aligned group
of g low names, g dividing U.

* With a dictionary indexed by L/g, existence is equivalent to
  **sum over w of roundUp(max over p H(p,q,w),g) ≤ U** for all q.
  The maximum is necessary because every single p needs distinct
  entries. Give that many names, rounded up to complete groups, to
  w within the region q. Reuse this range starting at the same
  offset in each p. This proves sufficiency.
* With a dictionary indexed by E/g, existence is equivalent to
  **sum over w of roundUp(H(p,q,w),g) ≤ U** for all p,q. Apply the
  same proof separately. The extra argument is already present
  at the step. It is also available from an adjacent pair on the tape.

Equalities here concern fixed f, the indicated dictionary shape and
an injection on visits. They do not constrain other encodings. For
example one could allow aliases that coalesce some future words,
subject to termination, or split a code into more observations.

The [reverse verifier](paired.hpp) turns the assigned ranges in T
into per-letter queues. Reading the chronological letters determines
a list N(s)=L(Q⁻¹(s)) by successive ranges. Whole pieces of the
transition table are copies of N starting at the corresponding B(t).
At the end of the circuit reverse the word order and retain the
spelling inside each word.

## One assignment pass

Reverse the product again. The forward method in [prewire.hpp](prewire.hpp)
uses the intersection stream directly. Use the second dictionary,
but start a new g-group whenever the incoming **word changes** for
this pair (p,q), keeping a cursor and last word per pair. This is
optimal if assigned names must increase in T order inside the pair.
Every maximal equal run in the restricted word list needs its own
groups. A simpler version starts fresh even at a new part with equal
word. Both test room as they go, without the three-way census.

At a part place an increasing ramp of L(t) at the consecutive B(t)
positions. This supplies N(s)=L(B⁻¹(s)) with no individual matching.
Fill the spelling entry range. Append an interval of E(t) to the
appropriate letter queue. **Only now** consume the retained letters
in chronological order. For each one take the next E from its queue
and write N(s) to its address. No general permutation inversion.
Forward spelling starts at f(mark) M + N(mark).

There is spare capacity for terminals. Reserve A=96 names at the
top of the final q region in every p. Storing a terminal z at
each address p M+z makes it permanently absorbing in the low
coordinate. The first high value can depend on how the stop was
reached. One more step makes even the full state constant. This
lets the writer report which segment has finished by its last low
name alone. The capacity check for this variant reserves only the
last A slots, aligned with the tested granules.

## Evidence and accounting

For each of the three constructions check 9,000 arbitrary maps
including disconnected products. On accepted pinned blocks compare
every transition and spelling against dense stable selection, verify
one full marked lap, decode the resulting low tape, apply RLE1
and check bytes against libbzip2 and original block CRC. Only large
blocks are in this study. Real f(s) is floor(s/h) mod r. Figures
below restrict to parameters admitting all 233 on this fixture.

| Dictionary and assignment | r | h | g | Parts | Occupied link lines | Including dictionary |
|---|---:|---:|---:|---:|---:|---:|
| Low alone, by most frequent phase | 8 | 256 | 1 | 2,782,048 | .7686 | .9184 |
| Pair, histogram by word | 4 | 1024 | 8 | 1,470,428 | .5305 | .5979 |
| Pair, histogram by word | 8 | 4096 | 8 | 1,033,545 | .5334 | .6039 |
| Pair, each part fresh, stops | 8 | 4096 | 8 | 1,033,545 | .5838 | .6607 |
| Pair, keep remainder on same word, stops | 8 | 4096 | 8 | 1,033,545 | .5371 | .6082 |

Ratios to a single aligned dense 32-bit word per visit, summed
over blocks after rounding each to whole 64-byte lines. Occupied
means one or more live slots in the line. It models 16-bit spelling
IDs (maximum 1,712 IDs in a block). The first two checkers keep
an int with a hole marker when measuring. The forward test uses
actual u16. The stop positions count against capacity, excluded
from the occupancy. Reserved transition space **alone** is 1.1494
or 2.2989 times dense at four or eight regions. The reader also
needs its names, pending ranges and tapes. Addresses in different
p may contend for the same cache sets. No claim on traffic or cache
misses from this accounting. The [reader trial](../pair_reader/README.md)
must charge the construction and the different lookup pattern too.

[First capacity](price.txt) · [Reverse lines](screen.txt)
· [Second capacity](cap.txt) · [Second lines](lines.txt)
· [Forward table](fwd.txt). A step of zero in the capacity screens
means h=ceil(m/r). The final three columns after the fit counts in
the second capacity file, and max1, count the largest required
pair range times r. [Raw first capacity](prices.csv), [first use](cost.csv),
[second capacity](cap.csv), [second use](actual.csv), [forward](forward.csv).

## Reproduce

Run here, g++ 14.2, rustc 1.99.1, x86-64. Use absolute paths for a
new scratch directory w and the [fixtures](../diagonal/replay.sh) in
data. The export uses a scratch archive of 12d5507aa and also
checks the decoded copy. The replay recompiles with address and
undefined-behaviour sanitizers on synthetic cases and an initial
pinned sample, then compares all five release result files bytewise.

~~~sh
bash export.sh "$w" "$data"
bash test.sh "$w" "$data"
~~~
