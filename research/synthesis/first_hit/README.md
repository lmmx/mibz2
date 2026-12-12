# The first hit and its suffix

[Plan](PLAN.md) · [Seat II's actual fixed-address clock](https://github.com/lmmx/mibz2/tree/eac80ebf460f33c223ccedc4a14dc3ba3c388d77/research/foundations/tile) · [Earlier theorem](../carry/README.md) · [Question from Seat D](https://github.com/lmmx/mibz2/commit/5bafdc2c1)

**More observed bits made the same letters cheaper.** All three methods use the same seven-bit clock and recover all 24,979,299 entropy symbols. The cheapest here uses every boundary in each 56-bit group. It still spends more on spelling than the scanner saved. This is a one-CPU VM result on the actual scanner. It does not decide the price with work transferred to other cores.

## Information

In a width w tile, given the book, raw bits and first end position d=1,…,w or none, no second consultation of the carried prefix determines the remainder. The first end resets. Use a table indexed by a binary 1 and the remaining w−d bits, exactly 2^w−1 keys. It gives the entire tuple of later symbols including their count and how many bits are left unconsumed. Prepending a complete code to a shorter entry builds the table. On an empty tile extend the prior unfinished suffix. Thus with every first-hit answer and each final valid extent known, every occupied tile can use just the **preceding occupied tile** and bits between to find the origin of its first symbol. Empty tiles in between add their widths. At restart use the known start. This parallel calculation requires finding those previous tiles. A scalar alternative propagates the origin. The key works equally for an explicit table of another compositional action on the suffix.

An end or long exception and a selector change still have to be acquired. Here II's original clock supplies the first clipped extent and the exceptional width, and an ending selector flag. It renews the grid at each stop or change. The final ordinary end can be in the preceding group. The reading side must preserve its position across an empty group. No second traversal of any Huffman tree is necessary. For the first symbol get the integer code of the observed length d and add the number of earlier leaves less the canonical lower bound at d, reduced modulo 256. The result is in the canonical list with at most 256 leaves. This gives one byte of letter after one indexed correction and one list read. Using only low bits **before** excluding extraneous prior bits of a short code would not be correct.

[Count and check](check.cpp), [results](check.txt). Across 431 blocks there are 13,399,926 seven-bit tiles including partial ones within ordinary extents. 244,875 empty. Of 13,155,051 occupied tiles, 9,550,457 take a first symbol from a prior tile, 243,696 with seven or more bits pending. 11,783,222 ordinary symbols are strictly later hits. There are also 41,026 exceptional completions, including EOB. Every first-hit suffix including partial ones fits the 127 entries. All symbols and the total number and ending position of each block verified against an independent decode. The same counts and answers under address and undefined behaviour sanitizers.

## Payment

[Three realizations](letter.hpp). D uses a scalar walk over all set bits. H takes only the first hit in each tile and the valid final extent, propagating the last origin and output position. It uses the same receipt storage with the extra bits still there. B computes eight first-hit origins from leading zero counts on the preceding mask and eight output positions by population counts on its prefixes. A pair of adjacent loads supplies two halves and their contexts. B always writes eight speculative tuples in order. An empty tile advances nothing. The following tuple overwrites any excess. The caller provides slack. A last clipped suffix may produce dead letters beyond the true count. All genuine completions in that suffix still agree by prefix decoding. Validation includes a guard after the slack.

[Real scanner](compare.cpp), [actual driver](trial.rs), [raw](price.txt), [paired statistics](score.txt). Pin ×4, 12 reversed-pair comparisons (six shuffled orders and their reverses) after one warm round. Rust 1.90.0 and g++ 14, Skylake code generation, one thread bound to CPU 3 of a shared Xeon Platinum 8573C VM. N is the original project front, M the published mask scanner with no letters in this harness. All others build the masks, build the canonical list and applicable table, spell to bytes and widen into the original vector. Include headers, all tables rebuilt on every block, stream handling, the stored CRC fold, calls and internal timing overhead in the totals. Before timing compare the entire real returned symbol vector and metadata with N for every spelling arm. D, H, B issue the same 99,917,196 symbols as N. M emits 7,124,164 mask receipts into recycled storage. No output checksums, MTF, inverse or delivery in this screen.

| Arm | Median ms | Spell alone ms | Paired ratio to N | Third to tenth |
|---|---:|---:|---:|---:|
| N | 248.48 | | 1 | |
| M | 123.70 | | .4896 | .4001–.5235 |
| D | 379.85 | 244.34 | 1.5303 | 1.3948–1.7685 |
| H | 368.25 | 230.34 | 1.4368 | 1.3354–1.7416 |
| B | 305.15 | 174.60 | 1.2283 | 1.0460–1.3490 |

The median of (B−M)/(N−M) was **1.455**. The saved scanner time has been more than respent on this one CPU. Comparing H and B mixes independent issue, speculative overstore and unrolling with the choice of observation. The extra bits are already there. This is not a causal estimate for increasing stored volume. The next test transfers work and receipts to the actual worker. The harder mathematical question is how to make **either** the first-letter operands **or** the entire spelling the natural output of the same byte actions that acquire the clock.

Run `bash research/synthesis/first_hit/replay.sh "$scratch" "$data" 3` with a fresh absolute scratch directory, [pinned data](../diagonal/replay.sh) and an available CPU. Omit the CPU to skip a fresh timing run. **Only for the exact checked complete input with valid trailer and this layout**. The private scanner does not accept arbitrary buffers, incomplete codes, untrusted inputs or alphabets over 256. It changes no shipped source.
