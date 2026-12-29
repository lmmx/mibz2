# The block CRC folded with XORs alone: exact, and slower in place. STOP

Investigation `decoder-composition--crc-sparse-frobenius-fold`. Research only: no `src/`, queue or release change.
Question, rule and predictions were frozen in [PREDICTIONS.md](PREDICTIONS.md) before any timing. Timings are from a
4-vCPU VM (Xeon, AVX-512 generation, 2 MiB L2, no hardware counters).

**Result.** bzip2's CRC can be folded with no carry-less multiply and no byte swap, only XORs of aligned 32-byte words
at five fixed distances. It is exact. On bytes already in the first-level cache it takes 0.66 to 0.87 of the shipped
fold's time. Where the decoder would use it, on 32 KiB tiles just written, it takes **1.06 and 1.09** of it (default and
aligned build). The rule asked for 0.75, so it stops there. On the i9 it could not have saved more than 1.4% of a call.

## Why it is exact

`P` divides `m(x) = x^300 + x^155 + x^117 + x^89 + 1`. Squaring is linear over GF(2), so `m(x^256) = m(x)^256`, and `P`
divides that too. `x^256` is one 32-byte word. So a word can be XORed, unchanged, into the words 145, 183, 211 and 300
places later and then dropped. The byte order inside a word never matters, because whole words move by whole words.
`multiples.py` finds this multiple, a six-term one of degree 203 and a four-term one of degree 3006.

The fold keeps the last 300 words in a 9,600-byte ring. At the end of a block those 300 words go through the shipped fold.
24,000 checks agree with the bytewise CRC: every length to 1,999 from three starting states, 6,000 random lengths to
40,000, random alignment, random tile cuts, both multiples.

## Timings

Ratios to the shipped fold, median [10th, 90th percentile] of 81 rounds in random order; the tile's write is
subtracted within each round.

| 900,000-byte blocks in 32 KiB tiles | default build | aligned build |
|---|--:|--:|
| five-term | 1.089 [0.936, 1.282] | 1.059 [0.952, 1.201] |
| six-term | 1.278 [1.113, 1.458] | 1.219 [1.112, 1.428] |
| shipped fold against itself | 0.997 | 0.997 |

| same bytes over and over, best of 200, ns a byte | shipped | five-term | six-term |
|---|--:|--:|--:|
| 4 KiB, aligned | 0.0399 | 0.0279 | 0.0381 |
| 32 KiB, aligned | 0.0348 | 0.0242 | 0.0338 |
| 32 KiB, one byte off | 0.0350 | 0.0276 | 0.0354 |

The obvious difference is the ring: 9.6 KB more live data beside the tile, and four reads of it for every read of the
output. That was not isolated.

## What the i9 could have gained

A static port model (`port_model.py`, llvm-mca) gives cycles a byte with every load in the first-level cache:

| | Skylake | Sapphire Rapids | Zen 3 |
|---|--:|--:|--:|
| shipped | 0.188 | 0.126 | 0.261 |
| five-term | 0.078 | 0.066 | 0.094 |

The i9 does both the multiply and the swap on one port, so the model favours the sparse fold there, at 0.42. But the
difference, 0.11 cycles a byte, is 18.8 ms of CPU over 838.8 MB at 4.89 GHz: 1.9 ms of a 137.8 ms call, **1.4%, if
the ring cost nothing** in a first-level cache of 32 KiB. This VM shows that the ring does cost something. An earlier
kernel aimed at the same port (`crc32-avx2-ring-rescue`) was predicted at -5% of worker time and measured -1%.

## Predictions

| | predicted | measured |
|---|---|---|
| P1 five-term over shipped | 0.55 (0.40 to 0.75) | 1.06, 1.09: missed |
| P2 six-term over five-term | 1.10 (0.95 to 1.25) | about 1.15 to 1.17: held |
| P3, P4 whole call | | not run, the rule stopped first |
| P5 Skylake model | 0.45 (0.35 to 0.60) | 0.42: held |

## Two repairs on the way

The ring was first allocated at 16-byte alignment, which splits half its accesses across two lines. Aligning it did not change
the outcome. The first runs also rotated the arms, so each always followed the same one, and the shipped fold read 1.04 to
1.08 against itself. They are kept in `results/rotated-order/`, and there the five-term fold read 1.08 to 1.15.

## Reopen if

A target spends clearly more than 4% of a call in the CRC and has a slow multiplier or a larger first-level cache. The Zen column is an
unmeasured lead, not a nomination.

## Reproduce

`cargo run --release` in `kernel/` (add `hot` for the second table), and `python3 ../port_model.py` in `results/`. For the aligned build set
`RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp"`.
