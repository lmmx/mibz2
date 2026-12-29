# Overrunning a Huffman run's end and rewinding it exactly

`decoder-composition--huff-run-end-rewind`, 24 December 2026. **Verdict: STOP.** The kernels are
exact and none is faster. An oracle that is told each run's length in batches for free saves only
2.6-2.7% of held-out Wikidata Huffman time, so no predictor of that length can reach the 3% bar.

**Question.** [The 19 December screen](../../../docs/journal/2026-12-19-hot-loop-chain-huffman.md)
priced each coalesced selector run at 43-59 ns beyond its symbols, 22-30% of Wikidata Huffman
time, and moved that price without removing it. Can the decoder instead run whole four-lookup
batches past the run's end, then rewind the reader by the surplus symbols' summed code lengths,
without a branch and without a table? The rule, predictions and three addenda, each written before
its timing, are in [CONTRACT.md](CONTRACT.md).

## Arms

| arm | run's end | rewind |
|---|---|---|
| A | production `Huff::decode_run`, verbatim | none (two tail loops) |
| W1, W2 | batches until the run is staged | lengths summed as nibbles, 12 or 8 at a time |
| W3a/b/c | batch count fixed before the run from the table's mean symbols a lookup, plus 0.5/1.0/1.5 modelled deviations | 15 nibbles, read from the run's end |
| W4, W4a/b/c | as W1, and as W3a/b/c | 15 byte lanes, read back from the write position |
| W3o, W4o | the exact batch count, supplied free: a ceiling, not a candidate | as W3, W4 |

A slow entry met at or past the run's end stops the batch undecoded, so nothing outside the run
can raise an error or end the block.

## Result

Median of 15 paired rounds against A. W4a was the best deployable arm on the even Wikidata blocks
(0.990-0.995 default, 0.992-1.001 JCC-32B) and was then read on the odd ones.

| corpus | W4a default | W4a JCC-32B | oracle W4o default | oracle JCC-32B |
|---|--:|--:|--:|--:|
| Wikidata, 215 held-out blocks | 0.9962 | 1.0064 | 0.9740 | 0.9729 |
| text | 1.0044 | 1.0111 | 0.9523 | 0.9592 |
| runs | 0.9974 | 1.0014 | 0.9701 | 0.9701 |
| records | 0.9942 | 1.0144 | | |
| random | 1.0124 | 1.0100 | | |

The bar was 0.970 on Wikidata and 1.000 on text, in both builds. Single rounds range about ±5-15%
on this VM, so differences under about 1% are not resolved. Raw output: `results/verdict-*.txt`.

Exactness: symbols, `256` positions, result and bit position equal A's on all 564 blocks of the
five corpora. On 4,000 malformed cases a corpus (truncated input, flipped bits, swapped selectors,
missing end) result and bit position agree, and symbols wherever the block completes
(`results/malformed-*.txt`); 400 more on Wikidata, text, runs and random agree with overflow checks on.

## Why it does not pay

- **Fewer mispredictions, same time.** In Callgrind's branch model W1 takes mispredictions from 4.0
  to 2.4 a run on Wikidata. It gives the time back: the exit still waits for the bit-buffer chain,
  the last batch wastes lookups, and the rewind's loads, sum and reload are latency on the chain.
- **The run's length is not predictable enough.** A one-group run needs 6.5 batches on Wikidata
  with a standard deviation of 0.97, and 0.83 remains after the table's own model
  (`results/batch-count-spread.tsv`). A counted loop therefore often falls short or overshoots.
- **Even perfect foreknowledge buys little.** At this VM's roughly 3.7 GHz the 12.0M Wikidata
  lookups cost about 22.7 ms at 7 cycles each, of 29.4 ms in all. The oracle recovers under 1 ms of
  the rest. At Huffman's 12% share of one-thread i9 time that is about 0.3% of a decode.

So most of the 43-59 ns a run is not a removable run-end price. It is a regression coefficient, and
probably also collects costs that merely rise with the number of runs, such as entries over 10
bits; that split was not measured. The frozen predictions (Wikidata 0.90-0.96, at least 12 ns off
a run) failed.

## A defect worth knowing about

The first oracle readings (1.17-1.22) were wrong: the arm took an extra count after each chunk
flush. Addendum 3's store-ordering hypothesis was built on them and is void as a finding, though
W4, written to test it, is the better rewind. Callgrind's shortfall count exposed the defect.

## Scope and reproduction

One VM (family 6 model 167 as reported, AMX, 48 KiB L1d a core), no hardware counters, no i9 run.
Not excluded: a decoder with a shorter chain. Production `src/` is untouched;
the harness's `unsafe` is confined to its feature wrapper and the oracle's counters.

`capture.patch` applies to `a3dff72abe`, whose `huff.rs`, `bits.rs` and `block.rs` equal master's at
`14d53ecf`. Capture as [its README](https://github.com/lmmx/mibz2/tree/research/hot-loop-chain-huffman-harness/research/explorations/hot-loop-chain-huffman) says, then in `screen/`:

```sh
cargo build --release   # and again with RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'
HRE_PARITY=1 target/release/hlc-huff-screen 15 A,W1,W4,W4a,W4o wikidata.dump   # held-out blocks
HRE_FUZZ=4000 target/release/hlc-huff-screen 0 W1,W2,W3a,W4,W4a,W4b,W4c wikidata.dump
HRE_ORACLE_TSV=1 target/release/hlc-huff-screen 0 A wikidata.dump   # batches each run needs
```
