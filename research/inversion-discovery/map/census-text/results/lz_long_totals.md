Corpus (233 blocks): n 209,697,662, m 26,567,581, z 5,824,154, Open long spells (return words > 16 B) 1,708,133. Greedy LZ77 phrases by length threshold;
visits = Open retained times in [t, t+l); ends = row isa[(t+l) mod n] (includes each block's final wrap to the primary row).

| length >= | phrases | % of z | bytes % n | mean length | n per phrase | Open visits inside, % of m | long spells inside, % | end on retained row % | end on run head % | end in thick interior % | source rank distance 1 % |
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| 1 | 5,824,154 | 100.00 | 100.00 | 36.0 | 36.0 | 100.00 | 100.00 | 85.0 | 66.9 | 13.6 | 50.5 |
| 8 | 1,256,439 | 21.57 | 93.31 | 155.7 | 166.9 | 52.35 | 94.76 | 67.5 | 41.0 | 30.2 | 63.8 |
| 16 | 1,030,434 | 17.69 | 92.15 | 187.5 | 203.5 | 48.96 | 93.28 | 67.7 | 38.9 | 30.2 | 67.0 |
| 32 | 835,260 | 14.34 | 90.05 | 226.1 | 251.1 | 45.43 | 89.47 | 68.5 | 38.9 | 29.5 | 68.3 |
| 64 | 582,015 | 9.99 | 84.85 | 305.7 | 360.3 | 39.87 | 77.65 | 70.5 | 41.7 | 27.6 | 71.7 |
| 128 | 332,309 | 5.71 | 74.01 | 467.1 | 631.0 | 31.22 | 58.08 | 62.6 | 29.0 | 35.4 | 74.7 |
| 256 | 222,526 | 3.82 | 64.66 | 609.3 | 942.4 | 25.44 | 45.65 | 60.2 | 27.0 | 37.9 | 74.2 |
| 1024 | 6,760 | 0.12 | 6.51 | 2019.7 | 31020.4 | 4.63 | 5.77 | 81.8 | 39.0 | 17.1 | 77.9 |

Visit density: inside phrases >= 64 B one Open visit per 16.8 B; in the remaining 15.15% of the text one per 1.99 B (corpus mean 7.89).
