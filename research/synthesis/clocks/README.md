# Locate a selector change without listing any interior code boundaries

Independent synthesis · 12 December. [Original address question](https://github.com/lmmx/mibz2/blob/ab72ff0c4/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1520-physical-cursor.md) · [Zero cuts](../zeroes/README.md) · [Code](clocks.hpp)

Ask for the interval of bits belonging to each coalesced run of the same selector and for the correct end of block. These intervals can then be decoded independently. This permission leaves a whole extra symbol reader in the computation. The goal of this experiment is to find the least evidence sufficient to skip a bit window without learning its symbols or all their offsets.

A small [census](rank.txt) modifies the prefix equivalence to distinguish end codes. There are still at most **14 states after a zero** on every one of the 1,606 pinned tables. Including RUNA and RUNB in the equivalence gives at most 16. Use the end-only version, adding a terminal absorbing state with zero charge for all future input. Count a leaf including the end code. This makes the state transition a function with values in a set of at most 15 states and with an additive cost. Store each entry in **one byte**, state in the low nibble, cost modulo 16 in the high one. All entries for a short bit string ending in zero fit a vector. Each table fits 4,096 bytes. For x followed by y, compose these vectors by

    (x & 240) + shuffle(y, x & 15)       with byte addition

This is exactly the action on the state and the cyclic counter. The identity does not depend on an absence of overflow.

## How much of the count can be read from another observation?

If the selected result is terminal, open the product recursively to check which event came first, end or selector change. Otherwise consider the window under the current tree alone. Give each zero and one strictly positive integer weights a and b. From bit length and population the window charge E is known without any parse. Write m and M for the minimum and maximum charge of complete codewords. If k arrivals were seen, E is at least the charge of all but the first completed word, plus a positive contribution from that first one if present. It is strictly less than (k+1)M because of the possible final incomplete prefix. Hence

    floor(E/M) ≤ k ≤ ceil(E/m).

Using zero weight on one letter in this argument can invalidate strictness, for example when an unfinished prefix already has the entire word's charge. An exploratory version with a zero weight has been replaced. Intersect any number of valid windows on k. With no terminal, sharpen by the known initial and final classes. Enumerate the internal prefixes ending at a zero in each class, including the root when possible. Call their least and greatest charges L and H. The sum of the k completed words has charge between

    E + L(initial) − H(final)   and   E + H(initial) − L(final).

These are the same unknown prefixes at each end that the state action already carries. Divide by the greatest and least **non-end** word charges, rounding inward. This corrects for partial words. When exactly one count k in the intersection agrees with the residue, accept it if it is strictly below the remaining selector budget. Skip the whole window and apply its state. Otherwise descend to the children in order until the deadline is located, using the same rule at each child. At a single fragment evaluate bits to find the deadline. An expired selector discards the speculative remainder even if the terminal state was seen there.

## What is proved and what is charged

[Trial](trial.cpp) · [Block rows](actual.csv) · [Report](report.txt). Same guarded fixtures and first payload address as in the zero-cut experiment. No true selector count, intermediate bit positions, rank values or length hints. Four policies use length, three bit weightings, nine weightings and nine with prefix corrections respectively. Every one of the 12 runs produced the 189,117 coalesced intervals, then a separate ordinary Huffman decode recovered every bit boundary, symbol, selector choice and actual EOB. One copy of the 431 blocks.

| Batch bits | Ambiguous count, length | Three | Nine | Nine plus endpoints | Whole batches skipped, last policy | Batches |
|---|---:|---:|---:|---:|---:|---:|
| 32 | 540,790 | 106,579 | 9,266 | 5,678 | 2,827,359 | 3,020,898 |
| 64 | 1,320,854 | 617,010 | 356,031 | 235,588 | 1,183,340 | 1,558,960 |
| 128 | 2,145,802 | 1,442,475 | 1,107,770 | 953,566 | 86,619 | 823,970 |

The ambiguous column counts all visited products, including those opened inside other products. Resolving ambiguity is separate from locating an actual selector deadline. In the last policy just one fragment per selector run needs local scalar deadline evaluation (1,262,731 fragment bits total). This does **not** include the extra work of building the products themselves. At 64 bits that takes 16,279,980 short table accesses, 147,802 wide crossings evaluated explicitly on all states and 14,868,822 SIMD compositions. This version also pays individual integer divisions for count certification. It does not satisfy the physical budget. The mathematical change is that inside each selector run all physical addresses for a batch can be determined from raw bits, and a counter that wraps can often certify consumption using its very own terminal and initial state. A practical new route would have to make both the acquisition and use of the actions much cheaper.

[Synthetic test](tiny.cpp) · [UBSan receipt](tiny.txt). 831,312 entry cases, 201,712 nonterminal overflows, 448,453 random symbols. A small obstruction to replacing the guarded operation by a single total one. Take canonical lengths 1,2,4,4,4,4 with end last. Start with four zero bits, then repeat 1010 or 1100 sixteen times. Both bit strings have length 68 and 32 ones, and their **entire folded vectors** agree. The counts are 36 and 20. The actual strings split the ambiguity by the smaller products. A sharper feature than population could help in such a case.

Run `bash research/synthesis/clocks/replay.sh "$w"` on an absolute [fixture directory](../diagonal/replay.sh).
