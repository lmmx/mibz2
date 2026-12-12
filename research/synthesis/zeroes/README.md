# Boundaries at physical addresses chosen before a parse

Independent synthesis · 12 December. [Question from the physical reader](https://github.com/lmmx/mibz2/blob/ab72ff0c4/docs/journal/2026-12-08-exchange/interventions/2026-12-12-1520-physical-cursor.md) · [State sets](../quotient/README.md) · [Actions](zero.hpp)

There is a bounded answer to the successive-start question. Within one selector run, fixed bit windows can acquire **every** possible code boundary by composing small actions at positions that need no previous code length. The next selector run's bit address still needs the result of the previous run. The implementation is a proof of operation, and it spends too much per physical byte.

## Choose the interface by looking only at the bits

For the tree in use identify internal states having the same boundary events on every continuation. Let Z be the image of this set on reading a zero, including reset on a leaf. It contains the root and has size at most 14 on the pinned tables. Every bit string ending in zero gives a map Z→Z and an ordered mask of completed codes for every element of Z. Every short such string has a compact key. Remove the final zero and instead put a leading one. Through length eight this gives exactly 255 keys. For each key store 16 bytes of ending states and 16 of masks. The masks record leaf positions, never zero positions.

At a known selector run start, put a physical grid every eight bits. At each grid line take the last zero **up to** that bit, or the start if none. Each such position is a query on the input bits alone. The implementation advances a running last-zero position over empty bytes. A parallel implementation can take prefix maxima or search backwards over the all-ones bytes. For two successive cuts at most eight bits apart use the short key. If more than eight, the crossing part is all ones up to the first zero in the later byte, including that zero. Its suffix fits in the byte. Only the first part may still be long, and it is determined by length. This version evaluates such runs bitwise and charges them separately.

The ending-state map for concatenated windows is an indexed byte shuffle of the second map by the first. One balanced reduction and a downward pass recover the entry maps at all internal windows. One further shuffle per short window gives the full set of masks for all possible inputs at the start of the batch. Only then select the incoming state. Gaps with a long crossing get their masks from the actual entry state. Successive batches can have their maps prepared without knowing earlier state results. This proof program processes batches in order. It enumerates the selected positions individually for checking.

**When to stop.** Read groups of 50 symbols with the same selector as one run. End at that exact count, ignoring speculative answers beyond the cut. End earlier if a symbol has the end-code length and equals the end-code bits. Checking the final group alone would fail. On 378 blocks one to seven selectors in the header are unused. An initial version incorrectly assumed all listed groups were needed and failed on the first fixture. The corrected function sees the selector list, canonical tables, first payload bit, original bytes and guarded lookahead. It gets no interior start or true selector count. The separate fixture loader also fully parses to provide references. After acquisition a worker takes each pair of consecutive ends, indexes the canonical list by the resulting bit string minus first at this length, and checks each symbol. Speculative bits are harmless under the stated guard and complete tables. General streaming buffers and errors are outside this experiment.

## Charges

[Trial](trial.cpp) · [Rows](actual.csv) · [Totals](report.txt). 431 blocks, 189,117 coalesced runs of selectors, 24,979,299 starts in 93,636,008 payload bits, 36,632 comparisons to a possible end code. All exact. The speculative excess includes both overshooting and the unfinished suffix of ones at a batch boundary. The largest distance between successive cuts was 24 bits.

| Physical bits per batch | Batches | Bits inspected on grid | Short table reads | Long crossings | Extra complete symbols seen |
|---:|---:|---:|---:|---:|---:|
| 16 | 5,948,883 | 95,182,128 | 15,534,886 | 140,134 | 382,534 |
| 32 | 3,020,898 | 96,668,736 | 15,775,150 | 142,483 | 813,739 |
| 64 | 1,558,960 | 99,773,440 | 16,279,980 | 147,802 | 1,707,842 |
| 128 | 823,970 | 105,468,160 | 17,209,085 | 157,443 | 3,442,778 |

At 64 bits there are 14,868,822 shuffles each way plus 16,279,980 mask shuffles in the explicit algorithm. 44.51 logical bytes of table reads per payload byte, **before** loads to locate the cuts, any long crossings, the writes of the starts or the actual symbol reads. These are requested bytes, not cache misses. The trees need 1,606 times 255 entries and 32 bytes per entry, with capacity for six active tables per full block. The oracle time is irrelevant to a 10 GB/s claim. The scanner should perhaps be asked for just the count up to a stopping condition. That would trade a full phase mask for an additive effect and pay for the rest at the worker.

[Exhaustive and synthetic checks](tiny.cpp) · [Receipt](tiny.txt). 65 canonical length distributions on 2–9 leaves. Every 16-bit input and every starting state in Z. Random longer gaps up to 131 preceding ones, plus 1,000 streams with changing selectors, non-byte starts, arbitrary end symbols and up to 13 extra selectors. The fixture implementation has a size guard on Z. It makes no universal 16-state claim.

Run `bash research/synthesis/zeroes/replay.sh "$w"` on the absolute [fixture directory](../diagonal/replay.sh).
