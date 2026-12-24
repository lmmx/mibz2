n 209,697,662 m 26,567,581 z 5,824,154 long spells 1,708,133 (BRIEF 1,707,792) long-spell bytes 170,461,048

| oracle (parse + phrase-end ranks FREE) | mode | copies | copied bytes % | visits removed % m | long spells removed % | saved ms | added ms | net ms | net - bar (constructor ceiling) | ns per copy end |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| all phrases at 42.5 B (BRIEF / holes.py) | 10t_par_fused | 4,934,063 | 100 | 100 | 100 | 84.0 | 15.67 | 68.33 | 60.28 | 12.2 |
| all phrases, measured z (n/z = 36.00) | 10t_par_fused | 5,824,154 | 100 | 100 | 100 | 84.0 | 17.85 | 66.15 | 58.10 | 10.0 |
| phrases >= 8 B only, rest chased | 10t_par_fused | 1,256,439 | 93.31 | 52.35 | 94.76 | 50.80 | 6.41 | 44.39 | 36.34 | 28.9 |
| phrases >= 16 B only, rest chased | 10t_par_fused | 1,030,434 | 92.15 | 48.96 | 93.28 | 48.26 | 5.81 | 42.45 | 34.40 | 33.4 |
| phrases >= 32 B only, rest chased | 10t_par_fused | 835,260 | 90.05 | 45.43 | 89.47 | 45.25 | 5.26 | 39.99 | 31.94 | 38.2 |
| phrases >= 64 B only, rest chased | 10t_par_fused | 582,015 | 84.85 | 39.87 | 77.65 | 39.57 | 4.45 | 35.12 | 27.07 | 46.5 |
| phrases >= 128 B only, rest chased | 10t_par_fused | 332,309 | 74.01 | 31.22 | 58.08 | 30.55 | 3.45 | 27.10 | 19.05 | 57.3 |
| phrases >= 256 B only, rest chased | 10t_par_fused | 222,526 | 64.66 | 25.44 | 45.65 | 24.63 | 2.85 | 21.78 | 13.72 | 61.7 |
| phrases >= 1024 B only, rest chased | 10t_par_fused | 6,760 | 6.51 | 4.63 | 5.77 | 4.07 | 0.25 | 3.82 | -4.23 | -625.6 |
| all phrases at 42.5 B (BRIEF / holes.py) | 10t_direct | 4,934,063 | 100 | 100 | 100 | 112.76 | 16.52 | 96.24 | 85.66 | 17.4 |
| all phrases, measured z (n/z = 36.00) | 10t_direct | 5,824,154 | 100 | 100 | 100 | 112.76 | 18.85 | 93.9 | 83.32 | 14.3 |
| phrases >= 8 B only, rest chased | 10t_direct | 1,256,439 | 93.31 | 52.35 | 94.76 | 65.85 | 6.62 | 59.23 | 48.65 | 38.7 |
| phrases >= 16 B only, rest chased | 10t_direct | 1,030,434 | 92.15 | 48.96 | 93.28 | 62.34 | 5.99 | 56.35 | 45.77 | 44.4 |
| phrases >= 32 B only, rest chased | 10t_direct | 835,260 | 90.05 | 45.43 | 89.47 | 58.32 | 5.40 | 52.91 | 42.33 | 50.7 |
| phrases >= 64 B only, rest chased | 10t_direct | 582,015 | 84.85 | 39.87 | 77.65 | 51.04 | 4.55 | 46.49 | 35.91 | 61.7 |
| phrases >= 128 B only, rest chased | 10t_direct | 332,309 | 74.01 | 31.22 | 58.08 | 39.53 | 3.51 | 36.02 | 25.44 | 76.6 |
| phrases >= 256 B only, rest chased | 10t_direct | 222,526 | 64.66 | 25.44 | 45.65 | 31.94 | 2.89 | 29.05 | 18.47 | 83.0 |
| phrases >= 1024 B only, rest chased | 10t_direct | 6,760 | 6.51 | 4.63 | 5.77 | 5.40 | 0.25 | 5.15 | -5.43 | -802.7 |
