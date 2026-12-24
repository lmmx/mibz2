8 blocks [47, 75, 132, 214, 359, 376, 389, 425], r 523,387; x1 scale by r 28.930; bytes 3.56, fused settle 14.5 (prices.md s0)
| select price | lambda | exact LB (selects + copy body), ms x1 | + bytes | + settle (consistent 10 GB/s test) | vs cap 28.92 | copies / r |
|---|---:|---:|---:|---:|---|---:|
| L1 0.67 | 3.661 | 14.42 | 17.98 | 32.48 | EXCLUDED (+3.56) | 0.0857 |
| L2 1.33 | 1.844 | 25.28 | 28.85 | 43.35 | EXCLUDED (+14.43) | 0.1066 |
| RL 2.85 | 0.861 | 49.32 | 52.88 | 67.38 | EXCLUDED (+38.46) | 0.1624 |
| L3 4.45 | 0.551 | 73.62 | 77.19 | 91.69 | EXCLUDED (+62.77) | 0.1624 |
