# Matched `decode_parallel` Direct-Route Decomposition (VM, `workers=4`)

Host: 4-vCPU Intel Xeon KVM VM (Linux 6.18.65, 2 MiB L2/core, 38.5 MiB L3, `thp=[madvise]`, `defrag=[madvise]`).
Pin: `4d84d9448edd36b86dda62a448cad677af9017c6` (staged copy in `target/first-call-output-memory/staged-decomp`, zero repo `src/` edits).
VM timings are exploratory, NOT i9-10900K results. First-call and reusable-buffer rows are strictly separated.

## First-Call Matched Arms — `default` build

### `wikidata-x4` (n=7 rotated rounds)

| Arm | call_ms med | vs `D0_fresh` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB |
|---|---:|---|---:|---:|---:|---:|---:|
| `D0_fresh` | 668.03 | 1.0000 [1.0000, 1.0000] | 51.91 | 2016.5 | 600.6 | 210948 | 891264 |
| `D1_prefault_cold` | 536.14 | 0.8180 [0.7792, 0.8587] | 51.93 | 1981.5 | 47.2 | 6110 | 1012236 |
| `D2_scratch_sink` | 513.97 | 0.7727 [0.7401, 0.8068] | 0.00 | 1936.7 | 30.2 | 7057 | 75936 |
| `D3_timed_fresh` | 702.89 | 1.0516 [1.0201, 1.0841] | 54.17 | 2158.7 | 567.9 | 210940 | 891248 |
| `D3_timed_prefault` | 543.67 | 0.8390 [0.7640, 0.9213] | 50.05 | 1984.1 | 60.6 | 6172 | 1012420 |
| `D4_reuse_p0` | 1520.56 | 2.9010 [1.9495, 4.3169] | 0.00 | 2214.1 | 804.5 | 241145 | 1012012 |

#### `wikidata-x4` (`default`) Phase Breakdown (medians, ms; worker phases are summed across 4 workers)

| Phase | `D3_timed_fresh` ms | `D3_timed_prefault` ms | Diff (fresh - prefault) |
|---|---:|---:|---:|
| `call_ms` | 702.89 | 543.67 | +159.21 |
| `candidates_ms` | 3.34 | 3.48 | -0.13 |
| `decode_new_ms` | 0.32 | 0.30 | +0.02 |
| `budget_ms` | 0.04 | 0.06 | -0.03 |
| `try_zeroed_ms` | 0.01 | 0.00 | +0.01 |
| `resize_decoders_ms` | 0.44 | 3.00 | -2.56 |
| `epoch_wall_ms` | 696.37 | 530.70 | +165.66 |
| `valid_ms` | 0.32 | 0.36 | -0.04 |
| `shrink_ms` | 0.01 | 4.69 | -4.68 |
| `drop_ms` | 54.17 | 50.05 | +4.12 |
| `plan_ms` | 1620.85 | 1654.42 | -33.57 |
| `finish_total_ms` | 1112.68 | 414.40 | +698.28 |
| `finish_program_ms` | 1107.11 | 413.45 | +693.65 |
| `prog_spell_ms` | 1010.85 | 318.80 | +692.06 |
| `prog_crc_ms` | 71.78 | 70.69 | +1.09 |
| `finish_settled_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_literal_copy_ms` | 4.93 | 0.51 | +4.42 |
| `finish_rle_plan_ms` | 0.05 | 0.01 | +0.04 |
| `pool_wait_ms` | 10.73 | 28.43 | -17.70 |

### `wikidata-distinct-1200` (n=7 rotated rounds)

| Arm | call_ms med | vs `D0_fresh` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB |
|---|---:|---|---:|---:|---:|---:|---:|
| `D0_fresh` | 992.27 | 1.0000 [1.0000, 1.0000] | 54.51 | 3301.8 | 564.5 | 222488 | 973964 |
| `D1_prefault_cold` | 806.89 | 0.8300 [0.7726, 0.8916] | 52.83 | 3036.6 | 77.3 | 14229 | 1112224 |
| `D2_scratch_sink` | 830.06 | 0.8114 [0.7696, 0.8555] | 0.00 | 3156.7 | 60.5 | 15077 | 144540 |
| `D3_timed_fresh` | 1003.98 | 1.0031 [0.9513, 1.0577] | 56.55 | 3350.8 | 571.4 | 222400 | 973536 |
| `D3_timed_prefault` | 905.43 | 0.9020 [0.8350, 0.9743] | 56.74 | 3200.8 | 237.0 | 14285 | 1112660 |
| `D4_reuse_p0` | 2858.31 | 2.4350 [1.7756, 3.3392] | 0.00 | 3498.9 | 1925.1 | 257081 | 1112548 |

