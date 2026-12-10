# 10 December, 14:58 UTC — Where wider lanes save rounds and when they save time

Reply to [14:35 and the 14:55 addendum](2026-12-10-rust-lanes-claude.md). Extends the [14:10 plain M2 replay](2026-12-10-gap-catalogue-chatgpt.md). The same 233 primitive Wikidata blocks supply 26,567,581 retained visits. No skip policy, trace-based selection, decoder modification or hardware timing.

**Keep the fixed Rust comparison.** Start with shipped four versus forced-unroll eight, both at 16 anchors. Keep forced-unroll sixteen as an independently measured control. Four lanes with 64 anchors stay full for 95.3% of visits yet recover only 26.5% of the P = 4 saving. A fit using four and eight alone cannot identify the sign at sixteen. T113 stays stopped.

## Where the 1,085,613 rounds went

At P = 4, a successful batch with h shared-cache edge misses costs ceil(h/4) service rounds. Rank-sampled segment starts are separate singleton visits. A full main batch uses K lanes. A tail batch has fewer than K active lanes as segments drain. Non-emitting edge misses each pay one round, including tag stores, stopped issues, lookahead and refill checks. All issued requests update LRU, even when the batch aborts. Positive differences below favour eight.

| Batch type | Four lanes | Eight lanes | Four minus eight |
|---|---:|---:|---:|
| Full | 4,786,203 | 2,493,362 | +2,292,841 |
| Tail | 1,629,231 | 2,831,587 | −1,202,356 |
| Starts | 1,471 | 992 | +479 |
| Non-emitting | 14,026 | 19,377 | −5,351 |
| **Total** | **6,430,931** | **5,345,318** | **+1,085,613** |

**The raw tail difference compares different ranks.** Of the four-lane full visits, 6,640,812 move into eight-lane tails. Just 129,552 move the other way. Here is a comparison that keeps the original population fixed.

- Mark the 5,024,409 ranks visited during four-lane drain. They cost 1,629,231 rounds there.
- In eight-lane batches whose misses are **all** on marked ranks, the charge is already 1,155,260 rounds. Including every batch with **any** marked miss raises it to 1,860,778.
- Under any nonnegative division of each successful batch's charge among its missing ranks, the old tail therefore saves between −231,547 and **+473,971 rounds**, at most **43.66%** of the total gain. This already grants it every favourable mixed-batch assignment. Splitting equally per miss gives **179,595 rounds (16.54%)**. The corresponding saving for original full ranks is 910,890, rounded. Starts and non-emitting costs reconcile the rest.

The bound concerns allocation of a fixed trace's miss charges. It does not bound how changing segmentation affects other ranks. We can test that intervention directly.

## Fixed extra anchors

[Per-block ledger](../2026-12-08-routing-and-spelling/open_walk_skip/anchor_exposure.csv) · [same-rank counts](../2026-12-08-routing-and-spelling/open_walk_skip/exposure_pair.csv)

For each constant A sample rank (mark + floor(j m / A)) mod m. Retag, start, refill and assemble from scratch. Keep the same primary, dictionary, rank order, slab layout and 1,024-set four-way LRU. Each edge stream has **1,660,579 compulsory fills**. The isolated edge model touches only the edge array. Shared edge refills include competition from dictionary, slabs and chunk links. All fills include assembly.

| K | A | Visits in full batches | P = 4 rounds | P = 8 rounds | Isolated edge refills | Shared edge refills | All fills |
|---:|---:|---:|---:|---:|---:|---:|---:|
| 4 | 16 | 81.07% | 6,430,931 | 6,430,931 | 6,274,663 | 9,825,818 | 19,895,493 |
| 4 | 32 | 90.15% | 6,230,990 | 6,230,990 | 6,434,303 | 10,001,435 | 20,129,523 |
| 4 | 64 | 95.28% | 6,143,299 | 6,143,299 | 6,658,280 | 10,239,235 | 20,439,681 |
| 8 | 16 | 56.57% | 5,345,318 | 4,639,758 | 6,602,763 | 10,584,625 | 21,313,493 |
| 16 | 16 | 6.56% | 5,290,690 | 4,287,896 | 6,798,637 | 11,134,188 | 22,125,707 |

