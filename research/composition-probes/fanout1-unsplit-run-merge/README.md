# Pre-Construction Merging of Unsplit Runs (Moonshots Rank 4: Neon #4 + Carbon #3)

- **Claim ID:** `decoder-composition--fanout1-unsplit-run-merge`
- **Mechanism:** `fanout1-zero-split-run-pullback-u16-edges`
- **Baseline:** `origin/master` at `4436c674769ec1d356b824c0f74da2a398c7b239` (v0.5.33)
- **Frozen protocol & kill rule:** [`PROTOCOL.md`](PROTOCOL.md) (frozen pre-data at `dc3ff32b7`)
- **Verdict:** **KILLED (STOP)** — no i9 workstation run registered.

## Summary

We built a standalone `#![forbid(unsafe_code)]` Rust prototype implementing and verifying four pre-construction unsplit-run merge families:
- **`M1` (Neon #4 — Fanout-1 zero-split pullback):** absorb thin runs (`min_w <= w <= 16`, not containing `p`) whose `LF` image falls wholly inside a single thick strip (`w > 16`), via a zero-sort `O(R + ns)` 256-cursor sweep (`w >= 1`, `w >= 2`, `w >= 4`).
- **`M2` (Carbon #3 — Exact 1:1 bijective thin-run chain welding):** weld thin runs (`min_w <= w <= 16`) with exact 1:1 `LF` tunnels (`to_i == from_j && w_i == w_j`, `p not in D_j`) into multi-byte ribbons before construction. We proved and exhaustively verified that `M2` **commutes 100% with `endpoint.rs`** (`∪ D_{r_1..r_L} = ∪ I_{r_0..r_{L-1}}` is disjoint from every thick strip's domain and image), adding **zero strips, zero nodes, and zero elimination steps**.
- **`M3` (Combined `M2 + M1`):** 1:1 thin-run welding composed with fanout-1 thick pullback.
- **`M4` (Carbon #3/#4 — Dense unsplit `w >= 2`/`w >= 3` contraction):** absorb non-splitting runs on dense non-Wikidata corpora (`rust_src`, `docs_md`).

## Correctness & Safety

- `#![forbid(unsafe_code)]` across the entire crate (`src/{lib,premerge,engine,main}.rs`).
- `cargo test --release`: **3/3 passed** — >50,000 exhaustive binary (`n <= 8`) and ternary (`n <= 5`) column×mark×mode×layout checks + malformed bzip2 stream rejection.
- Real-corpus byte-exact + CRC-32 verification (`exact` CLI): **0 mismatches** across all 10–12 arms on `wikidata.bz2`, `rust_src.bz2`, and `docs_md.bz2`.

## Structural, Memory & 16-Bit L2 Cache-Fit Census

### Wikidata (all 233 Open blocks, 209.70 MB, `n = 900,000`)

| Arm | Mean `m` | `m/n` | `m <= 64K` | `ns` | Nodes | Steps | Bands | Words | `next16` KiB | `edges` KiB | `dict` KiB | Hot Walk KiB | Arena KiB | Fits 256K L2 (`edges+dict`) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `M0_base_L16_p32` | 114,024 | 12.67% | 0.4% | 3,240 | 7,738 | 11,455 | 3,553 | 1,059 | 444.9 | 445.4 | 60.0 | 505.4 | 231.4 | 0.0% |
| `M1a_f1_w1_r1_p32` | 88,826 | 9.87% | 2.6% | 11,125 | 18,863 | 48,138 | 9,043 | 2,345 | 344.0 | 347.0 | 530.4 | 877.4 | 887.2 | 0.0% |
| `M1c_f1_w2_r1_u16` | 92,933 | 10.33% | 1.7% | 7,018 | 14,742 | 32,627 | 7,437 | 2,064 | 361.0 | 363.0 | 323.9 | 686.9 | 602.3 | 0.0% |
| `M1d_f1_w4_r1_p32` | 96,935 | 10.77% | 1.3% | 5,295 | 11,754 | 22,323 | 5,741 | 1,623 | 377.1 | 378.7 | 177.7 | 556.4 | 425.0 | 0.0% |
| `M2a_w11_w2_p32` | 85,513 | 9.50% | 10.7% | 3,240 | 7,738 | 11,455 | 3,553 | 2,518 | 320.9 | 334.0 | 90.0 | 424.1 | 231.4 | 0.0% |
| `M2c_w11_w1_u16` | **51,259** | **5.70%** | **85.0%** | **3,240** | **7,738** | **11,455** | **3,553** | 8,103 | **125.7** | **200.2** | 198.8 | 399.1 | **231.4** | 0.0% |
| `M3a_comb_w2_f2_u16` | 72,204 | 8.02% | 64.8% | 5,666 | 12,220 | 28,898 | 6,431 | 3,433 | 207.4 | 282.0 | 363.4 | 645.4 | 524.1 | 0.0% |

### Non-Wikidata (`rust_src` 40 blocks / 35.43 MB; `docs_md` 27 blocks / 24.30 MB)

- **`rust_src`:** `0.0%` of blocks reach `m <= 65,536` in any arm. `M0` has `m = 418,259` (`47.2%`, `hot = 1,689 KiB`); `M1a` drops `m` to `260,392` (`29.4%`) but blows `ns` to `62,539` (`40/40` `Wide` nodes), `steps` to `203,132` (`7.5×`), and `arena` to `4.37 MiB`; `M2c` drops `m` to `330,859` (`37.4%`) but inflates `words` to `16,035` (`hot = 2.84 MiB`); `M4a`/`M4b` leave `m = 349K–369K` (`hot = 1.50–1.55 MiB`, `arena = 1.13–1.22 MiB`).
- **`docs_md`:** `0.0%` of blocks reach `m <= 65,536` in any arm. `M0` has `m = 596,383` (`66.3%`, `hot = 2,372 KiB`); `M1a` drops `m` to `442,719` (`49.2%`) with `ns = 84,275` (`27/27` `Wide` nodes) and `arena = 5.75 MiB`; `M2c` drops `m` to `459,808` (`51.1%`) with `26,321` words (`hot = 4.03 MiB`); `M4a`/`M4b` leave `m = 528K–556K` (`hot = 3.59–4.16 MiB`).

## Paid End-to-End CPU Benchmarks (VM, `CLOCK_THREAD_CPUTIME_ID` via `/proc/thread-self/schedstat`, alternating sweeps)

### Wikidata (233 Open blocks, 209.70 MB, median ms)

| Arm | `default` warm | `jcc32` warm | `default` fresh | `jcc32` fresh | `jcc32` warm `pre / elim / wire / walk / rle+crc` (ms) |
|---|---:|---:|---:|---:|---|
| `SHIP_DEFAULT` (`OpenCells`) | **359.90** (`1.716 ns/B`) | **335.89** (`1.602 ns/B`) | **383.50** | **341.34** | shipped `origin/master` `4436c674` |
| `SHIP_SEGMENTED` | 752.97 (`3.591 ns/B`) | 824.27 (`3.931 ns/B`) | 863.54 | 737.33 | shipped `Segmented` |
| `M0_base_L16_p32` | 1304.27 (`1.000×`) | 1268.08 (`1.000×`) | 1496.33 | 1337.73 | `358.7 / 140.0 / 212.3 / 493.2 / 60.5` |
| `M1a_f1_w1_r1_p32` | 1835.49 (`1.407×`) | 1718.18 (`1.355×`) | 2078.68 | 1757.74 | `548.3 / 475.1 / 209.5 / 386.5 / 51.4` |
| `M1b_f1_w1_r1_u16` | 1927.36 (`1.478×`) | 1738.49 (`1.371×`) | 2016.95 | 1892.79 | `523.3 / 503.2 / 214.2 / 393.8 / 60.9` |
| `M1c_f1_w2_r1_u16` | 1632.37 (`1.252×`) | 1565.05 (`1.234×`) | 1761.89 | 1718.46 | `494.5 / 350.1 / 212.4 / 433.3 / 59.4` |
| `M1d_f1_w4_r1_p32` | 1450.44 (`1.112×`) | 1386.79 (`1.094×`) | 1611.90 | 1442.38 | `459.4 / 238.4 / 226.7 / 402.5 / 44.0` |
| `M2a_w11_w2_p32` | 2786.58 (`2.137×`) | 2483.90 (`1.959×`) | 2879.15 | 2678.50 | `734.6 / 131.7 / 1098.4 / 463.2 / 54.5` |
| `M2c_w11_w1_u16` | 2499.87 (`1.917×`) | 2288.61 (`1.805×`) | 2570.66 | 2257.55 | `1029.7 / 133.7 / 667.3 / 402.7 / 51.7` |
| `M3a_comb_w2_f2_u16` | 3076.62 (`2.359×`) | 3051.30 (`2.406×`) | 3215.53 | 2825.98 | `904.4 / 303.3 / 1281.9 / 428.0 / 63.3` |

### Non-Wikidata (`rust_src` 40 blocks, `docs_md` 27 blocks, warm median ms)

| Corpus | `SHIP_SEGMENTED` (def / jcc32) | `M0_base_L16` (def / jcc32) | Best pre-merge arm (def / jcc32) |
|---|---:|---:|---:|
| `rust_src` | **146.13 / 141.61** | 895.20 / 840.12 | `M1d` 961.35 / `M4b` 899.01 (`6.35×–6.58×` Seg, `1.07×` `M0`) |
| `docs_md` | **98.73 / 95.79** | 878.91 / 797.05 | `M1d` 996.02 / `M1d` 953.41 (`9.95×–10.09×` Seg, `1.13×–1.20×` `M0`) |

## Composability with Sessions 3 & 5

- **Session 3 (no placeholder pieces / no word copying):** `M1` makes Session 3 **harder/worse** (`3.4×` more strips, `4.2×` more steps, `8.8×` larger dictionary). `M2` is **orthogonal** to Session 3's elimination (zero added strips/steps), but **harder/worse** for Session 3's L1d-resident deduplicated dictionary because `M2c` inflates unique words `7.65×` (`1,059 -> 8,103`, `199 KiB`).
- **Session 5 (backward construction deleting sort queues):** Both `M1` and `M2` make Session 5 **harder**. `M1` requires an extra pass over all 65,000 runs before elimination and triples the strip count; `M2` breaks monotonic `F`-bucket order, destroying sequential vector-ramp wiring.

## Raw Evidence

All raw TSVs live in `data/`:
- `data/census_{wikidata,rust_src,docs_md}.tsv`
- `data/bench_wikidata_{default,jcc32}_{warm,fresh}.tsv`
- `data/bench_{rust_src,docs_md}_{default,jcc32}_warm.tsv`
