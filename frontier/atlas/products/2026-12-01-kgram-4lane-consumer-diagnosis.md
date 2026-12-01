# Diagnosing the 4-lane consumer regression on sparse `k`-gram BWT first-return maps and establishing `top_3gram_flat_1lane`

**Targets / levers:**
- `top_3gram_flat_1lane` (`4 B/anchor` edges + `8 B/word` packed `(len, start)` spans + single contiguous padded `spelling` arena on `A = I(top_3gram) U {orig_ptr}`, zero RePair grammar pass, zero `inline`/`LONG` branch, zero 4-lane metadata);
- `top_3gram_direct64_1lane` (`8 B/anchor` packed `u64` `(len:20b | start:20b | next_j:24b)` + padded `spelling`, zero dictionary table, 2 memory hops per visit);
- `top_3gram_inline32` (`32 B` inline slots + zero-`memcpy` 32B chunk loop for `> 32 B`, 1-/2-/4-lane);
- `top_3gram_chunk16` (`inline16` bytes unchanged + pre-trimmed `safe_steps` + zero-`memcpy` 16B chunk loop, 1-/2-/4-lane);
- `top_2gram_inline32_4lane` (`32 B` inline slots on `A = I(top_2gram) U {orig_ptr}`, raising inline hit rate from `43.68%` to `86.81%`);
- `ref_f4a_chunk16_4lane` and `ref_f4a_direct64_4lane` (cross-target test on RePair `F4a`).

