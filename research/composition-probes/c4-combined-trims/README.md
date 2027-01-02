# The combined C4 trims on 0.5.43

**Question.** Do PR 4274's three rank and wiring trims and the drain compaction of
`research/c4-bwt-latency` (1deead7ce0), together on 0.5.43, save enough of `decode_parallel` on Wikidata
x4 at ten threads for an i9 run to resolve? [RULE.md](RULE.md) was written before the combined build
was counted or timed.

**Answer.** No. The drain makes the chase it changes 2% to 5% slower, so it is dropped. The trims alone are
priced at 0.29% to 0.34%, under the 0.4% that RULE.md asks for, so they stay on record and no i9 run is
queued. Nothing in `src/` changes. The combined source is [combined.patch](combined.patch), against 0.5.43, and
the head that held it and its i9 registration is `287d767fb3df`.

## Why the drain is dropped

An independent review of PR 4279 timed the chase alone and found the new one 3.9% to 4.3% slower per block than
0.5.43's on a held-out file. It was repeated here on the 232 twelve-lane blocks of Wikidata x1, with all
versions in one build, each block's own links, rotated order and the fewest cycles of six runs. Each cell was
run twice, and both results are given; the second run's blocks are in [chase/](chase/). Ratios are to the 0.5.43 chase.

| layout, threads | identical copy | the drain | drain in its own function | old first loop, then the drain |
|---|---|---|---|---|
| default, 2 | 1.001, 1.001 | 1.044, 1.046 | 1.044, 1.046 | 1.047, 1.047 |
| default, 4 | 1.000, 0.998 | 1.033, 1.017 | 1.034, 1.016 | 1.046, 1.040 |
| jcc32, 2 | 0.995, 0.998 | 1.039, 1.036 | 1.041, 1.039 | 1.044, 1.044 |
| jcc32, 4 | 0.999, 1.000 | 1.021, 1.022 | 1.027, 1.028 | 1.045, 1.046 |

The last two columns are attempts to repair it. Neither does. The cause is not known.

A better repair would not be worth much. The review's figures put the drain at about 13% of the chase. Its best
version there took 0.961 of the time, with unchecked reads that would be new unsafe code. That is 0.5% of the
chase, or under 0.1% of the call.

**The count misled.** Cachegrind has the drain running 1.2 to 1.4 million fewer instructions a window. At 0.3
cycles each that priced it at 0.27%. Price a change to this loop by timing the loop, not by counting.

These are Xeon VMs, not the i9. The i9 was not asked, because the forecast that justified asking it is gone.

## What is combined

| part | from | file |
|---|---|---|
| 8-byte image records, and their gap pairs in the header | 4274, A0, `f06083f48` | `src/open/endpoint/out_scratch_flat/retained.rs` |
| literal slots cut short, a specialised seal, long words removed on the tape | 4274, B, `f05a4a6d3` | `src/open/endpoint/out_scratch_flat.rs` |
| the slow wiring path no longer compiled as cold | 4274, C2, `ca432ef9f` | `src/open/outq.rs` |
| the chase walks only live chains once the last has started | 1deead7ce0, `c4-l2drain` | `src/open/out_tail_tour.rs` |

Only the drain's loop was taken from 1deead7ce0. That branch's other changes are left out.

The drain sits inside an existing `unsafe fn`. Its first loop keeps the old unchecked read and now stops
when the last chain has started. Its second loop reads with bounds checks. No new `unsafe` block is
added, but the code around an unchecked read changes, so the review treated it under B5. It found no soundness fault.

## Work saved

Cachegrind, two threads, 256 KiB 4-way last level, mean of four runs. Each window holds 19.8 MB of output.
Negative is less work than 0.5.43. The price is a share of ten-thread processor time.

| build | window | instructions | mispredictions | level-2 misses | low | central | high |
|---|---|---:|---:|---:|---:|---:|---:|
| all four, default | w00 | -1,248,561 | -9,054 | -3,188 | 0.40% | 0.53% | 0.64% |
| all four, default | w05 | -879,380 | -7,394 | -7,329 | 0.34% | 0.52% | 0.66% |
| all four, jcc32 | w00 | -990,845 | -11,687 | -7,958 | 0.42% | 0.62% | 0.79% |
| all four, jcc32 | w05 | -569,008 | -9,170 | -14,861 | 0.36% | 0.65% | 0.88% |
| drain only, default | w00 | -1,430,761 | -2,069 | +4,870 | 0.28% | 0.27% | 0.27% |
| drain only, default | w05 | -1,221,154 | -1,630 | +2,152 | 0.26% | 0.28% | 0.30% |
| trims only, default | w00 | +158,945 | -8,282 | -10,290 | 0.16% | 0.34% | 0.48% |
| trims only, default | w05 | +338,550 | -7,302 | -10,504 | 0.11% | 0.29% | 0.42% |

Level-2 misses vary by 1,000 to 8,000 between runs of one build, so that column is the least certain.
The drain's own price is below its author's forecast of 0.5% to 1.5%, and the whole is below the 0.8% to
2.3% that adding the two authors' forecasts gave.

## Time on a four-core VM

Xeon at 2.1 GHz, four threads, paired runs in rotated order, geometric mean of wall ratios with 95% intervals.
"Same" is a copy of the 0.5.43 binary.

| input | layout | rounds | same | all four |
|---|---|---:|---|---|
| Wikidata x4 | default | 24 | 1.003 [0.988, 1.018] | 0.995 [0.974, 1.017] |
| Wikidata x4 | jcc32 | 30 | | 0.995 [0.956, 1.036] |
| w00, 37 blocks | default | 96 | 1.009 [0.983, 1.035] | 1.008 [0.984, 1.033] |
| w05, 45 blocks | default | 96 | 1.035 [1.013, 1.057] | 1.011 [0.987, 1.036] |
| w00 | jcc32 | 48 | | 0.980 [0.948, 1.012] |

Nothing here shows a gain or a loss. On w05 a copy of the same binary reads 3.5% slower, with an interval that
excludes 1, so this VM's intervals are too narrow for files this short.

PR 4274 reported `distinct-40blk` slower on its own VM at four threads, 1.078 [1.009, 1.157]. That file
is not in the repository and was not rerun. w00 and w05 stand in for it here, and neither shows that
loss.

## Checks

413 library tests pass. Seven deliberate bugs were put in the drain, one at a time, and the differential
test against the eight-lane chase was run on each. It caught six. The seventh, walking the live lanes
forwards, goes wrong only when some chains end in one quantum while others go on. The random cases had
not met that, so a case built to do it was added. Run alone, it passes on the real loop and fails on
that bug.

CI's paired benchmark of the combination, on an EPYC 7763 at 1, 2 and 4 threads, showed no wall-time loss on
any file. Wikidata read 1.2% faster at one thread (0.2% to 2.1%). `random` read 0.9% faster too, and a second
one-thread Wikidata comparison in the same run read 1.000, so this is not evidence of a gain.

## When to return to this

The trims are PR 4274's, still separate commits there, and the review found no fault in them. Price them again
with the next C4 change. One gap to close first: no test fails if `seal_long_word_into_dict` stops comparing
the last byte of a long word.
