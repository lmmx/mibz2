# What could an early width stream buy the scanner?

[Decisions before data](PROTOCOL.md) · [native counts](native.tsv) ·
[roots](grid.tsv) · [twelve rounds](prices.tsv) · [compact cursor](split.tsv) ·
[compact prices](split-price.tsv)

The acquisition question behind [the scanner interaction](https://github.com/lmmx/mibz2/pull/3078).
A single table lookup can expose many widths but only one next address.
Test the latter resource. Separate **releasing a cursor**, **learning
the widths**, **learning the ranks** and **returning a slot**. None
of these implies that a validated output byte is ready.

## The physical price used here

Verified the three receipts for
`bench-oracle-crossing-timeline/20261207T090824Z-fa25974a0aa8` on
origin/evidence (exit 0, i9-10900K). The bundle at
944e912a2c9e17a8607faccdd9959d0f0e1b30a0, 3,237,641 bytes, matches
its receipt and sidecar. The scorer from
fa25974a0aa88edc82facaeeb8c22427fe446844 reproduced score.json and
outcome.txt byte for byte on an extracted copy. The original
[scanning result](../oracle-crossing-composition/timeline/README.md)
stands. Scanning was real in Ca0nLt. Construction, codes and order
were supplied. Eight workers, 32 slots. No new i9 timing here.

For each of those twelve runs use only the 1,724 scanner intervals
from SlotGot to Issued less input waits, stopping before the extra
EOF probe. Median sum **145.497 ms**. Each interval already includes
header, table generation, output to the workers, possible stalls and
interruptions during that span. Divide the sum by the total *native*
launch count to get a price. Give all that time the same elasticity
as the launches, even the fixed work. The median is 3.028 ns per
launch. A sensitivity calculation prices each block separately.
Neither calculation is a speed prediction. Changing the table, the
memory streams or the concurrent work can change the price itself.
The [sentinel STOP](../../../frontier/deltas/2026-12-12-sentinel-tour-paid-readback.md)
is a different experiment.

## Count what the machine is asked to do

Instrument all three loaded root sites inside the native Huffman
run reader, including the tail which uses only the first symbol of
a multi-symbol entry. Include special entries and failed attempts.
Report an overflow as one root. [Private build](instrument.py) uses
an explicit eight-worker, lazy, 32-slot reader for reproducibility on
a VM. The three source pins in that script agree on stream.rs, block.rs,
parallel.rs and huff.rs. The delivered bytes agree in full with Python
bz2 on all four copies, 838,800,784 bytes. The actual reader also
checked CRC and the ordered fold. This instrumented build supplies
counts only.

| Native root action | Count over ×4 |
|---|---:|
| Special (includes EOB, long or non-byte symbol) | 682,116 |
| Single | 9,182,419 |
| Pair | 24,518,809 |
| Triple | 13,671,681 |
| **Roots** | **48,055,025** |
| Symbols including EOB | 99,917,196 |

No failed attempt charged any roots. The fourth copy used 13 more
lookups than any other, on block 429. The lookahead guard can divide a
coalesced run near input end. This is why the denominator comes from
×4 directly.

### The bound

Use code-boundary starts. One launch sees W bits and may advance
over any number of consecutive codes from this selector run for
which it knows every required tag, even past the final observed bit.
A tag is length plus RUNA, RUNB, other or end. If the **first** tag
does not fit, allow one code on overflow. No carry of a partial
decision into another launch. A relaxed version ignores selector
changes entirely, with their identities available for free.

Prune a canonical tree where every descendant leaf has the same tag.
Let p be a code's starting bit, b the shortest deciding prefix. A
launch at s covers all codes up to the last with p+b ≤ s+W. Moving
s forward to another covered boundary cannot shorten the rightmost
reachable endpoint. Thus advancing as far as allowed is optimal by
induction. A one-code overflow is forced. This proves a launch count
in this model only. For the whole-symbol control, b is the full length.

[Independent backward dynamic programming](windows.cpp) tested
every endpoint at W=10..24 in all 431 distinct blocks for all three
policies. Reading only deciding bits from payload start reconstructs
60,592,344 strip widths and the actual EOB positions over ×4. Resolving
the skipped suffixes afterwards reproduces every symbol. The recorded
symbols and the declared EOB bit offset are used only for checking.
Counts also match [I's independent calculation](https://github.com/lmmx/mibz2/tree/fbc4deb1e40151509d1850e72cee51080128878a/research/synthesis/lengths)
at W10 including all 43,011 overflows per copy.

| W | Geometry roots ×4 | Global price ms | Per-block price ms | Fully specified symbols, global ms |
|---|---:|---:|---:|---:|
| 10 | 40,309,948 | 122.047 | 118.625 | 137.434 |
| 13 | 30,923,000 | 93.626 | 91.194 | 101.602 |
| 14 | 28,495,820 | 86.277 | 83.941 | 94.164 |
| 15 | 26,548,556 | 80.381 | 78.290 | 88.249 |
| 16 | 24,756,824 | 74.957 | 72.977 | 81.141 |

**W10 misses.** Giving away even selector changes leaves 121.370 ms.
It needs 31.27% less time per launch to reach the 83.8800784 ms target
at the global price. W14 fits in only 5/12 rounds even by the more
favourable per-block calculation. W15 is the first geometry fit for
both (12/12). Full symbols first fit at W16. This makes the tag
advantage **one address bit** under the stated assumptions.

W10 leaves 14,431,660 bits (3.85%) in 8,683,856 undecided ranks, but
**717,722 of the 732,882** logical 64-byte payload lines contain
at least one such bit. All 732,882 also contain first-pass bits.
This counts unique lines with the input aligned at zero. A consumer
retrieving just those bits directly would revisit 97.93% of the
lines. Buffering or extracting them immediately changes that count.
They are already available in a wider reservoir at each launch.

## An executable different product

Two **independently addressed** reads release a *cursor*, leaving
both the width and rank evaluator behind it. [Tables](roots.hpp)
and [checks](split.cpp). H is indexed by the top 11 bits. L is
indexed by the last eight of a W-bit prefix, W=15 or 16.
2,048 bytes of H plus 256 eight-byte words of L is 4,096 bytes
per codebook, 24 KiB for six, the same as the shipped roots.
The separate canonical dictionaries, cold paths and setup are extra.

* H advances until the first boundary at or after W−8, or stops
  early if a tag is unresolved or EOB. A byte holds a 5-bit distance
  and count minus one. Zero indicates no progress. It can cross at
  most eight codes and advances at most 7+20 bits.
* L returns eight possible continuations at once, one for **each**
  starting bit within that suffix. Each byte holds a distance ≤15
  and a count ≤8. H selects the appropriate byte if it lands in the
  overlap or beyond it inside the window. No second address depends
  on H's result. The state update does depend on the selection.
* Never cross a selector. If L would do so drop that continuation.
  If H cannot move, would cross a selector or begins at EOB, decode
  one symbol through the slow tree. Charge an additional launch for
  this. A run with the same selector permits coalescing. The two
  tag sets distinguish run digits eagerly or leave all non-EOB
  identities undecided.
* The maximum length is at most max(27, 15+15) bits. A 32-bit
  reservoir already has all the bits for that transfer. Emit the
  actual string with a leading one in a word, and one selector
  and end index per run. No suffix pass over the original bytes.
  Each packet can be decoded independently using its dictionary.
  The checker expands them and compares every symbol and selector
  boundary, including the last short run. Packing, placement,
  reassembly and validation are separate costs.

| Tag | W | Packets | Extra cold | Global ms | Blockwise ms | Global margin per charge |
|---|---:|---:|---:|---:|---:|---:|
| Digit class | 15 | 27,274,568 | 553,456 | 84.255 | 82.573 | −0.45% |
| Digit class | 16 | 25,866,476 | 609,064 | 80.160 | 78.498 | 4.64% |
| Length and end | 15 | 26,683,496 | 558,416 | 82.481 | 80.884 | 1.70% |
| Length and end | 16 | 25,516,624 | 614,220 | 79.117 | 77.477 | 6.02% |

First compact fits under the global rule are W16 and W15 respectively.
The best case emits 105,092,368 bytes including 756,468 directory
records over ×4. It requires a charge to cost ≤3.210 ns to leave even
zero time for subsequent dependent work. Every logical charge was
priced as one old launch. A second load, an extra shift or a branch
can erase this margin. None of this licenses an i9 submission.

### Paid discriminator on a VM

**Reject this split cursor before an i9 run.** Twelve paired local
rounds. Intel Xeon 8370C VM, one fixed vCPU, native code generation.
[Environment and hashes](local/host.txt) · [raw observations](local/local.tsv).
The [protocol](PROTOCOL.md#cursor-result-and-final-local-discriminator-before-timing)
gave all split arms the decoded headers, selectors, canonical trees
and payload starts. B and P write real packets. A only counts and
checks progress. N does the full native scanner's work. No variant
includes subsequent inverse or delivery. Each invocation warms once.
B and P also expand all packets before timing, checking the exact
reference symbols. All three cursor arms match all 1,724 end positions
and cold counts in aggregate. All 24 B and P packet hashes agree.

| W16, length and EOB | Median ms | Paired ratio to N, median [3rd, 10th] |
|---|---:|---:|
| N unmodified Rust slice scanner | 222.349 | 1 |
| B construct split roots, emit | 881.120 | 4.039 [3.699, 4.598] |
| P supplied split roots, emit | 322.979 | 1.419 [1.332, 1.536] |
| A supplied roots, advance only | 311.571 | 1.421 [1.360, 1.489] |

B fails both cutoffs. Median paired B−P **571.35 ms** includes
construction and the difference between newly built and supplied
tables. Median paired P−A **3.55 ms** [−12.47, 32.49] does not
resolve emission cost. Even A triggers the chain-change decision.
The 54.38% remaining charges in A cost 142.09% of N's elapsed time,
an effective price per charge 2.61× that of N. This includes all
reader loop costs and the two implementations differ in language,
compiler, storage and preparation. It is not a cycle latency for a
particular instruction. Supplying all 1,724 sets of tables in A and
P changes the cache regime too. A 24 KiB set per block is a capacity
number. It is no promise of hits.

This is an especially useful wrong prediction. Arithmetic on the
old scanner's mean costs would have bought 79.12 ms. A shorter
list of *more expensive* serial dependencies cannot be valued that
way. In particular the two load addresses in this construction are
independent **of each other**, yet the subsequent pair requires both
values, a selection, a variable advance and an updated group budget.
Making the suffix work interruptible did not make this recurrence cheap.
A proposal for multiple cursors should explain how their initial bit
positions **and selector phases** become available. The existing
speculative start and rolling two-lane STOPs still apply.

### Repeat from a full checkout

Use the trusted pinned corpus in corpora/wikidata.bz2 and local Git
objects for the research and evidence commits. No remote service or
runner is invoked. The scripts use scratch space in target/prefix-cursor-debt.
The untimed census builds in a copy, with assertions enabled. The local
screen builds clean Rust directly from src and the independent C++
cursor. Standard C++17, GCC or compatible x86-64 Linux, Rust 1.90 and
Python 3.12 here. The UBSan census and ordinary builds agreed exactly.

```sh
P=research/composition-probes/prefix-cursor-debt
D=target/prefix-cursor-debt
bash "$P/check.sh"
python3 -B "$P/local.py" score "$P/local/local.tsv"
```

The first command compares all five count and price tables. To reproduce
the separate local timing protocol use a new scratch path for the sample.

```sh
bash "$P/screen.sh"
python3 -B "$P/local.py" run "$D/new-local"
python3 -B "$P/local.py" score "$D/new-local/local.tsv"
```

In split.tsv the four copies agree exactly in every recorded field.
Only the first copy is written after checking that agreement. The
selector records are counted per coalesced run. first counts high
lookups making no progress, short_high includes a positive advance
short of the overlap, truncate counts discarded low continuations,
and under_w counts all frames ending before W bits. These diagnostics
can overlap. No decoder path, acceptance test or hardware queue changed.
