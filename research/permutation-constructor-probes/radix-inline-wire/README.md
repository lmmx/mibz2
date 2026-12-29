# Literal chains in a single four-byte slot

[Registration](REGISTER.md) · [Constructor receipt](../../../frontier/atlas/constructors/2026-12-24-radix-inline-wire.md) · [Executable cost map](cost.py)

At #3929 the price of a literal chain included either an eight-byte link
or a second compaction pass. This experiment changes the constructor.
Write each retained slot as its quota of OutQ ranks arrives. A slot
contains a target in the low `bits` bits and a code above. No second
pass rewrites links. Preserve all 96 chase anchors, including the marked
row, by reserving their slots before writing. An opaque slot or an
unwritten slot cannot be absorbed. This includes an anchor even after
it is written. Every nonliteral retains its original slot and word.

## Which writes remove work?

Number the slots by their **arrival order**, independent of row rank.
Whenever u prepends its label to the short word at v = Ψ(u), v has
already been constructed. Mark the arc u → v. The new slot for u
contains the target and label of the whole marked chain. At any
prefix, all marked arcs point backwards and have indegree at most
one because Ψ is a permutation. A marked chain is therefore a path,
including on a periodic block with multiple cycles. No arc enters a
protected slot. Each original cycle retains at least its last written
slot. The heads of these paths carry the first return to the heads,
with words in forward order. An unvisited suffix slot is never inferred
to be a separate emission.

For example, if z arrives before y and y before x, the two absorptions
y → z and x → y leave slots for z, yz and xyz. Starting at x emits
xyz in one visit. Summing stored lengths minus one gives three.
Counting successful absorptions gives the correct two.

Let H₀ count visited opaque words (one original edge each regardless
of byte length). Let H₁, H₂ and H₃ count visited active words of one,
two and three letters. For every block the cost map gains a separate
visit count V, without changing the physical retained row count m.

    m = H₀ + H₁ + 2 H₂ + 3 H₃
    D = H₂ + 2 H₃ = number of successful prepends
    V = m − D
    sum of emitted word lengths = original sum
    LONG visits, first-touch bytes, CRC bytes and physical links unchanged

[The safe diagnostic](radix.rs) checks every expanded edge against
shipped construction, the old and new single cycle, anchors, count
identities and unmodified AA band boundaries on real blocks. The
[finite verifier](cost.py) tests every permutation of 1..6 slots, all
eligibility masks and both caps, including disconnected cycles. It
checks both encodings directly. Keeping an opaque code preserves the
whole original word by reference. The source block decoder still runs
its original edit, CRC and error checks. No speculative link reaches it.

## Literal encodings

* 16-symbol arms use q(d) = d. To prepend d to code c use
  q(d,c) = 16 + d + 16c. The pair arm admits c < 16 and the triple arm
  admits c < 272. Use 4368 + original code elsewhere. Intervals
  crossing an OutQ chunk or rank epoch go through the ordinary slow
  path and become wholly opaque.
* R uses byte values 32..127 inclusive (127 is DEL).
  Put d = byte − 32. To prepend d to a literal, add
  (96 + 96d) shifted by `bits` to its packed link. The original low
  target survives the addition. Pairs occupy 96..9311. Slots
  9312..9407 are unused. Use 9408 + original code elsewhere.
  [The fragment reader](fragments.rs) consumes the actual queue
  across chunk and rank-epoch boundaries during construction.

## Reproduction

Use the locked 1.99.1 toolchain on Linux x86-64, canonical
`corpora/wikidata.bz2` from `bench/corpus.sh`. Each invocation exports
the same pinned 0.5.35 decoder into its own target directory, adds
the observer, and forces the one-worker direct attempt on one pinned
CPU. Candidate and control construct in the same scratch under the
same codegen. Release optimisation with LTO off and 16 codegen units
keeps local builds tractable. JCC32 changes the library's branch
alignment. This is a matched diagnostic, with no production build
or hardware transfer claim.

```sh
d=research/permutation-constructor-probes/radix-inline-wire
# Initial pair and triple sources are pinned at 5b293cf29.
# In an export of that commit, run
bash "$d/run.sh"
# At the final commit, run the third arm
RADIX_PAIR=1 bash "$d/run.sh"
# Replay the evidence committed here
python3 "$d/cost.py"
```

The first two arms ran at `5b293cf29`, the rescue at `69687dd0b`.
Each raw TSV line is m, bands, dictionary size, bits, mark, one
H₀..H₃ group per candidate, then 12 triplets of elapsed nanoseconds
(control, triple, pair) or 12 pairs (control, R). Rows are in input
order. The verifier joins m and bands to every Open block in
`research/cost-map/results/block-costs.tsv`, checks both builds and
prices each split separately. For new runs save the two R files with
the prefix `R-` beside the other two files and pass their directory
as the argument to cost.py. The benchmark uses elapsed time on a shared
VM. Use these ratios to screen the constructor only.

## Pricing and what remains unpaid

The measured quantity is r, the sum of per-block median constructor
times divided by the matched control sum. The shared planner supplies
the ten-core composition, 0.1641 overlap and all old prices. With
f = D/m and the aggregate x1 retained count M = 26,567,581, charge
four times M(r−1)p ns, where p is the provisional 0.294 ns or its
0.453 sensitivity. Scaling only the row term is generous because the
timing also includes AA band work. Preserve the cost of all original
bands. Estimate each split on the full x4 workload by applying its
exact visit fraction and paired constructor ratio to the common prices.
The all-block line uses the complete workload directly.

Only the chase and the row component of spelling shrink. Leave their
other costs unchanged, including LONG and output first touch. The
stored graph still has m entries, so no change to Pass 1, wiring rows,
link bytes or L2 curvature is permitted. The output wall screen is

    B = CPU_chase + w_rows CPU_spell
    net_CPU_saved = f B − 4 M (r−1) p / 10⁶     (ms)
    budget = largest additional ns/row allowing 3% after planner overlap

The script solves the latter through the shared planner and repeats
with 117 ms of unexplained spelling CPU held fixed. All build ratios
use the *same* prices. Alignment control is diagnostic. Neither ratio
is a measured i9 price. The stale chase and spelling prices make the
saving hypothetical even if the constructor were cheap enough.

The extra zero/marker stores, protected slots, original queue crossings,
lookup and code assembly, exact cut count and AA bounds all run inside
the measured constructor. Space remains 4m bytes for the graph.
A consumer would have to install dictionary slots, up to 4,368 × 17
bytes (74,256) or 9,408 × 17 (159,936) on top of existing words for
these encodings, and check code space again after RLE1 edits. The
timing takes the mathematical codebook as free. Cuts cannot simply
be passed to the current decoder. AA bounds agree but the internal
rank queries and count-byte edits need to see original successors,
including those inside a merged word. Those edits must be propagated
to every visited word containing that byte or the block must be retried.
The chase needs to check V visits while using m for the anchor
coordinates. Variable page occupancy, code locality, collision with stop
codes, dictionary edits, wider fallbacks, and any start-up and allocation
costs receive no favourable price. Unchanged byte mass alone does not
certify RLE1 correctness or malformed-input behaviour. This gate is
only an optimistic constructor screen.

Every existing non-Wikidata guardrail block in the shared 10T routing
table bypasses Open. Those blocks have no new constructor operation.
That is a routing observation. No guardrail pass, memory acceptance or
public-call speedup follows from it.
