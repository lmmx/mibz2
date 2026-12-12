# Does earlier symbol supply expose the value of independent ordering?

Frozen mechanism experiment, decoder-composition--tour-release, base
22d31596cb32. No adoption. The [original comparison](../sentinel-tour-paid/README.md)
stopped at eight workers despite lower process CPU. The [pool comparison](../pool-vs-reader-regime/README.md)
changes the scheduler and runs on a VM. The older ideal-parts matrix
predates this walk. Neither measures the interaction below. Leave the
staggered phase, eight-lane, splice, strict loop and streak STOPs intact.

## Fixed intervention

One binary with the original sentinel overlay from 6c65738016f4, trace
and scan-oracle. No production edits. Cross C (incumbent) or T
(unchanged 96 anchors) with live scanner L or frozen-symbol replay R.
Every process first records the identical input, even L, then warms its
own arm once before the measured new reader. Keep the same frozen store
live. R skips Huffman and scan validation and borrows deduplicated
symbols. This changes traffic and scanner competition as well as release
times. It is a valid-input oracle only. No claim about malformed replay.
Live controls retain stock errors, checked locally. No threshold from
this experiment changes the original wall or memory decision.

Pinned Wikidata 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915
×4 resident. Rust 1.99.1 generic x86-64 opt 3 one CGU fat LTO, runtime
detection. Unpinned i9-10900K, 20 logical CPUs. BzReader::parallel(10)
must give 8 lazy workers, window 32. Include launch, input, decoding,
real CRC, ordered little-endian u64 fold with per-block byte tail and
drop. Separate full comparison to Python bz2 for each cell. Every pass
requires 1,724 blocks, 838,800,784 bytes, fold 2207528678264994632,
932 eligible walks (T tours all, 106,270,324 visits), exact scan or
replay engagement. Log process CPU ticks and VmHWM including record and
warmup. No pooling across processes.

Twelve untraced rounds in three groups of four. Shuffle cell labels
LC, LT, RC, RT per group using Python Random(121214), then use Williams
orders 0132,1203,2310,3021. Separate fourth group traced, never included
in the score. Before each child read package temperature. Reject failed
run, dirty tree, wrong machine, pin, input, toolchain or route, failed
parity, duplicates, wrong order, missing data, or untraced median
temperature range >5 °C. Local smoke uses forced 8/32 with no verdict.
One atomic custom experiment (existing cooperative A/B driver cannot
represent the four cells and event ledger), expect 6 min, timeout 12
min including build. No repeats. Local preparation budget 3 hours.

## Decision before data

Report medians and order positions 3 and 10 of within-round wall ratios
and differences. Let sL=LC−LT and sR=RC−RT in ms. Primary contrast
sR−sL. Call material unmasking only if its median is at least 5 ms
(one third of 120/8), third value >0, and third sR >0. Call a 5 ms
interaction unsupported at this resolution if tenth contrast <5.
Otherwise unresolved. Also report log interaction log((RT/RC)/(LT/LC)),
CPU, RSS, and absolute times against 83.8801 ms. Check transport
separately. If median live CPU saving <60 core-ms or median live wall
saving ≥5 ms, the original mismatch is not reproduced here. Describe
the new regime only.

## Diagnostic predictions

Map job issue, worker receipt, decode, publication under lock, in-order
take and caller fold. Count empty intervals within the observed worker
lifetimes split at issue (no issued unclaimed work vs pending), and
separate post-final-job drain. Integrate by events, never add overlapping
worker and reader times. Record worker, scanner and reader thread CPU
and Linux runnable waits over thread endpoints, scanner slot and input
wait and the caller's waiting position relative to issue and publication.
A slot-stalled scanner can be an effect of late output. Split the
ordered wait into pre-issue, queued, in service and published, excluding
time behind earlier caller work. Report progress at quarter boundaries
and the final issue-to-return tail. Missing clocks or >10% median traced
wall perturbation per cell withhold trace attribution. Traces describe
this execution, never a fixed-schedule speed forecast.

If unmasking and LT−LC median increase in pre-final empty-queue worker
time ≥50 core-ms with a decrease ≥50 from LT to RT, investigate earlier
release. If instead LT raises runnable wait ≥50 core-ms investigate
scheduling. If live fold time exceeds half of wall or scanner slot wait
exceeds a quarter, prioritise a consumer intervention. These flags may
coexist. Price controller traffic separately with optional unprivileged
perf, idle subtraction and paired repetitions. Missing or invalid
counters imply unknown, never zero. Increased traffic is evidence of
a cost, not by itself of saturation. No forced single explanation.

The optional controller panel uses the first three scheduled rounds,
one fresh warmed child per cell with six decode passes in a single
perf interval. A separate 250 ms idle sample immediately precedes it.
Use the island trial's unit and multiplex checks. Report all three net
GB/pass readings per cell, including unrelated system activity. No
per-block attribution. Optional endpoint runnable waits can overlap
any measured span. Empty is the part of JobRecv to JobGot (or thread
end) with no issued-but-unclaimed job before the final issue. It includes
time when a worker could be descheduled. Pending includes the handoff
from issue to actual enqueue. Neither is a hardware idle counter.
The trace level retains buffer snapshots and takes CPU/schedstat only
at thread endpoints. Fold and slot diagnostic flags compare LT medians
with its traced return time. No folding of evidence across machine types.

## Reproduce from repository root

```sh
P=research/composition-probes/tour-release
python3 -B "$P/test_recipe.py"
python3 -B "$P/physical.py" smoke target/tour-release-smoke
bash "$P/guards.sh"
```

Only through ordinary independent review, exact-head CI and queue
authority, use `just submit bench-tour-release`. Verify receipts and
digest, compare commit.txt to the ready pin, then reproduce outcome.txt
with `python3 -B "$P/physical.py" score EXTRACTED_DIRECTORY`.
