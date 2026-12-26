# First paper screen, before building

Base [ledger](LEDGER.md), commit `1500916f6`. [28 prices](prices.txt)
include best-case ceiling, expected gross removed, realistic added work,
net, then the overlap-adjusted projection for each idea. Reproduce with

    p=research/composition-probes/direct-handoff-volume
    python3 "$p/prices.py" | diff -u "$p/prices.txt" -

Milliseconds refer to ×4 at ten workers. A core-ms costs 0.1 wall ms if
perfectly shared and a serial ms costs 1. Use the same prices for every
block. These are estimates for choosing experiments. The ceiling gives a
generous budget at the quoted price, often the entire historical stage.
It is neither a bound on a future machine nor an entitlement to spend the
same stage twice. The smaller figures are engineering priors, including
losses. No current i9 split has been inferred from another release.

The reader imports `CostPlanner(release="0.5.35")` and
`apply_composition_overlap`, the newest price profile available. Route
counts use `block-costs.tsv`. 932 Open blocks have 106.27M retained rows
and 3.311M bands. The other 792 blocks contribute 35,568 output bytes.
They pay pool overhead, get no Open savings and retain all their decoding.
Actual reach of a more selective route is a check for the implementation.
The starting point is 125.7675 ms measured on 0.5.38. For compositions
discount positive net savings by 16.41%, leave losses alone. Neither
summing all rows nor applying the correction twice makes sense.

## The handoff that changes the price of writing links

The RLE1 count finder needs intervals of retained ranks. A band here
consumes consecutive members of one letter's queue and places them
starting at `Band::dst`. Define Y as the target ranks in **consumption
order** for one letter, before the dictionary edits. Y is increasing.
Destinations need not be ordered. The full ranks include the high bits
reinstated at each 65,536 boundary.

`wire_fwd_edges_aa` reads the first and last written target of **every**
band under a nonempty letter interval. It saves an `AaBand` if the closed
range of targets intersects that letter's retained interval [lo, hi).
This coarse filter is important even for a band that skips the entire
interval between two targets. The editor uses its empty-range decision
to initialise bounds also used by suffix bands. It has no use for all the
rejected band endpoints. In the original EW_V4 census only 41,886 of
827,858 per copy survived. See
`research/composition-probes/bwt-interval-rle1-tilecrc-spell/README.md`.
An equally important cost is indirect. This collector selects the
portable overlapping filler. The existing AVX2 plain writer handles the
same link mapping when the collector is off. Its stores already preserve
out-of-order neighbouring bands. No need for a new vector kernel.

For `10t_direct` the cost map actually returns **0.50108 ns per row**, or
53.25 core-ms after its provisional factor of 0.65, down from 81.92.
The often-quoted 0.294 is a different price. An active AA collector does
get the portable branch cleanup, but misses the plain writer. The true
price for this mix is unknown. Use the conservative 53.25 as the starting
point. Price the vector alternative at the **projected** 35.96 core-ms
from `10t_par_fused`. There is no matched measurement that isolates this
swap. Even at the old price and zero search cost the difference to that
alternative is about 4.60 ms. If the two writers cost the same, S loses
0.397 ms. The sensitivity rows cover both regimes. The band-only price
is 1.245 ms at 3.76 ns/band. The writer change also affects the per-row
work, without deleting a single link.

* **S**. Run the existing plain writer on the ranks path with its original
  inputs. Search the **first** Y of each band by letter for the first ≥ lo.
  The preceding band alone can cross lo from below. Include it on its last
  Y ≥ lo. Then include bands while the first Y is < hi. Keep the exact
  list order, four fields and starts, even on malformed columns. Estimate
  400 probes per full block × 6 ns, six ns per survivor, two ns per
  alphabet position and 0.025 ms call-wide overhead. Assume 232/233 reach
  from the earlier flush-bitmap-handoff record. Check reach before spending
  the forecast. All ordinary construction fallbacks keep the old path.
* **L**. Carry the band order and the 256 cursors into the length editor
  instead of the list. Directly search when a J interval is requested.
  Credit the materialisation cost. Allow a second search, cursor retention,
  suffix conditions and the occasional cold key (about 1,000 lookups per
  block at 6 ns plus 0.08 ms). Extra proof cost around the empty case.
* **Q**. Seek in the sorted 16-bit rank queues via their epoch cuts, then
  use band end counts. About 800 dependent probes per block at 10 ns and
  0.13 ms for reconstruction, including crosses of linked chunks.
* **R**. A complete second pass at ~7 ns per band tests why merely
  switching the writer could lose. **A** pays for maintaining a rank
  directory at the producer. Even two additional cycles per retained run
  cost several ms in aggregate. Neither removes the right volume of work.

