# What fresh `decode_parallel` still pays that the in-memory reader does not

Investigation `decoder-composition--chunk-congruent-placement`, 24 December 2026. Research only: no
`src/`, queue or release change. All timings are from a 4-vCPU VM (2 MiB L2 a core, 260 MiB L3,
16 KiB anonymous folios), four workers, direct route forced. **Nothing here ran on the i9.**

## Result

1. **#3940 closes the gap in decoder work.** Give both routes output memory that is already present,
   and master's direct route costs 8% more than the in-memory reader. With #3940 it costs 0 to 2% more.
2. **What is left is fresh pages, and they cost only the stage that writes them:** 9 to 15% of a call.
3. **Placing blocks early, at an offset predicted from the compressor's chunks, does not pay.** STOP by
   the rule in [RULE.md](RULE.md), with two follow-ups stopped as well.

| call, ms (40 rotated rounds) | fresh output | kept output | reader | fresh / kept | kept / reader |
|---|--:|--:|--:|---|---|
| master `8cc3954e`, `wikidata.bz2` | 92.9 | 81.7 | 74.6 | 1.162 [1.138, 1.186] | **1.088 [1.063, 1.114]** |
| master, held-out c03 | 101.3 | 93.3 | 86.8 | 1.092 [1.082, 1.102] | **1.082 [1.067, 1.097]** |
| master, held-out c07 | 109.3 | 100.0 | 93.7 | 1.107 [1.085, 1.129] | **1.082 [1.065, 1.100]** |
| with #3940, `wikidata.bz2` | 83.8 | 73.2 | 73.5 | 1.151 [1.125, 1.177] | 1.005 [0.989, 1.022] |
| with #3940, c03 | 95.4 | 87.0 | 87.2 | 1.090 [1.059, 1.123] | 1.019 [0.996, 1.043] |
| with #3940, c07 | 104.7 | 95.9 | 94.7 | 1.113 [1.093, 1.134] | 1.014 [1.007, 1.021] |

"Reader" is `BzReader::parallel_in_memory`, drained without hashing or copying. The master and #3940
rows are separate runs, so compare the ratios, not the milliseconds. c03 and c07 are the first 200
blocks of those chunks of the distinct prefix.

## Where a fresh call goes

Block time summed over four workers, `wikidata.bz2` (233 full blocks), #3940 as the base. Fresh and kept
output were rotated within one binary. Shares are of about 335 ms.

| stage | ms | share | does the reader pay it? |
|---|--:|--:|---|
| Huffman | 49 | 15% | yes |
| MTF and queues | 55 | 16% | yes, in its older form |
| induction | 58 | 17% | yes, less 3.4 ms of run metadata |
| wiring | 20 | 6% | yes, less 7 ms of run metadata |
| length edit | 4.5 | 1.4% | no |
| chase | 32 | 10% | yes |
| spelling, page cost taken out | 56 | 17% | yes |
| **fresh pages, all inside spelling** | **42** | **13%** | **no** |
| CRC | 9.5 | 3% | pays 10 ms more, for the run check |
| the 198 runts, whole | 4 | 1.2% | yes |

Outside the blocks: finding them 0.9 ms of an 86.7 ms call, freeing 0.7, shrinking 0.01. Workers are busy
98 to 99% of the epoch. Planning takes the same time with fresh and kept output (ratios 0.976 to 1.037,
no direction), which repeats #3912 on two more corpora. 2 MiB pages for all heap memory (glibc's
`hugetlb=1`) change no planning stage by more than about 3%.

So the only work left that is the direct route's alone is the metadata and the edit, about 15 ms. The
reader avoids those by paying 10 ms for a CRC that also looks for runs.

## The idea that was priced

The direct route needs a block's exact length before it can place it. That is why it collects metadata,
edits the dictionary, and leaves spelling to a later job. But lbzip2 cuts its input every 900,000 bytes, and
a chunk that overflows its block becomes a full block and a runt: 899,938 and 62, 899,970 and 30. The two
always add up to 900,000. So a chunk's place is known by counting chunks, and a wrong guess is caught by the
length and the CRC.

