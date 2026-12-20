# What must a bzip2 decoder do?

20 December 2026 · [Lean proofs](Floor.lean) · [Wikidata counts](counts.json) · [price and witness checks](check.py)

**Almost all input lines are compulsory. None of the intermediate arrays are.**
On Wikidata ×4 a decoder correct on arbitrary inputs must touch at least
733,009 of 740,934 aligned 64-byte input cells. A fresh, flat output requires
838,800,784 bytes. At the [cost map](../../cost-map/results/i9-prices.json)
prices used by [F0](../../../docs/journal/2026-12-19-whole-span-representation.md),
these two obligations cost **14.541 active CPU ms** together. Reading the
entire input costs just **0.003 ms** more on this scale. The large open
question is the cost of turning observations into ordered bytes under realistic
space and instruction constraints.

## Contract and proof boundary

Fix the input length and use independent, initially unknown cells. The result
is ordered bytes on success and the required error on failure. Include any
observable prefix on failure in that result. Require the block and combined
CRCs, stream concatenation and the project's malformed-input semantics.
The arguments need only distinguish success from failure or different bytes.
They apply to the supported non-randomised subset even for decoders with
wider support. No promise that the four copies agree, no trusted index or
previously validated input. A valid-only decoder need not verify stored CRCs.

Count input probes in a deterministic adaptive decision tree. Branching,
arithmetic, program size and local state are free. A parallel decoder can
serialize its probes in dependency order, and a zero-error decoder with
correct terminating paths can fix its coins. Charge all input access, including
through libraries or setup. Charge output separately as appending at most
w fresh bytes per event. A borrowed slice, pre-populated destination,
lazy view or checksum-only consumer changes the output contract. The format
alone doesn't require a DRAM store, or even a flat buffer.

[Floor.lean](Floor.lean) proves the following for **every** correct tree.

* `replay`, `necessary`, `attainable` give the exact pointwise optimum.
  A certificate for x is a list of cells such that **every** same-length
  input agreeing there has the same result. The trace on x is a certificate.
  Conversely test a certificate first, return the fixed answer on agreement
  and fall back to a correct decoder on the original input at the first
  mismatch. Thus the minimum is the shortest certificate length. The
  optimising tree can differ with x. An exhaustive tree reading all cells
  and labelling leaves by the spec also suffices, even with no oracle at
  runtime. Neither construction promises affordable code size.
* `packing` turns k alternatives with pairwise disjoint edit supports and
  changed observations into at least k probes on **the original input**.
  `requiredBits` forces each sensitive bit individually. These are lower
  witnesses for the optimum, potentially incomplete.
* `delivery` and `exactWrites` give exactly ceil(N/w) writes by counting
  and partitioning the actual returned string. This is N byte deliveries,
  or 26,212,525 events at w = 32, including a partial last write. It says
  nothing about N serial instructions. With arbitrary stores to initially
  uninitialised slots the same lower bound follows by coverage.
* `checkedField`, `eobHit` and `everyBit` specialise the argument under
  explicit local format premises below. `allFlips` evaluates the unary
  length calculation in the kernel. The framing argument, correspondence
  to [the reader](../../../src/block.rs), and corpus census are outside Lean.
  This is not a verified bzip2 parser or an x86 cycle theorem.

## Which operations survive?

| Work | Forced | Witness against a stronger charge |
|---|---|---|
| Read Huffman bits | One probe per sensitive bit in the bit model. All payload bits can be sensitive. In general hit every disjoint rejection edit. | The pair below permits skipping an actual payload bit. Multi-bit lookups also avoid one transition per bit. |
| Materialise MTF symbols | No symbol array, permutation update count or intermediate byte lower bound. | Feed each decoded rank directly to its consumer. The periodic family below even bypasses the MTF list. |
| Expand RLE2 or build BWT runs | The length and letters must have the right observable effect. No event per digit, maximal run or width-127 continuation. | Match a regular bit pattern and derive a power directly. Even ordinary streaming can accumulate a zero streak and append a range once. |
| Visit permutation rows | No positive universal number of LF, Ψ or retained-row probes per row, run or output byte. | A period fill visits none. The fixed-point example can ignore the other cycles after checking its template. |
| Construct return words | No tape, band, grammar rule or phrase charge. | A full stable-counting inverse builds Ψ and follows it from the primary for n steps with direct settlement, including repeated cycles. No elimination or return-word construction even on general inputs. |
| Emit | Exact logical length N after RLE1, with the tight width bound above for explicit delivery. | Pack w bytes. The pre-RLE1 n can be larger or smaller than N. |
| RLE1 | Preserve expansion and errors, including a missing count. No independent scan or action per quartet. | The periodic family has identity settlement. The unary family emits the final length arithmetically even with many quartets. |
| CRC | On success all 32 stored bits per block and per stream, in the bit model. No separate CRC pass or update per byte. | Compare precomputed values or compose repeated string effects by doubling. |