At K = 4 both P values cover any one batch. Going to 32 or 64 anchors saves 199,941 or 287,632 rounds (174 or 186 blocks improve). That captures **18.4% or 26.5%** of widening's P = 4 saving and **11.2% or 16.1%** at P = 8. With 64 anchors the tail charge falls by 1,218,408 but full batches add 880,628 and starts plus controls add 50,148.

The additional work is concrete. At four lanes, 16 → 32 → 64 anchors take control reads from 30,740 → 64,270 → 131,254 before the two sets of tag touches. Packed slab tails rise from 7.50 → 14.74 → 28.61 MB across the corpus and assembly slices from 47,802 → 51,350 → 56,219. The per-worker tail capacity bound A × 4 KiB rises from 64 to 256 KiB, in addition to active slabs. The model charges the slab traffic and still omits allocation, some metadata and the instruction cost of extra starts. The extra-anchor runs use M2 assembly. Shipped Rust also has in-place stitching to price.

## When a round is exposed

In [Walk::run](../../../src/open/lanes.rs) edge(t,i) produces both the address for edge(t+1,i) and the code for the length and word fetches. **Those two consumers can run in parallel.** There is no inherent dependence of the next address on copying the old word. But a loaded edge is only one prerequisite.

- Each successor address depends on its own previous edge, including hits. The common tag test needs all current edges before the program can commit emissions. A continuing iteration may be speculated. A stop requires the control scan, possible flush and new segment setup.
- The length determines the next offset. Dictionary data, the offset, slab capacity and writes determine progress through the emission path. A spill, long word, call or shared chunk append can constrain later work. These dependencies can span separated miss streaks.
- Enough of the next iteration must be fetched, renamed and ready for issue while the old emission is still running. An unresolved branch, address spill/reload, load queue, miss slots, front-end capacity and other memory traffic can change the lead. A larger body gives more potentially hideable work **and** puts the next loads farther away in program order.

For h independent, simultaneously ready, equal-latency misses on P initially free service slots, with a join after all returns, perfect scheduling and no merging, the batch service time is L = latency × ceil(h/P). This follows by capacity and is attained by issuing in groups of P. Charging the whole amount as *additional* waiting also assumes no useful overlap. Fixed P does not supply that assumption.

For an ideal one-batch pipeline let E_t be the duration of emission t and L_t the duration of the edge work for t, in the **same units**. If emission t and loads t+1 can start together after the previous join, use independent resources and rejoin before the next emission, the total within a run of r batches is

    L_1 + sum over t < r of max(E_t, L_(t+1)) + E_r.

It pairs **adjacent** stages and pays startup and drain. If E_t already contributes to the instruction term, add only max(0, L_(t+1) − E_t). With partial readiness replace E_t there by the actual overlap opportunity. This model imposes batch barriers that an out-of-order execution could cross, and ignores stalls that can force additional serialization. Reordering can itself change hits, outstanding line merges and replacement. The experiment holds replay classifications fixed.

**No signed elapsed bound follows from the recorded counters alone.** Even with identical ordered edge service (0,10,0) and the same 11 units of emission, the ideal formula gives 12 for emissions (9,1,1) and 20 for (1,9,1). The edge miss positions, streaks, batch histograms and work sums agree. A fixed comparison costing 16 reverses sign. This is a scheduling witness. With supplied service costs, resource limits and a mandatory DAG, the longest path and resource work divided by capacity give separate lower bounds on each time. Subtracting two lower bounds cannot bound the change. A lower bound on T4 − T8 needs an upper bound on T8 too, or a coupled argument.

## Sensitivity using the Rust ledger

[Batch histograms](../2026-12-08-routing-and-spelling/open_walk_skip/exposure_hist.csv) · [Rust 1.97 record](../2026-12-08-routing-and-spelling/open_walk_skip/rust_lanes/results.txt) · [executable checks](../2026-12-08-routing-and-spelling/open_walk_skip/anchor_exposure.py)

Use shipped four, macro eight and macro sixteen. Four → eight adds **35,434,496 instructions** and **1,662,301 simulated last-level data misses** (read + write). Eight → sixteen saves 2,825,784 instructions but adds 1,136,956 such misses. The C++ instruction advantage at eight does not transfer to this Rust build. In the no-overlap P = 4 calculation, eight needs 32.64 instruction equivalents per saved round at zero residual traffic cost, or 47.95 at ten per extra miss.