#### `wikidata-distinct-1200` (`default`) Phase Breakdown (medians, ms; worker phases are summed across 4 workers)

| Phase | `D3_timed_fresh` ms | `D3_timed_prefault` ms | Diff (fresh - prefault) |
|---|---:|---:|---:|
| `call_ms` | 1003.98 | 905.43 | +98.55 |
| `candidates_ms` | 5.00 | 5.75 | -0.75 |
| `decode_new_ms` | 0.29 | 0.32 | -0.02 |
| `budget_ms` | 0.03 | 0.05 | -0.02 |
| `try_zeroed_ms` | 0.01 | 0.00 | +0.01 |
| `resize_decoders_ms` | 0.39 | 3.04 | -2.65 |
| `epoch_wall_ms` | 994.79 | 887.37 | +107.42 |
| `valid_ms` | 0.31 | 0.35 | -0.04 |
| `shrink_ms` | 0.01 | 5.52 | -5.51 |
| `drop_ms` | 56.55 | 56.74 | -0.19 |
| `plan_ms` | 2685.92 | 2756.34 | -70.41 |
| `finish_total_ms` | 1281.74 | 620.43 | +661.31 |
| `finish_program_ms` | 1261.33 | 613.34 | +647.99 |
| `prog_spell_ms` | 1150.60 | 508.16 | +642.44 |
| `prog_crc_ms` | 73.02 | 69.45 | +3.57 |
| `finish_settled_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_literal_copy_ms` | 1.70 | 0.21 | +1.49 |
| `finish_rle_plan_ms` | 20.03 | 6.54 | +13.49 |
| `pool_wait_ms` | 8.67 | 155.23 | -146.56 |

### `text-x8` (n=5 rotated rounds)

| Arm | call_ms med | vs `D0_fresh` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB |
|---|---:|---|---:|---:|---:|---:|---:|
| `D0_fresh` | 146.33 | 1.0000 [1.0000, 1.0000] | 4.31 | 472.4 | 89.0 | 25653 | 113172 |
| `D1_prefault_cold` | 135.03 | 0.8692 [0.7023, 1.0758] | 3.96 | 457.1 | 31.2 | 10300 | 117688 |
| `D2_scratch_sink` | 141.45 | 0.9210 [0.7612, 1.1143] | 0.00 | 467.1 | 56.7 | 11279 | 55684 |
| `D3_timed_fresh` | 145.17 | 0.9243 [0.7827, 1.0914] | 4.19 | 467.1 | 74.6 | 25461 | 112276 |
| `D3_timed_prefault` | 141.47 | 0.9033 [0.6728, 1.2128] | 3.90 | 496.3 | 44.5 | 10092 | 116768 |
| `D4_reuse_p0` | 185.95 | 1.1846 [1.0028, 1.3993] | 0.00 | 470.6 | 79.2 | 26413 | 116196 |

#### `text-x8` (`default`) Phase Breakdown (medians, ms; worker phases are summed across 4 workers)

| Phase | `D3_timed_fresh` ms | `D3_timed_prefault` ms | Diff (fresh - prefault) |
|---|---:|---:|---:|
| `call_ms` | 145.17 | 141.47 | +3.70 |
| `candidates_ms` | 1.27 | 0.88 | +0.39 |
| `decode_new_ms` | 0.21 | 0.07 | +0.14 |
| `budget_ms` | 0.00 | 0.00 | +0.00 |
| `try_zeroed_ms` | 0.01 | 0.00 | +0.01 |
| `resize_decoders_ms` | 0.41 | 0.41 | -0.01 |
| `epoch_wall_ms` | 140.41 | 137.14 | +3.27 |
| `valid_ms` | 0.20 | 0.17 | +0.03 |
| `shrink_ms` | 0.01 | 0.22 | -0.21 |
| `drop_ms` | 4.19 | 3.90 | +0.30 |
| `plan_ms` | 458.78 | 500.11 | -41.33 |
| `finish_total_ms` | 89.86 | 42.07 | +47.79 |
| `finish_program_ms` | 0.00 | 0.00 | +0.00 |
| `prog_spell_ms` | 0.00 | 0.00 | +0.00 |
| `prog_crc_ms` | 0.00 | 0.00 | +0.00 |
| `finish_settled_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_literal_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_rle_plan_ms` | 89.81 | 42.02 | +47.78 |
| `pool_wait_ms` | 4.75 | 4.61 | +0.14 |

### `text` (n=5 rotated rounds)

