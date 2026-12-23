# Three costs the model could not see: a block built twice, one searched for every page, and a cap fitted to one file

23 December 2026. Investigations `open-admission-recrossover` and `capture-refusal-reuses-construction`.
Everything timed here is a 4-core VM. The i9 comparison is written and not yet run, and nothing is adopted.

## How they turned up

The cost planner had never been applied to the 1,200 distinct Wikidata blocks. Exact counts were taken
for them (the harness reproduces the published table for the benchmark file byte for byte), stage prices
were fitted on the benchmark file, and each stage was predicted on the distinct blocks. **Every Open stage
came within 15%.** There is no hidden price in the stages. What did not fit was the blocks that take
another path, and the benchmark file has none.

| per full block | benchmark file | 1,200 distinct | ratio |
|---|--:|--:|--:|
| Huffman symbols | 107,171 | 178,458 | 1.67 |
| retained rows m | 114,024 | 201,056 | 1.76 |
| elimination steps | 11,455 | 14,328 | 1.25 |
| thick strips | 3,240 | 3,151 | 0.97 |
| full blocks refused by Open | 0 of 233 | **21 of 948** | |

## 1. The cap

Open takes a block only if its retained rows are at most 0.27 n. That was set on 27 November from the
benchmark's blocks (largest 0.257) and that day's kernels, when Segmented won from about 0.20. Open is
much faster now. Same blocks, four workers at once, inversion through RLE1 and CRC:

| retained rows / n | distinct Wikidata: blocks, Open / Segmented | other files: blocks, Open / Segmented |
|---|--:|--:|
| 0.20 to 0.25 | 671, 0.52 | 6, 0.72 |
| 0.25 to 0.27 | 138, 0.60 | 2, 0.74 |
| **0.27 to 0.33 (refused today)** | **21, 0.62** (21 of 21 faster) | 7, 0.84 to 1.00 |
| 0.33 to 0.36 | none | 9, 0.89 |
| 0.36 to 0.40 | none | 7, 1.11 |
| 0.40 to 0.50 | none | 24, 1.27 to 1.78 |

A refused block costs the shipped decoder 6.4 ms against 2.9 in Open: 2.2% of the bytes, about 6% of the
CPU. Those 21 are all in the first 1,200 blocks. **1,487 full blocks from later in the same prefix
have none**, so over a longer stretch of the dump the gain is nearer 1% than 3%.

## 2. The second construction

`decode_parallel`'s direct route builds a block, then tries to capture it as a program to spell later. The
capture edits the RLE1 counts into the dictionary and refuses past 4,096 of them. **On a refusal the finished
construction was dropped and the same one built again.** The refusal leaves it whole, by its own contract, so
the change is to walk it.

| | shipped | one construction |
|---|--:|--:|
| constructions, crate sources (`libc`, `fearless_simd`, `syn`), 19 blocks | 16 | 9 |
| constructions, this repository's JSON, 27 MB | 21 | 13 |
| planning a refused block, default / aligned | 1 | **0.74 / 0.77** |
| instructions, whole decode, crate sources / JSON | 1 | 0.92 / 0.95 |
| call, crate sources, default / aligned | 1 | 0.923 [0.901, 0.944] / 0.915 [0.885, 0.950] |
| call, JSON, default / aligned | 1 | 0.926 [0.892, 0.956] / 0.965 [0.939, 0.989] |

The JSON A/A ran at 0.942 [0.882, 0.991] in the default build, so that cell shows little on its own. Counts and
instructions do not depend on the machine's noise.

**How common it is.** Indented JSON and generated bindings. Not Wikidata, not `text`, and not this
repository's Rust, Python, HTML or TSV, none of which was built even once. The benchmark set cannot show
it, which is why it lasted. In a profile, a block built twice looks
like a slow induction.

It also moved the first table. With the rebuild, Open looked no better than Segmented off Wikidata at
0.27 (1.31 on two blocks), and the cap looked right.

## 2b. The third cost, found by a guardrail

**CI's bench refuted a claim made here, that no guardrail changes path.** With the cap raised, `runs` at 4 threads was
51% slower [48.9, 53.0], reproduced on the VM (28 to 70 ms). Its text is long runs of three letters, so nearly
every coded byte belongs to an RLE1 run.

