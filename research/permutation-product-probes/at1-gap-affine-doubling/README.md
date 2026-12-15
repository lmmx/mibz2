# Direct gap doubling: affine labels still require linear storage

**Result:** exact chain endpoints, next heads, source memberships and absolute
positions from run records are implemented, but this complete piecewise map is
not an O(r)-space replacement for sparse marked gap contraction. A valid
primitive family with two BWT runs forces Ω(n) contiguous affine distance
pieces. Its obstruction applies even if the eventual query asks for one head.
It does not rule out a constructor that retains only the requested marks.

The two arms and the extracted direct gap reference agree with scalar ψ on
**61,837 primitive words**: 32,476 binary words of lengths 1–14, and 29,361
ternary words of lengths 1–9. `census.tsv` retains every word's exact counts;
`results.json` retains sums by length, maxima, family rows and the detailed
trace. No elapsed-time or target-machine performance claim is made.

## Input and exact operations

`check.py` takes maximal byte-symbol run pairs, a primary row and selected
original run heads. It rejects nonpositive/nonmaximal runs, bad primary/selected
rows, and non-single-cycle inputs. The claimed mathematical domain is a
primitive cyclic BWT; periodic multi-cycle inputs need a separate root policy.
All coordinates precede RLE1 decoding.

Let a run have start h, width w and stable bucket position e=LF(h). Construct
exactly the partial translation [e+1,e+w) → [h+1,h+w). Its inverse is the reverse
partial map. The deleted edges are e → h; the heads are all linear run starts,
including rank zero. Merely testing ψ(x−1)+1=ψ(x) would admit accidental
adjacency across different F symbols and is not the same partial map.

For a row x, a stopped forward state contains its current row and number of
interior edges crossed. A terminal stays at itself with zero further duration.
A round composes each unfinished interval with the current partition at its
image, splitting at image boundaries. For a completed state (e,d), a head's
span is d+1 and its immediate next head is ψ(e). The reverse stopped state at
b−1 returns its actual head h and offset j. The primary's reverse state fixes
SA[h] to −j modulo n; one r-node weighted lap gives every absolute head sample.
This is a next-head computation, not a position lookup mislabeled as one.

A piece stores target a*x+b (a is zero or one), distance s*x+t and a done bit.
The constant arm requires s=0. The affine arm permits any integer s. Adjacent
pieces merge only if both functions agree at both endpoints of both pieces.
Those endpoint tests suffice because the functions are affine. Singleton
pieces can adopt a neighbouring slope. Inductively each composition is the
same stopped partial orbit, with durations added; finishing both maps therefore
proves the returned tuples. The scalar oracle materializes ψ only for checking.

Source coordinates obey **SA[b−1]=(SA[h]+j) mod n**. The primary can be inside
a chain, so literal unmodded addition is not generally valid. Cutting at the
primary would change the chain contract. Rank zero has no ordinary Φ source.
The checker prints a separate scalar true-copy prefix; a chart's span does not
certify its terminal byte. No copy scheduling or readiness claim is made.

## The required trace

For `abcabcxabcabcy`, runs are `(y,1),(x,1),(c,2),(a,4),(b,4),(c,2)`, primary 0.
The selected head b=1 returns `(span,next_head,source_head,source_offset,SA)` =
**(7,0,0,0,7)**. Its rows are `[1,5,9,3,7,11,13]`; only **six** bytes match the
source at 0. The full head spans in row order are `[1,7,3,1,1,1]`.

Both doubling arms take 15 forward and 13 reverse interval intersections,
60 old-piece visits, then six weighted head hops. The direct gap reference
performs ten contractions (b=4, s=2, K=4), settling four unit paths without
navigation. Scalar acquisition visits fourteen rows for positions and fourteen
for all chain boundaries; these are separate reference passes, not a required
constructor bill. The selected chain alone contains seven rows.

## Constant-label obstruction and its affine rescue

For T=a^(n−1)b, r=2 and ψ(x)=x+1 modulo n. All nonzero rows lie in the one
long chain. Their reverse offsets are x−1 and their forward remaining durations
are n−1−x. A constant-duration representation therefore needs one piece per
nonzero row, although the two functions are each affine. At n=2048 the two
constant maps finish with 4,095 pieces and cost 4,112 intersections. The affine
arm finishes with four pieces and costs 52 intersections. The scalar gap
reference costs 2,047 contractions; its long unit-port phase is precisely the
kind the 09:45 note proposes batching. Affine doubling rescues this family,
not the whole route.

## A two-run counterexample even for affine distances

For m≥2 let **T_m=a^m b a^(m−1)b**, n=2m+1. Its cyclic BWT is
**L=b^2 a^(2m−1)** and ψ(x)=x+2 modulo n. Since gcd(2,n)=1, this is one cycle
and T_m is primitive. H={0,2}; row zero is a unit path and every other row is
on the chain headed at 2.

The reverse offset for x∈[1,2m] is

    j(x) = (m+1)(x−2) mod (2m+1).

