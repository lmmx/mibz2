# Forecast H: lean Huffman lanes (frozen before any code)

Replaces the Huffman stage from a block's first bit to its symbol array. Blocks 73 and 75 of Wikidata, by the present rules.
Shipped, all of region 1 for block 73: 656 k cycles, 1,298 k slots, 3,998 mispredicts; of this about 577 k in the lookup loop, 62-66 k in table building,
the rest header and selectors.

| cycles a block, lookup loop with its run ends and long codes | forecast | range |
|---|---:|---:|
| one lane | 460 k | 430-510 k |
| two lanes over two blocks | 305 k | 285-350 k |

Whole stage with the shipped tables and header: 540 k and 385 k. Saving at ten workers on x4: one lane 2.1 ms, two lanes 5.0 ms, less what
pairing blocks costs (blocks without a partner, a second symbol array read back from L3: 20 k cycles, 0.4 ms).

Stop: one lane above 520 k in the loop, or two above 400 k. An earlier pair of lanes (`drive_pair`) gave 0.89-0.92 of the stage on a VM, so the
model is on trial here too: these lanes must be shown to differ from that kernel in the trace (no tail loop, 13 slots a lookup and not 19).
Exactness: the same symbols, end bit and error as the shipped decoder on every block, on damaged blocks, on truncated input, and with
odd codebooks (one symbol, incomplete, over-subscribed, 20-bit codes, symbol 256, six tables or two).
