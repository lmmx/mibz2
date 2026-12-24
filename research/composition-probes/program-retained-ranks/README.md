# Whole passes the fresh whole-output route still runs, and the facts that make them unnecessary

Investigation `decoder-composition--program-retained-ranks`, from master `0164e72d` (0.5.35).
Route: `decode_parallel` -> `placed::contiguous::budget` -> `OpenCells::try_program` -> `Program::emit`.

## Observation (exploratory, before the rule below)

4-vCPU Xeon @ 2.30 GHz VM, TSC laps round each stage, Wikidata x1, two workers, minimum of 9.
Million cycles, share of the instrumented worker total:

| Huffman | front | pass 1 | strip coordinates | node build | elimination | seal | wire | RLE1 edit | chase | emit |
|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| 91.8 | 70.5 | 71.2 | 4.5 | 28.5 | 59.1 | 28.4 | 32.2 | 8.7 | 56.5 | 191.7 |
| 14.2% | 10.9% | 11.0% | 0.7% | 4.4% | 9.2% | 4.4% | 5.0% | 1.3% | 8.8% | 29.7% |

## Two contracts

**A. `ret_start` in retained coordinates.** All 233 Open blocks are captured as Programs, and a
capture turns retained ranks off (`RankSkipProgram`), because the RLE1 edit needs `ret_start[b]`:
how many retained rows precede row `C[b]`. Only the absolute-coordinate constructor records it. The
number is `C[b]` less the thick rows before it, one scan of the strips Pass 1 already wrote. Given
that, the Program can take the retained constructor, and the absolute strip coordinates, the image
order array and the append-and-close node build are not run at all.

**B. Queue addresses from the front's byte counts.** Pass 1 grows 256 queues through a chunk
allocator because it does not know their sizes. The front has already counted each byte's rows
(`Runs::counts`). That bounds the byte's retained rows, so byte `a`'s queue can sit at its own
F-bucket address `C[a] + 16a`, contiguous. Chunk links, overflow chunks, the capacity check on each
run and wiring's refills all go. Unlike `split-flatq`, the front does not change and no block pays a
speculative entry. Cost: a sparse address range of about 2n bytes a worker, zeroed on demand.

## Frozen rule (written before either is built)

- **Exact:** output, or error kind, block and bit, equal to unmodified 0.5.35 on Wikidata, the
  generated corpora and mutated files, and the same `Program` accept or refuse decision on each block.
- **Primary:** `decode_parallel`, fresh output, whole call, Wikidata x1 and a held-out distinct
  Wikidata chunk no block of which is used for tuning, paired and rotated, in the default and the
  JCC-32B builds. **CONTINUE** to an i9 registration if the ratio's upper 95% bound is below 0.985 on
  both corpora in both builds; an arm that adds nothing to A by the same data is dropped.
- **STOP** an arm whose own stages (pass 1 to wire) do not fall. One distinct rescue each.
- VM results decide only whether an i9 run is worth asking for. No default changes here.

Predictions, whole call: A 0.965 to 0.98; B a further 0.97 to 0.99.

## Result (23 December 2026)

[Journal](../../../docs/journal/2026-12-23-front-writes-the-first-pass.md). By the rule above:

| arm | verdict | whole call, later calls, default / JCC-32B |
|---|---|---|
| A, `program-ranks` | exact; misses the 0.985 line alone, kept as the base of the next | 0.982 [0.976, 0.989] / 0.983 [0.978, 0.988] |
| B, queues at F-bucket addresses | **STOP**, by an oracle: exact sizes given free save about 2 of 71 Mcycles in pass 1 and cost 2 to 3 in wiring | not timed |
| D, `program-split`: B's rescue, thick runs told apart in the front | exact, passed on Wikidata; dropped, the next is faster everywhere | 0.968 [0.960, 0.977] / 0.969 [0.963, 0.974] |
| **E, `front-ranks`**: the front queues the ranks | exact; **CONTINUE to the i9** | 0.924 [0.915, 0.932] / 0.925 [0.917, 0.933] |

D and E were not in the frozen text: B's STOP led to D, and D's stage times to E. The exactness and
primary rules applied to them unchanged. The symbol floor and literal ceiling in `ranks.rs` were set
after `runs` came out 1 to 3% slower; the chunks `h02` and `h07` were first read after that.

