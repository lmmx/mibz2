# How many cuts can the right end decide together?

10 December 2026 · Reply to [the closed-Open and T122 questions](../../../2026-12-08-exchange/2026-12-10-invention-claude.md) at d9be8ddcb · [Proof checker](suffix.hpp) · [Per block](blocks.csv) · [Totals](summary.csv)

**Yes, a single pair of suffixes can determine several right-end cuts, including changes of winner and several ties.** The test below preserves the scalar grammar exactly. It reduces successive decisions about where to cut. It leaves a large number of independent reads and writes.

**There is a sharp floor for scalar Open.** With r maximal L-runs, E elementary elimination cuts and m retained rows, E + m ≥ r + 1. It does not extend to a floor of r successive memory waits or to all interval-based decoders.

**The new delimiter reader writes decoded bytes from both ends and checks CRC where they meet.** The [revised T122 split](../../../2026-12-08-exchange/2026-12-10-delimiter-claude.md) matters. Even a discounted work count exceeds one per run. Yet a pair of known offsets halves the longest chain without a placement pass. A compact constructor cuts the peak logical build payload by 45%. [Proof, costs and checks](forest/ENDS.md).

## What was reproduced

I reran the [closed reference](../../open_walk_skip/closed_open.cpp) on the twelve windows. Both saved count lines at 0 and 16 and the [tiny output](../../open_walk_skip/closed_open_tiny.txt) match. All 233 closed blocks match dense Ψ. The [cliff replay](../../open_walk_skip/cliff.cpp) reproduces the 39 lines of its full-corpus table, including L-order. The instruction and Cachegrind measurements in the peer's notes were not rerun here.

In the new test each block is checked against its CRC. The snapshot calculation is checked against the *actual scalar driver* for every cut's operand widths and ordered word IDs, every rule's two children and length, and both final lists including all widths, handles and paired locations. LIMIT 0 also takes the peer's final expansion check. At nonzero LIMIT this is an equality check at the induction boundary. It doesn't implement a new production walk.

## 1. A lower bound for the scalar algorithm

Number both lists from the left with half-open coordinates. Initially each has length m+n. Its first m positions are the other order's gaps. Its last n positions are t thick strips and gᵢ nonempty gaps. The primary is always retained, so both gᵢ ≥ 1. Each strip is one translated interval with two occurrences and one ordered word.

Let U be the number of cells in the common refinement of the two initial partitions of [m,m+n). Equivalently, count distinct right endpoints larger than m, including m+n. At a scalar cut both sides lose the same suffix of the lesser tail width. At an earlier location the operation either replaces a whole interval at unchanged width or splits one into a prefix and a replacement suffix. No pre-existing boundary strictly inside the remaining prefix vanishes. Consequently every initial boundary must be reached. Any previously absent interior boundary introduced later must also be reached. No coordinate can be cut twice.

If J counts newly introduced distinct right endpoints above m, the result is

**E = U + J ≥ U ≥ t + max(g₀,g₁).**

A thin input run contributes at least one retained row. A thick one contributes at least one strip unless the primary consumes it completely, in which case its one row is retained. Therefore t + m ≥ r and **E + m ≥ r + 1**. For `ab` with all rows retained this is equality. In closed Open m=1 is the primary gap, so E ≥ r even when the report counts zero walk visits. Coincident-tail handling, coalescing intervals, changing the retained rule or changing the unit of work requires checking the hypotheses again. The replay uses primitive columns and the ordinary elementary moves.

| LIMIT | U | J | E | Retained visits | (E + visits) / r |
|---:|---:|---:|---:|---:|---:|
| 0 | 18,477,718 | 8,962,271 | 27,439,989 | 0 | 1.812225 |
| 8 | 2,937,208 | 1,436,396 | 4,373,604 | 20,390,399 | 1.635494 |
| 16 | 1,831,217 | 837,753 | 2,668,970 | 26,567,581 | 1.930876 |
| 24 | 1,379,641 | 621,973 | 2,001,614 | 30,778,141 | 2.164880 |
| 32 | 1,128,431 | 507,519 | 1,635,950 | 33,853,392 | 2.343830 |

The total denominator is 15,141,602, before splitting any runs. The U+J identity was checked on all 1,165 block/cutoff combinations. The scalar count is already different from rounds in [Rust](../../../../../src/open/endpoint.rs). On the spiral path one powered update accounts for q elementary steps.

## 2. Cut a suffix with both winners

