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
## Results (i9, one attempt; frozen rule)

**Run:** attempt `bench-interval-cut-real-pool-kappa/20261208T135708Z-f613e33a007c` at ready pin
`f613e33a007cf4bb73d9f06bba23ffe0584391e4` (Test and Miri green there before the ready tag),
clean, i9-10900K. Bundle `interval-cut-real-pool-kappa/run-20261208T135713Z.tar.gz` on
`origin/evidence` at `57e63165`, SHA-256
`d4cf3a335c387bb43cedff55741af4c9c512eaa828d92665c64f7f09a8fa1e86`. The bundle's registration
and `physical.py` hashes equal the pinned files, and the pinned scorer re-run on the bundle
reproduces `score.json` byte for byte. Measurement took 260 s, uncapped. All 60 processes valid:
1,724 blocks, every pool candidate a block, 932 Open blocks walked or replayed in every process,
928 substituted in the residual arms, no fallback, paid construction on exactly the 932 replayed
blocks.

**Verdict: VALID. Paid cell CONVERTS (primary), κ = 0.107 [0.098, 0.110], 0.97 of 1/9. Supplied
cell CONVERTS, κ = 0.144 [0.124, 0.149].**

| arm (nine pool workers, 10T) | median wall | GB/s | summed walk | edge copy | Open's construction |
|---|---:|---:|---:|---:|---:|
| `PRL` fully real | 153.69 ms | 5.46 | 504.05 ms | none | 448.49 ms |
| `POc` paid, Open's table | 163.55 ms | 5.13 | 529.51 ms | 49.93 ms | 456.52 ms |
| `PRc` paid, residual table | 153.20 ms | 5.48 | 460.98 ms | 18.55 ms | 471.57 ms |
| `PO` supplied, Open's table | 129.31 ms | 6.49 | 616.86 ms | 76.74 ms | supplied |
| `PR` supplied, residual table | 118.75 ms | 7.06 | 591.46 ms | 25.26 ms | supplied |

No arm reached 83.88 ms in any round.

The three quantities, residual minus Open's table, paired over 12 rounds:

| quantity | paid cell (`PRc` − `POc`) | supplied cell (`PR` − `PO`) |
|---|---:|---:|
| 1. consumer saving: summed walk | 70.51 ms (75.7 µs per Open block) | 24.97 ms (26.8 µs) |
| 1. consumer saving: summed walk + copy | 101.52 ms | 76.63 ms |
| 2. wall saving (mean, 95% interval) | 10.52 ms [9.91, 11.13], 12 of 12 rounds | 10.45 ms [9.48, 11.42], 12 of 12 |
| 2. κ | **0.107** [0.098, 0.110] | **0.144** [0.124, 0.149] |
| 2. paired wall ratio | 0.9357 [0.9322, 0.9393] | 0.9192 [0.9118, 0.9266] |
| 3. contention: Open's identical construction | **+15.22 ms** [13.84, 16.61] | not run |
| 3. contention: other process CPU (scan, MTF, RLE1, CRC, delivery) | **+9.96 ms** [4.82, 15.11] | +6.29 ms [0.04, 12.53] |

Diagnostics: replaying Open's own table costs the paid pool 6.4% against the real path
(`POc/PRL` 1.0644 [1.0593, 1.0696]), mostly the 49.9 ms of summed edge copy that a real
construction does not pay. Supplying construction saves 15.9% (`PO/PRL` 0.8411 [0.8369,
0.8454]). Open's construction is about 481 µs per Open block in `PRL` and 490 µs in `POc`.

### Reading (not part of the verdict)

1. **In the fully real pool the walk is on the critical path.** A summed worker saving reaches
   the wall at κ ≈ 0.107, almost exactly the 1/9 that nine saturated workers predict. That is
   about ten times the stream decoder's 0.011 and matches the stream decoder with scanning ideal
   (0.098 to 0.121). Removing the serial scanner turns the walk-side consequence into wall time,
   as the exchange-rate record predicted ("S before the walk").
2. **κ belongs to the cell.** With construction supplied the pool converts at 0.144, above 1/9:
   the wall saving there (10.45 ms) is nearly the paid cell's, from a smaller walk saving. So the
   ratio says how the stage balance spreads a saving, not a property of the residual table.
3. **The consumer saving is smaller in the pool than in the stream decoder.** With construction
   paid the residual saves 75.7 µs of walk per Open block, half the 151.2 µs measured in the
   stream decoder (#2644), and with construction supplied only 26.8 µs. Under nine workers'
   contention the residual's walk does not keep its isolated advantage: a first, single-point
   reading of draft A's question in the direction of ADVANTAGE-VANISHES, not its sweep.
4. **The residual makes the other work dearer.** The identical Open construction costs 15.2 ms
   more summed (+3.3%) beside the residual's walk, and the rest of the process about 10 ms more.
   Both intervals exclude zero in the paid cell. The residual's larger dictionary (#2855: about
   7 times the spelling, more `LONG` copies) is the likely competitor for cache; this run does
   not locate it. Net of contention, the paid cell's 101.5 ms consumer saving buys about 76 ms
   of summed worker time.
5. **What the builder is worth here.** The paid cell is the one a builder would run in, with one
   difference: it pays Open's construction (about 481 µs a block), while the builder must fit
   builder plus Open's construction on D within C0 + g. A builder that exactly met C0 and
   reproduced this cell's walk saving (70.5 ms, no copy, since a real builder writes its table
   in place) would be worth about 0.107 × 70.5 ≈ 7.6 ms of wall, less about 0.107 × 25 ≈ 2.7 ms
   if the contention persists: about **5 ms**, roughly 3% of 153.7 ms, against about 0.8 ms in
   the stream decoder. Each microsecond per block saved over C0 adds about 0.107 × 932 ≈ 0.1 ms.
   This is idealised arithmetic, not a measurement.

### Next step (exact handoff)

- `interval-cut-wavefront-builder`: price it in the pool cell with κ ≈ 0.107, not the stream
  decoder's 0.011, and with the pool's walk saving of about 75.7 µs per block rather than
  151.2 µs. Its wall value at break-even with C0 is about 5 ms on Wikidata x4. Its frozen report
  should carry the contention term: the residual's cost to concurrent work, about +27 µs per
  Open block.
- Draft A proper: the same harness swept over 4 to 9 workers against measured active decoders
  would say whether the walk advantage shrinks with concurrency (ADVANTAGE-VANISHES) or is a
  fixed pool effect. It needs only a worker argument in the harness.
