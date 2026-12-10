# Paid 21i route joining: fewer fills, substantially more instructions

On the six admitted blocks, the optimized research writer adds **49,518,501
instructions** and removes **204,912 modelled fills**, over the same **5,399,938
decoded bytes**. Its implied break-even is **241.66 added instructions per net
avoided fill**. At illustrative prices of 40 or 128 instructions per fill the
balance remains positive cost. This is a trade-off under the frozen rule, not a
hardware speedup or a STOP of all route joining: both metrics did not increase.
No production patch or i9 run was made.

| Charged phase | Ordinary Ir | 21i optimized Ir |
|---|---:|---:|
| Retained label production, histogram and prefix | 11,738,883 | 11,738,883 |
| Band formation, live-node coordinates/range preservation | 1,527,714 | 1,452,369 |
| Bottom range traversal, coordinate backfill and band index | 0 | 581,397 |
| Queue/epoch wiring or joined-coordinate/fragment/final wiring | 28,508,487 | 67,691,739 |
| Four-lane reader and dictionary emission | 28,032,337 | 37,861,536 |
| Same M2 slab assembly and scalar RLE1 | 65,153,692 | 65,153,690 |
| **Total** | **134,961,113** | **184,479,614** |
| **Named-stream model fills, including final output stores** | **955,316** | **750,404** |
| Retained visits / dictionary word emissions | 895,391 | 895,391 |
| Final route records | 895,391 | 362,977 |

The reader issues fewer dependent route records, but unpacking and emitting every
old word increases its instructions by 9,829,199. No compound words are introduced.
All counts include compiler-generated spills inside the sealed translation unit.
The source pin is 59132bc0b8bc6c2571da36c5f6d6f55e68729fb2; the reused instruction,
dictionary and leap sources are unchanged between it and this checkout's base.
The closest experiments are SWEEP.md's fill oracle and #3011's separate seven-edge
writer. This is neither seven-entry header packing, T120 piece coding nor delimiter
routing.

## Separating the work without hiding compiler boundaries

An additional `SPLIT_PHASES=1` build forbids inlining of only `coords21` and
`seal21`, so dynamic instruction attribution separates their bodies. Its **same
packet sequence** and output pass the same oracle. Its wiring subtotal is:

| Diagnostic 21i wiring component | Ir |
|---|---:|
| Per-row d/k coordinates, readiness, cursors and next counters | 67,205,319 |
| Temporary fragment parsing, dispatch, bounded overflows and calls | 55,315,375 |
| Packing and writing final 64-bit records | 10,602,315 |
| Wiring total | 133,123,009 |

The diagnostic total is **249,910,884 Ir**, implying **560.97 Ir per avoided fill**.
It pays call/return, aggregate-return and inhibited-optimization costs. Those costs
are real for that build, but are **not** silently added to the optimized total.
Inlining saves 65,431,270 instructions. There is no unique source-level partition
of the resulting fused machine instructions; the optimized combined subtotal is
reported intact. Even that cheaper implementation needs the 241.66 sensitivity.

## What is supplied, what is paid

The research driver supplies six SHA-verified raw BWT columns, maximal-run parsing,
shipped cutoff-16 induction, the two surviving node orders/widths, the unchanged
dictionary and its code sequence at terminal-byte splits, and dense-Psi audit
arrays. The counted writer cannot access that dense successor array. The supplied
code sequence is common dictionary interning work, not an ordinary edge table.

Both writers pay retained-label materialization, counts/prefixes, traversing live
nodes and splitting their widths at byte-class boundaries, and producing their
band descriptors. Ordinary wiring assigns bottom coordinates to live nodes first,
then emits 16-bit queue positions with paid four-epoch counts, consumes them and
writes its ordinary records. This is a flat-queue research control, not native
OutQ16's chunk allocator and epoch implementation.

21i records each top node's first band and band count while forming bands, then
traverses the surviving bottom-node order and each recorded range, backfills bottom
coordinates and writes its own bottom band-index stream. That stream and metadata
are **not supplied**. Every retained row tests d/k readiness, restores the omitted
left code, processes oriented fragments in uninitialized 32-bit slots and seals
64-bit records. IDs below 16 remain anchors. It never builds or reads ordinary
edges first. The driver retains ordinary edges solely as an outside audit oracle.

