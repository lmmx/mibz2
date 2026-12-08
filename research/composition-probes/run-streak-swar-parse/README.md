# run-streak-swar-parse (decoder-composition lead 0, transfer II-T1)

**Verdict: STOP before building.** A broadword RUNA/RUNB streak parse with no table growth
cannot remove material scanner work on Wikidata, because the shipped root table already
takes short streaks a whole lookup at a time and most streaks are short. Counted, not timed.

## Question (frozen before the count)

Transfer II-T1 (claim `decoder-composition`, lead 0): within a selector group whose RUNA and
RUNB codewords have one length l, a 64-bit window is a row of l-bit fields, so a SWAR field
compare could take a whole RUN streak in one step and the bijective numeral needs no
per-digit work (word-algebra acow6, decoding delay of composed prefix codes; knuth-fascicles
pf1a 7.1.3 SWAR). Lead II's rule: count first; build only if the removable work, priced at
the measured scan cost, is a material share of the 16 ms gap.

## Method

`census.py` is an independent bzip2 parser (selectors, code lengths and every Huffman symbol;
no MTF or BWT) over the 12 windows of `origin/bench-data:windows/wikidata-20261019`
(sha256 of the concatenated per-file sums `49a7bd61…`), the 431 whole bench blocks.
Wikidata x4 is four passes of these blocks, so every ratio holds there and every count is x4.
It reproduces the 5 November binding census exactly: 24,979,299 symbols, 9,830,783 RUN
digits, 4,291,219 runs. Step models walk each coalesced same-table run as
`src/huff.rs::decode_run` does (no step past the run end):

- **M0**, shipped root LUT: B=10, up to three symbols an entry, each at most 255 and not EOB.
  2.092 symbols a step (the rle2-bitmap-huff-scanner census measured 2.08).
- **M2**, ideal hybrid: each step is the better of the M0 entry or, when the next symbol is a
  RUN digit and the table's two RUN codes have equal length, the whole streak (to the first
  non-RUN symbol, at most 56 bits). The select is free: an upper bound.
- **M2x**, as M2 for any RUN lengths: the ceiling of every streak-step parser, SWAR or not.

## Result (431 blocks; `census.json`)

| | value |
|---|---|
| RUN digits in equal-length groups / off by one / 2+ apart | 34.7% / 45.0% / 20.3% |
| commonest (RUNA,RUNB) lengths, digits | (2,2) 3.33M, (1,2) 2.22M, (2,3) 1.28M, (1,3) 0.94M |
| streaks of 1 / 2 / 3 / 4+ digits | 48.8% / 18.6% / 14.1% / 18.5% |
| streaks cut by a group end / a table change | 2.6% / 1.1% |
| M0 steps | 11,937,977 |
| M0 steps that start on a RUN digit (all / equal-length tables) | 3,286,140 (27.5%) / 1,069,765 (9.0%) |
| M2 steps, saving | 11,824,386, **-0.95%** (150,838 streak steps of 807,617 digits) |
| M2x steps, saving | 11,547,478, **-3.27%** |

**Price.** Restoring real scanning serially costs 71.48 ms on x4 (149.87 - 78.39; brief lead 0)
for 47.75M M0 steps, about 1.50 ns a step. An ideal free-select M2 removes 0.45M steps x4,
0.68 ms serial; the pool keeps about 30% of scanning visible (99.97 - 78.39 = 21.6 ms), so
about 0.2 ms of the 16 ms gap (M2x: about 0.7 ms). The select is not free: the streak test
would sit on the shift chain of all 11.94M steps (a branchless cmov adds at least a cycle to a
chain of about 7) or branch on the 1.07M equal-length RUN-first steps, of which only 14% gain;
either costs more than the 113,591 steps it removes. Per-digit stores are not a cost to
remove: the table stores up to three symbols with one 32-bit store a step.

**Run-builder side.** The other half of the operation (the run builder's per-digit reread)
was already priced with a free producer: lead 6a supplied the run shape at the i9 and bought
1.6 to 1.9 ms, unresolved (research/composition-probes/mtf-rle2-handoff-split/). So the
whole of line II, both halves free, is bounded near 2.6 ms of the 16 ms gap, and no producer
of streaks in the scanner is free (rle2-bitmap-huff-scanner V4a/V4b paid +11..+14 Ir/sym).

## What this closes and what it leaves

Closes II-T1 as specified (equal-length SWAR streak steps) and bounds every streak-step
parser at -3.27% of Huffman steps. Distinct from the closed LUT routes (K up to 10 at B=10,
ceiling -4.8..-5.1% of lookups): this tested steps beyond 10 bits and found less, because
the gain is in long streaks and they are rare. Leaves II-T2 (the record handoff) bounded by
6a's 1.6-1.9 ms ceiling; it is worth a build only with a producer that costs well under that.
Nothing here is timed; no i9 run is earned.

Reproduce: `python3 census.py <windows>/w*.bin > census.json` (about 60 s).