### Two sharp Huffman witnesses

Both use level 1, primary zero, one selector and two identical tables.
Bit offsets below are zero-based, MSB first. [check.py](check.py) contains
the complete streams and tests them with libbzip2.

* **All bits matter.** Alphabet {0}, canonical RUNA, RUNB, EOB codes
  `0,10,11`. At bit 208 put sixteen zeros then `11`. RLE2 gives
  65,535 zeros. Each five zeros spell four after RLE1, hence 52,428 bytes.
  Flipping zero i for i < 15 consumes the next zero as part of RUNB and
  gives 32,767 + 2^i rows. Flipping zero 15 terminates at 32,767.
  Either EOB flip exceeds 100,000 rows. An earlier error is also decisive.
  This justifies the rejection-or-length premise of `everyBit` with the
  rest of the file fixed. Inspecting all 18 suffices for this restricted
  problem. Concatenating these streams gives arbitrarily many independently
  sensitive payloads, even though their original bytes are identical.
* **Some bits don't.** Alphabet A,B with codes `00,01,10,11` for RUNA,
  RUNB, rank 1, EOB. Payload at bit 206 is `00 10 00 11` or `00 10 10 11`.
  L is ABB or ABA. Row zero is a fixed A in either case, so three steps
  give AAA, with identical CRCs. Test all other bits of the complete
  template, skip bit 210, and return AAA on a match. Concatenations
  admit one independent wildcard per stream. This uses accepted cyclic
  inverse semantics, without assuming an encoder would choose those columns.
  On a mismatch restart before exposing any output.

### Families without intermediate work

For any fitting m ≥ 2, the rotation columns of (AB)^m have L = B^m A^m
and primary zero can be used. With the same two-letter code as above, match
rank 1, the bijective binary digits for m−1 copies of the new front, then
the identical half, then EOB. Both ranks swap A and B. Ψ exchanges the
two halves at equal offsets. Write alternating A and B directly. For
m = 2^k both digit strings are k RUNAs, so a mask and length test suffice.
Check the entire framing, selector count, tables, size and CRC as part of
the guard. Allow arbitrary concatenations of these bounded blocks.

For growing run counts within a block take the accepted column
L = A(BA)^k, A = 0, B = 1, primary zero. A single RUNA then 2k rank-1
codes give 2k+1 singleton runs and the first row stays A. Choose 2k+1
divisible by five. Output 4(2k+1)/5 zeros directly. Likewise the all-zero
column of length 2^j−1 for positive j divisible by four gives many count
bytes from one run. None of these guards has to enumerate runs, rows or
quartets. Use a legal selector every 50 symbols and test the repeated
codes in packed chunks. Input and output charges remain. Failure of a guard
always delegates to the ordinary decoder, so the witnesses cover other
inputs and errors too.

CRC update over a string acts on the incoming 32-bit register by an affine
map over GF(2). Compose in string order, square for powers, apply the specified
initialisation and final complement once, then rotate and XOR the block results
in order. Alternatively tabulate the bounded family. With everything else
fixed, exactly one stored field value accepts. Each bit flip rejects, and a
32-bit equality test suffices (`checkedField`). The 1,724 block and 48 stream
fields force **56,704 bit observations**, already included below. This does
not charge a comparison instruction per bit.