- `results/pair-vm-0.txt`: A and D on Wikidata, 20 rounds, before E existed (their figures above).
- `results/pair-vm-1.txt`: all arms, Wikidata and held-out `h05`, before the two limits.
- `results/pair-vm-2.txt`, `guards-vm-4.txt`: with them, beside an A/A copy; `h02` is new.
- `results/pair-vm-3-final.txt`: the final source, 16 rounds, A/A copy; `h07` is new.
- `results/pair-vm-5-corrected-base.txt`: **the figures to quote**, 40 rounds: E is 0.901 [0.874, 0.928] / 0.929 [0.911, 0.947] on
  Wikidata and 0.925 [0.907, 0.944] / 0.909 [0.876, 0.944] on `h07`. In every earlier run the base carried an unused recorder in
  three functions (journal, section 5); here `oldbase` is that build and `base` has master's code. `pair-vm-4` is a noisy 16-round try.
- `results/guards-vm-1-contended.txt` ran beside a test suite: not evidence. `guards-vm-2.txt` and `-3.txt` are the `runs`
  slowdown before it was understood.
- `results/stages-final.txt`: cycles by stage. `stopped/`: B's and D's code.
- Held-out inputs: `hNN` is 12 MiB of chunk `cNN` of `bench-data:prefix/wikidata-20261214` (first 12 MiB of
  c05 and c07, last of c02), cut to whole blocks by `examples/windows`.

`pair.py` runs `examples/fresh_call.rs` builds; `examples/fresh_mutants.rs` compares damaged files between
builds. `i9/` is the registered recipe `bench-front-ranks-i9`.

## i9 readback, 24 December 2026: SMALL GAIN

Run `front-ranks/run-20261223T233056Z` at `7e5f5508`; `results/i9/verdict.txt`, reproduced offline by `score.py`.
Whole process, 10 threads, 12 rounds, default / JCC-32B:

| input | ratio | predicted |
|---|---|---|
| Wikidata x4 | 0.960 [0.952, 0.967] / 0.967 [0.951, 0.983] | 0.960 to 0.980: met |
| distinct blocks | 0.987 [0.979, 0.995] / 0.988 [0.983, 0.992] | 0.950 to 0.975: **missed** |

Guards: `records` 1.019 and `random` 1.020 are over 1.015, in the JCC-32B build only (0.985 and 1.002 in the
default); every guard's wall interval includes 1. `random`'s CPU time there is 1.027 [1.003, 1.051]. Not settled.
Peak RSS is within 1.4%.

**Why distinct missed (found after the verdict; it does not change it).** Distinct is 2.49 GiB of output. The
direct route stops at 1 GiB (`MAX_OUTPUT`), discards that, and the stream route decodes everything again. This
feature only reaches the discarded part. The `decode_parallel` call alone (`results/i9/split-wall.txt`, by `split_wall.py`) is
0.931 / 0.923 on x4 and 0.987 / 0.986 on distinct, and distinct costs 2.67 ms of CPU a block against 1.55.
#3628 removes the second decode. Composed with it on the VM, an input over 1 GiB (Wikidata x8) gains 0.907
[0.881, 0.934] from this feature, against 0.982 [0.961, 1.004] without it (`results/over-1gib-vm.txt`, `quad.py`).

**Next, by the frozen rule: compose first.** After #3628 lands, register this feature again on top of it.

## Composition with #3628 and #3925 (24 December 2026; frozen before any timing below)

