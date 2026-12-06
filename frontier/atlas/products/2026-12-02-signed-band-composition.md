# Reflected labelled bands compose exactly, but cannot compress equal-word BWT returns

**Operation:** signed-isometry-labelled-composition. **Disposition:** exact
reference operation and generic structural witness; proved scoped obstruction
for BWT forward powers and first returns. No consumer timing or decoder gain.

This extends the [translation-only composition contract](2026-12-01-labelled-band-composition.md)
with reflected coordinate intervals. It resolves whether this larger geometric
family supplies a missing representation lever for labelled return maps. It does
for some arbitrary labelled permutations, but not for exact equal-word BWT
returns in their original or order-preserving sparse coordinates.

## Contract and composition

A band `[a,b)` represents `p(x)=s*x+d`, with `s` equal to `+1` or `-1`, and one
constant finite ordered emitted byte word `U`. Source intervals partition
`[0,n)`; image intervals must also partition it. Fixed points, multiple cycles,
empty words, and singleton bands with either orientation are valid. Queries
return the original-coordinate destination and exact ordered word. A reflection
of coordinates does **not** reverse the emitted word or traversal time.

The image interval is `[a+d,b+d)` for positive orientation and
`[d-b+1,d-a+1)` for negative orientation. Compose a first band `(s,d,U)` with a
second `(t,e,V)` by intersecting the first image interval with the second source
interval. Pull a nonempty intersection `[l,h)` back to

- `[l-d,h-d)` when `s=+1`;
- `[d-h+1,d-l+1)` when `s=-1`.

The resulting map is `(t*s)*x+(t*d+e)` and its word is `U || V`. Sort the first
image intervals, sweep the two partitions, and bucket results by the first
source band. Reverse each negative source band's bucket to restore source order.
No row expansion or coordinate lookup table is needed for this operation.

If the inputs have `Bp` and `Bq` bands and share `c` internal endpoints in
image/source coordinates, the exact **raw** output count is

`Braw = Bp+Bq-1-c <= min(n,Bp+Bq-1)`.

Proof: the sweep constructs the common refinement of two interval partitions of
`[0,n)`. Pullback through a bijective isometry preserves each nonempty piece's
integer width, disjointness, and coverage. The affine formula proves the map
composition; constant labels on both operands prove word concatenation. The
bound makes no claim that these raw pieces are semantically minimal. Composition
can change cycles, as in the translation-only operation; it is not itself a
cycle-preserving first-return construction or a decoder stopping policy.

The [reference](../../../research/permutation-product-probes/signed-band-composition/bands.py)
validates full source and image covers and byte words. Including validation and
sorting, coordinate work is `O(Bp log Bp+Bq log Bq)` with linear record scratch.
Already-validated, image-ordered partitions permit a linear sweep. The reference
uses expanded Python tuples, **not** a compact word DAG: word validation and all
per-piece concatenation/copying add their total input/output word lengths to the
cost and storage. Lookup is deliberately linear. A packed representation would
still owe endpoints, signed offsets, orientation, word references/payloads,
lookup metadata, retained intermediates, and output expansion; no packed byte
count or measured allocation benefit is claimed here.

## Generic witness, and the BWT obstruction

For arbitrary labelled permutations, the reflection `p(x)=n-1-x` with every
source emitting byte `0` has one signed band. Every translation-only equal-word
band is a singleton because adjacent destinations differ by `-1`, so exactly
`n` translation bands are necessary. The checker witnesses this for
`n=2,4,8,16,32,64`. This is a structural witness, not an orbit contraction:
it reduces no visits and supplies no consumer or paid-constructor timing.

**Equal-word order theorem.** Let `p=FL` be the inverse stable rank permutation
of any last column `L`, and let its source label be `F[x]=L[p(x)]`. For any
`x<y`, if the first `k` emitted bytes from `x` and `y` are identical, then
`p^k(x)<p^k(y)` for every `k>=1`.

