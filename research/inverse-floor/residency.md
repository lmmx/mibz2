# Can one afford to follow the addresses?

CL–CM, December 12. A conditional obstruction to an **origin** of decoded bytes. This is a family of ideal machines, with no new hardware measurements. They are intentionally allowed to be better than the implementation at many things. They have important restrictions that one can try to escape.

## Machine

A block is a serial list of observed 64-byte line addresses. Different active jobs have disjoint storage. The caller sees at most k active chains. Within a chain each charged address needs the answer to the preceding one. All execution other than those answers is free. The model grants all initial data, free initial choice of resident cache lines, offline eviction, fully associative pools, bypass, and any stated incidental observations at no cost. Unlock a successor immediately, no instructions for processing its value. Output, validation, entropy, reassembly and every producer cost are **outside** this test.

Within a list no line can be recovered except at one of its observations. Thus it must be held continuously between observations for a fast answer. A speculative prefetch, recomputation, intervening load, register, or late producer store needs to be part of the model to draw a conclusion. A skipped position with arbitrary prefetch power is explicitly granted one such observation below. A coherence mechanism that can supply answers more cheaply than the chosen response times also changes the model.

The first two capacities are unions of everything at least that fast. One experiment uses 512 and 4096 lines, the second uses 576 and 4672. Treat the latter as an extra buffer plus noninclusive space. They are **per chain**, even giving siblings their own private arrays of this size. One response schedule is 4, 12 and 36 cycles at 4.905 GHz. A more favorable one is 4, 10 and 24 at 5.3 GHz with the larger capacities. These times are hypotheses. Compare the [pool frequency](../composition-probes/oracle-crossing-composition/pool/findings.tsv), [single-chain chase and corrected bandwidth](../composition-probes/i9-bandwidth-budget/findings.tsv) and the withheld walk attribution at [T116](../../frontier/deltas/2026-12-12-t116-k4-l2-miss-price-readback.md) on current master. Neither the 81 ns single-chain DRAM measurement nor whole-process L2 stall cycles per miss is a mandatory per-dependency price. We do not multiply output bytes by any DRAM tariff.

## A minimum with no direction

For each charged observation i make an interval from the most recent observation of its line to i. Start at a common time 0 if none. Its selection gives a hit and consumes one line on every intervening boundary. No interval ending at a free observation is needed. Any selected intervals of peak overlap C are realizable, by retaining a line exactly on their union. Adjacent selections are compatible. At a start, if more than C deadlines are live, drop the latest. For any schedule retaining that one and sacrificing another candidate, swap to the shorter remaining interval. Regardless of whether the line is present at the end of the sacrificed interval it can be loaded there. This exchange cannot delay any further selection. This proves the optimum and works for every prefix, including with free refreshes. It also proves the usual stack property. At a start, a new endpoint e ejected from the larger set can't survive in a full smaller set unless some larger endpoint in the smaller set would have been ejected instead. Directly, given nested sets of sizes at most C and C+1, inserting a common endpoint and truncating the latest preserves nesting whenever the larger set is not full or the smaller set is full. The remaining case needs the invariant that the larger has at most **one** more live endpoint. It holds initially and is preserved by expiration and insertion. Thus an actual miss at a slower level is always a miss at the faster one in this optimum.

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
