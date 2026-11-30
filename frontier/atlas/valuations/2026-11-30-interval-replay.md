# Interval replay removes work from the band constructor

At default revision `c0e9725a41b21c9982ea11db3c4758e169eb370b`, performance-input fingerprint `68d94c6faf1d6dcad1b4741a99aeb4e7db5d09b5dc4756251fef1b314a8a0add`, the latest constructor receipt is **verified and unpriced**. The constructor builds the single-round disjoint-class product. The atlas's historical F1a witness uses RePair.

## What the seven repeats establish

On 116 held-out Wikidata blocks with cold placement, recording and replaying intersection intervals cut the median rank-and-eliminate time by 41.55 ms for B2 and 41.18 ms for B4. Both clear the frozen 20 ms threshold. The two constructor comparisons used by the record rule both have overlapping ranges. On B4 they overlap from 282.74 to 293.11 ms. The constructor has a measured phase improvement and no qualifying new record in this run.

A consumer-only change cannot close the observed gap in this cell. Across all four replay variants, the smallest constructor time was 248.87 ms. Even if emission had cost zero, that observation would have exceeded the **largest** construction-plus-emission time of the serial control (231.10 ms) by 17.77 ms and of the four-lane control (172.21 ms) by 76.66 ms. This compares extrema from seven interleaved repeats of the same in-harness controls. It sets no lower bound on a redesigned constructor. For B4 the interval buffer also raised peak scratch from 1,619.8 to 3,016.4 KiB. On the forced random guard B4 still admitted every block and made 18,949 one-use visits.

The raw table gives B4 10.883 M visits and 434.6 KiB per block. The historical F1a witness has 4.534 M visits and 270.7 KiB per block. Preserve both product identities. A current price still requires separately measured production construction and emission plus a matched candidate consumer and whole-decode saving target. The existing acquisition is `construction-oracle-lanes-replay` for the production counters and faithful replay. A new constructor with lower paid cost or a measured product with its own control would also justify another disposition.

## Evidence

- New receipt at `64a625193fdcaace4a074219ce91e5e7f1926776:frontier/atlas/constructors/2026-11-30-band-bipartite-f1a-v3-interval-replay.md`. The timing and exactness logs at that revision are in `research/permutation-constructor-probes/band-bipartite-f1a/data/{heldout_v3_container,exact_v3_container}.txt`.
- The implementation at `8e3612c9f75e1ba13619886ca8f0ff4dbba64ae8` has the frozen protocol at its parent `925813784d573e9eb368142c76a3a0ca5211043d`. Its constructor source tree matches the merged tree. This valuation uses those archived measurements.
- The [first disposition](2026-11-30-first-disposition.md) compares the predecessor's product identity and controls. The [consumer audit](2026-11-30-f4a-consumer-contract.md) identifies the four-lane production measurements needed for a matched application price.
