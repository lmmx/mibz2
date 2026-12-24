### B1. Per block (ids from B.split(): fit = first six, held-out = last six)

| id | split | m/n | n/r | z (LZ77) | n/z | v (lex) | n/v | v/z | v/r | LZ p50 | LZ p90 | LZ lw-mean | Phi p90 |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 47 | fit | 0.0723 | 17.59 | 19,286 | 46.67 | 19,040 | 47.27 | 0.987 | 0.372 | 3 | 52 | 592 | 3 |
| 120 | fit | 0.1018 | 16.98 | 20,859 | 43.15 | 20,575 | 43.74 | 0.986 | 0.388 | 3 | 80 | 607 | 8 |
| 194 | fit | 0.1072 | 15.00 | 22,906 | 39.29 | 22,580 | 39.86 | 0.986 | 0.376 | 3 | 66 | 570 | 8 |
| 85 | fit | 0.1133 | 14.39 | 23,614 | 38.11 | 23,291 | 38.64 | 0.986 | 0.372 | 3 | 75 | 587 | 12 |
| 5 | fit | 0.1317 | 15.81 | 23,050 | 39.05 | 22,828 | 39.43 | 0.990 | 0.401 | 3 | 58 | 1034 | 15 |
| 41 | fit | 0.2573 | 6.85 | 47,614 | 18.90 | 47,222 | 19.06 | 0.992 | 0.359 | 3 | 42 | 522 | 8 |
| 359 | held | 0.0889 | 18.35 | 19,252 | 46.75 | 19,047 | 47.25 | 0.989 | 0.388 | 3 | 76 | 752 | 8 |
| 367 | held | 0.1075 | 17.45 | 20,602 | 43.69 | 20,348 | 44.23 | 0.988 | 0.394 | 3 | 83 | 655 | 11 |
| 305 | held | 0.1139 | 16.98 | 21,033 | 42.79 | 20,741 | 43.39 | 0.986 | 0.391 | 3 | 76 | 611 | 12 |
| 321 | held | 0.1230 | 16.46 | 21,607 | 41.65 | 21,384 | 42.09 | 0.990 | 0.391 | 3 | 65 | 677 | 8 |
| 399 | held | 0.1448 | 13.54 | 25,561 | 35.21 | 25,227 | 35.68 | 0.987 | 0.380 | 3 | 68 | 537 | 10 |
| 387 | held | 0.2270 | 6.99 | 46,451 | 19.37 | 45,822 | 19.64 | 0.986 | 0.356 | 3 | 42 | 418 | 6 |
| **all 12** | | 0.1324 | 13.20 | 311,835 | 34.63 | 308,105 | 35.05 | 0.988 | 0.376 | | | 630 | |

n = 10,799,959; r = 818,480; m = 1,429,907; literals 1,060; length-1 copies 11,405; Open visits per LZ77 phrase m/z = 4.59

### B2. Phrase-length profile (12 blocks): % of phrases with length >= L / % of bytes in them

| parse | count | >= 2 | >= 8 | >= 16 | >= 32 | >= 64 | >= 128 | >= 256 | >= 1024 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| lz77 | 311,835 | 96.0 / 99.9 | 21.2 / 92.9 | 17.3 / 91.7 | 13.8 / 89.4 | 9.6 / 84.2 | 5.3 / 72.9 | 3.5 / 63.6 | 0.1 / 5.0 |
| lex | 308,105 | 96.8 / 99.9 | 22.4 / 93.0 | 18.1 / 91.7 | 14.5 / 89.3 | 9.9 / 83.6 | 5.3 / 71.7 | 3.5 / 62.4 | 0.1 / 4.6 |
| phi | 818,480 | 21.8 / 94.1 | 10.4 / 91.5 | 8.1 / 89.5 | 6.3 / 86.7 | 3.9 / 78.5 | 2.3 / 67.7 | 1.4 / 56.0 | 0.0 / 4.4 |

### B3. LZ77 source distances (copy phrases; nearest-in-rank earlier source of maximal length)

| rank distance | 1 | 2 | 3-4 | 5-16 | 17-256 | 257-4096 | >4096 |
|---|---:|---:|---:|---:|---:|---:|---:|
| start rows isa[src] vs isa[t]: % phrases | 50.9 | 13.7 | 10.6 | 13.5 | 9.3 | 1.9 | 0.2 |
| start rows: % copied bytes | 72.6 | 11.3 | 7.3 | 6.1 | 2.4 | 0.2 | 0.0 |
| last-byte rows isa[src+l-1] vs isa[t+l-1] (lcp exactly 1) | 0.5 | 0.3 | 0.4 | 1.4 | 20.2 | 54.6 | 22.7 |
| next rows isa[src+l] vs isa[t+l] (first bytes differ) | 0.0 | 0.0 | 0.0 | 0.0 | 0.3 | 6.2 | 93.5 |

