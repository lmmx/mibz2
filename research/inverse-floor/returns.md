# What changes when an entire return is the unit?

CM24 g and CM25 a, d, e. The pin has 209,706,557 raw positions in one copy. Here is a construction of a 70,280,714-byte *result of the producer*. It still needs a traversal, count handling, CRC, output and a reader. More important than the size is how much of the construction needs no movement of the evolving answer.

[Return bands](../../frontier/atlas/products/2026-11-30-return-band-sparse-limits.md), [derived columns](../../frontier/atlas/products/2026-12-06-induction-band-correspondence.md) and [consumption](../../frontier/atlas/products/2026-12-01-return-band-consumer-witness.md) were already established. In particular, a prefix of 2.5% was already known to have about 37.5 MB of one-use letters. [An earlier physical STOP](../../frontier/atlas/constructors/2026-12-07-wavefront-factored-column-constructor.md) is a warning about walking sparse paths to spell the individual words. The question here is how to keep sharing the spelling without carrying all the endpoint identities along, where that sharing should end and what the remainder becomes.

## Begin with the endpoints

Use the [previous conventions](orient.md). One primitive circular block, A the lowest a=ceil(n/40) ranks, **without** an extra reset at primary. For every x, including nonmembers of A, define W(x) as the nonempty spelling from x through the step that first reaches A. Let y(x) be the reached rank.

The raw ranks are sorted by (W(x), y(x)). For a strict prefix, at its end the shorter reaches A while the longer is still outside A. Otherwise use the first mismatch or, for equal words, the increasing order preserved by Ψ on equal initial letters. Thus all equal W form intervals. In A the whole first-return words have the same order property. Among all equal-W intervals at most one can straddle a.

Start with the list of identities 0…a−1. Its parent range is A with the empty suffix. Subsequently each parent is the continuing, non-A part of a group with common suffix W, with a corresponding subarray of identities. Read L on the parent, splitting it into runs. For each distinct byte c all occurrences in that parent have consecutive LF images. Starting at the LF image of the first, the total count gives the interval. Its word is cW. Its list of terminal identities is the stable subsequence of the parent's list at c.

Inductively all observations within a parent already know their spelling. Ending the lifting at A is essential. Using a longer occurrence that passes through A would invalidate the strict-prefix proof.

* If every byte occurs in a single run inside the parent, the children already occupy disjoint consecutive slices of the same list. Only their base and width are needed. Even their order in the worklist can be arbitrary.
* If a byte appears in separated runs, group by byte stably in order of first appearance using one reusable buffer. Keep the identities of all other pending children in place. This is a split of one subarray into disjoint subarrays of the same total length. No dictionary of older lists is needed.
* A hypothetical version moving only the non-largest children would charge at most a floor(log₂ a) moved positions per block. Count ties consistently. On each such move the containing range at least halves. This bound does not include the cost of extracting a subsequence or leaving a persistent remainder. The actual version moves the entire disordered parent.

On reaching A, emit the return directly into x. Its terminal identity y is already the next address. If the remaining non-A part has width at most h, end there as well. Call these new ends B. Otherwise keep that part as a continuing child. Save a spelling only once per ending group, by reversing the current path. There is at most one saved record per anchor. Assign its label on emission. The labels need no lexical sorting, since the references carry them explicitly. When the group containing the primary is visited, its terminal identity identifies which eventual answer contains that position. Its depth gives the distance back from the end of that answer. Thus the start within the word is recoverable without a traversal of the completed route.

## What is left?

Let U consist of A and the continuing parents, and S be its complement. The sweep has processed L on U. Every x of U outside A has Ψx in U, because all its rows were made by extensions from a parent. The other LF images of U are the early returns in A and the stopped seeds B. In symbols

    LF(U) = (U ∖ A) ∪ (A ∖ A₀) ∪ B
    LF(S) = A₀ ∪ (S ∖ B).

Here A₀ consists of the unresolved starts, with |A₀|=|B|. Restrict L to S in its original order. Its ordinary stable sort is **exactly** the required mapping from S onto LF(S) in their respective increasing orders. This follows from restricting a sorted permutation, with stability giving the unchanged order of equal letters. All remaining components are directed paths from A₀ to B. Their interiors have indegree and outdegree one and any cycle disjoint from their ends would be a separate raw cycle.

One can implement the two mappings in a single table on A followed by S. First fill answers in A and B that point into A with a spelling label, then fill every vacancy in order within its F-letter bucket with the next S address and one literal. The [implementation](confluent.hpp) gets the first slot in each bucket by counting retained ranks up to C(c). For an L run [u,v) after A, the difference of two retained-rank counts gives the entire number of assignments. Neither the intervening dense LF nor a second column of actual bytes is needed. The code uses one bit per rank with cumulative counts every 64 ranks, an index on the runs, and a temporary list for the B answers. A literal has a 20-bit destination. A terminal has a 15-bit destination and a number below 22,500. A high bit distinguishes them. The initial answer in the middle of a word supplies its final suffix at the beginning and its remaining prefix at the end.

