# Fixed Huffman boundaries and one live root

**Stop.** A six-bit hop can recover the next byte offset from a
64-bit transition word using a variable shift. It still needs another
lookup for the bytes, and the compact book compiler cannot pay for itself.
The fastest paid comparison in the compiler screen took 1.242 times
production scanner CPU on Wikidata. No downstream or i9 bid.

## What to reuse

Each tile consumes W bits at a known address. Key the row by those W
bits and the preceding P bits. The incoming state is the number D of
unconsumed bits from previous tiles, from zero to seven. Whenever D
exceeds P, the earlier transition certified **every omitted bit is
one**. This uses the canonical code's long right spine without assuming
all long prefixes lie on it. Any dissenting bit forces an escape.

The compiler evaluates the existing 10-bit, up-to-three-symbol lookup
starting D bits before the tile. With fewer than ten bits available it
pads right with zero, then retracts whole labels that crossed the tile
end. A prefix fully consumed before the padding has the same labels
under every completion. Remaining width must fit three bits and the
omitted prefix must pass the test above. Pack the symbol count in the
top two bits, the remaining width times eight in the low six. Each
word stores all eight incoming cases. Zero means rejoin production
at the current symbol boundary. A deferred prefix with no emitted
symbol can have a nonzero transition. EOB, malformed entries and
exceptional 256 remain on the decoder's existing paths.

Six unrolled keys need no previous length. Only the variable shifts
chain. In parallel a second lookup at the recovered offset in the live
root spells all labels with one ordinary store. Counts advance the
destination and discard any excess labels. A batch starts on a symbol
boundary with at least 18 symbols of selector allowance. The maximum
destination offset before the sixth store is 15. On exit the reader
advances only by the consumed lengths, never by a deferred prefix.
The t version closes on a whole stock root entry at a refusal or tile
six. It tests the cost of extra lookups and branches on re-entry.

## What it cost

All times below are local single-core screens against the pinned master
compact scanner. Each invocation reads the original compressed bytes and
pays header, table, selector, escape, materialisation and release costs.
The separate r diagnostic decodes a block four times per parsed header
and pays the same reuse on both sides. No warmed table enters a normal
scan. No result here measures total decompression speed.

| screen | form | median CPU ms | paired CPU ratio, 95% interval | wall ratio |
|---|---|---:|---:|---:|
| 1 | stock | 70.62 | 1 | 1 |
| 1 | W5 P3 | 109.28 | 1.591 [1.450,1.744] | 1.611 |
| 1 | W6 P3 | 133.72 | 1.877 [1.779,1.981] | 1.912 |
| 2 | stock | 78.65 | 1 | 1 |
| 2 | W5 P3 build alone plus stock | 115.51 | 1.466 [1.212,1.774] | 1.439 |
| 2 | unrolled build plus stock | 99.21 | 1.200 [1.041,1.383] | 1.204 |
| 2 | W5 P3 unrolled | 101.47 | 1.242 [1.041,1.481] | 1.244 |
| 2 | W6 P3 unrolled | 101.20 | 1.270 [1.023,1.576] | 1.265 |
| 3 | stock r | 251.85 | 1 | 1 |
| 3 | W5 P3 unrolled r | 308.95 | 1.207 [1.122,1.298] | 1.210 |
| 3 | W6 P3 unrolled r | 283.20 | 1.134 [1.040,1.237] | 1.138 |
| 4 | stock | 70.09 | 1 | 1 |
| 4 | W6 P3 unrolled | 91.95 | 1.406 [1.218,1.624] | 1.438 |
| 4 | W6 P3 close | 95.01 | 1.372 [1.198,1.570] | 1.370 |
| 4 | W7 P2 close | 119.05 | 1.655 [1.464,1.872] | 1.670 |
| 4 | W8 P1 close | 140.67 | 1.939 [1.741,2.159] | 1.930 |

One warm round and 11 shuffled paired rounds per screen on Linux CPU 2.
Each sample covers two scanner calls. Raw nanoseconds in data/s*.tsv
include round zero. screen.py divides by two, uses /proc PID schedstat
at command boundaries for CPU and Rust Instant for wall. Intervals use
paired log ratios and Student t. The shared VM is noisy. Use within-screen
comparisons. The separate b forms build the map and keep stock traversal,
x unrolls compilation and shares one computed certificate limit per row,
v compares every such row to the simple compiler, p adds boundary proofs.

The occupancy census in data/census.txt uses true selector-run boundaries.
Row zero has runs, symbols, bits and symbols with at most 16 or 32 distinct
internal subtree shapes. Rows W=4 through 8 give tiles, symbols, empty,
over three symbols, over ten consumed bits, either excess, spans over
10/12/14 bits including carry, empty or excess, then spans over 15–18
bits. Of 15,526,700 six-bit tiles, 599,354 are empty and 866,415 exceed
at least one root limit. Increasing stride raises that excess to 2,237,389
of 11,621,439. The compiler alone exceeds the budget, and amortising it
or folding the closing entry fails to recover the traversal cost.

## Exactness and replay

Run `bash replay.sh /path/to/wikidata.json.bz2 /absent/scratch/path`
here with Rust 1.99.1, Python 3.12+, GNU tools, bzip2, CPU 2 and the git
base in PROTOCOL.md available. The driver checks both fixture digests.
The stage script extracts only the pinned src tree and requires unique
splice points. Native target, one codegen unit, opt-level 3, flat output
scratch and pooled division apply to every arm. Scripts preserve all
new measurements in the supplied directory.

Every timed form first matched the complete stock dump of 431 block ends,
24,978,868 compact symbol bytes, lengths and exceptional positions. The
first attempted fast compiler packed width eight before testing the limit.
It corrupted the count, failed with SelectorOverrun and earned no timing.
See data/refused-compiler.rs.txt. The fix checks the unencoded width.
The v comparison and independent p checks include all 1,398 enabled
books. For each incoming depth enumerate every admitted prefix and
completion through at least ten bits. Check the consumed lengths, count
and outgoing certificate of every accepted slot.

The original small damage test hit a 58-byte span. The replacement
adverse.rs checks an entire 41,624-byte span with 768 bit flips, truncated
prefixes and the original. All 1,073 transcripts agree, including emitted
bytes, reader positions and errors. data/more.log retains the results.
The p builds also compare full decoded output to bzip2 with CRC checks
enabled. These checks are regression evidence, not a proof for arbitrary
damaged streams. No production or dispatch change.
