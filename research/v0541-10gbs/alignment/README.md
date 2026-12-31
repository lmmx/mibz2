# Does the alignment of compiled code explain 0.5.42's text loss?

Exploratory, on a 4-CPU cloud VM (Intel family 6 model 207, an Emerald Rapids part, 2.1 GHz). It decides nothing in production.

**Question.** The CI Benchmark read the streaming reader 1.9% and 2.4% slower on `text` at one thread, both times on a Xeon 8573C. #4187 changes no function that this decode spends its time in: the hot functions have the same sizes and the instruction counts agree to within 0.001%. But in the `ab` binary they all start 0x990 bytes later, which is 16 bytes further on within a 64-byte line.

**Method.** Each build is linked again with a padding function, never called, placed just before the hot functions, so that they move by a chosen amount and nothing else about them changes. The functions stay in their original order (lld's `--symbol-ordering-file`). `front_avx2_u8` starts at byte 48 of its line in 0.5.41 and at byte 0 in 0.5.42.

| build | code | byte in the line |
|---|---|--:|
| `base`, `basecopy` | 0.5.41 as built | 48 |
| `base32` | 0.5.41, moved a whole number of lines | 48 |
| `base48` | 0.5.41, moved to 0.5.42's position | 0 |
| `head` | 0.5.42 as built | 0 |
| `head48` | 0.5.42, moved a whole number of lines | 0 |
| `head32` | 0.5.42, moved back to 0.5.41's position | 48 |

`base0` and `base16` put it at bytes 16 and 32. All builds decode `text` with `ab child mibz2 1`, pinned to one CPU, in a random order within each round. The expectation, set before each run, was that builds at the same byte would agree whichever version they came from.

**Result** (wall time, 10% trimmed mean of paired log ratios, 95% interval):

| comparison | runs 1 and 2, 4.3 MB text | run 3, 2.9 MB text |
|---|--:|--:|
| 0.5.41 at the new position over the old | +0.57% [0.22, 0.93] | +0.89% [0.51, 1.26] |
| 0.5.42 at the new position over the old | +0.56% [0.21, 0.91] | +0.91% [0.55, 1.28] |
| 0.5.42 over 0.5.41, both at the old position | -0.04% [-0.50, 0.43] | -0.04% [-0.41, 0.32] |
| 0.5.42 over 0.5.41, both at the new position | -0.11% [-0.49, 0.26] | +0.04% [-0.31, 0.38] |

**Reading.** On this machine the position accounts for the whole difference between the versions.

**Limits.** The effect here is 0.6% to 0.9%, less than CI's 1.9% and 2.4%, so the full size of CI's loss is not reproduced. The CI binaries' own addresses were not inspected. Which function is sensitive was not isolated. The position in a user's program depends on that program's own link. The i9 was not tested.

`samples.csv.gz` holds every timed decode of the three runs. `run.py`, `an.py` and `pool.py` are the timing loop and the arithmetic, and read the JSON lines that `ab child` prints. The text files come from `ab gen` without the pinned source text, so they are not CI's file.
