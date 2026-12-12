# Which move knows its previous use?

[Reason for this question](PLAN.md) · [Records](layers.hpp) · [Online payloads](transfer.hpp) · [Measurements](numbers.txt)

The [two-step result](../central/README.md) made a prefix sum competitive. Can move-to-front moves give the differences themselves? Yes. Even without deciding which letter a sequence of moves carries, we can give all its **internal changes of displacement**. Only letter seams require a correction. A new online realization transports far fewer payloads than a literal stack shift. On these inputs the comparison that first resolves small names is much cheaper.

## Identify a whole independent class by a prefix maximum

There are m initial slots. Number the handle at depth j by −1−j. Each move i with rank rᵢ takes one handle pᵢ and puts the new handle i at the front. The [order code](../recency/README.md) read oldest first is aᵢ=m−1−rᵢ. Among all the original handles listed from −m up, including those yet to be created, take the aᵢ-th unclaimed one, counting from zero. Its absolute zero-based index Pᵢ=pᵢ+m satisfies

    Pᵢ ≤ bᵢ = i + aᵢ.

**Pᵢ is a new maximum exactly when bᵢ is, and then they are equal.** A new maximum has used up all i earlier claims before its position, so equality is necessary. Conversely if bᵢ exceeds the largest earlier b it exceeds every earlier P. Its survivor ordinal is bᵢ−i as required. The first issue therefore reveals every new maximum and its exact position. In temporal coordinates pᵢ=i−1−rᵢ. Equivalently let h be the length of the distinct suffix of the history including the virtual initial stack. At r<h this is direct. Update h to min(r,h)+1. The initial value is **m**, fixing my earlier omission of the initial slots.

Delete these records and their claimed handles in their respective orders. An earlier unremoved row has no later deleted claim below it, or that would not have been a record. Its oldest-first digit is unchanged. Repeat. Layer d of a move is the length of the longest strictly decreasing subsequence of the p's ending there. Indeed the rank satisfies dᵢ=1+max dⱼ over j<i with pⱼ>pᵢ, using zero for the empty maximum. Those eligible predecessors must disappear before i becomes a record, and then i is a record. The first member of a decreasing subsequence has at most m−1 smaller unclaimed handles, so there are at most m layers. This is an optimal partition into increasing lists by count. All these claims concern only the time permutation. They do not order F.

## The same partition with no prior claim values

Label every live handle by the layer it would have if chosen now. In recency order the labels are nondecreasing, since an older handle has a superset of previous greater claims. Keep h[d] equal to the number with label ≤d. Initially h[d]=m for d≥1, h[0]=0. Select d minimal with h[d]>r.

* Newer handles keep their labels. Among the older ones, just the remaining members of d must move to d+1. The new handle has label 1.
* Increment h[j] for 1≤j<d. Put h[d]=r+1. All larger thresholds remain unchanged.

Hence the chosen layer is available from the ranks without identifying **any** previous time, occurrence or byte. This is a small monotone state. [test.cpp](test.cpp) compares it to the record passes and to direct patience sorting of the actual preimages on 126,111 synthetic inputs and all 431 pinned Huffman rank streams. [Counts](records.csv). Of 15,148,086 moves, 5,427,499 are direct, accounting for 95,095,522 raw rows. The first eight layers take 14,561,299 events and 190,480,662 rows. At most 37 layers occur. Actually scanning the survivors at each layer takes 46,070,365 event inspections.

## Apply an arbitrary payload

For each d use an array with a bias B[d] initially m. The handle at live recency rank r in layer d occupies coordinate B[d]−1−r. Extract it there. With a the old h[d], transfer a−r−1 entries beginning at B[d]−a to B[d+1]−a, in order. Increment B[j] for all 1≤j≤d. Put the returning value at B[1]−1. No other data move. Each more recent handle goes one deeper in rank with the same coordinate. Every older promoted handle keeps its rank in the new array. Thus the operation uses one range transfer, in arbitrary width of the payload, plus the actual action on the one claimed item. Circular arrays of m or more slots suffice. B[d] is m plus the number of claims through a layer ≥d so far.

For the displacement observation, let a payload be the last chronological endpoint of this name, initially zero, less its initial index shifted left 24, mod 2³². Subtract the payload from the start of the current run. This gives the index in the high byte and the gap since its preceding run in the low part. Save the new endpoint with the same tag. The two orders have not been placed yet.

One may even remove the high byte until assembly. [Use](use.cpp) instead joins each handle with its claimant, using the first computation above. Follow the chains in order of the virtual slots for increasing letters. Write the gap at the first sorted position of each run, zero at the others. At the first run of each used letter add its byte shifted left 24 and subtract the previous used letter's last chronological endpoint plus its own shifted byte. Take the latter correction as zero initially. If y is a sorted row then

    y + cumulative sum at y = (F[y] << 24) + Ψ[y]       modulo 2³².

For subsequent runs the displacement changes only by the intervening length of other letters. Across letter seams, subtracting the previous exclusive end accounts exactly for the unit step already included in y. No histogram or list of starting F ranks is needed. The price of following the chains and of this dense array would be substantial. The same argument holds on a different chronological clock with nonnegative integer increments per run, using only events with nonzero width, and any fixed tags for the chains fitting the fields. If zero-width events are present, link through them keeping the last contributing endpoint.

[Results](use.csv). All Ψ addresses, F letters, preimage gaps and tags checked versus independent decoding and stable counting, with 2,560 additional trials including alphabets through 256 and arbitrary ranks. Sum of the older suffix lengths on the pin 31,155,493 versus 133,740,194 displaced by moving literal payloads. The former equals the total depth less one per claimed value plus the final live excess depths. There are still 10,234,982 nonempty transfers, about 3.18M of length one.

## Reject minimizing the number of transferred values as a physical policy

[Register version](light.hpp) · [Driver](price.cpp) · [Raw](price.csv). Single CPU 2, Xeon VM, GCC 14.2, Skylake, thread CPU ms ×1. Start from ranks and run widths, give the actual initial alphabet size (maximum 102). Supply a reusable answer vector. Demand exactly one 32-bit entry per event, its high byte the initial slot number, remainder the gap. Recheck **every** result. Per block shuffle arms in each round, warm-up then ten measurements. Report median of the ten sums. No Huffman or output stage charged, no extrapolation to delivery. ASan and UBSan also on these arms for 40 blocks.

| Arm | ms |
|---|---:|
| Rotate complete 32-bit values | 185.98 |
| Shuffle top 16 byte names and index end clocks | 71.48 |
| Carry between layers, scalar | 379.91 |
| Compare first 16 thresholds and update biases in SIMD | 300.86 |
| As above with a speculative eight-value transfer | 125.36 |

The SIMD version uses signed byte thresholds on this alphabet and circular 256-entry pages for the active layers. The last version writes all eight at once on a nonwrapping short transfer, even at zero length. The dead lanes are beyond the newest valid member of the receiving array. Its occupied interval has length at most 102 so this cannot overwrite a live element before insertion. It can pay very many unnecessary writes and still beat the previous two methods. The same lesson appeared at [the other end of the computation](../central/README.md). The fastest remaining control uses the names the theory allowed us to forget. The algebra gives an independent criterion for grouping and acquisition. This execution fails as a route to a quicker reader.

Run `bash research/synthesis/records/replay.sh "$scratch" "$data" 2` with [fixture paths](../diagonal/replay.sh). Change CPU 2 for other permitted hosts.
