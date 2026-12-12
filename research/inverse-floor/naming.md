# Cut the dependence of addresses on answers

12 December, CM24 a–c. Continuing [address permutations](choices.md) and [advance notice](advance.md). A constructive change to the destination on the pinned one-cycle blocks. It is possible to name every step before receiving a single outgoing address, choose the steps from L and the mark, and pay a smaller *modelled* serial service charge than with order-coded lines. The important unsolved cost is generating those steps and their answers quickly enough. No new i9 timings.

## A permanent name

The earlier 16 slots per line were a restriction. Let an occupied line now have h front slots and t back slots. A front slot contains a little-endian string of 1 to 3 raw bytes and a high byte recording its length. A back slot contains an outgoing address. Pack visits in increasing rotation rank. Reuse a matching descriptor if present, otherwise allocate the next front slot. Allocate a back slot from the end towards the start. If they meet or adding the descriptor would exceed four, start a new line.

Combine a 30-bit back-slot index i with the two-bit descriptor number j in its high bits. The name points both to the next address at i and the spelling at (i & ~15) + j. Both share a line. On admission, neither word can ever have to move. Incoming references can be emitted even before the target line fills. An answer arriving for i is never needed to locate j. The high bits have the [scaled address property](delivery.md), though use of the descriptor involves real extra operations. A line can hold as few as four visits when spells differ. A uniform line holds 15.

[Code](rack.hpp) and [full comparison](rack.txt). If r_w occurrences use spelling w, any such representation needs at least ceil(r_w/15) copies of that spelling. The [aggregate bound](rack.py) allows the remaining space to fill perfectly. The real packing spends 4,955,209 lines compared with 4,873,529 by that optimistic volume count, summed by block. This bound does not establish an optimum.

## The origin

On each rotation rank x let Ψ advance one raw letter and let LF be its inverse. Reset at primary and on the prefix 40x < n. Follow LF from each reset, always stopping on entry to a reset, including a return to the starting one. Mark each third step and each stop. The resulting marks are exactly the ranks with colour zero, with colour zero prescribed at resets and c(x) = 1+c(Ψx) mod 3 elsewhere. On the pin these are nonempty sets on single cycles. They need no oracle editing of a candidate mask. A general decoder would have to handle periodic input and validate malformed data.

Let x be a new marked step, y the previous one. The backwards walk already read the d letters from x to y in reverse order. Record y and their spelling on x. Overwrite the old LF value on x after reading it. The only places that might have lost an initial LF value are resets. Keep one saved word per reset. Each step visits a new position before its stop, hence all data needed to name x is available by the end of these disjoint paths. Scan x in increasing order assigning permanent names. Substituting the name of y at x gives P, or the name of y's successor gives P², now with no address equation to solve.

[C++ creator and checker](rootline.hpp), [harness](rootline.cpp), [independent Rust reader](rootread.rs). Both readers materialize and check the full stream, including count expansion, block CRC and consumption. The C++ harness rejects altered expected CRCs. The readers agree on all raw bytes and on 209,700,196 decoded bytes, fold 2207528678264994632 at ×4. P¹ and P² use different addresses in the back slots. The 71,819,967 visits, 6,597,240 front slots and 3,464,548 vacancies use 317,133,376 bytes, plus 28 bytes per block for one complete stream. One large block needs at most 1,388,928 bytes of lines. Storage for the direct producer includes two words per raw position, up to 22,501 saved reset words, and the source L.

    ./rack.sh && python3 rack.py
    ./rootline.sh && python3 rootline.py
    python3 verify_reverse.py rootdispatch.tsv
    ./rootread.sh

## Conditional budget

Keep the [earlier service abstraction](residency.md). One current visit per worker, ten workers, 4 / 12 / 36 ticks per line response, fully associative 512 / 4096 line fast sets, optimal preload and retention with bypass. Grant both answers at the price of the line response. Charge no issue or operand delivery, no cost to obtain the table, spell, expand, validate or write. Require the ordered reader separately with two output loans per worker. No memory bandwidth, inter-worker contention or execution-resource bound in this model.

| Limit on front slots | Line bytes ×1 | Service sum ×4 divided by ten at 4.905 GHz |
|---:|---:|---:|
| 1 | 407,740,160 | 85.3678 ms |
| 2 | 339,458,176 | 84.1293 ms |
| 3 | 322,672,512 | 83.6364 ms |
| 4 | 317,133,376 | 83.4338 ms |

For cap four, 40,621,535 and 17,118,937 misses in one copy. A [schedule](rootdispatch.tsv) for 933 groups finishes at **83.77069 ms** with the reader accepting three bytes per tick. The earlier assignment fails at this rate. An [independent replay](rootverify.txt) checks all 63 schedules by the event order and loan counts. Two bytes per tick cannot suffice by output volume alone. This is an exact whole-number threshold for the specified model. It assumes an independent reader. It does not buy actual CRC, output stores or an eleventh independent physical core.

A diagnostic [VM run](rootline.txt) of P¹ cost 1.291 s to expand LF, 1.969 s to mark and spell, 455 ms to name and 266 ms to link, **per copy from L**. P² links took 356 ms. Literal checked evaluation was 1.426 s or 1.055 s plus 17.7 or 13.9 ms for consumption. The timing includes instrumentation in the loops. The direct algorithm is only a constructive control.

## Sharing a path

Starting with the reset intervals, push one depth at a time. Split active intervals on maximal L runs. Each piece translates in LF, dropping the reset part before further propagation. With sources in rank order, appending each translated interval to its letter bucket preserves order. Join neighbours at equal depth, including across letter buckets. The next frontier is again sorted. The distance to the next reset decreases by one along Ψ, so each rank participates once. There is no global sort.

Without joining this costs 58,001,950 translations. Joining gives **21,691,557**, at most 6,704 live intervals at a depth and 998 nonempty depths in a block. This equals the number of runs of (distance, L) over ranks. There are 15,148,086 original L runs. The number of runs of (colour, L) is 20,023,372. Transporting colours directly would require discovering the equality across depths. The full marker as a bit string would have 7,877,126 runs.

For adjacent equal letters in L the LF images are adjacent. When both images avoid resets, their colour difference mod three is the same as at the source pair. On the pin 4,642,174 of 11,517,839 nonzero differences are such propagations. This suggests looking at the creation of differences as part of the routing work. [Test](frontiers.cpp) uses dense LF and dense run ends to isolate the geometry and checks every rank. [Results](frontiers.txt) count transfers and merges, with no timing assigned to them.

    ./payload.sh frontiers && python3 frontiers.py
