# A third candidate that keeps the memory rule: frozen before it is built

27 December. The last reader found the code exact and sound, and the frozen memory rule (J's peak at most 5% above shipped's on **any** input) broken by two lanes **and by one** on ordinary small files (`M-memory.md`). The rule is not moved, and nobody has waived it. So the candidate changes.
Nothing that decodes a symbol or a rank is touched.

## What the bytes are, on the repaired trees, one worker (nothing varies there)

| | bytes | why |
|---|---:|---|
| list of selector runs | 144,024 | room for the 18,002 selectors of the largest block, at every level |
| seven tables | 64,512 | as large as they are |
| state of the dense front, scratch of the tables | 57,600 | as large as they are |
| **all that one lane adds** | **266,136** | seen: +266,602 on every file with both kinds of block, 2.8 MB to 7.3 MB in all |
| what a pair adds to that | 390,000 to 1,560,000 and more | the second block's symbols, its list and tables, and the first one's plan that waits while the second is made |

## The changes

1. **The list grows to what a header asks for**: its number of selectors, at most 18,002, and the end mark. At level 1 some 2,000 of them, 16 KB for 144.
2. **Blocks are paired only in a file with enough full blocks**, so that what a pair holds beside is small against the file's own bytes: at least `A + B x workers` of them. A and B come from a sweep of the *repaired* trees (`target/cfe-mem/sweep.py`: base64 text, random bytes but one value, 60 letters in fours; 24 to 200 blocks; 1, 4, 10 and 20 workers)
   and are written below before the new trees are built.
3. **Below that, tiny blocks count for the window as they do in shipped.** They are uncounted only for the pairs' sake.

## Forecast

| | |
|---|---|
| one lane, one worker: `openssl` at level 1 (was +6.4%) | +2.8 to +3.6% |
| the same: blocks of 8,600 bytes by turns (+9.4%) | +4.0 to +4.8%: the nearest to the line |
| the same: 20,000 bytes by turns (+5.7%) | +2.4 to +3.1% |
| two lanes, one worker, files under the bound | as one lane, to 1% |
| model, Wikidata and h06, both arms | within 4 k a block of the repaired trees (735 and 1,213; 585 and 940): both files have more full blocks than any bound that is likely |
| guards (text, `cargo`, `librustc_driver`) | two lanes as one lane by counts, to 0.5% of U |

## Rules, before the build

