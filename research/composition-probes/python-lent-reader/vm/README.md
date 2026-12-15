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
