# Keeping the allocation still leaves bytes to refill

[Prior](REGROW-RULE.md) · [Census](volume/regrow.txt) ·
[Calls](results-S/fill.txt) · [Reproduction](cache/README.md#whole-direct-call)

There is a second write to price before the finished block ever
crosses the queue. The same Buffer is used to hold short decoded
blocks and a much longer tape. If a Program receives a short
vector, `Program::record` has to extend and initialize it before
using it as page storage, even when the allocation already fits.
With one worker, that writes **203.40 MB** of zeros on ×4, on
top of the 212.54 MB of live tape codes. These are writes inside
planning. They are already charged to any clock enclosing the
operation. They are unrelated to allocating the returned vector.

## Prediction checked against original storage and profiler records

There is only one carrier in the direct one-worker execution.
Every completed plan becomes the next finish. That finish returns
the Buffer to the stack before any further plan. The amount b
requested for m tape codes and its effect on vector length are

    b = (floor(m / 256) + 96 + 2) × 512
    bytes initialized = max(0, b − incoming length)
    outgoing length   = max(b, incoming length)

For the other routes the observed pre-buffer length becomes the
next incoming length. The [reader](volume/regrow.py) checks every
observation against the signed volume and block records including
each block's length, capacity envelope and tape extent. It covers
24,664 records across layouts, roles and files. The recurrence is
a prediction until checked against calls or actual vector lengths.

| One worker | Programs | Extensions | MB filled | After ≤4 KiB non-Program | Largest b |
|---|---:|---:|---:|---:|---:|
| Wikidata | 233 | 208 | 50.849 | 98.80% | 513,024 |
| ×4 | 932 | 832 | 203.396 | 98.80% | 513,024 |
| Held 256 | 194 | 65 | 21.520 | 95.82% | 534,528 |
| Distinct | 2,936 | 1,038 | 259.330 | 96.54% | 534,528 |

The one-buffer arithmetic leaves only 0.513 MB of initial growth
if Program storage could keep its maximum initialized length across
all other jobs. That would require a different home for the other
jobs and could change the actual tape location and access costs.
The [pool check](RECYCLE-RULE.md) must establish how much of the
effect survives concurrent planning.

Each of the 16 enclosing [consumer profiles](CONSUMER.md) shows
one libc fill call per predicted extension. All four binaries have
one [memset call site](results-S/fill-code.txt) in the recorder.
On ×1 that edge accounts for 50,847,722 simulated writes vs
50,848,917 filled bytes, and on held 256 for 21,515,640 vs
21,519,658. These agree to 0.02%. The guest implementation includes
a repeat-string loop. Short extensions can use vector paths. The Rust
call site leaves the final byte to a separate store. There were no
single-byte extensions in the two files.

All nine census conditions and all 32 edge checks met. The original
roughly 51M simulated writes did identify a large bulk operation.
They do not imply 51M separate native store instructions. Changing
the initialization could also shift misses from that operation to
the subsequent page writer, as the [consumer comparison](CONSUMER.md)
illustrates for the earlier handoff.