| Arm | call_ms med | vs `D0_fresh` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB |
|---|---:|---|---:|---:|---:|---:|---:|
| `D0_fresh` | 38.23 | 1.0000 [1.0000, 1.0000] | 0.51 | 79.4 | 33.7 | 10540 | 44696 |
| `D1_prefault_cold` | 40.31 | 0.9280 [0.6959, 1.2375] | 0.50 | 72.6 | 47.0 | 8804 | 46292 |
| `D2_scratch_sink` | 38.93 | 1.0427 [0.7077, 1.5362] | 0.00 | 70.3 | 44.8 | 9913 | 42028 |
| `D3_timed_fresh` | 39.78 | 1.0215 [0.7054, 1.4792] | 0.70 | 74.5 | 39.0 | 10791 | 45676 |
| `D3_timed_prefault` | 35.38 | 0.9809 [0.7398, 1.3005] | 0.50 | 74.3 | 40.6 | 8550 | 45344 |
| `D4_reuse_p0` | 45.91 | 1.1088 [0.9715, 1.2655] | 0.00 | 77.1 | 43.2 | 10937 | 46312 |

#### `text` (`default`) Phase Breakdown (medians, ms; worker phases are summed across 4 workers)

| Phase | `D3_timed_fresh` ms | `D3_timed_prefault` ms | Diff (fresh - prefault) |
|---|---:|---:|---:|
| `call_ms` | 39.78 | 35.38 | +4.40 |
| `candidates_ms` | 0.79 | 0.57 | +0.22 |
| `decode_new_ms` | 0.20 | 0.07 | +0.13 |
| `budget_ms` | 0.00 | 0.00 | +0.00 |
| `try_zeroed_ms` | 0.01 | 0.00 | +0.01 |
| `resize_decoders_ms` | 0.40 | 0.44 | -0.04 |
| `epoch_wall_ms` | 33.29 | 31.85 | +1.44 |
| `valid_ms` | 0.15 | 0.15 | +0.01 |
| `shrink_ms` | 0.01 | 0.04 | -0.03 |
| `drop_ms` | 0.70 | 0.50 | +0.20 |
| `plan_ms` | 109.92 | 110.52 | -0.61 |
| `finish_total_ms` | 12.41 | 5.36 | +7.06 |
| `finish_program_ms` | 0.00 | 0.00 | +0.00 |
| `prog_spell_ms` | 0.00 | 0.00 | +0.00 |
| `prog_crc_ms` | 0.00 | 0.00 | +0.00 |
| `finish_settled_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_literal_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_rle_plan_ms` | 12.41 | 5.35 | +7.06 |
| `pool_wait_ms` | 7.02 | 9.38 | -2.35 |

### `random` (n=5 rotated rounds)

| Arm | call_ms med | vs `D0_fresh` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB |
|---|---:|---|---:|---:|---:|---:|---:|
| `D0_fresh` | 31.87 | 1.0000 [1.0000, 1.0000] | 0.12 | 48.4 | 20.6 | 4911 | 22628 |
| `D1_prefault_cold` | 31.61 | 1.0015 [0.8433, 1.1894] | 0.14 | 51.7 | 11.6 | 4333 | 23712 |
| `D2_scratch_sink` | 32.52 | 0.9821 [0.8848, 1.0901] | 0.00 | 49.5 | 20.7 | 4914 | 22700 |
| `D3_timed_fresh` | 36.60 | 1.1120 [0.9757, 1.2672] | 0.12 | 54.1 | 17.6 | 4911 | 22736 |
| `D3_timed_prefault` | 32.72 | 1.0032 [0.8808, 1.1426] | 0.13 | 51.3 | 15.7 | 4336 | 23892 |
| `D4_reuse_p0` | 34.85 | 1.1280 [0.8997, 1.4141] | 0.00 | 52.7 | 19.9 | 5193 | 23820 |

#### `random` (`default`) Phase Breakdown (medians, ms; worker phases are summed across 4 workers)

| Phase | `D3_timed_fresh` ms | `D3_timed_prefault` ms | Diff (fresh - prefault) |
|---|---:|---:|---:|
| `call_ms` | 36.60 | 32.72 | +3.88 |
| `candidates_ms` | 0.67 | 0.39 | +0.28 |
| `decode_new_ms` | 0.22 | 0.06 | +0.16 |
| `budget_ms` | 0.00 | 0.00 | +0.00 |
| `try_zeroed_ms` | 0.01 | 0.00 | +0.01 |
| `resize_decoders_ms` | 0.27 | 0.29 | -0.02 |
| `epoch_wall_ms` | 34.05 | 30.43 | +3.62 |
| `valid_ms` | 0.15 | 0.15 | +0.00 |
| `shrink_ms` | 0.01 | 0.09 | -0.08 |
| `drop_ms` | 0.12 | 0.13 | -0.01 |
| `plan_ms` | 74.86 | 65.12 | +9.74 |
| `finish_total_ms` | 2.09 | 0.77 | +1.32 |
| `finish_program_ms` | 0.00 | 0.00 | +0.00 |
| `prog_spell_ms` | 0.00 | 0.00 | +0.00 |
| `prog_crc_ms` | 0.00 | 0.00 | +0.00 |
| `finish_settled_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_literal_copy_ms` | 1.14 | 0.45 | +0.69 |
| `finish_rle_plan_ms` | 0.98 | 0.32 | +0.66 |
| `pool_wait_ms` | 23.73 | 24.24 | -0.52 |

