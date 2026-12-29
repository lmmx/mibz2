# Build review, failed rehearsal and repair

The first optimized staging directory was rejected. Each arm used a
separate source copy but one Cargo target directory per layout. Building
all sources before any compile allowed Cargo to reuse the same package
from base. These were the only **two** transfer digests among eight
executables. Subsequent builds took 0.03–0.19 s.

```text
default 8c1a583d1b18059a7034b5c81d67d1622e20fa8d09155d8cf366f86988301c76
jcc32   d7a283658b944345444f2b0206bb3d1fc3b15daed4ba5b165bc3cd83f73073a6
```

The rehearsal was interrupted during the first baseline audit. There
are no qualification data. The old scorer would have rejected aliasing
after the gate. The separate base/default forced check for all 18
fixtures remains a shape check only. See results/forced-shapes.txt,
columns input, selected workers, length, capacity. It has no timings.

The release builder now isolates **both** tree and layout in new paths
and checks all 16 executable digests, compiler identity and source pins.
Rehearsal and physical preflight repeat these checks. Running
`python3 identity.py ORIGINAL --built` on the rejected directory now
fails with `aliased executable ring/default/transfer`. A checksum is
a consistency check, not a proof against a malicious builder.

The earlier instrumented builds staged and compiled one arm at a time.
All twelve executable hashes are distinct (results/screen-binaries.sha256),
and arm-specific runtime counts show the code paths actually exercised,
including the simultaneous handoff and growth changes in the joint arm.
For reproducibility the traced builder now isolates its targets too.
No changes to the decoder, protocol thresholds or held-out decisions.
