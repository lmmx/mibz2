# A byte stride table on the Huffman chain, spelling off it

`decoder-composition--huff-stride-table`, 24 December 2026. **Verdict: STOP.** The mechanism is
exact, cheap to build and shortens the serial chain by a fifth, and the paid Huffman stage gets
4-7% slower on Wikidata. The chain alone, writing no symbols at all, would be only 4-6% faster.

**Question.** [The 19 December screen](../../../docs/journal/2026-12-19-hot-loop-chain-huffman.md)
found the four-lookup batch bound by a 7-cycle chain: shift, 4 KiB root load, shift. Wider roots
take fewer steps but carry the symbols in every entry and leave L1. Here the two jobs are split. A
4 KiB *stride table* of one byte an entry gives, for each 12-bit window, the bits and the number of
the whole codes (up to 4) it starts with, and it alone moves the bit buffer. Two reads of the
unchanged root, off the chain, spell those symbols. The rule and predictions, frozen before any
count, are in [CONTRACT.md](CONTRACT.md).

## What works

- **Chain length.** Steps fall 20% and chain cycles 19% on Wikidata's even blocks and on text
  ([census](results/census.txt)): 2.61 and 2.72 symbols a step against 2.08 and 2.17. That beat the
  prediction of 10-18%.
- **Construction.** One table is built from the canonical arrays by copying spans, with no search and
  no reference to symbols except the end and `256`. On held-out Wikidata it adds 2.5-3.5% of the stage
  (`Sb` less `Ab`), 1.6-1.7% on text.
- **Exactness.** Every table entry equals its definition on every book used, and symbols, `256`
  positions, result and bit position equal production's on all 652 blocks of six corpora. On 4,000
  malformed cases a corpus (five corpora: truncation, flipped bits, swapped selectors, no end) result
  and bit position agree, and symbols wherever the block completes ([log](results/malformed.txt)).

## What does not

Paired medians against production (`Huff::build_into` and `decode_runs`, verbatim), construction in
every arm, 15 rounds (9 for records, random and runs). The bar was 0.970 on Wikidata, 1.000 on text,
1.010 on the rest, in both builds.

| corpus | S1 default | S1 JCC-32B | S2 default | S2 JCC-32B | D1 default | D1 JCC-32B |
|---|--:|--:|--:|--:|--:|--:|
| Wikidata, 215 held-out blocks | 1.0635 | 1.0398 | 1.0665 | 1.0398 | 0.9619 | 0.9434 |
| text | 1.0402 | 1.0400 | 1.0541 | 1.0383 | 0.9438 | 0.9124 |
| runs | 1.0218 | 1.0510 | 1.0367 | 1.0223 | | |
| random | 1.0369 | 1.0157 | 1.0094 | 1.0002 | | |
| records (no stride table built) | 0.9926 | 1.0031 | 0.9933 | 1.0167 | | |

S1 is the plain kernel and S2 sums the steps' bit counts as one packed value. D1 is a diagnostic, not a
candidate: S1 with every root read and store of the fast path removed, so its positions are right and
its symbols wrong. It is the ceiling for any way of spelling beside this chain.

- **The spelling costs more than the chain saves.** S1 takes 14.2 instructions a symbol against
  11.4 (a second root read, shift and store a step, and the position between the two stores).
- **More lines are live.** With a simulated 32 KiB L1d, the i9's size, S1 has 4.2 times production's read
  misses, 2.09 M against 0.50 M a pass ([counts](results/callgrind-wikidata.txt)). This VM's L1d is
  48 KiB, so the i9 should not be kinder.
- **The chain is less of the time than its cycle count suggests.** A 19% shorter chain with the spelling
  free gives 4-6% on Wikidata, after about 3% for construction. Run ends, codes over 10 bits and
  the table's own misses do not shrink with it.

By addendum 1 the investigation stops when D1 is above 0.950 on the even blocks; it was 0.960 in the
default build (0.928 in JCC-32B). Two of the four allowed kernels were built.

## Scope and reproduction

One shared VM (Xeon, 2.1 GHz nominal, 48 KiB L1d), no hardware counters, no i9 run. Single rounds
range widely (0.70-1.51 of A in the worst arm), so differences of 1-2% are not resolved; the sign on
Wikidata and text is the same in all eight S1 and S2 cells. Not excluded: a 13-bit stride (26% fewer
steps with 4 codes, 8 KiB a book), or a producer that spells a whole step with one read and no wider
table. Either has to beat D1's margin first. Production `src/` is untouched; the harness's
`unsafe` is confined to its BMI2 wrapper.

The development timings quoted in addendum 1 were read from the terminal and not kept as files. S1's
there used the narrower gate; every result file uses the wide one.

`capture.patch` applies to `a3dff72abe`, whose `huff.rs`, `bits.rs` and `block.rs` equal master's at
`8cc3954e`. Capture as
[the 19 December README](https://github.com/lmmx/mibz2/tree/research/hot-loop-chain-huffman-harness/research/explorations/hot-loop-chain-huffman)
says, then in `screen/`:

```sh
cargo build --release   # and again with RUSTFLAGS='-C llvm-args=-x86-branches-within-32B-boundaries'
target/release/census 0 wikidata.dump
HST_PARITY=1 target/release/huff-stride-screen 15 A,S1,S2,D1,Ab,Sb wikidata.dump
HST_FUZZ=4000 target/release/huff-stride-screen 0 A,S1,S2 wikidata.dump
```
