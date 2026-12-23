# One cut per queue for descending literal chains

## Pre-data contract, 23 December 2026

Investigation `grothendieckian-synthesis--monotone-tier-cascades`, form (d).
Base 0164e72d0a7fc7e0924d649e4dd2917b80239f30. Can one threshold on
a sorted literal stream certify the domain of recursive composition,
while a static mixed-radix vocabulary replaces online interning?

* Sources at base are `research/lean-bwt/LeanBwt/LiteralMonotone.lean`,
  `docs/journal/2026-12-22-psi-closure-decay.md` §§2,6,
  `docs/journal/2026-12-19-atlas-paper-pricing.md`,
  `docs/journal/2026-12-20-{decoder-algebra,bulk-operation-synthesis,cegis-superoptimisation-and-lean-costs}.md`,
  `docs/site/stages/wiring.md` and `research/cost-map/{plan.py,results/block-costs.tsv}`.
  Also #3869 at 639d5fec7c7496935415424a232991ac8d7cdfd9,
  `docs/journal/2026-12-21-drop-composition.md`.
* Compare ordinary Open visits to ordered tiers of 12, 16, 24, 32, 48,
  64 most frequent literal labels on the first 117 Open blocks. Try
  all contiguous partitions in ascending and descending byte order
  into two through five nonempty tiers with product of (size + 1)
  at most 4096. Protect mark and 15 spaced anchors. Search by exact
  adjacent-pair counts, then count actual queue and table work for
  the best coverage per depth (ties by smaller table then enumeration).
  Validate unchanged on last 116. No per-block policy fit.
* Compare every selected program to the finite n-byte plain tour,
  RLE1 output and BZIP2 block CRC on all 233 Open blocks, canonical
  `bench/wikidata.json` SHA-256. Check all binary columns up to 8 and
  every primary with small alphabets and short retained-run limits,
  including multiple cycles, errors, clipped words and refusal.
  Reject on any mismatch. Keep all failed conjectures. The other 198
  blocks stay on the original path. No changes before Open admission.
* Screen only. For 99.13 ms S* from §1 take the §6.5 linear 1.39 ns
  chase and at most the working hypothesis 0.52 ns short spell per
  removed visit. No credit for wiring, induction, settlement, output
  or CRC. Charge 0.104 × 4 × 0.8359 wall ms per CPU ms ×1 saved across
  stages. Report the necessary constructor budget for 3% wall, and a
  sensitivity at the prior patch's gather-and-blend increment
  (0.097 ns per retained row / 0.1979 gathered fraction) plus explicit
  split and storage costs. Never treat these transfers as measurements.
  Only a held-out projected 3% with all charges and exact semantics
  can justify an engineering probe. Report unknown costs as such.
* Up to 40 minutes local research, no workstation spend, production
  edits, target-machine claims or adoption. A negative price ends this
  implementation. Preserve the laws, exact counterexamples, executable
  reference, counts and one delta under ordinary gates.

## Refinement after a212e8bcc, before order search

All four held-out coverage winners miss even with no charge beyond
the transferred gather price. A lower split cost alone cannot rescue
those four. One remaining lever is to increase useful merges per
gather. Permit **every** permutation of the same contiguous tiers,
testing the best order on the first 117 under a favourable cost bound.
Different coordinates are used for writing and for testing a target.
A new tier may address several disjoint earlier F intervals. Give
interval acquisition, dispatch, merging adjacent ranges, codebook
access, anchoring, false-target detection and lookup arithmetic for
free. Require a gather for each candidate inside an earlier active
letter's F bucket, even if it turns out to be nonliteral or protected.
Charge the same transported gather rate 0.097 / 0.1979 ns, the explicit
zero-initialisation 4 × 0.006 ns per row and the 17-byte dictionary
copy at 2 × 0.006 ns per byte. These last two use the atlas L1/L2 read
rate symmetrically as a cheap sensitivity. No claim of a machine floor.
Find the maximum over orders by subset recurrence. If even this model
misses the 3% gate on training, end this rescue. Otherwise check the
one training winner on all blocks with actual range cuts and use the
same charges as prices.txt. No second untouched test set is claimed.

