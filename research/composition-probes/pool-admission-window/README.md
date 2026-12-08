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
