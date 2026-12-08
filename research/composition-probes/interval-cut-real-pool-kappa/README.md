# κ in the fully real pool: the interval-cut consumer inside PRL

- **Investigation:** `decoder-composition--interval-cut-real-pool-kappa`
- **Mechanism:** `interval-cut-table-in-real-pool`
- **Asked for by:** [the level-one builder candidate](../../../docs/journal/2026-12-08-level-one-builder-candidate.md)
  ("the deciding number is κ in the fully real pool. Measure it with the interval-cut consumer,
  using prebuilt tables, inside PRL, before the builder's i9 arm"), and draft A of
  [harnessing the convergence](../../../docs/journal/2026-12-08-harnessing-the-convergence.md) in
  its corrected form (#2850): both tables through the real four-lane walk, construction supplied
  and matched, codes and order not supplied.
- **Draws on:** the i9 consumer replication (`research/synthesis/interval-cut-consumer-i9/`,
  `g` = 151.2 µs per block, κ ≈ 0.01 in the stream decoder), the exchange rate
  (`research/synthesis/walk-oracle-exchange-rate/`, κ ≈ 0.1 with scanning ideal), and the fully
  paid pool (#2875: PRL 159.82 ms on its pin, PSHL 151.92 ms on v0.5.24).
- **Recipe:** `just bench-interval-cut-real-pool-kappa` (`physical.sh`). Purpose: mechanism.
  Diagnostic only, with no production change, adoption or release gate.

---

## Frozen registration (written before any i9 timing)

### 1. Question

In the stream decoder the scanner holds the clock, so the residual table's 127 ms of summed walk
saving reached the wall at κ ≈ 0.01 (1.3 ms). The fully real pool has no serial scanner: nine
workers each find, read and decode whole blocks. If the pool is worker-bound, a summed worker
saving should reach the wall at up to 1/9 ≈ 0.111. **How much of the residual table's summed walk
saving reaches the wall in the fully real pool (κ), with Open's construction paid in both arms
(the workload a builder would actually run in), and with it supplied?** κ prices the builder
(`interval-cut-wavefront-builder`) in wall time before its i9 arm.

κ belongs to a cell, κ(architecture, representation, concurrency, stage balance), not to the
representation (routing and spelling journal, 13:06Z): this run measures it in one cell, the
pool at nine workers on today's decoder. Following that entry, three quantities are reported
separately for each pair of tables:

1. **the consumer saving**: summed worker walk (and walk plus edge copy) saved by the residual;
2. **the wall conversion**: κ, the verdict below;
3. **the contention difference**: whether the residual table changes the cost of the work that
   is identical in both arms, done by the same and the other concurrent workers. It is read as
   the paired difference in Open's paid construction time (identical work in `POc` and `PRc`)
   and in process CPU outside the walk, copy and construction (scanning, MTF/RLE2, RLE1, CRC,
   delivery: identical work in every replayed arm). Negative means the residual makes the other
   work cheaper.

### 2. Arms (one fresh process each; all the pool)

Every arm runs `mibz2::pooled::decode_pooled_with` with 10 requested threads: nine workers and
the calling thread verifying the chain and delivering, every byte folded by reference (the fully
paid run's consumer and lent contract). Scanning, MTF/RLE2, codes and order (Open's four-lane walk
discovering its own), RLE1 and CRC are real in every arm.

| arm | Open's construction | table the walk reads |
|---|---|---|
| `PRL` | real, its own tables used (the fully real pool) | Open's own, as constructed |
| `POc` | **paid**: run for real on every Open block, result discarded | Open's own, prebuilt |
| `PRc` | **paid**, as `POc` | the residual of `fixed:GF:1:4`, prebuilt |
| `PO` | supplied (not run) | Open's own, prebuilt |
| `PR` | supplied | the residual, prebuilt |

**Labelling.** `POc`, `PRc`, `PO` and `PR` are **construction-oracle variants of the fully real
pool**, not fully paid measurements: their tables were built before the clock. `PRL` is the only
fully paid arm.

The residual builder is the emitter consumer harness's `residual()`, copied verbatim into
`harness/src/main.rs` (`test_physical.py` checks the copy). Prebuilt tables are recorded in an
untimed Record pass on the pool itself and replayed through the shipped walk, as in #2644, with
the same per-block scratch copy of `edges` (reported, and charged as in the exchange-rate record).
"Paid" replay (`construction::set_paid`, research only, `ideal-construction`) runs Open's real
`construct_capped` on the block first, into the worker's own kernel and output buffer exactly as
the real path does, then walks the recorded table. So both paid arms carry the fully real
construction load and its cache footprint, and differ only in the table walked.

Source on the research branch (the ready pin), never on master: `src/pooled.rs` binds the
candidate's rank as the oracle block index under the ideal features (as the pool8 pin did);
`src/open.rs` and `src/ideal/construction.rs` add paid replay. Without the ideal features the
decoder is unchanged.

### 3. Cell and schedule

- **Host:** i9-10900K (`check_host`, strict), baseline x86-64 codegen with no `RUSTFLAGS`
  (`check_baseline_env`), Rust 1.99.1, `--locked --release` with the harness's own profile (fat
  LTO, one codegen unit), clean checkout at the ready pin.
- **Corpus:** Wikidata x4, compressed SHA-256 verified, 838,800,784 decoded bytes by libbzip2.
- **Threads:** 10 requested (nine pool workers), unpinned.
- **Schedule:** 12 rounds; each round runs every arm once, in `random.Random(20261208 + round)`
  order. Each process records (or, for `PRL`, makes a real first pass), checks the timed
  configuration's output hash in an untimed pass, proves the pool's candidates are exactly the
  block starts, then times 3 decodes and prints one JSON line per rep. Per-child timeout 300 s;
  measurement cap 2,400 s (a capped run is VOID).

### 4. VOID checks (frozen)

The attempt is VOID, with no verdict, if:

- the grid is incomplete, a child fails or times out, or does not print exactly 3 rep lines;
- any pass's output differs from libbzip2's (the child asserts the record and check hashes and
  that every timed fold equals the check pass's), or the pool's candidates are not exactly the
  block starts;
- in a replayed arm, any rep has `replay_fallback ≠ 0`, `check_replay_fallback ≠ 0`,
  `replay_lanes = 0`, or `replay_lanes`, `check_replay_lanes` and `record_admitted` not all
  equal, or any replayed block missed the store and was walked for real;
- in a paid arm, Open's construction did not run on exactly the replayed blocks (timed and
  check passes); in a supplied arm, it ran at all;
- in `PRL`, any block was replayed, or the timed pass's Open blocks differ from its first pass's;
- Open's admitted blocks, walked blocks or block count differ between any processes;
- an Open-table arm substituted any block, or a residual arm substituted fewer than 90% of
  `record_admitted`.

### 5. Decision rule

Per process, each quantity is the median over its 3 reps: wall, and `T` = summed worker walk
plus edge copy (the exchange-rate record's total; `PRL` has no copy). For each cell (paid:
`POc` against `PRc`; supplied: `PO` against `PR`), per round, ΔW = wall(Open table) − wall
(residual) and ΔT likewise. Then κ = median ΔW / median ΔT, and its interval is the 95%
t-interval of the mean ΔW divided by median ΔT. With W = 9 workers:

- **NO-WALK-SAVING** if median ΔT ≤ 0 (κ undefined);
- **REVERSES** if the ΔW interval lies wholly below 0;
- **MASKED** if it contains 0;
- **CONVERTS** if it lies wholly above 0 and κ ≥ 0.75 / W (0.083);
- **PARTIAL** otherwise (wholly above 0, κ below 0.083).

The **primary verdict is the paid cell**; the supplied cell is secondary. Applied once.

### 6. Reported, never a verdict

Every arm's median wall, GB/s, rounds at or under 83.88 ms, summed walk, edge copy, construction
time (C per block in the paid arms and in `PRL`), process CPU and package temperature; per cell
the wall and walk savings, rounds in which the residual is faster, the paired wall ratio with its
95% interval, κ as a share of 1/W, and the walk saving per block (compare `g` = 151.2 µs in the
stream decoder); `POc/PRL` (what replaying Open's own table costs against the real path) and
`PO/PRL` (what supplying construction gains); the contention differences of §1, per cell, with
their 95% t-intervals (process CPU is read from `/proc/self/stat` per rep, in 10 ms clock ticks); the reference κ values 0.011 (stream, real
scanning) and 0.098 to 0.121 (stream, scanning ideal).

### 7. Standing and scope

One machine, one concurrency (nine workers), one corpus. Paid replay stands in for a builder by
Open's own construction cost and footprint (C0 per block), not by the builder's (which must fit
C0 + g); the residual arm's construction is therefore Open's, not the residual's D. κ here is
a ratio of medians of summed worker time across arms in the same rounds, not a marginal rate.
Draft A's sweep over 4 to 9 workers against measured active decoders is not part of this run.

### 8. Budget

One attempt: 60 processes, each a record pass (the residual builder is a reference
implementation, not fast), a check pass and 3 timed decodes; expected about 15 to 25 minutes
including the build and corpus. No repeat chases a verdict; a VOID attempt is diagnosed before
any new registration.

### 9. Running it

Workstation: `just submit bench-interval-cut-real-pool-kappa` at the ready pin (branch
`research/interval-cut-real-pool-kappa`). Local smoke (8 threads, one round, dirty checkout
allowed, never evidence): `python3 research/composition-probes/interval-cut-real-pool-kappa/physical.py
run DIR --smoke`. Scorer tests: `python3 -m pytest
research/composition-probes/interval-cut-real-pool-kappa/test_physical.py`.

---

<!-- RESULTS BELOW -->