**Dispositions (strict C2 evaluation against frozen rules in [`registration.md`](../../../research/permutation-product-probes/kgram-4lane-consumer-bench/registration.md)):**
- **Q1 (`inline16` pure loop-mechanism isolation on `top_3gram`): FAIL — REFUTES `memcpy` ABI CLOBBERS AS SOLE CAUSE AND IDENTIFIES THE TRUE REGIME SPLIT.** Exact structural histograms show `top_3gram` has **`90.99%` `LONG (> 16 B)` visits** (`49.47%` in `17..32 B`, `29.01%` in `33..64 B`, `12.51%` `> 64 B`) and `top_2gram` has **`56.32%` `LONG (> 16 B)` (`H = 0.9884 bits`)**, versus `6.45%` on `ctrl_open` and `16.71%` on RePair `F1b`/`F4a`. Replacing `memcpy` + per-step `end` bounds with zero-`memcpy` 16B chunk loops on identical `inline16` bytes (`top_3gram_chunk16_4lane`) leaves 4-lane wall time at `51.33 / 65.78 ms` baseline and `50.62 / 64.70 ms` native (vs `48.72 / 66.26 ms` and `49.18 / 67.50 ms` for `orig_4lane`), still far slower than `top_3gram_orig_1lane` (`32.96 / 53.56 ms`).
- **Q2 (Multi-lane `top_3gram` `<= ref_f4a_orig_4lane`): FAIL — SCOPED MULTI-LANE OBSTRUCTION FOR VARIABLE-TRIP `top_3gram` LOOPS.** Across every tested `top_3gram` layout (`chunk16`, `inline32`, `flat_span`, `direct_span64`), scaling `1-lane -> 2-lane -> 4-lane` regresses monotonically (`flat`: `25.74 -> 36.83 -> 44.06 ms` baseline warm; `direct64`: `23.01 -> 33.65 -> 42.86 ms`). Because `top_3gram` has `41.51%` words `> 32 B` (`H = 0.9791 bits`) and `90.99%` `> 16 B` while its `4 B/anchor` edge array is only `98 KiB/block` (L2-resident), interleaving 2 or 4 variable-trip copy loops multiplies register spills (`3 -> 95` `(%rsp)` ops in `direct64`, `27 -> 134` in `flat`), serializes unpredictable loop-exit branches, and fans out concurrent read/write streams without hiding L3 edge latency. By contrast, on `top_2gram`, raising inline width to `32 B` cuts `> 32 B` visits to `13.19%` (`86.81%` single fixed-width inline hits), so **`top_2gram_inline32_4lane` cures the `top_2gram` 4-lane regression** (`74.22 -> 38.56 ms` base / `76.03 -> 36.71 ms` native warm; `95.78 -> 60.94 ms` base / `96.23 -> 59.98 ms` native cold, beating `top_2gram_orig_1lane` by `-17.5..-19.0%` warm and `-17.7..-18.0%` cold with zero repeat overlap in all 4 cells).
- **Q3 (Cross-target RePair `F4a` `<= 0.95x`): FAIL (SCOPED NEGATIVE).** `ref_f4a_chunk16_4lane` regresses `+15%` warm / `+10%` cold (matching `Walk::run<4>`'s short-word regime where `83.29%` of visits are `<= 16 B`), and `ref_f4a_direct64_4lane` (`54.05 MB`, `+2.96 MB` vs `F4a`) is warm-neutral (`0.988–1.064x`) and `+4.8..+7.1%` slower cold.
- **Pre-registered 1-lane matrix discovery (reported strictly separate from multi-lane Q2, without relaxing C2):** **`top_3gram_flat_1lane`** (`36.83 MB`, **27.9% smaller than RePair `F4a`'s `51.09 MB`**, **9.7% smaller than `top_3gram_orig_1lane`**, **38.4% smaller than `ctrl_open_fwd_4lane`**) **beats 4-lane RePair `F4a` in all four cells with zero repeat overlap**:
  - Baseline warm: **`25.74 ms` `[25.26..27.79]`** (`0.2804x` `ctrl4`, **`0.8821x` `F4a` `[28.70..30.91]`**, `0.7811x` `top_3gram_orig_1lane`);
  - Baseline cold: **`40.20 ms` `[39.49..41.42]`** (`0.2960x` `ctrl4`, **`0.9082x` `F4a` `[43.55..57.93]`**, `0.7505x` `top_3gram_orig_1lane`);
  - Native warm: **`27.28 ms` `[26.90..27.50]`** (`0.2975x` `ctrl4`, **`0.9000x` `F4a` `[28.96..31.24]`**, `0.8276x` `top_3gram_orig_1lane`);
  - Native cold: **`41.30 ms` `[40.70..41.71]`** (`0.3099x` `ctrl4`, **`0.9377x` `F4a` `[43.23..46.33]`**, `0.7811x` `top_3gram_orig_1lane`).
  Alongside it, **`top_3gram_direct64_1lane`** (`44.77 MB`) is the fastest warm arm overall (**`23.01 ms` `[22.63..23.56]`** baseline / **`23.82 ms` `[23.38..25.99]`** native = **`0.786–0.789x` `F4a`**, `0.251–0.260x` `ctrl4`), while paying `49.18–49.75 ms` cold because its `8 B/anchor` edge table doubles cold edge bytes (`22.66` vs `11.33 MB`).

These are **prebuilt consumer witnesses**, not online constructor records or decoder adoption claims. Offline build times (`2.25–2.77 s` for `k`-gram arms vs `19.0–19.8 s` for RePair) are reported separately. No `src/` or `frontier/atlas/catalog.json` edits were made; valuation owns catalogue import.

## Exact contract, pins, and manifest

- **Operation:** Exact first-return map of the BWT forward permutation `p = FL` on anchor set `A` containing `orig_ptr`, emitting source labels `F[x] = L[FL[x]]` in exact cyclic order from `orig_ptr` (repeating periodic orbits to length `n`), verified byte-identical to `mibz2::bwt::walk`.
- **Primary sources:** `origin/master` `b7c881dc` ([`2026-12-01-return-band-consumer-witness.md`](2026-12-01-return-band-consumer-witness.md), commit `6c6cb151`; probe `a8aa7bd3`).
- **Frozen pre-data registration:** commit `9568ad07cac85de0980f0f0249a9ec665ac9e5a0` ([`registration.md`](../../../research/permutation-product-probes/kgram-4lane-consumer-bench/registration.md), SHA-256 `66d7b0a0ba91164229584665abfedd781a473955920c18b663b6428eccd3d9d3`).
- **Implementation and raw evidence:** commit `c6e53b13d5dc9fa37b7779a6f6d672d691ec27e4` ([`kgram-4lane-consumer-bench`](../../../research/permutation-product-probes/kgram-4lane-consumer-bench/), `#![forbid(unsafe_code)]`, `cargo clippy -- -D warnings` 0 warnings):
  - `src/main.rs`: SHA-256 `ecbf5351665a610fd9497d933518684db488af973c6c15a8f28a76a6251a883b` (whitespace-only `cargo fmt` over timed source SHA-256 `6626ca74b5ddf774de54002ccc6ad6c79815bab1e4fa55bc2977a78c23640e5a`, zero AST/semantic change);
  - `data/baseline.tsv` (valid Run 3): SHA-256 `b1a60a3b66d85d125e96026a4b1333f7cde1faba3ce3e4d64fdcc48c380085e1` (log `4733adad683063a19a14cac11cc1e790d918ace1a93b69b43ad1414c4f4d3a02`);
  - `data/native.tsv` (valid Run 1): SHA-256 `b72dc4435c55f205706319c3e7d23be4fa194af86bf0c662dd564be7a4bbd24f` (log `ff8ace7c806fa20a35e92527e3318beaf7caad51816a6c49d409c1625713b456`);
  - `data/baseline_run1_void_contended.tsv` (**retained VOID**): SHA-256 `e46c989ae29678055688b82ab262a31f24814e0b08c25d4e4e94ab035ed777c2` (log `a9714aa31ce7527b389bac1c552ab53435ff9016fd936b95eaea7f3fe6563b31`; `ctrl_open_fwd_4lane` cold spread `1.666x > 1.25x`, `loadavg` up to `4.99`);
  - `data/baseline_run2_void_contended.tsv` (**retained VOID**): SHA-256 `12ffd9cd509190c4331f6cb8cf94e43e303dc76d608e5614e44b79f708b55cdb` (log `63544653830ca9690e1d1aa5988266d2308bb2f4978e2c6f887f2b05995bc975`; `ctrl_open_fwd_4lane` warm spread `1.296x > 1.25x` on repeat 7, `loadavg 2.09`).
- **Input corpus & split:** `wikidata.bz2` rebuilt from `origin/bench-data` (`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`) via `bench/wikidata.py`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`431` blocks, `233` primary blocks `1/64 <= r/n < 0.21`, frozen held-out last `116` blocks = `104,398,845` B).
- **Hardware & toolchain:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), `rustc 1.99.1 (58cf8f9c3 2026-10-13)`, pinned single-threaded to CPU 0 (`taskset -c 0`), 7 interleaved order-reversed repeats, Warm (per-block untimed warm-up) + Cold (64 MiB eviction sweep), baseline x86-64 and `-C target-cpu=native`.

