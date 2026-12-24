# Union of suffix cuts across mixed Rauzy winners

## Frozen question, 23 December 2026

Investigation grothendieckian-synthesis--suffix-cut-union, form (d).
Can the union of old cut coordinates on both lists discharge a whole
mixed-winner run without new names, a rank oracle or intermediate lists?
Can overlapping reads alone buy 3% of the whole decoder?

Use 0164e72d0a7fc7e0924d649e4dd2917b80239f30 throughout. Use
`src/open/endpoint/out_scratch_flat/retained.rs`'s model with LIMIT=16
and the no-spiral step in `src/open/endpoint/out_scratch_flat.rs`.
See the 20 December decoder algebra, bulk-operation, CEGIS and Lean-cost
journals, LeanBwt/{Elimination,Cost}.lean, 19 December atlas paper pricing
and 22 December Ψ closure decay. Contrast the 8 December exchange
(1812-claude.md staircase), 10 December endpoint-packed suffix splice
and dead-ends.tsv rows 171 and 185. Keep exactly the old final bands.
No whole-list recompression round, single-winner restriction, second
induction or positions-first walk.

One reference search over suffix lengths bounded by 2, 4, 8, 16 and 32
old names per side. Test disjointness and refine weak guards on exhaustive
small exchanges, including equal widths and self-closures. Permit one
further family if a counterexample or bottleneck suggests it. Require
the full named state at each checked boundary and the same puts as scalar
steps. Check every primary on small arbitrary columns, including disconnected
cycles, through n raw bytes, RLE1 and CRC-32/BZIP2 or error. Reuse the
interval-cut-position-census preparation on bench-data a0692452b6, all
233 Open blocks (117 train, 116 held out). No fitting. Reproduce 2,668,970
steps. Any discrepancy voids that evidence until explained. Count input
discovery, fallback, scratch, output scatter, word work and chain depth.
One census and one independent replay, each under 20 CPU minutes, no
timing comparison, kernel, queue, spending or adoption. End by 11:30 UTC.

Price S* 99.13 ms Wikidata ×4, 10T, marginal 0.104 wall ms per CPU ms
(plan.py, single changed stage). Gate 2.974 ms saved after all costs.
Even free alignment would need to remove about 60% of 4.50 ns per
step (i9-prices.json, elim_step_l2_v6, excluding puts). For the narrow
read-overlap hypothesis alone, let each saved level refund this entire
price and initially give every new operation zero cost. Reject this
hypothesis if even this allowance falls short. Separately price an
optimistic full rewrite and state its required residual cost, whatever
the outcome. A new primitive with no price is an unknown, never a paid
win. This is a conditional model and mathematical result only.

### Guard refinement and last family, before corpus scoring

The first exhaustive check (Rust 1.99.1, safe standalone union.rs)
rejects testing only x ≠ y at each apparent intersection. Top [1,2],
bottom [2,1], both unit widths. The first tie retains 2, so the next
two tails are both 2. The simultaneous overlay incorrectly predicts
(1,2). The next language has a prefix-wide disjointness guard. Test exact
ID comparison and conservative two-mask rejection (bit ID mod 64).
The former can pay a quadratic number of comparisons, the latter can
refuse useful batches. Small outputs in small.txt.

The two independent list loads per round may lose on imbalanced suffix
widths. The last family is an oracle segmentation of the *same* scalar
trace. Minimize summed max(touched top, touched bottom) by a shortest
path through all legal windows bounded by 32 distinct names per side.
Also optimize that cost with a per-window surcharge of one level. Include
self-closes via a scalar arc. Establish a finite ceiling, charge its own
discovery and distinguish this from constructing the batches online.
Use exactly the same objective and gate.

### First census and replay lock

84927b416, 233 blocks × 10 plans, all exact. The first TSV called the
live node count (816,102) "bands". Those nodes still split at byte
bucket boundaries. The replay labels that field final_nodes, adds the
sealed band count, checks every individual put against the scalar word,
and adds both optimum paths. Compare the first 26 fields of every
original row numerically. Output is kept once, with every original
counter. The DP arms use k=0/1 to denote per-window tax, always exact
guard with at most 32 names per side. Their extra census pass includes
another complete scalar reduction. Small replay passed.

