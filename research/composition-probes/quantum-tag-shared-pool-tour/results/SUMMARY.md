## Stage 1 Screen

### Route `seq` (5 balanced randomized rounds)
| Arm | Med CPU (ms) | vs `U` (wins) | Timed Ticks vs `U` | vs `FT_Ref` (wins) | Med RSS (MiB) | RSS vs `U` | Pool Cap | Spell Cap |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `U` | 5197.5 | 1.0000 (0/5) | 1.0000 | 1.0233 (0/5) | 53.1 | 1.0000× | 0 KiB | 0 KiB |
| `FT_Ref` | 5079.4 | 0.9773 (5/5) | 0.9656 | 1.0000 (0/5) | 55.1 | 1.0362× | 2167 KiB | 512 KiB |
| `PT_Flat` | 5264.5 | 1.0107 (2/5) | 1.0116 | 1.0343 (0/5) | 54.3 | 1.0226× | 520 KiB | 512 KiB |
| `QT_FlatComp` | 4934.4 | 0.9502 (5/5) | 0.9427 | 0.9772 (5/5) | 52.0 | 0.9795× | 516 KiB | 96 KiB |
| `QT_SplitInduce` | 5220.4 | 1.0063 (2/5) | 0.9923 | 1.0217 (0/5) | 52.2 | 0.9829× | 516 KiB | 96 KiB |
| `QT_SelfDesc15` | 4910.0 | 0.9454 (5/5) | 0.9565 | 0.9674 (4/5) | 52.2 | 0.9821× | 516 KiB | 96 KiB |

### Route `bz_w2` (5 balanced randomized rounds)
| Arm | Med CPU (ms) | vs `U` (wins) | Timed Ticks vs `U` | vs `FT_Ref` (wins) | Med RSS (MiB) | RSS vs `U` | Pool Cap | Spell Cap |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `U` | 5517.3 | 1.0000 (0/5) | 1.0000 | 1.0155 (1/5) | 88.2 | 1.0000× | 0 KiB | 0 KiB |
| `FT_Ref` | 5413.6 | 0.9848 (4/5) | 0.9783 | 1.0000 (0/5) | 91.6 | 1.0464× | 2167 KiB | 512 KiB |
| `PT_Flat` | 5504.5 | 1.0053 (1/5) | 1.0036 | 1.0221 (1/5) | 90.0 | 1.0275× | 520 KiB | 512 KiB |
| `QT_FlatComp` | 5182.2 | 0.9524 (5/5) | 0.9438 | 0.9458 (5/5) | 88.5 | 1.0019× | 516 KiB | 96 KiB |
| `QT_SplitInduce` | 5398.0 | 0.9979 (4/5) | 0.9892 | 1.0134 (1/5) | 89.7 | 1.0187× | 516 KiB | 96 KiB |
| `QT_SelfDesc15` | 5210.6 | 0.9540 (5/5) | 0.9422 | 0.9676 (5/5) | 88.9 | 1.0144× | 516 KiB | 96 KiB |

## Stage 2 Confirmation

### Route `seq` (7 balanced randomized rounds)
| Arm | Med CPU (ms) | vs `U` (wins) | Timed Ticks vs `U` | vs `FT_Ref` (wins) | Med RSS (MiB) | RSS vs `U` | Pool Cap | Spell Cap |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `U` | 5353.7 | 1.0000 (0/7) | 1.0000 | 1.0263 (1/7) | 53.2 | 1.0000× | 0 KiB | 0 KiB |
| `FT_Ref` | 5165.7 | 0.9744 (6/7) | 0.9660 | 1.0000 (0/7) | 55.1 | 1.0364× | 2167 KiB | 512 KiB |
| `QT_FlatComp` | 5052.8 | 0.9525 (6/7) | 0.9356 | 0.9808 (6/7) | 52.1 | 0.9805× | 516 KiB | 96 KiB |
| `QT_SelfDesc15` | 5114.4 | 0.9567 (7/7) | 0.9515 | 0.9851 (7/7) | 52.1 | 0.9802× | 516 KiB | 96 KiB |

