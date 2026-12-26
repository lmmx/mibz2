# SPI Exact Census Bounds (233 x1 + 119 distinct real Open blocks)

Source (read-only): `af4605347cef16c0dc389a9b139749134290dddd:research/uc-intermediate/`

## 1. Information-Theoretic Working-Set Floor (Target Run-ID Only)

Storing even ONE target run-id `k' in [0, r)` per run (`r * ceil(log2(r)) / 8` bytes — NO lengths,
NO bytes, NO deltas, NO multi-edges, NO trie, NO dictionary):

| split | blocks | mean `r` | min–max `r` | `W_target` mean (KiB) | max (KiB) | `W_target / L1d` (32 KiB) | `> L1d` | `> L2` (256 KiB) | `4 B/run` `> L2` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| x1 all (233 blocks) | 233 | 64,985 | 47,936–179,972 | 130.2 | 395.4 | 4.07× (min 2.93×, max 12.36×) | 233/233 | 8/233 | 57/233 |
| x1 train (117 blocks) | 117 | 65,239 | 47,958–136,178 | 130.6 | 299.2 | 4.08× (min 2.93×, max 9.35×) | 117/117 | 3/117 | 28/117 |
| x1 held (116 blocks) | 116 | 64,730 | 47,936–179,972 | 129.7 | 395.4 | 4.05× (min 2.93×, max 12.36×) | 116/116 | 5/116 | 29/116 |
| distinct all (119 blocks) | 119 | 117,747 | 65,395–142,424 | 246.5 | 312.9 | 7.70× (min 3.99×, max 9.78×) | 119/119 | 41/119 | 118/119 |
| distinct dev (60 blocks) | 60 | 117,611 | 66,288–139,938 | 246.8 | 307.5 | 7.71× (min 4.30×, max 9.61×) | 60/60 | 21/60 | 60/60 |
| distinct held (59 blocks) | 59 | 117,886 | 65,395–142,424 | 246.2 | 312.9 | 7.69× (min 3.99×, max 9.78×) | 59/59 | 20/59 | 58/59 |

**Theorem consequence:** 100% of real Open blocks (233/233 x1, 119/119 distinct) exceed L1d (32 KiB)
by 3.0× to 12.7× for a single bare `ceil(log2 r)`-bit target array alone. No `r`-indexed random-access
walk can be L1d-resident.

## 2. Partition-Refinement Lower Bounds Verified Per Block

| split / class | blks | exact | `V/m` | `pieces/r` | `words/r` | `Lam/r` | `nfrag/r` | `cells_bwd/r` | `bwd >= max(r,nfrag)` | `trie/r` | `fwd_ev/r` | `fwd >= max(r,trie)` | `trie/Lam` | `nfrag/Lam` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| x1_train_comma | 117 | 117 | 0.2723 | 0.0999 | 0.0555 | 2.40 | 2.038 | 3.500 | 117/117 | 1.235 | 1.838 | 117/117 | 0.514 | 0.848 |
| x1_held_comma | 116 | 116 | 0.2614 | 0.1012 | 0.0547 | 2.42 | 2.040 | 3.609 | 116/116 | 1.278 | 1.947 | 116/116 | 0.529 | 0.845 |
| x1_train_colon | 117 | 117 | 0.3905 | 0.1083 | 0.0578 | 2.25 | 1.561 | 2.446 | 117/117 | 1.513 | 2.299 | 117/117 | 0.674 | 0.695 |
| x1_held_colon | 116 | 116 | 0.3741 | 0.1090 | 0.0590 | 2.35 | 1.658 | 2.473 | 116/116 | 1.528 | 2.348 | 116/116 | 0.650 | 0.705 |
| x1_train_commacolon | 117 | 117 | 0.6628 | 0.1189 | 0.0562 | 1.70 | 1.406 | 2.373 | 117/117 | 1.104 | 1.631 | 117/117 | 0.648 | 0.826 |
| x1_held_commacolon | 116 | 116 | 0.6355 | 0.1198 | 0.0561 | 1.73 | 1.426 | 2.380 | 116/116 | 1.125 | 1.686 | 116/116 | 0.650 | 0.824 |
| x1_train_quote | 117 | 117 | 1.2190 | 0.1228 | 0.0509 | 1.58 | 1.337 | 2.363 | 117/117 | — | — | — | — | 0.845 |
| x1_held_quote | 116 | 116 | 1.1584 | 0.1232 | 0.0500 | 1.64 | 1.382 | 2.472 | 116/116 | — | — | — | — | 0.844 |
| x1_train_punct | 117 | 117 | 0.9730 | 0.1237 | 0.0551 | 1.65 | 1.374 | 2.354 | 117/117 | — | — | — | — | 0.831 |
| x1_held_punct | 116 | 116 | 0.9226 | 0.1244 | 0.0549 | 1.68 | 1.395 | 2.365 | 116/116 | — | — | — | — | 0.830 |
| distinct_dev_comma | 12 | 12 | — | 0.1164 | 0.0588 | 2.39 | 1.894 | 3.374 | 12/12 | — | — | — | — | 0.793 |
| distinct_held_comma | 59 | 59 | 0.1539 | 0.1142 | 0.0585 | 2.41 | 1.912 | 3.357 | 59/59 | — | — | — | — | 0.793 |
| distinct_dev_colon | 12 | 12 | — | 0.1239 | 0.0671 | 2.28 | 1.545 | 2.268 | 12/12 | — | — | — | — | 0.678 |
| distinct_held_colon | 59 | 59 | 0.2192 | 0.1207 | 0.0668 | 2.31 | 1.587 | 2.272 | 59/59 | — | — | — | — | 0.688 |

## 3. Multi-Separator Tower Peeling Lower Bound (`X_{',:'} -> X_{','}`)

- Direct `X_{','}` forward events (x1 train): **14,031,173**
- `X_{',:'}` forward events: 12,448,099
- Plus `':'` rows eliminated via tower composition: +5,092,866
- Total peeling events (lower bound): **17,540,965** (**1.250×** direct!)

## 4. Break-Even Constructor Budgets vs Frozen 9.80 ms x1 Net Bar (`','`, x1 scale)

| budget scenario | ms x1 | / run (15.55M) | / fwd event (28.58M) | / trie node (19.21M) | / `Lam` byte (37.35M) | / piece (1.55M) | / word (0.86M) |
|---|---:|---:|---:|---:|---:|---:|---:|
| checked_1.3x_allin_ms | 53.83 | 3.46 ns | 1.88 ns | 2.80 ns | 1.44 ns | 34.66 ns | 62.41 ns |
| raw_1.0x_allin_ms | 77.05 | 4.96 ns | 2.70 ns | 4.01 ns | 2.06 ns | 49.61 ns | 89.33 ns |
| checked_1.3x_after_22ir_merge_17.51_ms | 36.32 | 2.34 ns | 1.27 ns | 1.89 ns | 0.97 ns | 23.39 ns | 42.11 ns |
| checked_1.3x_after_w1_fixed_34.2_ms | 19.63 | 1.26 ns | 0.69 ns | 1.02 ns | 0.53 ns | 12.64 ns | 22.76 ns |

Reference measured prices (W2 E1 & MODEL s2): `dfs2` 11.07 ns/event, `merge3` 4.10 ns/run, `K-iii` 12.66 ns/cell,
`K-T16` lookup floor 2.00 ns (VM), L2 random gather 1.33 ns (10T MLP), L3 random gather 4.45 ns (10T MLP),
sequential DRAM write 0.62 ns/B (10T).
