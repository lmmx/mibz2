# Pool concurrency sweep: what do more active decoders cost when little waits?

Investigation `decoder-composition--pool-concurrency-sweep`, lead 0's discriminating test A
(`frontier/claims/decoder-composition.toml`, steering of 8 December 2026 in
`docs/journal/2026-12-08-admission-window-reading-and-steering.md`). Registered 8 December 2026,
**before any timing on the i9**. Diagnostic only: no production path, adoption or release gate
changes. Test B (a delivery delay at fixed concurrency) is a separate investigation; nothing here
waits on it or substitutes for it.

## Question

The admission-window receipt (`../pool-admission-window/`, VALID, UNSEPARATED) moved the pool's
concurrency and its waiting together. At window 9 the pool ran 3.72 active decoders with 0.3 MB
waiting and spent 563.8 core-ms in post-Huffman decode, the stream decoder's 564.2; at the default
window it ran 7.07 with 2.1 MB waiting and spent 737.1. The +27% may be the cost of more decoders
sharing the cache, of finished blocks waiting, or both; the post-run analysis could not split them
at the operating point.

This probe varies concurrency while an admission limit counted in **decoded bytes waiting** keeps
waiting small, and asks two things:

1. **The curve.** How does per-block decode cost (summed core-ms from each block's DecodeStart to
   DecodeEnd) rise with mean active decoders when waiting is held small?
2. **The operating point.** At the default pool's own concurrency, does the default cost more than
   that small-waiting curve predicts? The excess is what waiting adds at the operating point;
   none means concurrency accounts for the default's cost.

The answer prices the two remedies lead 0 holds: if waiting adds cost at the operating point, a
pool that holds less (direct placement, byte admission) has that much to recover; if the curve
alone accounts for it, the cost is in the decoders' shared footprint (the Open walk's working set
and miss pattern under contention) and only a smaller footprint recovers it.

## Arms