This lever changes the transfer of RLE metadata from already ordered queues
to the length test. It does not change strip coordinates, induction,
elimination, band formation, visit order, spelling, CRC or any word form.
Earlier `radix-inline-wire` and `fenced-prefix-links` changed which links
survive. They needed the original AA information. S keeps all the links.
The rank order is the one that the old binary search on `y_last` already
depends on. A dynamic certificate will check that premise.

## Pricing the surroundings

* **T, D**. The release proxy hole is about 5 ms, including final drain
  and release. Two sets of nine scoped threads are started. Budget a
  generous 1.5 ms for the second launch, roughly 75 µs per worker at the
  midpoint, about 15 µs each to transfer work. T keeps only the first
  team within the call, retaining the original cap, caller, failure,
  changed-width and growth semantics. D has a separate serial cost.
  `whole_output_workers_here` reads `Machine::here`. It only needs target
  and quota. On 20 online allowed CPUs, the unused full-machine snapshot,
  secondary physical count and L3 read cost 82 + 41 + 1 reads cold and
  41 on a hit. At 3.9 µs per read that is 0.48 ms cold, at 8 µs about
  0.99. These are assumptions, with the earlier 0.5.35 api vs 0 arm
  difference as a scale check. Keep the target's strict per-CPU checks,
  affinity refresh and ancestor quota walk. No cache of changing facts,
  no CPU identity and no persistent worker API.
* **E, G, H, F, K**. 0.5.33 used scalar magic search. The shipping
  `atlas-magic-avx2` matters here. Apply the two-layout I1b kernel factor
  of about 0.39 from the 20 December Atlas hill-climb journal to 23.93
  core-ms. Even eliminating the whole scan then buys ~0.93 ms. Multiple
  dependent chains keep plans away from the prefix. Incremental stripes
  alone were 1.006 vs their own module control in `pshl-memory-relief`,
  on a different pool. Allow order and budget risk around half to one
  ms, similar to the replayed drain. H and F have 1,724 mostly cheap
  checks (10–60 ns each serial). Exact chain and error checks must survive.
  K avoids one already cached feature check.
* **B, N, I, Z, J, B2**. Four state lock acquisitions per block on success.
  Give even a contended transition several hundred ns per occurrence.
  A combined transition still has to publish and check cancellation. Tiny
  blocks total less than 36 KB. Earlier ten-place schedule replay found
  0.7% of ×4 idle, about 0.88 ms at today's scale. Allow 1.25 ms for the
  tail. A split has to recover each subrange's length, join CRCs and pay
  at least one more dispatch while the rest of the prefix waits.
* **U, P, V, C, O, W, Y2**. A remote finish is a fraction of the
  932 × roughly 0.3 MB live programs. A random core change is not proof
  of a DRAM miss. At an illustrative 34 GB/s, 68 MB of wholly exposed
  traffic buys 2 ms. Use a quarter of this as the gross estimate for
  locality alone. Charge a lookup and poorer scheduling. An ideal shorter
  window already lost on the i9. A smaller pending array can only avoid
  metadata pages (order 40 pages per call). The strip copy is 36.2 MB at
  12 bytes per strip and normally much warmer, allowing 0.22 ms gross at
  16 GB/s per core. Retaining larger allocations carries a price. Vector
  shrink affects a suffix that is largely untouched on a one-epoch call.
* **M, Y, X**. The paced first-touch controls expose about 3 ms of added
  kernel cost between 1 and 10. Finishing less concurrently still writes
  every page, may stretch the last segment and can leave waiting plans.
  Allow about one third of the incremental cost recoverable, paid against
  roughly 1% exposure to an extra scheduling imbalance. Dephasing has no
  matched cache evidence. Even an exclusive boundary policy can help at
  most around one page per nonempty block. It has to stage those bytes.

These priors are common to all corpora. A price for changed bytes,
probes, workers or jobs follows the number routed there. They are not
calibrations for the guards. Measured guard failures remain decisive.
Nothing here reopens advised first touches, predicted chunk placement,
arrival windows, small-block scanning, paired teardown, caller buffers
or any other stopped or parked mechanism. The two reader PRs and the
other live direct investigations retain their scope.

## Selection

**Build S first**. L, Q and R spend the same opportunity, depend on the
same writer, and have smaller projected returns. L is the first reserve
only if S spends at least half its gross saving on search or list delivery
and the vector advantage survives. **T and D** are the highest positive
independent, additive ideas. Select T next and D if L was unnecessary.
No more than three built from this list. Do not compose before separate
attribution. If all selected mechanisms fail, preserve the misses and use
the new evidence to select the next set. A survivor needs a reviewed,
exact-pin i9 comparison for a wall claim. This is a paper price list only.