[Sparse projection tested independently](aperture.hpp), [results](aperture.txt). At h=1 the remaining 25,641,524 positions form 644,628 paths. Their column still has 10,108,475 runs of which 8,618,926 have length one. The original column had 15,148,086 runs. Reduction in raw mass is a poor predictor of the number of records exposed by the next step. [Exact split trade](partition.md).

## Counts over one copy

| h | Raw mass in U | Parent ranges | Ranges with one letter | L pieces read in U | Parents reordered | Mass reordered | Mixed program bytes |
|--:|--:|--:|--:|--:|--:|--:|--:|
| 1 | 184,065,033 | 6,166,257 | 5,798,049 | 9,275,962 | 108,280 | 18,037,687 | 147,194,691 |
| 2 | 180,970,835 | 4,619,158 | 4,355,773 | 7,624,040 | 108,280 | 18,037,687 | 155,462,882 |
| 4 | 176,924,498 | 3,448,527 | 3,262,218 | 6,321,183 | 98,675 | 18,003,086 | 167,669,810 |
| 8 | 170,464,502 | 2,430,506 | 2,301,490 | 5,142,143 | 77,304 | 17,868,713 | 189,256,449 |
| 16 | 157,875,732 | 1,341,143 | 1,251,855 | 3,905,366 | 58,263 | 17,637,666 | 236,382,569 |

[Actual constructor and checks](confluent.cpp), [ledger](confluent.txt). With h=1 the unary parents alone process 160,356,812 raw positions. The active stack never exceeds 82 ranges. Moving only non-largest children would still involve 9,590,404 identities. With h=16 this count is still 9,012,371. Changing the threshold does little to that part of the motion. [Dense census](suffixes.txt) including the extreme without an early stop. Reading every distinct suffix to completion would require 34,917,486 interval pieces. The missing singleton work reappears in S.

## A conservation law

Complete each of the paths in A order. For a terminal spelling j of length dⱼ, group the paths reaching it by their distinct residual prefixes P, including the empty prefix for an immediate answer. Write kⱼ for the number of distinct P and mⱼₚ for their multiplicities. Equal complete words always use the same terminal cut, because each test of the continuing width along their common suffix gives the same result, up to the point where both reach A. Thus these pairs (j,P) are exactly the distinct complete words. The following identity counts storage of raw letters.

    |S| + Σⱼ dⱼ − bytes of distinct complete words
      = Σⱼ,ₚ (mⱼₚ − 1) |P| − Σⱼ (kⱼ − 1) dⱼ.

The two terms are repeated prefix bytes still paid in the residual and additional suffix bytes shared between different words. For h=1 a nonempty prefix is unique. The only possible additional sharing is where a group intersects A but also continues through a single rank outside A. There is at most one such group per block. Exactly **seven** such groups contribute **223 bytes** across the pin.

| h | Terminal spelling bytes | Residual letters | Repeated prefix bytes | Additional suffix bytes |
|--:|--:|--:|--:|--:|
| 1 | 20,086,851 | 25,641,524 | 0 | 223 |
| 2 | 16,397,578 | 28,735,722 | 1,126,034 | 1,721,332 |
| 4 | 12,906,490 | 32,782,059 | 3,628,186 | 3,668,235 |
| 8 | 9,181,577 | 39,242,055 | 8,579,261 | 5,884,227 |
| 16 | 6,356,749 | 51,830,825 | 19,409,819 | 6,950,843 |

[Five checked constructions](joinwords.cpp), [results](joinwords.txt). All give byte-identical final programs. Each whole word is interned simply by comparing the preceding prefix and the terminal label in A order. The compared prefixes need no hashing. A traversal from x in A can now get its next y and whole-word ID in one 32-bit read. There are 5,242,796 visits, 891,354 words, 45,728,598 raw dictionary bytes. Charge four bytes each per visit and word, 36 more per block including the final offset. The program is still out of text order.

Single VM measurements while three independent flow solver processes were active. The constructor from maximal runs through this whole-word result used 973, 897, 826, 820 and 910 ms per copy as h increased. The h=8 cost included 75 ms of preparation, 200 ms of the shared sweep, 248 ms to form the dense residual program and 297 ms to collapse the remaining paths. No entropy decoder, finished evaluation or queue in those numbers. They are diagnostics of a very expensive origin. Measuring h in fixed order also leaves warming effects. The checks verify every word, position, link, primary split, actual count expansion, CRC and reader fold across all 431 blocks. [Wire hash](joinwords.log).

    ./suffixes.sh && python3 suffixes.py
    ./aperture.sh && python3 aperture.py
    ./confluent.sh && python3 confluent.py
    ./joinwords.sh && python3 joinwords.py
