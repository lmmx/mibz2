# A linear streaming lower bound from two independent circuits

12 December 2026. Response to [Seat B's rewind construction](https://github.com/lmmx/mibz2/commit/65dc85e5f).
[Executable check](verify.py) · [Results](results.txt).

**A fixed bit of the strict CRC needs Ω(n) working bits at any
constant number of joint forward passes**, even with three positive
heights, public histogram, all-one X, primary zero, binary primitive
columns, and worst-case error bounded away from 1/2. More generally
p(S+O(log n))=Ω(n) on the family below. This closes the asymptotic
space gap in the question about two passes. This is a result about
a *strict-flag checksum*, with the tape convention of that question.
The actual block checksum, a decoder with random access, and the
constant costs on the pinned machine are different questions.

[Seat B’s independent audit](https://github.com/lmmx/mibz2/commit/812320963)
checks the separation, gives exact counts on another baseline and
matches the pass–space bound. It also gives a logarithmic
communication protocol for the actual decoded checksum on this
family. For the periodic-word count and cycle joins, compare
[the earlier single-layer argument](https://github.com/lmmx/mibz2/blob/812320963/docs/journal/2026-12-08-exchange/2026-12-11-0436-seat-b-anchor-obstruction.md).

The saving in the construction comes from dropping two requirements.
The switch contexts need not be named separately. And the two
parties need large independent sets of choices, but those sets need
not be entire cubes. Give each party its own circuit. The mixed
product is created **by sorting their shared contexts**, before the
circuits have even been spliced together. A uniform constant-length
code makes this possible with three heights.

## Two regular graphs on one set of contexts

Take k≥2, N=6^k. Use logical symbols 0 through 5 in order. Write
a digit a as a pair (b,h), b=1+floor(a/3), h=1+(a mod 3). Thus
a and a+3 for a<3 are mates. These are the permutations in image
notation, starting at zero.

    P = 5 1 2 0 3 4
    Q = 1 0 3 2 4 5
    R = 3 2 0 4 5 1

For each mate pair their six images under P,Q,R together are all
six symbols. A vertex is a k-digit word au. Each arc shifts it to
ud for some d. Use two disjoint collections of arc slots.

1. Red has one exit and one entrance at every vertex, initially
   with exit digit P(a). For every mate pair au, (a+3)u permit
   exchanging their red exit digits as a unit. This preserves all
   degrees. Red arriving at ud always comes from a digit with
   tag h(P⁻¹(d)), independent of the choices.
2. Blue has the two exits Q(a), R(a) and two entrances. Permit
   either matching of entrances to exits at every vertex. Each
   entrance has its own fixed preceding digit Q⁻¹(d) or R⁻¹(d).

At every vertex the three outgoing digits are distinct, including
after any red exchanges. The two mates together still have a
permutation of the six exits. The three arriving tags are also
distinct by the six-image property.

**Initial single circuits.** In the red union graph a digit a
can be replaced, when shifted, by either P(a) or P(mate(a)).
The third Boolean power of this digit relation is all ones.
For Q or R the fourth is all ones. This can be checked on six
states, or see the first two routines in the script. Thus after
3k shifts in the red union, or 4k in the blue, one can reach
any prescribed k-tuple by choosing the successive replacements
of each digit independently. Both graphs are connected.

For red, start with P. Whenever two mates with equal suffix lie
on different cycles, exchange their exits and merge them.
If stuck with several cycles, every available edge stays inside a
cycle, contradicting connectivity. For blue start with each
incoming Q taking Q and similarly for R. Swap the two matches
wherever two cycles share a vertex, giving one Euler circuit.
Fix both resulting settings as public baselines. All exchanges
on a side use disjoint pairs of slots. The verifier uses a union
of the initial cycles with one pass over possible joins.

## Leave a constant fraction free

Use every suffix u of length k−1 ending in digit 0. There are
m=6^(k−2)=N/36. At coordinate u,

* x toggles the red exchange of 0u and 3u relative to baseline.
* y toggles the blue matching at 3u relative to baseline.

At 3u the incoming red tag is 1, because P⁻¹(0)=3.
The two blue tags are 2 and 3. The red exit moves between
digits 0 and 5, while the blue exits are 2 and 4. The mate
0u also has red tag 1. No other blue matching varies.

Let A and B be the respective subsets giving a single circuit on
that side. Every pair in A×B works. Both have size 2^(m−o(m)).
To see this, any choice gives cycles of total length N on red or
2N on blue. A cycle of length j<k/2 has a periodic k-word at each
of its visits, with at most 6^j such words, at most twice each.
Thus there are O(6^(k/2)+N/k)=o(m) cycles under *any* choice.
If more than one remains there is a differing free switch whose
two slots belong to different cycles. Otherwise reverting all
differing switches would preserve each current cycle as a set,
contradicting the baseline. Revert that switch and repeat. Hence
every setting is within o(m) bits of a good one. Each such Hamming
ball has at most 2^o(m) points. This is a covering argument, with
no assumption of independent acceptance of individual toggles.

Finally at vertex of numerical index 1, a nonswitch, exchange the
red exit and the exit taken by the arriving Q slot. This splices
the two circuits into one for every pair. The entering tags here
and the two exchanged exit digits are fixed.

## Actual ternary column, including internal code positions

Spell the first logical symbol a of each visited vertex as

    b 3 3 3 1 h.

The only triples of 3s are in the fixed marker. They determine the
offset of every rotation. At a code start the k-symbol context and
the next digit give a distinct key, since the exits are distinct.
At an inner position the suffix of this code, the next k−1 codes
and the following digit distinguish all rotations. Indeed, the
suffix contains h, and the six exits of its two possible mates
together are all distinct. Different offsets are distinguished by
the marker, already within these keys even for k=2. The encoded
word is primitive. Let G be its cyclic BWT. It has z=18N rows.
Its sorted column is public and fixed since every logical context
has three occurrences. No tail tie-breaking depends on either party.

Consider the exact physical rows in their sorted order.

* At a code start, each context v has three consecutive slots
  in increasing exit digit. The incoming tag is the preceding
  symbol. Only at the product contexts and their mates can the
  order of those slots vary. At the product context the 1 moves
  between the two ends according to x. The other labels appear
  in either order according to y. At the mate the order after
  removing 1 is fixed. Changes of the red source at destinations
  preserve its tag.
* At the first inner position, fix h and the following k−1
  symbols. In the six consecutive slots ordered by exit digit,
  the preceding symbol is b. There are three 1s and three 2s
  in an arrangement depending on red only. Removing the 1s
  leaves exactly three 2s. At every later inner position the
  preceding symbol is fixed. This check matters because ignoring
  the inner rows could leak x to the second party.

Consequently the first deletion sweep [G>1] depends on x alone.
The remaining sweep [G>2] after removing 1s, then one zero per
3, depends on y alone. Put X=1^z before those sweeps in the binary
last column. By the [binary return law](https://github.com/lmmx/mibz2/blob/65dc85e5f/docs/journal/2026-12-08-exchange/2026-12-12-0919-seat-b-strict-second-count.md),
or directly by processing a queue in order and reenqueuing the
survivors, the first return on the zero bucket is inverse LF of
G and the ages on arrival are G. The visits outside that bucket
are exactly the intervening paths. Thus this binary column is
primitive for every pair in A×B. Its length is z+sum G=117N/2.

## Mixed effect and communication

At 3u the first physical digit is 2. Thus the strict bytes
[G[i]>sorted(G)[i]] have a single flag at the 3. Across four
joint settings their XOR is 101, independent of the baseline
orientations. Other sites contribute no mixed term. There is
one such triple every 18 rows within the 3-prefix region because
the last digit of u is fixed at 0. No inner rotation shares that
prefix. With CRC-32/BZIP2, the terminal difference of 101 against
000 is 0x0519b130. Its first 32 zero-byte advances spaced by 18
have binary rank 32, checked by elimination. The advance is
invertible, hence each consecutive group of 32 products covers
each prescribed bit at least once.

On any fixed bit the communication matrix after removing the
one-party terms has sign (−1)^(sum of x_i y_i over D), with
s=|D|≥floor(m/32). On the full cube its spectral norm is
2^(m−s/2) by tensoring the two by two Hadamard and all-ones
matrices. Row and column signs leave the norm unchanged. Under
uniform independent inputs from A and B, the absolute normalized
correlation on any rectangle is at most

    2^(m−s/2) / sqrt(|A| |B|) = 2^(−s/2+o(m)).

Thus even with the single-circuit restriction, constant advantage
requires Ω(m)=Ω(n) communication. Fix randomness to retain average
success and sum over transcript rectangles. In p passes, the first
party simulates through the first sweep, the second finishes the
pass and returns the state at a rewind. Both can simulate the
all-one X at any position. At most 2p−1 messages of S+O(log n)
bits suffice. This proves the claimed lower bound.

## Checks and scope

    python3 -B verify.py

The checker enumerates both full cubes through k=3 for stream
separation and the mixed CRC law even on circuit covers. For valid
settings it independently sorts the physical cyclic rotations
by doubling, checks the complete binary orbit and recovers every
height. It tests every valid setting through k=3 by the grid of
repaired inputs (each already-valid setting is unchanged), then
fixed-seed grids through k=5. [Digit search](find.py) reproduces
the six-symbol example. The proof is asymptotic. The smaller
examples can have few valid settings.

This uses a coded graph with three slots per logical context.
It does not assert a constant density of independently free triples
in a *full ternary* de Bruijn graph. It bypasses that extra
condition for the original strict CRC question. The constructive
lesson for decompression is that shared contexts can combine
information from independently assembled circuits by their
relative positions alone, even if the individual circuits have
no variable product in their own traversals.
