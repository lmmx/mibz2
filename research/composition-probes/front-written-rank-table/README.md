# English Wikipedia's fallback route: the MTF front writes the backward table

Investigation `decoder-composition--front-written-rank-table`, 24 December 2026, on `9eaca3b5`. English Wikipedia
articles are a secondary target; Wikidata x4 stays the objective and is measured apart. The mechanism, predictions and
rule were pushed in [PREDICTIONS.md](PREDICTIONS.md) before the prototype ran.

**Verdict: carry on to a production patch, by the frozen rule.** The production patch is in `src/`. It is not shown to
meet the performance policy, which asks for a gain on Wikidata or `text`: neither gains here.

## What changes

The shipped front writes run records and a second pass turns them into the backward table, because an entry's bucket
base needs the whole block's counts. Now the front writes `byte | rank << 8` for each row itself, and each step of the walk
adds its byte's base from a 1 KiB array. The records and the second pass go; the table keeps its size.

Only the direct `decode_parallel` route does this, and only for a block whose literals alone show that Open would refuse
it (at least 21 per 100 rows of `max_len`). A block with fewer symbols than that, as every full Wikidata block here is, is
turned away by one comparison and runs the shipped kernel, whose 791 instructions are unchanged but for addresses.

## Result: the prototype against the rule

Ratios of the candidate to the shipped decoder, 16 paired rounds in random order, 95% intervals, on a 4-vCPU VM. A/A is a
copy of the shipped binary. Output equalled libbzip2's on every file at one and four workers.

| windows | workers | whole call | A/A |
|---|--:|--:|--:|
| the 12 pinned | 1 | **0.890** [0.835, 0.949] | 0.963 [0.895, 1.035] |
| | 4 | **0.912** [0.883, 0.941] | 0.973 [0.945, 1.001] |
| the 12 held out | 1 | 0.962 [0.936, 0.989] | 0.992 [0.963, 1.022] |
| | 4 | 0.898 [0.861, 0.936] | 1.011 [0.965, 1.058] |

| stages, one worker, pinned windows | predicted | measured |
|---|--:|--:|
| R1 front, against front + fill | 0.72 | 0.720 [0.660, 0.786] |
| R2 walk and join | 1.06 | 1.003 [0.947, 1.062] |
| R3 front + fill + walk | 0.92 | 0.875 [0.815, 0.939] |

The rule asked for R3 under 0.95 and both whole calls' intervals below 0.97, and the pinned windows meet it. The held-out
ones repeat it at four workers, but at one the gain is smaller (R3 0.940, walk 1.062) and its interval reaches 0.989. The
stage medians put the one-worker gain at 4 to 7%.

**One check failed on the prototype:** Wikidata's call at one worker had to be inside the A/A's interval and was just outside
(1.009 against [0.986, 1.007]). The prototype ran its new front on Wikidata's blocks as far as the literal count. The
production version turns them away before any work, and was measured again below.

## Result: the production version

Fresh processes, `dpair.py`; 24 rounds on enwiki, 40 on Wikidata and `text`.

| corpus | workers | whole call | A/A |
|---|--:|--:|--:|
| enwiki, 12 pinned | 1 | 0.960 [0.908, 1.014] | 1.034 [0.974, 1.098] |
| | 4 | **0.901** [0.883, 0.919] | 0.991 [0.964, 1.019] |
| Wikidata | 1 | 0.991 [0.948, 1.036] | 0.985 [0.943, 1.029] |
| | 4 | 0.994 [0.970, 1.018] | 0.989 [0.962, 1.018] |
| `text`, one call a process | 1 | 1.006 [0.954, 1.060] | 0.994 [0.945, 1.046] |
| | 4 | 1.008 [0.977, 1.040] | 1.033 [1.000, 1.068] |
| `text`, best of 8 calls a process | 4 | **1.071** [1.040, 1.103] | 1.014 [0.979, 1.050] |

**`text` gains nothing.** Six of its 11 blocks take the new path; their fill is cheaper to begin with.

**Repeated calls on `text` are 7% slower at four workers,** and the cause looks like the allocator, not the kernel. Over eight calls the
candidate took about 27,000 minor faults against 13,000 to 19,000, in the output's first writes. With glibc's mmap threshold
fixed, the faults agree (30,600 and 32,200) and so does the time (0.994 [0.971, 1.018]). So by default the shipped arm more often gets the
previous call's freed output back. A first guess, that mixed blocks regrow the table, was tested and wrong: reserving the
larger table at once changed no fault count, and that change was dropped.

## Correctness

- `check_front_table` compares the table, entry for entry, and the walk with the scalar front's and `bwt::walk`: 20,739 generated
  blocks written, and each block it leaves to the shipped path is one the shipped kernel leaves too.
- Every refusal falls back to the shipped front, which gives the exact error.
- MIRI_LINE
- MUTANT_LINE

## What is not claimed

- Nothing was run on the i9. Its caches and fill buffers differ, and the direct route's default starts at eight cores.
- `records` and `random` take the column route, untouched; their intervals here are too wide to say more.
- No hardware counters were read on this VM.

## Reproduce

`prototype.patch` applies to `9eaca3b5` and carries the stage clocks; `REL=1` selects the candidate, `W` the workers. `pair.py`
ran the prototype, `dpair.py` the production version through `dp.rs.txt` (as `examples/dp.rs`), and `mutants.py` the
mutants. Windows: `enwiki-fallback-route/results/windows.tsv` (PR #3973); held out: 2 MB at `(i + 1) * 26008885529 / 13`.
`results/pair-*` are the prototype's rounds, `results/prod-*` the production version's; `prod-text1-w4` is one call a
process, and `prod-text-w4` is the fixed-threshold run. The default-allocator run of eight calls was overwritten: only its summary above is left.
