# The rank tape as a permutation of events

Independent synthesis · 12 December. A different entry to the [anonymous occurrence queues](../anonymous/README.md). We can evaluate an exact action on ordered subsets **before any move-to-front stack of bytes exists**. It has useful small implementations. In the measured implementation the cost of producing queues still dominates. This is a reason to reconsider which consequence of the action to buy.

## Observation

Read the selector and Huffman streams in the original coded blocks. Each positive move rank r owns its following RUNA/RUNB digits. Its width is one plus their bijective binary number in low-first order. If there are leading run digits they form a separate rank-zero event of exactly that width. Nothing in this step uses the actual letter names. The experiments materialise these two raw vectors. The verifier also builds reference columns, which are never operands of the constructions.

Number events starting at zero, and represent the initial slot at depth j by −1−j. An event i with rank rᵢ claims its previous event or initial slot, then leaves handle i as the new representative. **The digits σ−1−rᵢ followed by σ zeroes are precisely the Lehmer code** of the permutation listing all claimed handles and then the surviving handles in increasing order on the universe −σ through the last event. At time i the first σ unclaimed handles in that order are exactly the stack read back to front. The next one is i. This proves the statement by induction and applies to arbitrary ranks including zero. Byte assignment and even event widths can wait.

More generally an order code survives deletion of pairs (i,pᵢ) for i in E without any digit changes iff

    j in E, i < j, pᵢ > pⱼ  implies  i in E.

Indeed the digit at i counts the smaller values still to its right. Thus erased pairs are ideals of the inversion order. For example take σ=2, ranks 0 then 1. The claims are −1 then −2. Erasing only the second lowers the first digit from one to zero.

Two consequences follow.

* If a claim uses one of the preceding K events, every earlier claim with larger handle is likewise such a short claim. Given a surviving miss, remove all those short matches including **future** ones. Its digit is unchanged and indexes the remaining handles from the oldest end. [Local test](local.hpp). Start at t=r. Undo a preceding move of rank s by t ← t−[t≤s]. At zero the immediately preceding event was the last matching move. Continuing decrements below zero recovers its lag. K−1 comparisons handle lags through K. A distinct forward calculation ages an event until reused or expired. Both tests and an actual stack agree on 135,576 synthetic trials. On the large blocks K=32 and 64 cover 81.71% and 92.36% respectively. A high coverage can leave a costly fringe, with 8,836,021 cold list shifts at K=64.
* [Residual test](erase.hpp). Run a sliding aperture of up to 64 **positions**, storing the live subset M as a bit word, newest first. For rank r take deposit(1≪r,M) or zero when r is too large. A hit determines the match directly. Misses are preserved verbatim. Drop the hit bit, emit any still-live handle leaving the aperture, shift and append a one. A missed claim has no effect on the aperture since it takes something earlier. The previous proof applies with virtual initial handles included. If all ranks are at least t, the top t incoming handles are delayed. Start with the oldest σ−t inputs, use ranks r−t, introduce the next input at each step, then append the final t untouched handles. This is exact since the oldest-based digits are unchanged. Choosing the minimum ensures progress. Separately, truncating the stack at h active slots and emitting the evicted handles for moves of rank ≥h gives the smaller code of those moves with ranks reduced by h. The low h stack evolves independently, since every such move ejects its last element regardless of the exact deeper rank. The two erasures pass 111,560 synthetic cascades.

Across the 233 large blocks the adaptive 64-position aperture takes 16,479,210 digit visits, from 15,141,602 to residuals 1,132,998, 159,299, 39,115, 6,191, 5 and 0. Truncating at 32 active slots gives 15,406,249 visits but has to update a dense 32-slot machine. Neither number prices the use of the resulting permutation.

## Do the payload work just once per input slot

[Action](action.hpp). An interval of moves has an ordered list of first-touched incoming slots, a permutation of them in order of last use and one payload per slot. Every untouched slot follows in incoming order. A payload consists of raw mass, local thin positions, and heavy translation records addressed by local L row and local mass within the slot. The primary emits one singleton if in a heavy event. Thin means width ≤16 or this singleton.

To compose A then B, translate B's touched ranks through A's exit list or its ordered complement. Merge by translated identity, adding A's three kinds of origins as appropriate. Retain B's exit list, followed by A's touched slots that B left alone. This is a normalized action on every ordered set of distinct names. Its normalization is determined uniquely by first encounter and last use in the concatenated tape. Associativity follows, including the origins and the primary. There are 40,000 randomized identity checks against both orders of association and direct compilation.

