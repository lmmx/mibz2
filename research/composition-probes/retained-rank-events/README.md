# Keep the last thin event, compute a cursor only at a cut

**Stop for paid decoding.** On the 233 large Wikidata blocks, keeping the
event made scatter 22.55% faster than Slot8 and 8.14% faster than the previous
maximal-event scatter. Giving events ordinals made the producer 21.42% more
expensive than the maximal producer. Together the two stages took 1.0888
[1.0261, 1.1553] of the previous maximal design. No whole-reader or i9 claim.

The saved computation is useful in isolation. For a byte with a sequence
of thin events, let q be the sum of all preceding thin widths of that byte.
In a flat bucket this event writes at base + 2q. It need only publish the
event word itself to last[byte]. Another thin run never reads it. When a
thick strip needs the count or a 16-bit epoch ends, recover q + w from that
word, or zero from a sentinel. A primary inside a thick strip adds exactly
one to its byte's subsequent positions. Account for it by shifting that
byte's base by two, once. A 34-byte guard covers the one insertion and the
unconditional 32-byte iota. Around a rollover, only the current byte has a
spill into the next epoch. Subtract it from that cut.

The baseline order arm computed and stored every absolute end, including
ends never requested. Its inlined snapshot also caused rustc to hoist
nearly 1 KiB of starts into vector registers in scatter<true>. The latest
arm stores the existing event, outlines the snapshot, and excludes the
impossible rollover in a certified local batch. Check the disassembly with
`objdump -dC -Mintel --no-show-raw-insn` on the two probes.

## Results

Linux Xeon Platinum 8573C KVM. Rust 1.99.1, native opt 3, one codegen
unit, CPU 2. Per experiment, one same-binary four-way shuffled warmup,
then 24 fresh permutations without exclusions. Stage medians in ms.
Last two columns are geometric ratios of joined time with paired
log-t 95% pointwise intervals. Keep every arm and round in evidence/.
The three controls are the pinned Slot8 path, the guarded flat fusion
from #3488, and the maximal event with gap decoding from #3461.

|Trial|Producer|Scatter|Joined|vs Slot8|vs gap|
|---|---:|---:|---:|---:|---:|
|m1 ordinal|62.465|41.124|104.366|1.0738 [1.0048,1.1476]|1.0952 [1.0033,1.1954]|
|m2 select|72.720|48.186|122.473|1.1955 [1.0677,1.3387]|1.2474 [1.1017,1.4124]|
|m3 mask|67.128|42.021|109.910|1.1596 [1.0777,1.2479]|1.2548 [1.1841,1.3297]|
|m4 ordinal + latest|65.383|37.289|103.370|1.0598 [0.9867,1.1384]|1.0888 [1.0261,1.1553]|

m2 was the failed code generation of the masked producer. The width
comparison still branched. m3 enforced the sign mask. It emitted CMOV
and SBB with no thin/strip jump and extra integer work. m4 uses the
original producer. This isolates the downstream improvement against
simultaneous controls. Comparing absolute ms between runs is unreliable.

Measured costs include the live compact front, admission work, guards,
queue construction and growth with reused scratch. The harness decodes
entropy outside the timer and checks every strip, wired edge and raw
byte against Slot8 before the warmup. It times neither entropy nor
subsequent stages. A first untimed gate refused block 22. The fixed
gate counts the original 127-row records exactly in the ambiguous band.
The four recorded experiments use the fixed gate.

## Replay

Fetch master and the branch research/strip-stream-split if the gap
commit is missing. W is the Wikidata input with SHA-256
82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915.
Start in this directory with empty output paths and Rust 1.99.1.

```sh
d=$(mktemp -d)
for spec in "order 734217" "select 547933" "masked 784919" "latest 619519"
do
    set -- $spec
    python3 -B stage.py "$d/$1" micro "$1"
    taskset -c 2 "$d/$1/probe" "$W" 24 "$2" >"$d/$1.log"
done
python3 stats.py "$d"/*.log
for v in order masked latest
do
    python3 -B stage.py "$d/test-$v" order "$v"
    python3 -B check.py "$d/test-$v"
done
```

All four audits matched 755,021 strips, 26,567,581 retained edges
and 209,697,662 raw bytes from 15,141,602 events. All three decoder
checks compared the production owned route to the changed route,
including errors on 13,100 synthetic blocks, 8,891 successful CRC
rechecks, and 298,455,380 raw rows on 1,642 accepted cases. They
include marks around epoch boundaries, long runs, truncated/invalid
runs, noninjective tables and out-of-range marks. A decline uses the
ordinary route with its untouched symbols. Debug assertions and overflow
checks were on for this comparison. This branch duplicates the pinned
feature-gated unsafe MTF kernel and uses spare capacity with checked
writes. B5 and whole API qualification remain prerequisites for a port.
