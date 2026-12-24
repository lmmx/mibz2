16 blocks [47, 75, 132, 214, 359, 376, 389, 425, 22, 159, 188, 198, 235, 279, 297, 369]: n 14,399,831 r 1,085,066 z 415,017 m 1,861,067; scale kn 14.563 kr 13.955 kz 14.034
W1 positions 785,430 = 0.7239 r (x1 exact W1 runs 10,851,740 = 0.7167 r)
first-visit floor sum_q min c = 1,085,050 = r - 16 (primary row a width-1 run in 16/16 blocks); x1 >= 15,141,369
R1 lower_HT reproduced (R1 convention): 943,031 = 0.8691 r; LZ77 boundaries, unconstrained per-phrase min(H, T): 819,240

| parse | copies (x z) | stepped (% n) | copied bytes (% n) | forced+stepped (x r) [x1 M] | actual crossings+steps (x r) [x1 M] | LB value (DP) | walk W_f (x n) | walk 2-sided (x n) | Lemma X |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| lz77_r1 | 413,604 (0.997) | 1,413 (0.01) | 14,398,418 (99.99) | 944,428 (0.8704) [13.18] | 1,445,948 (1.3326) [20.18] | - | 8,867,294 (0.616) | 3,869,306 (0.269) | True |
| lz77_best | 413,604 (0.997) | 1,413 (0.01) | 14,398,418 (99.99) | 902,533 (0.8318) [12.59] | 1,445,042 (1.3318) [20.16] | - | 8,853,154 (0.615) | 3,876,126 (0.269) | True |
| dodge | 463,250 (1.116) | 1,413 (0.01) | 14,398,418 (99.99) | 788,056 (0.7263) [11.00] | 1,391,596 (1.2825) [19.42] | - | 7,338,556 (0.510) | 3,381,106 (0.235) | True |
| dp0 | 557,755 (1.344) | 1,413 (0.01) | 14,398,418 (99.99) | 788,056 (0.7263) [11.00] | 1,276,305 (1.1762) [17.81] | - | 5,913,866 (0.411) | 2,556,908 (0.178) | True |
| dpL | 163,382 (0.394) | 688,674 (4.78) | 13,711,157 (95.22) | 906,883 (0.8358) [12.66] | 1,258,045 (1.1594) [17.56] | - | 7,218,948 (0.501) | 2,560,829 (0.178) | True |
| dpc0 | 521,882 (1.257) | 1,413 (0.01) | 14,398,418 (99.99) | 884,413 (0.8151) [12.34] | 1,188,652 (1.0955) [16.59] | 1,085,050 | 6,289,687 (0.437) | 2,588,208 (0.180) | True |
| dpcL | 108,659 (0.262) | 835,089 (5.80) | 13,564,742 (94.20) | 1,065,608 (0.9821) [14.87] | 1,253,599 (1.1553) [17.49] | 1,348,857 | 7,015,867 (0.487) | 2,297,321 (0.160) | True |
| dpcSL | 92,834 (0.224) | 904,470 (6.28) | 13,495,361 (93.72) | 1,105,361 (1.0187) [15.42] | 1,290,300 (1.1891) [18.01] | 1,444,154 | 7,135,191 (0.496) | 2,295,023 (0.159) | True |

## Frame L (Links->Output, pf): 10 GB/s cap 28.92; selects priced per row; walks, detection, (S, Len), tables FREE unless listed