Proof: stable sorting places equal-byte rows in their original row order, so
`F[x]=F[y]` and `x<y` imply `p(x)<p(y)`. Apply this implication successively to
the equal labels at each pair of intermediate rows. This uses no assumption of
a single cycle, aperiodicity, or a unique sentinel. It holds for every finite
last-column array under stable-rank semantics, including periodic and multicycle
cases. Power zero is identity and also has no genuine reflected interval.

**First-return corollary.** For any anchor set `A`, each anchor returns to the
next anchor on its own cycle. If two anchors emit the same exact return word,
they take the same number `k` of primitive steps because each step emits exactly
one byte. The theorem therefore orders their return destinations. Cycles
disjoint from `A` create no queries. Consequently no non-singleton reflected
band can represent a constant full return word, whether the anchor domain is
stored in original coordinates or compressed by its increasing rank map.

This rules out *all* genuine negative bands, not just the greedy reference's
choice: any such band's first two rows would have equal words but decreasing
destinations. Every signed partition can replace its negative singletons with
positive singletons at the same count. Thus the minimum exact signed and
translation-only band counts are equal for these BWT powers and returns.

The same conclusion survives a globally reversed coordinate order used on both
source and destination: reversing both inequalities preserves equal-word order.
It does not extend to arbitrary, piecewise, or non-order-preserving conjugacies;
those must charge the map in both directions and transported label access.

**Scope is essential.** Dropping labels escapes the theorem: `L=[1,0]` gives
`FL=[1,0]`, one unlabelled reflected band, but `F=[0,1]` forces two exact labelled
bands. Allowing labels to vary within a band, reconstructing them from a separate
structure, changing source-word semantics, or emitting a variable number of
bytes per primitive step changes the contract. The proof does not exclude those
mechanisms. Nor does it lower-bound construction time, output traffic, or the
cost of every coordinate transformation. Existing contraction witnesses and
frozen STOPs remain unchanged.

## Reproducible evidence and disposition

The [registration](../../../research/permutation-product-probes/signed-band-composition/registration.md)
was committed before implementation and data at `2ea7a73fdcbb10c472cc42d139a38d044b28ebc1`.
Code and [raw output](../../../research/permutation-product-probes/signed-band-composition/data/finite.json)
are pinned at `7e32a391c0cff9da5349aaf359e248460a8aa1dd`.
Raw output SHA-256:
`b775b32902c7d5a6fa64c75c45168f46ab1329e4265ebcfaca3ea6d5000c30fb`.

- All **149,828** permutation-pair/binary-labelling cases through `n=4` reproduce
  exact composition and the endpoint-count formula; **13,824** resulting bands
  are non-singleton reflections.
- All **2,372** pairs of singleton-oriented permutations through `n=3` pass,
  plus a non-singleton reflection fixture with non-palindromic and empty words.
- **1,602** binary last columns through `n=8` and ternary columns through `n=6`
  yield **19,202** powers (`k=1..2n`), **120,006** exact row destinations/words:
  equal-word order holds and signed/translation partitions agree throughout.
- Every nonempty anchor subset through binary `n=6` and ternary `n=5` yields
  **14,301** return maps, **37,869** anchor queries, and **38,862** original-cycle
  checks, with exact next-anchor order, bijectivity and equal-word order.
- All **12** malformed cover, image, sign, coordinate and byte-word fixtures
  are rejected. **Zero failures.** The bounded run used **4.347 CPU seconds** and
  **12,032 KiB** peak RSS on this Linux execution environment. These are checker
  resource observations, not algorithm-performance measurements.

Reproduce with
`python3 research/permutation-product-probes/signed-band-composition/check.py`.
The checker enforces its frozen 600-second CPU and 512-MiB address-space caps.
The tiny exhaustive panels intentionally overlap in last-column values; counts
are test cases, not claims of distinct texts or a real workload sample.

The generic reference and order theorem are reusable immediately. Under the
registered stopping rule, original-coordinate reflected equal-word BWT bands
have no further compression lever to pursue. A future concrete nonconstant-label
or coordinate-adapter proposal should first demonstrate its paid mapping/label
mechanism; this receipt creates no new claim, timing study, hardware request,
catalogue valuation, or production adoption obligation.
