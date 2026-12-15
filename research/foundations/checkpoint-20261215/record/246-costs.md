# Where the §242 gain went

Independent extension. Frozen recipe and adverse VM rows stand. In particular the following are different binaries and do not decompose the earlier rows retrospectively. This trial measures what happens in one instrumented decoder image with one actual consumer, paying for each cold block formation. The two lazy methods **form P directly** tracking successors of x and the last appended terminal at the seams. No S pass. src/bridge.rs and src/split_patch.py in this notebook. Methods in results/split_*:

| id | reduction | close |
|---|---|---|
| 0 | stock OSF | stock |
| 1 | §241 original eager gap | unconditional |
| 2,3 | equivalent eager gap, placing v reads inside the B arm | always, switch |
| 4,5 | §243 unbounded paths | always, switch |
| 6,7 | §245 depth one | always, switch |

First check c99 compares all alternatives to stock on the same live header on each of 233 blocks, including cursors, packed bands, inline16, lengths, spelling, open_nodes and steps. The reader also verifies actual output with each alternative. On each call, failure to admit a candidate or a worker panic aborts the run. The driver requires 431 loans, 233 walks and all 2,668,970 steps per copy, EOF and exact lengths. All pre/post c-prefixed trials compare every byte to the libbz2 result. In timing, consume the borrowed buffers with black_box, pay all worker assembly, CRC and drop. The pinned compressed input is resident and repeated before the timer. One caller + 1 worker on CPUs 0–1 for ×1. One caller + 2 workers on 0–2 for ×4. Random order then its reverse per cluster. 16 trials per arm and cell. VM Xeon 8573C, four CPU quota. Descriptive geometric mean time ratios and t intervals (95%, eight reverse-pair clusters, unadjusted, dependence and VM load possible). All data, including outliers, retained.

~~~
# From this notebook with pinned input in w per §245 and Rust 1.99.1
repo=$(git rev-parse --show-toplevel)
bash src/split_build.sh "$repo" "$w/split" split_patch
taskset -c 0,1 "$w/split" "$w/wiki.bz2" "$w/actual" 1 1 c99 c0 c1 c2 c3 c4 c5 c6 c7
python3 -B src/split_run.py "$w/split" "$w" fresh 0,1,2,3,4,5,6,7 16
python3 -B src/split_score.py results/fresh_cell{1,4}.txt
python3 -B src/split_delta.py results/fresh_cell{1,4}.txt
~~~

Reports include summed worker elapsed times and reader wall. Raw columns copies, workers, index, arm, wall, formation, reduction, placement, sealing, finish-front, wiring, walk, block scan, decode_owned (all ns), loans. Formation includes initial tape and list creation. Reduction includes joins and tape success. Placement assigns bottom coordinates and any needed forward A links. Sealing includes actual dictionary and dedup. Finish-front and wiring exclude the endpoint. Walk is the real tour or fallback. Worker scan runs from block bit reader creation to decode, excluding initial stream search. Decode includes endpoint, finish-front, wiring, walk and remaining work such as MTF and verification. Named checks and some bookkeeping remain in the residual. Workers × wall minus scan and decode includes caller, scheduling, nonoverlap and stalls. It isn't pure overhead.

## Results and decision

×4 summed worker medians in ms, obtained per stage. Do not sum column medians.

| id | form | reduce | place | seal | endpoint | wire | walk | reader wall |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 0 | 63.41 | 211.07 | 7.00 | 58.70 | 340.53 | 82.73 | 498.74 | 938.53 |
| 1 | 46.93 | 201.87 | 21.81 | 59.61 | 330.72 | 84.26 | 506.12 | 954.37 |
| 2 | 46.42 | 208.57 | 22.92 | 57.13 | 336.53 | 83.39 | 507.45 | 947.46 |
| 3 | 46.63 | 224.40 | 23.09 | 58.08 | 353.91 | 83.06 | 510.23 | 956.40 |
| 4 | 43.62 | 232.17 | 47.13 | 56.32 | 381.13 | 81.85 | 507.39 | 958.18 |
| 5 | 44.89 | 256.86 | 47.55 | 56.78 | 406.30 | 84.22 | 513.21 | 992.81 |
| 6 | 43.77 | 221.20 | 33.08 | 57.19 | 355.65 | 81.92 | 506.14 | 956.31 |
| 7 | 43.19 | 243.37 | 33.70 | 58.04 | 376.52 | 82.83 | 499.11 | 957.66 |

1/0 in ×4. Formation ratio 0.746 [0.715,0.779], placement 3.363 [3.039,3.721]. That exchange is the robust signal. The median paired change of formation divided by workers was −8.07 ms, placement +7.43 ms. Reduction −3.04, seal +0.92, walk +4.12, scan +8.41. Worker scan is upstream of the intervention. The mean paired wall difference of +88.1 ms includes three pairs at +406, +193, +584 ms with widespread slowdowns, median +20.5. Reader ratio 1.079 [0.983,1.185], ×1 1.005 [0.973,1.038]. Impossible to attribute all of §242's adverse movement to downstream locality. There is genuine displaced placement work and large common-mode timing variation. An uninstrumented release comparison remains necessary.

6/4 and 7/5 in ×4. Depth one helps placement (0.701 and 0.742) and reduction (0.956 and 0.934). Yet 6/2 placement 1.445 [1.350,1.547]. 3/2, 5/4 and 7/6 reductions 1.101, 1.124 and 1.098. All three switch tests cost time despite removing more than two million logical stores. Combined 7/2 endpoint 1.147 [1.104,1.191], wall 1.024 [0.983,1.068]. On this evidence I stopped investing in deferred matching for speed. Preserve the original i9 question.
