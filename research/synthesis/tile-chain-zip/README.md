# Joining wide strips in a quotient of row space

## Freeze, 23 December 2026

Claim `grothendieckian-synthesis--tile-chain-zip`. Form (d), with a paper
screen (b). All input paths relative to mibz2 at
`0164e72d0a7fc7e0924d649e4dd2917b80239f30`.

Can one replace a two-order coordinate merge by bulk equality of sparse
starts, then dispose of intermediate strips while keeping every observation
used to wire and emit the marked tour? Explore direct and bitmap joins,
including conservative partial joins. Exhaust small last columns and marks
through length eight in binary and at least six in ternary, every width
threshold up to three. Refute weaker keys. Compare all retained arrows
and labels with direct stable LF, forward bounded output with plain inverse,
including powers, multiple cycles, mid-word clipping, RLE1 truncation and
CRC rejection. Validate on available real blocks from bench/wikidata.json.
The scope starts at unrandomised L and a valid primary. Keep parsing,
admission, non-Open and resource fallback as in the parent.

Prior pins are research/composition-probes/open-strip-chain-precollapse/
(M1), open-prebuild-node-skip/ in the same directory, the December 20
decoder-algebra, bulk-operation-synthesis and cegis-superoptimisation-and-lean-costs
journals, December 22 ground-up-decoder, docs/site/stages/{pass-1,induction,wiring}.md
and research/cost-map/{plan.py,results/i9-prices.json}. M1 paid more for
discovery than it saved on its VM. The change to test is acquisition
without a two-pointer scan or a second coordinate ordering. No change
to the retained set, no new packet placement or nested return pass.

