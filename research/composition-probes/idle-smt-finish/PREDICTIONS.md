# Two registered i9 runs from the multicore swarm

Written on 26 December 2026, before any i9 measurement of any arm. Revised three times, still before any: once #4104's run
had returned, once five more branches on the second question had been read, and on 27 December once #4111 had merged.
[What changed](#what-changed-and-when) is at the end. Neither run is queued. Each gets one attempt after independent review and Louis's go-ahead.
On 27 December Louis approved run 1 only, to follow H81's merge, a fresh registration on it and a fresh review. Run 2's forecast lies below its own bar and it stays unqueued.
**Run 1's attempt of 27 December stopped before any timed call**, so no arm has been measured. [What happened](#the-attempt-that-stopped) is at the end. A second attempt needs Louis's yes.

| recipe | question | expected |
|---|---|--:|
| `bench-direct-lifecycle-i9` | Do two small changes to the direct route make `decode_parallel` faster at **ten** threads? | 55 min |
| `bench-idle-smt-finish-i9` | Can the ten idle second CPUs take over finishing, for a caller who asks for **twenty** threads? | 25 min |

**The second is not a ten-worker question.** It uses twice the threads. Whatever it reads is reported as a result at
twenty threads and is never set against the 83.88 ms target, which is for ten.

[README.md](README.md) says which of the swarm's candidates these arms stand for and why the others are left out.

## The base

Both runs apply their patches to master `d7c4a0733fdb`, which has #4111's strip constructor (H81). #4104's change (A2) was
slower and stopped, so it is not part of the base. [sources.sha256](sources.sha256) registers the digest of every arm's `src/`, and `run.sh` stops if a tree differs.
If another change to `src/placed/contiguous*` or `src/open*` merges first, the base and the digests are registered again, with
a fresh review, before the run. The joined front end (`research/explorations/compressed-front-end/join`, not on master) is
the likely one: `life.patch` does not apply on either of its two forms, and `tile16.patch` does.

## Run 1: `bench-direct-lifecycle-i9`

Public `decode_parallel`, a fresh output, 10 threads on any CPU. A 2 x 2:

| arm | source |
|---|---|
| `base` | the base |
| `life` | [life.patch](patches/life.patch): one set of threads for scan and decode, at most 16 blocks planned ahead, short blocks outside that limit, a wake-up only where someone sleeps |
| `t16` | [tile16.patch](patches/tile16.patch): the emitter writes and checksums 16 KiB at a time, not 32 |
| `life_t16` | both |

| cell | paired rounds |
|---|--:|
| x4, default build; x4, `jcc32` build | 48 each |
| text; `random` | 48 each |
| x1; `records`; `runs` | 24 each |
| `pattern` | 16 |
| 3,532 distinct Wikidata blocks | 10 |

**Why a 2 x 2.** Each change is read from all four arms of a round, as the mean of its effect with and without the other, so
it gets twice the pairs, and the interaction is seen instead of assumed.

**Why these rounds.** #4104's run gives the spread of paired rounds on this machine, this call and this base. A factor's
effect has that spread over the square root of two, if the pairs are independent; one arm against `base` has all of it:

| cell | spread of a pair, #4104 | rounds here | 95% half-width, a factor | 95% half-width, one arm against `base` |
|---|--:|--:|--:|--:|
| x4, default | 1.21% | 48 | 0.25% | 0.35% |
| x4, `jcc32` | 1.51% | 48 | 0.31% | 0.44% |
| text | 7.98% | 48 | 1.64% | 2.32% |
| `random` | 6.30% | 48 | 1.29% | 1.83% |
| x1 | 3.41% | 24 | 1.02% | 1.44% |
| `records` | 4.47% | 24 | 1.33% | 1.89% |
| `runs` | 4.01% | 24 | 1.20% | 1.69% |
| `pattern` | 2.02% | 16 | 0.76% | 1.08% |
| distinct | 0.63% | 10 | 0.32% | 0.45% |

For a factor, a true gain of 0.7% on x4 ends below 1 essentially always, and one of 0.4% about nine times in ten. Text is the noisy
guard: a true loss of 3% is seen about nineteen times in twenty, and one of 1.5% is not reliably seen.

### Predictions

| quantity | prediction | range |
|---|---|---|
| `base`, x4, median | 126 ms | 121 to 131 |
| `life`, x4 wall | 0.994 | 0.980 to 1.004 |
| `t16`, x4 wall | 0.996 | 0.985 to 1.005 |
| interaction, x4 | 1.000 | 0.990 to 1.012 |
| `life`, x4 minor faults | 2,000 fewer | 0 to 5,000 fewer |
| `life`, x4 peak memory | 0.98 | 0.95 to 1.01 |
| either, the six guards | 1.000 | 0.980 to 1.015 |

The swarm's own forecasts are more hopeful: 1.5 to 3.5 ms (0.972 to 0.988) for the lifecycle and 0.985 for the tile. The
lifecycle saves one round of thread starts and joins (0.3 to 0.6 ms) for certain. The rest is an argument that fewer live
buffers relieve the shared cache, and that is the argument A2 was built on, which #4104 has just found false for A2.
`output-reuse` found only 0.49 ms in keeping threads alive.

### The rule

[score.py](score.py) reads each factor, and each arm against `base`, by
[PERFORMANCE-POLICY](../../../docs/team/PERFORMANCE-POLICY.md) section 2. Intervals are 95%, Student t on paired log ratios.

- `OWNER`: a Wikidata cell lies wholly above 1, or another file lies wholly above 1 with an estimate over 1.015, or median
  peak memory is over 1.10 of the comparison's;
- `NO_GAIN`: x4 in the default build does not end below 1, or the `jcc32` estimate is not below 1;
- `PASS`: otherwise.

| verdict | when | what follows |
|---|---|---|
| `ADOPT_BOTH` | both factors and the joint arm read `PASS`, and the joint arm is no slower on x4 than either change alone | one production change with both |
| `ADOPT_LIFE`, `ADOPT_T16` | the factor, *and* its own arm against `base`, read `PASS`; where both do but the joint arm does not qualify, the faster | a production change with that one; the other stops |
| `OWNER` | none of those, and a factor reads `OWNER`, or a factor reads `PASS` while its own arm reads `OWNER` | Louis decides |
| `NO_CHANGE` | otherwise | both stop |

An `ADOPT` merges nothing. It starts the normal production gates.

**The rule is stricter than the 2 x 2 needs, on purpose.** What ships is an arm and not an average, so a change taken alone
must also pass by the wider interval of its own arm. A change of a few tenths of a percent can therefore pass as a factor and
still end as `NO_CHANGE`.

**What the rule does**, in 150 synthetic runs each, at #4104's spread for every file:

| true effect on Wikidata: `life`, `t16` | both | `life` | `t16` | `OWNER` | none |
|---|--:|--:|--:|--:|--:|
| 0.994, 0.996 (the forecast) | 109 | 20 | 10 | 9 | 2 |
| 0.994, 1.000 | 0 | 119 | 0 | 23 | 8 |
| 1.000, 1.000 | 0 | 0 | 0 | 48 | 102 |

**If the spread is wider, the forecast is often missed.** #4111's run, by another runner that does not spin the CPUs up before
a call, had paired spreads on x4 of 2.56% and 2.11% where #4104's had 1.21% and 1.51%. This run uses #4104's procedure, so its
spreads are the ones planned with. At #4111's the forecast ends in an `ADOPT` in 56 of 150 synthetic runs and in `NO_CHANGE`
in 72; true effects of 0.990 and 0.994 still end in an `ADOPT` in 123. So `NO_CHANGE` here means "no gain near 1%", and it
rules out 0.6% only if the measured spread is near #4104's.

Two changes that do nothing at all still read `OWNER` about one time in three, because eight Wikidata comparisons each have
their own chance of a small false loss. That goes to Louis and is not explained away.

## Run 2: `bench-idle-smt-finish-i9`

A planning thread turns a compressed block into a compact program; finishing writes it into the output with its CRC.
Today ten workers do both. [smt.patch](patches/smt.patch) lets other threads do the finishing and holds no decoder for them.

| arm | planners | finishers | placement | what it is |
|---|--:|--:|---|---|
| `ship` | 10 | | the kernel's | `decode_parallel(data, 20)`, which uses ten workers |
| `free0` | 10 | 0 | the kernel's | the new pool without finishers: what the pool itself is worth |
| `free8`, `free10` | 10 | 8, 10 | the kernel's | **the form that could ship** |
| `pin0` | 10 | 0 | one planner on each core | the affinity control |
| `sib8`, `sib10` | 10 | 8, 10 | each on the second CPU of a planner's core | the mechanism as intended; `sib8` leaves two planners a core to themselves |
| `cores10` | 10 | 10 | each on the *same* CPU as a planner | the contention control: the same threads and hand-overs, second CPUs idle |

What the comparisons say, all on x4 in the default build:

| comparison | reads |
|---|---|
| `sib8 / pin0`, `sib10 / pin0` | the net effect with placement held fixed |
| `cores10 / pin0` | the change of structure alone |
| `sib10 / cores10` | what the second CPUs add |
| `free8 / sib8`, `free10 / sib10` | what the kernel's placement costs |
| `free0 / ship` | the new pool's own cost or gain |
| `pin0 / free0` | what pinning alone is worth |
| time planning and time finishing, `sib10` against `pin0` | how much each role slows beside the other |

The scorer also gives ***E*, what a core does with both threads busy**, one thread alone being 1. In a round let *W* be all
planning and finishing time in `pin0`, *B* the time planners were busy in `sib10`, and *F* the time finishers were. Beside a
finish the core works at rate *E*, and otherwise at 1, so *W* = (*B* - *F*) + *E F*, and *E* = (*W* - *B* + *F*) / *F*. Each
thread has a CPU to itself, so its clock time is its CPU's time. **This assumes that a planner is busy beside every finish.**
Where some are not, the answer is too high; the scorer reports the planners' busy share of the call with it. No verdict reads
*E*. The two slowdowns in the last line do not add up to it, because a planner is alone for part of the call.

Pinning comes from the kernel's own list of siblings, after the scan for blocks and by a hook in the probe. Nothing looks at
the CPU's model.

**A run counts only if the candidate really ran.** Every record must say that every thread that should be pinned was, that
each block was planned once, that at most 40 buffers were in use, that the planned ones held at most 16 MiB and one more
block for each planner, and that finishers finished blocks where there are any and none where there are none. In the median run
of each such arm on Wikidata they must have done at least half; `cores10` that did less loses only its own comparisons, since
no verdict reads it. On the container they did 77 to 88%.

| cell | arms | paired rounds |
|---|---|--:|
| x4, default build | all eight | 24 |
| x4, `jcc32` build | all but `free0` and `cores10` | 24 |
| text | `ship`, `free8`, `free10` | 24 |
| distinct blocks | `ship`, `free8`, `free10` | 8 |

432 timed calls. This is a screen of a mechanism, not a qualification: x1, `random`, `records`, `runs` and `pattern`
would belong to a production change. The two guards kept are the ones that could end it. The distinct blocks are the
steadiest file and the one with the most planning to a finish. Text plans in a different way and outgrows its first
reservation. **The text guard is coarse**: at #4104's 7.98% spread, 24 rounds give 3.4% either way, so only a loss of some
5% or more is reliably seen.

### Predictions

| quantity | prediction | range |
|---|---|---|
| `ship`, x4, median | 126 ms | 121 to 131 |
| `sib10 / pin0` | 0.94 | 0.87 to 1.03 |
| `sib8 / sib10` | 1.005 | 0.98 to 1.03 |
| `free10 / ship` | 0.96 | 0.88 to 1.06 |
| `cores10 / pin0` | 1.01 | 0.98 to 1.06 |
| `free0 / ship` | 1.000 | 0.985 to 1.015 |
| two threads of a core | 1.15 | 1.00 to 1.35 |
| processor time, `free10 / ship` | 1.25 | 1.10 to 1.60 |

**The price, from #4104's own readings.** Master's call, before #4111, takes 127.09 ms and 1,216.8 ms of processor time, so 121.7 ms on
each of ten cores and 5.4 ms outside. Finishing was 34% of the cycles in the last run that split them (`stage-counters-i9`,
version 0.5.33: 2.50 G of 7.25 G); planning has shrunk since. If the two threads of a core together do *E* times the work of one, finishers that keep up
leave this much of the call, before any other cost, **if the two roles share a busy core equally**:

| *E* | 1.00 | 1.05 | 1.10 | 1.15 | 1.20 | 1.30 |
|---|--:|--:|--:|--:|--:|--:|
| call, against `pin0` | 1.000 | 0.969 | 0.940 | 0.914 | 0.890 | 0.848 |

The split matters as well: at an *E* of 1.10 the call is 0.950 where the planner gets 40% of the core's work beside a finisher
and 0.925 where it gets 60%.

Two costs come on top. Ten more threads are started and joined, about half a millisecond. And a planned block goes to
another core more often than today. #4104 prices memory traffic: 151 MB more cost 9.6 ms of processor time. The 932 large
blocks hold 327 MB when planned, and 62% of blocks already changed threads with four workers on the container, so moving the rest at that price is
8 ms of processor time, 0.8 ms of the call. Together 1%. **So a gain of 5% needs an *E* of about 1.10 at an equal split, and none is left below
1.02.** The five branches' replays, which charge more, put the 5% bar at 1.11 to 1.24 for their central splits.

Nothing measured gives *E* for these two roles. For two *whole* workers on a core, blocks took 1.3 to 1.7 times as long
(`delivery-l3-working-set`), an *E* of 1.2 to 1.5; yet twenty whole workers lost by 25%, with 1.7 times the memory (#3296),
and `explore-machine-capacity` found no usable capacity in the second CPUs. Finishing is largely the kernel clearing new
pages, which waits for memory as planning does. Hence 1.15, and a forecast at the edge of the bar.

### The rule

First one finisher count is chosen for each placement, by the estimate on x4 in the default build: of `free8` and `free10`
the faster against `ship`, of `sib8` and `sib10` the faster against `pin0`. The rule then reads only those, `free` and `sib`.

| verdict | when | what follows |
|---|---|---|
| `PURSUE` | `free / ship` ends below 0.95 on x4 in both builds, and `free / free0` in the default one, with no loss as `OWNER` is defined above on any cell | a separate proposal for callers who ask for more threads than cores |
| `OWNER` | the same gain, with such a loss | Louis decides |
| `NEEDS_PINNING` | not those, but `sib` ends below 0.95 of `ship` and of `pin0` in both builds | Louis decides whether a library may pin threads |
| `STOP` | `free / ship` and `sib / pin0` are both estimated at 0.98 or more on x4 | the mechanism is closed at 18 and 20 threads |
| `SMALL` | otherwise | recorded; no work follows by itself |

`free / free0` is there because a gain that the new pool has without finishers would be a ten-worker matter and not this one.
The bar is 5% because the gain costs eight or ten more threads. Processor time is reported beside every ratio.

**What the rule does**, in 200 synthetic runs each, text at #4104's spread, eight finishers half a percent behind ten:

| true `free10 / ship`, `sib10 / pin0` | at a 1.5% spread | at a 3% spread |
|---|---|---|
| 0.93, 0.91 | 194 `PURSUE`, 6 `OWNER` | 153 `PURSUE`, 42 `NEEDS_PINNING`, 5 `OWNER` |
| 0.94, 0.92 | 150 `PURSUE`, 45 `NEEDS_PINNING`, 5 `OWNER` | 178 `NEEDS_PINNING`, 17 `PURSUE`, 5 `SMALL` |
| 0.96, 0.94 (the forecast) | 142 `NEEDS_PINNING`, 58 `SMALL` | 191 `SMALL`, 9 `NEEDS_PINNING` |
| 0.98, 0.96 | 200 `SMALL` | 200 `SMALL` |
| 1.00, 1.00 | 200 `STOP` | 200 `STOP` |

**At its own forecast this run does not end in `PURSUE`.** It tells a gain of 7% or more from none, and it measures *E*.

## Both runs

Every call is a new process, after a 2 s pause and 100 ms with all CPUs spinning. The clock stops before the output is
freed. Every build, arm and file is hashed first, outside the timing. The arms of a cell run one after another in an
order that rotates and reverses, cells are interleaved, and one whole round is run first and thrown away.

**A run is `INVALID`, and nothing is read, unless:** every build, arm and file has exactly one verification with the
registered length and checksum; every cell has all its arms in at least five sixths of its rounds, none twice and none
unregistered (a round that lost an arm is left out whole); no call failed; every call returned the registered length, its
time, processor time and peak memory; the machine shows twenty CPUs on ten cores; and neither the machine nor any process
had huge pages. No repeat, and no waiver.

## What changed, and when

No arm had been measured at any revision. The lifecycle run is untouched by the second.

**After #4104's run.** The last two rows come from the independent review of head `1d2d2e65`.

| before | now | why |
|---|---|---|
| the base could become master with A2 | master | A2 read 1.0044 [1.0019, 1.0069] on x4 and stopped |
| 64 rounds on x4, 32 on text, 22 on `random` | 48 on each, in the lifecycle run | the measured spreads: x4 is steadier than the 3.0% assumed, text and `random` much less so |
| lifecycle 0.990, tile 0.994 | 0.994, 0.996 | one argument for the lifecycle failed for A2 |
| a change that passed as a factor while its own arm showed a loss read `NO_CHANGE` | `OWNER` | Louis should see it |

**After the second SMT swarm**, in the run at twenty threads only. The registration it replaces is `a4ac3fdc`'s; what each
branch reported and what was found here is in [SMT-RECONCILIATION.md](SMT-RECONCILIATION.md).

| before | now | why |
|---|---|---|
| the pool limited blocks ahead by what was *assigned* | by what is *finished*, and by bytes | with late finishers more buffers were in use than the limit says |
| finishers: 6 and 10 unpinned, 10 pinned | 8 and 10, each unpinned and pinned | every replay that varied the count puts 8 or 10 ahead of 6 |
| ten shadow threads repeating finishes as the contention control | `cores10`, and each role's own time | the shadows overstated the load, fed no verdict and needed exceptions in the scorer |
| 960 calls, 48 rounds, seven cells | 432 calls, 24 rounds, four cells | a screen for 5% does not need 48; the other guards belong to a production change |
| `sib10 / pin0` 0.93, `free10 / ship` 0.95 | 0.94, 0.96 | the hand-over priced by #4104's memory reading |
| *E* as the sum of the two inverse slowdowns, at `82e3fb9a` | from each role's busy time | the sum reads 1.16 for a core that gains nothing (review of that head) |
| `cores10` with idle finishers voided the run, at `82e3fb9a` | loses its own comparisons | a control must not cost the only attempt (the same review) |
| a record showed what an arm was asked to do | and what it did | the first swarm's driver had timed another pool under the candidate's name |

**After #4111 merged.** Patches, probes, grids, rounds, forecasts as ratios, and rules are unchanged.

| before | now | why |
|---|---|---|
| base `bfa29cfd1ed0` | `d7c4a0733fdb`, and new digests for all five trees | #4111 changes `src/open*`, which every arm uses |
| 127 ms for the unchanged arm on x4 | 126 ms | #4111 read 0.9918 of its stock, 125.88 against 126.83 ms |
| `run.sh` kept a staged tree when only the base changed | the base is part of the tree's name | the old tree was reused after the base moved; the digest check would have refused it on a machine that had one |
| two runs to be decided | run 1 approved, run 2 left out of the queue file | Louis's choice of 27 December |

## The attempt that stopped

`bench-direct-lifecycle-i9` started at `19b5a7743069` on 27 December 2026 at 10:43:30 UTC and ended at 10:48:10 with exit 1.
All eight builds and the check of hot functions had passed. The check of the inputs then refused `text.bz2`, and nothing was
run after it: the bundle has no `counts.jsonl`, and **no arm was timed or verified**. The bundle is
`idle-smt-finish/lifecycle-20261227T104649Z.tar.gz` on the `evidence` branch, SHA-256 `c3380a98d0bb...`.

**Why.** `ab gen` packs its text from the sources of v0.5.22, commit `88178376434f`, and falls back to the working tree with a
warning when git cannot read them. It asks git in the tree it was built in. `run.sh` makes each staged tree a repository of
its own, so that `git apply` stays inside it, and that repository held no objects. So the file had 55,847,524 bytes and not
55,563,809. The other seven files matched. The failure repeats with the same wrong bytes in any clone, whether or not the
clone has the commit. `validate` never made the files, and so neither it nor two reviews could see this. It still does not, because CI's tracer
cannot tell what `ab gen` reads from git; it now checks the read that failed.

| before | now |
|---|---|
| a staged tree's repository was empty | it borrows the clone's objects |
| only the base was fetched, if its commit was missing | the base and v0.5.22 are both read first and fetched if they cannot be, and the run stops there if that fails |
| nothing checked that a staged tree can read v0.5.22 | every mode does, before it builds, and `run.sh GRID inputs` makes the five files and checks their registered digests |
| a staged tree was reused unless the base, a patch or a probe changed | or unless `run.sh` did |

The patches, probes, base, arms, cells, rounds, forecasts and rule are unchanged, and nothing measured could have informed a change.