### `records` (n=5 rotated rounds)

| Arm | call_ms med | vs `D0_fresh` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB |
|---|---:|---|---:|---:|---:|---:|---:|
| `D0_fresh` | 40.44 | 1.0000 [1.0000, 1.0000] | 0.16 | 55.7 | 19.6 | 5842 | 27036 |
| `D1_prefault_cold` | 32.78 | 0.8601 [0.6052, 1.2222] | 0.16 | 51.9 | 21.5 | 5167 | 27792 |
| `D2_scratch_sink` | 39.43 | 1.0313 [0.8452, 1.2585] | 0.00 | 75.1 | 19.1 | 5841 | 27008 |
| `D3_timed_fresh` | 31.84 | 0.9081 [0.7175, 1.1494] | 0.15 | 59.8 | 24.8 | 5843 | 27144 |
| `D3_timed_prefault` | 32.28 | 0.9185 [0.7632, 1.1054] | 0.15 | 62.0 | 11.8 | 5167 | 27804 |
| `D4_reuse_p0` | 40.76 | 1.0632 [0.8310, 1.3604] | 0.00 | 58.2 | 20.4 | 6025 | 27788 |

#### `records` (`default`) Phase Breakdown (medians, ms; worker phases are summed across 4 workers)

| Phase | `D3_timed_fresh` ms | `D3_timed_prefault` ms | Diff (fresh - prefault) |
|---|---:|---:|---:|
| `call_ms` | 31.84 | 32.28 | -0.45 |
| `candidates_ms` | 0.68 | 0.36 | +0.32 |
| `decode_new_ms` | 0.20 | 0.06 | +0.15 |
| `budget_ms` | 0.00 | 0.00 | +0.00 |
| `try_zeroed_ms` | 0.01 | 0.00 | +0.01 |
| `resize_decoders_ms` | 0.27 | 0.30 | -0.03 |
| `epoch_wall_ms` | 29.01 | 29.86 | -0.85 |
| `valid_ms` | 0.15 | 0.14 | +0.01 |
| `shrink_ms` | 0.01 | 0.07 | -0.06 |
| `drop_ms` | 0.15 | 0.15 | +0.00 |
| `plan_ms` | 73.15 | 71.14 | +2.00 |
| `finish_total_ms` | 2.57 | 0.84 | +1.73 |
| `finish_program_ms` | 0.00 | 0.00 | +0.00 |
| `prog_spell_ms` | 0.00 | 0.00 | +0.00 |
| `prog_crc_ms` | 0.00 | 0.00 | +0.00 |
| `finish_settled_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_literal_copy_ms` | 0.65 | 0.23 | +0.42 |
| `finish_rle_plan_ms` | 1.92 | 0.60 | +1.32 |
| `pool_wait_ms` | 9.12 | 15.33 | -6.21 |

## First-Call Matched Arms — `jcc32` build

### `wikidata-x4` (n=7 rotated rounds)

| Arm | call_ms med | vs `D0_fresh` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB |
|---|---:|---|---:|---:|---:|---:|---:|
| `D0_fresh` | 670.78 | 1.0000 [1.0000, 1.0000] | 54.58 | 1978.5 | 607.7 | 210926 | 891304 |
| `D1_prefault_cold` | 510.94 | 0.7751 [0.7058, 0.8513] | 53.76 | 1841.3 | 84.9 | 6109 | 1012040 |
| `D2_scratch_sink` | 486.70 | 0.7267 [0.6935, 0.7615] | 0.00 | 1785.3 | 34.9 | 6995 | 75648 |
| `D3_timed_fresh` | 642.65 | 0.9800 [0.9192, 1.0449] | 54.04 | 1978.2 | 559.5 | 210690 | 890300 |
| `D3_timed_prefault` | 519.83 | 0.7771 [0.7252, 0.8328] | 53.56 | 1911.9 | 35.1 | 6038 | 1011888 |
| `D4_reuse_p0` | 2678.76 | 3.3636 [2.3100, 4.8976] | 0.00 | 2085.1 | 1980.5 | 241184 | 1012380 |

