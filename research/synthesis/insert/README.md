# Recover a word in any order of its run translations

12 December 2026 · [Question](STATE.md) · [Constructor](add.hpp) · [Independent price calculation](records.hpp) · [Checks](add.cpp)

**The price of multiplying a strip into a partial inverse has an exact formula in terms of records along neighbouring pairs.** This gives a different way of acquiring a whole text, or the response on any section, without preselecting the words. A short, effective schedule on the real input also has a strong failure on a constructed four-letter family. This is an algorithm and a cost law, with considerable physical work still to remove.

## Disclose one strip at a time

Use the [ordered response](../exterior/README.md). Initially every position is free at both ends, with the identity response. A vertex (l,f,w,W) maps a whole interval of L entrances to an interval of F exits with word W. In any order disclose translations J from F[f,f+w) to L[l,l+w), carrying one byte c. These are disjoint in each order. Keep the step into the primary as a final exterior singleton for the full inverse. For partial evaluation leave any other steps unspecified too. The letters could equally well be arbitrary words or unevaluated actions.

Cut response bands at the two upper endpoints f+w and l+w if needed. At remaining width k initially equal to w, let X be the band ending at f+k in F, Y that ending at l+k in L. If they coincide some slots return to themselves. Refuse. Otherwise take t the least of k and the two widths. Split off the final t slots of both bands. Replace these two parts by one band, on X's corresponding L entrances and Y's corresponding F exits, with word

    X c Y.

Continue with k−t. This includes paths that pass repeatedly through J. No search for a path of any length and no sort of emerging words is required. One operation is an interval join with a central letter. It costs up to two ordinary binary products. In the implementation a monotone [directory of historical starts](../frozen/FROZEN.md) locates X and Y. Only original coordinates are queried. The reference deliberately reserves two dense id arrays for the directory.

This computes exactly the response after each whole insertion. Cutting preserves the partial map. Each join threads t starts in order through t newly specified steps and removes the corresponding matched slots. Maximality follows also by reading an itinerary over distinct strip names. Split at each appearance of the new name. On consecutive entrances with identical itineraries, every resulting piece must have occupied consecutive slots of the same old band. A break created at the upper or lower end of J distinguishes taking J from stopping, or having an entrance from being reached through J. Any other break is the transport of one of those breaks or an old band boundary through the new steps. Therefore no break separates parallel, equal itineraries. A split never needs to be undone. The number of bands rises by at most three on a whole insertion, since at most four new endpoint seeds can be introduced and the number of throughs rose by one.

## Price theorem

Make the gap paths **in the final system**, only to predict the work. An arrow across an internal gap of J has key (j,−t), where j is disclosure number and 0<t<w is its offset. An endpoint incident to a strip in that same order has key (j,−w) at its upper end, (j,0) at its lower end. A gap path begins without an L arrow and ends without an F arrow. At either end take the *earliest* incident endpoint key on its missing side as the start value for that direction, or infinity if none.

Read each path's arrow keys from each end, starting with that end's value. Mark every **strict new maximum**. Let C be the size of the union of the two sets of marked arrows. For R disclosures the number of interval joins is exactly

    R + C.

To see this, inspect an internal arrow just before the algorithm would cross it, in ascending key order. A visible break between its adjacent F exits means that following the gap backwards through already acquired arrows encounters a disclosed L endpoint. Similarly a break between its L entrances means a disclosed F endpoint in the forward direction. In the first case the head endpoint key and *all* earlier arrow keys on the path are smaller than this key. This is a strict record from that end. The other direction is symmetric.

For precision about tied strips, the upper endpoints introduce their breaks just before the first join of J. Above a remaining suffix boundary the already disclosed part of J has one name. Within the next joint interval neither incident band has a break. Passing these arrows in decreasing offset introduces no break. At the first break on either band, both parts are split if necessary. A break on just one side propagates through that gap to the other side and across the opposite parallel old band up to its exposed end. A break on both sides requires no further propagation. These are precisely the two updates to the test above when another arrow becomes available. A temporary end of the suffix can propagate only the break that forced that suffix to end. Finally the two lower ends are exposed. This proves the test inductively, including when a strip occurs several times on one path. An interval join ends on each such marked internal arrow and once more at offset zero per strip.

I initially activated both ends at once. That rule fails on n=5 with steps from F[0,3) to L[2,5) followed by F[4,5) to L[1,2). It predicts two extra joins instead of one. The two gaps at offsets one and two see different availability of the lower endpoint. With the corrected rule there were no discrepancies.

### How much must be touched before feedback?

Collapse all keys to j, using strict records as before but now counting *both* sides at a tie between directions. This gives exactly the number of old **internal band boundaries** reached within the two intervals about to be disclosed, before trimming either end. At that instant a gap strictly inside J has a break on one side exactly when all arrows from that end and a starting endpoint were already disclosed. The number of intersected old bands with multiplicity is this count plus 2R.

For uniformly random order the expected number of strict records from one end of a path with d distinct arrow names is at most the d-th harmonic number. Ignore the endpoint constraint to get an upper bound. Only the first occurrence of a name in that direction can count. Its chance of being later than all earlier distinct names is the reciprocal of its index among first appearances. Only seeded ends need be considered, at most 4R. The total number of names with multiplicity over both directions is at most 2n. By concavity the expected number of old band intersections is O(R (1 + log(1+n/R))). This is **not** a bound on all joins. A single repeated name can have many increasing keys on a path. For example one shift by one can cost its entire width even though both sides touched just the identity band. Production would need a work guard or a different treatment of feedback.

