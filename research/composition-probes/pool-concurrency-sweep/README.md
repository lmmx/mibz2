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

## Result (i9, 8 December 2026 11:52Z; read back 12:40Z)

Receipt `receipts/bench-pool-concurrency-sweep/20261208T115234Z-9d445f31fbc9` (exit 0, 13 min of
the 40 expected), bundle `pool-concurrency-sweep/run-20261208T115239Z.tar.gz` on the evidence
branch at 32bd63b9 (sha256 `de01a08c…a035a033`), pin 9d445f31, where Test and Miri passed. The
provenance records the registration and scorer by hash (`7a1edf79…`, `8ee86e39…`); both match
this README and `physical.py` at the pin. Every number below is in `findings.tsv` with its
standing.

**The raw rows are not in the bundle.** `bench/bundle.sh` leaves out files of 50 MB or more, and
this run's `raw_runs.jsonl` (18 arms, traced timelines with each block's byte count) was one of
them; the admission-window bundle's was 26 MB. So the frozen `physical.py score` cannot be rerun
from the archive, as it was for the admission-window receipt. What stands is the scorer's own
output, written on the workstation from a clean checkout at the pin (`score.json`, `outcome.txt`,
no problems recorded). `readback.py` checks that every recorded verdict follows from the recorded
summary under the frozen thresholds; it does. The raw file may still be on the workstation at
`target/pool-concurrency-sweep/run-20261208T115239Z/raw_runs.jsonl`.

**Frozen verdict: VALID. CURVE: CONCURRENCY-RAISES-COST. OPERATING POINT: OUT-OF-RANGE.**

- Six arms held waiting at or below half the default's 2.37 MB (4 to 8 workers at 1 MiB, 8 at
  0.5 MiB), spanning 3.05 to 5.32 active decoders. Through them, per-block decode rises
  **+29.7 [+24.6, +34.8] core-ms per active decoder**.
- No held arm reached the default's 7.10 active decoders (nor within 5% of it), so the
  operating point is not scored. The extrapolation, reported and labelled: the line predicts
  654.5 core-ms at 7.10 against the default's 732.0, an excess of +76.4 [+42.5, +110.3]. Lead 0's
  simple budget is about 605.
- The two nine-worker arms under a byte limit did not hold waiting (1.42 and 1.36 MB) and are
  outside the curve.

| arm | workers / limit | wall ms | paired ratio to default | ms of the 16 moved | DRAM GB | active decoders | MB waiting | decode core-ms (traced) |
|---|---|---|---|---|---|---|---|---|
| `PCa0nL` (default) | 9 / none, window 36 | 100.79 | 1 | 0 | 2.685 | 7.10 | 2.37 | 732.0 |
| `PK4M10Ca0nL` | 4 / 1 MiB | 180.34 | 1.736 [1.659, 1.817] SLOWER | −79.55 | 0.800 | 3.05 | 0.17 | 554.0 |
| `PK5M10Ca0nL` | 5 / 1 MiB | 146.20 | 1.409 [1.348, 1.471] SLOWER | −45.41 | 0.967 | 3.78 | 0.21 | 559.8 |
| `PK6M10Ca0nL` | 6 / 1 MiB | 127.89 | 1.235 [1.179, 1.295] SLOWER | −27.10 | 1.214 | 4.44 | 0.35 | 569.3 |
| `PK7M10Ca0nL` | 7 / 1 MiB | 118.45 | 1.154 [1.084, 1.227] SLOWER | −17.65 | 1.532 | 4.90 | 0.64 | 584.0 |
| `PK8M10Ca0nL` | 8 / 1 MiB | 112.01 | 1.103 [1.053, 1.155] SLOWER | −11.21 | 1.846 | 5.32 | 0.96 | 608.9 |
| `PK8M05Ca0nL` | 8 / 0.5 MiB | 127.45 | 1.282 [1.229, 1.338] SLOWER | −26.66 | 1.731 | 4.76 | 1.06 | 608.5 |
| `PK9M10Ca0nL` | 9 / 1 MiB | 120.16 | 1.145 [1.063, 1.232] SLOWER | −19.37 | 2.163 | 5.56 | 1.42 | 673.1 |
| `PK9M05Ca0nL` | 9 / 0.5 MiB | 137.11 | 1.294 [1.240, 1.349] SLOWER | −36.32 | 2.047 | 4.93 | 1.36 | 680.0 |

Every arm moved less traffic than the default (LESS-TRAFFIC, 0.63 to 2.02 GB) and every arm was
slower. Traced twins ran within 1.04 of their untraced arms (all intervals but two span 1).

**Milliseconds of the 16 moved: none.** A diagnosis moves none, and no arm resolved faster than
the default. The nine-worker byte-limited arms, the descriptive first look at admission counted
in bytes, were 19 and 36 ms slower with 0.52 and 0.64 GB less traffic: fewer bytes again did not
buy wall.

**Where the result puts the cost.** On concurrency's shared footprint, partly: the held curve
says each extra active decoder costs about 30 core-ms per decode even with under 1 MB waiting,
so concurrency alone accounts for roughly 100 of the default's 178 core-ms over the
low-concurrency 554 (the line's 654.5 at 7.10). Whether the remaining ~76 core-ms belongs to
holding finished output or to concurrency beyond the held range (the curve may steepen) is not
decided: the frozen rule declines to score an extrapolation.

What the receipt shows beyond the rule (post-hoc, chosen after reading; `readback.py`):

- **The nine-worker arms cost as much extra as the default, at much lower concurrency.**
  Through a single line on the held arms' medians (+25.2 core-ms per decoder), every held arm
  lies within −13 to +18 core-ms of it, but `PK9M05` (4.93 active, 1.36 MB) lies +85, `PK9M10`
  (5.56 active, 1.42 MB) +62 and the default (7.10, 2.37 MB) +83. At about 4.9 active decoders,
  `PK7M10` (0.64 MB) costs 584 and `PK9M05` (1.36 MB) 680: +96 core-ms at matched concurrency.
  The excess tracks the nine-worker arms, not active decoders.
- **Two things change together there**: nine workers rather than eight or fewer (nine threads'
  scratch resident, though no more decoding at once), and waiting above about 1.3 MB. The sweep
  cannot tell them apart: no eight-worker arm waited that much and no nine-worker arm waited
  less. The eight-worker arms (0.96 and 1.06 MB) sit on the line.
- **The byte limit did not bound mean waiting at nine workers.** 0.5 MiB left 1.36 MB waiting,
  1 MiB 1.42 MB; at eight, 0.5 MiB waited more than 1 MiB (1.06 against 0.96). Blocks already in
  decode land past the limit, as the registration warned. `decoder-composition--pool-byte-admission`
  should expect its limit to set admission, not occupancy.

**The comparison that would settle it.** Test B (`decoder-composition--pool-delivery-delay`):
nine workers at the default window, concurrency held, only how long finished blocks wait varied.
If added waiting at fixed nine-worker concurrency raises per-block decode by tens of core-ms,
the default's ~76 core-ms excess is holding and direct placement (P2) has it to recover; if not,
the cost is the ninth worker's resident footprint or concurrency beyond 5.3, and only a smaller
per-decoder footprint recovers it. A matched eight-against-nine pair at equal active decoders and
equal bytes waiting would separate the ninth worker's resident scratch from waiting directly;
the sweep's byte limit cannot build it, since it does not set occupancy.
