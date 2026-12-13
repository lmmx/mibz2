# A clock from the lengths alone, with exceptions · 20:29–20:32

The last-group shortcut does not work. On 378 of 431 blocks there is at least **one whole unused selector** at EOB. This is a legal bzip2 stream. Any claim about terminal bits derived from selector count alone needs to deal with it.

For a complete canonical code put $D_0=1$, $D_i=2D_{i-1}-n_i$, with $n_i$ the number of words of length i. At depth i the $D_i$ surviving proper prefixes occupy the rightmost nodes, numbered j from right to left starting at zero. Reading bit x from j goes to $2j+1-x$ one level deeper, where numbers below the new D are survivors and all others are leaves. The EOB leaf, last of its length, has number equal to D there. No other knowledge of the symbol permutation of this codebook is needed for the clock.

Put a ceiling h on ordinary word length. Mark a stop at every residual node at the ceiling, and at EOB. Intern (left child, right child) pairs bottom up and stop even earlier if both children stop. No enumeration of the $2^\ell$ longest bit strings. If a continuation hits stop we know there were no more ordinary completions beyond the last reported one up to that point. Start there and decode the exceptional word to full depth by the D rule. Restart at root if necessary. A speculative group may cross a selector change before the stop, in which case take the earlier endpoint. The stop indication is **outside** the live choices for continued decoding. A sign flag can set a different path after an ordinary group of speculative tiles.

src/clock_tree.cpp and clock_tree.hpp. Build as in §168, plus the sanitizer control. Checks every code on every used book against an independently built tree. For each choice k of shared bits, take the greatest h with ≤16 live states after any k-bit history. The ceiling test counts actual occurrences. Results in results/clock_tree.txt and clock_tree-san.txt agree. For the true stop model, including the whole final selector through EOB, total 93,636,008 bits.

| k | Exceptions of 24,979,299 including EOB | Their bits | Earlier ordinary bits in the same 56-bit groups |
| ---: | ---: | ---: | ---: |
| 0 | 226,025 | 2,518,982 | 4,711,040 |
| 1 | 41,026 | 528,391 | 992,198 |
| 2 | 16,646 | 221,507 | 403,056 |
| 3 | 2,568 | 34,954 | 64,575 |
| 4 | 446 | 4,076 | 11,793 |
| 5 | 431 | 3,849 | 11,403 |

The last column is diagnostic. Count bits from the latest group start up to the start of each exception, restarting the grid at each exception end and selector change (coalescing adjacent equals). If the exception only becomes visible in the **next** group a restart could operate differently. The counts are not the work of an implementation.

As a sensitivity control suppose the true last selector were known and the end test were omitted. In 24,969,550 earlier symbols (93,607,142 bits) there are 20,675, 381, 13 long words for k=1,2,3. There are just 948 raw lookalikes for the EOB code of the local book starting anywhere in this region, including unaligned and crossing positions. A separate search would have to be bought. The code length for the EOB word is maximal (all ones) in 1,592 of 1,606 books.

Chosen first treatment. k=1, b=7, pair the next-state table with a table of **actual completion masks** for the same alignment. One shuffle on the recurrence plus one off it. Pack masks for eight tiles, popcount once. The high bit of the byte of a seven-bit tile signals a stop, including in the middle of a group. All earlier completions retained. Use select in the actual masks to clip both selector and exception. This should avoid the rechecking column entirely. It doubles storage from 4 to 8 KiB per book against the cheaper count scheme, while letting the worker have **all** boundaries as evidence immediately. Construct the whole thing by the same action composition as is used to read. The price to compare is the native full reader's VM scan (headers, table, symbols). Is a mask just as expensive to generate as all the letters?