## Verification

[Dense path predictor](records.hpp). At small sizes compare the strict hits at both sides on every insertion against all old band starts. Rebuild independently by [cutting whole gap connections](../exterior/band.hpp) after selected prefixes and compare every band, physical coordinates and actual words. 14,690 synthetic systems and 51,765 insertions. [Pinned check](add.csv) runs four schedules on 431 blocks at two sections, starting at the coded entropy frames. All 3,448 cases matched the reference bytes and CRCs and every predicted join total. The constructor has no access to the dense predictor. The fixture adapter reads trusted frames, supplies selected strips and constructs the omitted queues by ordinary MTF and stable ranks. The consumer pays spelling, an exterior lookup per hole, finite RLE1 and final cycle checks. This is not a malformed-stream adapter.

Counts below for 233 large blocks once. Fewer bands in an intermediate order have no implication for the final response, which is determined by the selected set. L order is original run order. Width ties retain L order.

| Selection | Order | Strict hits | Extra joins | Total joins | Binary products | Largest joins for one strip |
|---|---|---:|---:|---:|---:|---:|
| Above 16 | L | 1,421,313 | 1,254,211 | 2,009,232 | 2,587,016 | 1,522 |
| Above 16 | Shuffled | 1,248,805 | 1,095,520 | 1,850,541 | 2,366,447 | 1,307 |
| Above 16 | Widest first | 117,769 | 110,925 | 865,946 | 1,052,153 | 8 |
| Above 16 | Narrowest first | 1,813,593 | 1,666,824 | 2,421,845 | 2,736,953 | 1,770 |
| All except mark | L | 17,989,408 | 15,808,381 | 30,949,766 | 42,595,182 | 6,526 |
| All except mark | Shuffled | 15,816,417 | 13,432,670 | 28,574,055 | 38,033,444 | 12,130 |
| All except mark | Widest first | 810,053 | 745,400 | 15,886,785 | 19,387,720 | 9 |
| All except mark | Narrowest first | 19,621,951 | 18,669,378 | 33,810,763 | 41,844,653 | 21,845 |

Widest first at threshold 16 takes 755,021 strips to 816,102 bands with 26,567,581 unconnected slots. Only four insertions encounter within-strip feedback in the dynamic test. For the full construction the corresponding count is 79. The threshold case has 3,241,934 predecessor calls with 8,299,426 bitmap probes, 1,681,815 band splits, a sort by width, and the cost of reconnecting every remaining edge. The full construction uses 62,056,340 predecessor calls. Even before emission these differ considerably from either the [five-gap cost](../frozen/FROZEN.md) or the [endpoint steps](../exterior/README.md). Treating the 865,946 joins as a speed ratio would be incorrect.

## A four-letter counterexample with no repeated name in the problem part

[Construction](ladder.hpp) · [Check](ladder.cpp) · [Results](ladder.csv)

Take m zero runs of widths 2m−1, 2m−2, …, m. Put 2m nonzero slots before them, one between each consecutive pair, none after. There are k=3m−1 holes. Let N be the zero mass. The F zero intervals fill [0,N). The i-th interval (from zero) translates by 2m+i. In particular every gap it sends on to another zero interval goes to a strictly later, narrower one. Each L endpoint of a zero interval inside [0,N) starts a signal before the interval it reaches. All subsequent zero arrows along that path are strict records from the L end. There is no self return for the zero-only partial problem.

There are quadratically many such records. At a coordinate y in the upper half of [0,N), let q be the number of zero domains finished before y, which is of order m. At least q−4 zero images have also finished because displacements are below 3m and widths at least m. Their two endpoints are distinct. At most q+1 of these signals could have terminated at F endpoints. Thus order m paths of gap arrows cross each such y. Integrate across this half of the axis. Each arrow spans less than 3m, so order m² distinct arrows are records. The argument takes place on the original zero intervals. Other disclosures outside them cannot prevent these records. It also works for the full system when each of the zero strips is disclosed by decreasing width.

To obtain a single physical cycle, follow the zero translations from each hole to its end among the last k base slots. Route that slot to the next hole cyclically. This arbitrary permutation costs just k ceil(log₂ k) extra rows over a fixed alphabet. Give the k ends first symbol 1. From end i visit new vertices labelled by the fixed-length binary digits of i, encoded as 2 and 3, then go to its required hole. Order new vertices lexicographically by their remaining digits and a low terminator keyed by the destination hole. Consequently successors within every first-letter bucket increase strictly. This is exactly stable inverse LF of the column of incoming letters. The primary can be hole zero. This yields n of order m² with O(m log m) runs. The only demand here is a primitive BWT, not a legal finite RLE1 parse.

For m=736 there are 840,867 rows and 19,977 runs. Widest first takes 248,556 joins for the 736 zero strips alone, including 247,820 extra, with no feedback. Shuffling takes 10,199. With all but the mark, the costs are 271,554 and 56,676 respectively. The checker verifies the actual permutation, primitive orbit, predicted counts and every encoded letter.

## Next question

Can several strips be disclosed as one batch, paying some extra records in exchange for locating both lists by sequential scans? The record law says exactly which endpoint times are being changed. It should be possible to decide the work on a chosen schedule independently of its storage format. A separate question is whether feedback can always be processed within a near-linear expected total without disturbing the exact exterior response.

Run `bash research/synthesis/insert/replay.sh "$w"` with w prepared by [the fixture script](../diagonal/replay.sh).
