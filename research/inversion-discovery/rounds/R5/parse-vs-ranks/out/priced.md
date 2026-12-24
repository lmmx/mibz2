8 blocks [47, 75, 132, 214, 359, 376, 389, 425]: n 7,199,905 r 523,387 z 203,224 m 914,231; scale kn 29.125 kr 28.930 kz 28.659
W1 positions 371,618 = 0.7100 r (x1 exact W1 runs 10,851,740 = 0.7167 r)
first-visit floor sum_q min c = 523,379 = r - 8 (primary row a width-1 run in 8/8 blocks); x1 >= 15,141,369
R1 lower_HT reproduced (R1 convention): 449,035 = 0.8579 r; LZ77 boundaries, unconstrained per-phrase min(H, T): 388,254

| parse | copies (x z) | stepped (% n) | copied bytes (% n) | forced+stepped (x r) [x1 M] | actual crossings+steps (x r) [x1 M] | LB value (DP) | walk W_f (x n) | walk 2-sided (x n) | Lemma X |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---|
| lz77_r1 | 202,519 (0.997) | 705 (0.01) | 7,199,200 (99.99) | 449,732 (0.8593) [13.01] | 712,960 (1.3622) [20.63] | - | 4,441,525 (0.617) | 1,949,455 (0.271) | True |
| lz77_best | 202,519 (0.997) | 705 (0.01) | 7,199,200 (99.99) | 429,571 (0.8208) [12.43] | 712,289 (1.3609) [20.61] | - | 4,441,654 (0.617) | 1,954,319 (0.271) | True |
| dodge | 227,105 (1.118) | 705 (0.01) | 7,199,200 (99.99) | 372,904 (0.7125) [10.79] | 684,780 (1.3084) [19.81] | - | 3,693,054 (0.513) | 1,719,376 (0.239) | True |
| dp0 | 274,032 (1.348) | 705 (0.01) | 7,199,200 (99.99) | 372,904 (0.7125) [10.79] | 619,264 (1.1832) [17.92] | - | 2,995,663 (0.416) | 1,291,561 (0.179) | True |
| dpL | 83,050 (0.409) | 324,248 (4.50) | 6,875,657 (95.50) | 430,681 (0.8229) [12.46] | 609,432 (1.1644) [17.63] | - | 3,709,504 (0.515) | 1,295,098 (0.180) | True |
| dpc0 | 256,027 (1.260) | 705 (0.01) | 7,199,200 (99.99) | 422,421 (0.8071) [12.22] | 574,041 (1.0968) [16.61] | 523,379 | 3,222,655 (0.448) | 1,308,791 (0.182) | True |
| dpcL | 55,793 (0.275) | 396,655 (5.51) | 6,803,250 (94.49) | 510,250 (0.9749) [14.76] | 607,358 (1.1604) [17.57] | 657,120 | 3,588,705 (0.498) | 1,158,648 (0.161) | True |
| dpcSL | 48,249 (0.237) | 428,909 (5.96) | 6,770,996 (94.04) | 529,395 (1.0115) [15.32] | 624,581 (1.1933) [18.07] | 706,544 | 3,649,699 (0.507) | 1,160,769 (0.161) | True |

## Frame L (Links->Output, pf): 10 GB/s cap 28.92; selects priced per row; walks, detection, (S, Len), tables FREE unless listed

| parse | copy body | forced+stepped x L2 1.33 | total (forced) | actual x L2 | total (actual) | total (actual) x RL 2.85 | total (actual) x L3 4.45 |
|---|---:|---:|---:|---:|---:|---:|---:|
| lz77_r1 | 17.80 | 17.30 | 35.11 | 27.43 | 45.23 | 76.59 | 109.59 |
| lz77_best | 17.80 | 16.53 | 34.33 | 27.41 | 45.21 | 76.53 | 109.50 |
| dodge | 19.53 | 14.35 | 33.88 | 26.35 | 45.88 | 75.99 | 107.69 |
| dp0 | 22.83 | 14.35 | 37.18 | 23.83 | 46.66 | 73.89 | 102.55 |
| dpL | 9.40 | 16.57 | 25.97 | 23.45 | 32.85 | 59.65 | 87.86 |
| dpc0 | 21.56 | 16.25 | 37.82 | 22.09 | 43.65 | 68.89 | 95.46 |
| dpcL | 7.49 | 19.63 | 27.12 | 23.37 | 30.86 | 57.56 | 85.68 |
| dpcSL | 6.96 | 20.37 | 27.33 | 24.03 | 30.99 | 58.45 | 87.36 |

All-parse lower bounds (first-visit law; the c-DP values are exact minima of the cost model per block):
  floor A, (r - 233) x SEL_L1 0.67 + bytes 3.56 = 13.71 ms vs cap 28.92: not excluded by the floor alone
  floor A, (r - 233) x SEL_L2 1.33 + bytes 3.56 = 23.70 ms vs cap 28.92: not excluded by the floor alone
  floor A, (r - 233) x SEL_RL 2.85 + bytes 3.56 = 46.72 ms vs cap 28.92: EXCLUDED
  floor A, (r - 233) x SEL_L3 4.45 + bytes 3.56 = 70.94 ms vs cap 28.92: EXCLUDED
  floor B (dpcL: exact min over ALL parses of crossings_LB x 1.33 + copies x 2.453 + bytes): 28.81 ms vs cap 28.92: not excluded  [c-part 16.03M, copies 1.599M]
  floor B (dpcSL: exact min over ALL parses of crossings_LB x 1.33 + copies x 3.783 + bytes): 30.70 ms vs cap 28.92: EXCLUDED  [c-part 16.47M, copies 1.383M]
  per-block floor B' (dpcSL) in ns/run incl. bytes 0.2354/run [cap 28.92 ms = 1.910 ns/run x1]: 47:1.924, 75:1.986, 132:2.014, 214:1.946, 359:2.006, 376:2.033, 389:2.185, 425:2.025
  R1's exclusion as stated (LZ77 copy body 17.85 + forced 13.07M x 1.33 = 17.4): 35.2 vs 28.92; its weakest-parse form here: dpL forced-LB total 25.97 ms

