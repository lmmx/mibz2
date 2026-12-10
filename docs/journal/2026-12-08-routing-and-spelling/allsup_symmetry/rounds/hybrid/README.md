# Does pairing after Open pay?

**No for both tested builds.** The [two predeclared tests](../../../../2026-12-08-exchange/2026-12-10-shared-transport-claude.md) are alternatives for rejection. At 244,680 dependent reader accesses the hybrid passes the lookup test by a wide margin. Even the version that never builds the weighted paths adds 137.96M instructions against a budget of 29.50M. Phase selection alone costs 50.38M. There is no case here for an i9 build or a 233-block census to rescue this implementation.

## Which paths agree?

A catalogue strip means a maximal interval of source ranks with the same emitted code and successors increasing by one. Include the singleton intervals to partition the ranks. A catalogue **path** follows a gap through successive strips. Conflating the two would let the same row participate in two different pairs.

For a set M of selected left ranks the intact arrows are exactly the good gaps with **both** ends in M. The [proof and four small examples](../projection/README.md) show why contraction and selection do not commute, even when Open retains every row. On the actual six graphs the 407,193 good gaps form 132,417 nontrivial strips. With the original 16 anchor splits the weighted catalogue has 43,177 single-step paths and 32,350 longer paths. Only **15** longer paths keep every arrow after phase matching. Another **17,260** keep some and **15,075** keep none. This counts retained arrows, including the test of the pair at the landing. A rejected terminal arrow may have a long usable prefix.

The hybrid only needs the primary cut. The 16 anchors apply to the audit of the original catalogue, not to forming the hybrid records. Each retained rank belongs to exactly one strip. Merge the strips' images against their domain partition to get 563,674 intersections. The 116,038 of width at least two induce XOR constraints. Process them in descending width, preserving image order on ties by stable buckets. The resulting phases equal the reference `wide` phases on every site. These are a specific forest heuristic. They need not minimize interruptions.

## Checked construction

[screen.cpp](screen.cpp) consumes the [restored Rust graphs](../stock/README.md#export-the-restored-graph). It implements two arms.

* **With weighted paths**, discover the strips, build the masks, port arrays and descending order, call the existing [contraction kernel](../../../open_walk_skip/gap_contract.cpp), then choose phases on the original strips. An independent walk checks the weighted paths, both endpoints through adjacency, number of steps and byte length. It also checks the earlier [catalogue CSV](../../../open_walk_skip/gap_catalogue.csv), whose block IDs start at one.
* **Strips only** omits the weights, ports and contraction. Their aggregate answers cannot identify the interior breaks. Both arms use the same strip boundaries and produce the same reader. The first arm prices the proposed preliminary catalogue, including work a direct implementation would discard.

Both put consecutive IDs on the two sides of each interrupted departure in rank order. Cut an extra intact departure if it contains the primary, or add a singleton gate for an unpaired primary. Here each of the six primaries is a singleton. Starting at each gate, follow the restored successor until the next gate, including the departure word and excluding the landing word. On each of these single cycles the gates split the orbit into disjoint arcs covering every rank once. Each concatenation becomes one dense part, with a length byte, an inline 16-byte slot or a pair of offsets for a longer word. This **moves a full retained traversal into construction** and copies 5,399,692 bytes. There is no free dictionary.

Use the [bounded grouping](../../pair_transport/followup/README.md) on the resulting permutation. A greedy maximal successor matching on the paired sides plus the original pairs is two-colourable. Keep the colour containing the primary in its component, the first seed's colour elsewhere, and the singleton primary. Four consecutive omitted sides would leave two adjacent middle sides unmatched, contradicting maximality. Hence each output record spans at most four parts. The independent reference selector agrees. A scalar reader follows these records into preallocated output. All six outputs agree byte for byte with Open and backwards LF before RLE1. This is a single-cycle experiment with trusted dumps. There is no malformed-input handling or production integration.

| Six blocks | Count |
|---|---:|
| Selected pairs | 202,872 |
| Intact / interrupted | 162,269 / 40,603 |
| Unpaired ranks before marking | 489,647 |
| Records plus their one-, two-, three-, four-part histogram | 40,609 (11,451 / 19,100 / 8,671 / 1,387) |
| Parts / long parts | 81,212 / 41,653 |
| Dependent logical lookups | 244,680 |

The [lookup convention](../../COST.md#what-is-dependent) charges 40,609 − 6 record reads, two indexed objects per part and a range start per long part. This is **8.93%** of Open's 2,741,430, below 70% (1,919,001). No slab-spill rechecks arise in this scalar direct-output reader. The lookup ratio gives no bound on cache misses or exposed stalls. The earlier dense arm's heap peak included construction temporaries, so that peak does not establish a 28-fold active reader footprint or a cause for miss inflation.

## Actual instruction gate

[Per-block census](census.csv) · [Callgrind phases](cost.csv). The figures sum six fresh x86-64 processes in each arm. Rates below are millions of instructions.

| Added phase | With weighted paths | Strips only |
|---|---:|---:|
| Strip discovery | 28.899 | 28.899 |
| Masks, ports, order and sink | 46.368 | <0.001 |
| Weighted contraction | 9.896 | <0.001 |
| Image merge, priorities, parity and phase recovery | 50.383 | 50.381 |
| Gates | 22.896 | 22.896 |
| Return traversal and dense spelling | 27.782 | 27.782 |
| Matching, colouring and grouping | 8.006 | 8.006 |
| **Added build** | **194.230** | **137.964** |
| **Scalar walk** | **2.793** | **2.793** |
| **Open build + added build + walk** | **246.439** | **190.173** |

Open's [split Rust reference](../../open/open.csv) costs 49.416M build and 29.503M walk including stitch. Its build is common. The gate fails even giving away all selection work after choosing phases. Moving work from reading into building makes the final reader look especially cheap. The earlier 1.07 instructions per byte counts just the inner contraction on a different population. Comparing that with a whole all-row constructor cannot establish a 270-fold improvement.

The hybrid is a separate C++17 program, g++ 14.2 -O3, Callgrind 3.24. Input export, graph restoration, preallocation of final output, file I/O, reference checks and final teardown are outside both hybrid phases. Local allocation and temporaries in the measured constructors are included. The restored edge is repacked and the original word slots reconstructed before charging. The serialized graph and cache warm-up therefore differ from an integrated Rust decoder. The total is additive instruction accounting, **not** a combined cache trace. The disabled arm retains two empty dump boundaries. Repeated profiles agreed on every Ir cell. These are implementation costs, not an impossibility bound on new phase or spelling algorithms.

## Reproduce

Use the [same pinned setup](../../COST.md#reproduce-the-cost-comparison), including the Callgrind development headers. Run from the repository root with the admitted columns in `$columns`.

```sh
set -eu
d=docs/journal/2026-12-08-routing-and-spelling/allsup_symmetry/rounds
work="$(mktemp -d)"
python3 -B "$d/stock/export.py" "$columns" "$work/rust" "$work/dumps"
python3 -B "$d/hybrid/profile.py" "$work/dumps" "$work/test"
cmp "$work/test/census.csv" "$d/hybrid/census.csv"
python3 -B "$d/hybrid/profile.py" "$work/dumps" "$work/san" --san
cmp "$work/san/census.csv" "$work/test/census.csv"
```

[profile.py](profile.py) checks output digests in both arms. The sanitizer run used address and undefined behaviour instrumentation with leak detection disabled in the container. Cache counts can vary with process layout. Compare `cost.csv` on a matching toolchain.
