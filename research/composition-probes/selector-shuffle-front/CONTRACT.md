# Frozen contract (written before any timing)

**Question.** bzip2 codes a block's selectors as a unary move-to-front stream over at most six
groups. Can one lookup on the next 8 bits give (a) the composed permutation of the group list
and (b) the group runs that open inside those bits, so that one byte shuffle consumes several
selectors with no data-dependent branch, and does the paid Huffman stage get shorter?

**Mechanism.** `read_selectors` today takes one iteration a group run: a `leading_zeros` for the
repeats, one for the new group's position, and a refill test, each with an unpredictable
outcome (189,117 runs on Wikidata, 132 symbols each on average). The candidate holds the list as
one-hot bytes in one register. A static 256 x 16 byte table maps an 8-bit prefix to a `pshufb`
mask that returns, from one shuffle, the up to four groups that open runs and the new list; the
same entry holds the runs' offsets, the selectors taken and the bits used. Runs are stored as
`(one-hot group, first selector)`, four at a time, the count advancing by the entry's number.
Seven steps follow one refill with no test between them. The scalar reader keeps every other
case (fewer than 6 groups, short lists, the last selectors, a bad selector, input near its end).

**Not this.** No change to `Huff::decode_run`, its tables, or a run's end (held by
`huff-run-end-rewind` and `huffman-overshoot-rewind`).

**Pins.** Reference: `src/block.rs`, `src/huff.rs`, `src/bits.rs` at the branch's base, compiled
from the tree. Inputs: `corpora/wikidata.bz2` (`bench/corpus.sh`, SHA-256 checked), and
`ab gen DIR 1`'s text, records, random, runs, pattern and onebyte. Odd-numbered Wikidata blocks
are held out: any choice between variants is made on the even ones, the verdict read on the odd.

**Exactness (void otherwise).** Every block: symbols, `256` positions, header fields, result and
end bit equal to the reference. Truncations at every byte of a header's selector region, and
random corruptions and random selector streams for 2-6 groups and 1-32,767 selectors: same
error, same end bit, same runs.

**Paid.** The timed unit is the whole `read_item_compact` call: header, selectors, code lengths,
tables, symbols, with the run list as the decode loop consumes it and the 4 KiB static table
competing for L1d. The selector reader alone is timed as a diagnostic, never as the verdict.

**Predictions.** Selector reader at most 0.45 of the reference on Wikidata; paid stage
0.970-0.985 on Wikidata and 0.98-1.00 on text; records and random within 1%. Callgrind
mispredictions (simulated) in the reader fall by at least 60%. Huffman is about 11% of a
one-thread i9 decode, so the whole decode should gain 0.2-0.3%.

**Decision.** Fifteen interleaved rounds with rotated order, default and JCC-32B builds. KEEP
(port and qualify) if in both builds the held-out Wikidata paid stage is <= 0.985 and text <=
1.000, records, random and runs <= 1.010. Otherwise STOP for this mechanism. At most three
variants.

## Addendum, before timing variant 2

Variant 1 passes the screen's rule (held-out Wikidata paid stage 0.965 default, 0.969 JCC-32B) but
inside the library the same source takes only 1.0% off `mibz2::scan` (0.9900 and 0.9894), so the
library is the deciding harness from here: `mibz2::scan` on all Wikidata blocks, base and candidate
linked into one binary, ABBA quads, default and JCC-32B.

**Variant 2.** Variant 1 with the whole header (selectors, code lengths, table construction)
compiled once more under `avx2,bmi2` and chosen by one run-time check a block. No source change to
the constructor and no new table: its clone and fill loops go from 16- to 32-byte vectors. (The
November dissection measured 20-27% off construction from such a build of a different constructor;
construction was 7.7% of the scan.)

**Prediction.** `scan` 0.970-0.980 on Wikidata. **Decision.** Port for adoption if Wikidata `scan`
is <= 0.980 in both builds and no corpus is above 1.000; otherwise the investigation ends with
variant 1 recorded and nothing shipped.
