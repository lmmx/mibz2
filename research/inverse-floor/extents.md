# What can be known about the length of the instruction sequence?

CP e–g · [Observation price](separation.md) · [Counts](operationcount.txt) · [Switch classes](samegaps.txt) · [Census across future context lengths](inventory.txt)

The original island wire classifies raw steps as thick if their arriving L position is in a run longer than eight. Name maximal consecutive thick stretches of at least eight raw bytes. Treat all intervening regions literally. The first occurrence of a named word adds its bytes to the pool, every literal region adds its own bytes. Split each of these regions into chunks of up to 32, and each chunk further at actual count positions, using a separate stop record at a count. A thin final raw letter precedes **every** switch here. Thus no switch splits a thick stretch. Every qualifying named word persists as a complete occurrence. Every count stays attached to its original piece. The original pool size and total number of stops survive. The number of copy instructions can change.

## Counting at incomplete ends

Put a reset before and after every qualifying thick stretch, and at block start. Within a reset interval a copy instruction begins at each 32-byte chunk boundary which is not itself a count, and at each in-chunk byte immediately following a count. There are no adjacent counts. Count the nominal chunk starts, subtract the counts at starts, and add one for each count off the last column if it has another byte in that stretch. This completely determines the physical instruction count from raw lengths, reset positions and count positions.

A path cut can leave two incomplete ends. For every interior reset-to-reset stretch, its original count survives. Tabulate their cumulative sum. Update the incoming partial length and provisional restart after a trailing count while concatenating only the exposed ends. If a reset is encountered, cancel any provisional trailing restart. This needs neither reassembly of the spelling nor checking all interior launches. It **does** need the true correspondence between cuts, reset positions and counts. No cheap constructor for those is assumed.

[Implementation](operationcount.hpp) · [Per-witness predictions](operationcount.tsv.gz). All 15,597 predicted lengths agree with full compilation. **14,421 fewer, 1,065 unchanged, only 111 more**, mode six fewer instructions. In 12,000 synthetic permutations the checker covered 3,269,319 raw letters, 297,773 counts and 713,767 joins. An earlier unrestricted test found a scope error. Moving the beginning of a block would carry an artificial reset into the new interior. Two literal singleton pieces suffice. Swap them with that reset intact and the rule predicts two operations where a fresh concatenation needs one. The [test](opcases.hpp) retains the counterexample and keeps both end pieces fixed in the actual comparison, as the switches do.

## When one switch has an independent price

Take a cut immediately after a thin step in each of two different count-free literal gaps. Include the case of zero right extent at the start of a named word. Let (a,b) and (c,d) be the lengths to the left and right in their respective gaps. With no other hit in either gap the price in instructions is

    ceil((a+d)/32) + ceil((c+b)/32) − ceil((a+b)/32) − ceil((c+d)/32).

It is in {−1,0,1}. Whole multiples of 32 cancel. If either pair of left or right extents agrees modulo 32 the difference is zero. If a=c or b=d, the **multiset of lengths** itself survives. Conversely equal multisets must match the first new sum to either first or second old sum, giving exactly one of these two equalities.

Among 2,736,724 eligible local perturbations, 2,682,221 meet the clean distinct-gap condition. Of these, 1,898,517 have zero price. **771,359 would remove an instruction and 12,345 would add one**. 1,019,748 preserve the unordered length pair. These are local price classifications. A single transposition cannot give a new valid lap. Within the actual checksum witnesses 6,166 have only clean disjoint gaps. In those cases the sum predicts the exact change every time. Without those conditions the simple sum agrees on only 13,503 of all 15,597 cases. See [exact arithmetic](samegaps.hpp) and [all interactions](gapdebt.tsv.gz).

## Equal right tails allow multiple hits

There is a stronger useful test without within-gap exclusion. Require both remaining literal extents b=d. As a raw step approaches the next qualifying thick word or terminal, that distance drops by one. At each active connection it sees exactly the same remaining distance on the new side. By induction every original literal start therefore still begins a literal region of the same length. A cut at distance zero leads directly into a qualifying thick word. The finite terminal is never itself an active cut. If the two remaining raw strings agree as well, the induction preserves the **entire spelling** at every literal start. This includes interacting switches within a gap. The RLE1 seam conditions suffice for the count decisions on these common strings to agree. The status of a step in a previously begun quartet cannot be changed by a cut. Conversely a cut begins with a fresh run in either placement. Named words were already preserved. This fixes every instruction-array length, though the order and associated addresses may change.

Across the pin 399,064 candidates have equal right tails with the same spelling, including 194,239 with nonempty tails. 377,373 candidates also have at least 16 common upcoming cyclic raw symbols. 139,971 share at least 128 and 113,097 at least 256. These are candidate counts. They do not test the checksum and are not counted as witnesses.

    ./operationcount.sh && python3 operationcount.py
    ./samegaps.sh && python3 samegaps.py
    ./inventory.sh && python3 inventory.py

The first two also require the plain run indices from `gzip -cd probegrid.tsv.gz >../../target/floor/probegrid.tsv`. The first reduction compares with [the complete independent replay](probeproof.tsv.gz).
