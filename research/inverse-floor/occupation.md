# A certified hole carries its own command

CN b. Does the [exact eleven-level result](antichain.md) buy something in an actual first-use computation? It removes even the separate queues of commands **without any backward patch**. The same decision has a cost in dependent reads. This distinction matters for the search for a joint decoder.

## Invariant

Grow one reusable loan backwards. A source may itself still contain unfilled holes. Within the currently open source, track the greatest level of any issued long request. On closing a source of length n > 8, choose a representative of its CRC action in the affine family from [CI](effect.md). The high 32 bits are

    0..19     start of this donor from the right, before growth
    20..27    low eight length bits
    28..31    one less than the level of requests for this donor

The level field is an online decision, never read from an oracle or recovered by a later dependency pass. The full length remains in the live record. Every use adds exactly the same 64-bit operand to the shifted verification calculation and obtains an address and a class. Short effects give the literal spelling directly. The small overpaint goes into still unclaimed space. The proof for these operations is identical to CI since the modifiable part of the operand can be arbitrary.

Each long request deposits eight bytes in the left end of the space it will occupy. Pack the source start, length and previous head in units of bytes from the right, 20 bits each. Zero head means end, as the endpoint after a long request is strictly positive. New head is that endpoint. A class consists of one level and optionally one of seven length groups. Give each class one or four heads. Assign by local round robin. No other write at construction time touches these commands. Link words are loaded once before the bytes are overwritten. Work through levels in increasing order. Within one, both source safety and command safety follow from disjoint destinations, every hole in the source being at a smaller level, and exact boundaries even where a pair of vector stores within the destination overlap. Therefore reversed issue order works and independent lists may be traversed in any interleaving.

This is conditional on a 20-bit logical extent and at most 16 levels. Exceeding the level field is detected, with rejection in the experiment. A general decoder needs a wider or fallback mode. The whole accepted set had peak eleven, including both provisional orders. The output loan starts with 32 bytes of guard space and ends with eight. The resize policy in **every** arm retains the greatest initialized extent. The experiment uses already established exact weights and the number of bytes is known on entry.

## VM observation, one copy

[Writer](own.hpp) · [harness](own.cpp) · [auditor](owncheck.hpp) · [observations](own.tsv.gz) · [reduction](own.txt). All variants start from the same prepared weighted runs and partition and charge arrangement, walk, declarations, CRC and stream termination, writing the output, and ordered eight-byte sum including all seams. No supplied requests or schedules. Entropy, run acquisition, deciding weights, and preparing a switched completion for the two provisional orders are outside this experiment. One worker, interleaved randomized order within each block and repetition, hot prepared objects, assertions on. Seven marked repetitions, one for each of two provisional orders. Each has an additional untimed validation pass. Full trial checks every byte outside timed regions. Durations below are medians of the seven marked per-round sums over 431 jobs, in ms. Each column has its own median.

| Writer | Peak outside loan, B | Walk | Deferred write | Total |
|---|---:|---:|---:|---:|
| Immediate copies | 2,396 | 1,147.75 | — | 1,401.70 |
| Earlier [length groups](effect.md), stable | 297,476 | 1,089.28 | 30.51 | 1,367.29 |
| One list per level | 2,580 | 1,110.94 | 63.80 | 1,418.84 |
| Four per level | 2,772 | 1,111.37 | 45.52 | 1,413.18 |
| One per level and length group | 3,348 | 1,115.37 | 78.60 | 1,447.13 |
| Four per level and length group | 4,692 | 1,102.19 | 40.29 | 1,390.26 |
| Separate reversed queues by level and group | 436,396 | 1,124.98 | 40.04 | 1,418.42 |

Storage here counts only the writer object including its segment table, dynamic level stack and all its list or queue capacity, excluding the loan (peak 900,040 B in every arm). Common lookup structures, open frame state, verification bookkeeping, input and allocator overhead are excluded. 15,698,648 bytes of commands are written then read in the loan per copy, replacing the separate arrays. Short overpaint adds 19,690,083 logical bytes of stores. Nothing here measures DRAM traffic.

The four grouped chains took 0.5448 of the paired deferred phase with one, total ratio 0.9634 and lower total on 7/7. Against separate graded queues the paired write ratio was 1.0031 and total 0.9823. Against ordinary stable length groups the total ratio was 1.0158 with only 2/7 lower. Versus immediate it was 0.9853, 4/7 lower. **A reduction in extra storage and a strong dependence on the number of chains, no persuasive overall speed gain.** The walk remains much larger. This VM test does not price any physical i9 destination.

## Repeat

After [pivot](pivot.md), run `./own.sh && python3 own.py`. The independent graph traversal reconstructs all levels, origins, requests, list heads and stored words before consumption. [Run log](own.log) includes all 84 complete folds and twelve stream checks per fold. Both real and altered completions are checked on both provisional layouts. Corrupted CRC rejected. To run the small edge cases including 16 equal-size nested dependencies and level overflow under sanitizers use

    g++ -std=c++20 -O1 -g -fsanitize=address,undefined -fno-omit-frame-pointer -mpclmul -mavx2 -mbmi2 -Wall -Wextra -Werror -pedantic owntest.cpp -o ../../target/owntest
    ../../target/owntest
