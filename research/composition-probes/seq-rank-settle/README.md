# Sequential rank settlement

[Results](RESULTS.md) · [frozen comparison](PLAN.md) · [reader ownership](OWNED.md) · [deferred allocation](LAZY.md) · [contract and review](CONTRACT.md)

The target is calling-thread `BzReader::new` through 64 KiB `Read`. The
separate `decode` screen is an append control. No changes to the installed
decoder. The parallel pool and stream worker experiments are separate
(`decoder-composition--recycled-front-ranks` and
[#3994](https://github.com/lmmx/mibz2/pull/3994)). The latter also reports a
one-thread plain-walk `decode` control. This probe asks whether *settling
into the reader's consumed block* pays, including all refusals and delivery.
It neither advances that control nor tests parallel dispatch.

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

## Which prices still apply

**Production base.** db20935f includes the 0.5.35 worker stack, #3910's
[extension of the in-memory pool](../../../frontier/deltas/2026-12-23-par-fused-lowt-0535-transfer.md)
and [#3628](../../../frontier/deltas/2026-12-24-contiguous-large-output-landed.md)
at 8cc3954e. The caller already has retained induction. It still builds the
records and Open's first pass. At 10 threads #3628 reduced x8 direct API time
to 0.487 [0.483, 0.491] and process wall to 0.640 on the i9 by removing the
second decode over 1 GiB. That gives **zero** credit here, even on a 2.49 GiB
stream. Neither the 6-worker scanner ceiling nor the pooled thread plan
prices a caller doing its own scan.

**Proposed.** [#3940 at c92ce3b1](https://github.com/lmmx/mibz2/blob/c92ce3b1f27f572753a54b6eeae244112be843b9/research/composition-probes/program-retained-ranks/README.md)
puts a different constructor on fresh direct output. Its earlier i9 result
at 7e5f5508 was SMALL GAIN, x4 0.960 and distinct 0.987, whole process.
Only the discarded direct attempt benefited on distinct. After composing
with #3628 on a VM, the x8 front ratio changed from 0.982 to 0.907.
No second saving for that composition here. The overlay imports the proposal's
Cargo features, Open and runs support (including `program-ranks`) into temporary
trees. It omits `src/placed` and never calls a Program or the parallel route.
The proposal's default feature setting is local to those trees.

[The subsequent four-worker comparison](../chunk-congruent-placement/README.md)
puts the direct / pooled ratio with resident output at 1.082–1.088 on
8cc3954e, 1.005–1.019 on the proposal. Fresh pages still cost 9–15% on
that route. The pooled control drained without copying. This caller copies
every returned byte, retains just the reader block for the next attempt
and has no direct-versus-pooled gap to collect. The separate
[unit-price check](../unit-price-drift/README.md) found an admission
cost on dense blocks. We retain the row cap, charge every admission and
replay, and import neither of that study's patches.

**Constructor bound.** In [the proposal's two-worker diagnostic](https://github.com/lmmx/mibz2/blob/c92ce3b1f27f572753a54b6eeae244112be843b9/docs/journal/2026-12-23-front-writes-the-first-pass.md#2-what-each-step-was-worth)
the moved work costs 96.2 − 69.0 = 27.2 M cycles against 70.8 − 0.5 = 70.3 M
removed per x1. That leaves at most 43.1 M from these terms alone, excluding
the Program-specific node change and before charging fallback. This motivated
the test. A measurement of a different route cannot decide it.

Run `python3 research/cost-map/plan.py provenance --ref db20935f`.
The 3271d52f Huffman, old MTF and unfused CRC costs apply to those kernels.
Pass 1, induction, chase, spelling and fused settlement are stale. Wiring is
provisional. The [reconciliation](../../../docs/journal/2026-12-23-cost-map-reconciliation.md)
also separates destruction and first touch. The i9
[catalogue](../../../docs/journal/2026-12-21-primitive-catalogue.md) prices
stock copy at 11.87 ms and CRC at 13.09 ms per x1. The reader still copies to
the caller and checks the CRC. Neither microbenchmark can be counted as
saved. There is no 2.50 ns FoldSink in this producer. The only current price
used for a decision is an actual whole call in its own build and layout.

The [#3899 six-order comparison](../../../docs/journal/2026-12-23-decode-into-r5-readback.md)
took a 2.5% records slowdown to 0.1% by shuffling linker order. Code placement
can move unchanged paths. That is why the test retains the same-binary
controls, both layouts and separately linked master. The 11–25% repeat-call
savings reported there require a kept destination and are excluded here.

## Verify the archived numbers

Run `python3 research/composition-probes/seq-rank-settle/verify.py` with Python
3.10+ and the checked-in TSV files. It checks complete cells, recomputes the
intervals and signed budgets, and lists the independent guard misses without
timing anything. The raw results, script, and interpreter's statistics functions
are sufficient.

## Reproduction

Linux x86-64, pinned Rust toolchain, Python 3, bzip2 and lbzip2. Fetch the
proposed commit and bench-data if absent. The benchmark input script checks the
frozen SHA-256s. Use a new absolute working directory. The independent comparisons require
logical CPU 4, the screen used CPU 3. Fetch the exact pins if the remote tips
advance and check the inputs before timing.

```sh
d=research/composition-probes/seq-rank-settle
work=$(mktemp -d)
git fetch origin refs/pull/3940/head refs/heads/bench-data
git cat-file -e db4638be15ee5cee4122905204b29fad7bcfbc4f^{commit}
git cat-file -e c92ce3b1f27f572753a54b6eeae244112be843b9^{commit}
git cat-file -e 21f17ee6f953542e4b5af5fb3642739f47c90245^{commit}
bash "$d/inputs.sh" "$work/data"
bash "$d/build.sh" "$work" base
bash "$d/build.sh" "$work"
python3 "$d/machine.py" "$work" screen
bash "$d/check.sh" "$work" "$work/data"
(cd "$work/screen" && taskset -c 0-3 cargo test --lib --locked)
python3 "$d/audit.py" "$work/audit" "$work/data"
for part in screen rss; do
    CPU=3 python3 "$d/run.py" "$work" "$work/data" "$work/$part.tsv" "$part"
    python3 "$d/score.py" "$work/$part.tsv"
done
python3 "$d/reprice.py" "$work/screen.tsv"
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
bash "$d/build.sh" "$work" owned
python3 "$d/machine.py" "$work" owned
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
python3 "$d/machine.py" "$work" lazy
bash "$d/owned_check.sh" "$work" "$work/data" lazy
(cd "$work/lazy" && SEQ_VERIFY_DIR="$work/data" taskset -c 0-3 cargo test --locked --lib)
python3 "$d/owned.py" "$work" "$work/data" "$work/lazy.tsv"
python3 "$d/owned.py" "$work/lazy.tsv"
```

Use the indicated file names. The runner and scorer select the extended
design for lazy.tsv. The peak and fault diagnostic for the previous swap
uses `python3 "$d/expansion.py" "$work" "$work/data"`.

## Isolate the cost of the consumer

[Matched comparison](MARGINAL.md), in a fourth overlay using the same two
release layouts. The only two modes in this executable are plain finish
(0) and settlement in the consumed reader block (3). The constructor,
its admission rule and the fallback are common. The plain path is a
control for the operation that #3994 also exercises. Its counters, timing
harness and 65,536-row condition are absent. The caller sees the same
bytes through 64 KiB reads.

```sh
bash "$d/build.sh" "$work" matched
bash "$d/matched_check.sh" "$work" "$work/data"
python3 "$d/owned.py" "$work" "$work/data" "$work/matched.tsv"
python3 "$d/owned.py" "$work/matched.tsv"
```

The [pattern instruction-count diagnostic](PATTERN.md) is reproducible with
`python3 "$d/pattern.py" "$work" "$work/data"` on the exact VM binaries and
Valgrind 3.24.0. It refuses an unmatched executable digest, even if the
difference is a different build path. The raw profile identities, whole
process instruction counts and active SIMD symbols are archived.