## Exactness, disassembly, and validity gates

- **Synthetic exactness suite:** `448 / 448 PASS` (8 fixtures including `n=1`, `n=2`, periodic `(abac)^4` and `(abac)^64`, `run_heavy`, `json_rep`, `dense_lcg`, and explicit `1..96 B` multi-chunk lane-boundary stress fixture `long_boundary` x 4 anchor masks x 14 consumer variants, with `0xA5` poison prefill).
- **Held-out exactness:** `2,900 / 2,900 PASS` (`25 arms x 116 held-out blocks`, 100% byte-identical to `mibz2::bwt::walk`, `wide_blks = 0` on all 25 arms).
- **Contention validity gate (`ctrl_open_fwd_4lane` spread `<= 1.25x`):**
  - Baseline Run 1: **VOID** (cold spread `1.666x`, `loadavg 2.65 -> 4.99 -> 4.05`);
  - Baseline Run 2: **VOID** (warm spread `1.296x`, cold `1.054x`, `loadavg 1.44 -> 2.09`);
  - **Baseline Run 3 (valid):** **PASS** — warm spread `1.053x` (`90.54..95.31 ms`), cold spread `1.081x` (`130.50..141.04 ms`), `loadavg 0.93 -> 1.00` (`1/74` runnable);
  - **Native Run 1 (valid):** **PASS** — warm spread `1.034x` (`89.54..92.57 ms`), cold spread `1.144x` (`130.29..149.07 ms`), `loadavg 2.09 -> 1.17 -> 1.10` (`1/74` runnable).
