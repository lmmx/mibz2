# Arithmetic first-return construction escapes the rotation obstruction

**Operation:** `rotation-return-floor-sum`. **Disposition:** exact arithmetic
reference and scoped structural result; final falsifier results recorded below.
This supplies the distinct arithmetic fast-forward escape identified by the
[nested induction](2026-12-02-nested-return-induction.md) and
[stopped doubling](2026-12-02-return-aware-band-doubling.md) receipts. Their linear
propagation/intermediate-record findings remain true for their implementations.
Modular floor sums and interval rotation induction are classical; the contribution
is a usable exact original-coordinate/labelled contract and implementation.

## Contract

Let `n>=1`, `0<=d<n`, `p(x)=(x+d) mod n`, and `A=[lo,hi)` be nonempty. Every
source row emits the same finite byte word W, including the empty word. For each
anchor x, construct its first **positive** return to A, retaining original
coordinates, original-step count k, and the exact label W repeated k times.
Non-coprime d and n, fixed points, periodic labels and multiple cycles are legal.
Cycles missing A are omitted. A separate marked-row adapter gives the first
nonnegative entry, or `None` when the marked cycle misses A.

Subtracting lo modulo n sends A to `[0,m)`, where `m=hi-lo`, and commutes with
the rotation. Adding lo back to anchor coordinates needs no wrap, so every
resulting band is an original-coordinate translation band. The maximum return
time is the orbit period `L=n/gcd(n,d)`, including d=0 where L=1.

## Counting a first hit

Define `F(c,n,d,b)=sum(floor((d*i+b)/n), i=0..c-1)`. Euclidean reduction
computes F with O(log n) arithmetic operations for the bounded inputs here.
The number of these c residues below t is exactly

    H(c,t) = c - (F(c,n,d,b+n-t) - F(c,n,d,b)).

Each floor difference is one exactly when its residue is at least t. Hence
`H(c,m)` with `b=x+d` counts positive anchor visits in steps 1 through c.
Binary search on `1..L` finds the first positive k without row traversal. This
uses a monotone hit count even though the modular orbit itself is not monotone.
The same count locates the maximum residue of any nonempty finite progression:
binary-search the threshold where every residue becomes strictly smaller.

## Constructing a whole band from one first hit

For the leftmost unprocessed anchor x, let `y=(x+k*d) mod n`. For k>1 let M
be the maximum residue visited at steps 1 through k-1; all these residues lie
in `[m,n)`. Define

    width = min(m-x, m-y, n-M),

omitting the third restriction for k=1. Every offset `0<=t<width` stays inside
the source anchor and the final target anchor. Before step k, each intermediate
residue increases by t without wrapping, and therefore stays outside the anchor.
Thus every x+t has the same first-return count k, displacement y-x, and word W^k.
At the first excluded offset either the source ends, the final target leaves A,
or an intermediate residue wraps to zero and returns earlier. This is the exact
maximal band for that itinerary/count, not a sampled approximation. Advance by
width and repeat. No completed all-row states, dense rank map, orbit transcript
or per-row discovery table is built.

The output has at most three bands. Apply the existing first-obstruction bound
from nested-return induction after shifting to `[0,m)`: the rotation has at most
two translation bands, its domain has one component, and prefix-anchor membership
has at most one internal boundary. Thus `K <= 1+(2-1)+1 = 3`. A constant label
adds no word boundary; differing return counts remain distinct even for empty W.
For the full-domain anchor, the same argument gives at most two bands. This does
not assert that arbitrary labelled two-band maps or disconnected anchor sets have
this bound. The example `n=8,d=3,A=[0,4)` attains three records:

| source | displacement | base steps |
|---|---:|---:|
| [0,1) | +3 | 1 |
| [1,2) | +1 | 3 |
| [2,4) | -2 | 2 |

First-return semantics ensure bijectivity on A and preserve each base cycle's
cyclic anchor order. The constructor additionally validates interval coverage
and image coverage in the checker. A marked row outside A reaches it exactly
when its shifted residue modulo `gcd(n,d)` is less than m; reachable entry uses
the same first-hit search. A marked row already in A has zero entry steps.

## What is paid and what is escaped

At most three bands each require two binary searches with O(log n) floor-sum
work per query: `O(K log² n)` arithmetic operations. Counts/intermediates use
`O(log n)`-bit integers (some products have twice that bit length); arbitrary
precision has its actual bit cost, not a unit-cost claim for unbounded words.
Persistent storage comprises scalar n/d/anchor parameters, four integers per
band and one literal W. Every band represents W^k by its already-stored count.
There is no concatenation chain and no stored expanded word. Python allocator
and object overhead are additional to these field counts.

For the old obstruction `d=1,A={0}`, this constructor obtains one band with
count n using logarithmic arithmetic and constant many integer fields, whereas
the previous propagation performs n steps and the all-row stopped representation
needs n records. This is an algorithm-specific escape, not a revision of either
frozen result. The general rotation primitive also handles d other than one,
interior anchors and non-coprime cycles; it is not a hard-coded singleton answer.

The exact consumer writes every requested byte and pays each shortcut lookup;
partial final shortcuts advance by explicit modular arithmetic. Empty W does
not turn byte count into step count. No measured consumer speedup is inferred
from compressed construction. Recognising a certified rotation in a real decoder,
transporting nonconstant labels, choosing anchors, or composing multiple distinct
rotation regions would be separately charged work. An arbitrary interval exchange
cannot be passed to this API merely because its final return table is small.

## Frozen evidence

Registration: `dc209200273cde70d261f7b140ba642170fde553` (before implementation/data). Implementation:
`d971fded1991ba936a3ddfb84bf900520495a183`. Sources read at `b8bb258154330eb9c7de0265ede431b382117318`.
The bounded checker and raw data live in
[rotation-return-floor-sum](../../../research/permutation-product-probes/rotation-return-floor-sum/).


- 31,212 floor-sum cases and 234,090 modular-count cases matched direct sums.
- 47,450 exhaustive rotation/interval cases through n=24 matched an independent
  row walker for every anchor, with 926,510 marked-row entry checks. Empty,
  single-byte and multibyte labels passed complete, partial and multi-return
  consumption; induced cycle order matched the restricted base orbit.
- 500 seeded cases through n=512 and eight malformed-contract rejections passed.
- Eight huge-coordinate cases, including non-coprime and Fibonacci rotations,
  passed arithmetic no-earlier-hit, cover and image-cover certificates. These
  certificates reuse the finitely checked counting kernel; they are not rowwise
  enumeration of the huge domains. Singleton results additionally match the
  independent n/gcd(n,d) period identity. No huge word was expanded.
- The observed maximum was three bands. For d=1 and singleton anchors at
  n=2^20, 2^40 and 2^60, Euclidean reduction counts were 121, 241 and 361,
  respectively, with one stored band each.
- Zero failures. The checker used 41.060 CPU seconds, 41.101 elapsed seconds
  and 10,112 KiB maximum RSS, within the frozen 120-second/256-MiB budget.
  These are budget observations, not comparative hardware timings. The first
  launch found `/usr/bin/time` unavailable before the checker started; its error
  is retained, and Python resource accounting supplied the successful run.

The next useful application is an exact rotation certificate inside an existing
constructor/composition investigation, followed by fully paid dispatch and label
transport. Without such a certificate the ordinary representation remains
necessary. This work supplies that investigation a callable reference, not a
new production route, catalogue price, workstation recipe or adoption decision.