| parse | copy body | forced+stepped x L2 1.33 | total (forced) | actual x L2 | total (actual) | total (actual) x RL 2.85 | total (actual) x L3 4.45 |
|---|---:|---:|---:|---:|---:|---:|---:|
| lz77_r1 | 17.80 | 17.53 | 35.33 | 26.84 | 44.64 | 75.31 | 107.59 |
| lz77_best | 17.80 | 16.75 | 34.55 | 26.82 | 44.62 | 75.27 | 107.54 |
| dodge | 19.51 | 14.63 | 34.14 | 25.83 | 45.34 | 74.86 | 105.93 |
| dp0 | 22.77 | 14.63 | 37.39 | 23.69 | 46.45 | 73.52 | 102.02 |
| dpL | 9.19 | 16.83 | 26.02 | 23.35 | 32.54 | 59.22 | 87.31 |
| dpc0 | 21.53 | 16.41 | 37.94 | 22.06 | 43.59 | 68.80 | 95.34 |
| dpcL | 7.31 | 19.78 | 27.08 | 23.27 | 30.57 | 57.16 | 85.15 |
| dpcSL | 6.76 | 20.51 | 27.28 | 23.95 | 30.71 | 58.08 | 86.89 |

All-parse lower bounds (first-visit law; the c-DP values are exact minima of the cost model per block):
  floor A, (r - 233) x SEL_L1 0.67 + bytes 3.56 = 13.71 ms vs cap 28.92: not excluded by the floor alone
  floor A, (r - 233) x SEL_L2 1.33 + bytes 3.56 = 23.70 ms vs cap 28.92: not excluded by the floor alone
  floor A, (r - 233) x SEL_RL 2.85 + bytes 3.56 = 46.72 ms vs cap 28.92: EXCLUDED
  floor A, (r - 233) x SEL_L3 4.45 + bytes 3.56 = 70.94 ms vs cap 28.92: EXCLUDED
  floor B (dpcL: exact min over ALL parses of crossings_LB x 1.33 + copies x 2.453 + bytes): 28.62 ms vs cap 28.92: not excluded  [c-part 16.03M, copies 1.525M]
  floor B (dpcSL: exact min over ALL parses of crossings_LB x 1.33 + copies x 3.783 + bytes): 30.40 ms vs cap 28.92: EXCLUDED  [c-part 16.47M, copies 1.303M]
  per-block floor B' (dpcSL) in ns/run incl. bytes 0.2354/run [cap 28.92 ms = 1.910 ns/run x1]: 47:1.924, 75:1.986, 132:2.014, 214:1.946, 359:2.006, 376:2.033, 389:2.185, 425:2.025, 22:2.018, 159:2.012, 188:1.962, 198:1.948, 235:2.041, 279:1.919, 297:2.005, 369:2.011
  R1's exclusion as stated (LZ77 copy body 17.85 + forced 13.07M x 1.33 = 17.4): 35.2 vs 28.92; its weakest-parse form here: dpL forced-LB total 26.02 ms

Necessary extras for the best parse (dpcSL), x1 ms: (S, Len) 1 L2 access/phrase 1.73 (inside floor B dpcSL); select/psi table r x 0.86 13.02 (labelled analog; may be a pass-1 by-product in frame L); source rows by forward walk W_f x screen 0.736 76.5 / x RL 2.85 296.1; two-sided cover x screen 24.6 / x RL 95.3; IPC state 6 B/position hot 0.017 21.4 / DRAM 580.7
Row-space source index (needed to find a rank-near earlier source; R1 F1b charged it): >= 1 scattered insert per indexed row: phrase starts only 1.73; phrase starts + stepped rows 19.3; every position (nearest-earlier sources, frame R) 278.9 ms at L2 MLP

## Frame L at the bar (pf): ceiling(parse) = 75.95 - copy body(parse) for selects + walks + detection + (S, Len) + tables