- **Disassembly audit (`objdump -d`):** hot loops of all `chunk16`, `inline32`, `flat`, and `direct64` consumers contain `0` `memcpy` calls (remaining calls occur only in the unrolled `<= 2`-step exact tail loop). Stack spill ops (`(%rsp)`): `consume_direct64_1lane` `3` vs `_4lane` `95`; `consume_flat_1lane` `27` vs `_4lane` `134–135`; `consume_inline16_orig_4lane` `192–206` (`4` hot-loop `memcpy` calls); `consume_inline32_1lane/_4lane` (native) emit `12 / 24` AVX2 `%ymm` ops.

## Structural word-length diagnosis (116 held-out Wikidata blocks, `104,398,845` B)

| family | visits | distinct | mean len (B) | `1 B` | `2..16 B` | `17..32 B` | `33..64 B` | `> 64 B` | `LONG (>16 B)` | `> 32 B` | `H(>16 B)` | `H(>32 B)` | `U_1` (`%vis`, MB) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_open` | 13,525,480 | 107,899 | 7.72 | 81.18% | 12.37% | 1.73% | 2.25% | 2.47% | **6.45%** | 4.72% | 0.3451 | 0.2742 | 0.10% (0.42) |
| `ref_f1b` | 2,791,965 | 557,217 | 37.39 | 7.69% | 75.60% | 3.33% | 2.60% | 10.78% | **16.71%** | 13.38% | 0.6509 | 0.5677 | 3.58% (5.83) |
| `top_2gram` | 4,749,592 | 436,958 | 21.98 | 0.00% | 43.68% | 43.13% | 11.05% | 2.14% | **56.32%** | **13.19%** | **0.9884** | 0.5625 | 7.37% (14.90) |
| `top_3gram` | 2,832,044 | 422,682 | 36.86 | 0.00% | 9.01% | **49.47%** | **29.01%** | **12.51%** | **90.99%** | **41.51%** | 0.4370 | **0.9791** | 12.04% (17.72) |

## Measured consumer results (valid runs, 7 interleaved repeats, median `[min..max]` ms)

| arm | total (MB) | `struct` / `dict` (MB) | base warm (`vs F4a`) | base cold (`vs F4a`) | native warm (`vs F4a`) | native cold (`vs F4a`) | offline build (s) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_open_fwd_4lane` | 59.79 | 54.11 / 5.68 | 91.80 `[90.54..95.31]` (3.145x) | 135.79 `[130.50..141.04]` (3.068x) | 91.71 `[89.54..92.57]` (3.026x) | 133.28 `[130.29..149.07]` (3.026x) | 2.56 / 2.59 |
| `ref_f1b_orig_1lane` | 51.08 | 11.17 / 39.91 | 31.20 `[31.03..34.89]` (1.069x) | 51.99 `[51.67..56.98]` (1.175x) | 33.75 `[33.07..34.32]` (1.113x) | 55.20 `[52.48..57.84]` (1.253x) | 19.01 / 19.73 |
| `ref_f4a_orig_4lane` | 51.09 | 11.18 / 39.91 | 29.18 `[28.70..30.91]` (1.000x) | 44.26 `[43.55..57.93]` (1.000x) | 30.31 `[28.96..31.24]` (1.000x) | 44.04 `[43.23..46.33]` (1.000x) | 19.06 / 19.73 |
| `ref_f4a_chunk16_4lane` | 51.09 | 11.18 / 39.91 | 33.77 `[33.38..36.01]` (1.157x) | 48.78 `[47.96..51.02]` (1.102x) | 34.97 `[34.39..36.63]` (1.154x) | 48.41 `[47.51..51.64]` (1.099x) | 19.07 / 19.77 |
| `ref_f4a_direct64_4lane` | 54.05 | 22.35 / 31.71 | 31.04 `[30.20..33.04]` (1.064x) | 47.40 `[46.26..49.28]` (1.071x) | 29.95 `[28.92..31.84]` (0.988x) | 46.17 `[45.66..47.54]` (1.048x) | 19.05 / 19.84 |
| `top_3gram_orig_1lane` | 40.77 | 11.33 / 29.45 | 32.96 `[32.61..34.06]` (1.129x) | 53.56 `[52.34..56.14]` (1.210x) | 32.96 `[32.45..34.52]` (1.088x) | 52.87 `[52.71..55.93]` (1.201x) | 2.28 / 2.25 |
| `top_3gram_orig_4lane` | 40.79 | 11.34 / 29.45 | 48.72 `[48.10..53.89]` (1.669x) | 66.26 `[65.44..70.86]` (1.497x) | 49.18 `[48.42..52.29]` (1.623x) | 67.50 `[65.30..71.48]` (1.533x) | 2.32 / 2.27 |
| `top_3gram_chunk16_1lane` | 40.78 | 11.33 / 29.45 | 31.98 `[30.70..34.14]` (1.096x) | 49.42 `[48.22..50.21]` (1.117x) | 31.91 `[31.29..33.51]` (1.053x) | 49.49 `[48.29..53.54]` (1.124x) | 2.25 / 2.33 |
| `top_3gram_chunk16_2lane` | 40.78 | 11.33 / 29.45 | 39.89 `[39.46..41.74]` (1.367x) | 55.69 `[54.54..58.92]` (1.258x) | 46.76 `[45.65..49.83]` (1.543x) | 61.47 `[61.08..67.07]` (1.396x) | 2.27 / 2.26 |
| `top_3gram_chunk16_4lane` | 40.79 | 11.34 / 29.45 | 51.33 `[49.47..52.95]` (1.759x) | 65.78 `[64.62..67.66]` (1.486x) | 50.62 `[49.59..54.64]` (1.670x) | 64.70 `[62.82..71.21]` (1.469x) | 2.67 / 2.68 |
| `top_3gram_inline32_1lane` | 46.08 | 11.33 / 34.75 | 26.25 `[25.21..28.05]` (0.900x) | 44.76 `[44.47..47.54]` (1.011x) | 24.60 `[24.08..26.18]` (0.812x) | 44.29 `[43.35..44.80]` (1.006x) | 2.67 / 2.67 |
| `top_3gram_inline32_2lane` | 46.09 | 11.33 / 34.75 | 32.34 `[31.44..33.02]` (1.108x) | 49.96 `[49.11..54.07]` (1.129x) | 34.02 `[32.84..34.86]` (1.123x) | 51.59 `[50.44..52.70]` (1.171x) | 2.36 / 2.41 |
| `top_3gram_inline32_4lane` | 46.09 | 11.34 / 34.75 | 40.88 `[39.60..44.35]` (1.401x) | 56.59 `[55.55..57.80]` (1.279x) | 39.58 `[39.19..40.95]` (1.306x) | 56.51 `[55.72..59.72]` (1.283x) | 2.35 / 2.44 |
| **`top_3gram_flat_1lane`** | **36.83** | **11.33 / 25.50** | **25.74** `[25.26..27.79]` (**0.882x**) | **40.20** `[39.49..41.42]` (**0.908x**) | **27.28** `[26.90..27.50]` (**0.900x**) | **41.30** `[40.70..41.71]` (**0.938x**) | **2.30 / 2.34** |
| `top_3gram_flat_2lane` | 36.83 | 11.33 / 25.50 | 36.83 `[36.25..37.79]` (1.262x) | 48.97 `[48.28..49.77]` (1.106x) | 37.40 `[37.16..38.47]` (1.234x) | 49.30 `[48.48..52.16]` (1.120x) | 2.31 / 2.35 |
| `top_3gram_flat_4lane` | 36.84 | 11.34 / 25.50 | 44.06 `[43.15..46.48]` (1.510x) | 54.66 `[53.46..57.91]` (1.235x) | 42.18 `[40.59..43.93]` (1.392x) | 51.94 `[51.04..53.41]` (1.179x) | 2.35 / 2.40 |
| **`top_3gram_direct64_1lane`** | **44.77** | **22.66 / 22.12** | **23.01** `[22.63..23.56]` (**0.789x**) | 49.75 `[47.72..53.43]` (1.124x) | **23.82** `[23.38..25.99]` (**0.786x**) | 49.18 `[48.59..52.67]` (1.117x) | 2.32 / 2.39 |
| `top_3gram_direct64_2lane` | 44.78 | 22.66 / 22.12 | 33.65 `[33.11..34.92]` (1.153x) | 55.25 `[53.81..57.05]` (1.248x) | 35.26 `[34.65..36.27]` (1.163x) | 55.39 `[54.67..59.55]` (1.258x) | 2.59 / 2.77 |
| `top_3gram_direct64_4lane` | 44.78 | 22.67 / 22.12 | 42.86 `[42.66..45.06]` (1.469x) | 59.55 `[58.16..76.95]` (1.345x) | 41.72 `[41.18..42.50]` (1.376x) | 57.16 `[56.50..59.75]` (1.298x) | 2.76 / 2.71 |
| `top_2gram_orig_1lane` | 44.17 | 19.00 / 25.17 | 46.76 `[43.33..49.79]` (1.602x) | 74.30 `[73.20..79.27]` (1.679x) | 45.33 `[43.62..45.98]` (1.496x) | 72.92 `[72.24..74.80]` (1.656x) | 2.55 / 2.52 |
| `top_2gram_orig_4lane` | 44.19 | 19.01 / 25.17 | 74.22 `[74.07..82.84]` (2.543x) | 95.78 `[94.34..96.91]` (2.164x) | 76.03 `[75.01..80.02]` (2.508x) | 96.23 `[94.80..99.44]` (2.185x) | 2.57 / 2.52 |
| `top_2gram_chunk16_4lane` | 44.18 | 19.01 / 25.18 | 74.97 `[72.12..79.13]` (2.569x) | 91.09 `[89.92..97.01]` (2.058x) | 72.70 `[70.55..78.91]` (2.398x) | 89.98 `[87.72..99.27]` (2.043x) | 2.57 / 2.53 |
| **`top_2gram_inline32_4lane`** | **48.73** | **19.01 / 29.72** | **38.56** `[37.27..39.41]` (1.321x) | **60.94** `[59.80..62.30]` (1.377x) | **36.71** `[35.72..38.10]` (1.211x) | **59.98** `[58.42..69.95]` (1.362x) | 2.61 / 2.64 |
| `top_2gram_flat_4lane` | 40.79 | 19.01 / 21.79 | 65.10 `[63.71..66.14]` (2.231x) | 78.71 `[77.90..83.70]` (1.778x) | 58.38 `[57.64..61.72]` (1.926x) | 74.32 `[72.79..76.51]` (1.688x) | 2.49 / 2.52 |
| `top_2gram_direct64_4lane` | 56.30 | 38.01 / 18.29 | 65.24 `[63.37..69.46]` (2.235x) | 90.94 `[90.04..92.87]` (2.055x) | 62.03 `[61.23..63.26]` (2.047x) | 88.91 `[88.67..94.55]` (2.019x) | 2.63 / 2.58 |