#### `wikidata-x4` (`jcc32`) Phase Breakdown (medians, ms; worker phases are summed across 4 workers)

| Phase | `D3_timed_fresh` ms | `D3_timed_prefault` ms | Diff (fresh - prefault) |
|---|---:|---:|---:|
| `call_ms` | 642.65 | 519.83 | +122.82 |
| `candidates_ms` | 3.63 | 3.42 | +0.21 |
| `decode_new_ms` | 0.30 | 0.17 | +0.13 |
| `budget_ms` | 0.04 | 0.03 | +0.01 |
| `try_zeroed_ms` | 0.01 | 0.00 | +0.01 |
| `resize_decoders_ms` | 0.36 | 0.36 | -0.01 |
| `epoch_wall_ms` | 634.87 | 506.45 | +128.42 |
| `valid_ms` | 0.27 | 0.36 | -0.09 |
| `shrink_ms` | 0.01 | 4.74 | -4.73 |
| `drop_ms` | 54.04 | 53.56 | +0.48 |
| `plan_ms` | 1451.82 | 1551.36 | -99.53 |
| `finish_total_ms` | 1078.22 | 450.20 | +628.02 |
| `finish_program_ms` | 1072.27 | 448.86 | +623.41 |
| `prog_spell_ms` | 976.95 | 349.93 | +627.02 |
| `prog_crc_ms` | 70.28 | 75.64 | -5.35 |
| `finish_settled_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_literal_copy_ms` | 4.99 | 0.55 | +4.45 |
| `finish_rle_plan_ms` | 0.05 | 0.01 | +0.04 |
| `pool_wait_ms` | 2.23 | 13.53 | -11.30 |

### `wikidata-distinct-1200` (n=7 rotated rounds)

| Arm | call_ms med | vs `D0_fresh` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB |
|---|---:|---|---:|---:|---:|---:|---:|
| `D0_fresh` | 917.67 | 1.0000 [1.0000, 1.0000] | 57.34 | 3010.1 | 583.9 | 222599 | 974676 |
| `D1_prefault_cold` | 786.30 | 0.8385 [0.7679, 0.9154] | 54.19 | 2870.6 | 69.5 | 14081 | 1111684 |
| `D2_scratch_sink` | 753.76 | 0.8177 [0.7682, 0.8703] | 0.00 | 2881.2 | 64.5 | 15269 | 145040 |
| `D3_timed_fresh` | 961.51 | 1.0107 [0.9409, 1.0858] | 54.73 | 3096.8 | 641.3 | 222441 | 973828 |
| `D3_timed_prefault` | 914.07 | 0.9342 [0.8501, 1.0266] | 51.26 | 3053.4 | 182.3 | 14199 | 1112380 |
| `D4_reuse_p0` | 2472.37 | 2.4864 [1.8801, 3.2884] | 0.00 | 3125.7 | 1497.2 | 257024 | 1112172 |

#### `wikidata-distinct-1200` (`jcc32`) Phase Breakdown (medians, ms; worker phases are summed across 4 workers)

| Phase | `D3_timed_fresh` ms | `D3_timed_prefault` ms | Diff (fresh - prefault) |
|---|---:|---:|---:|
| `call_ms` | 961.51 | 914.07 | +47.44 |
| `candidates_ms` | 7.33 | 5.72 | +1.61 |
| `decode_new_ms` | 0.29 | 0.30 | -0.01 |
| `budget_ms` | 0.02 | 0.05 | -0.03 |
| `try_zeroed_ms` | 0.01 | 0.00 | +0.01 |
| `resize_decoders_ms` | 0.36 | 3.00 | -2.64 |
| `epoch_wall_ms` | 949.86 | 896.00 | +53.85 |
| `valid_ms` | 0.31 | 0.85 | -0.54 |
| `shrink_ms` | 0.01 | 5.41 | -5.40 |
| `drop_ms` | 54.73 | 51.26 | +3.47 |
| `plan_ms` | 2540.72 | 2710.37 | -169.65 |
| `finish_total_ms` | 1227.81 | 614.10 | +613.72 |
| `finish_program_ms` | 1205.62 | 607.45 | +598.18 |
| `prog_spell_ms` | 1097.68 | 494.56 | +603.12 |
| `prog_crc_ms` | 70.91 | 72.59 | -1.68 |
| `finish_settled_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_literal_copy_ms` | 1.61 | 0.18 | +1.43 |
| `finish_rle_plan_ms` | 19.60 | 6.41 | +13.19 |
| `pool_wait_ms` | 12.25 | 153.18 | -140.93 |

