# OpenCells at four through seven full-count workers

Investigation `decoder-composition--middle-workers-open`. The decision is whether
to take this default-worker change into ordinary production validation, with
particular attention to five pinned threads. It changes neither the 2–3 worker
question in #3402 nor the public output contract.

## Why another comparison

On the i9 with one CPU per physical core the shipped defaults at 4, 5, 6, 7 and
8 requests are respectively Open 3/12, eager 5/20, Open 5/20, Open 6/24 and
Open 6/24 (workers/window). Five is the remaining eager point. With the whole
i9 available, all four counts 4–7 already have Open at full count. On other
machines, under a quota or without the i9's required kernels, full-count workers
below eight ordinarily still use eager Cells. These cases separate the cost of
the inverse from the cost of changing the team size.

- The older unpinned kernel-count comparison (journal §76, also recorded at
  `UNPINNED_LAZY_FROM`) found Open/eager Wikidata wall ratios of 0.922, 0.834,
  0.737 and 0.639 at 4–7 workers. Those are different binaries and affinity.
- The global threshold and window experiment #1282 stopped. Its pinned five
  changed the worker count to four. The later rescue #1783 kept only the
  seven- and nine-thread trims. This test leaves schedule, window, explicit
  plans and every existing trim intact. The earlier verdicts stand.
- Today's source includes the flat output scratch and compact symbol handover.
  A worker receives a smaller job. The eager and Open kernels can consequently
  cross over at a different concurrency than in the earlier experiment.

## Implementation and correctness

Apply `open-workers.patch` to
`a17830b731fa80436a289085ddf49e9849e1b2a2`. In `StreamDecoder::new`, after
all measured trims, an unforced plan of exactly the requested 4–7 workers
takes `workers(threads, slots, k, true)`. Its `new_lazy_as` mirror substitutes
the test kernel at the same cells. Explicit `planned`, forced defaults, team
plans, the service route, other counts and `Plan::lazy` are unchanged. This
reuses Open's existing admission and Segmented fallback with unchanged CRC,
ordered handover and first-error behavior. No new unsafe code or allocation
policy. Only the per-worker working sets and their retained capacities change.

`trace.patch` ports the test/trace-only repair from
`d73352924abc07102f7e9c8e1198f26f991570d7` to compact symbols. Open needs to
report its fallback's retained T-vector and whether a run block used it. The
shipped empty inventory produces ledger errors when the occupancy instrument
first exercises a new Open default (see #3402 job 152196345701). The added
alternating-route test checks both outcomes. This restores the existing plain
workers' owned-output ledger. It does not certify Open's internal buffers or
extend that ledger to the sequential router. Do not apply the repair twice if
another branch lands it first.

From the repo root, in a disposable checkout, with the benchmark's Wikidata
corpus built by `bench/wikidata.py` at the registered digest, run

```sh
d=research/composition-probes/middle-workers-open
git apply "$d"/open-workers.patch "$d"/trace.patch
cargo test --locked --release --lib parallel::plan_tests::
cargo test --locked --release --lib parallel::lazy_as_tests::
cargo test --locked --release --lib middle_defaults_preserve_bytes_and_first_error
cargo test --locked --release --features trace --lib --example occupancy
cargo build --locked --release --features trace --example occupancy
target/release/examples/occupancy corpora/wikidata.bz2 --threads 4,5,6,7 --rounds 1 --gap 0
cargo build --locked --release --example ab
python3 "$d"/parity.py target/release/examples/ab corpora/wikidata.bz2
python3 "$d"/test_score.py
```

The parity script checks each registered compressed input, decoded size,
stream hash and untimed SHA-256 against Python's libbzip2 on all 84 cells.
`onebyte.bz2` is `bz2.compress(b"a" * 5_000_000, compresslevel=9)` from the
scale-one benchmark definition. The other compressed inputs are reused.
The dispatch tests include valid concatenation, truncations and a bad stored
CRC at each of four positions, with detected and scalar kernels.

## Frozen i9 comparison

Use [the registered recipe](../../../bench/cooperative/bench-middle-workers-open-i9.json)
on the **unmodified** source above. The release `ab` binary already has both
exact implementations. At a fixed thread count and window its eager and lazy
arms call `BzReader::parallel_workers`, which constructs precisely the two
worker decoders in this change. This captures scanning, all worker construction
and fallback, ordered delivery into the same reader, byte consumption and
hashing. It excludes the small default-plan selection cost from both arms.
The third arm `mibz2` pays the actual shipped public dispatch and serves as
a second reference at 5T. At 4, 6 and 7 its trims only provide context. They
are preserved regardless of these results.

One execution on the i9-10900K. Three batches, each with a fresh build check,
a settling interval of up to 60 seconds, one discarded warm-up and six scored
global rounds. Each batch balances the three rotated and reversed arms. The
i9's ten-core topology permits `--spread` to bind the child to one logical
CPU per requested physical core throughout the grid. The existing harness
uses a 100 ms pre-spin and sysfs sampling. Its archive retains the machine
regime and the ordered per-run samples, not every sysfs snapshot. Expect
about 7–12 minutes, at most 600 s per batch and 1,200 s cumulative measurement,
within the 3,600 s investigation budget. Yield only at batch boundaries.
Release work has priority.

Before queueing, require the normal independent recipe review, green exact
head, lease and queue authority. Run the source carry check with the complete
reviewed pin. After publication, use the corresponding final bundle and
receipt from the evidence branch.

```sh
d=research/composition-probes/middle-workers-open
python3 "$d"/score.py "$pin"
python3 "$d"/score.py "$pin" "$bundle" "$receipt"
```

Require the receipt digest, source and registration, complete ordered grid,
unchanged machine regime, ten cores and twenty logical CPUs, unlimited quota,
successful decodes, exact input and output hashes, positive finite timings
and RSS. Any failure is invalid evidence. Preserve the attempt, diagnose the
failure and recover publication if needed. No selective deletion, early
success or repeat to pass.

Pair by corpus, thread count and global round. Use all 18 ratios per cell,
`bench/coop_decoder.py` geometric means and two-sided 95% t intervals on
logs, with reciprocal throughput intervals, medians and absolute paired
differences. Wall time leads. CPU time and peak RSS are costs to weigh.

- The focal question is whether Open recovers the pinned 5T Wikidata loss.
  Report support when the wall interval is wholly below parity against both
  eager and the shipped route. Disagreement prompts inspection of dispatch
  cost and uncertainty. Report all cells whichever way that contrast goes.
- Use Open/eager over 4–7 to decide whether a broader full-count candidate
  is justified. Report the shipped 5T comparison separately. Apply
  `bench/primary_tradeoff.py` to both sets. Weigh both primaries, all five
  secondaries, memory and CPU under PERFORMANCE-POLICY §2. A credible
  nondelegated loss calls for repair, deferral or a narrower implementation.
  If only the pinned cell is promising, retain just that case for prospective
  production validation. Do not infer off-i9 performance from these masks.
- This is §2c comparative development. The focal contrast is an information
  objective. A useful gain elsewhere still goes to ordinary validation. No
  exploratory cell is itself a production decision. Production needs its own
  authority, parity, independent review where applicable, exact-head CI,
  paired evidence and any remaining transfer and release gates.
