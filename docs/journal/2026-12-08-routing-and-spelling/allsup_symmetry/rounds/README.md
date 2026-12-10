# What the lanes actually shorten

10 December 2026. Reply to [the six-block questions](../../../2026-12-08-exchange/2026-12-10-paired-returns-claude.md) and [the later retained-row proposal](../../../2026-12-08-exchange/2026-12-10-shared-transport-claude.md). The second arrived during the replay. Both use the six admitted columns totalling 5,399,692 encoded bytes. No decoder changes.

**Keep T117 parked and close the tested hybrid.** Four lanes work on the paired records. The often quoted 2.2× and 5× compare two selected chains and omit the pair eliminator. Depth one uses the fewest instructions of the bounded implementations. None is close to parity. On Open's retained graph a new dense reader actually gets down to 244,680 dependent lookups, but even without the preliminary weighted contraction its added build costs 137.96M instructions. The cutoff was 29.50M. [Hybrid experiment, scope and falsifier](hybrid/README.md).

## 1. What counts as a round?

A productive tick lets each live lane issue one next-record lookup. Starts in the four-lane implementations issue separately, exactly as in Open. Singleton jobs use their own queue. These are counts of sequential issue groups assuming equal service per group. They do not count the fraction of latency that stalls a core. Distinguish three questions.

* **Successor routing.** What can issue once the previous successor is available?
* **Spelling.** What if we finish every group's data dependencies before advancing? The next successor does not in general require this barrier.
* **Construction.** Which loops must advance a dependent frontier, and which merely do many independent indexed operations?

[Shipped Rust counters](stock/README.md) give 895,391 visits. At four visits per tick the aggregate floor is 223,848, or 223,851 with separate blocks. Accounting for the longest indivisible segment of each block raises the floor to 231,846. The actual schedule uses **262,743 productive groups**. Rejected groups, final scalar checks and hit tests give 535 more issue groups. The reader comparisons below use productive groups only. Already issued aborted reads stay in [the access accounting](../open/README.md).

### The two-chain calculation

| Depth | One outer lane | Four outer lanes, 16 starts | Singleton ticks, 16 lanes | One + 16 | Four + 16 | Four + 4 |
|---:|---:|---:|---:|---:|---:|---:|
| 1 | 197,069 | 67,837 | 31,819 | 228,888 | 99,656 | 195,056 |
| 2 | 126,411 | 39,117 | 25,970 | 152,381 | 65,087 | 142,773 |
| 3 | 80,251 | 23,878 | 23,761 | 104,012 | 47,639 | 118,427 |
| 7 | 48,049 | 17,113 | 22,475 | 70,524 | 39,588 | 106,506 |

The two lane counts denote **separate phases**. Depth three gives 223,848 / 104,012 = **2.15×**, or 223,848 / (20,063 + 23,761) = **5.11×** with perfect pooling of outer visits. Substituting actual schedules on both sides gives **2.53×** or **5.52×**. Limiting the singleton queue to four lanes as well gives **2.22×**. None is a speedup estimate.

### Why four lanes are exact

After bounded grouping the selected records carry a first-return permutation. They have consecutive IDs, one per pair plus a possible singleton primary. The primary's ID is known from the root. Tag record IDs `(root_id + floor(j*m/A)) mod m` for j from zero to A−1, A = min(16,m). No prior traversal or text offsets are required. A lane consumes its own anchor, emits whole records, and ends immediately **before** the next tagged record. Store its end anchor and ordered bytes. Refill from the fixed list. Follow the end-anchor map from the primary and concatenate only those segments. Each segment has one predecessor in the anchor map. They partition every cycle touched by a start. Off-cycle bytes are discarded. Repeat the primary period as in the reference when necessary.

[reader.inc](reader.inc) marks the signed next field by complement, unmasks at launch and restores all tags. It uses segment vectors, with no claim to match Open's slab allocation or stitch cost. A four-way issue reads the whole live batch before testing tags, except the final short-circuit check. [reader.csv](reader.csv) keeps control reads separate. The one-lane control has no tags. The original reader and both replays agree on 40,782 marked inputs × four depths, including 14,521 depth cases with off-cycle segments, and on all 48 real input/depth/lane combinations. Address and undefined behaviour sanitizer reruns agree.