### Route `bz_w1` (7 balanced randomized rounds)
| Arm | Med CPU (ms) | vs `U` (wins) | Timed Ticks vs `U` | vs `FT_Ref` (wins) | Med RSS (MiB) | RSS vs `U` | Pool Cap | Spell Cap |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `U` | 5504.8 | 1.0000 (0/7) | 1.0000 | 1.0205 (1/7) | 80.8 | 1.0000× | 0 KiB | 0 KiB |
| `FT_Ref` | 5322.4 | 0.9799 (6/7) | 0.9809 | 1.0000 (0/7) | 82.2 | 1.0177× | 2167 KiB | 512 KiB |
| `QT_FlatComp` | 5230.1 | 0.9585 (6/7) | 0.9660 | 0.9813 (6/7) | 80.3 | 0.9933× | 516 KiB | 96 KiB |
| `QT_SelfDesc15` | 5235.8 | 0.9653 (7/7) | 0.9695 | 0.9827 (7/7) | 80.8 | 1.0053× | 516 KiB | 96 KiB |

### Route `bz_w2` (7 balanced randomized rounds)
| Arm | Med CPU (ms) | vs `U` (wins) | Timed Ticks vs `U` | vs `FT_Ref` (wins) | Med RSS (MiB) | RSS vs `U` | Pool Cap | Spell Cap |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `U` | 5511.9 | 1.0000 (0/7) | 1.0000 | 1.0368 (0/7) | 87.7 | 1.0000× | 0 KiB | 0 KiB |
| `FT_Ref` | 5310.0 | 0.9645 (7/7) | 0.9557 | 1.0000 (0/7) | 90.8 | 1.0465× | 2167 KiB | 512 KiB |
| `QT_FlatComp` | 5218.4 | 0.9479 (7/7) | 0.9600 | 0.9727 (5/7) | 88.3 | 1.0029× | 516 KiB | 96 KiB |
| `QT_SelfDesc15` | 5270.0 | 0.9581 (6/7) | 0.9740 | 1.0038 (3/7) | 88.1 | 1.0146× | 516 KiB | 96 KiB |

### Route `bz_w3` (7 balanced randomized rounds)
| Arm | Med CPU (ms) | vs `U` (wins) | Timed Ticks vs `U` | vs `FT_Ref` (wins) | Med RSS (MiB) | RSS vs `U` | Pool Cap | Spell Cap |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `U` | 5627.9 | 1.0000 (0/7) | 1.0000 | 1.0301 (1/7) | 93.8 | 1.0000× | 0 KiB | 0 KiB |
| `FT_Ref` | 5463.7 | 0.9708 (6/7) | 0.9710 | 1.0000 (0/7) | 99.6 | 1.0603× | 2146 KiB | 512 KiB |
| `QT_FlatComp` | 5365.9 | 0.9405 (7/7) | 0.9527 | 0.9679 (6/7) | 96.1 | 1.0208× | 516 KiB | 96 KiB |
| `QT_SelfDesc15` | 5305.9 | 0.9479 (7/7) | 0.9601 | 0.9711 (5/7) | 95.6 | 1.0203× | 516 KiB | 96 KiB |

### Route `pool_w1` (7 balanced randomized rounds)
| Arm | Med CPU (ms) | vs `U` (wins) | Timed Ticks vs `U` | vs `FT_Ref` (wins) | Med RSS (MiB) | RSS vs `U` | Pool Cap | Spell Cap |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `U` | 5331.9 | 1.0000 (0/7) | 1.0000 | 1.0214 (3/7) | 54.8 | 1.0000× | 0 KiB | 0 KiB |
| `FT_Ref` | 5349.1 | 0.9791 (4/7) | 0.9961 | 1.0000 (0/7) | 57.4 | 1.0570× | 2167 KiB | 512 KiB |
| `QT_FlatComp` | 5156.1 | 0.9670 (7/7) | 0.9697 | 0.9526 (6/7) | 55.3 | 1.0087× | 516 KiB | 96 KiB |
| `QT_SelfDesc15` | 5136.3 | 0.9564 (6/7) | 0.9506 | 0.9515 (6/7) | 55.4 | 1.0151× | 516 KiB | 96 KiB |

