# u9-u10-i9-transfer: frozen protocol

Investigation `decoder-composition--u9-u10-i9-transfer` (programme `decoder-composition`),
drawing on `decoder-composition--zero-memset-clamped-direct-open` (#2499, merged at
`babf9f2eeb`). Frozen 4 December 2026 before any physical data. Any change to the arms,
corpora, thread grid, rounds or rules below is a new experiment with its own registration.

## Question

#2499 measured its U10 (`U10_ovl_clamped_aos4_L16`) and U9 (`U9_ovl_clamped_aos6_L16`)
complete decoders on a 2-vCPU SSE2 VM: U10 0.897x of #2487's C4 at 1T (369.7 MB/s,
`+42.9%` over the shipped decoder), U9 0.869x of C2 at `par2`, the lowest Open heap of its
16 arms (1,725.8 KiB), and the `text` regression of #2485/#2487 cured by header routing.
Its `par2` cell gave the probe two workers *plus* its calling thread, and its shipped arm
the public argument 2. Nothing is known about Comet Lake's 20 MiB shared L3, 10 cores and
SMT siblings.

**On the physical i9-10900K, does U10 (and U9) beat shipped default decoding in elapsed
wall at equal total-thread budgets across 1 to 20 threads, with full-output parity, an A/A
control, text and runs guards and peak RSS; and at which budget does the VM gain stop
transferring?**

The question is comparative development, not adoption: no verdict here changes a default,
admits a production port or reaches C6. Its result names the next justified step.

## Pre-physical liveness repair (before any data)

Wiring the probe into the harness exposed a lost wakeup in #2499's pool
(`src/pool.rs`, `take_job`): with more workers than its eight in-flight slots, workers park
on the slot cap and each recycle wakes one (`notify_one`); once the last job is taken nothing
wakes the rest, so the caller's `join` waits forever. On this VM, U10 with 12, 14, 16 and 17
workers hung on Wikidata in four of six tries (11 and 13 finished; gdb's attach wakes the
parked workers spuriously, which then finish). #2499 measured at most two workers and could
not meet it; on the i9 it would hang a batch at T >= 10. The candidate builds the arms from
this investigation's copy of #2499's probe (`probe/`, from `babf9f2eeb`; package renamed
`u9-u10-probe`, `main.rs` and data left behind) whose only source change wakes every parked
worker when the last job is taken (`notify_all`). Decoding, routing, construction, emission
and the in-flight and SegGate caps are unchanged; the original record is untouched.

## Arms (examples/ab.rs on `bench/u9-u10-transfer`)

Every arm is one process decoding one file from disk to its full output, hashed in the
harness (64-bit over every byte; ab rejects a grid whose outputs differ), timed from open to
last byte, with CPU (`getrusage`) and peak RSS. At ab thread count T:

