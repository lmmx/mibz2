# One shuffle can keep the alphabet and write the answers

[Motivation](PLAN.md) · [Alphabet layout](masks.hpp) · [Chaining](payload.hpp) · [Control](control.hpp)

**Put a different piece of work in the same operation.** A low alphabet of twelve letters occupies bytes 0,1,2,4,5,6,8,9,10,12,13,14 in one 128-bit register. A further fifteen ranks occupy 0 to 14 in another. The other positions need not hold alphabet state. Take a packet with at most three positive moves, all below 27, only the last possibly of rank 12 or greater. Before **each** positive move close the old rank zero. Keep no pending byte. It is already in the register. For the packet the source of each such byte is some position of the entering low register. The three letters need have no relation. Rank repetitions and moving the same name repeatedly present no problem.

For fixed packet ranks the low shuffle simultaneously

* produces the new low alphabet except for a possible insertion at zero,
* places all closed letters in order at bytes 3, 7 and 11, and
* puts the displaced letter, if any, in byte 15.

The high shuffle likewise reserves its byte 15 for an entering low name. These are the sole possible exchanges since any high move comes last. Two shifts by fifteen bytes with OR complete both states. Unused slots may remain dirty. The **same** low shuffle, masked, supplies directly the high bytes of consecutive u32 output records. Fill the low bits with widths. Only a single unknown width crosses a packet boundary, advanced by the [highest-bit rule](../directors/README.md). Up to two interior widths can be closed, the second necessarily one. Three-word output advances by zero to three, with four addressable words at the current position. An initial fictitious unit is subtracted once. Rank ≥27 uses one high rotation at 26 and an insertion from a separate tail.

[Coverage](coverage.csv) is a preliminary valuation with group limits and the symbol tape supplied. The [executable](price.cpp) needs only lengths with canonical tables, alphabet, selector sequence, starting bit and actual padded payload of each fixture. Regenerate the root per active book, compiling each entry to a width action and a universal mask address. Refuse the first symbol outside the packet rule and all later symbols in that entry, call the regular single reader when necessary, observe selector switches and stop on the first end code. Same limited valid input contract as [the packed reader](../directors/README.md). There is no attempt to check arbitrary malformed input in these experiments. The [independent state test](check.cpp) exercises 284,096 groups, including every triple of codes in 0 to 27, 256 random sequences with high escapes and [address and undefined behaviour sanitizers](safe.txt).

## Measured objection

[Prices](price.csv) and [reduction](report.txt), all 431 blocks x1, shuffled 11 times on CPU 2 of the Xeon VM. Every run, including all 15,148,086 letters and widths, and every ending bit verified before pricing. GCC 14.2, Skylake target. Base uses three-symbol packed root to a byte tape with two bit masks and the four-shuffle 32-rank update from the stock design. Prior applies the earlier width packets then reads and replaces each of their records. All end with the same u32 records and no letter frequency table yet.

| Arm | Median ms | Paired / Base 10 | Wins |
|---|---:|---:|---:|
| Base 10 | 150.98 | 1 | |
| Base 9 | 153.73 | 1.021 | 5 |
| Prior 9 | 169.16 | 1.085 | 2 |
| Apply 10 | 147.00 | .949 | 7 |
| Apply 9 | 135.44 | .908 | 9 |

A [second run](split.csv) [prices separately](split.cpp) with books built just before the payload of the block. Apply 9 takes 16.27 ms to prepare, 131.81 to read and make runs. Base 9 takes 9.24 to prepare, 86.99 to read, 62.32 for conversion. The universal masks occupy 124,416 bytes and take .221 ms to initialize once on this VM, outside all trials. The prices are noisy. The common step saves physical work in the assisted comparison with Prior, but leaves 13.47M root decisions, additional tail actions and a real cost for applying the alphabet. Only 3,095,010 fast actions close two or more letters. Reducing visits to the symbol tape is insufficient as a rationale for another decoder. A faster common action must also remove a cost that stands between letters and the answer. A front charged on every block to a single scanner would be implausible here. Even a paid small whole-pool improvement would be short of the goal.

Reproduce checks with `bash research/synthesis/in_place/replay.sh "$scratch" "$data"` after [recovery](../diagonal/replay.sh). Run the resulting apply and pieces binaries with arguments `"$data/blocks" 11` for new prices. Reused buffers, headers, inversion, CRC, and final ordered service are outside the price.
