# A pair's two blocks planned apart: built, exact, and stopped by its own rule

The change of `../../prices/A-apart.md`, as a patch on the frozen joined tree. It does what was meant: fewer finished plans wait, and fewer lines are read
from memory than with the join. **But it reads 1,122 lines a block more than the shipped decoder on x4, where the frozen rule stops at 700. The rule has fired and
the work ended there.** The frozen candidate stays as it is. Nothing here was timed; no figure is a physical result.

    apart.patch, digest.json    against the tree e9e3449fb32b… (arm `j` of ../patches/rc1/digests.json, the first frozen candidate); the result is 8035e471a2fe…
    make.py TO                  that tree from the base and the two patches, digests checked
    tests/model.sh TREE         all interleavings of few workers and blocks, with TREE's own claiming rule
    build.sh, ten.sh, ten.py    ten workers and one last level (waits.py puts in the count of waiting plans)
    one.sh, one.py              one worker, by ../meter
    tail.py, arrive.py          two questions to the forecast's simulation
    results/                    what they said

## The count that stopped it

Lines read from memory a full block, ten real threads, one last level of 20 MiB, means of three runs (single runs in brackets):

| | shipped | join | apart | apart over shipped |
|---|---:|---:|---:|---:|
| x4 | 3,562 (3,358-3,741) | 5,121 (4,984-5,236) | 4,684 (4,339-5,018) | **+1,122** (limit 700, forecast 420, 250-700) |
| Wikidata | 3,940 (3,355-4,732) | 5,378 (4,834-5,830) | 4,786 (3,964-5,231) | **+846** |
| written, x4 | 27,093 | 25,376 | 26,098 | -995 |
| other plans waiting when one is planned, x4 | 5.9 | 11.6 | 8.6 | |
| the same in the forecast's simulation | 1.1 | 8.1 | 3.1 | |

Shipped and join agree with the audit's own runs on x4 (3,773 and 5,122), and against its shipped figure the rule fires too (+911). The runs spread: the best one of this change is 598 over the
worst shipped one. Of the 1,122 lines, 1,028 are in the finish, which reads the plans that waited. The threads run in turns there, so how many plans wait is that
schedule's, not a machine's.

**Why the forecast was wrong.** It took the lines in proportion to the plans that wait. In the nine runs on x4 they lie on one curve, whichever decoder it was,
and the curve bends:

| plans waiting | 5.5 | 5.9 | 6.2 | 7.4 | 8.4 | 10.1 | 11.0 | 11.6 | 12.2 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| lines | 3,358 | 3,586 | 3,741 | 4,339 | 4,694 | 5,018 | 4,984 | 5,142 | 5,236 |
| | shipped | shipped | shipped | apart | apart | apart | join | join | join |

From shipped to apart a waiting plan costs about 410 lines, from there to the join about 150. The change takes away the cheap end: 53% of the join's extra
waiting plans, 28% of its extra lines. And in that schedule about five plans more wait than in the simulation, for every decoder. If fewer wait on a machine, the start of the curve
matters, and no run here has seen it.

By the audit's conversion the 437 lines given back are 8 k a block with memory 100 dearer and 28 k with 250, less up to 10 for symbols that change cores. The forecast was 8 to 50 net.

## One worker

Thousands of model cycles a block, from `../meter`, the join's own figures from `../results/J`:

| pair | shipped | join | apart | apart over join |
|---|---:|---:|---:|---:|
| Wikidata 38+40 | 6,053.7 | 4,901.2 | 4,897.1 | -4.1 |
| Wikidata 188+190 | 3,399.1 | 2,732.9 | 2,740.5 | +7.6 |
| Wikidata 371+373 | 3,767.2 | 3,127.4 | 3,128.8 | +1.4 |
| h06 18+19 | 6,674.0 | 5,431.6 | 5,432.4 | +0.8 |
| mean of the four (of the three) | | | | +1.4 (+1.6) |

The rule of 5 holds for the mean; one pair alone is over it. A single pair moves by up to ten thousand cycles when only the program's layout changes (`../meter/README.md`). Most of the
difference is in the Huffman stage (+4.3, with 1.2 thousand more second-level misses).

## What the change is

68 lines more and 18 fewer in `contiguous.rs`, comments in `claim.rs`, two tests. No unsafe code, no dependency. Nothing in it is newer than Rust 1.66 (`BTreeMap::pop_first`), by reading: there is no
1.80 here to build it with.

When a pair is read, its second block goes into `State::read` with its symbols. `take` gives, in this order: a ready finish, the lowest block of `read`, a new claim. The reader plans its first block
and the tiny ones behind it, as before.

- **Every candidate before `next` is planned when an epoch has joined.** The claim still moves `next` past both blocks. Where a block lacks room (`need`), a worker leaves only once `read` is empty, and whoever puts a block there
  asks again later, so the last one to do so takes it itself at the latest. After a failure or a panic the state is dropped with what is in it, as before. `rebind` carries `read` all the same (it is empty) and a debug assertion
  after the join checks both.
- **Wakes.** Handing over wakes one sleeper; each block needs one. A worker sleeps on the join's condition plus "`read` is empty", so never where it would not have slept. The model shows more: nobody can be
  asleep while a finish is ready, since publishing the front block wakes everybody. So the woken one never finds a finish that keeps it from the block unless others are awake as well. (It also shows that the shipped wakes at a finish and at `need` are
  not needed. They were left.)
- **Buffers for symbols** are the pool's now. A worker gives its own back when it asks for work and gets one a block to read. One is made only for a claim that finds none free. A claim is made only while
  `read` is empty, so all buffers are then with workers, two each at most: never more than two a worker, the join's number. With stores of their own the workers' number has no such bound (the model finds it).
- **`read`** holds one block a worker at most, for the same reason.
- **The window and the tiny blocks' own buffers** are untouched: both blocks count as they did.
- **One worker** does first block, tiny ones, their finishes, second block, its finish. So by its order it needs one output buffer of a full block at a time, not two (not measured).
- **No pairs near the end: the rule stays.** Without it x4 gains 4 k a block in the simulation, but files of up to 16 full blocks lose 2.5 to 7% at ten workers (`results/tail.txt`).
- **A second block that the lane refused** is handed over as such. Whoever takes it reads it from its first bit with the shipped reader, as the pair's own worker did before.

## What was checked

| | |
|---|---|
| model of all interleavings, up to 4 workers and 8 blocks, 4.0 million states, with want of room, failures, panics, threads that do not start, refusals | no deadlock, no lost wake, no way round, every candidate planned and finished once, no buffer lost |
| 11 faults planted in the model | all seen |
| whole files against shipped, at 1, 2, 3, 10 workers, both routes: 56 files, h06 among them | 448 cases, 0 differ |
| made files | 1,064 lines, 528 of them bytes by the direct route, 0 differ |
| damaged copies | 3,000, 0 differ |
| tests of the pool, the claims and the joined front | 50 of 50 |

The model is of the pool as written down a second time; only the claiming rule is the tree's own code.

**Not done, because the rule fired first:** peak memory at ten workers, the other 332 unit tests, the integration tests. The only thing known about memory at ten workers is how many output
buffers of full blocks the counted runs made: 29 to 41 here, 39 to 41 with the join.