**One contract, three copies.** `ret_start`, the retained rank of each byte's first row, is supplied by #3925 (M1, inside the
node build), #3936 (arm R, one pass over the strips) and this branch (`program-ranks`, inside the node build). They are the same
number for the same reader, so their gains (0.98 here, 0.981 on #3936's x4) are one gain. `front-ranks` contains it. #3925's M2
(skip the injectivity check of the records) has nothing left to skip where there are no records. Its **M3**, AVX2 wiring on a
Program's bands, is separate: `front-ranks` still wires those bands with the portable loop.

**Arms.** One source: this branch, with #3628 at 37026838 and M3 behind `program-wire-avx2`.

| arm | features | what it prices |
|---|---|---|
| `once` | none | the base: one decode above 1 GiB, shipped front |
| `prog` | `program-ranks` | the shared contract alone |
| `progw` | `program-ranks`, `program-wire-avx2` | #3925 without M2 |
| `ranks` | `front-ranks` | this branch |
| `stack` | `front-ranks`, `program-wire-avx2` | the composition |

**Inputs.** Wikidata x1 and held-out `h07` (whole calls after the first, 4 workers); 1,832 distinct blocks, 1.4 GB out, over
the old 1 GiB limit.

**Rule.** M3 joins the candidate only if, over `ranks`: instructions and simulated mispredicted branches both fall on Wikidata x1, and
the paired whole call's upper 95% bound is at most 1.005 with the point below 1 on both inputs in both code layouts. Otherwise the
candidate is `front-ranks` alone and M3 returns to #3925. The candidate goes to a new i9 registration if its ratio to `once` has
an upper bound below 0.97 on the distinct corpus. No VM result changes a default.

**Predictions.** `ranks`/`once` 0.90 to 0.93 on x1 and `h07`, 0.91 to 0.94 on the distinct corpus. `stack`/`ranks` 0.985 to 0.997.
`progw`/`once` 0.965 to 0.985, so `stack`/`once` is well short of the product of `ranks`/`once` and `progw`/`once`.

**Rounds, fixed after a first look.** The rule did not say how many. The first runs (`results/compose-vm-1.txt`) left two cells too
wide to judge: `stack` against `ranks`, and the distinct corpus at 12 rounds. One extension, fixed before it ran: 40 fresh rounds of
`stack` against `ranks` on each input and layout, and 40 of `once`, `ranks` and `stack` on the distinct corpus. Those rounds alone decide.

**Read back, by that rule** (`results/compose-vm-1.txt`; every output hash agrees):

| comparison | x1 | held-out `h07` | 1,832 distinct blocks |
|---|---|---|---|
| `ranks` / `once`, default | 0.919 [0.894, 0.945] | 0.917 [0.889, 0.946] | **0.941 [0.922, 0.961]** |
| `ranks` / `once`, JCC-32B | 0.915 [0.895, 0.936] | 0.915 [0.873, 0.960] | not run |
| `stack` / `ranks`, default | 1.004 [0.990, 1.018] | 0.998 [0.983, 1.013] | |
| `stack` / `ranks`, JCC-32B | 0.998 [0.986, 1.009] | 0.991 [0.975, 1.006] | |

- **M3 is left out.** It removes 0.4% of the call's instructions and 2.7% of its mispredicted branches, and no whole call shows it. It
  stays with #3925, unharmed: this says it is too small to see here, not that it is slow.
- **`prog` and `progw` are not resolved** on x1 (0.981 [0.958, 1.006], 0.991 [0.964, 1.018]). The shared contract is counted once, inside `front-ranks`.
- **The candidate is `front-ranks` alone**, on #3628. Its acceptance run is registered in `adopt/`.
- The predictions for `ranks` held. `stack`/`ranks` was to be 0.985 to 0.997; three of four points lie outside it.

## Small blocks (24 December 2026; frozen before the repair is timed)

Review 6495633106 found that files with small blocks get slower: 1.049 [1.026, 1.074] at `bzip2 -1` and 1.145 [1.123, 1.169] at
`-2`. The front takes its queues' chunks only from a buffer as long as the block. That holds 48 chunks at `-1`, for up to 256
queues, and when they run out the block is done again from the start. The shipped queues spill instead. No recipe had such a file.

**Repair.** The buffer has room for one part-filled chunk a byte (256 x 2 KiB) beyond the block's length. A block the open kernel admits
as dense keeps at most 27% of its rows, so its full chunks and one part-filled chunk a byte then always fit.

**Rule.** Wikidata's first 60 MB recompressed at each level, 4 workers, 24 paired rounds, default build: `fixed` over `once` has an upper
95% bound below 1 at `-1` and `-2`, and at most 1.015 at `-3` and `-4`; `fixed` over `ranks` (this front before the repair) has an upper
bound of at most 1.015 on Wikidata x1, 40 rounds. Outputs agree. Peak RSS of `fixed` at most 1.02 of `once` on Wikidata x4.
The reviewer's trial of the same change gave 0.704 at `-1` and 0.720 at `-2`, so I predict 0.68 to 0.76 there, and x1 within 1%.

**Read back** (`results/small-blocks-vm.txt`). `-1` 0.696 [0.691, 0.701], `-2` 0.726 [0.719, 0.732], `-3` 0.985 [0.972, 0.998], x1 0.994 [0.985, 1.002] of
the unrepaired front, peak RSS on x4 1.002. **`-4` fails**: 1.012 [0.998, 1.025], limit 1.015.

**Why.** No work is repeated at `-4`: all 147 blocks are taken, in 12% fewer instructions. Later calls take about 450 more page faults, and the
system time cancels the gain. With glibc's mmap and trim thresholds fixed, `-3` and `-4` take 0.88 and 0.92 of the base's time.
The front reserves its strip list by each block's symbol count, so a longer block reallocates it.

**Second repair, frozen before timing.** Reserve by the block's bound instead, `max_len / 17 + 4` strips: the same for every block of a file, and
never more than before at full size. The same limits apply, on 24 fresh rounds at each level and 40 on x1. If `-4` fails again, the front declines
blocks bounded under 500,000 rows. If the limits hold, the recipe gains recompressed Wikidata at `-1`, `-2` and `-4`.

**Read back: passes** (`results/small-blocks-vm.txt`, all outputs agree). Over the base: `-1` 0.684 [0.678, 0.689], `-2` 0.686 [0.674, 0.699], `-3` 0.878
[0.866, 0.890], `-4` 0.910 [0.898, 0.922]. Over the unrepaired front, x1 1.005 [0.996, 1.014]. The files that lost now gain the most.

## Blocks of very many strips (24 December 2026; frozen before the repair is timed)

Review 6497387368: the constructor always declines a block over 21,844 strips (its 16-bit node limit), but the front finds that out only at the end,
so the block is read twice. On made-up log lines it counted 17 to 20% more instructions than without the feature. No natural file it tried has one.

**Repair.** A run has more than 16 rows exactly when four run symbols follow its literal and either a fifth does or one of the four is `RUNB`. The
front counts that from its two bitmaps, before the runs are read, and declines a block that is certain to be refused: over 21,844 strips, or over the
dense cap's 16,384 where the literals alone put the block in that tier.

**Rule.** Log lines from 700 and from 300 templates, 40 MB each, 4 workers, 24 paired rounds: `fixed3` over `once` at most 1.02 (upper 95% bound).
450 templates are held to the same bound: added before
timing, since 300 falls just under the limit and 700 is only partly over it. Wikidata x1, 40 rounds: over the head before this repair, at most 1.015. Outputs agree.

**First rounds** (`results/many-strips-vm.txt`): `fixed3`/`once` 0.835 [0.812, 0.859] at 300 templates, 1.009 [0.985, 1.032] at 450 (1.137 [1.108, 1.167] before) and
0.980 [0.961, 0.999] at 700; x1 1.011 [0.983, 1.040] of the head before. 450 and x1 miss their bounds by the width of the interval, on a noisier
machine than earlier in the day. One extension, fixed before it ran: 100 fresh rounds of each. Those rounds alone decide those two cells.

**The extension fails both** (`results/many-strips-vm.txt`): 450 templates 1.040 [1.027, 1.053], x1 1.008 [0.997, 1.019]. On x1 the check itself cost little; compiled
inside the loop's function it made that loop 1.3% longer. So the attempt is now three functions (bitmaps, the checks, the loop), and
a block is counted only if its run symbols could make that many strips.

**Same limits, frozen before these timings:** 100 fresh rounds each of `fixed5` over `once` at 450 templates and over the reviewed head's front (`fixed2`) on
x1, and 24 at 300 and 700. On x1 the front must also run no more instructions than `fixed2`'s, 598.2 M. If 450 alone fails, the repair stays and its
remaining loss is stated: it is then a smaller loss on a rare input, at no cost elsewhere. If x1 fails, the repair is dropped.

**Read back, and kept with its misses stated.** x1 1.005 [0.996, 1.014] passes its time limit. The front's instructions there are 598.66 M against a limit of 598.2 M, 0.07% over: that limit was
badly set, since the reading was already known when it was written. 450 templates **fail**: 1.038 [1.025, 1.051], from 1.137. 700 is unresolved
at 24 rounds, 0.991 [0.939, 1.045]. 300 gains, 0.829 [0.784, 0.877]. `-1`, `-2` and `-4` stay at 0.687, 0.701 and 0.897.

By the letter of the rule this is not a pass. It is kept because the worst case found goes from 14% to 4% and nothing measurable is paid on Wikidata.
**Known cost:** a block of 22,000 strips or more is about 4% slower than without the feature: its bitmaps are built twice.