| arm | decoder | constructed threads |
|---|---|---|
| `mibz2-b3` | shipped `BzReader::parallel(T - 3)`; `BzReader::new` below 4 | `<= T` (workers or the i9's trimmed cell, scanner, feeder, caller) |
| `mibz2-b3-aa` | identical to `mibz2-b3` (A/A) | same |
| `zmcd-u10-b1` | U10, the probe's header-routed L3-bounded pool, `T - 1` workers; sequential at 1 | `T` (workers + caller) |
| `zmcd-u9-b1` | U9, likewise | `T` |
| `mibz2` | shipped `BzReader::parallel(T)` (the public argument) | `T + 3` |
| `zmcd-u10` | U10 with `T` workers (#2499's own accounting); sequential at 1 | `T + 1` (1 at T = 1) |

The equal-total-thread accounting is #2453's registered convention (the research pool
reserves its calling/output thread, the shipped reader its feeder, scanner and caller). The
probe arms pay reading the file whole, the serial magic scan, header routing, construction,
fallback, every CRC, ordered emission and worker lifecycle. `mibz2`/`zmcd-u10` are the co-primary worker-matched accounting (Scoring).

## Panels (three single-corpus cooperative recipes, one ready pin)

`bench/coop_measure.verify_grid` admits one output hash a plan, so each corpus is its own
registration: `bench-u9u10-wiki` (pinned `corpora/wikidata.bz2`, 12 streams, 431 blocks,
`82f65ace...`), `bench-u9u10-text` (`ab gen` scale-4 text, `dfdb0c7c...`), and
`bench-u9u10-runs` (`ab gen` scale-4 runs, `af3be4d1...`), the latter two pinned in-tree at
`research/composition-probes/u9-u10-i9-transfer/corpora/`. Each: threads
`1, 4, 6, 8, 10, 12, 16, 20`; 3 batches of 4 paired global rounds (12 rounds, one full
rotate-and-reverse cycle of the six arms) after one discarded warmup round a batch;
unpinned, `--settle 0`, 100 ms pre-spin, sysfs state recorded; a 60 s settle before each
batch; harness built at the pin by `cargo build --release --example ab --locked`; regime
keys as the cooperative demonstration's. Budgets: Wikidata 600 s a batch, 1,800 s total;
each guard 400 s a batch, 1,200 s total; investigation ceiling 7,200 s of measured effort.

## Scoring (fixed before data)

For a pair (X against R) at corpus and T: the per-round wall ratio `X/R`, paired by global
round; the geometric mean (GM) and its 95% interval over the 12 rounds (t on log ratios, as
`bench/coop_decoder.py`'s `geo_ci`). Peak RSS: the ratio of medians. Only grids that
`verify_grid` accepts are read; partial batches are never evidence.

**Validity (per corpus, every T):** the A/A pair `mibz2-b3-aa / mibz2-b3` has GM in
`[0.98, 1.02]` and its interval contains 1.00; and the reference's wall IQR/median is at
most 20%. A T that fails is INVALID and gives no verdict; if Wikidata fails at more than two
T values, the whole panel is INVALID.

**Two accountings, both primary (Wikidata, each valid T).** The thread-budget pair
`zmcd-u10-b1 / mibz2-b3` counts constructed threads. Unpinned on the i9, however, the shipped
reader's scanner and feeder are mostly idle: at T = 4, 6, 8, 10 and 12 it decodes on 1, 3, 5, 7 and 9
workers (eager to 6, lazy from 8; `plan_with`, `unpinned_cell`), against the probe's 3, 5, 7, 9 and
11. At 16 and 20 it decodes on 8 trimmed workers, against the probe's 15 and 19, which its 8-slot
in-flight cap reduces to at most 8 active. So the budget pair alone can favour the probe by two
workers. The public-argument pair `zmcd-u10 / mibz2` matches decode workers wherever the shipped
policy does not trim (T < 10), and shows the shipped policy's own choice where it does. A cell
counts only when both accountings agree:
- `TRANSFERS(T)`: both pairs' interval upper bounds below 0.98;
- `HARM(T)`: both pairs' interval lower bounds above 1.02;
- otherwise `NEUTRAL(T)`. Each pair's statistics are reported regardless. At T = 1 the two pairs
  are the same comparison: sequential against sequential.

**Guards (text and runs, each valid T):** `GUARD-HARM(T)` when either pair's interval lower
bound is above 1.03. A guard panel with more than two invalid T is `GUARD-UNKNOWN`.

**Memory:** `RSS-HARM(T)` when the Wikidata peak-RSS ratio of the budget pair is above 1.05 at
T >= 8. The probe arms' RSS includes the whole compressed file (about 12 MB), as charged.

**Verdict (U10):**
- `TRANSFERS-BROAD`: TRANSFERS at 1, 8 and 10; no GUARD-HARM and no GUARD-UNKNOWN; no RSS-HARM.
- `TRANSFERS-SCOPED`: TRANSFERS at one or more T, but not BROAD. The record names every
  TRANSFERS T and the crossover: the smallest T >= 4 such that neither it nor any larger T
  transfers (an INVALID T counts as not transferring; none if 20 transfers). It also names each
  GUARD-HARM, GUARD-UNKNOWN and RSS-HARM.
- `DOES-NOT-TRANSFER`: no T transfers.
- `INVALID`: as above.

Only bundles that `bench/cooperative.py verify` accepted are scored: registration identity,
complete grid, no overrun, then `verify_grid`.

**Descriptive only (no verdict):** U9 against U10 and against `mibz2-b3`; CPU-seconds
ratios; the shipped decoder's plan at each T. The probe arms' per-thread CPU and observed
thread counts are unreliable, because the harness takes its last sample after the probe's
workers have joined. Process CPU (`getrusage`) is exact.

## Variants (evidence-informed, within the 7,200 s ceiling)

Decided from the returned evidence, each a new registration on this investigation: e.g. a
worker cap or in-flight cap for U10 at high T if it transfers below a crossover; a
public-argument-matched rerun if the accounting itself decides the sign; a confirmation at
the strongest T if a single cell carries the result. No unchanged retry of a failed rule.

## Exactness

Before registration (this VM, `AB_SHA256=1`, untimed): every arm's full SHA-256 at 1, 4, 8,
10 and 20 threads on Wikidata, text and runs equals the registered decoded digests, and the
truncated and bit-flipped Wikidata inputs are rejected by every arm (record in
`README.md`). The probe is `#![forbid(unsafe_code)]`; the candidate adds no unsafe code and
changes no `src/` file. Liveness: repeated decodes at 12, 16 and 20 threads of every probe
arm on all three corpora finish (count in `README.md`). Malformed-input `ErrorKind` parity is not a property of this
research decoder and is not claimed.