## Result

**Keep the cut union law. Stop two-chain overlap as a 3% route.**
Even with the best supplied partition of a 32-name window, 499,359
levels disappear. Their generous refund is 0.935 ms on the 99.13 ms
reference, before discovery. No window width can reach 3% under this
hypothesis. Direct scatter also reduces logical list writes. That is
a separate operation count and has no demonstrated elapsed price.

### The missing bulk operation

Use a named word interval exchange. Each live name occurs once on
each axis with one positive width and one word. Its two intervals
are related by translation. Distances below are measured from the
right **toward the left**. Fix a remaining deletion width R ending
on a scalar step, as in the open-complement construction.

1. Independently read up to k suffix names on each axis, stopping at
   R. Form two exclusive starts and inclusive ends by prefix addition.
2. Merge the two sets of ends, coalescing ties. Stop at the shorter
   extent or immediately before the first cell making the sets of
   touched names intersect. If nothing remains, do one ordinary step.
   A two-mask implementation rejects on even a possible intersection.
3. For each successive cell of length d between cuts, let x be the old
   top name, y the old bottom name. The cell is a new interval of width
   d with word W(x) ++ W(y), named x if x ends here, otherwise y.
   Ties retain x. The shorter-distance cell comes first on the tape.
4. Crop the fully consumed suffix on each list. In the **opposite**
   list replace each touched name by its unconsumed prefix, if any,
   then all its cell names in reverse visit order. On a partial
   consumption shorten the original name. Ignore dead node fields.

This is a merge and two local substitutions. No permutation of live
rows, hypothesis about final positions, new interval name or
intermediate list between cells is required. Each word can be formed
from the initial snapshot. An existing flat tape can issue puts
in cell order without a second payload buffer.

#### Proof

For a prefix of processed cells, the unprocessed part of each selected
suffix is unchanged except possibly the width of its first encountered
name. This is true initially. Disjointness places the opposite
occurrence of every touched name outside the selected suffix, including
its partially consumed boundary name. All insertions or replacements
therefore take place outside the unprocessed suffix. They cannot
change the next selected tail. Within the suffix, an interval loses
only the distance advanced since entering it. Thus the shorter
remaining width is exactly the next difference between distinct cuts.
The same calculation proves equality when both ends coincide.

The scalar operation retains the exhausted name and its new word
on a strict step, and the top name on a tie. It leaves the continuing
name's word unchanged. Every output name ends here and cannot occur
in a later cell on either axis. Hence every input word the scalar
step reads is the original snapshot word. This proves the word and
width claims by induction, including empty-word forwarding. At an
opposite anchor each strict win inserts the exhausted piece immediately
after the anchor, before the previous insertions. At exhaustion the
anchor either names the last cell or is replaced on a tie. These are
exactly the substitutions in step 4. Adjacent substitutions commute
as list replacements because no cell is donated to two anchors on one
axis. In the linked implementation read the anchor's current outer
neighbours before joining the replacement. The cropped names being
donated are already detached on that axis. This proves exact equality
of both live lists and each live width and word with the corresponding
number of WordIET.step operations. The sentinel remains outside the
active set. A self-close uses the scalar case.

The law crosses arbitrary changes of strict winner and ties, including
mixed batches with more than two intersecting strips. The earlier
staircase describes selectable geometry. This rule also determines
the **actual surviving names**, ordered tape and paid work trace for
the endpoint arena. Unlike the whole-list rounds in dead-ends row
171 the read window is bounded at the tails. Unlike I2 in row 185 it
allows a change of winner without a list traversal between those steps.
The two-name counterexample in small.txt shows why pointwise
inequality of each candidate pair would fail.

#### Observable contract

Use the thin split from retained.rs, keeping the primary even inside
a thick run. Unweighted translation alone loses the word and can
expose a wrong count byte. Here top after induction is in retained
F-rank order and bottom in retained L-rank order. Copy the edge word
on the inverse edge bottom → top, then emit the retained byte and
use the stable per-byte queue to map top to the next retained L rank.
The extra symbol comes **after** the word. This follows by tracing
the auxiliary exchange backwards. The empty gap names transfer
between prefix and original domain, each thick step contributes its
label, and the last thin step uses the queue. This also explains why
splitting final nodes at byte buckets recovers exactly the old bands.