All arms: the admission-window probe's pool cell (construction and codes and
order supplied, MTF/RLE2 real without the per-byte count, lent delivery folding every byte, ten
requested threads, Wikidata x4). Every arm runs untraced and traced (`t` suffix; level-2 timeline
with each delivered block's byte count).

| arm | pool workers (the cap on active decoders) | window | admission limit (decoded bytes waiting) | finder stripes |
|---|---|---|---|---|
| `PCa0nL` (**the control**, the default pool; the admission-window probe's control) | 9 | 36 | none | 9 |
| `PK4M10Ca0nL` … `PK9M10Ca0nL` | 4, 5, 6, 7, 8, 9 | 72 | 1 MiB | 9 |
| `PK8M05Ca0nL`, `PK9M05Ca0nL` | 8, 9 | 72 | 0.5 MiB | 9 |

**Why the worker count is the cap.** A decode-slot semaphore at nine workers would rotate the
decoders through nine threads' scratch (OpenCells, scan scratch, symbol buffers) and, if it gated
only the post-Huffman decode, would hold read-ahead symbols while waiting for a slot, the
confound that stopped the staggered pool (`decoder-composition--staggered-phase-pool`, #2812).
`k` workers decode at most `k` blocks at once on `k` threads' own scratch. Mean active decoders
is measured, not assumed: the limit can hold workers back.

**Why a byte limit and a wide window.** Wikidata x4's block sizes are very uneven (792 of its 1,724
blocks carry 35,568 bytes in all), so a window counted in blocks admits very different amounts of
waiting output. Here a worker may start a candidate past the block being delivered only while
fewer than the limit's decoded bytes of finished blocks wait (the block being delivered always
starts); the window of 72 candidates is wide enough that the bytes, not the window, hold the
workers back. Blocks already being decoded may still land past the limit, so waiting is measured,
not assumed. The 0.5 MiB arms at eight and nine workers are there in case 1 MiB lets the top of the
sweep wait too much to count as held.

**Why the finder runs on nine stripes throughout.** The candidate finder runs inside the clock; it
uses `threads - 1` stripes in every arm so that discovery does not change with the cap.

## Implementation

`src/pooled.rs` (research copy, from the admission-window probe's e2791500): the pool keeps a count
of the decoded bytes of finished results the chain has not taken; `decode_pooled_admit(data,
threads, workers, window, byte_limit, sink)` adds the byte limit and runs the finder on `threads -
1` stripes. With no limit the admission test is the window alone, as before
(`decode_pooled_with` and `decode_pooled_window` unchanged in behaviour). The library test
`false_candidates_stay_exact` now also runs byte limits of one byte, 50,000, 300,000 and none at
1, 2 and 4 workers and every window it ran before, with false magics every 97th bit, against the
exact text and against production's error on a truncated stream. `src/main.rs` is the
admission-window child with these arms; every child records its pool workers, window and byte
limit.

Local checks (a four-core VM; not evidence of time): the pool's library tests pass; the child
builds `--locked --release`; `physical.py run --smoke` runs every arm and scores; the scorer tests
pass. One VM look at the traced control and three sweep arms on Wikidata x4 at ten requested
threads confirmed the counters and the byte-weighted waiting are read; on four cores ten threads
are oversubscribed (the delivering thread is descheduled, so the byte limit throttled nine workers
to about one active decoder), so those values say nothing about the i9 and chose nothing here
beyond confirming the mechanics.

## Frozen contract

As the admission-window probe: i9-10900K, baseline codegen environment, Rust 1.99.1, `--locked
--release`, clean checkout at the ready pin; Wikidata x4 against libbzip2; a fresh process per
child; memory-controller reads and writes and system-wide cycles and reference cycles around the
timed decode, each event idle-corrected by its own idle rate. 12 complete paired rounds, arm order
from `random.Random(20261208 + round)`, per-child timeout 180 s. One attempt; measurement cap
3,000 s.

## Frozen decision rule (`physical.py score`)

**VOID** as the admission-window probe (failed child, wrong output, incomplete grid, timeline
incomplete, pool counters missing, temperature, plan), plus a child whose recorded pool workers,
window or byte limit differs from its arm's, a timed path that is not its arm's worker count, and
a traced arm whose delivered block sizes are missing or do not sum to the output. No stream arm.

**Measures (traced arms, per round).** As the admission-window probe: time-weighted means over the
timed decode of active decoders (DecodeStart to DecodeEnd) and of finished blocks' decoded bytes
waiting (Ready to Taken), and decode core-ms (the summed DecodeStart-to-DecodeEnd time).

**Held arms.** A sweep arm **holds waiting small** if its median mean bytes waiting is at most half
the traced control's median. Fewer than four held arms: **INCONCLUSIVE-WAITING-NOT-HELD**. Held
arms whose median active decoders span less than 2.0: **INCONCLUSIVE-CONCURRENCY-NOT-VARIED**.
Neither scores the operating point.

**The curve.** In each round, the least-squares line of decode core-ms on mean active decoders
through the held arms gives a slope; over the 12 rounds, its mean and two-sided 95% t-interval.
- **CONCURRENCY-RAISES-COST** if the interval lies wholly above zero;
- **CONCURRENCY-DOES-NOT-RAISE-COST** if it lies wholly below 10 core-ms per active decoder;
- **SLOPE-UNRESOLVED** otherwise.

**The operating point.** In each round, the excess is the traced control's decode core-ms minus
that round's line at the control's mean active decoders; over the rounds, its mean and 95%
t-interval, against a margin of 5% of the control's median decode core-ms.
- **OUT-OF-RANGE** (not scored) if the control's median active decoders lie below the held arms'
  lowest median or more than 5% above their highest; the extrapolation is reported, labelled;
- **WAITING-ADDS-COST** if the interval lies wholly above the margin;
- **CONCURRENCY-ACCOUNTS** if it lies wholly within the margin either side;
- **SWEEP-COSTS-MORE** if it lies wholly below minus the margin;
- **SPLIT-UNRESOLVED** otherwise.

**Wall and traffic (untraced arms, each against `PCa0nL`).** As the admission-window probe: the
paired 95% wall interval (**FASTER**, **SLOWER**, **WALL-UNRESOLVED**), the milliseconds moved
(control median minus arm median) and the paired memory-controller byte difference
(**LESS-TRAFFIC**, **MORE-TRAFFIC**, **TRAFFIC-UNRESOLVED**, **TRAFFIC-UNMEASURED**), reads and
writes also apart. Arms with fewer than nine workers are expected to be slower; they are reported,
not scored as interventions. `PK9M10Ca0nL` and `PK9M05Ca0nL` (nine workers with admission counted
in bytes) are reported the same way: a descriptive first look at lead 0's byte-admission
candidate, not its test, which needs its own registration.

Reported beside the verdicts, scoring nothing: each traced arm's overhead against its untraced
twin; the line's prediction at the control's concurrency against lead 0's simple work budget of
about 605 core-ms with nine busy workers; each arm's blocks waiting and peak bytes waiting.

**What the readback must name** (owner, 8 December 09:37Z): the milliseconds of the 16 moved, with
standing (a diagnosis moves none unless an arm resolves faster than the default); the operation
the result puts the cost on (concurrency's shared footprint, or holding finished output), the
evidence for its cost in core-ms, and the paired test that would show how much time removing it
buys back; or, if the result is inconclusive or out of range, the comparison that would settle it.

## Running it

Workstation: `just submit bench-pool-concurrency-sweep` at the ready pin. Local smoke:
`python3 research/composition-probes/pool-concurrency-sweep/physical.py run DIR --smoke`.
Tests: `python3 -m pytest research/composition-probes/pool-concurrency-sweep/test_physical.py`.
