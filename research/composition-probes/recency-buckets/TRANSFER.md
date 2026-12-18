# Recency buckets on the i9

Prospective comparison for composition. The measured improvement is
on **two secondary workloads**. The transfer asks whether a worker
still saves the cost of dense MTF on the i9, where the high-count
reader can saturate its serial scanner. A gain here cannot grant
production adoption. A combined implementation must earn its own
primary gain and pass the usual exactness, B5, C2 and C6 gates.

## Inputs and accounting

Compare the current production crate at
99dec351248253bd6bec1f6de26166b74b4d5dc1 with the isolated port in
[recency.rs](recency.rs). Its `src` is released 0.5.33. The plan was
first pinned to 932299414300, before 0.5.31. The independent review
(#3505, review 6410075009) found that later production changes to
`decode_owned` invoke the precondition below, so the plan was re-pinned
before any expenditure. `recency.rs`, `checks.rs`, the scorer and the
decision rules are unchanged. The baseline crate and harness must be
byte-identical to the corresponding inputs at the registered candidate
and ready pin. Run physical.py --carry on the exact reviewed pin first.
A new faster decoder on master requires comparison before expenditure.

Use bench-recency-buckets-i9, schema 2, two cooperative batches of
eight interleaved pairs after one warm round per batch. Limit to
1,200 s per batch, 2,400 s cumulative. One attempt on an unrestricted
i9-10900K, unpinned, requests 1, 4 and 10 threads, with the default
plans and windows. Use the plan's 60-second settle, 2-second busy
check, 100 ms prespin and sysfs record. The reference is the shipped
BzReader in the unmodified default release build. The second binary
changes only compact MTF dispatch and its implementation. Both use
the pinned toolchain, fat LTO and one code generation unit. No extra
features, route overrides or allocator changes.

[child.sh](child.sh) handles ab's external arm protocol. It stages
two separate clean crates using git archive of HEAD and the sources
at that exact pin. The cache key includes the commit, compiler and
flags. Check the binary manifest on each call. Fork the actual child
from the small shell so the compiler, checksum and generator CPU
cannot appear in child getrusage. Only the real, unchanged
`ab child mibz2` opens the measured stream, delivers every byte to
the streaming hash and reports timing, CPU and peak. The wrapper emits
additional digests on its raw line. The cooperative samples retain the
registered driver and wrapper digests, input descriptors and actual
output hashes. They do not retain the optional raw fields. The outer
thread census sees the shell, so do not infer the decoder's occupancy
from it.

The .ab16 files are SHA-256 manifests of the three actual compressed
files from `ab gen DIR 16`. The fixed text tree must be available at
88178376434fea67bcdb08db1eecc4f73f2ed1f6. A shallow-checkout fallback
that changes the text fails. Generation runs only on the machine that
measures. The untimed gate reads both binaries on all four files at
all three widths with AB_SHA256=1 and compares size, streaming hash
and SHA-256 to the verified [local references](data/release/identity.jsonl).
The measured child receives the real file, freshly digest-checked on
each invocation, never the manifest. Both arms pay the same warm-cache
file read and delivery. The corpus label is unavailable to the decoder.
Wikidata is the original 11,854,933-byte input. No multiplication of
warm blocks or independently timed subcalls.

## Frozen decision

Read only a verified final receipt. Check host, exact pin and SHA-256
of the archive on origin/evidence against the receipt. Require both
batches from one registration and regime, the exact grid and arm order,
valid timings, hashes, exits, attribution through last byte and no
budget overrun. An invalid, incomplete or failed run cannot pass.
Do not repeat to chase a pass.

Report absolute medians, candidate/stock paired geometric ratios with
two-sided 95% log-t intervals, 16-pair win counts, output GB/s, CPU,
last-byte time, maximum and median peak RSS, and largest candidate
minus smallest stock RSS in each cell. No outlier deletion. Joint
requirements for TRANSFER-TO-COMPOSITION follow.

- Both random and records at 1T must save at least 5% in wall and CPU
  with both upper bounds below one on each corpus.
- Both at 4T must save at least 5% in CPU with upper bounds below one.
  At least one must have a wall upper bound below one at 4T.
- No dense cell at any count may have a wall or CPU lower bound above
  one or a wall point over 1.05. Report the 10T exposure even when
  scanner-bound.
- Hold on any Wikidata or text wall lower bound above one. Also
  report the shared primary trade-off assessment. The screen does not
  spend an adoption exception.
- Flag for weighing and hold the screen if any median peak rises by
  over 10% or the worst observed increase exceeds 64 MiB. The queue's
  storage is fixed per active worker. The release policy remains
  separate.

## Replay

The plan, scorer and synthetic corruption tests follow the cooperative
pattern from #3486, adapted to the reader boundary. The first command
below runs at the repository root in a full checkout. Validation only
builds and parses. Follow [the lifecycle](../../../bench/cooperative/LIFECYCLE.md)
and obtain independent exact-head FIT TO QUEUE and B5 review before
any completion row or signal. Release work has priority.

```sh
p=research/composition-probes/recency-buckets
pin=$(git rev-parse HEAD)
python3 -B "$p/physical.py" --carry "$pin"
just validate-bench-recency-buckets-i9
# Only after verifying the final receipt and archive
python3 -B "$p/physical.py" "$bundle" "$pin"
```