Open inverted it well. The settle did not. A page whose runs would grow over pages not yet read is put off, and
nothing moves on, so each later page searches the whole region again. In the end the block passes twice its
length, is declined, and is inverted again. The test for that length was second; asked first, it answers on the
page that shows it.

| `runs`, 4 threads, VM | cap 0.27 | cap 0.33 | and declined early |
|---|--:|--:|--:|
| call | 28.4 ms | 70.0 | **26.7** |
| bytes searched for runs, 20 MB of such text | | 21.7 million | 41 thousand |

**The shipped decoder has this without any cap change**, for such a block under 0.27 n. A 60 MB file of the same kind of
text takes 89.8 ms at 4 threads in v0.5.35 and 53.7 with the repair alone (ten rounds, ranges apart). No
benchmark file has one.

## 2c. The same finding from another direction

[#3932](https://github.com/lmmx/mibz2/pull/3932) reached the double construction and the cap independently the same day. It
counted 32 refused full blocks in all 3,532 of the prefix, and stopped caps of 0.33 n and up: between 0.30 and
0.33 n other data loses (median 0.976, worst 1.47), and the Wikidata blocks end at 0.302 n. This entry's own seven
such blocks had looked favourable. **The cap here is now 0.30 n**, theirs. The two measure one saving, not two.

## 3. Tried and dropped

**Raising the 4,096 limit** so that these blocks are captured after all. 10 of 15 are, and it is slower
than walking them: plan time 0.93 against 0.83 on crate sources, 0.82 against 0.77 on JSON. Finding and
checking thousands of counts costs more than the walk it saves.

**A capped first pass being slower than an uncapped one.** A first run suggested 12% on all 927 opened blocks. The
A/A arm moved as much, and so did the finish stage, which never sees the cap. Noise.

## 4. The change

Branch `fix/direct-route-one-construction`, all safe Rust.

1. A refused capture is walked by the streaming workers' settle. A block past the cap goes to Segmented on the
   count just taken; it used to be counted twice.
2. The settle declines a block of long runs before deferring it. Neither of these changes a block's route.
3. The cap becomes min(270,000, 0.30 n). The r/n limit of 0.21 stays, so `text` keeps its route.

All three together, 4 threads: `runs` 29.9 ms against 30.8 in v0.5.35, and 60 dense Wikidata blocks 49.0 against 55.9
(wide ranges).

327 library tests pass. More than 2,000 damaged files (crate sources, JSON, Python, distinct Wikidata, `runs`) give the stream
decoder's bytes, or its error, block and bit; the new path ran 2,200 times or more in them.

## 5. Predictions that missed

| | predicted | measured |
|---|---|---|
| Open / Segmented on the refused blocks, one thread | 0.85 | not isolated: 0.42 against the shipped route, planning only |
| the same, four workers | 0.72 (0.55 to 0.95) | 0.62 to 0.71, in range |
| text at 0.40 to 0.50 | 1.25 (1.00 to 1.60) | 1.27 to 1.78 over all files, above the range at the top |
| distinct call, cap raised | 0.965 (0.94 to 0.985) | 0.967, 0.975 |
| instructions a refused block | 0.68 of planning | measured for the whole decode only |
| last-level cache references | 0.35 | not measured |
| no guardrail changes path | none | `runs` did: 51% slower until repaired |
| `hits`: plan 0.55 of shipped | 0.45 to 0.75 | 0.82 to 0.93, missed |

## 6. Next

`bench-one-construction-i9` compares v0.5.35 with the first two changes, and with all three, at ten threads, the only place this route is
public. Its predictions and rule are in
`research/composition-probes/capture-refusal-reuses-construction/i9/PREDICTIONS.md`. The recipe needs an independent
review and a queue row, which the `one-construction-i9-queue` card covers. The production branch waits for the result, under #3932's card `open-build-once`.

**Seen and left alone.** Heavily indented JSON (60 MB from 1.9 MB) outgrows the direct route's 24-times output
budget, so the whole attempt is dropped and the file decoded again. That is the budget
`contiguous-large-output` (#3628) holds.