- A median above +5% on any file that this campaign has (this page's, `M-memory.md`'s, the last reader's 31, the corpora) at one worker: **the rule has fired and the candidate stops.** At 4 and 10 workers medians of 15 runs beside a second set of shipped runs, since small files scatter there by more than 5% against themselves; a median above +5% whose range
  lies clear of shipped's stops it too, one inside the scatter is reported as not settled.
- If the bound leaves out Wikidata at ten workers (233 full blocks) it is not taken: the change would then buy the rule with the thing it is for. If it leaves out h06 (136) at ten workers, that is said, and nothing is done about it.
- More than 5 k a block lost on Wikidata: stop.
- The lists' new length is unsafe code's business (the assembly and `selectors` write and read them unseen): a reader who has not written it checks it, with guard pages and planted faults.

## The design changed after the sweeps, and before any two-lane tree with the change was measured (27 December, 04:25 UTC)

Change 2 above does not work as written, and by this page's own rule it is not taken: with random bytes but one value two lanes hold 5.9% more at ten workers in a file of 200 blocks, so a bound by blocks alone would have to be above Wikidata's 233. Tried on the *repaired* trees since, each measured and each dropped (`join/results/memory-sweeps/`):

| tried | dropped because |
|---|---|
| a block of 4 million bits or more is planned alone | blocks of 3.8 million (18 letters at random): +11.1% at ten workers, 168 blocks |
| a block of more than one bit for each byte of the level's block size is planned alone | 0.83 million bits (six letters, each three times): +10.0% at ten workers, 224 blocks |
| the second of a pair at most so many blocks from the front (simulated, `order.py`) | the most blocks that wait does not fall: it comes from the front being slow |
| a shorter window (simulated) | fewer wait, and workers wait instead: 24 for 40 costs 1.2 to 1.7% of the whole on x4 |

**What it depends on is what a plan holds**, 0.5 MB for a Wikidata block and 2.4 for the six letters, both of which write 0.89, and the decoder knows that when it has made one. So:

2'. **Blocks are paired while what that holds beside is within 5% of what the file holds in any case.** With W workers, F full blocks in the file, H the most that a planned full block has held so far with its symbols, and L what one writes on average so far: pairs while

        1.7 x W x H  <=  5% of (F x L  +  W x 0.6 MB x level)

    The left side is a bound seen in 106 measured cases of 16 kinds of block at 1 to 20 workers: none held more, and the worst kinds held just that (30.5 MB for 30.6). The second term on the right is what a worker holds at the least. Until a full block has been planned nothing is known and nothing is paired, so every worker's first block goes alone.
3'. While nothing is paired, tiny blocks count for the window.

By this rule, on those cases: none that would be paired is above 5%. Wikidata is paired at up to 11 workers, x4 at any number. **h06 (136 blocks) is paired at 4 workers and not at 6 or more**, although it would have kept the rule there (+0.0% to +0.2% measured): the bound is one for the worst. Its saving at ten workers is then one lane's, 940 and not 1,213.

Forecast besides the one above: on x4 at ten workers the first ten claims go alone, 10 of some 454 pairs: 2 to 4 thousand cycles a block of the mean less than the repaired tree's (the model of one worker does not see it, and is measured in builds that always pair).
Rules as above.

## The rule 2' was built, measured and is dropped (27 December, 04:36 UTC)

Built as written (`571675cce`), and it fails on both sides:

- **It leaves Wikidata out at ten workers**: 13 pairs of some 106. The estimate above took H from the file's first eight blocks (0.75 MB with symbols). The most that one of its blocks holds is 1.28 MB and its symbols, since a tape's buffer doubles as it grows. By the rule of this page it is not taken.
- **It learns too late.** 220 blocks of Wikidata and then 40 that hold 3.9 MB each: +6.7% at ten workers (medians of 3; 475.7 to 493.9 MB against 458.0 to 469.8). Every worker had claimed a pair when the first of them was planned. Any rule from what blocks *have* held has this hole.

At one worker it kept the rule on 82 files (most +4.4%, one lane's own), x4 kept 446 of 454 pairs, and Wikidata held 7.6% less than shipped. (`join/results/memory-sweeps/learned-rule-late.txt`)

## Third and last design, frozen before it is built

**A budget of extra blocks, which nothing that is learned about their size changes.** A decoder may have E large blocks more in hand than shipped would, with

        E  =  5% of (F x L  +  W x 0.6 MB x level)  /  (0.25 MB x level)

F: full blocks in the file; L: what one writes on average so far, at most the level's block size; W: workers. 2.25 MB at level 9 is a little above the most that one extra block cost in the sweeps: (two lanes less one lane) / (extra blocks out by `order.py`, some 17 at ten workers) = 2.1 MB for six letters three times each,
1.7 for four letters, 1.4 for fours after Wikidata. It is **not** the most that a block can hold (3.9 MB and its symbols seen), so this is a rule from measurements and not a proof.

1. **At most E second blocks of pairs** are claimed and not yet written. Else a claim is of one block.
2. **At most E blocks that count are claimed beyond shipped's own window** (4 a worker, tiny ones counted). This takes the place of "tiny blocks do not count", which let twice as many large blocks wait in a file like Wikidata: by simulation most of the extra there comes from that and not from the pairs.
3. **The second block's symbols go into a buffer from a common stock**, so there are at most E of those and not one for each worker that has ever read a pair.

What it gives, by the formula, and what that is worth by simulation (`order.py`'s costs; share of shipped's time; one lane 0.858, two lanes without a bound 0.823):

| | E | time |
|---|---:|---:|
| **Wikidata x4, 10 workers** | 19 | 0.821 to 0.823: all of it |
| Wikidata, 10 workers | 5 | 0.834 to 0.850: about half of what pairs give |
| Wikidata, 4 workers | 5 | all |
| h06, 10 workers | 3 | 0.846: about a third |
| either, 1 worker | 2 to 5 | all: one is enough |
| text, 52 blocks | 1 | (its blocks are the shipped reader's or alone in any case) |

**Whether this "leaves out" Wikidata at ten workers** is a matter of reading: some 50 of its 106 pairs are made, and about half of the pairs' gain is lost there. The target is x4, where nothing is lost. It is taken if at least 40% of the pairs on Wikidata at ten workers are made (43), and not if fewer.

Forecast: memory on every file of this page's list, the sweeps' and the late ones: medians at most +4.5% at 1, 4 and 10 workers. late-fours9 at ten workers +1 to +4% (was +6.7%); six letters three times each, 224 blocks, +2 to +4.5% (was +10.0%); Wikidata -8 to 0%.
Model of one worker: as the repaired trees', to 4 k a block.

**If a median is above +5% on any of them, clear of the scatter, two lanes are stopped by the memory rule and there is no fourth design in this campaign.** The result is then written for one lane as it is, 585 k against the line of 600.

## The budget as built: what the runs say, and the last test, written before it is run (27 December, 04:52 UTC)

Built as frozen (15 claim tests pass on both arms). x4 at ten workers makes 430 to 448 of its pairs (median 438 of 454), Wikidata 40 to 48 (median 44 over 15 runs, where 43 were asked and 104 to 106 are made without a bound), h06 13 to 17.

- One worker, 82 files: all under the line, the most +4.4% (one lane's own).
- Corpora at 4 and 10 workers: from -6.9% (Wikidata, 10) to +3.3% (text, 4).
- Late ones: at most +4.2% (was +6.7%).
- The sweeps by medians of 5: four above +5% (fours9-128 at 4 workers +6.6%; at 10 workers nz-150 +6.9%, nz-100 +5.6%, q-150 +5.6%). **By medians of 15 beside a second set of shipped runs, as this page asks: +4.7%, +4.6%, +4.1%, +4.6%.** Medians of 5 are off by up to 2.3 points here.
- **Base64 text, 100 blocks, 10 workers: +5.5% by 15 runs** (213.2 to 226.2 MB against 205.7 to 214.5, second set to 216.6). Above the line and not clear of the scatter: *not settled* by the rule above.

(`join/results/memory-sweeps/budget-rule.txt`, `budget-rule-15-runs.txt`)

**The last test.** 61 runs a file at ten workers, shipped twice. The files: base64-100, and the two kinds that hold the most symbols just behind the places where E goes up by one, where the bound is weakest by its own formula: base64 and nz with 42, 92 and 142 blocks (E = 2, 3, 4).
A median above +5% on any of the seven stops two lanes, whatever the range. Nothing is measured again after that, and nothing in the rule is changed for it.
Expected: +4 to +5%, and I do not know on which side base64-100 falls.

## Verdict: two lanes are stopped by the memory rule (27 December, 05:07 UTC)

Ten workers, 61 runs a file, medians against shipped; the second set of shipped runs is within 0.6% of the first everywhere.

| file | shipped, MB | two lanes | one lane |
|---|---:|---:|---:|
| base64, 42 blocks | 140.1 | +3.9% | +1.4% |
| 92 | 196.3 | +4.4% | +1.3% |
| 100 | 208.3 | +4.9% | +1.2% |
| 142 | 249.5 | +4.9% | +0.8% |
| random bytes but one value, 42 | 122.0 | +4.2% | +2.0% |
| 92 | 175.7 | **+5.7%** | +1.4% |
| 142 | 229.0 | **+5.3%** | +0.8% |

Two of the seven are above +5%. As written before the test: two lanes stop, nothing is measured again, there is no fourth design.

What can be said for whoever decides about the rule, and changes nothing in the verdict: the excess is 0.3 and 0.7 points, on bytes made at random without one value; without the budget it was up to 14%. On Wikidata two lanes hold 6.9% *less* than shipped at ten workers, on h06 0.8% less, on
the other corpora at most 3.3% more (text, 4 workers), on 82 files at one worker at most 4.4% more, which is one lane's own.

**What goes on is one lane with the list that grows**, against its own two lines: memory (to be measured on the whole list at 4 and 10 workers by 15 runs), and 585 k saved a block where 600 were asked, which it does not meet and which is not moved.
Two lanes are kept as an arm that is exact and stopped, checked like the other so that a waiver would find it ready.

## Added later (27 December, 06:55 UTC): two lanes are further over the line than this page knew

An independent reader of the pool (`join/results/rc3/readers.json`) found what the budget E assumes and must not: that blocks still to come write as much as those already seen. **Where large full blocks come before many small ones, two lanes hold 11 to 17% more than shipped.** The verdict above needed no more; "the excess is 0.3 and 0.7 points" was
true of the seven files and is not true of all.

One lane had its own trouble with the rule, found the same day by another reader and mended: `O-one-lane-memory.md`.