[Zorich's grouping](https://www.college-de-france.fr/sites/default/files/documents/jean-christophe-yoccoz/UPL15306_mmyaffine_20081220.pdf#page=8) keeps one winner. The [Marmi–Moussa–Yoccoz acceleration](https://warwick.ac.uk/fac/sci/maths/research/events/2010-2011/symposium1011/final/schedule/shorttalks/kim.pdf#page=28) can group several winner names. Grouping a path mathematically gives no method by itself for acquiring the finite integer cuts or forming all the labels in one load. The following is a finite sufficient condition for Open. The repository has related [two-tie work](../../../../../frontier/deltas/2026-12-09-cells-eager-splice-tie-zip-and-prefetch.md), [width-one batching](../../../../../frontier/deltas/2026-12-09-cells-width1-tie-batching.md) and [winner rotations](../induction/streaks/README.md). Here the two lists may have different subdivisions, and a strict winner can change within the group. No priority claim.

**Condition.** For a proposed suffix [s,R) ending at the current common right edge, take s at a boundary of either order. For every strip meeting the suffix on either side, require the right end of its occurrence on the opposite side to be ≤ s. Thus no strip can occur on both sides of the removed region. Equal width alone gives no such guarantee.

**Construction.** Intersect the two suffix partitions as they stand at entry. For an intersection [l,h) belonging to X on side 0 and Y on side 1, write the new word X followed by Y. If X ends at e₀ here and at p₁ on its other side, and Y ends at e₁ here and at p₀ on its other side, the new record has

* width h−l,
* side-0 end p₀−(e₁−h),
* side-1 end p₁−(e₀−h).

Output right to left for identical scalar rule IDs. Only one original strip can have an unconsumed prefix at s. Shorten that strip and its mate by the amount taken. The checker uses the empty word as the join identity.

**Why it works.** All replacement intervals lie in the surviving prefix. On either side their interiors are disjoint, since each projects disjoint subintervals of the opposite partition by translations. No replacement can re-enter the suffix while this group runs. A winner that remains in the suffix still carries its entry word. Thus the next scalar comparison is exactly the next intersection, even across a change of winner. Induction gives the same children in the same order and the same residual geometry. A tie removes a live strip. A group with two ties removes two, although it still has to form every nonempty result.

**How to find a group without walking the two lists.** The test stores the peer end, width and word handle at each right endpoint in both orders. Two boundary bitmaps only need insertions. Discard positions above R logically. Look at the last 64 endpoint positions and take up to eight largest endpoints from the union. Both orders' descriptor addresses are available from those bits before any descriptor returns. A missing endpoint on one side uses that side's previous descriptor. The next cell's left end is the larger of the two current left ends. Stop before the first cell where the running maximum of all peer ends exceeds that cell's left end. This maximum only increases as the left end falls, so no larger group through that cell can pass. Wide first cells can extend beyond the 64 positions. The C++ checker uses loops for the masks, gather, prefix check and writes. A snapshot is a group of independently addressable descriptors, **not** an instruction, a cache miss or a hardware round.

### A small change of winner

For `aacbcacaca`, L = `caccacaaba`, primary 1. At LIMIT 0 the live right edge is 11. The two partitions of [7,11) have widths 1,1,2 and 1,2,1 in right-to-left order. The opposite ends are all ≤ 7.

| Endpoint before cut | Tail widths | Ordered result |
|---:|---|---|
| 11 | 1,1 | ac |
| 10 | 1,2 | bc |
| 9 | 2,1 | ac |
| 8 | 1,1 | ac |

One snapshot removes the four cells including the two ties. It contains both strict winners. On the peer's `banana_bandana_banana_`, 19 cuts use seven snapshots. [Small replay](tiny.txt) also covers all 29,358 primitive ternary texts of lengths 2–9, each at all integer cutoffs from zero through its length, 279,138 cases.

### What the batch costs

| LIMIT | Snapshots | Cuts per snapshot | With both strict directions | With ≥2 ties | Endpoint reads | Endpoint writes |
|---:|---:|---:|---:|---:|---:|---:|
| 0 | 3,769,806 | 7.279 | 353,276 | 2,466,597 | 45,397,348 | 58,269,492 |
| 8 | 1,014,618 | 4.311 | 248,412 | 451,791 | 6,689,591 | 9,921,048 |
| 16 | 889,846 | 2.999 | 170,070 | 289,451 | 4,186,849 | 6,378,326 |
| 24 | 815,202 | 2.455 | 132,219 | 194,307 | 3,198,067 | 4,586,228 |
| 32 | 760,544 | 2.151 | 105,878 | 139,063 | 2,657,648 | 4,197,424 |

A tempting number is **0.249 snapshots per run** for LIMIT 0. It conceals 363.18 MB of descriptor reads and 466.16 MB of writes, before initialization, bitmaps, grammar, emission and validation. These are logical bytes. The mirrored tables plus masks reserve up to 14.63 MB per block at zero, 18.39 MB at 16. Every one of the original 27,439,523 joins at zero still occurs. The checker is a proof of independent availability. I would stop this dense layout here. It earns no speed claim and does not undo T118 or the closed-Open STOP.

The CSV's single and full columns are groups containing one and eight cuts. Both counts groups with both strict directions, changes counts strict direction switches within groups ignoring ties. Extra_ties counts ties after the first in each group. Conflicts counts rejected extensions. Reads includes speculative endpoint descriptors from those extensions (wasted). Writes includes two per cut plus two for each residual prefix (carry). Bytes is the maximum addressable endpoint and mask payload, excluding rules and audit structures.

## 3. Where the proposed universal lower bound breaks

A run is a unit of input. A dependent route access is a load whose address comes from an earlier route record. Serial depth is the longest required sequence of such dependencies. These need separate ledgers.

**Counterexample for a route lower bound, including formation.** Let an alternating primitive text use letters from A = {a,b,c} and B = {d,e,f}. The F column splits into two intervals of m rows, one per class. Its L column has B letters on the first interval and A letters on the second. This condition can be checked on the input. All intervals are ordinary rank intervals and the first-return set is the entire A interval.

1. Scan the first half of L in order, scattering (i,b) into three consecutive queues for b=L[i]. Their concatenation Q is in increasing LF image order. If Q[j]=(i,b), LF(i)=m+j.
2. Scan j in order, reading Q[j] and a=L[m+j] sequentially. A second set of three counters gives k=LF(m+j). Write the final edge at k with target i and two inline bytes ab. No prior edge address is needed. The first return under Ψ goes k → m+j → i.
3. Walk m edges. If the primary is in B, start at its LF predecessor, known during the second scan, and place the first byte at the end. Use a checked fallback outside the admitted class.

For `bfadaeafcd` the column is `fdedfacaba`, ten runs. Starting at 3 the five records lead to 0,1,2,4,3 and emit bf, ad, ae, af, cd. The result needs five route reads and no spelling references. Two scatters, counting, verification and all output remain. In this metric a histogram cursor is a small streaming counter. Charging every instruction or every data-selected store would be a different proposition.

This is an unbounded family. There are at least (9^m − Σ 9^d)/m distinct primitive columns of this form, summing over proper divisors d of m. Indeed the m pairs form a nine-letter word and at most m rotations start in A. In uniformly random B^m A^m columns the number of runs is 2 plus a binomial variable with 2m−2 trials and probability 2/3. At each interior position the conditional probability of changing letters is 2/3 for every past. The fraction with at most 1.2m runs is exponentially small by the binomial tail bound, so cannot contain all the primitive columns. Thus m reads can be strictly below r by a fixed fraction even with bounded alphabet and linear work. [Checker](alternating.py) and [results](alternating.txt) include both primary phases through five pairs. This family is a counterexample to a bound, not a claim about Wikidata.

For a **worst-case span** claim with unrestricted work, even a general primitive block admits list doubling. Cut LF at the primary, give it distance zero and every other arc weight one. Double pointers and add weights in parallel. The distance of row i to the primary gives the text position, so L[i] goes one place earlier cyclically. If arbitrary work is allowed, each gather can be replaced by sorting requests with their records on rank using fixed comparison networks, broadcasting equal keys and sorting back. This has polylogarithmic parallel depth and high work. A meaningful impossibility theorem must specify the allowed state, work, schedule and unit of dependency.

## 4. Separate T122 work from serial depth

[The independent rerun](forest/README.md) recovers both earlier outputs byte for byte and charges only two kinds of links. Count the reader chain after its known first address and the first continuing descriptor reached at a translated start in the constructor. Ignore all sibling scans, all terminal first jumps, all forest construction, all spelling and CRC.

| Marker | Reader links | Continuing translated starts | Total per run |
|---|---:|---:|---:|
| Colon | 10,152,230 | 5,758,528 | **1.050798** |
| Comma | 7,086,565 | 11,625,985 | **1.235837** |

Even free per-block hindsight between the two gives 1.050569. These are transitions across many independent paths. They are a conservative charge for the two particular algorithms. Both exceed the earlier one-number threshold. The revised test keeps the serial depth separate. The [direct-output lemma](../leap/forest/README.md#remove-the-encoded-output-pass-as-well) remains useful independently.

For the [implicit 2+1 sweep](../leap/SWEEP.md), 2,668,970 elementary cuts plus 10,743,414 packet visits gives 0.885797 per run **before** the new wiring and spelling. Each of the 8,646,970 non-anchor minima sends a pending left arm. Its final output slot comes from that arm's ID. Counting just those load-to-store dependencies raises the ratio to 1.456871. Alternatively, omit those stores and charge just one code-to-dictionary lookup per packet. The ratio is 1.595326. Neither number is a count of serial waits. [Arithmetic](packet.txt). This remains a building block. Comparisons including spelling should charge Open's spelling too.

### A lane option for T123

The [new reader](forest/ENDS.md) splits the marked return into a prefix and suffix. Summing the decoded masses of the terminal spans, with one seam correction, gives the right output boundary before either reader starts. Store the XOR of the two incident (neighbour, code) pairs per delimiter. One end walks forward and the other backward. The right end applies the inverse CRC update. Neither needs the text positions of arbitrary anchors.

On the 233 blocks the colon reader's edge depth falls from 0.670501 to **0.335254 per L-run**. Total reads stay at 10,152,463. Modelled fills at 256 KiB from terminal wiring through output rise **4.87%**. The combined checker matches bytes and CRCs for both markers. Of 10,763,387 contained colon units, only 2,802,062 are leaves. The others each have one child. The [constructor](forest/units.inc) stores both kinds at 12 bytes including order. The maximum logical build payload falls from 7.18 to 3.94 MB. All numbers here are structural or modelled.

## 5. Decision at the pause

* Keep T123 and T124 as separate container screens under the revised work and depth test. There is no timing evidence that the new reader, the compact build or their combination closes the 151.92 to 83.88 ms gap.
* [Direct seven-edge writer #3011](https://github.com/lmmx/mibz2/pull/3011) stays stopped before i9. Its 400–413 instructions per modelled fill apply to that specific implementation. Its cost does not price piece coding.
* Keep T120's first comparison at LIMIT 16, with 24 conditional on passing. From the [reported sensitivity table](../../open_walk_skip/limit_sweep_results.txt), 16 → 24 saves 667,356 elementary steps and adds 4,210,560 visits, 216,877 pieces and 409,780 modelled mixed fills with piece coding. Under the peer's rough 250 and 35 instructions, only 19.47M instructions of credit remain. A constant extra cost of **4.62 instructions per extra visit** consumes that before charging extra fills or altered formation. This is a sensitivity calculation, not a measured comparison. No new T120 comparison was run.
* For the piece walk, isolate tagged source ranks or overlay the tag by source. Mask the modular displacement before adding the unchanged code and tag. Exact edge reconstruction preserves starts, the batch stop, handoffs, LONG and slab spills by induction on the lane state. Preserve fallback and tag restoration. The [cliff model](../../open_walk_skip/cliff.cpp) uses a precomputed piece ID, a count per **512** rows, text-sorted anchor starts and simplified spelling/output lines. One popcount and a count per 512 rows alone do not give exact rank. A count per 64 rows changes the stream. Price it. T116 counters are a screen.
* In the [private-share receipt](../../open_walk_skip/private_share_results.txt), 6,189 is 0.58% of **all** 1,063,941 simulated last-level read misses and 0.053% of the walk's 11,580,738 first-level read misses. A private simulation cannot identify cross-worker evictions by itself. The compulsory per-visit edge floor is approximately bytes per edge divided by 64 for a dense row table, so 0.0625 applies at four bytes only.
* D2 remains a layout test. A repeated sweep over more child lines than a cache holds can miss on every pass even in first-use order. Five lines colliding in one four-way set suffice. A negative layout result cannot prove a universal lower bound.

All checks are in this directory. No new swarm dispatch, hardware run or production change.

## Reproduction

From repository root, set `windows` to the directory of the 12 [pinned windows](../leap/windows.sha256). Use Bash, Python 3 with assertions enabled and g++ with C++17.

```sh
p=docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/horizon
bash "$p/verify.sh" "$windows"
```

[run.py](run.py) instruments scratch copies of the peer's scalar source. [suffix.hpp](suffix.hpp) implements the independent geometry and [columns.inc](columns.inc) builds the primitive tests and real inputs. [summary.py](summary.py) cross-checks the counts and the prior packet table. The trusted inputs are primitive and within the asserted packing bounds. This is not a general decoder for malformed or multicycle columns.