These examples distinguish semantic rigidity from evaluation cost.
[Backward observability](../../../docs/journal/2026-12-20-backward-observability.md)
separates active MTF states when a distinguishing continuation remains
available. [Decoder algebra](../../../docs/journal/2026-12-20-decoder-algebra.md)
can transport that state through a fused computation. Neither forces writing
it between stages. Likewise [Cost.lean](../../lean-bwt/LeanBwt/Cost.lean)
counts n spelled symbols, m single-cycle tour hops and n−m removed width
**for its readout and elimination**. Width is not a count of instructions.
Even a minimum LZ parse constrains only a specified parsing language.

## A lower bound on this file, without a decoder model for the middle

At **any true Huffman code boundary** the table and selector are determined
by the prefix. Replace bits there by that table's EOB code followed by a
one. The prefix still reaches the boundary. Early termination must either
fail already or check the next 48-bit marker. Both markers start with zero,
so acceptance is impossible. This is the premise of `eobHit`. With code
lengths 1…20 the edit fits in at most 21 bits. In particular any 40 consecutive
payload bits contain a complete such witness (at most 19 to the next
boundary, then at most 21). A line need not be aligned to a codeword.
This reasoning assumes exact framing, not acceptance by a resynchronising
scanner that silently drops corrupt blocks.

[census.py](census.py) uses the existing offline header and canonical-table
reader to locate boundaries, checking the next magic, Kraft capacity, positive
code lengths, symbol and block totals. It keeps edits wholly inside the payload,
including EOB in payload length. For bit probes take successive disjoint
intervals in start order. For byte probes round intervals out to whole bytes
and keep disjoint intervals wholly within the payload. Each 48-bit marker
also gives 48 singleton edits (the two constants differ by more than one bit),
and the next 32 bits give the CRC edits. Those 80 consecutive bits hit at
least ten bytes per item, disjoint from the byte packing. For larger cells
mark a cell once if it contains an entire witness, recomputing offsets at
each copy. One witness per marked cell suffices. These are separate applications
of `packing`, never additive across models.

| Independent cell, aligned from file start | Forced probes ≥ | Read everything ≤ |
|---|---:|---:|
| 1 bit | 22,622,984 payload + 141,760 marker/CRC = 22,764,744 | 379,357,856 |
| 1 byte | 18,941,812 + 17,720 = 18,959,532 | 47,419,732 |
| 8 bytes | 5,855,829 | 5,927,467 |
| 64 bytes | 733,009 | 740,934 |

The file has 374,544,032 payload bits including EOB and 99,915,472 non-EOB
symbols. The 8-bit entry in `mandatory_cells` counts only **single-cell**
witnesses, hence the stronger multi-byte packing above. The aligned models
charge a whole final cell even if partial. These counts bound distinct cells
touched, not cache misses. Under a forward-only byte source that charges
skips, all 47,419,732 bytes are necessary and sufficient. Even the final byte
contains at least one combined CRC bit since padding is at most seven bits.
The header and code tables may impose further probes in the random-access
model. No optimality claim for the chosen packing.

## Price ladder

Use the i9-10900K `atlas_primitives.ns_10t` convention of
[span_model.py](../../whole-span/span_model.py), summing active CPU ms over
all workers. Put 0.006 ns/B on hot reads and 0.017 ns/B on delivered bytes
using its 32-byte copy proxy. The latter includes a source load that a
generator need not perform. These are **tariffs**, not proved minimum costs
of a load or store. No positive number of milliseconds follows from the
format alone. We charge no compute, scratch or code storage here.

| Add only work forced at this interface | ×4 active ms |
|---|---:|
| Flat output, N × 0.017 / 10⁶ | 14.259613 |
| Plus at least 733,009 × 64 bytes of aligned line probes | 14.541089 |
| Upper bracket on minimum I/O in that model, scan all 740,934 lines | 14.544132 |
| Exact forward byte input plus output | 14.544132 |

At the separate `ns_10t_wall` DRAM rates a cold full read costs 1.437 ms
and a fresh streaming write costs 52.006 ms. Perfect overlap would cost
52.006 ms, serial pricing 53.442 ms. The benchmarks for those rates are
independent. Shared bandwidth, write allocation, overlap and hot recycled
worker buffers change this comparison. Do not add these wall numbers to the
hot ledger or impose fresh-output DRAM traffic on lent blocks.

