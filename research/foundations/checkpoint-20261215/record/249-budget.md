# Work backwards from the fastest measured configuration

The shipping compact-symbol OSF whole-block reader with borrowed delivery is the comparator. See [the i9 OSF composition readout](../../../research/composition-probes/osf-production-port/composed/README.md), 130.69 ms on ×4 at 10 threads against the then PSHL reference at 152.67 ms, and 11.4% less IMC traffic. The narrower window saved more traffic but lost elapsed time there. These are historical pins. I retained the shipping window.

## What can actually be attributed

The VM has four CPU quota, physical cache sizes reported as 48 KiB L1d, 2 MiB L2, 260 MiB L3, Xeon Platinum 8573C. No CPU PMU in /sys/bus/event_source/devices, only breakpoint, software and msr. No perf binary. I cannot measure current LLC misses, memory stalls or branch misses here. See [the older i9 counter readback](../../../research/composition-probes/pool-thread-counters/readback.md). Increasing active decoders from 3.70 to 7.09 attributed 65% of the extra cycles to DRAM stalls. The walk was particularly affected. This is a measured reason to test concurrent working sets. That run preceded OSF. Its miss counts cannot be assigned to this binary.

I timed the current pool per real stage, one and three workers. 1.99.1, Skylake code generation, 12 codegen units for rapid diagnosis. In ×4 with three workers on CPUs 0–3 plus caller, stock consumed a median 1850.7 summed worker ms inside scan + decode, 643.7 ms wall. Some workers may be descheduled inside a timer. These are elapsed times, not retired cycles. No per-step instrumentation.

| Stage | stock worker ms | share |
|---|---:|---:|
| Spell tour codes to bytes, including evacuation | 349.0 | 18.9% |
| Block scanner after finding candidates | 290.9 | 15.7% |
| Other inversion incl. initial run/queue processing | 245.9 | 13.3% |
| Endpoint reduction | 210.1 | 11.4% |
| Compact MTF and runs front | 205.4 | 11.1% |
| Tour traversal | 163.1 | 8.8% |
| Wire | 92.3 | 5.0% |
| RLE1 after finding runs plus CRC | 82.7 | 4.5% |
| Endpoint formation | 67.6 | 3.7% |
| Find RLE1 runs | 66.3 | 3.6% |
| Seal dictionary | 64.3 | 3.5% |
| Bottom placement | 7.5 | 0.4% |

Full medians and residuals in results/budget_score.txt. The patch moved formation to 49.4 and reduction to 183.2 in this diagnostic. Its entire local opportunity is diluted. Even completely eliminating formation and reduction at these fractions would fall short of the physical target's proportional requirement on the other machine. The code that reads flattened words accounts for more time than all the pointer-chasing quanta. A fifth of all worker time is spent delivering *already known* spellings. This is why I left matching.

## Attempts after the pivot

In results/tour_stats.txt I vary active lanes from 8 to 6,10,12,16, specialize 17/18-bit link widths and do two inline spellings together. No convincing improvement. The first split timer is traversal and the second is spelling. Tour arms 0 stock, 1 patched, 2–5 lane counts in order, 6 specialized bits, 7 paired inline.

In results/emit_score.txt I keep 0 stock, 1 eager and add 2 explicit overlapping head/tail copies for LONG lengths up to 64, 3 and 4 additional tables of 32-byte and 64-byte slots respectively, acquired per block and timed in spelling. These take extra memory and move the safe evacuation threshold forward. Real checks for every arm before and after. The 64-byte slot reduced the ×1 spelling median from 86.8 to 80.3 ms. On ×4, four workers, its geometric mean wall ratio vs stock was 0.992 [0.904,1.089]. 32-byte slots had 0.974 [0.925,1.025]. These interventions did not earn adoption. Pairing is by round, estimates descriptive, full cells in raw files. None of these changes is in fast.patch.

~~~
# From the notebook, Rust 1.99.1 and the two fixture files in w
bash src/rapid_build.sh "$repo" "$w/tour" tour_patch
taskset -c 3,4 "$w/tour" "$w/wiki.bz2" "$w/actual" 1 1 c0 c1 c2 c3 c4 c5 c6 c7
taskset -c 0,1 "$w/tour" "$w/wiki.bz2" "$w/actual" 1 1 $(awk '{print $4}' results/tour_screen.txt) > "$w/tour.txt"
python3 -B src/tour_score.py "$w/tour.txt"
for exe in budget emit
do
    bash src/budget_build.sh "$repo" "$w/$exe" "${exe}_patch"
done
# Use recorded column 4 as the exact sequence, cN = full byte comparison
for f in budget1 budget4 emit emit4
do
    case "$f" in
        budget1|emit) cpus=0,1 ;;
        *) cpus=0-3 ;;
    esac
    read -r copies workers rest < "results/$f.txt"
    taskset -c "$cpus" "$w/${f%[14]}" "$w/wiki.bz2" "$w/actual" "$copies" "$workers" $(awk '{print $4}' "results/$f.txt") > "$w/$f.txt"
done
python3 -B src/budget_score.py "$w"/budget{1,4}.txt
python3 -B src/work_score.py "$w"/emit{,4}.txt
~~~

Budget raw columns copies, workers, sequence, arm, wall ns, loans, then 24 fields. First nine as in §246 with finish-front/wire slots repurposed for traversal and spelling. Fields 10–13 are call, event, walk and block counts (zero-based fields). 15–22 are run front, take, inversion, RLE1+CRC, column, finish-front, wire and RLE1 find. The score subtracts nested intervals. Field 17 includes the endpoint and walk. Initial block-magic search and caller delivery remain in wall. Neither a sum of medians nor a sum of isolated gains gives the actual wall time.
