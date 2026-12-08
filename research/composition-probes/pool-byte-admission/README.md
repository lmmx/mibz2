# Pool byte admission: admission bounded by bytes rather than blocks

Investigation `decoder-composition--pool-byte-admission` (lead 0's second algorithm candidate;
steering in `docs/journal/2026-12-08-admission-window-reading-and-steering.md`, integrated into
lead 0 by #2834). Registered 8 December 2026, **before any timing**. Research only: no production
path, adoption or release gate changes. Branch-only research does not alter production acceptance.

## Question

At nine workers, does a pool admission rule bounded by bytes (finished output held for in-order
delivery, under a generous block ceiling) rather than by the 36-block window keep mean active
decoders at or above the default's while holding bytes waiting small, and does it move the pool's
wall time and DRAM bytes on Wikidata x4 against the 36-block default?

## Why this candidate

The admission-window receipt (`receipts/bench-pool-admission-window/20261208T100908Z-e2791500df3c`,
evidence 90311cd3) was **UNSEPARATED**; everything below is post-run reading, not a verdict.
Block counts are a poor measure of what waits: 792 of Wikidata x4's 1,724 blocks carry 35,568
bytes in all (`../pool-output-writeback-bounds/blocks_x4.tsv`). Window 72 held 21.3 MB waiting
(beyond the i9's 20 MB L3) at nearly window 18's concurrency (6.51 against 6.35 active decoders),
with decode cost 892 against 627 core-ms. Window 18 held 0.9 MB but bought that by idling decoders
and was not faster. A window counted in blocks couples the two: it cannot let workers run ahead
over small blocks without also letting large finished blocks pile up behind a slow head of line.
An admission rule counted in bytes separates them. The production stream decoder already pairs its
window with a ready-bytes cap (`src/parallel.rs`, `READY_BYTES` = 12 MiB with a floor of `k + 2`);
the pool has none.

## The rule (`src/pooled.rs`, `decode_pooled_bytes`)

Let `base` be the candidate the chain is delivering and `held` the decoded bytes finished and not
yet taken (results at or past `base`). A worker may start candidate `i` unless

    i >= base + window   or   (i >= base + floor  and  held >= budget)

`window` is a ceiling in candidates, `floor` (at least one) candidates past the base are always
admitted, so the chain never waits on a refusal and nine workers always have the next nine blocks.
`held` rises when a worker stores a result at or past the base and falls when the chain takes or
passes it; a take that lowers `held` without moving the base wakes refused workers. With
`budget = usize::MAX` the rule is the existing window and `held` is not kept, so the control is
the unchanged path (`decode_pooled_window`). Bytes waiting are bounded by about
`budget + (floor - 1 + workers) × block size` (overshoot: each admitted worker may finish one more).

Exactness: the library test `false_candidates_stay_exact` now also runs byte admission at budgets
0, 1, 50,000, 1 MiB and none, floors one and one a worker, a ceiling of eight a worker, at one, two
and four workers, with false magics every 97 bits: the text exactly, and production's error on a
truncated stream. `#![forbid(unsafe_code)]` holds; no unsafe code is added.

## Arms

| arm | pool workers | admission | timeline |
|---|---|---|---|
| `PCa0nL` | 9 | window 36 (default), no byte budget: **the paired control** | off |
| `PB1Ca0nL` | 9 | ceiling 72, floor 9, budget 1 MiB | off |
| `PB4Ca0nL` | 9 | ceiling 72, floor 9, budget 4 MiB | off |
| `PB12Ca0nL` | 9 | ceiling 72, floor 9, budget 12 MiB | off |
| `PCa0nLt`, `PB1Ca0nLt`, `PB4Ca0nLt`, `PB12Ca0nLt` | 9 | as their twins | level 2, with each delivered block's byte count |
| `Ca0nL` | stream: 8 workers, a scanner thread, the calling thread consuming | n/a | off (context only) |

Budgets bracket the default's measured 2.1 MB mean waiting (1 MiB below it, 4 MiB above, 12 MiB
as production's ready cap, below the L3). The ceiling is the window that let 21.3 MB wait, so any
bound on waiting comes from the budget. All nine arms as the admission-window probe: construction
and codes and order supplied, MTF/RLE2 real without the per-byte count, lent delivery folding every
byte, ten requested threads.

## Implementation

`src/pooled.rs` (research copy, from the admission-window probe's e2791500): `held`, `budget` and
`floor` in the pool, the `refused` predicate, and `decode_pooled_bytes(data, threads, workers,
window, budget, floor, sink)`. `src/main.rs` is the admission-window child with these arms; every
child records `pool_window`, `pool_budget` and `pool_floor` (0 and 0 for the control and the stream
decoder). `physical.py` is the admission-window scorer with the arms, checks and rule below.

Local checks (VM, 4 cores, not evidence of time): the library tests pass under
`--features pooled-division`; clippy is clean with `pooled-division,trace`; the child builds
`--locked --release`; scorer tests pass (9); `physical.py run --smoke` completes VALID on the smoke
corpus at seven workers.

## Frozen contract

As the admission-window probe: i9-10900K, baseline codegen environment, Rust 1.99.1,
`--locked --release`, clean checkout at the ready pin; Wikidata x4 against libbzip2; a fresh process
per child; memory-controller reads and writes and system-wide cycles and reference cycles around
the timed decode, each event idle-corrected by its own idle rate. 12 complete paired rounds, arm
order from `random.Random(20261218 + round)`, per-child timeout 180 s. One attempt; measurement cap
3,000 s.

## Frozen decision rule (`physical.py score`)

**VOID** as the admission-window probe, plus a child whose recorded window, budget or floor differs
from its arm's, a pool arm whose timed path is not nine workers, and a traced arm whose delivered
block sizes are missing or do not sum to the output.

**Verdict, untraced arms only, each against `PCa0nL`:** the paired 95% wall interval (**FASTER**
wholly below 1, **SLOWER** wholly above, else **WALL-UNRESOLVED**), the milliseconds moved (control
median minus arm median), and the paired memory-controller byte difference (**LESS-TRAFFIC**,
**MORE-TRAFFIC**, **TRAFFIC-UNRESOLVED** or **TRAFFIC-UNMEASURED**), reads and writes also apart.
`Ca0nL` is reported the same way, for context only.

**Outcome.** **CANDIDATE** if any byte arm is FASTER: the best is the FASTER arm with the most
milliseconds moved, reported as milliseconds of lead 0's 16. It licenses a confirming paired run of
that budget alone, not adoption. **NO-GAIN** otherwise: byte admission at these budgets (ceiling
72, floor 9) moves none of the 16 ms on this pool.

**Mechanism labels (traced arms, medians over rounds; labels never set the outcome):**
**CONCURRENCY-HELD** if mean active decoders is no more than 5% below the traced control's, else
**CONCURRENCY-LOST**; **WAITING-LESS** / **WAITING-MORE** if mean bytes waiting is at least 25%
below / above the control's, else **WAITING-SIMILAR**; and the paired difference in summed decode
core-ms. A NO-GAIN arm labelled CONCURRENCY-HELD and WAITING-LESS would say bounding waiting at the
operating point does not buy wall time; one labelled CONCURRENCY-LOST says the floor or budget idled
the decoders, and a distinct rescue (a higher floor) would need its own justification.

## Predictions (recorded before the run, to be scored after it)

1. `PB12` holds concurrency within 5% of the control and keeps mean waiting within 25% of it (the
   default's 2.1 MB rarely reaches 12 MiB).
2. `PB1` and `PB4` cut mean bytes waiting by at least 25% against the control.
3. No arm moves more than about 5 ms: the steering reading places most of the excess in the Open
   walk under concurrency, not in waiting at the operating point.

## Queue gate

Lead 0's narrow i9 gate: no further pool intervention is queued on the i9 until discriminating tests
A (`pool-concurrency-sweep`) and B (`pool-delivery-delay`) are frozen. This screen is registered and
ready; its queue line is the exact next action once both are frozen:

    bench-pool-byte-admission    research/pool-byte-admission    expect=35m    Pool byte-admission screen (decoder-composition--pool-byte-admission, lead 0's second algorithm candidate; research only, no adoption)