| text distance t - src | 1-16 | 17-64 | 65-1K | 1K-16K | 16K-128K | >128K |
|---|---:|---:|---:|---:|---:|---:|
| % phrases | 1.8 | 1.7 | 5.3 | 17.2 | 31.8 | 42.1 |
| % copied bytes | 0.2 | 0.3 | 4.8 | 43.2 | 27.4 | 24.0 |

self-overlapping copies (src + l > t): 0.040% of copies

### B4. Where cuts land: row classes of the row after the cut isa[b] and of the last byte isa[b-1] (% of cuts)

| class | base (all rows) | LZ77 next row | LZ77 last row | lex next row | lex last row |
|---|---:|---:|---:|---:|---:|
| retained | 13.24 | 85.62 | 83.42 | 85.58 | 83.14 |
| run_head | 7.58 | 67.31 | 65.49 | 77.21 | 76.98 |
| run_tail | 7.58 | 65.97 | 64.31 | 62.36 | 59.70 |
| run_bound | 9.73 | 76.80 | 74.77 | 83.44 | 82.18 |
| thin_head | 7.23 | 66.47 | 64.61 | 73.78 | 73.12 |
| thin_bound | 9.04 | 75.58 | 73.51 | 79.78 | 78.10 |
| thick_head | 0.35 | 0.84 | 0.88 | 3.42 | 3.86 |
| thick_bound | 0.69 | 1.22 | 1.26 | 3.66 | 4.08 |
| thick_interior | 86.07 | 13.15 | 15.33 | 10.77 | 12.78 |
| width1 | 5.42 | 56.47 | 55.04 | 56.12 | 54.50 |
| primary | 0.00 | 0.00 | 0.00 | 0.00 | 0.00 |

LZ77 cuts that are Phi cuts (isa[b] a run head): 67.3%; lex cuts that are Phi cuts: 77.2%; lex cuts that are also LZ77 cuts: 41.2%

| text distance from LZ77 cut b to a retained time | 0 | 1-3 | 4-7 | 8-15 | 16-63 | >=64 | mean |
|---|---:|---:|---:|---:|---:|---:|---:|
| forward (next retained time >= b) | 85.6 | 4.4 | 1.2 | 1.6 | 3.6 | 3.6 | 9.0 |
| backward (last retained time <= b) | 85.6 | 5.2 | 2.2 | 1.4 | 2.7 | 2.8 | 6.8 |

LZ77 phrases containing no retained time: 4.6% of phrases, 1.0% of bytes

### B5. RLE1 seams (12 blocks)

RLE1 patterns: 303; cuts splitting a pattern (s < b <= s+4): LZ77 240 of 311,823 cuts, lex 310 of 308,093, Phi 387 of 818,468

### B6. Coverage of T (% of bytes, 12 blocks)

| covered by | >= 2 | >= 8 | >= 16 | >= 32 | >= 64 | >= 128 | >= 256 | >= 1024 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| a repeat occurring elsewhere (max lcp with rank neighbours), length | 100.0 | 95.6 | 94.9 | 93.5 | 90.8 | 82.0 | 74.9 | 8.1 |
| an earlier occurrence (LPF), length | 99.9 | 94.2 | 93.0 | 91.1 | 87.3 | 77.3 | 69.3 | 5.8 |
| a greedy LZ77 phrase of length | 99.9 | 92.9 | 91.7 | 89.4 | 84.2 | 72.9 | 63.6 | 5.0 |

| periodic stretches (smallest period q, length >= 2q) | q1 | q2 | q3_4 | q5_8 | q9_16 | q17_32 | q33_64 | total |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| runs | 171,724 | 63,856 | 7,919 | 908 | 24,298 | 35 | 0 | 268,740 |
| mean run length | 2.1 | 4.1 | 7.7 | 14.3 | 18.0 | 36.5 | - | |
| coverage % (smallest covering q) | 3.32 | 2.41 | 0.19 | 0.10 | 4.06 | 0.01 | 0.00 | 10.08 |

periodic coverage by stretches of length >= 8: 4.686%
periodic coverage by stretches of length >= 16: 4.133%
periodic coverage by stretches of length >= 32: 0.012%
periodic coverage by stretches of length >= 64: 0.000%
periodic coverage by stretches of length >= 256: 0.000%

seconds per block: [2.6, 2.5, 2.5, 2.5, 2.4, 2.5, 2.4, 2.2, 2.5, 2.4, 2.4, 2.7]