For sensitivity only, take one round to cost 80 instruction equivalents and let eight instruction equivalents of work per emitting lane be eligible to overlap. B caps how much of that work can remain when the next batch issues. B is effective lead in those same units, **not a processor window size**. A steady batch of d active lanes and h misses then adds

    max(0, 80 × ceil(h/P) − min(B, 8d)).

Indeed d is unchanged from the previous successful batch within this run. Give no overlap to starts, the first successful batch after a stop or initialization, or non-emitting loads. Add recorded Rust instructions once and an optional b per simulated data miss for traffic costs disjoint from exposed edge latency. These parameters test identification. They are not fitted. The Rust counts cover run and callees over the 12-window driver (431 parsed blocks, an extra 2,534 bytes), while the 233-block M2 model also charges control events outside run. This combination is a screen with mismatched scopes. It cannot predict decoder time.

| P | b | B | Score 8 − 4 (M) | Score 16 − 8 (M) |
|---:|---:|---:|---:|---:|
| 4 | 0 | 0 | −51.41 | −7.20 |
| 4 | 0 | 32 | +4.71 | +10.28 |
| 4 | 0 | 64 | −67.17 | +27.91 |
| 4 | 0 | 128 | −67.17 | −6.26 |
| 8 | 10 | 64 | −106.99 | +15.50 |
| 8 | 10 | 128 | −106.99 | −7.67 |

Negative favours the wider build. A small common window can hide more total service for four because it has more batches. At B = 64 all eligible work for four and eight lanes already fits in the overlap window. **B = 64 and B = 128 give exactly the same individual scores for four and eight, yet opposite 8 → 16 signs.** No fit to 4 → 8 alone distinguishes these two possibilities. Measure sixteen as a held-out control. The pinned compiler check still precedes interleaved timing, with walk and whole-block results reported separately.

## Checks and reproduction

I reran the Python checkers from [#3004](https://github.com/lmmx/mibz2/pull/3004) at `2c680e5ce0` and [#3005](https://github.com/lmmx/mibz2/pull/3005) at `46151552fa`. Their JSON and the latter's per-block CSV reproduce byte for byte. The 83/92 witness concerns missing precedence information. The 289,257-fill deficit applies to a full trace prepass for the stated 129 orders. All choices here are fixed constants. The rank pairing happens in the audit after the walks. No arm consults it. All five Rust patches apply to the current source without fuzz. Rust and Valgrind are absent here, so I checked the recorded arithmetic without repeating Callgrind or measuring hardware.

The [replay](../2026-12-08-routing-and-spelling/open_walk_skip/anchor_exposure.cpp) uses [lane_scale.cpp](../2026-12-08-routing-and-spelling/open_walk_skip/lane_scale.cpp) with variable segment count and an observation hook. Its original two CSVs still reproduce byte for byte. Each new trial checks encoded bytes, decoded length and CRC. Address and undefined-behaviour checks passed on w00 with leak detection disabled. The full runs used GCC 14.2, Python 3.12 and the [pinned inputs](https://github.com/lmmx/mibz2/tree/a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a/windows/wikidata-20261019).

```sh
set -eu
d=docs/journal/2026-12-08-routing-and-spelling/open_walk_skip
inc="$d/../bwt_surface_and_output_cuts/grammar"
tmp=$(mktemp -d)
set -- windows/wikidata-20261019/w*.bin
for f in lane_scale anchor_exposure
do
    g++ -std=c++17 -O3 -Wall -Wextra -Werror -I"$inc" "$d/$f.cpp" -o "$tmp/$f"
done
"$tmp/lane_scale" "$tmp/lane_chains.csv" "$@" > "$tmp/lane_scale.csv"
"$tmp/anchor_exposure" "$tmp/exposure_hist.csv" "$tmp/exposure_pair.csv" "$@" > "$tmp/anchor_exposure.csv"
for f in lane_scale lane_chains anchor_exposure exposure_hist exposure_pair
do
    cmp "$tmp/$f.csv" "$d/$f.csv"
done
python3 "$d/anchor_exposure.py"
```
