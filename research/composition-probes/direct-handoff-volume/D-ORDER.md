# Which reads disappear and which come back?

[Forecast](D-ORDER-RULE.md), `a3bbd3f1c` ·
[Sequence check](admission/order.py) ·
[Default measurements](results-D/order-default.txt) ·
[JCC32 measurements](results-D/order-jcc32.txt) ·
[Full default filesystem fixture](results-D/fs-default.txt).
These are file operations on a Linux test fixture. Their elapsed
cost on an i9 is unknown.

## Why the first direct check is cold

In the ordinary benchmark, [the parent](../../../examples/ab.rs#L4033-L4043)
spawns an executable with `child`, even when warmups precede the
measured round. The plain `mibz2-whole` child
[dispatches](../../../examples/ab.rs#L4390-L4407) to `Decoder::Whole`.
Its [file read](../../../examples/ab.rs#L1388-L1405) comes before the
API timer. The [call](../../../examples/ab.rs#L2432-L2434) goes to
[direct admission first](../../../src/lib.rs#L1261-L1278). On that
path arm parsing, the sampler, file handling and optional parent
topology checks do not call library discovery or initialize its
`FACTS`. The parent and previous decoders are in other processes.
This is a cold **library fact cache**, independent of whether the
kernel has served these files recently. It need not be cold in an
application reusing a process.

## Price one operation at a time

A full [machine read](../../../src/parallel.rs#L3630-L3646) on the
all-online fixture recomputes the physical count at 41 reads per
call. It primes two process-wide facts [kept separately](../../../src/parallel.rs#L3712-L3749)
at 1 read for global L3 and 82 for machine topology. The allowed
affinity and quota are live in both paths. The target topology
refreshes when the allowed list changes. Neither topology nor
affinity is inferred from a CPU identifier.

The [direct check](admission/d.patch) removes the physical count
entirely from this decision. It may defer the two once-only facts
to a later operation. With all facts stable on this fixture, at
every tested prefix the reads saved equal

    41 × attempted direct admissions
       + 1 if only the original has paid for global L3
       + 82 if only the original has paid for machine topology

Count an attempt at 8 even when it declines. A request at 1
bypasses admission and later asks for [the plan facts](../../../src/parallel.rs#L3465-L3476).
At 8 the plan and [a full trim check](../../../src/parallel.rs#L3751-L3775)
follow the decline. The exact arithmetic for this fixture need not
transfer to an offline CPU, missing files, a different hierarchy
or a different affinity mask.

| Requests in one process | Reads saved per call | Saved over process |
|---|---:|---:|
| 10, 8, 8, 20 | 124, −42, 41, 41 | 164 |
| 8, 10, 1, 20 | 41, 41, 0, 41 | 123 |
| 1, 8, 10, 20 | 0, 41, 41, 41 | 123 |
| 20, 1, 10, 1 | 124, −1, 41, 0 | 164 |
| Original ×4 fixture 10, 20, 1, 8 | 124, 41, −1, −41 | 123 |

On the short stream all 48 comparisons in each layout matched the forecast.
The original ×4 sequence was known and excluded from this score.
Each process verified every output byte against the reference and
each direct call verified both planned blocks and their finishes.
The extra 42 reads are real work on an unlucky later call. The
−41 on ×4 is smaller because request 1 had already paid the L3 read.
A deferred system-wide observation can also see a different temporary
file error. This diagnostic does not count a change to the timing of
that observation as an unconditional saving.

Run after the two filesystem builds described [here](admission/README.md).

    python3 -B "$P/admission/order.py" "$S" run
    python3 -B "$P/admission/order.py" "$S" verify
