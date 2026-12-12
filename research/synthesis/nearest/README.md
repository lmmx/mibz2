# Use the next supplied strip on each side

[Question](STATE.md) · [Persistent right ends](nearest.hpp) · [Check](nearest.cpp)

We can locate both intervals of an arbitrary [disclosure](../insert/README.md) by **static** queries on just the original strips. On each side tabulate for every j the nearest strip to its right with smaller disclosure number, or the end sentinel. Visit the strips in decreasing coordinate, maintaining the increasing stack of numbers with all larger ones popped before pushing. The previous stack top is the answer. An intervening strip that caused a pop is both closer and earlier than the removed one. This takes a linear number of stack actions given the disclosure numbers in both orders.

At each supplied strip store a handle to the rightmost surviving band in the contiguous unconsumed space immediately to its left. To locate J start at its tabulated neighbour's handle. Walk down to J's upper endpoint, clipping if necessary and detaching any intervening exterior as the remaining list at that neighbour. The same procedure locates the other end. As in [simultaneous activation](../batch/README.md) a cut retains the right handle on both lists. Zip through J from the right, leaving the last unmatched portions at its new handles. A lower endpoint is exposed only on exhausting J. This exactly reproduces the individual right-to-left disclosure schedule. No dynamic predecessor search and no dense row directory. This implementation still sorts offline and keeps all retired handles.

[Verification](nearest.log). At all 86,991 synthetic disclosures compare the tabulated neighbour with exhaustive search and check the entire response including word IDs against the dense-directory version. Of 15,961 primitive examples, 13,766 give finished scalar output. All 431 pinned blocks and eleven configurations match the reference bytes and CRC. For descending width and ordinary L ties the per-block counts in [the ledger](nearest.csv) also agree with the earlier solver. Modes 2 and 3 use exact widths, 4 and 5 group by bit length, 6 and 7 by pairs of bit lengths (integer quotient of leading zero count by two). Even numbers break ties by L order and odd numbers by reverse L. In each pair the second direction has a particular advantage. The occurrences of one letter in F order agree with L order, so ties now move in the same direction as the search on both axes within that letter.

| Selection | Mode | Intervening pieces passed | Joins | Binary products |
|---|---:|---:|---:|---:|
| Above 16 | 2 | 1,926,179 | 865,946 | 1,052,153 |
| Above 16 | 3 | 1,405,728 | 862,466 | 1,047,692 |
| Above 16 | 4 | 3,527,875 | 985,497 | 1,183,595 |
| Above 16 | 5 | 1,037,936 | 969,801 | 1,177,612 |
| Above 16 | 6 | 6,983,574 | 1,079,788 | 1,305,450 |
| Above 16 | 7 | 878,753 | 1,049,699 | 1,288,784 |
| All but mark | 2 | 134,282,980 | 15,886,785 | 19,387,720 |
| All but mark | 3 | 6,239,955 | 15,849,530 | 19,352,548 |
| All but mark | 5 | 4,840,039 | 16,129,233 | 19,688,125 |
| All but mark | 7 | 2,100,887 | 16,979,744 | 20,500,274 |

These are sums for the 233 large blocks. The passes in the third column exclude reaching and inspecting the requested piece itself. For example the all-but-mark mode 3 still pays 30,276,554 stack pops, locating all 30,282,770 intervals and storing and using all the mate links. No speed estimate.

The large effect of tie direction suggests [deleting the neighbour table as well](../levels/STATE.md). Can the two clocks be advanced solely by lower-level mass visible at MTF time?

Run `bash research/synthesis/nearest/replay.sh "$w"` with w from the [fixture script](../diagonal/replay.sh).
