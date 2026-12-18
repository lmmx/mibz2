## results/vm-timing-amend1.jsonl

### text_x4.bz2, default build (repeat calls; median over rounds)

| arm | T | wall ms | decode wall ms | scan ms | CPU ms | system ms | minor faults | GB/s (decode wall) |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| arena | 1 | 554.8 | 476.5 | 84.5 | 534.9 | 0.0 | 0 | 0.267 |
| arena | 2 | 322.9 | 237.1 | 80.5 | 556.6 | 0.0 | 0 | 0.536 |
| arena | 4 | 225.9 | 147.0 | 83.9 | 635.4 | 0.0 | 170 | 0.864 |
| fresh | 1 | 739.6 | 661.6 | 74.8 | 739.3 | 31.2 | 31169 | 0.192 |
| fresh | 2 | 355.8 | 267.1 | 71.2 | 616.7 | 42.4 | 31169 | 0.475 |
| fresh | 4 | 224.1 | 158.1 | 69.5 | 681.5 | 49.5 | 31309 | 0.803 |
| fresh-keep | 1 | 588.4 | 520.6 | 68.4 | 585.6 | 48.1 | 31169 | 0.244 |
| fresh-keep | 2 | 409.0 | 318.5 | 78.6 | 698.7 | 52.2 | 31169 | 0.399 |
| fresh-keep | 4 | 216.0 | 150.1 | 67.6 | 646.5 | 56.6 | 31332 | 0.846 |

Paired ratios against `arena` (other / arena; decode wall for driver arms, wall for shipped; CPU)

| T | fresh wall | fresh CPU | fresh-keep wall | fresh-keep CPU |
|--:|--:|--:|--:|--:|
| 1 | 1.1806 | 1.1413 | 1.1861 | 1.1224 |
| 2 | 1.1384 | 1.1389 | 1.3884 | 1.3290 |
| 4 | 1.1133 | 1.0726 | 1.0209 | 1.0207 |

### wikidata_x4.bz2, default build (repeat calls; median over rounds)

| arm | T | wall ms | decode wall ms | scan ms | CPU ms | system ms | minor faults | GB/s (decode wall) |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| arena | 1 | 1317.3 | 1149.8 | 167.5 | 1297.2 | 0.0 | 4 | 0.730 |
| arena | 2 | 830.1 | 677.8 | 163.5 | 1506.0 | 0.0 | 8 | 1.238 |
| arena | 4 | 495.1 | 324.0 | 171.1 | 1455.2 | 0.1 | 18 | 2.589 |
| fresh | 1 | 1548.6 | 1386.7 | 164.8 | 1529.3 | 202.9 | 205900 | 0.605 |
| fresh | 2 | 1022.3 | 855.8 | 166.5 | 1859.7 | 294.4 | 205903 | 0.980 |
| fresh | 4 | 647.9 | 471.7 | 179.1 | 2015.9 | 336.0 | 205921 | 1.778 |
| fresh-keep | 1 | 2014.3 | 1858.8 | 159.7 | 2010.0 | 402.6 | 205900 | 0.451 |
| fresh-keep | 2 | 1118.4 | 933.8 | 184.6 | 1975.2 | 348.3 | 205903 | 0.898 |
| fresh-keep | 4 | 728.6 | 546.3 | 182.3 | 2152.0 | 445.1 | 205913 | 1.536 |

Paired ratios against `arena` (other / arena; decode wall for driver arms, wall for shipped; CPU)

| T | fresh wall | fresh CPU | fresh-keep wall | fresh-keep CPU |
|--:|--:|--:|--:|--:|
| 1 | 1.1695 | 1.1410 | 1.5421 | 1.4652 |
| 2 | 1.2491 | 1.1845 | 1.3630 | 1.2581 |
| 4 | 1.5229 | 1.4368 | 1.7270 | 1.5220 |

### text_x4.bz2, jcc32b build (repeat calls; median over rounds)

