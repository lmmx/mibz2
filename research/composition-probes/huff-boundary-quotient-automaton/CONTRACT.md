# Frozen contract (24 December 2026, before any timed run)

Investigation `decoder-composition--huff-boundary-quotient-automaton`. Harness: the
`hot-loop-chain-huffman` copied-kernel screen (`research/hot-loop-chain-huffman-harness`
@ `2c2f5bb8cd`), whose arm A is `Huff::decode_run` verbatim; the current `src/huff.rs` is
the same code.

**Question.** Can the true codeword boundaries be carried by an exact automaton stepped at
fixed byte positions (a register shift from a stream-addressed load, 2 cycles a byte), so that
symbols are read by independent short lookup chains, in less time than the one serial chain?

**Why this is not a repeat.**
- Bit-offset chain, 7 cycles a lookup (#3723): the root load leaves the block-long chain. What
  remains on it is a shift and a scale.
- Compact entries lose multi-symbol capacity, two lanes spill (#2198): the 32-bit three-symbol
  entries stay, and there is one cursor, not two.
- Overlapping speculative lookups pay in table bytes and instructions (#3475): nothing is
  speculative, and no lookup is thrown away. The added table is at most 2 KiB, addressed by
  stream bytes known in advance, so its misses are off the chain.

**Input.** Every `decode_runs` call of a sequential decode of `wikidata.bz2` (SHA-256
`82f65ace…`, 431 blocks) and `ab gen` `text.bz2` (52 blocks).

**Exactness (void otherwise).** Symbols, symbol-256 positions, result, end bit position and
live bits equal to A on every block of Wikidata, text, records and random, and on truncated
and bit-flipped inputs, before timing counts.

**Rule.** 15 interleaved rotated rounds after a warm-up; statistic: paired median of arm/A.
1. *Ceiling* (automaton tables built outside the timer): if Wikidata is above 0.94 in the
   default build for every arm, STOP; construction cannot be repaid.
2. *Paid* (tables built inside the timer, every block): KEEP iff Wikidata <= 0.970 and
   text <= 1.000 in both the default and JCC-32B builds. A kept kernel goes on to a production
   port and whole-decoder timing.

**Budget.** At most eight hours, this VM only, at most ten arms, no workstation run without a
kept kernel.

## Addendum: outcome and later diagnostics (written after the runs)

Rule 1 failed for every arm (`results/ceiling-default.txt`), so the verdict is STOP and rule 2 was
not run. Ten arms were built, the budget's limit. The synthetic runs that follow it are diagnostics
of the cause and carry no keep rule:

- `no-failure-ceiling.txt` was meant to have no failed cells. Its census
  (`census-synthetic-6bit.txt`) shows 1.9% to 8.2% of cells did fail, because one-bit codes hit the
  three-symbol cap. It is kept, and does not support a claim about failure-free cells.
- `failure-free.txt` and `failure-free-real-runs.txt` add `SYNMIN=2` (no one-bit codes), and their
  censuses show 0.2% or less.