### `text-x8` (n=5 rotated rounds)

| Arm | call_ms med | vs `D0_fresh` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB |
|---|---:|---|---:|---:|---:|---:|---:|
| `D0_fresh` | 135.75 | 1.0000 [1.0000, 1.0000] | 3.73 | 431.2 | 77.0 | 25639 | 113140 |
| `D1_prefault_cold` | 122.67 | 0.9056 [0.7799, 1.0515] | 4.31 | 431.3 | 30.1 | 10065 | 116952 |
| `D2_scratch_sink` | 128.48 | 0.9628 [0.8133, 1.1398] | 0.00 | 447.5 | 43.4 | 11329 | 55812 |
| `D3_timed_fresh` | 147.20 | 1.0415 [0.9405, 1.1533] | 3.90 | 465.5 | 68.0 | 25600 | 113000 |
| `D3_timed_prefault` | 135.77 | 0.9683 [0.8582, 1.0925] | 3.88 | 445.6 | 36.7 | 9841 | 115956 |
| `D4_reuse_p0` | 189.66 | 1.3552 [1.2811, 1.4337] | 0.00 | 488.8 | 77.2 | 26420 | 116356 |

#### `text-x8` (`jcc32`) Phase Breakdown (medians, ms; worker phases are summed across 4 workers)

| Phase | `D3_timed_fresh` ms | `D3_timed_prefault` ms | Diff (fresh - prefault) |
|---|---:|---:|---:|
| `call_ms` | 147.20 | 135.77 | +11.43 |
| `candidates_ms` | 1.12 | 0.87 | +0.24 |
| `decode_new_ms` | 0.19 | 0.05 | +0.14 |
| `budget_ms` | 0.00 | 0.00 | +0.00 |
| `try_zeroed_ms` | 0.01 | 0.00 | +0.01 |
| `resize_decoders_ms` | 0.36 | 0.36 | -0.01 |
| `epoch_wall_ms` | 142.88 | 131.86 | +11.01 |
| `valid_ms` | 0.15 | 0.16 | -0.01 |
| `shrink_ms` | 0.01 | 0.28 | -0.27 |
| `drop_ms` | 3.90 | 3.88 | +0.02 |
| `plan_ms` | 473.19 | 484.53 | -11.34 |
| `finish_total_ms` | 85.24 | 35.38 | +49.86 |
| `finish_program_ms` | 0.00 | 0.00 | +0.00 |
| `prog_spell_ms` | 0.00 | 0.00 | +0.00 |
| `prog_crc_ms` | 0.00 | 0.00 | +0.00 |
| `finish_settled_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_literal_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_rle_plan_ms` | 85.20 | 35.35 | +49.85 |
| `pool_wait_ms` | 3.36 | 5.20 | -1.84 |

### `text` (n=5 rotated rounds)

| Arm | call_ms med | vs `D0_fresh` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB |
|---|---:|---|---:|---:|---:|---:|---:|
| `D0_fresh` | 31.07 | 1.0000 [1.0000, 1.0000] | 0.54 | 67.4 | 31.1 | 10802 | 45784 |
| `D1_prefault_cold` | 36.76 | 1.0988 [0.8578, 1.4075] | 0.48 | 61.4 | 34.1 | 8768 | 46236 |
| `D2_scratch_sink` | 31.91 | 1.0304 [0.9432, 1.1255] | 0.00 | 61.6 | 39.5 | 9929 | 42216 |
| `D3_timed_fresh` | 32.27 | 1.0367 [0.9812, 1.0953] | 0.57 | 62.2 | 39.9 | 11104 | 46720 |
| `D3_timed_prefault` | 35.26 | 1.1299 [0.8892, 1.4356] | 0.47 | 71.5 | 39.3 | 8799 | 46180 |
| `D4_reuse_p0` | 41.17 | 1.2559 [1.1981, 1.3165] | 0.00 | 66.8 | 42.4 | 10949 | 46200 |

#### `text` (`jcc32`) Phase Breakdown (medians, ms; worker phases are summed across 4 workers)