For comparison, restrict attention to the 932 Open blocks. The algorithm-free
internal permutation span has **zero** compulsory intermediate operations.
Assign its final output to this span for comparison, even though the original
span ends before settlement. Leave input with the front end. The resulting
output charge is 838,765,216 × 0.017 / 10⁶ = **14.259009 ms**. Neither
the old surround nor a pre-RLE1 buffer is compulsory.

| Open span convention | Active ms | Above final Open delivery | What enters the bill |
|---|---:|---:|---|
| F0 | 15.043 | 0.784 | Read 130,567,472 B of records and copy 838,790,648 pre-RLE1 bytes |
| F1 | 122.6 | 108.3 | Scan runs, eliminate strips, hop and dispatch even with free wiring |
| F2a / F2b | 258.8 / 385.3 | 244.5 / 371.0 | Different strip and cache assumptions |
| F3 | 379.8 | 365.5 | Fixed Open instruction streams at ideal throughput |
| 19 December measured span | 694.66 | 680.40 | Actual construction and consumption |

F0's excess is 0.783405 ms of internal reads and 0.000432 ms of excess
length. Its proximity to the whole-file number is incidental. F1 and F3
are conditional alternatives. Adding the historical 386.61 ms surround
and converting at 0.100882 gives the journal's 40.5 / 51.4 / 77.3 wall ms
for F0 / F1 / F3. That conversion is inappropriate for an unknown decoder.

## Where the other 1,066.73 active ms go

Use the same [stage definitions](../../../docs/site/stages/index.md) and
19 December default `10t_par_fused` anchor as the floors, to avoid mixing
parents. The measured whole is 1,081.268 active ms, 109.081 wall ms.
Deduct input once from scan and output once from settlement and spelling.
The table reconciles the total up to rounding. **Gaps are bills to explain,
not predicted savings.** The [20 December API comparison](../../../frontier/deltas/2026-12-20-release-0-5-34-apis-readback.md)
has different delivery contracts (e.g. 140.95 ms lent, 265.20 ms whole on
the candidate). Neither is a replacement stage breakdown.

| Gap | Active ms above transfer charge | Closest construction and missing step |
|---|---:|---|
| Marker discovery and Huffman parsing | 24.21 + 139.34 − 0.28 = 163.26 | Coalesced selectors and multi-symbol LUTs already share probes. The two-cursor STOP needs cheaply certified entry positions that recover speculative work while retaining exact EOB and error offsets. Reading fewer lines alone can save at most 0.0031 ms here. |
| MTF, RLE2 and their handoff | 129.09 | Direct RLE2-executing Huffman LUT removed traffic but grew the serial step from 11 to 56 instructions and lost triples (1.610× default). Keep the fast multi-symbol path and move rank/run effects off its dependency chain. B1 rigidity still requires distinguishable live states. |
| Pass 1 and rank queues | 133.63 | SplitMtf + FlatQ eliminates continuation and chunk bookkeeping. [Retained ranks](../../../frontier/deltas/2026-12-20-retained-rank-transfer.md) carry thin positions into both orders (98.614 → 94.494 wall ms at that parent). Need cheap counts and ranks without another scatter or penalties on refusal. [Stack STOP](../../../frontier/deltas/2026-12-20-worker-stack-split-flatq-readback.md) and [breadth disposition](../../../frontier/deltas/2026-12-20-retire-retained-rank-breadth.md) still apply. |
| Induction and return-word acquisition | 191.39 | A Rauzy grammar can retain joins and expand surviving roots. B4's 68.71% dead tape bytes indicate opportunity. [Seal census](../../composition-probes/seal-reference-census/README.md) finds only 1,139 exact repeats in 106,866 long requests. Reduce first-resolution and metadata cost through seal, beyond memo hits. |
| Wiring | 55.32 | Retained ranks and B5 relabelling can recover literal bytes from kept F. Need direct destinations and cheap recovery without a second gather. Packing links alone lost to escapes and construction. |
| Dependent tour | 152.29 | [LazyTunnel and ZeroRV](../../../docs/journal/2026-11-22-neon-teamwork-paradigm.md) skip parallel paths. ZeroRV removed 11.5–34.1% of rows yet lost overall. Discover compatible paths during existing construction, preserve primary, exits and multiplicity, and beat the already interleaved walk after spelling. |
| Spelling, RLE1 and CRC | 241.71 + 0.54 + 0.10 − 14.26 = 228.08 | Replace ordered spelling with previous-output copies or grammar expansion, and carry cut states into existing tiles. The fused measurement cannot identify independent RLE1 and CRC savings. See below. |
| Fallback, scheduling and other overhead | 0.86 + 12.79 = 13.65 | Retain the small plain inverse for exceptions. Reuse pooled buffers and ordered delivery. A replacement must account for dispatch, failed speculation, drains, errors and output ownership. |

