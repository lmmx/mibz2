# Exact threshold for simultaneous local observations

15 Dec 11:30–11:36 UTC. A stronger theorem than §237 and an exact small decoder. I wanted to turn the example of one economical parity in §233 into a complete set of such observations. It fails for a reason that survives passing to arbitrary nonlinear local functions, integers, counters, checksums, additive cancellations across differently placed tests, adaptive queries and unrestricted final reconstruction. It also gives the construction that attains the limit.

## Two descriptions of the very same observable

There are h independently programmable source layers. Call a measurement available at (k,r) if it has BOTH descriptions below, possibly with no obvious resemblance to each other. Its value is in any abelian group G. Individual measurements may use different G.

* It is a sum of arbitrary functions each seeing at most k source layers. A layer may be read in full and at unlimited cost. This includes a test adaptively querying ≤k layers: add one function for each decision-tree leaf, its value on the specified cylinder and zero elsewhere.
* It is also a sum of arbitrary functions each seeing at most r individual output coordinates. This includes r adaptive byte probes in a variant of the family below, and sums across as many probes or places as wanted.

The *individual terms* on the two sides need not have both properties. No bound on the number of measurements, bits of precision, postprocessing, serial work, communication, or table size. The question is whether they can jointly determine the exact ordered answer. For positive k,r the answer on the h-layer butterfly is **yes exactly when k+r ≥ h+1**. For the ordinary byte version see below. A probe here is a coordinate, not an arbitrary machine word.

### Achievability

Each output y_d(a) has a description using just the last min(k,d+1) layers if we supply its mixed entrance as the argument. Set s=max(0,d+1−k). Run those layers from each address (p,a_{≥s}), obtaining a table W_d with one bit per address. Each entry, as a function of the output alone, is the sum over the low s bits of a of
$$
      [y_{<s}(a)=p]\ y_d(a).
$$
There is exactly one selected lane. This is a sum of functions seeing at most s+1≤r bits. Use the recovered earlier y bits to address the next table. The entry is already the next bit, not a claim about its whereabouts. In fact one can recover k bits at once by using *disjoint* k-layer windows, using a short first window of h mod k if needed. Each output position in a window uses the same entrance. Maximum s=h−k for k≤h. The k=1 extreme is reading the source switches. The opposite extreme is the answer itself.

This is an algorithm on mixed coordinates. It replaces a trace by a family of summaries. It has a price. For M lanes the disjoint form takes O(hM) elementary bit steps to form by plain simulation, hM table bits and at most ceil(h/k) successive address selections per lane to release, one table entry of up to k bits per selection. There is no claim of packed linear work in this bound. The code uses overlapping windows as an independent direct test of the formula. Mixed addresses shift the burden into table formation and selection.

### Lower bound, including cancellation

Take d=h−1. Earlier switches apply uniform independent translations X of those d coordinates. The last table B indexed by d-bit words is arbitrary. If there are additional inactive high coordinates, use identical copies of this choice on every high fibre. All results in these coordinates are constants or individual bits (possibly complemented) of X and of C(j)=B(j XOR X). This restriction contains our two witnesses X=0, B(j)=parity(j) versus its complement.

Write the same measurement in the source and output descriptions. A function of a Boolean cube into G has a unique expansion as a sum of subset indicators (products of input bits) with coefficients in G, by inclusion and exclusion. "Degree" below refers to the maximum size of such a subset. We never multiply elements of G. Fixing or complementing input bits cannot increase degree.
$$
 F=\sum_S c_S(X)\prod_{j\in S} B(j)
  =\sum_S b_S(X)\prod_{j\in S} C(j).
$$
For nonempty S, c_S has degree at most k−1, since at least one source layer must be spent on B. For |S|=m, b_S has degree at most r−m (zero for m>r). And b_S(X)=c_{S+X}(X) by uniqueness, writing + for XOR translation of the set of indices.

**Diagonal step.** For fixed S consider D(U,V)=c_{S+V}(U+V)=b_{S+U}(U+V). For fixed V this has degree ≤k−1 in U. For fixed U it has degree ≤r−m in V. Inclusion and exclusion in the two variable sets gives both bounds simultaneously. Restricting U=V yields
$$
                 \deg_V c_{S+V}(0) \le k-1+r-m.
$$
It is the selection of the translated coefficient that needs the two coordinate systems at once. This step is needed because the observations may use *sums* of functions of different layers, rather than ignoring a single known set of layers.

