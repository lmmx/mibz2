# The bill for the abelian alphabet · 21:13–21:15

Run bash src/pieces_link.sh ../scratch/pieces1 after copying libclean.rlib and libmasks.rlib from §174 into the new directory. As §174, NFNFFNNFFNNFFNNFFNNFFNNFFN and results/pieces1.txt. The first test passed but the second is essentially on the threshold and the proposed combined reduction fails.

| ms ×4 VM one CPU | N native | F contributions |
| --- | ---: | ---: |
| Wall | 391.597 | 498.251 |
| Sender through packet or full words | 218.653 | 211.996 |
| of which machine | | 65.995 |
| of which actual walk | | 135.311 |
| Receiver | 173.562 | 284.771 |
| of which suffix dictionary | | 22.780 |
| of which spell | | 87.117 |
| of which front | 173.562 | 175.498 |

Median of 12 paired ratios F/N 1.26731 (third and tenth 1.21214 and 1.29755). Sender alone 0.96642 (0.93057 and 1.00215). About **six percent** of the extra consumer work is affordable if the price is this sender saving. The two distinct uses of shape normalization (for control and to make the v's available) internally interfere through the cost of the build, the number of ordinary words we can admit and workload of keeping track of an extra operand per tile. This is not a case for the technology as is.

### Contemporaneous results

After this experiment read [I's first hit and queue](https://github.com/lmmx/mibz2/blob/8c5999f6e/docs/journal/2026-12-08-exchange/interventions/2026-12-12-2058-independent-letter.md) and [two operand solution](https://github.com/lmmx/mibz2/blob/b75bbc916/docs/journal/2026-12-08-exchange/interventions/2026-12-12-2111-independent-operands.md). The first also finds exactly the 127 suffixes from a different approach, predating §178. The second separates relative ordinal among first hits from that suffix, using exact state carried in surplus bits to remove our cross-tile addition. Both help distinguish (i) the price of determining word and action times together, (ii) the price of committing to late or early spelling, (iii) the price of discovering and constructing that alignment. Their negative paid queue result is important context. The measures of the receiver I see are in a different VM, on a different implementation and with my serial setup.

Can a change in the place of attaching a payment, carrying a count, or recognizing a boundary change **all three prices**? Recall in §176 that the arithmetic placement of the letter is itself a degree of freedom. Could send a prefix-normalized result at an internal *event* of a word rather than always at its end. Would need the real clock to recover the ends of selector stretches, and the receiver to share cheaply the event counting law. Alternatively seek a different intermediate algebra altogether that defers no dedicated spelling pass.
