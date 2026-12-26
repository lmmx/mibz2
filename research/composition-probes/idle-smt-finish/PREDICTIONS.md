# Two registered i9 runs from the multicore swarm

Written on 26 December 2026, before any i9 measurement of any arm. Revised the same evening, still before any, once
#4104's run had returned: [what changed](#what-changed-after-4104s-run) is at the end. Neither run is queued. Each gets one attempt after independent review and Louis's go-ahead.

| recipe | question | expected |
|---|---|--:|
| `bench-direct-lifecycle-i9` | Do two small changes to the direct route make `decode_parallel` faster at **ten** threads? | 55 min |
| `bench-idle-smt-finish-i9` | Can the ten idle second CPUs take over finishing, for a caller who asks for **twenty** threads? | 45 min |

**The second is not a ten-worker question.** It uses twice the threads. Whatever it reads is reported as a result at
twenty threads and is never set against the 83.88 ms target, which is for ten.

[README.md](README.md) says which of the swarm's candidates these arms stand for and why the others are left out.

## The base

Both runs apply their patches to master `bfa29cfd1ed0`. #4104's change (A2) was slower and stopped, so it is not part of
the base. [sources.sha256](sources.sha256) registers the digest of every arm's `src/`, and `run.sh` stops if a tree differs.
If a change to `src/placed/contiguous*` or `src/open*` merges first (#4111, for one), the base and the digests are
registered again, with a fresh review, before the run.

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
| `base`, x4, median | 127 ms | 122 to 132 |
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

Two changes that do nothing at all still read `OWNER` about one time in three, because eight Wikidata comparisons each have
their own chance of a small false loss. That goes to Louis and is not explained away.

## Run 2: `bench-idle-smt-finish-i9`

A planning thread turns a compressed block into a compact program; finishing writes it into the output with its CRC.
Today ten workers do both. [smt.patch](patches/smt.patch) lets other threads do the finishing and holds no decoder for them.

| arm | planners | others | placement | what it is |
|---|--:|---|---|---|
| `ship` | 10 | | the kernel's | `decode_parallel(data, 20)`, which uses ten workers |
| `free0` | 10 | | the kernel's | the new pool, no finishers: does the pool itself cost anything? |
| `free6`, `free10` | 10 | 6 or 10 finishers | the kernel's | **`free10` is the form that could ship** |
| `pin0` | 10 | | one planner on each core | the affinity control |
| `sib10` | 10 | 10 finishers | each on the second CPU of a planner's core | the mechanism as intended |
| `cores10` | 10 | 10 finishers | each on the *same* CPU as a planner | two roles with the second CPUs idle |
| `shadow` | 10 | 10 shadows | as `sib10` | the contention control |

**The contention control.** The planners do all the work, as in `pin0`. Each time a finish starts, a shadow on a second CPU
repeats one of ten blocks planned before the clock, into memory of its own that is reserved before the clock and released
after it. So the second CPUs carry the finishers' load and give none of their help.

It is the finishers' **load without the hand-over**. It overstates the load, because the output is written about 2.1 times
over and ten more buffers stay live. It leaves out what it costs to take a fresh block from a planner's cache, because
the shadows reread ten blocks of their own; `cores10 / pin0` is where that shows. So it is a bound on neither side of the
whole cost, and no verdict reads it. A shadow run that matched under 95% of the blocks or 85% of the bytes is left out of
the shadow's comparisons only, and the scorer reports how many were.

What the comparisons say, all on x4 in the default build:

| comparison | reads |
|---|---|
| `sib10 / pin0` | the net effect with placement held fixed |
| `shadow / pin0` | the finishers' load without the hand-over |
| `cores10 / pin0` | the change of structure alone |
| `sib10 / cores10` | what the second CPUs add |
| `free10 / sib10` | what the kernel's placement costs |
| `free0 / ship` | the new pool's own cost |
| planning time of `sib10`, summed over threads, against `pin0` | how much a finisher slows its neighbour |

Pinning comes from the kernel's own list of siblings, after the scan for blocks and by a hook in the probe. Nothing looks at
the CPU's model. A run counts only if every thread that should be pinned was.

| cell | arms | paired rounds |
|---|---|--:|
| x4, default build | all eight | 48 |
| x4, `jcc32` build | `ship`, `free10`, `pin0`, `sib10` | 48 |
| text | `ship`, `free0`, `free10` | 48 |
| x1 | `ship`, `free0`, `free10` | 24 |
| `random` | `ship`, `free10` | 48 |
| `records` | `ship`, `free10` | 24 |
| distinct blocks | `ship`, `free10` | 12 |

### Predictions

| quantity | prediction | range |
|---|---|---|
| `ship`, x4, median | 127 ms | 122 to 132 |
| `sib10 / pin0` | 0.93 | 0.85 to 1.03 |
| `free10 / ship` | 0.95 | 0.87 to 1.06 |
| `shadow / pin0` | 1.15 | 1.04 to 1.35 |
| `cores10 / pin0` | 1.01 | 0.98 to 1.06 |
| `free0 / ship` | 1.000 | 0.985 to 1.015 |
| planning time, `sib10 / pin0` | 1.25 | 1.10 to 1.50 |
| processor time, `free10 / ship` | 1.25 | 1.10 to 1.60 |

Finishing is about a third of a worker's time, so with no contention at all the call's decode would take two thirds as long.
On one core two threads give perhaps 1.2 times one thread's work, and the memory bus is shared by all twenty. The
earlier attempt with twenty *full* workers was slower (#3296: 192.89 ms and 1.7 times the memory); this one adds no decoders.

### The rule

| verdict | when | what follows |
|---|---|---|
| `PURSUE` | `free10 / ship` ends below 0.95 on x4 in both builds, with no loss as `OWNER` is defined above on any cell | a separate proposal for callers who ask for more threads than cores |
| `OWNER` | the same gain, with such a loss | Louis decides |
| `NEEDS_PINNING` | not those, but `sib10` ends below 0.95 of `ship` and of `pin0` in both builds | Louis decides whether a library may pin threads |
| `STOP` | `free10 / ship` and `sib10 / pin0` are both estimated at 0.98 or more on x4 | the mechanism is closed at this width |
| `SMALL` | otherwise | recorded; no work follows by itself |

**At its own forecast this run asks about pinning.** With `free10 / ship` at 0.95 and `sib10 / pin0` at 0.93, synthetic runs
read `NEEDS_PINNING` nearly always and never `PURSUE`: an interval centred on the bar cannot end below it.

| true `free10 / ship`, `sib10 / pin0` | 60 runs at a 1.5% spread | 60 runs at a 3% spread |
|---|---|---|
| 0.93, 0.91 | 60 `PURSUE` | 60 `PURSUE` |
| 0.94, 0.92 | 60 `PURSUE` | 36 `PURSUE`, 24 `NEEDS_PINNING` |
| 0.95, 0.93 (the forecast) | 60 `NEEDS_PINNING` | 59 `NEEDS_PINNING`, 1 `SMALL` |
| 0.97, 0.95 | 60 `SMALL` | 60 `SMALL` |
| 1.00, 1.00 | 60 `STOP` | 60 `STOP` |

The bar is 5% because the gain costs ten more threads. Processor time is reported beside every ratio. `free6` decides nothing.

## Both runs

Every call is a new process, after a 2 s pause and 100 ms with all CPUs spinning. The clock stops before the output is
freed. Every build, arm and file is hashed first, outside the timing. The arms of a cell run one after another in an
order that rotates and reverses, cells are interleaved, and one whole round is run first and thrown away.

**A run is `INVALID`, and nothing is read, unless:** every build, arm and file has exactly one verification with the
registered length and checksum; every cell has all its arms in at least five sixths of its rounds, none twice and none
unregistered (a round that lost an arm is left out whole, except for want of `shadow`); no call failed; every call returned the registered length, its
time, processor time and peak memory; the machine shows twenty CPUs on ten cores; and neither the machine nor any process
had huge pages. No repeat, and no waiver.

## What changed after #4104's run

No arm had been measured. The last three rows come from the independent review of head `1d2d2e65`.

| before | now | why |
|---|---|---|
| the base could become master with A2 | master | A2 read 1.0044 [1.0019, 1.0069] on x4 and stopped |
| 64 rounds on x4, 32 on text, 22 on `random` | 48 on each | the measured spreads: x4 is steadier than the 3.0% assumed, text and `random` much less so |
| lifecycle 0.990, tile 0.994 | 0.994, 0.996 | one argument for the lifecycle failed for A2 |
| the shadows' memory was released inside the timed call | reserved and released outside it | it made that arm slower for a reason that is not contention |
| a short shadow run voided its round for every arm | for the shadow's comparisons only | a control must not cost the only attempt |
| a change that passed as a factor while its own arm showed a loss read `NO_CHANGE` | `OWNER` | Louis should see it |