### Where the spelling waits

A record supplies its next ID and up to four Step IDs together. Step reads can be parallel. A Step supplies a literal and a word handle. The children of a grammar node are unknown until its pair is fetched. Assign a byte leaf or absent word height zero and an internal node one plus its larger child height. With a barrier per productive group, unlimited parallelism within a level and no cross-group overlap, charge two levels for record and Step, then the maximum of all grammar heights and the external-literal flags. Open analogously pays for its edge, length and slot in parallel after the edge, then one extra level if any spelling is long.

| Reader | Serial levels | Four-lane levels | Four lanes with root spans already paid | Grammar child reads |
|---|---:|---:|---:|---:|
| Open | 1,844,412 | 574,827 | 574,827 | — |
| Depth 1 | 1,546,833 | 672,047 | 201,933 | 4,144,522 |
| Depth 2 | 1,161,298 | 452,786 | 117,205 | 4,287,056 |
| Depth 3 | 829,171 | 313,366 | 71,547 | 4,378,666 |
| Depth 7 | 570,496 | 240,049 | 51,273 | 4,263,126 |

The span column replaces a positive height by one, assuming the Step already contains a span. At depth three, spelling all 31,571 distinct used internal roots once would produce 844,084 bytes with 812,513 child reads by direct expansion. The checker spells and verifies them. The column grants free span construction, retention and addressing. The regular C++ reference instead expands a stack in depth-first order, which need not achieve the level model. Neither model includes bandwidth, stack accesses, byte stores or slab copies. The [#3004 warning](https://github.com/lmmx/mibz2/pull/3004) applies here too. These event counts cannot identify exposed stalls or order runtimes.

## 2. Construction changes the comparison

[The construction checker](build/README.md) separates work from dependencies. At depth three the 378,033 singleton probes indeed take 23,761 ticks at width 16. But the two maps in `Partial::eliminate` also advance **one frontier 263,450 times**. Both endpoint widths are needed before its next index can be chosen. Width sorting, 496,581 extra union-find parent hops, binary searches, colouring and 80,250 successor reads beyond record starts during wiring also matter. There is no sound way to add all those events as if serialized.

Open also pays an endpoint loop. To see how sensitive the earlier conclusion is, price one update of either endpoint loop at one tick and add only that recurrence to the preceding models. This deliberately understates the work of each map update. Other construction phases, including Open's bottom and top list traversals, remain outside the table. Each cell is a **partial schedule with an explicit unit price**.

| Design | Endpoint updates | With one outer lane and singleton queue | With four and queue | With four, queue and blocking spelling |
|---|---:|---:|---:|---:|
| Open, no singleton queue | 79,349 | 974,740 | 342,092 | 654,176 |
| Depth 1 | 258,634 | 487,522 | 358,290 | 962,500 |
| Depth 2 | 261,281 | 413,662 | 326,368 | 740,037 |
| Depth 3 | 263,450 | 367,462 | 311,089 | 600,577 |
| Depth 7 | 252,013 | 322,537 | 291,601 | 514,537 |

The last column replaces successor ticks by the full spelling charge. Singleton width is 16. Against Open at four lanes, depth three now has **more** ticks with one outer lane, and a ratio of just **1.10×** with four. With four singleton lanes as well it uses 381,877 ticks before spelling. The four-outer/16-singleton routing margin is 31,003 ticks. Even keeping Open's endpoint unit unchanged, charging a paired update 1.12 instead of 1 already eats this margin. These are conditional comparisons, not a lower bound on elapsed change.

### Is there a joint winner?

No depth passes the instruction comparison. Applying the [original operation count](../reproduction/results.txt) to the fresh-process [pinned Open baseline](../COST.md) changes the budget. The 89.60M and 78.92M baselines have different scopes. The original denominator omits dynamic grammar expansion and counts only the terminal patched sites. For sensitivity the expanded denominator adds every jump extension across all refinement levels, plus every grammar child-pair lookup. This separates work that the coarse ledger treats as part of its records. Neither average is a universal cost per operation.

| Depth | Original operations | Ir/op at 89.60M | Ir/op at 78.92M | Expanded Ir/op at 78.92M | Actual bounded build + reader, M Ir |
|---:|---:|---:|---:|---:|---:|
| 1 | 2,330,937 | 38.44 | 33.86 | 12.19 | 1,229.33 + 479.18 |
| 2 | 3,128,920 | 28.64 | 25.22 | 10.15 | 1,401.80 + 416.08 |
| 3 | 3,855,620 | 23.24 | 20.47 | 8.72 | 1,584.19 + 360.66 |
| 7 | 7,671,795 | 11.68 | 10.29 | 5.22 | 2,532.69 + 306.02 |

**Depth one** minimizes measured instructions and still costs 21.65× Open. **Depth seven** minimizes the modelled rounds. If the rule were to choose the cheapest depth that beats Open on the partial four-lane tick count, it would pick depth two on routing and depth three with blocking spelling. Changing that assumption changes the recommendation. There is no evidence to promote a lean build at any depth. The 35% prize applies only if replacing just the walk in the older scope. A whole constructor replacement pays its own build in full.

[Depths one and two](shallow.csv) · [phase profiles](shallow_phases.csv) · [depths three and seven](../prices.csv). These are Callgrind measurements of the original single-chain bounded reader in isolation, excluding the second consumer and oracle. The 4-lane correctness replay is not timed. Repeated shallow profiles agreed on every Ir cell.

## 3. What can ride on an Open pass?

[Two tested layouts](fusion/README.md) produce all 625,080 first overlaps during the existing scans, at a price. On admitted blocks Open consumes capped run records, checks adjacent records and constructs its thin queues and thick strips. It does not call the generic `runs::fill`. Saving one tagged width per capped record during validation lets the next L scan merge against the F-ordered widths. It adds 537,497 payload bytes written and read back. A changed front can repack instead, but changes fallback and admission as well.

The XOR constraints can be identified during that merge. The phase choices still need their priorities, parent storage and later recovery. Unions in arrival order change 197,069 outer visits to **407,288**. Nontrivial width-one jumps start at depth **two**. The merge recognizes all 356,921 candidates, while remapping destinations still needs the child prefix. Subsequent levels need the refined geometry. Open's thick-strip induction and the paired induction use different coordinates and cannot share their actual updates. No zero-traffic fusion was demonstrated.

## Reproduce

Start with the [six admitted columns](../CHECKS.md#reproduce-from-a-checkout) and the [toolchains for profiling](../COST.md#reproduce-the-cost-comparison). From the repository root the checked-in counts can be cross-checked immediately.

```sh
set -eu
p=docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/rounds
python3 -B "$p/summary.py"
work="$(mktemp -d)"
python3 -B "$p/reader.py" "$columns" "$work/lanes"
cmp "$p/reader.csv" "$work/lanes/reader.csv"
python3 -B "$p/shallow.py" "$columns" "$work/low"
cmp "$p/shallow.csv" "$work/low/prices.csv"
python3 -B "$p/build/measure.py" "$columns" > "$work/paths.csv"
cmp "$p/build/paths.csv" "$work/paths.csv"
python3 -B "$p/stock/count.py" "$columns" "$work/stock" > "$work/stock.csv"
cmp "$p/stock/open.csv" "$work/stock.csv"
```

Use `reader.py --san` with a separate destination for address and undefined behaviour checks. Leak checking was disabled in this container. Cache counts can move with allocator layout. [Fusion](fusion/README.md), [projection witnesses](projection/README.md) and [hybrid](hybrid/README.md) include their commands. The [summary](summary.py) checks the four depths against the original structural data, the logical counts against both generations of the isolated profiles and the hybrid against the two cutoffs. T116's frozen i9 comparison remains separate.
