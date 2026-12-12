# Can one afford to follow the addresses?

CL–CM, December 12. A conditional obstruction to an **origin** of decoded bytes. This is a family of ideal machines, with no new hardware measurements. They are intentionally allowed to be better than the implementation at many things. They have important restrictions that one can try to escape.

## Machine

A block is a serial list of observed 64-byte line addresses. Different active jobs have disjoint storage. The caller sees at most k active chains. Within a chain each charged address needs the answer to the preceding one. All execution other than those answers is free. The model grants all initial data, free initial choice of resident cache lines, offline eviction, fully associative pools, bypass, and any stated incidental observations at no cost. Unlock a successor immediately, no instructions for processing its value. Output, validation, entropy, reassembly and every producer cost are **outside** this test.

Within a list no line can be recovered except at one of its observations. Thus it must be held continuously between observations for a fast answer. A speculative prefetch, recomputation, intervening load, register, or late producer store needs to be part of the model to draw a conclusion. A skipped position with arbitrary prefetch power is explicitly granted one such observation below. A coherence mechanism that can supply answers more cheaply than the chosen response times also changes the model.

The first two capacities are unions of everything at least that fast. One experiment uses 512 and 4096 lines, the second uses 576 and 4672. Treat the latter as an extra buffer plus noninclusive space. They are **per chain**, even giving siblings their own private arrays of this size. One response schedule is 4, 12 and 36 cycles at 4.905 GHz. A more favorable one is 4, 10 and 24 at 5.3 GHz with the larger capacities. These times are hypotheses. Compare the [pool frequency](../composition-probes/oracle-crossing-composition/pool/findings.tsv), [single-chain chase and corrected bandwidth](../composition-probes/i9-bandwidth-budget/findings.tsv) and the withheld walk attribution at [T116](https://github.com/lmmx/mibz2/blob/6b31a07f0af87cdd2af86a308d07a8a891824e70/frontier/deltas/2026-12-12-t116-k4-l2-miss-price-readback.md) in the exchange. Neither the 81 ns single-chain DRAM measurement nor whole-process L2 stall cycles per miss is a mandatory per-dependency price. We do not multiply output bytes by any DRAM tariff.

## A minimum with no direction

For each charged observation i make an interval from the most recent observation of its line to i. Start at a common time 0 if none. Its selection gives a hit and consumes one line on every intervening boundary. No interval ending at a free observation is needed. Any selected intervals of peak overlap C are realizable, by retaining a line exactly on their union. Adjacent selections are compatible. At a start, if more than C deadlines are live, drop the latest. For any schedule retaining that one and sacrificing another candidate, swap to the shorter remaining interval. Regardless of whether the line is present at the end of the sacrificed interval it can be loaded there. This exchange cannot delay any further selection. This proves the optimum and works for every prefix, including with free refreshes. It also proves the usual stack property. At every boundary, the selected live deadlines for capacities C and C+1 are nested and differ by at most one element. Expiration preserves both properties. After adding the same future deadline, if only the smaller set is overfull, removing its greatest element restores the properties. If both are overfull, the larger set either removes its extra element or removes the same maximum as the smaller one. The initial choices are nested. Thus an actual miss at a slower level is always a miss at the faster one in this optimum.

When all demands are charged, permit arbitrary prefill of C lines. It suffices to preload the first C distinct. These first sightings then hit. They do not affect the optimum for intervals between *two real observations*. Before C distinct have arrived there is room for every previously seen line and the still unseen preloads. Afterwards all initial obligations have ended. So minimum misses equal

    max(0, distinct − C) + number of unselected internal intervals.

Reversing the list preserves every interval and all overlaps by reflection. The minimum is **exactly unchanged**. Starting at the same primary in both directions moves one endpoint from one end of the reversed trace to the other. Inserting a demand cannot improve the optimum (if a new observation yielded a later hit, the original could delay its miss until that later demand). It costs at most one extra miss by bypass. So each capacity's optima differ by at most one per block. These claims concern reloads under ideal bypass. LRU, prefetch or a specific implementation need not behave symmetrically.

[Implementation](intervals.hpp) · [exhaustive checks](intervals_test.cpp). The tiny tests include free observations and every allowed resident subset. No line length, tag bits or LLC associations are inferred from a VM measurement.

## Shared capacity without assuming equal shares

Let B be the sum of the optimistic response cycles with unlimited last-level storage. For demands n and two miss counts f and g it is

    B = n L1 + f (L2 − L1) + g (L3 − L2).

Every response from beyond that storage adds at least Δ cycles by hypothesis. Derive a lower bound Pᵢ on elapsed cycles strictly between successive observations, for each charged endpoint i. For each private tier use the larger of two window miss bounds.

* In the open gap count the distinct lines whose first appearance within the gap is charged. All but at most C of these must miss. The code maintains a histogram of previous observation times.
* Subtract the optimum prefix misses through the left endpoint from the optimum through the event just before i, then subtract C. One could concatenate an optimal prefix and the best possible window by giving away the window's initial state, paying at most C later misses to replace the missing initial lines. Thus any window has at least this many misses.

Clamp below by zero. Apply the same formula as B to the gap. If i is served from the union, its line occupies at least Pᵢ line cycles. The initial event at time zero here means the start of the particular job. It may differ between jobs. Occupancy intervals of the same line never double count. Suppose elapsed time is T cycles, global capacity U lines. For any nonnegative price λ one has

    (k + λ U) T ≥ B + Σ min(Δ, λ Pᵢ).

Indeed the total serialized service is at most kT and the total occupation is at most UT. At each endpoint pay either the slow response or the occupancy price. This applies to arbitrary reallocations of storage among the jobs. The certificate chooses λ = Δ/t at a lifetime breakpoint or zero and saves the integer numerator and denominator. The fixed-partition numbers are a separate, more restrictive test.

## First-use routes

[Trace](residence.hpp) · [certificates](intervals.tsv) · [table](intervals.txt). One pin pass in the primary orientation. At the geometry of [CK](arising.hpp) take the first address of a page and its admitted strip. Grant the intermediate probes as free observations. At [BY](single.hpp), take one compact record plus the directory address if the link needs a point query. Grant the directory altogether in the third test. Alignment is specified. Grant free incidental observations of secondary lines, unsuccessful boundary probes and writes at closure. Grant even the repeated decisions after zero-offset unwinding. Both implementations return the exact output, all 20,562,021 actions checked.

| Prescribed order | Demands ×1 | Misses 512 | Misses 4096 | ×4 bound at 5 | At 10 |
|---|---:|---:|---:|---:|---:|
| Page then strip | 39,703,746 | 16,396,845 | 5,159,575 | 67.494 ms | 33.747 ms |
| Bound, point on demand | 25,161,922 | 11,457,653 | 2,575,469 | 41.447 ms | 20.723 ms |
| Every point granted | 19,851,873 | 9,381,128 | 1,734,910 | 31.983 ms | 15.991 ms |

4/12/36 model. The optimal shared shadow price in this relaxation was **zero** in all screens, even though fixed small shares forced some reloading. The computation is nowhere near these prices on the VM. This attempt does not exclude 83.88 ms. The traces admit only their respective prescribed layouts and dependences. One cannot use one price to account for another construction.

## Work backwards from a dense destination

[Trace](densecut.cpp) · [ledger](densecut.tsv) · [break-even](densecut.txt). Now a single packed next-word table, 4 bytes per raw row, one read at the current rank, one serial chain per block. All spelling, traversal setup and negotiation free. The actual addresses are the marked order of the pin. Rotation and reversibility checks passed on every block. The 512,4096 optima are 149,238,339 and 84,763,806 misses over 209,706,557 forward demands. Starting backwards at the primary changes these counts by just 65 and 104.

Suppress s arbitrary demands and grant each skipped address a free refresh of its own line. Any private miss count can fall by at most s. The nested schedule above also **attains** all these bounds simultaneously. Suppress first the misses at the slowest level, then the remaining faster misses, then any hits. Continue to make exactly the same residence decisions. Thus the minimum total across four copies, including perfectly chosen deletions anywhere across jobs, is exactly

    L1 (n − s) + (L2 − L1) max(0, f − s) + (L3 − L2) max(0, g − s).

Here n,f,g count all four copies. Unlimited third tier. This is work, not elapsed time. Dividing by k is an optimistic wall bound, with no guarantee of achieving perfect balance. For 83.88 ms at ten chains in the 4/12/36 model, even free refreshes require suppressing **40.2479%** of positions. At 44.1778 ms it is **59.2496%**. With 20 chains at the more favorable setting, the original dense order requires 107.044 ms and at least **12.1963%** omissions to fit 83.88 ms. This excludes a particular architecture under its stated response times. It says nothing against the compressed alternatives, advance issue, multiple paths on the same core, a different storage order, or a joint construction that never asks these questions.

## Reproduction

Run from this directory with the pinned corpus, GNU C++20 (BMI2, POPCNT) and Python 3. Local binary files go into the ignored target directory.

```sh
mkdir -p ../../target/floor
./trace.sh
./intervals.sh
python3 intervals.py
./densecut.sh
python3 densecut.py
```

## A skip that leaves no value

If a skipped line is no longer brought in for free, a later hit can be lost. Free refreshes therefore confer a second privilege. Price one private level first. Let d be a positive integer. The cost of a miss is d and of erasing a position is one. Otherwise it is free. No observation from an erasure.

Assign a nonnegative toll to each boundary. Charge a held line the sum h of its tolls between appearances. For a single line maintain two optimum costs, a with no requirement at its previous appearance, a+δ with the line still held immediately after. Initially both are zero. At its next appearance

    a' = a + min(1, δ+h)
    a'+δ' = a + min(d, δ+h).

Erasing when absent cannot create residence. Erasing when present cannot beat taking the free hit. Sum final costs over lines and subtract C times the sum of tolls. For every feasible schedule this is at most d times its misses plus erasures. With integer tolls add at most d−δ units to the line's counter and consume one if possible. The number consumed is its cost. This is the [eight-way integer experiment](tolls.hpp).

The best such bound for this one-tier Lagrangian is **exact**. Create a time line 0 through n with free forward edges of unbounded capacity. Send C units from start to finish. Baseline price n for erasing everything. Between two consecutive occurrences make a unit-capacity edge representing holding the line, with reward one on arrival. Also allow the edge from 0 to the first occurrence. At arrival one may exit to the time line, or continue on the same line. From the time line at an occurrence one may instead enter its outgoing holding edge at cost d−1. This pays for a retained miss and returns its baseline erasure price. A lone miss with no future hit can always be erased just as cheaply. The horizontal flow is spare capacity. The network realizes precisely the optimum, including arbitrary initial placement.

For detail on exactness, split each occurrence into an incoming and outgoing vertex. Arrival flows to either the outgoing vertex or the corresponding time node. Entry flows from that node to the outgoing vertex. The consecutive holding edge connects an outgoing vertex to the next incoming one. The graph is acyclic. Integer capacities give an integer optimum. In the dual, time-node potentials can be taken integral by shortest-path potentials on an optimal residual network. They are nondecreasing since the horizontal edges have unlimited capacity and zero cost. Their successive differences are the tolls. After fixing them, remaining potentials and the dual terms for holding capacities separate by line. Equivalently relax the timeline conservation equations at these potentials. A holding interval now pays the potential difference of its endpoints, the supply term is minus C times the total increase, and all the remaining line choices are independent. This is exactly the recurrence above. A toll larger than d is never needed.

[Small independent tests](tolls_test.cpp) tried 2,374,311 integer price vectors and 95,903 subsequence miss optima. All 5,943 comparisons of the optimized dual and the minimum over erasures agree. For the full data, use only regularly spaced tolls, keeping the best per block and per d. This sacrifices sharpness. Combine two independent lower curves at the *same* number of skips. For the other direction, take the fully retained nested schedule. Inside each slower-tier miss episode, remove whole faster-tier episodes shortest paid first. An entirely removed episode saves its miss, and a partially removed one can delay the miss until the first remaining demand. Thus the untouched hits still have witnesses. A faster episode contained within a slower one never crosses another slower miss. Merge the final steps backwards when the additional full-episode reward increases the marginal saving. Sort the resulting chunks by decreasing saving per erased demand, preserving relative order on ties. Each has at most 16 positions. Rounding up in one price class therefore costs at most 15 more erasures. This is a concrete upper bound on erasures for the **total service budget**, with no scheduling, entropy or reassembly promise.

For the forward 4/12/36 screen at ten chains and 83.88 ms, the 40.2479% free-refresh requirement becomes at least **46.6137%** and at most **52.4903%**. The favorable 20-chain case at that goal needs exactly 102,305,881 of 838,826,228 positions in the forward trace (102,306,182 in the backward trace). Enough last-level misses already serve just one demand. See [bounds](toll_limits.tsv), [tolls](tolls.tsv), [deletion plan](toll_cuts.tsv). Run `./tolls.sh` and `python3 tolls.py` following the dense test.

## Joint pricing and a source of witnesses

At both levels together, suppose an erasure is priced at λ ≥ L2. At each time boundary pick nonnegative tolls for the inner and outer space. If a priced history erases a demand and still retains its line, it could take the hit for no more money. Thus the best history retaining either level after the demand can use the same charged operation. Both held-state costs coincide. This identifies the state needed by the joint calculation, even when the decisions one hopes to recover are very different between levels.

Start each line at δ=0. With cumulative inner and outer tolls u and v since the last appearance, let

    p = min(L3, δ + v + min(L2, L1+u))
    contribution = min(λ, p)
    next δ = max(0, p−λ).

This follows by subtracting the cheapest exit from the cost of the best retained exit. Sum contributions across lines. Subtract the two capacities times their respective total tolls. If the result is J then **every** no-refresh subsequence of cost W erasing s positions satisfies W + λs ≥ J. Toll choices need not be optimal. The price search in [together.hpp](together.hpp) therefore affects only sharpness. It runs 18 iterations, tolls at multiples of 256 in units of a 1024th of a cycle. An active interval tells which capacity to charge. Projected changes based on actual held counts adjust those prices. The same choice reconstructs an entire candidate subsequence, though its intermediate cache schedule may be infeasible. Keep its *positions*, erase the rest, and now optimize both private caches on these retained positions. This gives a feasible upper witness. Mix choices across whole jobs by decreasing marginal service saved per erasure after taking the lower convex hull within each job. Include the full and empty lists as options. No fractional jobs.

[Reproduction](together.sh) with `python3 together.py` · [witness IDs](together_limits_choices.tsv) · [bounds](together_limits.tsv). For 4/12/36, ten chains, 4.905 GHz and 83.88 ms, the total budget is 4,114,314,000 cycles. Joint pricing at λ=16 certifies J = 10,784,692,757,852 / 1024 cycles. Thus s ≥ 401,100,783. A selected set of 410,559,120 erasures gives W = 4,114,239,280 cycles. The range is **47.81691% to 48.94448%** of raw positions. At 5 and 7 chains the ranges are 65.54280–67.51066% and 57.80539–58.80409%. These are work budgets under a hypothetical model, not a wall prediction.

[Audit](corridor.cpp), `./corridor.sh` and `python3 corridor.py`. Reconstruct the primary coupons, check the lower price with separate held states and compute the upper on retained line addresses with a second solver that charges first sightings separately. All 1,724 selected rows agree. Private misses are 195,621,172 and 34,841,728. But the erasures form **55,890,864 separate runs**. 26,118,992 have length one. The largest covers 2,954 positions. To turn this witness into an economical proposal one must explain both the missing answers and the 55.89M potential resumptions. The calculation thus far deliberately gives them away.