Necessary extras for the best parse (dpcSL), x1 ms: (S, Len) 1 L2 access/phrase 1.84 (inside floor B dpcSL); select/psi table r x 0.86 13.02 (labelled analog; may be a pass-1 by-product in frame L); source rows by forward walk W_f x screen 0.736 78.2 / x RL 2.85 302.9; two-sided cover x screen 24.9 / x RL 96.4; IPC state 6 B/position hot 0.017 21.4 / DRAM 580.7
Row-space source index (needed to find a rank-near earlier source; R1 F1b charged it): >= 1 scattered insert per indexed row: phrase starts only 1.84; phrase starts + stepped rows 18.5; every position (nearest-earlier sources, frame R) 278.9 ms at L2 MLP

## Frame L at the bar (pf): ceiling(parse) = 75.95 - copy body(parse) for selects + walks + detection + (S, Len) + tables

| parse | ceiling | actual x L2 + 2-sided walk x screen 0.736 (R1's thinnest variant) | + tables 26.0 (psi+LF, analog) + (S,Len) | same at chase floor 0.933 | same at RL 2.85 (walk + selects) |
|---|---:|---:|---:|---:|---:|
| lz77_r1 | 58.15 | 69.2 (over) | 103.0 (over) | 114.2 (over) | 263.2 (over) |
| lz77_best | 58.15 | 69.3 (over) | 103.1 (over) | 114.3 (over) | 263.5 (over) |
| dodge | 56.42 | 63.2 (over) | 97.9 (over) | 107.8 (over) | 243.8 (over) |
| dp0 | 53.12 | 51.5 (under) | 88.0 (over) | 95.4 (over) | 206.7 (over) |
| dpL | 66.55 | 51.2 (under) | 80.4 (over) | 87.9 (over) | 190.6 (over) |
| dpc0 | 54.39 | 50.1 (under) | 85.9 (over) | 93.5 (over) | 202.9 (over) |
| dpcL | 68.46 | 48.2 (under) | 76.4 (over) | 83.0 (over) | 176.9 (over) |
| dpcSL | 68.99 | 48.9 (under) | 76.8 (over) | 83.5 (over) | 177.8 (over) |

## Frame R (Runs->Output): rank-arithmetic acquisition of the parse; allowance 72.0 ms (4.76 ns/run) / 133.7 ms (8.83 ns/run)

| parse | price | selects (actual) | source search 1/phrase | table r x 0.86 | floor sum | ns/run | + state hot (contra.) | + state DRAM | + walk W_f at same price |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| lz77_r1 | L2 1.33 | 27.4 | 7.7 | 13.0 | 48.2 | 3.18 | 69.6 | 628.9 | 220.2 |
| lz77_r1 | RL 2.85 | 58.8 | 16.5 | 13.0 | 88.3 | 5.83 | 109.7 | 669.1 | 457.0 |
| lz77_r1 | L3 4.45 | 91.8 | 25.8 | 13.0 | 130.6 | 8.63 | 152.0 | 711.4 | 706.3 |
| lz77_r1 | dependent L3 21.27 (k=1) | 438.7 | 123.5 | 13.0 | 575.2 | 37.99 | | | |
| dp0 | L2 1.33 | 23.8 | 10.4 | 13.0 | 47.3 | 3.12 | 68.7 | 628.0 | 163.3 |
| dp0 | RL 2.85 | 51.1 | 22.4 | 13.0 | 86.5 | 5.71 | 107.9 | 667.2 | 335.1 |
| dp0 | L3 4.45 | 79.7 | 34.9 | 13.0 | 127.7 | 8.43 | 149.1 | 708.4 | 516.0 |
| dp0 | dependent L3 21.27 (k=1) | 381.1 | 167.0 | 13.0 | 561.1 | 37.06 | | | |
| dpcL | L2 1.33 | 23.4 | 2.1 | 13.0 | 38.5 | 2.54 | 59.9 | 619.2 | 177.5 |
| dpcL | RL 2.85 | 50.1 | 4.6 | 13.0 | 67.7 | 4.47 | 89.0 | 648.4 | 365.5 |
| dpcL | L3 4.45 | 78.2 | 7.1 | 13.0 | 98.3 | 6.49 | 119.7 | 679.0 | 563.4 |
| dpcL | dependent L3 21.27 (k=1) | 373.7 | 34.0 | 13.0 | 420.8 | 27.79 | | | |
| dpcSL | L2 1.33 | 24.0 | 1.8 | 13.0 | 38.9 | 2.57 | 60.3 | 619.6 | 180.3 |
| dpcSL | RL 2.85 | 51.5 | 3.9 | 13.0 | 68.5 | 4.52 | 89.8 | 649.2 | 371.4 |
| dpcSL | L3 4.45 | 80.4 | 6.2 | 13.0 | 99.6 | 6.58 | 121.0 | 680.3 | 572.6 |
| dpcSL | dependent L3 21.27 (k=1) | 384.3 | 29.4 | 13.0 | 426.8 | 28.18 | | | |

First-visit floor alone per run: L2 1.33, RL 2.85, L3 4.45, dependent L2 3.91, dependent L3 21.27 ns/run (vs 4.76 / 8.83 ns/run); SA-sample text order for heads+tails (1.2833 r) by L3 scatter + scan 91.5 ms (oracle-price-list row 8 method)