In the difference of our two measurements the empty term cancels and only nonempty S contained in a single parity face survive. Partition them by translation orbits. The stabilizer H of such an S is an even-parity subspace, and |H|≤m since its action on an index is free. Choose a subset of the unit vectors giving a basis modulo H. Its span L gives exactly one representative per coset, and parity on L is parity of **all** its selected coordinates. This avoids division by |H| even in characteristic two. The orbit contribution is, up to sign,
$$
       \sum_{V\in L}(-1)^{|V|} c_{S+V}(0).
$$
If k+r≤h the degree bound is at most d−m, strictly below d−log₂ m ≤ dim L. Thus the alternating difference is zero. All measurements coincide, including if selected adaptively based on preceding identical measurements. Yet the two answers differ. This proves necessity over every G, including torsion groups. It would be invalid to average over the whole translation group and divide by an even number. A naive real-valued Walsh proof also misses that issue.

### Ordinary file witnesses with no extra observation in the CRC compensation

The §232 family already works for GF(2) degree, since all additional output bits are affine. To include an arbitrary abelian G and arbitrary interactions of ordinary bytes, make **each** variable byte depend on at most one programmable output bit. Use H=10 lane bits of which h=5 are programmable, the rest unchanged by Π. There are 2,560 independent switches, allowing independent settings within the high fibres. Keep the reversal and reflected inverse as in §232, with 32 pairs of fixed shears in between. The 72 segments in order are
~~~
J1, J2, Π, T1, T1, ..., T32, T32, J1, J2, JΠ⁻¹J, increment, identity.
~~~
The first reversal is fixed per input. In the second J1 each active bit is combined only with a fixed inactive partner. Every T is an involution toggling selected inactive partners h+j by the active bit j. No other mixing. Choose the 32 toggle decisions per bit by solving the CRC-32 system for cancellation of its influence. The 32 columns are powers with common spacing 16(H+1) in the CRC ring, rank 32 directly at H=10. The equations include the fixed effects of both reversal steps. Repeating each T twice restores the original lane but leaves one visible copy of its result in the decoded bytes. The CRC contribution from each whole variable stretch is independent of the programmed result at that lane. The reflected inverse emits the fixed lane x. No other variable output. For the scalable envelope take H+1 a power of two, H≥2h, and partners H−1−j instead if needed. Then the column spacing is a power of two. Frobenius on the squarefree CRC ring is invertible as in §232. This is a scaled-format statement. The 811,008-byte fixture itself uses the ordinary field widths.

Same alternating pair syntax as §232. Use 76 letters, two identical Huffman books, 50 codes of length 6 and 28 of length 7. A control change affects the orientation of an adjacent pair and its successor's first token. These fall between fixed guard pairs in the same key list. The relevant codes 0 and 2 differ by one bit and every altered pair is a six-bit pair of tokens with fixed total width twelve. Selector count and primary stay fixed. Thus each programmable source layer occupies a fixed set of compressed bits disjoint from the others including the reflected copy. The impossibility statement charges layers, not physically contiguous input intervals. Inspection of a long word could touch several layers.

Run from this notebook:
~~~
python3 -B src/threshold.py
python3 -B src/sum_views.py
python3 -B src/contacts_bz.py
~~~
First two use only Python and src/contacts.py, the last needs NumPy plus src/{ports,lastbit}.py from the preceding checkpoint. Give contacts_bz an existing output directory to keep its ordinary files. The earlier threshold check tests individual cylinder access with a constant table versus a full flip in characteristic two. The sum_views check uses all output polynomials, eliminating coefficients on input monomials meeting too many layers. The rank at h=3,r=3,k=2 is 234 versus 233 with individual cylinders. This is a real enlargement. At h=3,r=2,k=1 one obtains 3,072 classes for 4,096 distinct answers. All tests of the boundary agreed. See results/{threshold,sum_views,contacts_bz}.txt. The two ordinary witnesses differ at 96 bits of their 619,622 compressed bytes and 88,064 of their 811,008 decoded bytes. Primary 737280, CRC 0xf4f03c00. Nine files. All decoded by libbz2, two independent cyclic sorts, all k checked. Verification also tests the fixed coordinates of each individual visible byte on every possible active word at each high fibre. The promise reader uses only compressed bit positions, constants and known format, no source trace. It is not a syntax recognizer or a decoder for arbitrary files.

**Scope and refutation.** This rules out a complete basis of cheap observables of one particular kind. Sums with unrestricted nonlinear final processing still fail. A sequence of receipts not required individually to be simple output observables, a view dependent on more than k source layers, or a single lookup on more than r output coordinates can escape. In particular an ordinary arithmetic instruction can exceed the arity budget quickly. The flat impossibility does not prove a time lower bound. That difference suggests replacing "sum of local results" by *a sequence of two-sided selections*, and asking which coordinate can serve as both a selection and the delivered value.
