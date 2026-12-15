# Shared VM readback, 15 December 2026

At `b526d66b75b45dac080792408825599f2682da1a` the seven-round VM
comparison was inconclusive on elapsed time. Each paired 95% interval
includes parity. The host shared a four-CPU quota during concurrent builds.
Its automatic reader dispatch cannot exercise the i9 pool.

| Input | Threads | Blocks / file wall | Known size / decompress wall |
|---|---:|---:|---:|
| Wikidata | 1 | 0.952 [0.497, 1.824] | 0.708 [0.465, 1.077] |
| Wikidata | 4 | 0.991 [0.719, 1.367] | 1.156 [0.759, 1.763] |
| Text | 1 | 0.403 [0.130, 1.245] | 0.497 [0.173, 1.424] |
| Text | 4 | 1.098 [0.357, 3.379] | 1.027 [0.582, 1.810] |

The known-size route uses one Python allocation but still touches it twice.
At four threads on Wikidata it used median peak RSS of 309.43 MiB versus
302.27 MiB for the shipped whole-output API. The analogous block iterator
and file reader used 108.35 and 119.67 MiB. These are process peaks. The
control already shrinks the Rust allocation behind its parallel copy.

Both routes meet the preregistered development conditions. Each has a
Wikidata point estimate below 0.98 without a significant loss and exposes
the pool without an intermediate whole result. Proceed to the separate
i9 comparison. Use only its frozen decision rule to select a production
candidate. The VM cannot answer whether first touch dominates at ten threads.

## Checks and data

Both paths matched independent libbzip2 across all 209,700,196 Wikidata
bytes and 7,937,675 text bytes at one and four threads. Returned chunks
matched the file reader individually, through verified EOF. All 71 delivery
tests and ten consumer and scorer tests passed on the release builds, and
the control abi3 wheel passed all 67 shipped Python tests. The digest list
in the first row identifies the two shared libraries used in the panel.

Use the [reproduction commands](../README.md) at the measurement pin.
`verified.jsonl` records the untimed output SHA-256s. `rows.jsonl` contains
the environment followed by all 140 observations in order. Recompute
`summary.jsonl` with `measure.py summary`. Ratios are candidate over control
in the order geometric mean, lower and upper 95% limits. Median times
and peak MiB are control then candidate. The no-output lent Rust arm is
diagnostic. No rounds were discarded or rerun.

### Pool correctness

With the same binaries loaded, run `python3 "$d/check_pool.py"` to
reproduce `pool.jsonl`. This forces the real nine-worker pool for an
untimed correctness check. On the original, final stream-CRC mutation
and three-byte truncation, the pool and file reader returned the same
sequence of chunk lengths and concatenated SHA-256. The valid Wikidata
and text outputs comprised 431 and eight chunks respectively. Both late
faults delivered every validated block before the reader raised at EOF.
The first error, including the bit offset, matched shipped `decompress`
and `decompress_exact` even with a deliberately short size.

The [official input build](wikidata-windows.txt) verified the 12 pinned
windows and the same 431 blocks with libbzip2, lbzip2 and all the decoder
routes checked by `examples/windows`. Its compressed SHA-256 matches the
file used in the panel,
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.

With isolated CPython imports (`-I -S -B`), feeding the libbzip2 output
through the child’s streaming hash in 469,983-byte pieces reproduced both
registered hashes, `a8830caee5c511a6` for Wikidata and `fc777964fd9417b8`
for text.

The first pool check forces only the block iterator. To exercise the known-size
fill on the same pool, use a separate copy of the probe in `target/`. Its only
source change selects `parallel_in_memory_as` with nine workers for a request
of ten threads. This is an untimed dispatch test. The reviewed build and
physical plan continue to use automatic dispatch.

```sh
set -eu
d=research/composition-probes/python-lent-reader
p=target/python-pool-test
mkdir -p "$p/crate/src"
cp "$d"/Cargo.lock "$d"/Cargo.toml "$p/crate/"
cp "$d"/src/digest.rs "$p/crate/src/"
python3 - "$d/src/lib.rs" "$p/crate/src/lib.rs" <<'PY'
from pathlib import Path
import sys
original = Path(sys.argv[1]).read_text()
dispatch = "BzReader::parallel_in_memory(data, threads)"
if original.count(dispatch) != 1:
    raise ValueError("reader selection changed")
forced = "if threads == 10 { BzReader::parallel_in_memory_as(data, threads, Some(9)) }"
Path(sys.argv[2]).write_text(original.replace(dispatch, forced + " else { " + dispatch + " }"))
PY
PYO3_NO_PYTHON=1 PYO3_BUILD_EXTENSION_MODULE=1 cargo build --release --locked \
  --manifest-path "$p/crate/Cargo.toml" --target-dir "$p/build"
cp "$p/build/release/lib_lent.so" "$p/_lent.abi3.so"
export PYTHONPATH="$PWD/$p:$PWD/target/py-lent"
python3 -m pytest --noconftest -q -o addopts='' "$d/test_delivery.py"
python3 "$d/check_exact.py"
```

All 71 delivery regressions passed on that separate build. Its
[full-input checks](forced_exact.jsonl) matched every byte from libbzip2,
rejected sizes one byte below or above the true length, and raised the
same late errors at the same bit offsets even with a short destination.
The first row identifies the test binary. None of these checks contributes
a timing sample.