*(Decimal MB = `10^6` B; `wide_blks = 0` on all 25 arms; `dict` includes trailing `+16 B` / `+32 B` `spelling` pad per block where used; `struct` includes exact `Lane2`/`Lane4` metadata bytes.)*

## Key mechanisms established and honest caveats

1. **Two distinct consumer regimes governed by fixed-width inline coverage:**
   - **Short-word regime (`>= 83%` single fixed-width inline writes):** `ctrl_open` (`93.55% <= 16 B`), `F4a` (`83.29% <= 16 B`), and `top_2gram_inline32` (`86.81% <= 32 B`). Here 4-lane traversal hides random edge-load latency cleanly: raising `top_2gram`'s inline width from 16 to 32 B flips 4-lane from a `+59..+68%` regression (`74–76 ms`) into a **`-17.5..-19.0%` warm / `-17.7..-18.0%` cold speedup** over 1-lane (`36.7–38.6 ms` warm, `60.0–60.9 ms` cold).
   - **Long-word regime (`> 40%` variable-length multi-chunk writes):** `top_3gram` (`90.99% > 16 B`, `41.51% > 32 B`). Here 1-lane `FlatSpan` (`4 B/anchor` edges + `8 B/word` spans + padded `spelling`) eliminates the `inline`/`LONG` branch and the wasted `16 B * |V|` inline slots, shrinks total bytes to **`36.83 MB`** (`27.9%` smaller than `F4a`, `38.4%` smaller than `ctrl4`), keeps `edges` (`98 KiB/blk`) and `spans` (`29 KiB/blk`) L2/L1d-resident, and **beats 4-lane RePair `F4a` in all four cells with zero repeat overlap (`25.74–27.28 ms` warm, `40.20–41.30 ms` cold, `3.2–3.6x` faster than shipped `ctrl_open_fwd_4lane`)**. Multi-lane interleaving on `top_3gram` is actively harmful because it multiplies stack spills (`3 -> 95` / `27 -> 134` `(%rsp)` ops) and serializes four variable-trip copy loops.