| Phase | `D3_timed_fresh` ms | `D3_timed_prefault` ms | Diff (fresh - prefault) |
|---|---:|---:|---:|
| `call_ms` | 32.27 | 35.26 | -2.99 |
| `candidates_ms` | 0.73 | 0.59 | +0.14 |
| `decode_new_ms` | 0.19 | 0.05 | +0.14 |
| `budget_ms` | 0.00 | 0.00 | +0.00 |
| `try_zeroed_ms` | 0.01 | 0.00 | +0.01 |
| `resize_decoders_ms` | 0.36 | 0.37 | -0.01 |
| `epoch_wall_ms` | 26.99 | 31.79 | -4.80 |
| `valid_ms` | 0.15 | 0.15 | +0.01 |
| `shrink_ms` | 0.01 | 0.04 | -0.03 |
| `drop_ms` | 0.57 | 0.47 | +0.10 |
| `plan_ms` | 90.05 | 114.27 | -24.22 |
| `finish_total_ms` | 11.66 | 4.52 | +7.14 |
| `finish_program_ms` | 0.00 | 0.00 | +0.00 |
| `prog_spell_ms` | 0.00 | 0.00 | +0.00 |
| `prog_crc_ms` | 0.00 | 0.00 | +0.00 |
| `finish_settled_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_literal_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_rle_plan_ms` | 11.65 | 4.52 | +7.14 |
| `pool_wait_ms` | 2.58 | 6.95 | -4.37 |

### `random` (n=5 rotated rounds)

| Arm | call_ms med | vs `D0_fresh` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB |
|---|---:|---|---:|---:|---:|---:|---:|
| `D0_fresh` | 30.75 | 1.0000 [1.0000, 1.0000] | 0.12 | 53.9 | 16.2 | 4912 | 22792 |
| `D1_prefault_cold` | 28.97 | 1.0193 [0.6815, 1.5246] | 0.14 | 53.4 | 8.6 | 4335 | 23752 |
| `D2_scratch_sink` | 30.98 | 0.9584 [0.7779, 1.1809] | 0.00 | 44.9 | 17.2 | 4911 | 22636 |
| `D3_timed_fresh` | 30.41 | 0.9381 [0.7179, 1.2258] | 0.13 | 45.9 | 17.7 | 4914 | 22788 |
| `D3_timed_prefault` | 32.99 | 1.0512 [0.7413, 1.4905] | 0.13 | 51.8 | 13.2 | 4335 | 23864 |
| `D4_reuse_p0` | 32.65 | 1.1296 [0.9244, 1.3804] | 0.00 | 52.2 | 20.0 | 5191 | 23824 |

#### `random` (`jcc32`) Phase Breakdown (medians, ms; worker phases are summed across 4 workers)

| Phase | `D3_timed_fresh` ms | `D3_timed_prefault` ms | Diff (fresh - prefault) |
|---|---:|---:|---:|
| `call_ms` | 30.41 | 32.99 | -2.58 |
| `candidates_ms` | 0.71 | 0.30 | +0.42 |
| `decode_new_ms` | 0.19 | 0.04 | +0.15 |
| `budget_ms` | 0.00 | 0.00 | +0.00 |
| `try_zeroed_ms` | 0.01 | 0.00 | +0.01 |
| `resize_decoders_ms` | 0.24 | 0.25 | -0.01 |
| `epoch_wall_ms` | 27.98 | 31.05 | -3.07 |
| `valid_ms` | 0.14 | 0.13 | +0.00 |
| `shrink_ms` | 0.01 | 0.08 | -0.08 |
| `drop_ms` | 0.13 | 0.13 | -0.00 |
| `plan_ms` | 56.67 | 61.75 | -5.08 |
| `finish_total_ms` | 2.04 | 0.70 | +1.34 |
| `finish_program_ms` | 0.00 | 0.00 | +0.00 |
| `prog_spell_ms` | 0.00 | 0.00 | +0.00 |
| `prog_crc_ms` | 0.00 | 0.00 | +0.00 |
| `finish_settled_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_literal_copy_ms` | 1.11 | 0.42 | +0.69 |
| `finish_rle_plan_ms` | 0.92 | 0.28 | +0.63 |
| `pool_wait_ms` | 20.74 | 28.49 | -7.75 |

### `records` (n=5 rotated rounds)

| Arm | call_ms med | vs `D0_fresh` [95% CI] | drop_ms | user_ms | sys_ms | minflt | RSS KiB |
|---|---:|---|---:|---:|---:|---:|---:|
| `D0_fresh` | 37.66 | 1.0000 [1.0000, 1.0000] | 0.15 | 62.1 | 21.6 | 5843 | 27040 |
| `D1_prefault_cold` | 34.97 | 0.8608 [0.7306, 1.0143] | 0.18 | 58.1 | 20.1 | 5168 | 27844 |
| `D2_scratch_sink` | 31.34 | 0.8531 [0.5999, 1.2133] | 0.00 | 58.2 | 20.4 | 5844 | 27080 |
| `D3_timed_fresh` | 30.41 | 0.8844 [0.6224, 1.2569] | 0.14 | 54.8 | 22.2 | 5845 | 27176 |
| `D3_timed_prefault` | 29.35 | 0.8416 [0.6280, 1.1277] | 0.17 | 51.1 | 20.7 | 5167 | 27888 |
| `D4_reuse_p0` | 31.80 | 0.9034 [0.6583, 1.2398] | 0.00 | 60.0 | 17.1 | 6024 | 27824 |

