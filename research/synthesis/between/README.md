# When a longer transfer is more expensive

[Question](PLAN.md) · [Why look for two local operations](../local_swaps/README.md) · [Programs](circuit.hpp) · [Continuation](../early_base/PLAN.md)

Take the actual supplied S letters in chronological order, primary mark, dictionary and T bands. The bands are consecutive in T. Each has an interval of consecutive S destinations and a word W to read in reverse. Its last forward letter identifies **which S letter takes the next slot** of this band. There is no need to acquire a histogram of S to initialize the per-letter band cursors. Assume correctly induced geometry. The experiment pays to recover every assignment from the actual retained letters and bands. Receiving those observations from the compressed stream is a separate unsolved cost here.

Write P(s) for the result of advancing the appropriate cursor and taking its S landing. Let X(y) be the word carried by the unique band arriving at y. Use consecutive windows of H S positions, giving the distinct letters within one window any fixed order (here first occurrence), and keeping the occurrences of each letter stable. U(s) is the sorted position. J at that position advances the same cursor as s did originally. Then P=JU. J consists of translations, broken only at group and band ends.

1. In each window acquire U and generate (X(Jx),Jx) as consecutive integer ramps, recording one transfer descriptor per piece. Apply U to give A(s)=(X(Ps),Ps).
2. Copy ranges of A in the same order of pieces. Apply U again. Read the first label from A in ordinary order and append the new pair. This gives exactly (X(Ps),X(P²s),P²s) at s.

A ramp is a 32-bit value with the low 18 bits counting positions, a transfer is its low field and a positive length above. An alternative at H=8 finds each distinct letter's occurrences in parallel with a byte comparison. For a match mask and start offset the eight ranks of matching occurrences are two table words added after multiplying one by the offset. All other lanes are zero. Adding the words across letters therefore gives the whole control for VPERMD, stored once and used twice. Wide loads and writes include seven slack records beyond the last position. Only answers in the specified range are used.

[Coverage](shape.txt). Transfer descriptors go from 13,634,328 at eight letters to **1,445,973** at 1,024. The 8-letter case actually has 1,845,356 windows out of 3,321,050 where no reordering is needed at all. But 8,217,566 groups contain only a single letter. At 256 letters only 47 windows preserve the identity order. At 1,024 even the transfers that now have good length need an expensive arrangement at each end.

[Checks](verify.cpp) on [3,500 synthetic and 233 actual blocks](check.txt). All first and second registers against a separate stable sort, poisoned workspace, then the pair chain from the mark with odd tail, actual dictionary words, reversal, RLE1, all decoded bytes and block CRCs on the real cases. The synthetic cases do not require a single lap.

[VM price](price.cpp) · [Raw](price.csv) · [Reductions](price.txt). Xeon 8573C one thread CPU 2, GCC 14, warmup then eight balanced rounds per large block. Medians of sums in ms per ×1. Same preallocated scratch and same ordered fold of identifiers from a single chain. No byte delivery, dictionary use during consumption, verification, small cases, service, or geometry preparation in the clock.

| Method | First | Second | Use | Total |
|---|---:|---:|---:|---:|
| Expand all T slots and assign singles | 46.479 | — | 166.270 | 211.381 |
| Directly consume bands for singles | 50.338 | — | 163.989 | 213.573 |
| Expanded T, pair by direct indexing | 47.448 | 23.654 | 125.809 | 200.487 |
| Direct bands, pair by direct indexing | 49.344 | 24.307 | 126.779 | 200.435 |
| Groups of 8 | 212.142 | 84.269 | 137.171 | 435.256 |
| Masks at 8 | 153.853 | 55.748 | 129.475 | 344.209 |
| Groups of 256 | 128.315 | 48.458 | 133.865 | 309.520 |
| Groups of 1,024 | 103.914 | 42.656 | 133.547 | 281.265 |

This is a reason to give up on reducing the number of transfers as the relevant unit of work here. Even at 1,024, just repeating the given permutations on the given ranges costs more than taking the whole second step by ordinary indexing. The first pass loses too. The explicit dense table is a competitive way of avoiding a conditional step at a band boundary. The [new proposal](../early_base/PLAN.md) asks for only those bits of the second step that change the physical cost of the first.

Run `bash research/synthesis/between/replay.sh "$scratch" "$data"` with absolute directories, the [pinned data](../diagonal/replay.sh) and, if exporting new geometry, the [Rust environment](../couples/export.sh).