2. **Warm-vs-cold hierarchy split between `DirectSpan64` and `FlatSpan`:** Inlining `(start, len)` into `8 B/anchor` `edges64` makes `top_3gram_direct64_1lane` the fastest warm consumer (`23.01–23.82 ms`, `0.786–0.789x` `F4a`, `3` `(%rsp)` ops, 2 memory hops), but doubling cold edge traffic (`22.66` vs `11.33 MB`) costs `+8–9.5 ms` in L3-cold mode (`49.18–49.75 ms` vs `top_3gram_flat_1lane`'s `40.20–41.30 ms`).
3. **Honest caveats:** Prebuilt consumer evidence on the 2-vCPU Haswell VM only; not a current decoder price, not an online constructor record, and not i9-10900K evidence. Under strict C2, `top_3gram_flat_1lane` is an observed pre-registered 1-lane matrix result, not a relaxation of the multi-lane Q2 rule. Notice that `top_3gram_flat_1lane` is dramatically simpler to construct than `F4a` or `inline16` (no RePair grammar pass, no `inline16` slot packing, no `lens` array, no 4-lane split — just `edges: Vec<u32>`, `spans: Vec<u64>`, and `spelling: Vec<u8>`!).

## Smallest distinct next questions

1. **For `permutation-constructor-golf`:** Now that `top_3gram_flat_1lane` (`36.83 MB`, `0.28–0.31x` `ctrl4`, faster and `28%` smaller than 4-lane `F4a`, zero 4-lane split, zero `inline16` table) is a demonstrated prebuilt target on a single contiguous 3-gram BWT interval `A = I(w) U {orig_ptr}`, establish the first exact online constructor baseline for `top_3gram_flat_1lane` (measuring discovery of `top_3gram`, `L`-run/band-space or direct `OutQ` return-map construction, `spans`/`spelling` emission, and full paid `C + E` vs shipped `Open`).
2. **For `permutation-atlas-valuation`:** Independently audit and import `top_3gram_flat_1lane` (`36.83 MB`, `25.74–27.28 ms` warm / `40.20–41.30 ms` cold), `top_3gram_direct64_1lane` (`44.77 MB`, `23.01–23.82 ms` warm), and `top_2gram_inline32_4lane` (`48.73 MB`, `36.71–38.56 ms` warm / `59.98–60.94 ms` cold) alongside `2026-12-01-return-band-consumer-witness.md`, and record the scoped multi-lane variable-trip obstruction on `top_3gram`.
3. **For `permutation-product-discovery`:** Test whether **`top_3gram_flat_1lane` + 1-use inline/dedup-skipping** (or comparing `k = 3, 4` contiguous BWT intervals and `FlatSpan` 32B-chunk vs 16B-chunk in 1-lane) pushes single-lane `FlatSpan` cold wall time below `38 ms` without growing `total_B` or relying on a transcript.