On a live aperture the touched input mask is deposited all at once. For missing slots the cold positions are again σ−1−r in oldest order. Process these in order of increasing rank or adjust for previously selected older claims. Drop all touched handles, then advance the aperture by **the number of distinct slots**, expiring untouched handles and restoring new registers in last-use order. Registers can carry the tag, raw prefix mass and a position cursor together. The terminal state supplies both histograms. The first implementation uses 256-position pages with 16-bit local offsets. Advancing by packets of 32 takes 6,705,290 state applications instead of 15,141,602. This slow compiler explicitly constructs payloads and sorts. [Six packet sizes](action.csv) all recover exact bytes and CRC on 431 blocks, using a direct thin consumer. The tests include 144,330 synthetic trials.

## Direct construction of ordered masks

[Sixteen at once](tiles.hpp). Shift the original ranks by one through fifteen places, comparing all sixteen t lanes at each distance. Signed byte comparisons use bias 16, a source bias of 17 and zero padding. For ranks through 110 this is safe and gives either a previous event in the packet or the exact incoming rank. Self-link the roots. Four rounds of byte shuffles, doubling the link distance and taking bitwise unions, collect the complete set G of packet indices at the last event of each slot. To find the last events, add distinct powers of two at all nontrivial parent indices. There cannot be two direct children of one handle. The sum is the mask of nonterminals.

Clip the packet so its thin width is at most 64. Use S and E for the starts and inclusive ends of thin runs, H for heavy events. The following is a whole occurrence mask for one slot.

    b = extract(G, complement H)
    V = (deposit(b,E) ≪ 1) − deposit(b,S)   modulo 2^64

Each selected interval contributes the difference of its two powers of two. Since the intervals are disjoint, addition gives their union, including bit 63. For a heavy event the local F origin adds the population of V strictly before that event and the masses of earlier heavy events of this slot. Index its rod by the number of preceding heavies in H. A marked heavy gets its own call. Tails, clipped packets and high ranks can use the scalar triangular recurrence. No resolved global list of run names is made. No thin row is required to calculate the masks.

The verifier compares with 600,000 independent randomized packets, 49,510 synthetic blocks and all 431 coded fixtures. It checks the heavy wires, all ordered occurrences, the [marginal](../anonymous/README.md) correction and full output with CRC. The [large-block counts](tiles.csv) include 14,501,056 vector events, 638,883 short-packet events, 1,663 tail events and no deep fallback events. There are 9,467,121 register applications, of which 651,054 need the cold list. They emit 9,177,698 nonempty groups in 9,924,873 mask updates, leaving 5,562,581 stored masks. This still requires a separate heavy solver, 6,208,657 one-step arcs and 211,995,712 delivery probes in the chosen reference.

## Physical falsification

[Matched experiment](bill.cpp). Supply both versions with exactly the same raw events, alphabet and primary. Include construction of all masks, rods, biases, histograms, gaps and primary handling. Exclude serialized input loading, result destruction, comparison, all Huffman and digit work, and every subsequent use. Check equality before accepting a sample. On 233 large blocks, GNU C++ 14 and Callgrind 3.24 on the development VM gave

| From supplied ranked widths to masks and wires | Inclusive instruction references |
|---|---:|
| ordinary byte stack and per-event posting | 2,020,167,423 |
| sixteen-move rank action and grouped posting | 2,233,510,738 |

The two routines include instrumentation compiled into the prototype and general purpose growable vectors. For scale, the [historical Open breakdown](../../composition-probes/exchange-seat-a/open-stages/stages.csv) had roughly 2.17 billion instructions for the whole large-block Open portion. Different languages, layouts and boundaries preclude a direct speed comparison. The stored masks alone take about 89 MB summed over these blocks, before vector slack. Both costs and the downstream probe count rule out promoting this implementation. The point of the action is that it also produces an ordering of previous and future edges without stacks of labels. That relation could be used directly.

## Reproduction

Run [replay.sh](replay.sh) with Bash and a path prepared by [the fixture script](../diagonal/replay.sh). Uses AVX2, POPCNT and BMI2. It regenerates all four CSVs and logs under the supplied path, checks equality, and prints aggregate statistics. For the isolated cost screen from here, with Valgrind headers installed and a path in w, run

```sh
inc=$(git rev-parse --show-toplevel)/docs/journal/2026-12-08-routing-and-spelling/bwt_surface_and_output_cuts/grammar
g++ -std=c++17 -O3 -g -mavx2 -mbmi2 -DNDEBUG -I"$inc" bill.cpp -o "$w/rec-bill"
"$w/rec-bill" "$w/blocks" "$w/rcost.raw"
valgrind --tool=callgrind --collect-atstart=no --callgrind-out-file="$w/rbill.cg" "$w/rec-bill" "$w/rcost.raw"
callgrind_annotate --inclusive=yes --auto=no "$w/rbill.cg" | head -38
```

The fixture reader accepts checked nonrandomised blocks. No support for arbitrary malformed input is implied. Costs quoted here are diagnostics, with no target-hardware timing claim.