Before implementation, M1 census predicts 272,487 matches saving 669,031
arena nodes and 545,245 steps per copy, **zero** of 26,567,581 Open visits.
Giving 36% of 43.91 ms construct and 20.4% of 90.46 ms elimination
(10T x4, December 20 atlas hill climb, #3772) yields only
34.26 ms CPU or 2.98 ms wall at 0.104 and 0.1641 overlap. Clearing 3% of
101.13 ms looks unlikely even with free acquisition. Refine against
plan.py and give acquisition budgets, including the more generous case
where all eliminated nodes pay proportionally. Test a second acquisition
or contraction mechanism if the first fails. Count traffic, discovery,
word building, working memory, fallback and unchanged downstream work.
Require a paid overlap-adjusted 3% on the matched parent for any kernel
recommendation. Missing prices stay unknown. No timings, production edits,
adoption, Lean promotion or workstation requests. Stop at the model
obstruction or unresolved price after these variants, within 50 minutes
from lease acquisition and at most one full corpus census plus one repair.

## A partial join is sufficient

Take the LF translation of every eliminated strip i to be
`a_i + d ↦ b_i + d` for `0 ≤ d < w_i`. Keep S, including the primary,
as in `src/open.rs::take_thick`. Keep the thin queue Q sorted by
(byte, original row). This is the same as ordering S by LF image.
The input to the new operation includes both starts, widths, labels
and the two **retained ranks** at each strip boundary. These ranks
count the rows of S before the domain start and of LF(S) before the
image start, respectively.

**Law.** A proposal may return no id, or *any* strip id j, for each i.
Accept only if `b_i = a_j` and `w_i = w_j`. All accepted proposals can
be applied simultaneously in any order. Remove every matched interval
from both axes. For each maximal path keep the head's domain rank, the
tail's image rank, the common width and the reverse string of its labels.
Retain neither the interior coordinates nor any per-path offsets into Q.
Discard closed components. Gaps on either axis are consecutive differences
of its surviving ranks with endpoints 0 and |S|. Q is unchanged.

**Proof.** The two families of intervals are separately disjoint, so
accepted edges form a partial injection. An accepted image has neither
an S row (it is also eliminated domain) nor an LF(S) row (eliminated
image). Thus deletion preserves both retained ranks, *even for a head
and tail separated by other paths*. It can fuse empty-labelled gaps.
On each path the common offset d is transported unchanged. Replacing
its arrows by one arrow removes exactly the common intervals and
preserves the concatenated LF labels, reversed for forward emission.
A closed component contains no S row and no incoming edge from outside.
Iteration from S therefore sees the same next retained row and word.
Partial proposals merely stop this argument at earlier endpoints. This
is why lossy hashing is legal as a source of proposals. False positives
cannot be legal as edges.

In particular no map on all intermediate rows has to be constructed.
In the open-complement exchange, use the image gaps as the extra top
prefix and the domain gaps as the extra bottom prefix. Entering a top
prefix row k starts at LF(Q[k]), and reaching the bottom prefix ends at
a row in S. Right-end induction composes the last two arrows on their
overlapping suffix, concatenating the forward word on the outgoing
arrow before that of the incoming arrow. A common last piece is disjoint
from the prefix and can be removed. Each step shortens the suffix, so
the remaining top-to-bottom permutation is exactly the transfer just
proved. To wire its inverse append L[Q[k]] to each emitted word. That
last byte and the destination Q[k] are essential. Domain ranks alone
still do not meet the B3 wiring observation of the decoder algebra.

The primary is retained even inside a long run. Read forward until
exactly n pre-RLE1 bytes have been taken, clipping the last word. The
n-step bound covers powers and columns with unrelated cycles or a marked
period not dividing n. Feed **one** continuous count state into RLE1.
A fourth equal literal requires a count, including zero or 255, and
consuming it resets the state. An unfinished count fails. Fold the expanded
bytes with CRC-32/BZIP2, initial and final xor all ones. Thus bytes,
count failure and block CRC result agree, and so does the unchanged
ordered stream fold. This is a proof at the labelled-exchange interface.
Header, Huffman errors, legacy randomisation and stream framing stay
outside this transformation.

### Candidate generation and falsification

The smallest direct key is a tile number `floor(a/t)` with t no greater
than the minimum indexed width. Starts in one family are at least t
apart. Bitmap stores one presence bit per tile, its per-word prefix
popcount and a list of strip ids in domain order. Testing the image bit
and taking its exclusive rank selects the only candidate. Dense stores
the id directly. Fold(k) replaces the tile number by its residue modulo
k and keeps only the last writer. Both exact methods have O(s + n/t)
work for s strips, with the bitmap's directory sweep in words. Fold
has O(s + k) work and can leave paths uncontracted. Their proposals
need no pairwise merge and can be made before image order exists.
The reference also generates the no-join Stock control.

[Three witnesses](small.txt) refine that language. In 1000 at primary
0 and t=2, the same width and tile would falsely discard the strip as
a closed component. In 1100 at primary 1 and t=1, exact starts alone
would equate widths one and two. In 0000 at primary 1 and t=3, two
starts share a tile despite the original run being wide. Only the two
fragments split off by a primary can have width below t. Exclude these
from the directory and compare their at most four ordered pairs. A short
strip cannot match a long one. A plain last-writer table remains correct
without this repair, but cannot certify **all** matches.

The reference uses explicit vectors and stable integer data. The operator
could take domain starts directly from Pass 1, plus image starts from byte
bases and per-byte occurrence counts. The retained-rank-only producer
would need the missing absolute image coordinates back. Even when they
are available, the lookup must precede commitment of arena ids. The
implementation's sorted image list and LF array supply reference inputs.
A decoder would reuse the existing bucket order, still paying to construct
it, and would preserve the original records to restart stock on capacity,
word-tape, admission or representation failure before publishing output.
No fast path is proposed for a block already routed away from Open.

**Corollary (reuse).** A previously initialised u16 table may be reused
without clearing, even after a failed block, with a bounds check against
the new strip count before the exact test. For a slot written this block
the last writer agrees. If a slot was not written, no true candidate
could hash there, since a true candidate would have been inserted. Hence
stale contents can add failed probes but cannot change even the **set**
of selected edges. This refinement is for Dense and Fold only. It does
not permit reading uninitialised Rust storage or reusing bitmap prefixes.
The census below uses cleared storage.

## Checked results and cost

Implemented at `65b5ce0f6c2eeb206d3fbd146febe3be59736d1f`. The safe Rust
reference checks the proposed edges against binary search, constructs
the actual two lists, performs induction, compares each retained link
and label with a fresh LF walk and compares the bounded readout byte
for byte with plain Ψ. It compares sink results on every small case
(including malformed columns) and checks the standard 123456789 vector,
zero and 255 counts, truncated count and bad CRC. All five arms pass on
28,803 small marked cases, using Fold(1) and Fold(2) to force collisions.

On the hash-verified benchmark, all 431 block CRCs passed, with 209,700,196
decoded bytes. The real-data sink runs once on the common pre-RLE1 bytes.
The 233 Open blocks run Stock, Bitmap, Dense, Fold(1024), Fold(4096).
Stock agrees with the cost-map per-block counts for visits, strips, nodes
(plus one sentinel here), steps, puts and tape bytes. The rest run plain
inverse as a correctness oracle. For pricing they keep the actual
non-Open path. The all-corpora 10T table also sends all 21 breadth blocks
to non-Open. This implies zero change **if** dispatch is inside Open and
the existing admission and producer stay intact. An eager index built
before admission has no such protection.

[Raw blocks](blocks.csv) and [price trace](screen.txt) cover one copy.
The following are counts, except the last column which is an optimistic
x4 forecast against the 101.13 ms worker stack on the i9-10900K.

| Arm | Candidate checks | Joins | Steps | Puts | Directory bytes moved | Free wall ms |
|---|---:|---:|---:|---:|---:|---:|
| Stock | 0 | 0 | 2,668,970 | 1,647,746 | 0 | 101.130 |
| Bitmap | 466,653 | 272,487 | 2,123,725 | 1,285,185 | 25,183,684 | 98.146 |
| Dense | 466,653 | 272,487 | 2,123,725 | 1,285,185 | 29,232,330 | 98.146 |
| Fold(1024) | 742,016 | 88,667 | 2,511,486 | 1,542,843 | 3,497,268 | 100.218 |
| Fold(4096) | 623,997 | 199,742 | 2,281,691 | 1,390,272 | 4,928,820 | 98.979 |

Both complete joins reproduce M1's step and put counts independently.
Its 31.87 MB of tape is 31,480,390 induction bytes plus 386,233 path
bytes here. There were no short fragments below 16 on this workload.
The tiny counterexample is necessary to see that risk.

### What the new constructor must pay

For a block with s strips, a short exceptions, u=s−a, h joins, c candidate
checks and z directory slots, count the following work **in addition**
to retained-rank arena construction on the survivors.

* Pass 1 keeps all queues and strip records. Supply both starts, both
  retained ranks and the stable image order. At #3772 reuse absolute
  positions and the existing order. Recover ranks by subtracting cumulative
  previous widths on each axis (two sweeps of s, two rank subtractions
  and two width accumulations per strip, fuse with enumeration where
  possible). No thin symbol or bucket sort savings. The reference's
  general sort and per-row oracles serve verification only.
* Dense and Fold clear z u16s, store u ids and read u ids. Bitmap zeros
  z u64s, updates u words, writes u ids, reads z words and writes z u16
  bases, probes u words and reads two u16s on each hit of the bitmap.
  Thus the logical directory traffic is 2z+4u or 18z+26u+4(c−a²).
  Count u shifts/divisions for both insertion and lookup, a² tests of
  short pairs, z+c−a² popcounts for Bitmap, c record validations and
  h accepted links. Only directory traffic is tabulated. Each successful
  or unsuccessful candidate validation additionally needs the proposed
  domain record's start and width (two u32 fields in a packed design).
* Initialise s next ids and s incoming flags, write h of each, test s
  incoming flags, walk the surviving paths and append one byte per
  participating strip. In this census each of the s strips occurs in a
  path, so the walk reads s next ids and s bytes. Store the word in
  reverse traversal order (a further two byte reads and writes per
  swapped pair if reversed in place). Count two s-entry root/exit arrays
  to initialise and scan, two writes per path, and rank reads for each
  surviving head and tail. No charges for skipped closed components
  beyond flag construction and tests. Span includes a longest path of
  41, 11 and 22 for complete, 1024 and 4096 joins, respectively, in
  addition to the sequential elimination chain.
* With narrow ids (s below 65535), 7s bytes cover next, incoming and both
  boundary arrays. Add the multi-byte path payload, four bytes for two
  exceptions and 2z directory bytes (Bitmap 10z+2u). The maximum of
  that sum over blocks is 58,899 B Bitmap, 152,081 B Dense and
  39,695/46,976 B folded. This is a layout budget on top of existing
  strips, image order, arena, tape and output. If ranks cannot reuse
  start slots after discovery, add 8s bytes. Initialised reuse keeps the
  direct table resident between calls. The reference uses larger vectors.
* No change credited to sealing, wiring, 26,567,581 visits, spelling,
  validation, CRC or output allocation, including any effect of changed
  band breaks. If an attempt falls back, charge the attempted prefix
  plus stock, with no credit for the failed reduction. The reference
  has unbounded vectors and demonstrates no fixed-capacity fallback rate.

### Decision

[price.py](price.py) uses plan.py's V6b arena and in-context V6 elimination
rates, holding the other stages at #3772. For default, the nominal saving
in x4 CPU ms is 43.9073 times the fraction of strips removed plus 90.4556
times the fraction of steps removed. For an all-in acquisition cost P in
ns per input strip, subtract `4 × 755021 × P / 10⁶` ms, including all the
additional work above. Multiply the residual by 0.104 and apply plan.py's
0.1641 overlap penalty on positive savings, as frozen for joint Pass 1
and induction. There is no isolated physical price for P. The table sets
P to zero solely as an upper screen for this linear transfer.

**No promotion.** Even complete proposals miss the 98.0961 ms gate by
0.050 ms. Giving the larger fraction of nodes removed as the construction
saving instead yields 98.107 ms. The jcc32 free equivalents are 99.118 and
99.079 ms against 99.066. This difference is below calibration uncertainty.
No physical infeasibility follows. An implementation confined to induction
alone would ordinarily receive zero overlap penalty from plan.py. At zero
penalty the default strip model allows **1.706 ns per original strip** for
all additional work to clear 3% (1.854 ns under node scaling). With free
acquisition the nominal overlap must fall to 0.1501 or below. Break-even
for any positive gain is 11.366 ns per strip. M1's 28.24 ns/strip
discovery on a different VM is context, never transferred as an i9 price.

The new search freedom is to **lose matches while preserving all
observations**, including wiring. It does not require a conflict-free
directory, a coordinate merge, a second induced system, or advance
knowledge of destinations in text order. Replacing the complete directory
by a small lossy one fails even the zero-overlap 3% screen here. Future
use needs a different displaced operation, e.g. avoiding part of the
original producer by reusing its addressing state. No adoption, timing,
formal machine proof, counter claim or change of a previous verdict.

## Reproduce

Run from the root with Python 3 and NumPy (2.3.5 here), rustc 1.99.1.
The pinned bench-data ref was 21f17ee6f953542e4b5af5fb3642739f47c90245.
The reconstruction uses the existing ground-up decoder's bzip2 reader and
requires the exact compressed corpus SHA-256 in bench/wikidata.json.

```sh
git fetch --no-tags origin refs/heads/bench-data
d=research/synthesis/tile-chain-zip
mkdir -p target
python3 "$d/corpus.py" target/tile.blocks
rustc --edition 2021 -O -C overflow-checks=yes "$d/join.rs" -o target/join
target/join > target/small.txt
target/join target/tile.blocks > target/blocks.csv
python3 "$d/price.py" > target/screen.txt
for file in small.txt blocks.csv screen.txt; do cmp "$d/$file" "target/$file" || exit 1; done
```
