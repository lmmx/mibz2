# What one queue order can buy for two return maps

**STOP for two complete, separately charged interval programs.** Fix
the source row order. Even if the output queues can be chosen for
free, the first and second returns together need **14,373,214**
pieces on the 233 Wikidata Open blocks at the observed queue counts.
The current mixed coordinates use 15,063,245 before word boundaries.
Changing just the order can save at most 690,031 of those pieces.
The decoder currently wires **only the first** return. The second
program would be additional work.

[Checked proof](Crossing.lean) · [original derivation](PROOFS.md) ·
[registration](RECHECK.md) · [reference](src/bounds.rs) ·
[ledger](price.py) · [results](audit/price.txt) ·
[reproduction](#reproduction)

## Counting the overlap exactly

Use a nonempty set of m rows with a fixed linear order. A piece
advances by one source row and one slot in a single output queue.
No wrap, gaps or negative strides. Words, pins, rank epochs, packing
and other obligations can split a piece further. Forget them for
this bound.

Let A be the m−1 **directed** neighbour pairs of the input order.
For any permutation h write hA for both endpoints mapped through h.
Let Q be the internal neighbour pairs of q nonempty queues that
partition the rows. A row appears once, so |Q| = m−q. Write

```text
P(X,Q) = m − |X ∩ Q|
D_Q(h) = P(hA,Q)
D₁(g)  = P(A,gA)
```

Each overlap saves exactly one start. The original D₂ specializes
Q to the lists of retained rows in each terminating L-byte bucket,
in increasing rank. For the two maps f and f∘g let X = fA, Y =
(f∘g)A. Injectivity of f gives |X ∩ Y| = |A ∩ gA| = m−D₁(g).
Set d = D₁(g), p = D_Q(f), r = D_Q(f∘g). Inclusion-exclusion gives

```text
p + r = d + q + |(X ∩ Y) ∖ Q| + |Q ∖ (X ∪ Y)|
r     = d + p − 1 − |X ∖ (Y ∪ Q)| − |(Y ∩ Q) ∖ X|
```

The second line recovers [the earlier upper bound](PROOFS.md).
The first explains why the large piece count cannot be engineered
away in a common chart. Each lost shared neighbour and each queue
slot used by neither map cost one more piece. Since p,r ≥ q,

```text
          p + r ≥ q + max(q,d)
if p ≤ B  then r ≥ max(q, q + max(q,d) − B)
```

**Optimal order.** With free membership this minimum is exact.
If d ≥ q, keep all m−d common adjacencies and any d−q more
from X. Otherwise choose m−q common adjacencies. In each case
Q is a subset of the path X, hence cutting that path at the missing
adjacencies gives exactly q queues, with isolated vertices allowed.
It yields p = q and r = max(q,d). Exchanging the roles gives
the other endpoint. Even one completely unrestricted list costs
at least 1+d jointly. The same argument applies to successive powers
or to arbitrary f,g. For powers i and j use g equal to the power j−i
and keep the same input order.

**Fixed byte membership.** A common adjacency that crosses an
L-byte boundary must be lost. If there are c such pairs, the
joint minimum is at least d+q+c. It is also at least the sum of
the two run counts of the output byte labels in the two orders.
Take the maximum of these bounds and the unrestricted one, per
block. This is a lower bound for arbitrary within-bucket order.
A fixed stable queue does not gain from permuting whole buckets.
The exact unrestricted minimum need not be attainable under labels.

**Separate orders.** For charts Q,R with q,s queues, the conversion
has m−|Q∩R| unit-stride pieces. Applying the identity twice gives

```text
D_Q(f) + (m − |Q ∩ R|) + D_R(f∘g) ≥ d + q + s
```

This charges a conversion only if it really uses this representation.
With free unrelated coordinates both maps could use one piece.
For L = (3,2,0,1), S all rows, Ψ = (2,3,1,0) has d = 3.
Choosing the image of each path as its own queue takes two pieces
in total. The shared minimum is four and the conversion costs three.
In particular **the square alone has no such d-sized floor**.
For L = (1,0,0,1) with all rows, fixed byte membership forces a
cost of six against the free two-queue optimum of five.

[Crossing.lean](Crossing.lean) proves the identities, lower and
upper bounds, attainment by a subset of the image path, conversion,
cap and charged inequality. It imports LeanBwt.Cost and
LeanBwt.LiteralMonotone. Its finite sets model directed pairs.
The identification of a cut path with a queue cover is the elementary
argument above. [orders.py](orders.py) enumerates all cuts and
permutations through six rows, normalizing f to the identity by
relabeling after size four. It also checks every pair of queue
orders through four rows. [3,019,369 common and 3,075,625 separate
checks](audit/orders.txt), including counterexamples.

## Apply the theorem to the actual retained rows

Take f = g = Ψₘ before RLE1 edits. The reference forms A, gA and
the pullback of Q by f. It verifies both exact slack counts against
independent scans of the powers on every included block. Sum the
per-block minima. In the table **free** keeps the observed number
of nonempty byte queues but frees both membership and order.
**Fixed** is the stronger lower bound with byte membership forced.
The last two columns count actual queue runs of the two maps
ignoring word cuts. They are mathematical counts, not production
band totals.

| Open sample | m | q | d | Free | Fixed | p | r |
|---|---:|---:|---:|---:|---:|---:|---:|
| First 117 | 13,042,101 | 10,002 | 7,241,333 | 7,251,335 | 7,286,386 | 283,383 | 7,295,252 |
| Held 116 | 13,525,480 | 10,022 | 7,111,857 | 7,121,879 | 7,160,623 | 314,571 | 7,170,039 |
| Wikidata x1 | 26,567,581 | 20,024 | 14,353,190 | 14,373,214 | 14,447,009 | 597,954 | 14,465,291 |
| Joined prefix, 1,446 | 295,561,714 | 139,319 | 166,391,266 | 166,530,585 | 167,523,031 | 6,613,940 | 168,003,061 |

On x1, the lost common adjacencies are 116,984 and unused queue
adjacencies 573,047. The upper-bound slack is 480,737 + 4,883.
Production used 827,858 bands (3,553 per block on average),
including implementation boundaries. If a proposed first map
fits within that **aggregate** count, the square still needs at
least 13,545,356 pieces. With the actual stable order, the first
map's structural count p gives the stronger 13,775,260 floor.

## Exactly which constructor fails the price test

The family under test must meet all of these conditions.

* The same m stock retained rows and source order are used.
  Both complete maps Ψₘ and Ψₘ² are represented in a common
  order by forward unit-stride intervals, or a change of order
  is explicitly materialized by such intervals.
* Each map's pieces are paid separately, even where their source
  spans overlap. Apply a common charge β per piece. The same
  charge applies to an explicit conversion if present.
* Readout still visits one link and issues one command for each
  one or two old commands. Credit at most one dependent visit
  and one short issue per disjoint pair. There is no separate
  smaller-graph speedup, LONG deletion, output page saving, CRC
  change or improvement to the upstream work in this comparison.

Let J = Σ floor(mᵢ/2) = 13,283,735 per x1, H the joint piece
floor, C the old wiring in ns and G the required net saving in ns.
Even charging zero for discovery, selection, word formation,
row stores, edit transport, memory, verification and fallback
overhead, the condition for advancement is

```text
β H + G ≤ C + J (chase + spelling saved per pair)
```

The old wiring is credited in full, including row and band work.
J even allows pairs across protected positions and incompatible
words. The model's current **3.76 ns per wired band** is a
conditional comparator. It is not a machine-independent minimum
cost to encode an interval.

Use the [0.5.35 fresh direct model](../../cost-map/plan.py) once
for all panels. The 146.807118 ms baseline, worker conversion
0.104066 and overlap 0.1641 imply 50.629522 core-ms for a 3%
change and 723.390429 for 10 GB/s (83.8800784 ms).
Use chase 1.605104 ns, [physical short-command control](../../explorations/long-visit-residual/pmu-i9/readback/extras.txt)
3.00 cycles at 4.881 GHz, and the older 2.032810 ns residual
as sensitivity. Keep the rest of the original wall charge.
No independent gain from 14.1 ns LONG slopes or page reuse.

| Wikidata x4, core-ms | Short control | Full residual sensitivity |
|---|---:|---:|
| Old wire credited | 53.250 | 53.250 |
| Largest paired readout credit | 117.945 | 193.300 |
| Left to spend for 3% | 120.565 | 195.920 |
| Free-order floor priced at 3.76 | 216.173 | 216.173 |
| Deficit before any other new costs | **95.608** | **20.253** |

The allowed price per piece is **2.097 / 3.408 ns**.
Granting one unrestricted queue per block instead gives 2.100 /
3.412. The held 116 alone allow 2.159 / 3.505, the joined
direct sample 1.980 / 3.239. Those transfer screens use the
same target saving per original row as the primary call. They
are not wall-time claims about a different corpus. At 10 GB/s
the paired readout and old wiring together cannot pay G even if
β = 0. [All terms and alternatives](audit/price.txt).

The exact result is a descriptor **count**. The economic STOP is
conditional on the representation, its price and the credited
work. A product alone, a sparse subset, a changed source order,
a different retained set, shared descriptors billed once, a
non-unit-stride operation or a free implicit chart change is outside
this STOP. In particular, deleting *all* chase and short issues
as well as all wiring would leave 234.312 core-ms, above 216.173.
The two-command restriction matters. No unpriced decoder is
claimed impossible and no constructor is proposed here.

## Where partial choices escape

The original P5 gate asks for at least 25% of m at an average of
at least eight rows per paid operation. An average over all bands
cannot falsify it. Separate two interpretations of selection
using the same [recorded split counts](src/bounds.rs).

For each literal D₂-word band, split at every skipped row rank and
every change of target band. An item has width w and cost b pieces.
Selecting the intact source band incurs every split. Free fragment
selection treats each resulting piece as a separate item of cost
one. Both relaxations allow overlaps of consecutive contractions,
pins, dictionary pressure and discovery to be ignored, so the
coverage numbers are upper bounds on licensable deletions.

For any admissible choice T, Σₜ(w−8b) ≥ 0. Thus for every λ ≥ 0

```text
Σₜ w ≤ Σₐₗₗ max(0, w + λ(w−8b))
```

[price.py](price.py) sorts by w/b, fills to the crossing of 8 and
uses λ = w/(8b−w) of the crossing item. It verifies the fractional
certificate exactly. For b = 1, the top k widths maximize coverage
at each integer cost k. The longest feasible prefix is then exact
in the relaxed problem.

| Sample | Intact source upper bound | Individual pieces, free selection |
|---|---:|---:|
| Train | 2.112% | 24.768% |
| Held | **1.588%** | **27.416%** |
| Wikidata x1 | 1.849% | 26.116% |
| Joined prefix, direct | 0.751% | 16.029% |

For held data λ = 4 gives at most 214,719 rows for intact bands.
The relaxed pieces permit 3,708,147 rows. This distinction limits
the old STOP to intact bounded-split selection and the explicitly
tested full-map families. The relaxed result does not demonstrate
a constructible subset. No new constructor was designed or timed.

## Reproduction and corrections to the earlier record

Keep [the original inputs and decisions](PLAN.md) and the two
published result files unchanged. This section supersedes their
interpretation where stated.

1. **The chunks are not separate streams.** At
   0a977df9b5c6e617f80e45587b33939903bf2480 the old driver started
   a fresh Scanner per chunk and treated any scanner error as end of
   input. The original c00 and c01 invocation and c00 by itself both
   reproduce [the exact same bytes](results-distinct.txt). Only
   c00 begins with BZh9. There were 437 complete blocks in that
   result, 229 passing n ≥ 4m. The earlier 229-block sample is
   valid as a c00 prefix only.
2. **Verify the registered prefix.** [prepare.py](prepare.py)
   checks offsets and SHA-256 for c00..c03 from
   [the dated manifest](../../../bench/wikidata-distinct.json).
   [routes.sh](routes.sh) appends them in order and uses the pinned
   `cut` example to close every complete block, including three
   spanning chunk seams. The partial block at the end is outside
   the input. [Manifest and stream digests](audit/manifest).
   The repaired scanner must reach Done. Other errors fail.
   This is the first 128 MiB, not the full eight-chunk benchmark.
3. **Observe the actual route.** A disposable export of
   610c183906316c6a91ebaf161859529d5e492fcb invokes the compact
   direct planner and direct finish per scanned block. Observe
   `try_program` successes and actual m, band count and mark.
   Every CRC and block boundary must match. Separately reconstruct
   each block by the plain inverse and RLE1, compare length and CRC
   and verify the marked retained tour against the plain bytes.
   Compare separately materialized quotient words and successor
   links against that tour byte for byte. Earlier code compared
   hashes. The measured quotient actually retains **Sₙₗ ∪ {mark}**.
   This adds 28 literal pins on x1 and 321 on the joined direct
   prefix. The single-orbit test is explicit and all included
   blocks passed. General multicycle equivalence is not inferred.

| Input | Blocks | n ≥ 4m | Program captured | Bypass | Decoded bytes |
|---|---:|---:|---:|---:|---:|
| Wikidata | 431 | 231 | 233 | 198 | 209,700,196 |
| Joined c00..c03 | 1,833 | 1,209 | 1,446 | 387 | 1,330,200,000 |

All shape-positive blocks here were direct captures. Every bypass
gets zero credit. The x1 scanner and route rows agree individually
with [the stock map](../../cost-map/results/block-costs.tsv)
including n, output sizes, flags and wired bands.

4. **Equal flat words.** At powers 2, 4, 8 the original prefilter
   combined subword hashes, imposing an extra cut constraint.
   For L = (1,0,0,0,0), S = (0,1,3,4) the first two rows emit
   `0 | 00` and `00 | 0` in two returns. The same bytes occur
   at different cuts. Check length then compare all bytes across
   cuts. Keep the old hash solely as a false-negative counter.
   [The checked theorem](Crossing.lean) uses the word of the
   arrival row in LeanBwt.FirstReturn, whose inverse convention
   matters. It follows the ground walk through concatenation and
   uses stable LF order. No assumption of equal internal lengths.

| Adjacent comparisons summed over powers 1, 2, 4, 8 | Old filter | Missed | Exact equal | Reversals |
|---|---:|---:|---:|---:|
| Wikidata direct | 73,977,376 | 41,700 | 74,019,076 | 0 |
| Archived 229, c00 only | 122,292,930 | 124,690 | 122,417,620 | 0 |
| Joined shape | 648,670,463 | 661,135 | 649,331,598 | 0 |
| Joined direct | 795,640,353 | 823,610 | 796,463,963 | 0 |

The earlier Wikidata prose summed its raw four rows 100,000
too high. The corrected total for the old two samples is
196,436,696. The joined panels include the c00 sample and must
not be added to it. The raw D₁, D₂ and descent counts are
independent of this filter. Equal-word refinements at higher
powers can change. A first divergence of individual returns is a
statement about cuts, not necessarily a byte mismatch.

### Commands

From this directory run `bash replay.sh` for the immutable checksums,
small exhaustive tests, Lean proof and ledger. Run
`bash replay.sh --live` with Rust 1.99.1, the project Lean
toolchain, Python 3.11+, xz, `corpora/wikidata.bz2` and the
manifest's four chunks in `target/distinct-chunks` (or supply an
absolute `CHUNKS` path). It regenerates both panels and checks
all rows and split histograms against [the archive](audit/).
The `cut` scan logs the expected truncation at block 1833 of the
raw prefix before generating the complete stream. The closed
stream must have no errors. `bash archive.sh` optionally repeats
the original input bug, requiring the earlier PR commit.

The raw `.route` columns are block, start bit, end bit, CRC,
length, captured m, bands and mark. For a bypass the final three
are zero. `.rows` has a header. Its m is the mathematical retained
count even on a bypass, with `stock` indicating a capture.
`.splits.xz` expands to split index, kind, width, piece count
and multiplicity. No timers, hardware requests or decoder changes.
All numerical forecasts are conditional on the one price model.
The [old draft](EqualWordMonotone.lean.txt) is historical.
The executable proof is [Crossing.lean](Crossing.lean).
