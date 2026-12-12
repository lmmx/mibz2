# Which consequences of a partial inverse survive every completion?

12 December 2026 · [Question](STATE.md) · [Sparse construction](band.hpp) · [Independent check](check.hpp)

Take two copies of the integer interval of length n. Specify R equal-width translations from disjoint F intervals to disjoint L intervals. Give each one a name and a word. At position i enter L, cross at the same rank to F and, if covered there, take the specified step, emitting its word. Remain agnostic about every other step. The exterior consists of H uncovered positions in each order. Reject closed internal cycles in the following construction. Any completion making one cycle with H positive must pass that check.

There is an exact **ordered response**. On each maximal interval of consecutive uncovered L entrances having the same itinerary of through names, record its starting positions in the L and F exteriors, width and word. That word can be empty. The F exits are consecutive since every step is a translation. This list is independent of how, or even whether, we will pair and label the exterior. It knows equality of whole itineraries, their spelling, placement *between the two exteriors*, and internal coverage. It does not know absolute output positions or order around a completion. Unknown unit wires supplied the motivation. There is no unit assumption.

### Four endpoints suffice

At every internal gap of the rank line draw an arrow to the translated gap exactly when the first gap is strictly inside a through domain. In an internally acyclic instance this partial permutation of gaps is a forest of paths, including isolated gaps. There are n−1 gaps and n−H−R arrows, hence H+R−1 paths. The L and F **seeds** are the interior ends of the corresponding through intervals, counting adjacent ends in one order once. There are at most 4R seeds. A seeded gap path starts at an L seed, ends at an F seed or both. Its other endpoint may lie strictly inside empty space. A path without seeds starts between two L entrances and ends between two F exits.

An adjacent pair of entrances has identical itinerary exactly when the gap between them starts one of these unseeded paths. Indeed it travels straight through every common name until simultaneous exit. Conversely, if a name or the exit decision were to differ, a through endpoint on F would stop it. Thus for B response bands and D seeded paths,

    H − B = H + R − 1 − D
    B = 1 + D − R ≤ min(H, 1 + 3R).

The bound is sharp for partial translations. At positions 6j+3 take one step to 6j+1 for j from zero to R−1, with n=6R. Each step has width one. The four endpoints are distinct internal seeds, so D=4R and B=3R+1. The [test](same.cpp) includes this family. Stable BWT constraints could restrict which partial instances arise.

### Open just the seeded paths

Use the [fixed-coordinate proof](../frozen/FROZEN.md) with one initial empty-word vertex instead of a bucket per letter. Each through edge now has its own word. Split a whole seeded gap path at once, cutting q vertex slots and q−1 through edges. Smooth a whole F side of A translating to a whole L side of B, replacing them by the original L side of A and original F side of B, with word A, edge word, B in this order. Every slot and translated path has the same exterior effect. A closed full self-match signals an internal cycle. Dictionaries include an empty word of length zero.

Only an original endpoint strictly inside a current side can seed a cut. New cuts through the interior of a strip occur on **both** ends as vertex boundaries, hence they cannot seed another one. An uncut original seed cannot disappear at a smoothing, which would require a side without such an endpoint. On retirement preserve old interval starts as tombstones. A second seed of an already paid path can be dropped by testing for a historical start at its position. Project a surviving seed in its own direction, cutting through active intervals at their original coordinates as in the fixed-coordinate proof. Nothing is allocated for the unseeded paths. The checker uses two ordered maps of historical starts and two sorted arrays of original throughs. Their sizes are proportional to R plus the actual number of cuts. This is independent of H for a fixed cap on the lengths of paths opened.

After every seeded path is paid, a side is entirely uncovered or contained in one through. Any through segment is then an exact whole match on both sides by the simultaneous-cut invariant. Smoothing to exhaustion leaves just the ordered response on acyclic instances. No unseeded path has been split, so the response is maximal. There are precisely R + sum(q−1) smoothings. These count edge eliminations. Word products are separately charged because a smoothing can require zero, one or two products. This works for arbitrary partial interval translations without the special order within one letter. The sparse proof uses sweeps, starting at price one, increasing to eight and then doubling. In general prices can be large and unsuccessful sweeps can repeat. No uniform small-work bound follows.

### Real input, independent checks and cost

[First test](band.cpp) takes the run column from the entropy tape, with an ordinary MTF interpretation, selects every run longer than the threshold, and forces the primary as an exterior position. It builds the two exterior queues explicitly for the final consumer. **Only** the physical length and selected translations enter the band constructor. Reconnect by queue ordinals, spell the grammar, parse RLE1 in order, check exact encoded length, one complete exterior cycle, output bytes and block CRC. 102,220 synthetic trials include 38,933 internal-cycle refusals and 37,007 exterior or finite refusals. All 26,280 accepted results match. The oracle additionally checks every physical band and name itinerary on all cases with open interiors. All 431 blocks pass all three configurations. These tests consume trusted fixture frames.

[Large blocks once](band.csv), summed over 233. The last two rows count binary searches in the static arrays and ordered map requests made by the explicit query helpers. Updates, sorting and final delivery are extra.

| Threshold | 16 | 4 | 1 |
|---|---:|---:|---:|
| Unconnected positions per side | 26,567,581 | 17,059,348 | 10,851,749 |
| Supplied translations | 755,021 | 1,814,297 | 4,289,869 |
| Paid paths | 1,570,890 | 3,453,041 | 8,025,892 |
| Largest price paid | 4 | 5 | 5 |
| Gaps actually cut | 1,748,642 | 3,912,650 | 9,078,427 |
| Gaps visited | 6,104,331 | 16,050,063 | 37,845,157 |
| Smoothings | 932,773 | 2,273,906 | 5,342,404 |
| Binary word products | 1,145,782 | 2,824,320 | 6,129,322 |
| Bands | 816,102 | 1,638,977 | 3,736,256 |
| Empty bands | 447,386 | 897,677 | 1,944,392 |
| Static requests | 14,964,893 | 36,248,867 | 84,843,937 |
| Map requests | 12,520,539 | 31,976,626 | 73,933,559 |

[Second test](same.cpp) compares every response band with the [endpoint induction](../slice/STATE.md) without any grouping. It checks both ordered positions, width and every letter, with independent grammar structures. 68,174 synthetic cases include arbitrary partial translations with repeated names for bytes, 25,742 internal cycles and 251,749 matching bands. The [pinned comparison](same.csv) at threshold 16 agrees on all 431 blocks. For the large set, spelling each band once costs 11,244,463 bytes. The old induction takes 2,668,970 steps with 1,647,746 products. The lower product count does not pay for the searches. The map and static requests together outnumber Open's wire visits. Reject this implementation as an acquisition strategy. The reusable result is the small exact response before choosing a completion. A different use should eliminate some other bill as well.

From the root with w prepared by [the fixture script](../diagonal/replay.sh), run `bash research/synthesis/exterior/replay.sh "$w"`.
