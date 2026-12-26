# Whole-Call Pricing Summary (`v0.5.38` fresh `decode_parallel`, i9-10900K 10T)

- **Baseline:** `125.77 ms` (`6.67 GB/s`, `1,208.3 core-ms` call CPU); **Target:** `83.88 ms` (`10.00 GB/s`); **Gap:** `41.89 ms` (`-33.3%`).
- **Concurrency law (9 parallel releases, `170.77 -> 125.77 ms`):** `eta_par = 9.94` cores `[9.90, 9.99]`, `T_fixed = 6.62 ms`, `C_0 = 24.0 core-ms` (`0.402 ms wall / x1 ms`).
- **Bottom-up stage closure:** user `978.0` + kernel out `233.9` + kernel scratch `16.3` + serial `4.7` = `1232.9` vs measured `1208.3` core-ms (residual `+24.6` core-ms, `+2.04%`).
- **Blind calibration:** `25/26` sign/decision accuracy across `16` positives + `10` STOPs/nulls (`MAE = 1.24 ms`, max error `6.74 ms` on `STOP direct-mpw-block wikidata-x4` — exposes unpriced kernel lock/RFO serialization in `MADV_POPULATE_WRITE`).
- **DRAM roofline (`0.5.35` IMC `4.121 B/B`, peak `33.9 GB/s`):** floor `101.97 ms` (100% peak) / `119.96 ms` (85%). `10 GB/s` needs `<= 3.39 B/B` (100%) / `<= 2.881 B/B` (85%).

## Pareto Frontier & Key Portfolios (Wikidata x4, 5,000 Monte Carlo draws)

| Frontier | Portfolio | p50 [p10, p90] ms | d85 ms | GB/s | B/B | Unsafe | Gap closed |
|---|---|---:|---:|---:|---:|---:|---:|
|  | baseline_0538 | 125.77 [125.77, 125.77] | 125.77 | 6.67 | 4.12 | 0 | 0.0% |
| `*` | proposed_safe: b2v9 + A2 | 122.14 [121.58, 122.65] | 122.14 | 6.87 | 4.06 | 0 | 8.7% |
|  | proposed_safe: H81 + A2 | 122.28 [121.71, 122.81] | 122.28 | 6.86 | 4.05 | 0 | 8.3% |
|  | proposed_alt: S + A2 + FIUW8 | 123.55 [123.07, 124.00] | 123.55 | 6.79 | 4.05 | 0 | 5.3% |
| `*` | proposed_full: b2v9 + LB64 + A2 | 121.64 [121.00, 122.25] | 121.84 | 6.90 | 4.15 | 2 | 9.9% |
|  | proposed_plus_cache: b2v9 + LB64 + A2 + hosted_links | 120.82 [119.87, 121.74] | 120.82 | 6.94 | 3.91 | 3 | 11.8% |
| `*` | proposed_plus_lifecycle: b2v9 + LB64 + A2 + hosted_links + worker_free | 120.06 [119.03, 121.15] | 120.06 | 6.99 | 3.91 | 3 | 13.6% |
|  | env_fe_plus_proposed: b2v9 + LB64 + A2 + hosted_links + cfe_A1 | 115.94 [114.48, 117.32] | 115.96 | 7.23 | 3.81 | 4 | 23.5% |
| `*` | env_uc50_plus_fe: uc50 + A2 + cfe_A1 + hosted_links | 98.85 [95.34, 102.28] | 98.86 | 8.49 | 3.00 | 4 | 64.3% |
| `*` | env_uc50_fe_huff50_crc50: uc50 + A2 + cfe_A1 + huff50 + crc50 + hosted_links + worker_free | 89.83 [86.00, 93.61] | 89.87 | 9.34 | 2.68 | 5 | 85.8% |
|  | REF_HELD_2M_only: BOUND_2M_HELD (DO NOT REOPEN) | 115.26 [113.34, 117.22] | 125.77 | 7.28 | 4.32 | 0 | 25.1% |
|  | REF_HELD_2M_plus_proposed: BOUND_2M_HELD + b2v9 + LB64 + A2 | 112.23 [110.34, 114.04] | 126.80 | 7.47 | 4.36 | 2 | 32.3% |
|  | REF_NONFRESH_BSW: recycled output+scratch (violates objective) | 106.98 [105.43, 108.28] | 106.98 | 7.84 | 3.32 | 0 | 44.9% |