| parse | ceiling | actual x L2 + 2-sided walk x screen 0.736 (R1's thinnest variant) | + tables 26.0 (psi+LF, analog) + (S,Len) | same at chase floor 0.933 | same at RL 2.85 (walk + selects) |
|---|---:|---:|---:|---:|---:|
| lz77_r1 | 58.15 | 68.3 (over) | 102.1 (over) | 113.2 (over) | 260.7 (over) |
| lz77_best | 58.15 | 68.4 (over) | 102.1 (over) | 113.2 (over) | 260.9 (over) |
| dodge | 56.44 | 62.1 (over) | 96.8 (over) | 106.5 (over) | 240.2 (over) |
| dp0 | 53.18 | 51.1 (under) | 87.5 (over) | 94.9 (over) | 205.2 (over) |
| dpL | 66.76 | 50.8 (under) | 79.9 (over) | 87.2 (over) | 188.9 (over) |
| dpc0 | 54.42 | 49.8 (under) | 85.6 (over) | 93.0 (over) | 201.6 (over) |
| dpcL | 68.64 | 47.9 (under) | 76.0 (over) | 82.6 (over) | 175.6 (over) |
| dpcSL | 69.19 | 48.5 (under) | 76.3 (over) | 82.9 (over) | 176.3 (over) |

## Frame R (Runs->Output): rank-arithmetic acquisition of the parse; allowance 72.0 ms (4.76 ns/run) / 133.7 ms (8.83 ns/run)

| parse | price | selects (actual) | source search 1/phrase | table r x 0.86 | floor sum | ns/run | + state hot (contra.) | + state DRAM | + walk W_f at same price |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| lz77_r1 | L2 1.33 | 26.8 | 7.7 | 13.0 | 47.6 | 3.14 | 69.0 | 628.3 | 219.3 |
| lz77_r1 | RL 2.85 | 57.5 | 16.5 | 13.0 | 87.1 | 5.75 | 108.5 | 667.8 | 455.1 |
| lz77_r1 | L3 4.45 | 89.8 | 25.8 | 13.0 | 128.6 | 8.50 | 150.0 | 709.4 | 703.3 |
| lz77_r1 | dependent L3 21.27 (k=1) | 429.2 | 123.5 | 13.0 | 565.7 | 37.36 | | | |
| dp0 | L2 1.33 | 23.7 | 10.4 | 13.0 | 47.1 | 3.11 | 68.5 | 627.8 | 161.7 |
| dp0 | RL 2.85 | 50.8 | 22.3 | 13.0 | 86.1 | 5.69 | 107.5 | 666.8 | 331.5 |
| dp0 | L3 4.45 | 79.3 | 34.8 | 13.0 | 127.1 | 8.39 | 148.5 | 707.8 | 510.3 |
| dp0 | dependent L3 21.27 (k=1) | 378.8 | 166.5 | 13.0 | 558.3 | 36.87 | | | |
| dpcL | L2 1.33 | 23.3 | 2.0 | 13.0 | 38.3 | 2.53 | 59.7 | 619.0 | 174.2 |
| dpcL | RL 2.85 | 49.9 | 4.3 | 13.0 | 67.2 | 4.44 | 88.6 | 647.9 | 358.4 |
| dpcL | L3 4.45 | 77.8 | 6.8 | 13.0 | 97.7 | 6.45 | 119.0 | 678.4 | 552.3 |
| dpcL | dependent L3 21.27 (k=1) | 372.1 | 32.4 | 13.0 | 417.5 | 27.58 | | | |
| dpcSL | L2 1.33 | 23.9 | 1.7 | 13.0 | 38.7 | 2.56 | 60.1 | 619.4 | 176.9 |
| dpcSL | RL 2.85 | 51.3 | 3.7 | 13.0 | 68.1 | 4.49 | 89.4 | 648.8 | 364.2 |
| dpcSL | L3 4.45 | 80.1 | 5.8 | 13.0 | 98.9 | 6.53 | 120.3 | 679.7 | 561.3 |
| dpcSL | dependent L3 21.27 (k=1) | 383.0 | 27.7 | 13.0 | 423.7 | 27.98 | | | |

First-visit floor alone per run: L2 1.33, RL 2.85, L3 4.45, dependent L2 3.91, dependent L3 21.27 ns/run (vs 4.76 / 8.83 ns/run); SA-sample text order for heads+tails (1.2833 r) by L3 scatter + scan 91.5 ms (oracle-price-list row 8 method)
