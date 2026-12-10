# Constructor dependencies of bounded paired returns

[measure.py](measure.py) instruments [weave.cpp](../../pair_transport/followup/weave.cpp) in a temporary directory using [hooks.inc](hooks.inc). It keeps the original byte and period oracle, verifies the source and six SHA-256 input hashes and matches every original CSV field for each of the 24 runs. From the repository root, set `columns` as in [CHECKS](../../CHECKS.md#reproduce-from-a-checkout).

```sh
p=docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/rounds/build
python3 -B "$p/measure.py" "$columns" > "$work/paths.csv"
diff -u "$p/paths.csv" "$work/paths.csv"
```

Results use g++ 14.2, libstdc++, C++17 and -O3. Comparator counts can vary with the standard library. [paths.csv](paths.csv) is per block. Totals below sum work and scheduled ticks across six blocks. Maxima are the largest single instance. These are executed logical operations. A schedule tick means each live lane can process one hop. There is no miss penalty, issue window or timing measurement here.

| Construction work | Depth 1 | Depth 2 | Depth 3 | Depth 7 |
|---|---:|---:|---:|---:|
| Jump extensions in all refinements | 0 | 356,921 | 814,614 | 3,178,006 |
| Final jump patches | 0 | 356,921 | 457,693 | 663,443 |
| Parity root searches | 844,043 | 999,824 | 1,111,851 | 1,454,978 |
| Extra parent hops beyond search roots | 369,456 | 433,525 | 496,581 | 659,030 |
| Maximum parent hops per search | 5 | 5 | 5 | 6 |
| Serial endpoint iterations | 258,634 | 261,281 | 263,450 | 252,013 |
| Map insertions and erasures | 1,612,084 | 1,695,686 | 1,751,224 | 1,743,094 |
| Map key comparisons | 35,051,356 | 36,705,292 | 37,749,978 | 36,947,763 |
| Route search comparisons | 1,856,719 | 1,345,248 | 1,046,801 | 687,353 |
| Singleton ticks at width 4 | 127,219 | 103,656 | 94,549 | 89,393 |
| Singleton ticks at width 8 | 63,612 | 51,861 | 47,306 | 44,756 |
| Singleton ticks at width 16 | 31,819 | 25,970 | 23,761 | 22,475 |
| Maximum singleton probes per job | 49 | 101 | 193 | 212 |
| Maximum mate edges on a colouring descent | 1,840 | 1,355 | 908 | 240 |
| Wiring reads after the first of each record | 197,069 | 126,410 | 80,250 | 48,048 |

## Where each dependency comes from

* **Refinement.** `overlay` scans image order and advances a monotone domain cursor, gathering the source by ID. `refine` counts children, prefixes, scatters and constructs jump annotations. An extension follows `jump[v].last` into `first`. The prior level has to exist. There is no per-annotation walk down the original chain. `jump_sites` counts only terminal patches. Their read path is last site → singleton ID → old outgoing link. The patches are buffered before installing any. A ledger that charges one extension per level must distinguish these from final patches. Charging all extensions on top of refinement depends on how the refinement operation is defined.
* **Phases.** The wide policy filters and stable-sorts arcs by width. The joined stream supplies two initial indices per constraint. In the flatten pass every site supplies one. `join_nodes + final_nodes` counts calls to `root` including recursion and the last self-parent. Subtract the queries to count extra parent hops. These follow actual rank unions and path compression. Queries can share parents and change later paths. Neither a single serialized chain of every hop nor an unqualified division by lane count describes this pass.
* **Partial elimination.** After sorting bands and setting up maps, each iteration looks up both endpoint pieces by the same z. Their widths determine the decrement for the next iteration and the edits to the two maps. Two lookups may start together. Even with constant-cost lookups the written recurrence has one frontier, hence `pair_steps` successive updates. This is a count of logical updates in this algorithm. It gives no lower bound on misses or on a different elimination order. `map_cmps` counts comparator calls for the entire map lifetime and `at_cmps` the subset in the two endpoint lookups. Tree descent, mutation and allocation add work, and repeated comparisons can hit the same node.
* **Routes and singleton absorption.** Two binary searches per report choose entrance and exit ranges. `route_cmps` counts decisions in these searches. Reports can be processed independently. `route_reads` counts non-primary-terminal finishes that index the resulting table, including zero-probe jobs. A singleton probe provides the next link address. Replaying jobs in original order on the earliest available lane exactly reproduces the reference's dynamic 16-lane count per block. Ties give the same multiset of lane finish times. The result also gives 4 and 8 lanes with no length-based ordering. A tick excludes launch, routing, literal copies, queue traffic and output.
* **Bounded wiring.** Greedy matching tests `mate[j]` after reading `j=edge[i].next` when its earlier predicates allow it. Colouring follows the reference stack. `colour_tree_mates` counts discovery edges through a mate distinct from the arithmetic partner `x^1`. `colour_max_mates` counts only those edges along the deepest such descent. The stack also visits the arithmetic partners. Each selected start is known to the subsequent scan. Wiring then follows one to four Step successors while testing selection at each destination. `wire_steps - records` counts the extra successor reads. Distinct records can be wired independently after colouring.

Consequently, adding just the singleton queue ticks to the outer reader omits both short gathers and a long endpoint recurrence. Adding every row of this table would mix depths, work and schedules, and count some operations twice.