Start at the primary's thin L rank and take n pre-RLE1 bytes. Repeat
its orbit as necessary and truncate only the last word. No single-cycle
test, table of positions or nested return construction is required.
Each retained transition emits at least its final symbol, so this
terminates even on arbitrary disconnected columns. Loops avoiding
the distinguished reachable cycle do not feed the sink. This is why
full equality of labelled lists suffices even when a length-only
or a one-visit-per-row comparison would fail.

Apply ordinary RLE1 and the non-reflected CRC-32/BZIP2 polynomial
0x04c11db7 with all-one initialization and final complement. A missing
count precedes a bad CRC. Every endpoint state and every put in order
are preserved, so a bounded-tape implementation can preflight or
attempt each ordinary put in order and abandon on the same failure,
before publishing new bands. The old fallback must then rebuild from
the unchanged input. The checker uses unbounded Vec storage and the
scalar step on guard refusal. It does not implement the Rust worker's
allocator limit or packed handles. Unsupported headers, bad primaries,
front-end errors, production routing, spill recovery and non-Open
blocks stay with the old decoder. The law is a mathematical refinement
of the no-spiral reduction inside that boundary. No Lean or production
code certification is claimed.

### Exact search and limiting inequality

At each scalar step i the state is independent of previous batching,
by the theorem. Enumerate every nonempty legal prefix of the two
old suffixes (up to 32 each). Each arc i → j has cost
max(top names touched, bottom names touched) + tax, with tax 0 or 1.
Every prefix ends at a cut, hence can be reproduced by fetching exactly
its two touched counts. Include a one-step arc for self-closure.
Shortest paths by forward relaxation are globally optimal in this
finite grammar. The replay reconstructs and executes both paths.
This oracle charges another whole scalar reduction before its own
replay. In contrast, the five fixed widths use either literal name
comparisons or two 64-bit residue masks with false positives. Masks
cannot accept an actual intersection. A first-cell collision falls
back, a later collision commits the verified prefix only.

Suppose a batch contains a top wins, b bottom wins and e ties.
At least b+e distinct top names end and at least a+e bottom names
end. Consequently fetching those two predecessor chains needs at
least e+max(a,b) levels, even with perfect overlap between the lists.
Of a+b+e scalar steps at most min(a,b) levels can disappear.
Self-closes save zero. Summing gives a width-independent bound of
min(1,049,954, 632,144) = 632,144 on this input. This is a bound for
summing two independent linked reads **per window**. A different data
structure, a ready copy of a future tail, cross-window pipelining or
reducing word work could change the question. No general runtime
lower bound follows.

### Audit and price

985aee5c3 reproduced all original numeric fields and added the oracle
paths. See [raw per-block counters](replay.tsv), [split and combined
results](summary.txt) and [executable checks](price.py). The small
sweep checks every exchange on 1 to 5 names with top fixed by renaming,
all bottom permutations and widths 1 to 3. All 31,287 × 7 runs agreed
at every batch boundary. All binary columns of lengths 1 to 9 on
bytes 0 and 255, every primary, thresholds 0, 1, 2 and both guards at
k=4 gave 49,164 exact results against direct stable inversion. This
includes 27,392 with closed components and 7,824 unfinished counts.
The checker tests a wrong CRC on every successful case and the
standard 123456789 vector. Both small arms share the same sink.

On 233/233 Open blocks, all twelve policies agreed with the scalar
step trace and outputs. Every block also passed direct byte and stored
CRC comparison against the libbz2 preparation once, with full live
state comparison transferring the result to all arms. Open totals
are 209,697,662 raw bytes, 26,567,581 retained rows, 1,802,974 initial
nodes, 816,102 survivors, 827,858 sealed bands and 2,668,970 steps.
All policies preserve 1,647,746 nonempty puts and 32,908,218 payload
bytes per copy. Common work including the 755,021 strip constructions,
queue routing, sealer, tour, output, CRC and 198 non-Open blocks has
zero **delta**. No change to the 99.13 ms parent intercept.