The oracle was given every place, and charged nothing for guessing. Call time against the base:

| arm | `wikidata.bz2` | c03 | c07 |
|---|---|---|---|
| 1: spelled at once, metadata kept | 0.971 [0.943, 0.999] | 0.967 [0.953, 0.982] | 1.014 [0.991, 1.036] |
| 2: metadata dropped, runs found while checking the CRC | 0.990 [0.947, 1.036] | 0.972 [0.950, 0.995] | 1.002 [0.983, 1.022] |
| 3: arm 1, built inside its own output pages | 0.992 [0.955, 1.031] | 0.987 [0.965, 1.009] | 1.012 [0.989, 1.036] |
| 4: arm 2, built inside its own output pages | 0.975 [0.940, 1.012] | 0.971 [0.949, 0.992] | 1.000 [0.983, 1.017] |

These are the second set of runs, whose raw rows are kept. An earlier set gave arm 2 0.987, 0.965 and
0.982, and arm 4 0.984, 1.001 and 0.997. Only printed medians of that set survive, and it agrees.

- **Step 1 fails.** Dropping the metadata saves 14.6 ms of 351 (4.2%). Finding the runs instead costs 10
  (2.9%). The rule needed a net 3%; it is 1.3%.
- **Step 2 fails.** It needed an interval wholly below 0.97 on both corpora. No arm has one on either.
- Every timed call's bytes were compared with one-thread `decode`.

**Building in the output pages** (arms 3 and 4) was a rescue, not a registered step. It moves the page cost
from spelling to MTF and removes the separate 900 KB buffer. In a simulated cache of 2 MiB, one worker's
share of the i9's, it saves 7,450 last-level misses a block. This VM shows no gain, and its L3 is 13 times
the i9's, so it cannot. #3936 already has an i9 recipe for the same lines by handing one buffer from stage
to stage, which needs no prediction. Its result decides whether this is worth returning to.

**A page tape of its own** came from counting bytes. A runt decoded into a buffer truncates the page tape, and
the next full block zero-fills it again: 186 of 233 blocks, 40 MB. Giving the tape its own vector made the
call *slower*, 1.014 [1.002, 1.026] over 160 rounds, against an A/A copy at 1.001 [0.990, 1.012]. STOP. The
raw rows of this run were not kept.

## Predictions

| | predicted | measured |
|---|---|---|
| metadata and edit | 4.5% (3 to 6) | 4.2% |
| run-aware CRC over the plain one | +1.2% (0.5 to 2) | +2.9%, missed |
| oracle over base | 0.96 (0.94 to 0.99) | 0.990, 0.972, 1.002: one of three outside |
| separate tape on `wikidata.bz2` | 0.992 | 1.014, wrong direction |

## Limits

- One VM, default build, no aligned build. The i9 has 4 KiB faults, 256 KiB of L2 and ten workers; fresh
  pages and cache pressure will weigh differently there.
- The arms ran only on the three corpora above. They had no tests, damaged inputs or safety review.
- In the base, #3940 was merged with master locally; its only conflict was in `frontier/ledger.tsv`.

**Reopen** if #3936's i9 run shows that dead scratch lines cost a resolved share of a call, or if a run check
in the CRC costs under 1% of block time.

## Reproduce

Base: merge `8cc3954e` into `c92ce3b1` and make `placed::contiguous::budget` public. `probe/routes.rs FILE
WORKERS ROUNDS OUT.tsv` gives the first table; on master, call `contiguous::decode_direct_within` instead. Apply
`arms.patch` for `probe/oracle.rs FILE WORKERS ROUNDS ARMS OUT.tsv` and the stage times. `probe/lengths.rs`
prints block lengths and `probe/bytes.c` counts bytes set and copied by call site. `python3 -I score.py`
rebuilds `results/score.txt`.
