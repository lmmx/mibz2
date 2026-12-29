# The MTF front writes the backward table: predictions and rule

Investigation `decoder-composition--front-written-rank-table`, 24 December 2026, source `9eaca3b5`. English Wikipedia
articles are a secondary target ([decision, PR #3973](https://github.com/lmmx/mibz2/pull/3973)); Wikidata x4 stays the
objective and is measured apart.

## Seen before this file

The twelve windows of `enwiki-fallback-route/results/windows.tsv` (hashes re-checked), shipped code with stage clocks,
one pinned worker of a 4-vCPU VM (Xeon, 2.1 GHz, 2 MiB L2), best of 3 calls in each of 3 rounds, ns a decoded byte:
Huffman 0.90 to 0.99, MTF front 0.77 to 0.88, table fill 0.65 to 0.74, walk and join 1.73 to 1.85, RLE1 plan 0.12,
finish 0.28 to 0.29; the call 450 to 491 ms for 97.2 MB. This VM walks faster than the one of the earlier record
(2.57), so only ratios taken on one machine are compared.

One zero-code screen: huge pages for every large allocation (`glibc.malloc.hugetlb=1`) moved the walk by 1 to 5%. It is
not pursued.

## Mechanism

Today the front writes run records, sums the counts, and a second pass turns the records into the table: entry =
byte | (bucket base + rank) << 8. The bases need the whole block's counts, which is the only reason for two passes.

Here the front writes the table directly with entry = byte | rank << 8, the rank being the byte's count so far, which the
front keeps anyway. Each walk step then adds its byte's base, from a 1 KiB array: `next = (q >> 8) + base[q & 255]`. No
records, no fill. The 3.6 MB table is written once, in order, as now.

**Routing, exact and early.** Open is never tried on a block with r/n >= 0.21. The front's first pass counts the
literals; every literal has a record and n <= max_len, so `100 * literals >= 21 * max_len` implies that route. Other
blocks, all of Wikidata's full ones among them, take today's code unchanged.

**Not the closed neighbours.** The Column route's fused MTF to relative LF (dead-ends row 71) reached -4.2% on `random`
and -0.7% on `records` against a 5% bar, where the fill was 8% of the block; its verdict is scoped to that route. Here the
fill is about 15%, and it follows a record array that also goes. `tiled-lf16` shrank the entry to 16 bits and lost on
text to its construction; the entry here stays 32 bits and construction is the saving.

## Predictions, before any run of it

| | quantity | prediction | interval |
|---|---|---|---|
| R1 | front, writing the table, against front + fill | 0.72 | 0.60 to 0.90 |
| R2 | walk and join against shipped | 1.06 | 1.00 to 1.15 |
| R3 | front + fill + walk and join against shipped | 0.92 | 0.86 to 1.01 |
| R4 | whole call, one worker | 0.945 | 0.90 to 1.01 |

## Rule

Whole calls over the twelve windows at one and four workers, randomised paired rounds with an A/A copy of the
shipped binary, exact output against libbzip2. Budget: this VM only, at most three spellings of the front's store and
of the walk's step before the deciding run; the deciding run is made once, on the spelling fixed before it.

- **STOP** if R3 is not under 0.95 on the fixed spelling.
- **Carry on to a production patch** if the whole call's 95% interval is below 0.97 at one and at four workers.
- Between the two: record as a small gain, no production patch from this evidence.
- Wikidata must take the shipped route on every full block (counted), with its call time inside the A/A's interval.
- `text` and the breadth corpora must not lose more than the performance policy allows.
- Held out until the code is fixed: twelve windows of 2 MB at `(i + 1)/13` of the dump, as the earlier record reserved them.

## Spelling fixed before the deciding run (08:40Z)

Two spellings of the front's store were compared by eye over four rounds of the stage clocks: one 8-row store and a loop,
or two 8-row stores and a loop past 16 rows. The second was a little shorter each time but one and is the one kept
(`prototype.patch`). The walk's step has had one spelling. The deciding run is `pair.py` with 16 rounds: shipped, a copy
of the shipped binary, and the candidate, in random order within a round, on the twelve windows, at 1 worker (pinned) and
4. The held-out windows have not been fetched.

## Correction after the deciding run, before the run it asks for (24 December)

The deciding run passed the rule (0.890 at one worker, 0.912 at four), but its comparison was confounded. `pair.py` decodes the
twelve windows twice in one process, and the arms do not get the same share of the previous calls' freed output back from
glibc: 12,000 minor faults against 20,000 at one worker, 15,000 to 18,000 against 25,000 at four, in the candidate's favour. On `text` the difference
goes the other way. With glibc's mmap threshold fixed, so that every output is fresh, the production version gives 0.996
[0.948, 1.046] at one worker and 0.959 [0.946, 0.973] at four.

The question is fresh whole-output decoding, so the comparison that decides is a fresh one: the twelve windows as one
stream of 97.2 MB, one call in each process, the default allocator, `dpair.py`, 24 rounds, one and four workers. The
thresholds stay as frozen: both intervals below 0.97 to put the production patch forward; otherwise a small gain is
recorded and the patch is not put forward. It is run once.
