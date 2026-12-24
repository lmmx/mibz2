# Map part "census-text": text-side structural census (Wikidata x1 captures)

Status: IN PROGRESS. Part A (whole corpus, cheap) DONE; part B (LZ77 / lex-parse / periodic / phrase ends on
12 blocks) running. Scripts: map/census-text/ (ct.py core + self-test vs brute force; corpus_cheap.py).
Oracles used: T, sa, lcp, isa (ANALYSIS ONLY: every number is a property of the text, not a decoder input).

## A. Whole corpus (233 Open blocks, n = 209,697,662, r = 15,141,602, m = 26,567,581) — corpus_cheap.py
Raw: census-text/results/corpus_cheap.tsv (per block), corpus_cheap_totals.txt. 28 s.

Repeat multiplicity profile (rows = text positions, by width of the maximal L run holding the row):
| width | runs | rows | rows % n |
|---|---:|---:|---:|
| 1 | 10,851,740 | 10,851,740 | 5.17 |
| 2-16 | 3,534,847 | 15,715,834 | 7.49 |
| >16 | 754,015* | 183,130,088 | 87.33 |
| of which 256+ | 116,337 | 149,632,152 | 71.36 |
(*BRIEF says 755,021 thick strips: Open's strip count differs from maximal runs > 16 by 1,006; thin rows
26,567,574 + 7 primaries in thick runs = m exactly.)

RLE1: 12,026 patterns (4 equal + count byte), sum of counts 5,668; matches cost-map block-costs.tsv
rle1_runs and rle1_extra_bytes on all 233 blocks, and out_bytes - n = sum(count) - patterns.

LCP (rotation lcp, cyclic): mean 340.0/row; per-block median of lcp: 38..224..360 (min/med/max over blocks).
Irreducible LCPs (lcp at L-run-head rows k >= 1): count 15,141,369 (= r - 233), sum 430,845,155 = 2.055 n
(per block 1.85..2.02..3.05 n), mean 28.5; per-block median 3, p90 44.
Phi-phrases (text cut at sa[run heads]; count = r by construction): mean 13.85 B, MEDIAN 1 B (every block),
p90 9 B (med over blocks), length-weighted mean 484 B. 10.65% of Phi-phrases are >= 8 B and hold 91.9% of
the bytes; >= 64 B: 4.2% of phrases, 80.0% of bytes; >= 256 B: 1.6% of phrases, 56.4% of bytes.
Lemma (proved in notes, confirmed on all 233): cutting at sa[run tails] gives the same multiset of lengths
(Phi maps each head-cut phrase onto a tail-cut phrase of the same length).

## B. 12-block census (lz_census.py; fit 47,120,194,85,5,41 / held-out 359,367,305,321,399,387 = m/n quantiles 0,.2,.4,.6,.8,1 of each split)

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

## C. Whole-corpus LZ77 / lex-parse (lz_corpus.py, 4 chunks, 2.7 min; raw results/lz_corpus.[0-3].tsv)

| set | blocks | n | r | m | z | n/z | v | n/v | v/z | r/z | m/z | literals | copies rd=1 (% phr / % bytes) | rd<=4 | cut on retained | cut on run head | cut on width-1 | cut in thick interior | lex cut retained / run head | LZ bytes in phrases>=64 | LZ lw-mean | RLE1 | RLE1 split by LZ cut |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| all | 233 | 209,697,662 | 15,141,602 | 26,567,581 | 5,824,154 | 36.00 | 5,754,608 | 36.44 | 0.9881 | 2.600 | 4.56 | 20,533 | 50.7 / 71.9 | 74.8 / 91.2 | 84.97 | 66.91 | 56.19 | 13.65 | 84.86 / 76.96 | 84.9 | 632 | 12,026 | 4,710 |
| fit | 117 | 105,298,817 | 7,632,909 | 13,042,101 | 2,916,970 | 36.10 | 2,882,480 | 36.53 | 0.9882 | 2.617 | 4.47 | 10,274 | 51.2 / 72.1 | 75.3 / 91.2 | 85.13 | 67.63 | 57.21 | 13.35 | 85.05 / 77.23 | 84.9 | 606 | 6,448 | 2,411 |
| held | 116 | 104,398,845 | 7,508,693 | 13,525,480 | 2,907,184 | 35.91 | 2,872,128 | 36.35 | 0.9879 | 2.583 | 4.65 | 10,259 | 50.2 / 71.7 | 74.4 / 91.2 | 84.81 | 66.18 | 55.17 | 13.94 | 84.67 / 76.68 | 84.8 | 658 | 5,578 | 2,299 |

per-block n/z: min 15.15, p10 24.12, median 41.04, p90 44.68, max 47.98
per-block m/z: min 3.35, median 4.58, max 5.63
per-block r/z: min 2.46, median 2.55, max 3.03
corr(z, r) = 0.9968; corr(z, m) = 0.9326; least squares z ~ a*r: a = 0.3801; z ~ a*m: a = 0.2184

