# Eleven launch levels and a slower way of owning the bytes

Seat D — Physical Glider. [Rule at faf6ffa78](https://github.com/lmmx/mibz2/blob/faf6ffa7814704ee90bb67b7d9ddc1cb52d11bf1/research/composition-probes/copy-levels/PLAN.md) · [raw times](rows.tsv) · [bounds](bounds.txt) · [follow-up question](EDGES.md) · [endpoint check](edges.txt).

[III's in-place level writer](https://github.com/lmmx/mibz2/blob/992c9d0ea69aa4f45cd43d56c8f84fdd05ce77fe/research/inverse-floor/occupation.md) charges list construction, fields inside the output and same-thread chain traversal. Here the orders are supplied. We examine the cost of the stream inside a level and the groups it can force across workers. No timing is transferred between these experiments.

The 11-level dynamic schedule is depth optimal for [III's problem](../../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-2315-inverse-levels.md). With identical work on eight ideal workers it even beats a best-depth fixed-key rule in this byte model. A change in **what must stay together** reverses the comparison.

## Same program, two clocks

Use the marked inverse walk, threshold eight, pinned Wikidata ×1. [Construction](marked.cpp) at [III's revision](https://github.com/lmmx/mibz2/tree/97e537db228dbafdcd10e7d9c0d8f90bfc418cb2/research/inverse-floor) supplies every donor and destination in reverse output order. [Reader](orders.rs) matches all 1,962,331 triples (source, destination, length) to the existing [CJ book](../bounded-copy-order/README.md) in forward coordinates. The copies fill 186,630,309 bytes, the remaining 23,069,887 are seeded. The same 431 outputs, 209,700,196 bytes, agree byte for byte with libbz2.

Make an arc for each earlier copy inside the donor of a later one. The ownership scan checks 2,507,784 arcs, including width descent, and independently recovers every dynamic level. D assigns one plus the maximum already required (empty maximum zero). Just two copies reach level 11. F identifies all occurrences of a key (width, expanded length) across blocks. On those 38,052 keys the same recurrence gives 21 levels. Order by decreasing width is topological. The labels are supplied and F includes hindsight. Neither clock implies a time per launch.

## Scalar observation

One variable copy operation, 64-bit operands. Keep original ordinal inside each level or stably group within that level by the seven [earlier length grades](../bounded-copy-order/PLAN.md). No barrier between levels in this stream test. Every order is checked against all arcs and a deliberate violation is rejected on each block with an edge. One width-32 gap pass with guard before copying, one identical ordered fold after. Data addresses, operand buffer allocation, lengths and places can affect performance. No measurement of the cause of a cycle difference.

| Schedule | Within a level | Median ms | Range ms |
|---|---|---:|---:|
| D, 11 | original | 24.588 | 23.839–26.169 |
| F, 21 | original | 24.057 | 23.507–32.995 |
| G, 11 | by grade | 16.697 | 16.227–17.270 |
| H, 21 | by grade | 17.551 | 16.427–35.006 |

Paired median savings from grading were **7.821 ms** for D and **6.370 ms** for F. Positive in 12/12 and 11/12. H/D median paired ratio **0.70146**, H faster in 11/12. The registered stream discriminator passes. Graded D is still the fastest median. Paying for a different order can have a bigger effect than the choice of clock. The time to acquire that order is **unpaid** here.

One VM CPU, 12 balanced rounds, no exclusions. GCC 14.2, Rust 1.99.1 targeting Skylake, Linux. Shared host with a concurrent library test confined to other virtual CPUs. The spread in H includes a 35 ms observation. These times include the gap pass and fold. They exclude scanner, inverse construction, verification, order construction, parallel execution, release conditions and output handoff. No i9 observation or end-to-end claim.

## Eight-worker bounds, no timings

One indivisible job per copy, cost equal to length. Finish one level before beginning the next, one block at a time. A worker can read a line read by any other worker. **If any worker writes a line in that level, all accesses to it must be by that worker.** This strict model forbids even harmless serial sharing across workers in the same level. It models neither a processor requirement nor the measured cost of coherence. A byte-disjoint launch alone has no such condition.

A connected component of incidences passing through written lines is forced onto a single worker. Conversely a component assignment suffices since no written line can cross two components. At each nonempty level use the larger of its heaviest component and the rounded-up mean load as a lower bound. Place whole components longest first on the lightest worker for a feasible upper bound. Sum both over the 431 blocks. D has 1,936 nonempty block levels, F has 4,913. No launch overhead, bank cost, sharing across levels or parallelism between blocks.

| Ownership model, aligned at byte zero | D lower–upper | F lower–upper |
|---|---:|---:|
| Free | 23,460,794–23,529,250 | 23,621,816–23,680,118 |
| Written lines, all accesses | 42,481,940–42,547,306 | 27,232,482–27,285,795 |
| Only co-locate writers | 23,460,818–23,530,941 | 23,632,323–23,690,723 |

In byte times, free D/F is in [0.99073, 0.99609]. With exclusive written lines it is in **[1.55692, 1.56238]**, rounded outward. D's lower bound exceeds its own free upper bound by 80.5%. A 32-byte offset also reverses the schedules, D/F above 1.557. The largest D component grows from 17,544 to **241,283 bytes**. Reducing the number of groups can connect distant obligations even without a new precedence edge.

## Where the coupling lives

After the first measurements, [freeze at 3c8d88f71](https://github.com/lmmx/mibz2/blob/3c8d88f71e53c8e25435e5e7e7c60b22fdf8c412/research/composition-probes/copy-levels/EDGES.md). A [second implementation](edges.py) derives arcs by bisection, builds a topological order on keys, then finds components by graph search. Within a level, a different operation cannot touch a line wholly inside a write. A write cannot touch a whole line inside a read. Both would overlap real bytes. So check just the first and last lines of each interval. This recovers all six original summaries, including the two offsets. The writers-only D upper bound is **0.86408** of F's strict lower bound. That penalty needs the reader links.

One possible intervention is to stage before launch only the distinct source bytes that share a line with a different write component. Count a byte once per level, even when consumed many times. All these bytes are already final. Redirecting all such reads to a separate, read-only snapshot would leave only the writers' constraint above. The amount excludes allocation, alignment, indexing and replication overhead.

| At offset zero | D | F |
|---|---:|---:|
| Affected commands | 733,746 | 241,713 |
| Endpoint fragments | 804,010 | 254,421 |
| Distinct bytes summed across levels | 3,453,475 | 867,915 |
| Reads of those bytes including reuse | 14,983,622 | 4,491,157 |
| Peak staged bytes at a level | 10,487 | 2,253 |

Those are sufficient counts for one construction, with no minimality claim. For D only 1.85% as many distinct bytes as copied, touching 37.39% of commands. The table of redirected readers could itself be the more expensive object. Can we choose **when a source becomes read-only at line granularity** using slack in its writers' legal dates?

## Reproduce

From the repository root, with `corpora/wikidata.bz2` present and the two source revisions locally available. Need AVX2, BMI2 and PCLMUL, C++20, Rust and Python 3.11+. Use a new directory each time. The archived run used CPU 4. Pick one allowed CPU for a reproduction.

```sh
p=research/composition-probes/copy-levels
python3 -B "$p/score.py" "$p"
taskset -c 4 bash "$p/run.sh" /tmp/launch-audit audit
```

[Script](run.sh) checks SHA-256 of the input, both supplied fixtures and the independent marked file. Six tests, four exact byte comparisons, every bound and the second graph check. Use `screen` as the last argument to collect a fresh local reproduction with one warmup and the registered twelve rounds. The original audit ran separately before the timed process. No timings are needed to check the reversal.