| policy | groups | mixed strict winners | chain levels | logical link stores | refund ms |
|---|---:|---:|---:|---:|---:|
| scalar control | 2,668,970 | 0 | 2,668,970 | 17,987,564 | 0 |
| exact 8 | 299,323 | 155,256 | 2,393,768 | 9,651,248 | 0.515 |
| mask 8 | 415,606 | 163,002 | 3,323,547 | 10,107,978 | −1.225 |
| exact 32 | 83,379 | 67,900 | 2,662,923 | 8,690,904 | 0.011 |
| oracle 32, tax 0 | 87,362 | 70,535 | 2,169,611 | 8,708,250 | 0.935 |
| oracle 32, tax 1 | 85,600 | 69,472 | 2,170,967 | 8,699,790 | 0.932 |

A refund values only changes in chain depth at 4.50 ns per level,
multiplied by 4 × 1.04/10 (plan.py's 10t_par_fused marginal, one
stage, no overlap deduction). The historical S* anchor comes from
the 22 December Ψ closure journal. A negative entry is a debit at
this price. The all-width ceiling is 1.183 ms. Even using the older
6.19 ns production price gives only 1.628 ms, below 2.974 ms.
These are paper allowances, no stopwatch or hardware counter claims.

**The rest of the bill.** Read both chains afresh each round.
Each probe loads predecessor and width, adds a prefix sum and emits a
cut record. Each guard test in the exact version compares to one old
name, while a mask test requires bit formation, test and update.
Each accepted cell merges two ends, selects a name and charges the
same scalar word operation. There are two grouped scans of these
cells to scatter, with old anchor lookups, outer link reads and two
field writes per join. Every fallback pays both lookaheads and the
scalar operation. Counters include the repeated writes even if the
same address is updated twice. For exact 8 this means 4,786,083
probes, 11,651,090 comparisons, 1,607,466 changed anchor groups
and 620,594 width writes versus 1,682,098 scalar width writes.
Mask 8 needs 40,803 fallbacks. The oracle pays 170,340,552 extra
probes, 1,543,451,850 ID comparisons and 93,166,166 edge relaxations
per policy plus backtracking and the scalar run. These costs cannot
be recovered by the oracle.

For a fixed-capacity implementation, scratch for 2k Cut entries and
at most 2k−1 Cell entries takes 32k + 32(2k−1) bytes in this 64-bit
layout (736 bytes at 8, 3,040 at 32) plus cursors and two optional
masks. No persistent index. Total logical scratch writes are one Cut
per probe and one Cell per accepted step. The DP additionally needs
one four-usize entry per scalar prefix, two usizes per chosen window
and an independent arena. Peak 21,295 steps gives at most 1,022,192
bytes for its tables before allocation slack. The reference also
holds validation copies, dynamic buffers, individual Vec words,
stable sorts, queues and flat links. Peak arena count including
sentinel is 12,836 nodes, peak total cell word bytes in one exact-8
batch 24,295. These are logical sizes, not measured RSS. Test-only
clones, comparisons and libbz2 are outside the proposed operation.

**Full rewrite sensitivity.** Even replacing all 4.50 ns of link work
allows only 4.862 CPU ms per copy (1.822 ns/step) for all the geometry
above. Keeping only the two read chains of exact 8 consumes 2.451 ms
at the atlas L1 price of 1.024 ns per level or 9.360 ms at its L2
price of 3.91 ns. At L1 the residual is 2.410 ms for guard, merge,
scatter, scratch and control. At L2 the chains alone miss. Even with
ideal boundaries, break-even is 2.241 ns per level before anything
else. The L1 and L2 cases are sensitivities, with no assertion of
residency. Logical stores are measured against a scalar doubly linked
model. The worker can hoist or pack some operations. Do not credit
the write reduction at an independent price on top of a geometry
refund. A faster full implementation would need a different lever
and a matched paid measurement. No promotion, adoption or queue entry.

### Reproduce

From the repository root, use Rust 1.99.1, Python 3 and a C++17 compiler.
The immutable input commit is on bench-data. The preparation verifies
SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
and all 431 block checksums.