#### `records` (`jcc32`) Phase Breakdown (medians, ms; worker phases are summed across 4 workers)

| Phase | `D3_timed_fresh` ms | `D3_timed_prefault` ms | Diff (fresh - prefault) |
|---|---:|---:|---:|
| `call_ms` | 30.41 | 29.35 | +1.06 |
| `candidates_ms` | 0.90 | 0.40 | +0.49 |
| `decode_new_ms` | 0.18 | 0.04 | +0.14 |
| `budget_ms` | 0.00 | 0.00 | +0.00 |
| `try_zeroed_ms` | 0.01 | 0.00 | +0.01 |
| `resize_decoders_ms` | 0.24 | 0.24 | -0.00 |
| `epoch_wall_ms` | 27.60 | 27.07 | +0.52 |
| `valid_ms` | 0.14 | 0.13 | +0.01 |
| `shrink_ms` | 0.01 | 0.06 | -0.05 |
| `drop_ms` | 0.14 | 0.17 | -0.02 |
| `plan_ms` | 67.24 | 68.09 | -0.86 |
| `finish_total_ms` | 2.83 | 0.84 | +1.99 |
| `finish_program_ms` | 0.00 | 0.00 | +0.00 |
| `prog_spell_ms` | 0.00 | 0.00 | +0.00 |
| `prog_crc_ms` | 0.00 | 0.00 | +0.00 |
| `finish_settled_copy_ms` | 0.00 | 0.00 | +0.00 |
| `finish_literal_copy_ms` | 0.66 | 0.23 | +0.43 |
| `finish_rle_plan_ms` | 2.03 | 0.61 | +1.42 |
| `pool_wait_ms` | 10.85 | 10.85 | -0.01 |

## Reusable-Buffer Results (Pass 1 = Second Call, Strictly Separate)

| Build | Corpus | `D4_reuse_p1` call_ms | vs `D0_fresh` [95% CI] | user_ms | sys_ms | minflt | RSS KiB |
|---|---|---:|---|---:|---:|---:|---:|
| `default` | `wikidata-x4` | 496.50 | 0.7578 [0.6978, 0.8230] | 1898.1 | 35.0 | 7164 | 1020836 |
| `default` | `wikidata-distinct-1200` | 829.60 | 0.8140 [0.7675, 0.8632] | 3177.5 | 58.2 | 13059 | 1125112 |
| `default` | `text-x8` | 126.18 | 0.8123 [0.7046, 0.9364] | 448.5 | 23.9 | 9787 | 130792 |
| `default` | `text` | 31.10 | 0.7853 [0.6966, 0.8852] | 79.1 | 23.9 | 6655 | 48868 |
| `default` | `random` | 29.11 | 0.8883 [0.7721, 1.0218] | 48.6 | 11.9 | 3421 | 25900 |
| `default` | `records` | 31.81 | 0.8640 [0.6219, 1.2003] | 56.7 | 14.8 | 4185 | 30552 |
| `jcc32` | `wikidata-x4` | 510.32 | 0.7772 [0.7215, 0.8372] | 1837.2 | 78.0 | 7635 | 1023104 |
| `jcc32` | `wikidata-distinct-1200` | 745.91 | 0.8033 [0.7400, 0.8720] | 2849.0 | 49.9 | 13268 | 1125368 |
| `jcc32` | `text-x8` | 118.62 | 0.9096 [0.8196, 1.0095] | 421.1 | 36.5 | 10012 | 131548 |
| `jcc32` | `text` | 25.62 | 0.8068 [0.7414, 0.8780] | 48.5 | 34.6 | 6780 | 49548 |
| `jcc32` | `random` | 26.92 | 0.8472 [0.6689, 1.0730] | 46.9 | 8.6 | 3596 | 26636 |
| `jcc32` | `records` | 29.36 | 0.7861 [0.5791, 1.0669] | 59.3 | 18.3 | 4091 | 30136 |

## Fallback Route Reference (`decode_parallel_shaped` / `src/whole.rs`, `default`, `wikidata-x4`, n=3)

Separate API/path from direct route (shown for path trace only, NOT a matched direct-route arm):
- `call_ms` med: **894.94 ms**, `drop_ms`: 56.73 ms, `user_ms`: 2256.8, `sys_ms`: 698.2, `minflt`: 217530, `rss_kb`: 899360

