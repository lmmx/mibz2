# All strict callers before first use

12 December. This is the forward answer to the question about [widths](../retire/README.md). Construct from the two orders at decreasing widths. No recursion on the marked output is required to discover **any** of the positive definitions. Even the order within an equal-width bucket can be reversed. There remains a long series of unit links for the writer to order. We do not inherit a gain from a shorter search count.

## Equal contact or split

Use the LF direction, each strip J mapping [l,l+h) to [f,f+h) by translation and emitting its byte. Isolate the primary as a width-one terminal. Assume one full marked lap. Consider the induced motion on strips of width at most h, keeping every intervening itinerary through strictly wider strips. Consecutive lanes belong to a common piece only when the path of strip **identities** is the same and the positions consecutive. A coincidence of letters or even endpoint translations is insufficient.

The following procedure constructs the relevant part of all these induced motions without writing out the intermediate induced permutations. At h, compute one list per strip J of that width. Begin with its letter and x=f. The current interval is [x,x+h).

* If it straddles a source boundary or hits the primary, close with a landing at x.
* If contained in a wider strip K, append a call to K at offset x−l(K). Use the whole previously constructed word of K. Continue at its landing plus that offset.
* Otherwise the width must be exactly h and the start exactly aligned. Record one equal link to this strip and end the list.

The wider object is the **longest** word that can act by translation on the whole of K, including the step whose image breaks containment. Every contained request can take it in full. Its path can never pass through a strip as narrow as h. Thus the algorithm skips none of the possible equal contacts. It always terminates since following one lane must eventually meet the primary. Distinct equal arrivals to one strip would violate the bijectivity of the induced motion. An equal cycle would be a separate LF cycle. The equal links are therefore paths. At each head of width greater than one concatenate its lists through the final landing. It now has exactly the required longest word. The predicate for being a head is equivalently **having more than one incoming piece in the itinerary-refined induced motion**. One piece covering the whole target would have to originate in another strip of width at least h and here all the retained strips have width at most h. At one the only path starts at the primary and its extent is n. Leave those links unordered until evaluation.

Why can only a head be called? Consider a proper request from a list of width h into K of width k>h. If its equal predecessor were encountered earlier in this list's expanded path, that predecessor and all the intervening strips have widths ≥k. The **top-level** call containing the occurrence of that predecessor has width ≤k. Its whole interval is still contained through K since the predecessor as a whole is. The call cannot have ended before K. If the predecessor occurred before or at the start of the h-list, the starting h strip would occur in this same itinerary of widths ≥k, impossible. This also proves that continuation lookups require only the landing at a head.

Alternatively, execute the [strict first-use algorithm](../retire/retire.hpp) as a proof device. Each original letter is emitted fresh exactly once. When this happens its active width equals its strip width. Its following actions at this width are forced until a straddle, terminal or next fresh equal-width letter. They are exactly this list. No proper call can share its target with a full-width equal request, because the corresponding row sets are disjoint. This identifies all calls, including first and later ones, without using their chronological order. Each proper target is covered by at least two calls. Equal targets each have exactly one incoming full interval. The direct calls into any head tile it in offset order. This last statement is useful because any eventual permutation of the order of arrival still projects onto this same interval partition.

## What is acquired

[Builder](forward.hpp). Start from the maximal runs and pay for the two orders. One merge annotates every F strip with the L owners at both ends. Bucket by width. Each list gets its opening probe from the merge. Its continuation after a call stays in the final F strip of the called definition. Compare to the two precomputed ends there. This suffices if the new starting position is in either of them. Otherwise binary search strictly inside this range of the L list. The landing coordinates are integers and the order of construction, lengths, child lists and displacements are real stored data. There is no allocated coordinate page directory in the constructor. The separate verifier uses one, plus a full-slot check of every call tiling.

[Calls and positions](actual.csv), [totals](report.txt). One copy with all 431 fixture blocks. 15,148,121 strips with primary isolated. 13,177,849 equal links, 1,969,841 positive heads plus 431 roots, **7,383,741** proper calls. Of these 4,465,818 are at the opening of their respective lists. There are exactly 5,413,900 later copies after charging one first visit per positive head. The deepest positive activation is 16. The number of lists in a non-unit chain peaks at 2,659. The 10,856,914 unit lists form the 431 root paths. Their total ordering is left to the writer.

| Continuation classification | Count |
|---|---:|
| First L owner of landing's F strip | 1,436,099 |
| Last owner | 1,367,277 |
| Strictly inside | 4,580,365 |
| Binary search comparisons for interiors | 33,909,459 |

The [checker](trial.cpp) compares exact heads, displacements, lengths, first placements, original raw letters and 32-byte donor occupancy against an independent execution of the first-use writer. Every raw byte agrees with the dense marked orbit. The [earlier check](../retire/README.md) also tests final RLE1 and CRC for that writer. This one stops at raw bytes. An [independent small oracle](tiny.cpp) induces the motion at each occupied width above one, including the whole sequence of interior identities. Both bucket directions agree on all positions and calls on [22,999 full marked laps](tiny.txt). Shorter cycles are outside the claim.

The memory layout here is diagnostic. It stores a large record per strip, child vectors and width buckets. In particular constant cost per proper call need not even give compressed work. Repeatedly entering a broad interval at adjacent offsets can give many calls from a single narrow strip. The short maximum of 27 child calls in one list here is empirical. The remaining research question is whether the entire collection of continuation positions can be classified by coarser observations already useful to the writer.

For reproduction, prepare an absolute w by the [fixture script](../diagonal/replay.sh), then run `bash research/synthesis/calls/replay.sh "$w"`.
