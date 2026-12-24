# Sequential rank settlement

See [the frozen screen](PLAN.md). Only the calling thread is in scope. The
parallel pool and streaming worker experiments belong to
`decoder-composition--recycled-front-ranks`. The direct-output experiment
belongs to `decoder-composition--program-retained-ranks`. The two share a
source dependency with this experiment, not results or acceptance gates.

## What is different here

A calling thread has the complete block of compact Huffman symbols and owns
both the inverse scratch and the output. On a rank hit it can walk immediately.
It needs neither a deferred Program nor its retained-start edit table, a page
installation step, a transfer between workers, nor new knowledge of block lengths.
RS reuses the finished reader block as fully initialized queue storage on the
next fill. Fresh decode instead appends the verified bytes. The CRC is checked
before delivery. A declined rank construction or walk replays the same compact
symbols on the stock path. The input size, stream count and corpus name never
decide the path.

| Mode | Constructor | Consumer |
|---|---|---|
| B (0) | shipped records and Pass 1 | shipped walk, RLE1 and CRC |
| S (1) | shipped records and Pass 1 | prior fused swap control |
| R (2) | front queues ranks, then retained induction | ordinary walk, RLE1 and CRC |
| X (3, RS in the plan) | same as R | existing fused walk, verified block handoff |

The controls share one binary, including dormant rank scratch. S uses the
previous overlay and can settle on more blocks than X. X vs S thus includes
coverage and buffer lifetime, not just the difference between two loop bodies.
The rank arms call the existing RankQueues producer unchanged, including its
early literal test. This is a test of transfer, not independent validation of
the old choice of that threshold. The debug audit counts only this one route.
`fallback` includes blocks which never tried the producer. `late_refusal`
counts blocks that reached queue construction but did not settle there.

## Price checks

Run `python3 research/cost-map/plan.py provenance --ref db20935f`. Its 3271d52f
Huffman and MTF measurements describe the old front, not a queue writer.
Pass 1, induction and walk/settle prices are stale, wiring provisional. The
0.5.35 S* worker changes include retained induction and changed chase, spelling
and CRC kernels. The [reconciliation](../../../docs/journal/2026-12-23-cost-map-reconciliation.md)
also separates destruction and first touch. The old 1T stage fraction and
the [catalogue](../../../docs/journal/2026-12-21-primitive-catalogue.md)
microbenchmarks are not interchangeable end-to-end times. In particular, an
already fused settle does not get a second CRC saving, and the old FULL-width
fold sink at 2.50 ns/thin run is not the new rank queue.

Base db20935f contains 8cc3954e (#3628). Its x8 direct API ratio of 0.487 at
10T measures a removed decode. The original #3940 i9 x4 0.960 and distinct
0.987 were SMALL GAIN before that composition, with the distinct result
diluted by fallback. Neither number prices sequential work. This probe imports
only the proposed front and Open dependencies from c92ce3b1, excluding placed
output and default production dispatch. The source being compared lives in
separate temporary trees. No existing kernel in the repository is edited.

## Reproduction

Linux x86-64, pinned Rust toolchain, Python 3, bzip2 and lbzip2. Fetch the
proposed commit and bench-data if absent. The benchmark input script checks the
frozen SHA-256s. Use a new absolute working directory and an available CPU.

```sh
d=research/composition-probes/seq-rank-settle
work=$(mktemp -d)
git fetch origin refs/pull/3940/head refs/heads/bench-data
bash "$d/inputs.sh" "$work/data"
bash "$d/build.sh" "$work"
bash "$d/check.sh" "$work" "$work/data"
(cd "$work/screen" && cargo test --lib --locked)
python3 "$d/audit.py" "$work/audit" "$work/data"
for part in screen rss; do
    python3 "$d/run.py" "$work" "$work/data" "$work/$part.tsv" "$part"
    python3 "$d/score.py" "$work/$part.tsv"
done
```

The raw TSV includes warm-up round 0. Resource columns refer to the whole
subprocess, repeated on each of its rows. Only the separate single-arm RSS
processes estimate per-arm peak memory. Timing excludes reading the compressed
file, checking against the external reference and freeing the returned Vec.
Scores give paired medians and percentile bootstrap intervals. Positive margin
is remaining budget against B, in milliseconds or MiB, not the interval width.

## Direct use of the consumed reader block

[Repair 1](OWNED.md) leaves the calling-thread append helper alone. Its only
consumer change is in `Seq::fill`. The old output is already exhausted when
we ask the scanner for the next block. Keeping the old cursor across EOF or
a retriable input error still exposes an empty slice. After obtaining a block,
reset the cursor, use the initialized buffer for queues and settlement, and
on refusal clear it before calling the original decoder. On a CRC failure
clear it and preserve the existing sticky error. This also avoids trading
the expanded buffer with the inverse scratch on a refusal. See
[owned.rs.in](owned.rs.in) and the uniquely matched insertion in overlay.py.

Run after building the screen, with the paths above. The two binaries contain
no switch in the timed path. The second checker compares length-delimited
bytes and errors from two different executables, including a source error
between members, and checks mixed read sizes, fill_buf, consume, read_to_end
with a prefix, and repeated EOF. Use a four-CPU affinity on a five-CPU VM
with a four-CPU cgroup quota for the library topology test.

```sh
bash "$d/build.sh" "$work" base
bash "$d/build.sh" "$work" owned
bash "$d/owned_check.sh" "$work" "$work/data"
(cd "$work/owned" && taskset -c 0-3 cargo test --lib --locked)
python3 "$d/owned.py" "$work" "$work/data" "$work/owned.tsv"
python3 "$d/owned.py" "$work/owned.tsv"
```

## Lazy acquisition and one decision on the common fallback

The [last repair](LAZY.md) uses the existing route bit to decide whether to
try ranks. On refusal, the stock compact decoder consumes the precomputed
route. On success we clear that bit. The box is allocated at first mutable
access by the rank producer, after the literal gate. The three tables,
queues and strips stay together and are reused. Reads of that box follow a
successful producer. The producer itself is unchanged, including its unsafe
blocks. The added safe indirection changes the type those blocks access,
which needs safety review before adoption. The Program-only prefix is now
constructed only when metadata collection is enabled.

```sh
bash "$d/build.sh" "$work" lazy
bash "$d/owned_check.sh" "$work" "$work/data" lazy
(cd "$work/lazy" && SEQ_VERIFY_DIR="$work/data" taskset -c 0-3 cargo test --locked --lib)
python3 "$d/owned.py" "$work" "$work/data" "$work/lazy.tsv"
python3 "$d/owned.py" "$work/lazy.tsv"
```

Use the indicated file names. The runner and scorer select the extended
design for lazy.tsv. The peak and fault diagnostic for the previous swap
uses `python3 "$d/expansion.py" "$work" "$work/data"`.