Three distinctions matter for the last large gap.

1. **LZ77 from RLBWT.** [The literature audit](../../../docs/journal/monodromy/2026-11-10-rauzy-veech.md)
   gives Kempa's O(n/log n + (r+z) log⁹ n) route. Other conversions still
   take n moves. A small z supplies neither source coordinates nor a fast
   parse. [Local sources and emission envelopes](../../../docs/journal/2026-12-08-routing-and-spelling/README.md)
   approximate coverage. [Φ-copy](../../permutation-product-probes/phi-copy-spelling/INVESTIGATION.md)
   needs exactly r literals in its predecessor scheme, 7.19% of held-out n,
   before resolution. Price obtaining coordinates from bare cyclic L and
   primary, resolving dependencies, overlapping copies and short gaps.
   Pre-RLE1 references also need valid sources after expansion or separate
   history. An index built from decoded text begs the question.
2. **Grammar and RLE1.** Carry entering byte/run state, pending count,
   decoded offsets and error through a cut. A count byte can itself look
   like a literal. The scalar grammar-cut STOP saved about 0.20 ms/block
   on four workers but spent 2.07 ms acquiring cuts. Obtain labels and
   lengths during existing joins or use certified clean interiors with
   exact boundary repair. Piece-summary delivery failed even with oracle
   help. Avoid paying a whole extra traversal.
3. **CRC.** Fused L1 settlement is the comparison. Code-keyed summaries
   took 50.3 vs 13.3 ms on 116 held-out blocks. Combines alone took
   14.6 ms. Need fewer, longer contiguous pieces, parallel composition
   and bulk folding of residuals, including build and lookup costs.

See [dead-ends.tsv](../../../frontier/dead-ends.tsv) under
`two-cursor-same-table-scan`, `rle2-executing-huff-front`, `mtf-fold`,
`grammar-cut-emission`, `rle1-crc-piece-summary` and
`code-keyed-rle1-crc-census`. No frozen verdict changes. Compression
ratios, hypothetical skipped visits and isolated kernel gains cannot be
summed across these alternatives.

## Replay

One paper investigation on master 08237c70f, bounded to the eight obligations,
the existing prices and one pinned corpus. No prototype, timing or workstation
run. From the repository root with Lean 4.37.1, Python and NumPy, and the
bench-data ref 21f17ee6f available locally, run

```sh
d=research/explorations/decoder-floor
lean -DwarningAsError=true "$d/Floor.lean"
python3 "$d/check.py"
work=$(mktemp -d)
git archive 21f17ee6f windows/wikidata-20261019 | tar -x -C "$work"
python3 bench/cells-gap/corpus.py bench/wikidata.json "$work/windows/wikidata-20261019" "$work/wiki.bz2"
python3 "$d/census.py" "$work/wiki.bz2" > "$work/counts.json"
diff -u "$d/counts.json" "$work/counts.json"
```

The [corpus manifest](../../../bench/wikidata.json) pins each window and the
11,854,933-byte input. The previous span's stage ledger comes from
`origin/evidence:par-fused-i9/run-20261219T211146Z.tar.gz`,
`plan_comparison.json`, default stage residuals, field `meas_ms`.