## Result

**Exact chain contraction, no paid speed result.** On the 116 held-out
blocks, the five-tier program removes 3,136,001 of 13,525,480 visits
(23.19%). Of those operations, 556,973 absorb an already composed
suffix. Its 3,840 slots represent every permissible phrase. At the
transferred gather price alone it projects to 96.198 ms. Adding the
explicit split, clear and copy charges gives 96.596 ms, above the
96.156 ms gate. This misses before several unpriced costs below.
No kernel or queue entry. No production changes.

### A synthesis rule with an exact score

Write P for forward first return to Open's retained set and W for the
nonempty pre-RLE1 word emitted at each source. The first byte of W(i)
is F(i) in retained-rank order. Preserve the primary and every lane start
as a protected set A. Partition selected **literal labels** into tiers
T₁ through Tₖ, numbered by their construction order. An edge i→j=P(i)
is selected exactly when both ends emit one active literal, j is outside
A and tier(i) > tier(j). This predicate uses original labels.

1. **Partition law.** Selected arcs have in- and out-degree at most one
   and strictly decrease tier. They are paths, even for a permutation
   with multiple cycles. Contract each path to its head. Every cycle
   keeps at least one head and all its protected vertices. The successor
   of a head is P of its last vertex and its word is the concatenation
   in path order. Thus the new function restricted to heads permutes
   them and traverses the original bytes at the original rotation.
2. **Construction law.** Process the tiers in increasing order. The
   complete suffix beginning at j is known before i needs it. If the arc
   is selected, inherit j's final successor and prefix W(i) to j's
   final word. Otherwise keep the old edge. This backward induction
   computes exactly the paths above. A still earlier operation cannot
   have consumed j as an interior vertex since its only predecessor
   is i. No dead-row filter is needed on the walk from a protected
   head. Dead entries do remain in storage. The reference's dead
   bitmap is for checking the paths, never for selecting them.
3. **Vocabulary law.** Assign each label of Tᵣ a distinct digit
   1 through |Tᵣ|, multiplied by the product of (1+|Tₛ|) for s < r.
   Add digits on contraction. The suffix occupies only lower places,
   so there is no carry. Reading nonzero digits high to low recovers
   the exact word. Every descending word fits, including any skipped
   tiers. Code zero means no active word. The complete table needs
   ∏(1+|Tᵣ|) slots including zero. No online pair hashing or interning.
4. **Score law.** Let H[x,y] count original literal-to-literal arcs x→y
   whose target is unprotected. The total number of merged vertices
   is exactly the sum of H over descending pairs. Overlapping pairs
   are supposed to count twice on a three-vertex path. Thus a single
   training histogram scores an entire grammar of programs without
   walking them. Nonliteral positions and protection remain observable
   to the executable constructor. H alone cannot generate links.

The last law is about the size of the quotient. Pricing visits by it
requires a full single tour. The checker compares every predicted
training total, checks each new edge against the old path, then verifies
visits + merges = m on every actual Open block. There is no such
assumption in the byte semantics. For an arbitrary column, repeat the
primary orbit and take exactly n bytes, including a prefix of the last
word if required. Each protected segment between two anchors has the
same total pre-RLE1 length and exact bytes. As in the labelled tower
of `docs/journal/2026-12-05-algebra-of-computational-structures/compatible-cuts-and-equivariant-clocks-synthesis.md`
§2, preserving a concatenation without its duration would not suffice.

### Lifting the test from a row to an interval

For a source literal a, the original successors are strictly increasing
across the literal rows of that F bucket, by
`psi_m_strictMono_on_literal_bucket`. With ascending tiers in byte
order, find the first retained rank of the first byte of a's tier.
Only successors below this bound can be in earlier tiers. For
descending order, use the first rank past the largest byte and the
opposite half-line. This is one partition point per monotone stream.
Intersect with each literal band. The reference binary-searches each
maximal same-literal stretch separately and counts each comparison.
Even then there can be **at most one mixed stretch per active
source byte in a block**, by global monotonicity. The threshold
certifies the range to gather. A gathered edge must still have an
active code and be unprotected. Earlier cold letters, nonliteral
targets and anchors can occur inside that range.