The native integration still owes retaining both linked lists in the endpoint
arena until backfill finishes, replacing these supplied compact node arrays with
actual arena-link traversal, dictionary interning in its real lifetime, allocation
and capacity policy, and interactions with induction/cache state. Source descriptors
are 12 bytes plus 4-byte top ordinal here, not SWEEP.md's proposed compact 8-byte
overlay. Common upstream parsing/induction/dictionary costs, allocator calls,
zeroing by driver vectors, oracle checks and CRC audit instructions are excluded.
The same scalar C++ M2 assembly is used in both arms; this is not a measurement of
the shipped Rust SIMD assembler. No native throughput or malformed-bzip2 claim.

## Memory and fill model

`model.py` reuses the pinned four-lane M2 named-stream replay, with a cold 1,024-set,
four-way, 64-byte, write-allocate LRU continuing from preparation through assembly.
It now charges run input, labels, histogram/prefix and cursor state, ordinary epoch
counts, live widths and bottom-node indices, first/count ranges, source dictionary
codes, 12-byte band descriptors (including straddles), top ordinals, bottom index,
32-bit temporary sends/receives, final records, reader/dictionary/slabs/maps and
final decoded stores. Arrays use the same set origin. The final stores are charged
at RLE emission; slab source reads retain the reference's range-at-a-time model.
This is a logical stream model, not tracing all real addresses: stack, instruction
cache, writebacks, prefetch, allocator behavior, CRC audit and other workers are
outside it. It gives neither side free full-table priming.

Temporary capacity is 4m bytes in 21i, plus 8m bytes packet capacity and m labels;
only 8 times the used packet count is final active payload. Ordinary uses 2m queue
positions plus 4m final records, m labels and 4,096 bytes of epoch counts. Both also
have 12 bytes/band descriptors, 4 bytes/band ordinals and 4 bytes/live node first
coordinate/range entries; 21i adds 4 bytes/live node counts and 4 bytes/band bottom
indices. Supplied node arrays, dictionary, slabs and output remain live. No reduced
peak allocation claim. Audit arrays are outside that implementation ledger.

## Checks and reproduction

- All six blocks in every arm match exact final bytes and CRC. Every candidate packet code and
  anchor boundary also matches dense Psi; all retained words occur exactly once.
- Nine anchor-seam shifts per block, five arms each: **270 checks**, including
  ordinary, 21i and three forced width rejections/replays. GCC ASan/UBSan passes
  the same set. The primary anchor remains fixed; the other 15 move by -4..4 ranks.
- Dictionary-code width, rank width and band-width-limit rejections return to paid
  ordinary formation/wiring, then the same reader and assembler. Fallback Ir is
  retained separately in rows 2/3/4; these are forced cases, not frequencies.
- Both optimized and split builds agree byte-for-byte between basic-block and
  per-instruction dynamic counters. No external calls are allowed in the counted
  kernel. GCC 14.2, exact flags and generated-source/binary hashes are in receipts.

From the repository root:

```sh
p=research/composition-probes/route-joining-21i-paid-screen
git fetch --no-tags origin data/admitted-bwt
mkdir -p /tmp/21i-data
git archive 41c03a5b22d630adb171231f5225da348b8055af admitted-bwt | tar -x -C /tmp/21i-data
python3 "$p/run.py" /tmp/21i-data/admitted-bwt /tmp/21i-build
SPLIT_PHASES=1 python3 "$p/run.py" /tmp/21i-data/admitted-bwt /tmp/21i-split
python3 "$p/model.py" /tmp/21i-data/admitted-bwt /tmp/21i-model
SEAMS=1 /tmp/21i-build/plain /tmp/21i-data/admitted-bwt
```

`instructions*.csv` columns: block, arm, CRC, decoded bytes, retained rows, final
records, label preparation, band preparation, bottom traversal, wiring, reader,
assembly, seal-body attribution, coordinate-body attribution. `fills.csv` uses
SWEEP.md's original schema: block, CRC, m, arm, minima, spills, packets, peak live,
table bytes, queue bytes, input, clear, bands, meet, store, edge, word, slabs/output,
reader, total. Same-byte weighting is by sums, not mean block ratios.

The smallest next dependency is a native-arena writer/reader implementation with
a credible reduction of the fragment/read instruction cost and explicit lifetime
accounting. This screen does not authorize that production change or an i9 run.