```sh
set -eu
D=research/synthesis/suffix-cut-union
W=$(mktemp -d)
pin=a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a
git fetch --no-tags origin "$pin"
git archive "$pin":windows/wikidata-20261019 | tar x -C "$W"
python3 docs/journal/2026-12-05-algebra-of-computational-structures/assembly-checks/assembly_open_prepare.py "$W" "$W/blocks"
c++ -O2 -std=c++17 research/synthesis/interval-cut-position-census/checker/prep.cpp -o "$W/prep"
"$W/prep" "$W/cols" "$W/blocks/"*.block
rustc --edition 2021 -O -D warnings "$D/union.rs" -o "$W/union"
"$W/union" > "$W/small.txt"
cmp "$W/small.txt" "$D/small-replay.txt"
"$W/union" "$W" > "$W/replay.tsv"
cmp "$W/replay.tsv" "$D/replay.tsv"
python3 "$D/price.py" > "$W/summary.txt"
cmp "$W/summary.txt" "$D/summary.txt"
```

The original first.tsv (SHA-256
05aaf2a9d13deaef745ddd0a66d4e9995387d0852c7e5964fd39e72eaa673cce)
is recovered by keeping only header and k≥2, fields 1–26,
renaming final_nodes to bands in the header. The final replay.tsv is
0183b53ff1dca17a13da7b08cf731cc85448096d3144e0af7dd77f1180c773fb.

## Fresh output, integration check on 24 December

The historical S* decision above is frozen. Run
`python3 research/synthesis/suffix-cut-union/fresh.py` to check
the following bounds against all 2,796 saved rows (train and held out)
and [the reconciled price book](../../cost-map/README.md).
This check uses no new timing or corpus search.

### Which writes can a wider union actually erase?

Count a call to `join` as two logical link stores. For a batch with
$N$ cells, let $E$ count changed opposite anchors and $C$ count
axes with at least one exhausted suffix name. Each cell donates its
output name exactly once. At its own exhausted anchor the name stays
in place, while at the opposite anchor it must be inserted. This
includes a tie, which retains the top name and replaces the bottom
one. Different cells at one anchor share exactly one closing join.
Cropping each exhausted suffix needs one further join. Thus a
nonempty accepted batch costs exactly

$$J=N+E+C,\qquad 1\le C\le2.$$

Every tie forces a distinct bottom-anchor replacement by disjointness,
so $E$ is at least the number of ties. A scalar fallback is one group
of one step and takes two joins for a self-close, three for a strict
win, four for a tie. Define $T$ to count ordinary ties only. Summing
over $G$ groups gives $J\ge N+T+G$ including fallbacks. The executable
checks this and the residual interval for $J-N-E$ on every saved row.
There are 2,668,970 steps, 986,872 ties and at least 233 groups per
copy. Even unlimited windows therefore leave at least **7,312,150
logical link stores** in this scatter algorithm. Packing and alternative
representations may change physical store counts.

### The full geometry rewrite on the fresh route

Now allow a replacement to erase **all** scalar geometry, including
every one of those stores. Let $a,b$ count strict wins in the two
directions. The earlier inequality requires at least
$D=N-\min(a,b)=2,036,826$ dependent read levels for two fresh chains,
even with free choice of windows. Let $g$ be the old geometry price
in ns/step, $r$ the marginal wall ms on x4 per CPU ms on x1 and $W$
the fresh x4 wall estimate. The chain price $p$ in ns/level needed to
save 3% must satisfy

$$pD\le Ng-10^6(0.03W)/r.$$

The 0.5.35 `10t_direct` profile gives $W=146.807$ ms and $r=0.416265$.
At the atlas geometry price $g=4.50$, the 4.404 ms target leaves
**1.430 CPU ms per copy**, or at most **0.702 ns/level**. Even
the atlas L1 sensitivity of 1.024 ns would require eliminating
**640,283 more levels** beyond the all-width bound. The supplied
32-name optimum would need to remove 773,068 of its levels.
At L1 an old geometry price of at least 4.746 ns/step is needed
even before paying for guards, merge, scatter, storage and dispatch.

These are conditional prices. The elimination coefficient predates
BM8, the L1 value is a sensitivity and the extra work was given away.
An implementation reusing already known tails across batches could
violate the fresh-chain premise. A change of batch width alone cannot.
Puts, bands, wiring, chase, spelling, RLE1, CRC, fallback routes and
first touch retain their costs. No guardrail timings or production
claims follow from this calculation.
