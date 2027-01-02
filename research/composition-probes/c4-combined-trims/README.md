# The combined C4 trims on 0.5.43

**Question.** Do PR 4274's three rank and wiring trims and the drain compaction of
`research/c4-bwt-latency` (1deead7ce0), together on 0.5.43, save enough of `decode_parallel` on Wikidata
x4 at ten threads for an i9 run to resolve? [RULE.md](RULE.md) was written before the combined build
was counted or timed.

**Answer.** Yes on paper, so one i9 run is registered (`bench-c4-combined-trims-i9`). The combination is priced
at 0.52% to 0.65% of ten-thread processor time, and 0.34% in the worst cell of the price range. No
wall-time gain is measured yet.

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
added, but the code around an unchecked read changes, so the review should treat it under B5.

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
loss. The i9 run has ten threads only, so CI's paired benchmark is what covers one to four.

## Checks

413 library tests pass. Seven deliberate bugs were put in the drain, one at a time, and the differential
test against the eight-lane chase was run on each. It caught six. The seventh, walking the live lanes
forwards, goes wrong only when some chains end in one quantum while others go on. The random cases had
not met that, so a case built to do it was added. Run alone, it passes on the real loop and fails on
that bug.

## The i9 run

The plan, inputs, rounds and rule are those of `bench-v0541-c4-i9`, whose pooled interval on x4 was 0.28% either
side. Forecast for x4: 0.990 to 0.998. At 0.995 the plan would find the gain in more than nine runs of
ten. It runs after the 0.5.43 History runs, PR 4244's second batch, PR 4250 and PR 4271. If one of them
changes `src/open`, the patch is rebased and reviewed again before the run.