| arm | T | wall ms | decode wall ms | scan ms | CPU ms | system ms | minor faults | GB/s (decode wall) |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| arena | 1 | 699.5 | 615.1 | 70.7 | 692.8 | 0.0 | 0 | 0.206 |
| arena | 2 | 326.2 | 247.2 | 67.8 | 569.2 | 0.0 | 0 | 0.514 |
| arena | 4 | 195.3 | 130.3 | 65.9 | 580.7 | 3.4 | 137 | 0.974 |
| fresh | 1 | 643.5 | 555.8 | 82.7 | 639.0 | 36.2 | 31169 | 0.229 |
| fresh | 2 | 362.2 | 294.2 | 71.4 | 650.8 | 39.9 | 31187 | 0.432 |
| fresh | 4 | 201.1 | 133.6 | 65.4 | 587.5 | 40.1 | 31323 | 0.950 |
| fresh-keep | 1 | 872.4 | 797.5 | 82.2 | 871.6 | 67.8 | 31169 | 0.159 |
| fresh-keep | 2 | 352.1 | 280.6 | 69.1 | 622.8 | 51.7 | 31169 | 0.453 |
| fresh-keep | 4 | 206.8 | 140.2 | 66.0 | 605.2 | 43.1 | 31257 | 0.906 |

Paired ratios against `arena` (other / arena; decode wall for driver arms, wall for shipped; CPU)

| T | fresh wall | fresh CPU | fresh-keep wall | fresh-keep CPU |
|--:|--:|--:|--:|--:|
| 1 | 1.0628 | 1.0453 | 1.1555 | 1.1528 |
| 2 | 1.2419 | 1.2045 | 1.0641 | 1.0396 |
| 4 | 1.0253 | 1.0118 | 1.0374 | 1.0147 |

### wikidata_x4.bz2, jcc32b build (repeat calls; median over rounds)

| arm | T | wall ms | decode wall ms | scan ms | CPU ms | system ms | minor faults | GB/s (decode wall) |
|---|--:|--:|--:|--:|--:|--:|--:|--:|
| arena | 1 | 1444.1 | 1247.8 | 169.4 | 1435.5 | 0.0 | 4 | 0.672 |
| arena | 2 | 791.5 | 638.5 | 156.0 | 1419.1 | 0.0 | 8 | 1.314 |
| arena | 4 | 518.2 | 345.1 | 159.0 | 1534.8 | 0.0 | 25 | 2.431 |
| fresh | 1 | 1489.4 | 1330.7 | 158.7 | 1474.9 | 175.6 | 205900 | 0.630 |
| fresh | 2 | 995.4 | 844.2 | 170.7 | 1804.6 | 314.0 | 205903 | 0.994 |
| fresh | 4 | 661.3 | 464.0 | 192.1 | 2007.8 | 355.7 | 205935 | 1.808 |
| fresh-keep | 1 | 1791.4 | 1637.6 | 166.1 | 1787.3 | 344.7 | 205900 | 0.512 |
| fresh-keep | 2 | 979.0 | 819.0 | 159.7 | 1734.0 | 352.3 | 205903 | 1.024 |
| fresh-keep | 4 | 650.7 | 476.4 | 166.6 | 1919.2 | 394.5 | 205919 | 1.761 |

Paired ratios against `arena` (other / arena; decode wall for driver arms, wall for shipped; CPU)

| T | fresh wall | fresh CPU | fresh-keep wall | fresh-keep CPU |
|--:|--:|--:|--:|--:|
| 1 | 1.2058 | 1.1511 | 1.2702 | 1.2425 |
| 2 | 1.3223 | 1.2716 | 1.2827 | 1.2218 |
| 4 | 1.3446 | 1.3063 | 1.3804 | 1.2505 |

Early-kill rule (`arena` slower than `fresh` by more than 8.5% at 1 or 4 workers): not met (screen passes); arena/fresh decode wall across cells: default text_x4.bz2 T1 0.847, default text_x4.bz2 T4 0.898, default wikidata_x4.bz2 T1 0.855, default wikidata_x4.bz2 T4 0.657, jcc32b text_x4.bz2 T1 0.941, jcc32b text_x4.bz2 T4 0.975, jcc32b wikidata_x4.bz2 T1 0.829, jcc32b wikidata_x4.bz2 T4 0.744

Early-kill rule (`arena` slower than `fresh-keep` by more than 8.5% at 1 or 4 workers): not met (screen passes); arena/fresh-keep decode wall across cells: default text_x4.bz2 T1 0.843, default text_x4.bz2 T4 0.979, default wikidata_x4.bz2 T1 0.648, default wikidata_x4.bz2 T4 0.579, jcc32b text_x4.bz2 T1 0.865, jcc32b text_x4.bz2 T4 0.964, jcc32b wikidata_x4.bz2 T1 0.787, jcc32b wikidata_x4.bz2 T4 0.724