This changes #3869's target-final test to an interval restriction and
replaces its dynamic word lookup by addition. Unlike the literal-pair
patch, the partition can consume a target that itself already skipped
rows. The constructor uses the monotonicity of P only. There is no
requirement that P² stay monotone or that the pieces of a second
induction stay wide. This avoids the fragmentation premise of
`frontier/atlas/products/2026-12-02-nested-return-induction.md`.
No decoder places bytes in advance, unlike the places-first arm of
#3872. All segment orders, assembly, RLE1 and CRC work stay payable.

**Interface.** The required state is the sorted F boundaries, the
original ordered successor streams and literal bands, the dictionary,
anchors and which tiers have final codes. Dropping the thin order loses
P. Merging search states by decoded bytes alone loses the cost of the
next tier. One implementation could process OutQ buckets in tier
order, leaving each bucket's rank order intact. A literal's terminal
byte is its source F byte. A nonliteral may be written by a different
bucket, so any as-yet unwritten target must have an initial inactive
sentinel. Reserve a contiguous code range for this vocabulary and test
that range on gather. Anchors must be excluded even for active codes.
All m cells are written. This proposal assumes no free random access
to OutQ16 chunks.

### Counterexamples and downstream observability

`witnesses.txt` comes from a separate 12,030-case ternary check.
Rows are zero based. Each example uses limit 1, ascending singleton
tiers and just the primary protected.

* L = 100, primary 2. Words [00,1], successors [1,0].
  The lower F target of 1 spells 00. Absorbing it as a single 0 loses
  a byte. This forces the inactive-code test.
* L = 120, primary 2. Words [0,1,2], successors [2,0,1].
  Row 1 has already formed 10. Pairing only the original digit 1
  with its final link produces 21 instead of 210. A suffix code is
  necessary for this order.
* L = 010, primary 0. An unreachable two-cycle loses a vertex,
  but the primary is fixed and still needs three visits. On the same
  column with primary 1 and reverse order, the cycle spells 01.
  Emitting only whole composed words would produce 0101 instead of
  010 (`audit.txt`). This forces the finite byte budget.

The consumer here is bounded forward traversal followed by unchanged
scalar RLE1 and CRC-32/BZIP2. Exact pre-RLE1 bytes preserve every count
byte across joins, errors including an unfinished count, the block CRC
and therefore the stream's ordered CRC combination. The original
input parser, malformed header checks, Open admission and non-Open arms
are unchanged. The reference tests forced capacity refusal against
the plain tour and flips the expected CRC in all successful binary
cases. The full corpus is checked against the header and the
independent uncontracted ground tour. This does not verify the shipped
Rust worker or reproduce malformed compressed-stream parsing.

Only a head has the quotient permutation contract. In particular the
unchanged `src/open/interval_rle.rs::edited_length` uses single-hop
coordinates and the old bands. Reusing that observer on patched cells
is unsound. In a decoder, refuse before mutation if the original
observer, XOR/predecessor routes or wide links are required, if actual
dictionary space does not fit beside the link and tag bits, or if
the anchor plan differs. Otherwise use finite forward traversal,
including a bounded repeated orbit on early return. Any decline after
mutation needing the old table must rewire or repeat the plain path
from intact input. The dense checker uses exact unique strings for
slot counts. Production sealing may assign more codes. The screen
generously gives all 233 blocks the new route, with no decline tax.

### Counts, price and failure boundary

For each top-N alphabet, sorted by byte with stable byte-order ties
in frequency selection, the search tries contiguous partitions and
both directions. Cutting a remaining tier of size a+b increases its
factor from 1+a+b to (1+a)(1+b). This proves the capacity pruning safe.
The 51,660 admissible directed partitions split 380 / 4,984 / 17,106 /
29,190 across depths 2–5. `audit.txt` gives all four exact winners.
`rows.tsv` records all 932 block-program checks. `prices.txt` keeps
the fitted, held-out and pooled results separate. Each split rate is
extrapolated to the same 26,567,581 visits per copy.

