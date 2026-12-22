# `bench-direct-prefault-r2-i9`: does asking for output pages a block at a time pay on the i9?

Claim `whole-output-provisioning`. Written 22 December 2026 and re-pinned the same day, both before any i9 data. This replaces
the registration in #3709 (`bench-direct-prefault-i9`, reviewed at `b670927f`), which can no
longer answer the question: its source pin is 0.5.33, and on 0.5.35 its staging would ask
`pool_workers_here`, now the lent reader's admission rule, where `decode_parallel` asks
`whole_output_workers_here`.

Owner direction, 22 December 2026: change only whether workers request their output pages in
batches; measure the `decode_parallel` call as well as process wall; Wikidata x4, distinct
Wikidata blocks and the existing guardrails; keep output parity and peak RSS in the readback.

## The comparison

| | |
|---|---|
| source | `f90814c81981a79478f63ddde203ea283016a7bf`, the 0.5.35 release candidate; `stage.py` copies it and refuses if the direct route has moved |
| arms | `direct-plain`, `direct-provision`. Both call the public `decode_parallel` in the same binary |
| the one difference | in `Work::Finish`, before a block is copied out, `direct-provision` calls `madvise(MADV_POPULATE_WRITE)` once on the whole pages inside that block's destination. Both arms read the switch. It acts only when the reservation is at least 16 MiB |
| threads | 10, unrestricted, 2 s settle |
| deciding corpora | Wikidata x4 (838.8 MB out, 1 file four times) and 1,200 distinct Wikidata blocks (853.2 MB out) |
| guardrails | text-x8 (switch acts), text and random (below 16 MiB, so the switch must not act), as in #3709 |
| rounds | 16 paired, order alternating by `ab`. Then 16 on the two Wikidata corpora with branches aligned to 32 bytes: reported, never deciding |
| time | `expect=20m`; the queue bound is the recipe's own |

**Why not the pinned distinct corpus.** `bench/wikidata-distinct.json` decodes to 2.67 GB. The
direct route refuses past 1 GiB, so it fills 1 GiB, discards it and decodes everything again on
the stream route (`results/full-distinct-refused.jsonl`: `used_direct` false). The first 1,200
blocks of the same pinned chunks, cut by the same `examples/cut.rs`, stay on the route.

**Every row must prove its arm.** libbzip2's bytes by hash and length; `used_direct` true; no
forced workers; the switch as the arm asks; over 98% of the output's bytes requested in batches
in the switched arm on the three large corpora and none anywhere else; no refused request; one
huge-page policy throughout. Minor faults are recorded but cannot tell the arms apart, because
Linux counts the pages a populate request makes present. Any failure voids the run.

**The pin must be what shipped.** Before the row is queued, `v0.5.35` has to exist and
`git diff f90814c8 v0.5.35` has to show nothing in `src/` or `rust-toolchain.toml`, and in
`Cargo.toml` and `Cargo.lock` nothing but `mibz2`'s own version line (the release bump rewrites it
in both; the pin still says 0.5.34). Otherwise this is re-pinned and reviewed again. The first pin was
`7dd82f53`; the only `src/` change since (#3873) is to the stream decoder's workers at 10 threads.

**Why this branch's queue file lists the recipe.** The workstation admits a commit only if CI's
`ab-recipe-validation` ran the recipe's dry run at that very commit, and it does so only for recipes
the commit's own `bench/workstation-queue.txt` lists. The row here carries no pin and signals
nothing. The row that does is added to master, pinned to the reviewed commit.

## The rule (`score.py`, `test_score.py`)

Ratios are switched over plain, paired by round, geometric mean with a 95% t interval.

1. **SLOWER:** either Wikidata corpus's call-time interval is wholly above 1.
2. **NOT ESTABLISHED:** otherwise, the Wikidata x4 call-time interval reaches 1.
3. **GAIN:** the x4 call-time interval is wholly below 1, and so are the distinct corpus's
   call-time and x4's process-wall intervals; no Wikidata or text loss that the performance
   policy sends to the owner; random no more than 5% slower beyond noise; peak RSS no more than
   1% higher (a fall is reported and does not guard).
4. **GAIN WITH GUARDS:** call time gains on x4 but something in 3 fails. The reasons are listed.

**What is timed.** Call time (`api_s`) is the `decode_parallel` call alone. Process wall (`wall`) is
taken inside the process: reading the input, the call, hashing the output, one `smaps_rollup` read
and freeing the buffers. It leaves out process start and exit. Both arms carry the same extras, so
they pull its ratio towards 1.

**Reported, never judged:** other processes' load during a run (`others_busy`) and the aligned
build, including any loss there. The readback has to state both.

One run. It is not repeated to chase a class; a void run is repeated only for a named, fixed cause.

**What follows.** NOT ESTABLISHED or SLOWER closes the arm. GAIN permits writing a production
candidate, which needs its own B5 review of the `unsafe`, malformed-input and low-memory checks
on the production code, and its own acceptance run. No outcome here changes a default. The
one-thread combination stays parked until this result is read.

Prediction: `PREDICTIONS.md`, part B.

## Checks on the staged arm (VM)

`checks.rs` and `refuse_madvise.c`; output in `results/checks.txt`. They cover this research
binary, not a production candidate.

## The reuse and sequence studies

`reuse_probe.rs`, `reuse_run.py` and `score_reuse.py`; predictions in `PREDICTIONS.md`, part A;
results in `results/reuse.md`, at source `7dd82f53`. `sequence_probe.rs`, `sequence_run.py` and
`score_sequence.py`: part C, results in `results/sequence.md`, at `f90814c8`. Both are VM only and
queue nothing.