Explicitly j(2k)=k−1 and j(2k+1)=m+k. Consecutive differences alternate
−m and m+1. No interval of three consecutive nonzero rows is affine, even
with arbitrary integer slope. Thus any contiguous affine representation of
**the full membership map** requires at least m=Ω(n) pieces. This is a
representation lower bound, not merely a slow implementation. The forward
remaining-distance map has the same alternating obstruction. The checker
obtains exactly n+1 final pieces across the two affine maps.

At m=1024 (n=2049, r=2), constant/affine doubling both execute 8,204
intersections; final pieces are 4,098/2,050. The direct gap reference has
2,048 contractions, all strict cuts in one same-winner phase. A batched phase
could remove its row-scale work without ever representing j(x) for every x.
Indeed the requested source for head 2 is just row 1, with offset m: the
counterexample itself has an O(1) arithmetic answer. It proves why sparse marks
must not be silently replaced by a complete row-coordinate index.

## Exact finite comparison

These units are intentionally separate: a direct gap tail contraction, a
piecewise-map intersection, and a scalar ψ hop have different memory/branch
costs. Intersections exclude done-piece copies, binary searches, merging,
preprocessing, output queries and ranking.

| Panel | Σn | Σr | Direct gap contractions | Constant intersections (both maps) | Affine intersections (both maps) |
|---|---:|---:|---:|---:|---:|
| Primitive binary, n≤14 | 422,556 | 215,658 | 293,365 | 583,058 | 569,621 |
| Primitive ternary, n≤9 | 249,783 | 166,123 | 134,640 | 212,614 | 209,440 |
| Fibonacci word, n=1,597 | 1,597 | 2 | 28 | 6,396 | 6,396 |
| Binary de Bruijn order 9 | 512 | 466 | 88 | 102 | 102 |
| a^2047 b | 2,048 | 2 | 2,047 | 4,112 | 52 |
| T_1024 | 2,049 | 2 | 2,048 | 8,204 | 8,204 |

The Fibonacci affine maps finish with 1,222 pieces; the direct gap reference
needs only 28 contractions and thirteen strict phases. Together with the
explicit proof, this rules out paying for a complete affine distance table as
a generic cheap substitute for sparse source marks.

Preprocessing uses two run-input scans, r stable symbol-bucket writes and 2r
gap-map record visits. Alphabet sorting has at most 256 items. The implementation
also builds O(r) head/query tables. Each round visits every old piece and does
one binary predecessor lookup per intersection (O(log P), not a unit-cost move
structure), plus coalescing and output allocation. Peak interval counts and
round counts are recorded. Persistent and peak Python object bytes are unpriced.
After contraction the baseline queries all r heads and performs r dependent
weighted hops even for a singleton S. The source queries are only those in S. Unselected-head endpoint queries,
rank hops and spans are separate fields (five, five and seven respectively
for the selected seven-row trace).
The ledger reports short-chain endpoint queries, rank hops and represented rows
using an explicit threshold of 8. It does **not** pretend to attribute a mixed
interval operation to one short chain. No selectivity bound is established.

The published scalar **full ψ interval induction** figure 1.68r and Open's
2.67M thick-strip count are external Wikidata results, not measurements from
this checker. The 09:45 direct gap census is 1.413r, not the ten-step trace
scaled up. This contribution neither reruns that census nor ports Open; the
Open strip and marked-position adapters are separate peer investigations.
T_{k,L} has no definition in the supplied source, so that named family remains
unmeasured. T_m above is explicitly defined and is not a substitution for it.

## Reproduce

From the repository root:

```sh
python3 research/permutation-product-probes/at1-gap-affine-doubling/check.py --runs '[["y",1],["x",1],["c",2],["a",4],["b",4],["c",2]]' --primary 0 --selected '[1]'
python3 -m unittest discover -s research/permutation-product-probes/at1-gap-affine-doubling -p test_check.py -v
python3 research/permutation-product-probes/at1-gap-affine-doubling/check.py --census --output /tmp/at1-results.json --rows-output /tmp/at1-census.tsv
cmp /tmp/at1-results.json research/permutation-product-probes/at1-gap-affine-doubling/results.json
cmp /tmp/at1-census.tsv research/permutation-product-probes/at1-gap-affine-doubling/census.tsv
```

`gap_reference.py` extracts the **unmodified** `charts` and `paths` functions
from `026d55c0783345c6e8e6f6df48f21b50cfdf0a8a`, under
`docs/journal/2026-12-08-routing-and-spelling/selective_phi/`. The exact tuple
checks include the requested primary/source marks. Its list indexing and
explicit mark lists model the proof, not the constant-time implementation.
Closest prior, scope and pre-data rules are in `INVESTIGATION.md`.

Disposition: completed scoped counterexample and executable baseline. Preserve
sparse marks for the next unit-port batching test described in the existing
09:45 gap-contraction note. No new queue, production implementation or speed
claim follows from this result.
