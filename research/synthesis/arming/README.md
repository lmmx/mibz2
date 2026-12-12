# Fewer issues at a higher price

[Plan](PLAN.md) · [From queues](../valleys/README.md) · [One register per packet](../one_table/README.md) · [Placement in the worker](packet.rs) · [Real rank supply](acquire.rs) · [Source adapter](adapt.py)

**Reject the transfer of the single-chain improvement to the paid decoder.** The full VM pool loses at every width. Here the scanner, actual front end, forward graph generation, parallel walking and delivery have to coexist. This trial uses no supplied geometry.

## Which choices do the incoming packets need?

Take a forward return permutation P with labels W. Protect a set of starts including the primary. Put a ready identity (x, empty) in every table position x. In whatever order the links are assigned, at x read the slot for y=P(x). If already full, leave the current answer pointing to y and give it W(x) alone. Otherwise prepend W(x) to whatever was there, adopting its destination. Only a predecessor can take that answer. At unassigned y this is just W(x) going to y. At protected x put the answer aside for use as the segment head and leave its own slot at the identity forever.

Proof by induction on the writes. Every answer used spells a path of positive length at most four, ending no later than the first protected position reached. Its destination is where the next unread label belongs. This is true for each new single and preserved by concatenation because every protected position presents length zero throughout construction. No repeated position before the first protected stop can occur on a cycle containing such a stop. Consequently starting from any saved head and doing grouped steps traverses exactly the segment through its first return to the protected set. On another cycle that lacks a protected position the program is never entered. Verify the total number of labels across all protected starts is the number of retained positions, and that their induced return is one cycle starting at the mark. This excludes both uncovered and separately covered cycles. On failure rebuild the original ordinary links while the occurrence queues still exist. The earlier argument about a candidate primary's overlap with a phrase has disappeared.

## Physical issue

This is the [actual segmented-tour control](../replication/README.md), except that at qualifying real forward-queue jobs the builder uses the above operation while reading the 16-bit occurrences and their epochs. It uses 64 bits with an 18-bit position, at most four 11-bit word labels and a leading length bit. The rule looks only at availability, capacity and protected starts. It does not need to distinguish recurring spellings. Congruence to the mark modulo 1024 protects whole segments, with at most 256 heads. Ineligible jobs use the ordinary control. The 96-start reference uses its original evenly spaced locations. This is a comparison of actual executions including those layout differences.

Eight interleaved cursors each take 32 steps between tests. Each terminal slot keeps producing its own address with zero letters. The two realizations share the terminal check and exact coverage and segment order logic. One deposits the identifiers in four 16-bit lanes and advances the tape writer by zero to four, taking the ordinary identifier consumer in final order. The other retains the words as packet registers until final order and emits straight from those registers. A control with propagation disabled gives every position one identifier in the same wide format. All three allocate extra working storage. All use the compressed reader's actual block validation, RLE1, block and stream checks and ordered handover.

## Tests

[Certification](cert.txt) · [Instrumented receipts](audit.csv) · [Totals](counts.txt) · [Differential](altered.txt) · [Additional active cases](exercise.txt).

All five release arms at one, three and nine workers reproduce the 838,800,784 bytes and 1,724 block boundaries of the four copies without pool fallback. Overflow-checked builds show all 233 large jobs admitted with both writers on one copy. Across 25,957 starts, 13,640,540 positive packets for 26,567,581 words, and **15,783,680** issued visits including inactive slots. Largest observed retained capacity of identifier lists per kernel 2,536,448 B, packet lists 5,121,024 B, table vector 3,586,240 B. These capacities are additional to other retained workspaces and vary with worker assignment. They are not measurements of RSS.

Thirty-seven generated cases plus concatenation and 225 alterations agree across all binaries on decoded bytes or the returned error display. Sixteen additional generated cases reach the new path with correct output. The 224 alterations of active streams agree too. This is a research path on the specified archive, without a general acceptance or API claim.

## Paid ×4 result

[Clock and paired analysis](price.py) · [Raw](time.csv) · [Paired and CPU](paired.txt). Shared Xeon Platinum 8573C VM, four CPUs of quota, x86-64 rustc 1.99.1 target skylake, one codegen unit. Same [driver](../diagonal/bench.rs) and affinity for all arms. Each process starts from four compressed copies previously placed in RAM. Include speculative magic finding, whole-pool work through exact verification and ordered byte fold. The search happens anew, with no cross-copy reuse. Exclude starting the process, reading the file into RAM, making the four copies and writing results to disk. One warmup per arm and condition, ten paired rounds, two appearances per position. Absolute wall medians in ms. Ratios are medians of per-round ratios.

| Workers | Stock | Segmented | Wide inactive | Tape | Late | Tape / segmented | Late / segmented |
|---|---:|---:|---:|---:|---:|---:|---:|
| 1 | 1866.515 | 1759.878 | 2031.819 | 2005.055 | 2409.831 | 1.1383 | 1.3624 |
| 3 | 806.102 | 746.532 | 916.276 | 887.536 | 1054.300 | 1.1999 | 1.4158 |
| 9 | 734.370 | 691.436 | 858.670 | 845.737 | 963.883 | 1.2255 | 1.4068 |

Neither new writer wins a single wall or CPU pair against the segmented control. Tape divided by the wide inactive version is .9822, .9717 and .9838 by worker width 1, 3 and 9 respectively. At most a small relative benefit in a slower execution family. The packet count was real. It failed to buy a cheaper computation. Doubling the working record width, paying for lookup during construction, expanding a varying number of results and already having multiple chains in flight all matter. The experiment does not separate these effects. This cannot establish a performance claim on the i9.

The [new direction](../carry/PLAN.md) asks which changes a scanner must see on its own dependency chain and how much of the choice it can leave physically present in the bits that already supplied it. This addresses [D's new result](https://github.com/lmmx/mibz2/commit/5bafdc2c1).

Run `bash research/synthesis/arming/replay.sh "$scratch" "$data"` with absolute scratch and [pinned data](../diagonal/replay.sh) on a matching CPU with rustc 1.99.1. [Build script](build.sh) uses an archived revision. The first timing used separate scratch directories for the three build modes and collected their products in one. Rebuilding serially in one directory is sufficient. For the recorded analysis use `python3 price.py time.csv`.