### Route `pool_w2` (7 balanced randomized rounds)
| Arm | Med CPU (ms) | vs `U` (wins) | Timed Ticks vs `U` | vs `FT_Ref` (wins) | Med RSS (MiB) | RSS vs `U` | Pool Cap | Spell Cap |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `U` | 5726.9 | 1.0000 (0/7) | 1.0000 | 1.0164 (1/7) | 62.3 | 1.0000× | 0 KiB | 0 KiB |
| `FT_Ref` | 5661.0 | 0.9838 (6/7) | 0.9792 | 1.0000 (0/7) | 67.4 | 1.0799× | 2167 KiB | 512 KiB |
| `QT_FlatComp` | 5418.1 | 0.9621 (7/7) | 0.9375 | 0.9861 (7/7) | 63.2 | 1.0130× | 516 KiB | 96 KiB |
| `QT_SelfDesc15` | 5543.1 | 0.9663 (7/7) | 0.9610 | 0.9824 (6/7) | 62.7 | 1.0058× | 516 KiB | 96 KiB |

### Route `pool_w3` (7 balanced randomized rounds)
| Arm | Med CPU (ms) | vs `U` (wins) | Timed Ticks vs `U` | vs `FT_Ref` (wins) | Med RSS (MiB) | RSS vs `U` | Pool Cap | Spell Cap |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `U` | 5895.1 | 1.0000 (0/7) | 1.0000 | 1.0520 (0/7) | 68.5 | 1.0000× | 0 KiB | 0 KiB |
| `FT_Ref` | 5642.6 | 0.9506 (7/7) | 0.9588 | 1.0000 (0/7) | 77.3 | 1.1287× | 2168 KiB | 512 KiB |
| `QT_FlatComp` | 5538.7 | 0.9269 (7/7) | 0.9340 | 0.9770 (6/7) | 69.9 | 1.0205× | 516 KiB | 96 KiB |
| `QT_SelfDesc15` | 5597.2 | 0.9428 (7/7) | 0.9486 | 0.9942 (5/7) | 69.5 | 1.0085× | 516 KiB | 96 KiB |

### Stage & Per-Thread `schedstat` Dissection (`diag` builds, Wikidata ×4)
| Route | Arm | CPU (ms) | Open Induce (ms) | Wire (ms) | Tour Route (ms) | Tour Spell (ms) | Open Walk (ms) | Scanner Run (ms) | Worker Run (ms) | Magic Run (ms) |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `seq` | `C` | 5062.2 | 735.0 | 145.1 | 0.0 | 0.0 | 1179.1 | 0.0 | 0.0 | 0.0 |
| `seq` | `FT_Ref` | 4854.0 | 491.0 | 118.8 | 298.5 | 696.6 | 995.8 | 0.0 | 0.0 | 0.0 |
| `seq` | `QT_FlatComp` | 4845.0 | 545.5 | 155.8 | 647.1 | 461.8 | 1109.7 | 0.0 | 0.0 | 0.0 |
| `bz_w3` | `C` | 5423.2 | 904.3 | 210.9 | 0.0 | 0.0 | 1706.9 | 315.2 | 2241.4 | 0.0 |
| `bz_w3` | `FT_Ref` | 5187.1 | 728.4 | 199.0 | 517.4 | 1188.7 | 1706.8 | 313.9 | 2140.1 | 0.0 |
| `bz_w3` | `QT_FlatComp` | 5282.0 | 964.7 | 229.8 | 1226.2 | 949.1 | 2180.1 | 321.0 | 2224.4 | 0.0 |
| `pool_w3` | `C` | 5522.8 | 878.4 | 186.7 | 0.0 | 0.0 | 1669.4 | 0.0 | 2578.6 | 36.8 |
| `pool_w3` | `FT_Ref` | 5324.4 | 822.1 | 250.0 | 614.8 | 1313.2 | 1928.7 | 0.0 | 2530.1 | 40.5 |
| `pool_w3` | `QT_FlatComp` | 5359.6 | 685.1 | 205.8 | 956.7 | 742.3 | 1699.7 | 0.0 | 2544.1 | 39.2 |
