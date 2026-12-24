### lz12: blocks [5, 41, 47, 85, 120, 194, 305, 321, 359, 367, 387, 399], n 10799959, z_fact 311835, z77c 239116, z_end None (scaled to x1 by n)
| parse | pf consumer | pf V | pf A_max | pf A_10 | di consumer | di V | di A_max | di A_10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| lz77_fact | 34.54 | 154.36 | 146.31 | 84.62 | 77.6 | 193.97 | 183.39 | 13.12 |
| lz77_with_byte | 31.95 | 156.95 | 148.9 | 87.21 | 75.0 | 196.57 | 185.99 | 15.72 |

### lzend5: blocks [5, 41, 47, 359, 387], n 4499959, z_fact 155653, z77c 119885, z_end 136118 (scaled to x1 by n)
| parse | pf consumer | pf V | pf A_max | pf A_10 | di consumer | di V | di A_max | di A_10 |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| lz77_fact | 37.42 | 151.48 | 143.43 | 81.74 | 80.47 | 191.1 | 180.52 | 10.25 |
| lz77_with_byte | 34.36 | 154.54 | 146.49 | 84.8 | 77.41 | 194.16 | 183.58 | 13.31 |
| lz_end | 37.86 | 151.04 | 142.99 | 81.3 | 80.92 | 190.65 | 180.07 | 9.8 |

### exact BMS sweep consumers, blocks [5, 41, 47, 85, 120, 194, 305, 321, 359, 367, 387, 399]
| parse | sub-phrases | /n | forward subs | sweeps min-max | pf consumer | pf V | pf A_max | di V | di A_max |
|---|---:|---:|---:|---|---:|---:|---:|---:|---:|
| lex | 10487553 | 0.9711 | 3910093 | [221, 826] | 659.82 | -470.92 | -478.97 | -431.31 | -441.89 |
| phi | 10751919 | 0.9956 | 4152939 | [30680, 64276] | 684.82 | -495.92 | -503.97 | -456.31 | -466.89 |

### BMS resolved to a one-pass copy parse (12 blocks, z_fact 311835; resolution cost NOT charged)
| parse | pieces | /z | pf consumer | pf V | pf A_max | pf A_10 | di V | di A_max |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| lex | 723311 | 2.32 | 60.69 | 128.21 | 120.16 | 58.47 | 167.83 | 157.25 |
| phi | 1030179 | 3.304 | 75.57 | 113.33 | 105.28 | 43.59 | 152.95 | 142.37 |

- full LZ77 parse in Open's frame (LAMBDA = 1, exact x1): {'pf': {'saved': 84.0, 'copies': 19.43, 'V': 64.57, 'A_max': 56.52, 'A_max_ns_per_phrase': 9.7, 'A_10': -5.17}, 'di': {'saved': 112.76, 'copies': 19.43, 'V': 93.33, 'A_max': 82.75, 'A_max_ns_per_phrase': 14.21, 'A_10': None}}
- SLP: {'c_rule_ns': 3.155, 'pf': {'A_max_at_g_eq_z': 128.38, 'A_max_at_g_3z': 91.63, 'g_break_even': 46516640, 'g_break_even_over_z': 7.99, 'g_break_even_over_n': 0.2218, 'g_10gbs': 26963550, 'A_max_bwt_rlslp_0274n': -34.52}, 'di': {'A_max_at_g_eq_z': 165.46, 'A_max_at_g_3z': 128.71, 'g_break_even': 58269414, 'g_break_even_over_z': 10.0, 'g_break_even_over_n': 0.2779, 'g_10gbs': 4301109, 'A_max_bwt_rlslp_0274n': 2.56}}
- 10 GB/s caps (body ms x1): {'pf': {'tour_from_bands': None, 'links_to_tour': None}, 'di': {'tour_from_bands': None, 'links_to_tour': None}}
