# Reading bzip2's selectors by table, several to a byte shuffle

**Verdict: STOP for adoption.** The reader is exact and twice as fast as the shipped one, but
selectors are too small a part of a block. Inside the library it takes 1.0% off the Wikidata scan
and 1.2-1.7% with the table construction also compiled for AVX2. The frozen bar was 2%. A whole
one-thread Wikidata decode does not change measurably. Nothing in `src/` changes; the working
patch, with its tests, is [`library.patch`](library.patch).

All timings are from a 4-CPU Intel VM (Sapphire Rapids class, 2.3 GHz), one pinned CPU. Nothing
was run on the i9.

## Why selectors

The symbol loop is at its latency floor (`docs/journal/2026-12-19-hot-loop-chain-huffman.md`), and
two live investigations hold the cost at a selector run's end. What precedes the loop had no
investigation of its own: selector and code-length parsing was 5.1% of the scan in November, table
construction 7.7%.

## The mechanism

A selector is a move-to-front position in unary, over at most six groups. The next 8 bits
therefore fix a permutation of the group list, whatever the list holds, and fix which groups open
a run of selectors. A 256 x 16 byte constant table stores that permutation and the openings as one
`pshufb` mask, with the bits and selectors taken in the mask's spare bytes. One shuffle of the
list (one-hot bytes in a register) gives up to four opened runs and the next list. Seven such
steps follow a refill with no branch between them. Runs are stored as `(group, first selector)`,
so none needs its length before the next opens.

It needs six groups (every block of 2,400 symbols or more from the reference encoder). The scalar
reader keeps shorter lists, the last selectors, bad selectors and input near its end.

## Exactness

`screen verify`: all 453 blocks of seven corpora give the same symbols, fields and end bit as the
shipped reader; so do 62,827 truncations, 828 corrupted headers and 60,000 random selector streams
(42,116 read, 17,884 refused), errors and end bits included. With the
patch applied (variant 2), the library's unit tests and clippy pass, and the `block::` `miri_` tests
pass under Miri with AVX2. Integration tests, fuzzing and the independent safety review were not
done, since the patch is not proposed.

## Results

Candidate over reference; below 1 is faster.

| | Wikidata default | Wikidata JCC-32B | text default | text JCC-32B |
|---|--:|--:|--:|--:|
| Selector reader alone | 0.501 | 0.505 | 0.470 | 0.467 |
| Paid stage in the screen, held-out half | 0.965 | 0.969 | 0.955 | 0.955 |
| **`mibz2::scan`, variant 1** | **0.990** | **0.989** | 0.978 | 0.973 |
| **`mibz2::scan`, variant 2** | **0.988** | **0.983** | 0.978 | 0.972 |
| `mibz2::decode`, variant 1 | 1.001 | 0.999 | 0.997 | 0.995 |
| `mibz2::decode`, variant 2 | 1.001 | 1.001 | 0.995 | 0.995 |

Every Wikidata `decode` interval contains 1. `scan` also gains on records (0.967-0.973), random
(0.966-0.975) and runs (0.87-0.88); no corpus is slower. Raw output is in [`results/`](results/).

**Against the predictions.** The reader was predicted at 0.45 or less and measured 0.50. Its
simulated mispredictions fell from about 30,000 a pass to 238, better than the 60% predicted. The
screen's stage landed as predicted or better, but did not transfer.

**The screen overstated the gain.** The reader saves 0.56 ms of a 37.4 ms scan, 1.5% at most, yet
the screen showed 3.1-3.5%. `screen split` puts 1.3-1.6% of that on the changed run list alone,
with the vector path switched off in the same binary. That part does not appear in the library,
where only about 0.4 ms of the reader's 0.56 survives. The cause was not isolated; the screen
compiles the same reference source in another crate, so code placement is the likely one. A screen
of this stage should be read as good to about 2%.

**A void measurement.** The first library comparison linked one copy of the crate twice and read
1.000 everywhere. Its figures were discarded; [`library/`](library/README.md) says how to avoid it.

## What remains usable

- `library.patch`: an exact, branch-free selector reader. It could ride with a later scanner
  change that already needs new vector code and its safety review. Alone it does not repay them.
- A bound: with selectors free, the Wikidata scan would shorten by at most 1.1 ms in 37.4 (3%), on
  this VM. Further selector work cannot reach more.
- A streaming decode at 10 threads is limited by its one scanning thread, so 1-1.7% of scan is the
  most it could gain there. That was not measured.
