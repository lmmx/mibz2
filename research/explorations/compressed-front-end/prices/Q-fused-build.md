# The fifth candidate while it is built: what was done otherwise than the forecast says, and how memory is measured

Written 27 December, 08:38 UTC, with the two halves tried apart and joined for the first time, before the joined decoder has been priced and before its memory at more than one worker is known. `P-fused.md` stays as it was frozen: its figures, its lines and its rules are not changed here. Known when this was written:
the loop saved 172 thousand cycles a block over the sample in the kernel's own tree (its line: 140 on the file's mean block), and what section 2 reports.

## 1. Departures from the design

| `P-fused.md` | as built | why |
|---|---|---|
| "a tiny block goes to the lane again" | to the reader whose tables the worker has: behind a block of all 256 values that is the shipped one | a file of small blocks of both kinds by turns made new tables for each: 2.2 times shipped's instructions, now the same |
| "what the lane leaves goes to the shipped reader" | a block that the lane refuses ends the attempt, and the decoder behind the pool reads the file from its first bit | a second reading cost memory and time for nothing: of 16,000 damaged files 4,512 had such a refusal, and none of those blocks was sound. **Bytes and errors do not rest on this**: that decoder decides either way |
| the buffer grows for a sound header, as large as its selectors allow | and no larger than the bits left behind the header, or the level's rows, can fill | a file of 115 kB could else still ask for 900 kB with one false number |
| | the calling thread's tables are made before the other threads start | with a malformed first block the shipped attempt ends before the others have made anything; ours did not |
| | code lengths four steps at a time where a step goes up and down | lengths padded with thousands of steps cost four times shipped's instructions |

The buffer for symbols of the shipped reader is not touched any more: `src/block.rs` is the shipped file.

## 2. The memory rule and how it is measured

The rule: above +5% of shipped's peak on **any** input stops the candidate. It is not moved. But two things about the procedure of `P-fused.md` were found, and the first is a fault of it.

**The procedure stops the shipped decoder against itself.** Of 31 files that were above +5% in some run, shipped against a second copy of shipped, 31 runs each in turn, was above by median and by highest run on several: at 4 workers +10.8 / +7.5% (`made-sizes.bz2`), at 10 workers +16.9 / +11.7% (`true-many-words.bz2`) and six files of 31; with one worker one file's highest was +105%.

**Where that comes from, and what can be measured without it.** A damaged file is decoded twice: the attempt of the pool, which our change is in, is refused and gives its memory back, and then the shipped decoder behind it, which we do not touch, reads the file from its first bit. That one's peak changes from run to run in the same program and on the same file, from 3 to 18 MB, with one worker too.
So the two are counted apart (`fused/memory/split.rs`: a call at the moment of the refusal, in both programs):

- the attempt's own peak;
- the bytes held when it is refused: if they are the same in both, everything after is the same program from the same state, and no difference in it can be ours.

With one worker the attempt's peak is the same in every run. **(Superseded by the independent reader's files, +7.25%: `P-fused.md`, verdict.) Over the 666 files of all readers so far, 157 of them refused: the attempt's peak at most +3.40%, on average -6.4%; held at a refusal the same number of bytes in both; no file refused by one and not by the other.** (Measured on the first joined tree.)
The forecast's +1.5% for one worker is missed, though not the rule: the +3.4% are 4,366 bytes on a file without any block, where a shipped decoder holds 128 kB. The forecast had taken a full block's 1.16 MB for the least.

**With several workers** what a run holds depends on which of them find a block. Two figures are given for each file: the medians and highest of runs in turn, as the frozen rule asks, and the same with every thread made to wait some milliseconds behind each large request and before it gives one back, so that all hold what they hold at once: the schedule's worst and not its chance.
**The verdict is by the frozen procedure where it can tell the two programs apart.** Where it stops the candidate but also stops shipped against shipped on that file, that is said, both figures are given, and Louis decides; it does not count as passed.

## 3. With the strip constructor b2v9 and the page speller LB64

Measured together, not added. The frozen tree (`1fa05e28`), thousands of model cycles a full block, three warm-ups, the sample's 15 pairs of Wikidata and 17 of h06 (`fused/results/meter-warm3`; b2v9's and LB64's own rows are the join's, `join/results/rc2/warm3`):

| | shipped | fused | b2v9 | b2v9 on fused | LB64 | LB64 on fused |
|---|---:|---:|---:|---:|---:|---:|
| Wikidata | 4,060 | 3,311 | 3,934 | **3,160** | 3,920 | **3,141** |
| h06 | 6,462 | 5,193 | 6,348 | **5,054** | 6,350 | **5,053** |

`J-protocol.md` forecast an interaction under 10. It is **+26 and +25 with b2v9, +30 and +28 with LB64**: that line is missed, in the pleasant direction, and it is **not a gain to be counted**.

- 17 to 22 of it is the constructor's, which reads the same bytes in every arm and has 71 thousand instructions a block fewer with the same mispredictions and misses: in the b2v9 program the compiler puts the constructor's loop inside `try_program_ranks`, in b2v9 on fused it leaves it a function of its own (`construct_ranks`). A compiler's choice that any other change can turn round.
- 6 to 9 is the wiring's: in the fused program alone it costs 7 more than in shipped's, with the same instructions and 0.3 thousand more mispredictions a block (where its branches lie in the predictor), and with b2v9 or LB64 in the program it does not. The tree before the last repairs did not have those 7 either (section 4).

By the model the changes do not get in each other's way; the figures in the table hold for these programs and no others. LB64 does not build on Rust 1.80, on its own account.

## 4. The frozen tree's price

| saved, thousands of model cycles a full block | before the repairs | **frozen tree** | line |
|---|---:|---:|---:|
| Wikidata, the sample | 758 | **748** | 600 |
| Wikidata, fitted to the file's mean full block (`fused/mean.py`) | 740 | **730** | |
| h06, the sample | 1,270 | **1,259** | |
| the loop against the same tree without it, Wikidata, the sample | 178 | **166** | |
| the same, fitted to the file's mean block | 172 | **160** | 140 |
| the same, only the two stages that it is in | | 170 | |
| largest later stage | +2.8 | **+7.1** (wiring) | +15 |

The repairs took ten thousand off, and none of it is in what they changed: the lookups and the front cost what they did (747.1), and the wiring, whose code is the same, costs 7 to 8 more for its place in the program. The meter's null for functions placed otherwise is 4 to 5 on the mean and up to 10. So both columns are one candidate's price to within what the meter resolves; **the lower one is used from here on.**
