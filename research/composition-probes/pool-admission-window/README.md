# Pool admission window: does waiting set the pool's extra traffic?

Investigation `decoder-composition--pool-admission-window` (lead 0's sole next action; owner,
8 December 2026, 09:37Z). Registered 8 December 2026, **before any timing**. Diagnostic only: no
production path, adoption or release gate changes.

## Question

At the same kernel and clock, the whole-block pool's per-block decode after Huffman reading costs
718.4 summed core-ms against 564.2 in the stream decoder (+27%; +15% at eight workers each), and the
pool moves 2.62 GB per decode against 1.01 (`../oracle-crossing-composition/{timeline,pooltrace,pool8}/`).
Which extra traffic, if any, sets the wall time is not known. Eight workers moved 0.50 GB less than
nine and were no faster (pool8); gating the decode (#2812) and writer-affine recycling (#2807) each
moved more and were slower.

Two explanations are live. **Concurrency:** more blocks being decoded at once contend for the
cache. **Waiting:** finished blocks wait for in-order delivery, and their bytes (and the read-ahead
symbols behind them) are evicted and read back. The pool8 test changed both, since one worker fewer
also meant a window of 32 rather than 36. This probe holds the worker count at nine and varies only
the pool's **admission window**, the number of candidates a worker may start past the block being
delivered (`src/pooled.rs`; default four a worker, 36).

The i9's memory-controller counters see the whole socket. With workers in different phases at
once, they cannot say how many DRAM bytes came from Huffman reading, Open or output, so this probe
never assigns bytes to a phase: it measures reads and writes over the whole decode, and uses the
decoder's own timeline to separate what was going on.

| arm | pool workers | window | timeline |
|---|---|---|---|
| `PCa0nL` | 9 | 36 (default; **the paired control**, pool8's and pooltrace's pool) | off |
| `PW9Ca0nL` | 9 | 9 | off |
| `PW18Ca0nL` | 9 | 18 | off |
| `PW72Ca0nL` | 9 | 72 | off |
| `PCa0nLt`, `PW9Ca0nLt`, `PW18Ca0nLt`, `PW72Ca0nLt` | 9 | as their twins | level 2, with each delivered block's byte count |
| `Ca0nL` | stream: 8 workers, a scanner thread, the calling thread consuming | n/a | off (context only) |

All nine: construction and codes and order supplied, MTF/RLE2 real without the per-byte count,
lent delivery folding every byte, ten requested threads (pool8's cell). The windows are expected
to change how many finished blocks wait; whether they also change how many decoders run at once
is measured, not assumed.

## Implementation

`src/pooled.rs` (research copy, from pool8's 7e477d58): the pool's window becomes a parameter,
`decode_pooled_window(data, threads, workers, window, sink)`; `decode_pooled_with` keeps four a
worker, so the control is unchanged. The library test `false_candidates_stay_exact` now runs
windows 1, one a worker, four a worker and eight a worker. `src/main.rs` is pool8's child with
these arms; traced arms record each delivered block's byte count (into capacity reserved before
the clock) so the scorer can weight waiting by bytes. Every child records its pool window.

Local checks (VM, not evidence of time): the child builds `--locked --release`; an outside check of
`decode_pooled_window` at 1, 2, 4 and 9 workers and windows 1 to 72 reproduced the text exactly and
production's error on a truncated stream (32 cases); scorer tests pass.

## Frozen contract

As pool8: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked --release`, clean
checkout at the ready pin; Wikidata x4 against libbzip2; a fresh process per child;
memory-controller reads and writes and system-wide cycles and reference cycles around the timed
decode, each event idle-corrected by its own idle rate. 12 complete paired rounds, arm order from
`random.Random(20261217 + round)`, per-child timeout 180 s. One attempt; measurement cap 3,000 s.

## Frozen decision rule (`physical.py score`)

**VOID** as pool8, plus a child whose recorded pool window differs from its arm's, a pool arm whose
timed path is not nine workers, and a traced arm whose delivered block sizes are missing or do not
sum to the output.

**Verdict, untraced arms only, each against `PCa0nL`:** the paired 95% wall interval (**FASTER**
wholly below 1, **SLOWER** wholly above, else **WALL-UNRESOLVED**), the milliseconds moved
(control median minus arm median), and the paired memory-controller byte difference (**LESS-TRAFFIC**,
**MORE-TRAFFIC**, **TRAFFIC-UNRESOLVED**, or **TRAFFIC-UNMEASURED**), with reads and writes also
reported apart. `Ca0nL` is reported the same way, for context only.

**Separation (traced arms, nine workers, paired by round).** Per traced decode, time-weighted
means over the timed decode of active decoders (DecodeStart to DecodeEnd), blocks being read
(JobGot to DecodeStart), finished blocks waiting and their decoded bytes (Ready to Taken), and
resident blocks (JobGot to Taken); medians over rounds.
- A window **holds concurrency** if its mean active decoders is within 5% of the default's.
- Among those, a window **varies waiting** if its mean bytes waiting differs from the default's by
  at least 25%.
- **WAITING-MOVES-TRAFFIC** if some window that holds concurrency and varies waiting has its
  untraced traffic difference resolved in the same direction as its change in bytes waiting.
- **WAITING-DOES-NOT-MOVE-TRAFFIC** if there is such a window and none does.
- **UNSEPARATED** otherwise. The outcome then names the comparison that would separate the two:
  concurrency held fixed while only how long finished blocks wait is varied (a delivery delay at
  the default window).

The traced decode's summed core-ms against the default's is reported beside it (the +27% question),
and each traced arm's overhead against its untraced twin. Nothing is assigned to a phase.

**What the readback must name** (owner, 09:37Z): the specific operation a new algorithm could
remove, the evidence for its cost, and the paired test that would show how much time removing it
buys back; or, if the causes do not separate, the comparison that would.

## Running it

Workstation: `just submit bench-pool-admission-window` at the ready pin. Local smoke:
`python3 research/composition-probes/pool-admission-window/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/pool-admission-window/test_physical.py`.

## Result (i9, 8 December 2026 10:09Z; read back 10:45Z)

Receipt `receipts/bench-pool-admission-window/20261208T100908Z-e2791500df3c` (exit 0), bundle
`pool-admission-window/run-20261208T100913Z.tar.gz` on the evidence branch (sha256
`cfd9c8b0…968958`), pin e2791500, where Test (rust, fuzz-smoke, pre-commit, Python, typing) and
Miri have passed. Rescoring the bundle with the frozen `physical.py score` reproduces its
`score.json` exactly. Every number below is in `findings.tsv` with its standing.

**Frozen verdict: VALID, UNSEPARATED.** No window held mean active decoders within 5% of the
default's: the window changed concurrency as well as waiting (active decoders 3.72, 6.35, 7.07
and 6.51 at windows 9, 18, 36 and 72). So the rule licenses neither direct placement (P2) nor the
footprint candidate (P3), and names the comparison that would separate them: concurrency held at
the default window while only how long finished blocks wait is varied (P4, a delivery delay).

| window (9 workers) | wall ms | paired ratio to 36 | ms of the 16 moved | DRAM GB | active decoders | held blocks / MB waiting | decode core-ms (traced) | summed walk ms |
|---|---|---|---|---|---|---|---|---|
| 9 | 153.08 | 1.502 [1.445, 1.561] SLOWER | −53.67 | 0.950 | 3.72 | 3.9 / 0.3 | 563.8 | 337.7 |
| 18 | 98.32 | 0.975 [0.930, 1.022] UNRESOLVED | +1.08 (unresolved) | 1.934 | 6.35 | 7.8 / 0.9 | 627.1 | 386.2 |
| 36 (default) | 99.40 | 1 | 0 | 2.638 | 7.07 | 11.0 / 2.1 | 737.1 | 461.5 |
| 72 | 142.22 | 1.265 [1.116, 1.435] SLOWER | −42.82 | 4.406 | 6.51 | 50.1 / 21.3 | 891.9 | 636.9 |
| stream (context) | 149.57 | 1.470 [1.410, 1.532] | −50.17 | 1.009 | n/a | n/a | n/a | 334.7 |

**Milliseconds of the 16 moved: none with standing.** Window 18's +1.08 ms is a point estimate
inside an interval that spans roughly −2.2 to +7.0 ms; with 0.83 GB [0.63, 1.03] less traffic it
repeats pool8's lesson that fewer bytes need not buy wall.

What the receipt does show (descriptive, not the frozen rule):

- **The pool's per-block excess is a condition, not the kernel.** At window 9 (3.7 decoders,
  0.3 MB waiting) the pool's post-Huffman decode costs 563.8 core-ms, the stream decoder's 564.2,
  and the summed walk falls to 337.7 ms against the stream's 334.7. The +27% returns as
  concurrency and holding return together.
- **At near-equal concurrency, holding more moves traffic and wall (post-hoc pairing, chosen
  after reading).** Windows 18 and 72 run 6.35 and 6.51 active decoders (+2.6%) while bytes
  waiting rise from 0.9 to 21.3 MB: DRAM +2.02 GB [1.40, 2.63], wall ×1.298 [1.148, 1.468],
  decode +265 core-ms, summed walk +251 ms, and the delivering thread busy 127 ms against 25 (it
  folds output that has left the cache). This is the direction the waiting reading predicts, but
  the pair excludes the default window and was not frozen, so it is a lead for P4, not a verdict.

Predictions frozen by other records before this receipt (`readback.py`, labelled as checks on
those records, not on this run's rule):

- `pool-walk-share`: (a) summed walk and DRAM writes move together across windows (Spearman 1.00,
  needed 0.8) **holds**; (b) where writes fall to 0.5 GB or less (window 9, 0.18 GB) the walk's
  excess over 329.9 ms falls by at least half (131.6 to 7.8 ms) **holds**. The walk's inflation
  is set by the conditions that set the traffic.
- `pool-worker-live-set`: DRAM rises monotonically with held blocks (yes; 0.25 and 0.22 GB per
  held block up to the default, 0.045 beyond it). Its refutation test needs two windows inside 5
  to 18 held blocks that differ by 5 or more; there are none (7.8 and 11.0), so it is
  **not tested**.
- `pooltrace-wait-attribution`: its frozen model, applied unchanged to the window arms,
  **neither survives nor is falsified**. It predicts −28.7%, −7.1% and +67.8% decode core-ms at
  windows 9, 18 and 72 against observed −23.4%, −14.8% and +20.9%: window 18 misses the factor of
  two narrowly (2.1x), and window 72 is overpredicted threefold (the log-linear held-count term
  does not saturate; the traffic does). Its falsification pair (18 against 72, held +40 blocks,
  decoders −0.16) changes decode by +262 against a predicted +535 core-ms, more than the quarter
  that would falsify. Its ~10 ms bound on never-hold delivery therefore stands only as an
  unconfirmed estimate.

**What the readback names** (owner, 09:37Z). The operation is holding decoded output across the
in-order delivery wait at the pool's concurrency; its cost is not yet separated from concurrency.
The comparison that would separate them is P4: at the default window and nine workers, delay
delivery of each finished block by a fixed time (for example 0, 0.5, 1 and 2 ms) so that active
decoders stay within 5% while bytes waiting change by 25% or more, paired wall and whole-decode
DRAM beside it. Only that, or P1's per-thread counters, can put a number of the 16 ms on holding.

Reproduce: extract the bundle and `oracle-crossing-timeline/run-20261207T090829Z` (sha256
`cb5c1741…`), then `python3 -I physical.py score RUN` (on the research branch) and
`python3 -I readback.py RUN TIMELINE` (here; uses `../pooltrace-wait-attribution/attribute.py`
and `bench/mtf_fold.py` unchanged).
