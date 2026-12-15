# OpenCells and the optional MTF fold

This is a separate diagnostic patch for the research-only `mtf-fold`
feature. The #3431 screen and both worker defaults run without that feature.
The registered comparison, recipe and dispatch pin stay unchanged.

## Two failures reproduced on the development VM

1. With `trace.patch` and `open-workers.patch` already applied, ordinary
   Wikidata occupancy passed. Enabling `mtf-fold` then produced invalid
   allocation histories at 4T and 5T. For example, the first owned block
   left a column buffer of 956,240 bytes where the model expected zero.
   The fold had taken a buffer from the worker pool.
2. After correcting that accounting, text still left 2,632,079 bytes in
   the symbol counter at exit. The refused attempt and the ordinary retry
   both emitted an inversion start. Only the second had consumed the
   symbols. The mixed-stream example below left 2,054,616 bytes for the
   same reason.

The patch records an attempted fold's reservation and any exchange
separately from RLE1 staging. It follows the requested work capacity
`max(previous, bound + bound/16 + 64)` through both possible buffer swaps.
A transferred pool allocation can be smaller than the previous column
allocation. Existing upper bounds, staged length, owned output and final
worker checks still apply. The trace includes `fold-reserved` or
`fold-exchanged` where applicable.

A fold's inversion-start event carries the incoming scratch capacity.
The charged symbol interval starts at the admitted first pass's end or
at the ordinary retry's inversion start. Both attempts remain visible.
As before, occupancy models the end of the held interval at publication.
These counters do not establish the lifetime of an allocator reservation.

## Reproduction

From the checkpoint tree with a clean source directory, apply the broad
worker option and both trace patches. Run in a disposable checkout.
`wikidata` refers to the registered `corpora/wikidata.bz2` input. The
combined patches also apply with `pinned-five.patch` in place of the
broader worker option. The results below use the broader option.

```sh
d=research/composition-probes/middle-workers-open
git apply "$d/open-workers.patch" "$d/trace.patch" "$d/fold-ledger.patch"
cargo test --locked --features trace,mtf-fold --lib -- \
    trace::folded_tests:: trace::tests:: open::allocation_tests::
cargo test --locked --features trace,mtf-fold --example occupancy
cargo test --locked --features trace,mtf-fold --test mtf_fold
cargo build --locked --release --features trace,mtf-fold --example occupancy
mkdir -p target/fold-fixtures
python3 - <<'PY'
from pathlib import Path
import bz2, random
dest = Path('target/fold-fixtures')
r = random.Random(280412)
plain = bytes(r.choice(b"abcdef") for _ in range(70_000))
records = b"".join(
    f"record {i:06d} {i % 7:03d} tag {r.randrange(1200):04d} cost {r.randrange(2000):04d} field\n".encode()
    for i in range(9000)
)
extra = b"!" * 1_200_000
mix = b"".join(
    bz2.compress(x, compresslevel=level)
    for level in (9, 1, 5, 3, 9)
    for x in [plain, plain + extra, records + extra, records]
)
(dest / 'mix.bz2').write_bytes(mix)
with bz2.open('corpora/wikidata.bz2') as f:
    staged = f.read(780_000) + b"!" * 1_250_000
(dest / 'staged.bz2').write_bytes(bz2.compress(staged, compresslevel=9) * 12)
PY
for f in corpora/wikidata.bz2 target/fold-fixtures/{mix,staged}.bz2; do
    target/release/examples/occupancy "$f" --threads 4,5,6,7 \
        --rounds 1 --gap 0 --out "target/fold-fixtures/$(basename "$f").json"
done
```

## Functional checks

Linux x86-64, four permitted CPUs, rustc 1.99.1 with the locked test
dependency, direct test builds and an opt-level 1 occupancy example.
The default flat output scratch, `trace` and `mtf-fold` were enabled.
Eight library checks, six occupancy tests and the fold on/off output and
error integration test passed. Without the fold, six library checks
and five occupancy tests passed. Clippy accepted both library test
configurations and the folded occupancy tests. The unit checks reject
lost reservations,
unreported transfers, unauthorized shrinkage, oversized pool buffers,
missing owned outputs and bad staged lengths.

One round each with tracing off, timeline and full. The two traced modes
are counted separately. The transfer and reservation totals include those
followed by staging. All 72 decodes agreed with their expected output
hashes. For the two synthetic inputs, Python's libbzip2 and an independent
implementation of the streaming hash reproduced both results. All 48
traces had zero residual bytes, zero worker violations
and zero difference between decoded and delivered bytes. This is local
diagnostic evidence only.

| Input | Threads | Output bytes | Output hash | Exchanges (staged) | Refusals (staged) |
| --- | --- | ---: | --- | ---: | ---: |
| Wikidata | 4–7 | 209700196 | `a8830caee5c511a6` | 1864 (0) | 0 |
| Staged | 4–7 | 24360000 | `aa7948134a979891` | 96 (96) | 0 |
| Mix | 4–7 | 16570000 | `46cc03b31e73cd11` | 0 | 224 (80) |
| Text | 4–5 | 7937675 | `fc777964fd9417b8` | 0 | 32 (0) |
| Runs | 4–5 | 2500444 | `2327458fba6bc7db` | 0 | 4 (4) |
| Random | 4–5 | 2000000 | `bb2c86aa2b3fdab2` | 0 | 0 |
| Records | 4–5 | 2400000 | `077c6c54f38afda7` | 0 | 0 |
| Pattern | 4–5 | 4900000 | `ef99ff17b498f7af` | 0 | 0 |
| Onebyte | 4–5 | 5000000 | `1aa4610b00f53f56` | 0 | 0 |