| tiers | held-out merges | chained | probes | mixed stretches | projected ms |
|---|---:|---:|---:|---:|---:|
| 2 | 2,185,198 | 0 | 2,332,181 | 1,219 | 97.391 |
| 3 | 2,880,804 | 281,550 | 3,065,669 | 1,556 | 96.797 |
| 4 | 3,109,946 | 468,887 | 3,408,614 | 1,594 | 96.616 |
| 5 | 3,136,001 | 556,973 | 3,461,443 | 1,460 | 96.596 |

For depth five, 22,626 candidate stretches, 151,432 partition
comparisons, 3,461,443 gathers and checks, 3,136,001 combines.
The 4m-byte links still hold all entries. Add 4m bytes of clear,
four bytes per probe, 65,280 bytes of template per block copied
into an inline/lens extension of the same size, plus static tier and
digit metadata (256 bytes and 512 bytes with u8 tiers and u16 digits).
This template can be generated offline. At most five live thresholds
and sixteen anchor ranks add 84 bytes of u32 coordinates. Counting
both the immutable and copied templates matters. Existing assembly
and CRC buffers are unchanged. Reference-only allocations include
a dense n-entry ground map, full row ranks and text, m-entry next,
code and dead arrays, heap words and a uniqueness set. These are
verification oracles, not a proposed production memory bill.

Use 1.024 ns per split comparison and 8.65 ns per mixed stretch as
sensitivities from atlas L1-hop and wire-band prices. Clear and copy
are priced as in the order refinement. `price.py` applies
`plan.py::apply_composition_overlap`. The band and L1 charges are
illustrative, not marginal measurements. At 0.442850 ns gross per
held-out row, 0.120946 ns can be spent to clear 3%. A probe would
need to cost ≤0.473 ns even with everything else free, or ≤0.304 ns
with the listed charges, against the transferred 0.490 ns. Unpriced
costs include threshold extraction (the reference binary searches
F once per tier), per-bucket dispatch, actual queue splits, tier and
anchor tests, code remapping, dictionary pressure, changes to lane
balance, allocating space and any fallback work. No claim of measured
speed or an unconditional bound. The transported price can change.

**Refinement.** For fixed tiers define value(a,b) as 1.91 times
the training merges from a into b less (970/1979) times the probes
into all F buckets of active letters of b. The original-arc score
law makes this independent of all other tiers. For subset S, remove
the last tier a. Its contribution is exactly the sum over b in S
except a. Maximising this plus best(S minus a), with best(empty)=0,
is exact by induction. `orders.rs` uses integer arithmetic and then
subtracts clear and copy. This covers 1,972,004 orders and grants
free cuts around every cold letter. Even the best training rate
0.31130748 ns misses 0.321904 required (`orders.txt`). The optimum
uses 3,600 slots, 3,152,499 merges and 3,187,280 probes. End the
rescue under its rule. Only a different acquisition cost, storage
strategy or vocabulary would change this conditional obstruction.

## Reproduction

Freezes 8ca55d360 and e7643bf76, first census a212e8bcc. From the
repository root with Rust 1.99.1, Python 3.11+ and the checked corpus
(SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`,
assembled with `bench/wikidata.py build` and the bench-data windows).

```sh
set -eu
p=research/synthesis/monotone-tier-cascades
cargo build --release --example windows
rustc --edition 2021 -O --extern mibz2=target/release/deps/libmibz2.rlib \
  -L dependency=target/release/deps "$p/search.rs" -o target/cascade
rustc --test --edition 2021 -O --extern mibz2=target/release/deps/libmibz2.rlib \
  -L dependency=target/release/deps "$p/search.rs" -o target/witnesses
target/witnesses --nocapture 2>target/witnesses.txt
target/cascade >target/rows.tsv 2>target/audit.txt
target/cascade --orders >/dev/null 2>target/orders.txt
python3 "$p/price.py" >target/prices.txt
for f in witnesses.txt rows.tsv audit.txt orders.txt prices.txt
do cmp "$p/$f" "target/$f"
done
```
