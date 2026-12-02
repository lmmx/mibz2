# Prebuilt consumer witnesses for sparse `k`-gram BWT intervals and `d`-balanced labelled return bands

**Targets / levers:**
- `top_3gram_edge` (1-lane and 4-lane direct `4 B/anchor` `DictReturnMap` on the single contiguous top 3-gram BWT interval `A = I(top_3gram) U {orig_ptr}`, zero RePair grammar pass, zero fast-forward);
- `top_2gram_edge` (1-lane and 4-lane direct `4 B/anchor` `DictReturnMap` on `A = I(top_2gram) U {orig_ptr}`);
- `top_3gram_band_d2` (`d = 2` balanced `16 B/band` `BandReturnMap` on `A = I(top_3gram) U {orig_ptr}`, `ff_max <= 4`);
- `top_2gram_band_d2` (original-coordinate vs rank-coordinate `d = 2` balanced bands on `A = I(top_2gram) U {orig_ptr}`);
- `fbucket_top1_band_d2` (`d = 2` balanced bands on `A = F_bucket(top1) U {orig_ptr}`).

**Dispositions (strict C2 evaluation against frozen rules):**
- **Q1 (`k`-gram direct-edge consumer): VERIFIED PREBUILT CONSUMER WITNESS (PASS).** `top_3gram_edge_4lane` clears the literal frozen Q1 gate (`<= 0.65x` vs `ctrl_open_fwd_4lane`, zero repeat overlap, total bytes `<= ctrl4`) across both warm and L3-cold modes and both baseline and native builds (`0.490–0.529x`). More strikingly, **`top_3gram_edge_1lane`** reaches **`33.14 / 52.82 ms` baseline (`0.357x / 0.395x`) and `31.92 / 52.03 ms` native (`0.341x / 0.382x`)** at **`40.77 MB`** (`31.8%` smaller than shipped 4-lane Open and `20.2%` smaller than `F1b`), **matching or beating RePair `F1b_repair_unb`** (`31.82–33.94 ms` warm, `51.96–54.27 ms` cold, `51.08 MB`) with **zero RePair grammar pass** (`8.3x` faster offline build) and **no cold 1-use dictionary collapse**.
- **Q2 (`d = 2` balanced return bands): VERIFIED PREBUILT BAND WITNESS (PASS) on `top_3gram_band_1lane` (`0.624–0.627x` warm, `0.527–0.548x` cold, `43.35 MB <= 59.79 MB`), plus SCOPED OBSTRUCTION on high-visit `fbucket_top1_band_1lane` (`2.13–2.14x` warm, `1.54–1.58x` cold — slower than shipped 4-lane Open despite compact `37.18 MB` footprint).** Band fast-forward navigation costs **`1.76–1.93x` warm / `1.33–1.39x` cold** relative to direct `4 B/anchor` row edges on identical sparse `k`-gram anchor sets.
- **Q3 (original sparse vs rank-coordinate `d = 2` bands on `top_2gram`, `a <= 2`): EXACT ZERO BAND SAVING AND NULL TIMING DIFFERENCE.** Across all 116 held-out blocks (`223` components), `B_orig - B_rank = 0` (`799,383` base / `960,384` balanced bands identically), rank adds `+2,676 B` (`12 * 223 B`) for the component directory, and consumer wall ratios are `0.997x` warm / `0.987–1.000x` cold with overlapping repeat intervals.

These are **prebuilt consumer witnesses**, not online constructor records or decoder adoption claims. Offline construction times (`2.06–3.02 s` for `k`-gram/band arms vs `14.86–18.44 s` for RePair) are reported separately and never conflated with online construction. No `src/` or `frontier/atlas/catalog.json` edits were made; valuation owns catalogue import.

## Exact contract, pins, and manifest

- **Operation:** Exact first-return map of the BWT forward permutation `p = FL` on anchor set `A` containing `orig_ptr`, emitting source labels `F[x] = L[FL[x]]` in exact cyclic order from `orig_ptr` (repeating periodic orbits to length `n`), verified byte-identical to `mibz2::bwt::walk`. Every cycle intersecting `A` is preserved; cycles disjoint from `A` emit nothing.
- **Primary sources:** `origin/master` `12587e49` ([`2026-11-30-return-band-sparse-limits.md`](2026-11-30-return-band-sparse-limits.md), [`2026-12-01-sparse-labelled-coordinates.md`](2026-12-01-sparse-labelled-coordinates.md), [`ideal-permutation-structures/results.md`](../../../docs/journal/2026-11-24-algorithm-level/ideal-permutation-structures/results.md)).
- **Frozen pre-data registration:** commit `62c5a35045e9591239f067a10e41928ec667efaf` ([`registration.md`](../../../research/permutation-product-probes/return-bands-consumer-bench/registration.md), SHA-256 `4cb9a016f8732fb8f2b5ef28bb1ee9ea315b54233bf88e2a3b79317a3429ab87`).
- **Implementation and raw evidence:** commit `a8aa7bd326899ad5b83661fb1f6ec2e419d2a28f` ([`return-bands-consumer-bench`](../../../research/permutation-product-probes/return-bands-consumer-bench/), `#![forbid(unsafe_code)]`, `cargo clippy -- -D warnings` 0 warnings):
  - `src/main.rs`: SHA-256 `339d114c047b044652541f1ac2641d4eed764a744d5ae50111977b716d12193e`
  - `data/baseline.tsv`: SHA-256 `ff0eefd66a830a87f5ee421603e512b15082ee9f8af15dba9298320a3b6728a7` (log `f50cbcced8e537bc4d3ed33994bec561541d9bf9d3bff45e6a0a2529235a7348`)
  - `data/native.tsv`: SHA-256 `2736000543604aac3e0c279cb5bfc0d4c6dfaee4a391d012962ace132cede599` (log `39d51c4cd0d203fe838598dbf872fc3dfc73883b5fdad84ced4648fae13804b1`)
  - `data/baseline_run1_void_contended.tsv`: SHA-256 `258556e36b9ac0edfb444e3e0b19813b4b59178f197e164ac68cd7a3305fb641` (log `cb52e4ef868b76d84b61f0c4ca507c01fe692a3013c34440a8f3331e656fbc10`, **retained VOID**: `ctrl_open_fwd_4lane` warm spread `1.422x > 1.25x` from a single transient spike; never used as evidence).
- **Input corpus & split:** `wikidata.bz2` rebuilt from `origin/bench-data` (`a0692452b67ec3a8833e1fc4adf58a4f09cd9e6a`) via `bench/wikidata.py`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`431` blocks, `233` primary blocks `1/64 <= r/n < 0.21`). Frozen held-out split: last `116` primary blocks (`104,398,845` decoded bytes; zero parameters fitted on held-out).
- **Hardware & protocol:** 2-vCPU Intel Xeon @ 2.30 GHz KVM VM (Haswell, AVX2, 32 KiB L1d, 256 KiB L2, 45 MiB L3), pinned single-threaded to CPU 0 (`taskset -c 0`), reusable `out` buffer (`n + 16`), 7 interleaved order-reversed repeats in both Warm (per-block untimed warm-up immediately before timing) and Cold (64 MiB cache-eviction sweep before each 116-block pass), compiled for both baseline x86-64 and `-C target-cpu=native`.

## Exactness and validity gates

- **Synthetic exactness suite:** `240 / 240 PASS` (8 cases including `n=1`, `n=2`, periodic `(abac)^4` and `(abac)^64`, `run_heavy`, `json_rep`, `dense_lcg` x 6 anchor families x 5 consumer layouts).
- **Held-out exactness:** `1,740 / 1,740 PASS` (15 arms x 116 held-out blocks, 100% byte-identical to `mibz2::bwt::walk`), `ff_max = 4 <= 2d` on every `d = 2` band arm, `wide_blks = 0` on every edge arm, and `B_orig <= B_rank + 2(a - 1)` verified on 116/116 blocks.
- **Contention validity gate (`ctrl_open_fwd_4lane` spread `<= 1.25x`):**
  - Baseline run 1: **VOID (contended)** — warm spread `1.422x` (`94.29..134.08 ms`), cold spread `1.176x`. Retained in `data/baseline_run1_void_contended.*`.
  - Baseline run 2 (valid): **PASS** — warm spread `1.086x` (`91.73..99.65 ms`), cold spread `1.035x` (`132.86..137.46 ms`), `loadavg 1.01 -> 1.10`.
  - Native run (valid): **PASS** — warm spread `1.036x` (`92.29..95.58 ms`), cold spread `1.025x` (`134.13..137.50 ms`), `loadavg 1.06 -> 1.04`.

## Measured results (116 held-out Wikidata blocks, `104,398,845` B)

### Representation accounting (identical across baseline and native builds; `wide_blks = 0` on all edge arms)

| arm | visits | `lit%` | `B_bal` (`B_0`) | `struct` (MB) | `dict` (MB) | `total` (MB) | `U_1` (MB, `%vis`) | `ff/vis` (`max`) | offline build (ms, base / nat) |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `ctrl_open_fwd_1lane` | 13,525,480 | 81.18% | — | 54.10 | 5.68 | 59.78 | 0.42 (0.10%) | — | 2,427 / 2,370 |
| `ctrl_open_fwd_4lane` | 13,525,480 | 81.18% | — | 54.11 | 5.68 | 59.79 | 0.42 (0.10%) | — | 2,396 / 2,391 |
| `ref_f1a_1lane` | 4,557,961 | 6.10% | — | 18.23 | 14.57 | 32.80 | 0.63 (1.40%) | — | 14,876 / 14,855 |
| `ref_f1b_1lane` | 2,791,965 | 7.69% | — | 11.17 | 39.91 | 51.08 | 5.83 (3.58%) | — | 18,198 / 18,443 |
| `ref_f4a_4lane` | 2,791,965 | 7.69% | — | 11.18 | 39.91 | 51.09 | 5.83 (3.58%) | — | 18,241 / 18,374 |
| **`top_2gram_edge_1lane`** | 4,749,592 | 0.00% | — | 19.00 | 25.17 | 44.17 | 14.90 (7.37%) | — | 2,065 / 2,122 |
| `top_2gram_edge_4lane` | 4,749,592 | 0.00% | — | 19.01 | 25.17 | 44.19 | 14.90 (7.37%) | — | 2,078 / 2,093 |
| **`top_3gram_edge_1lane`** | **2,832,044** | **0.00%** | — | **11.33** | **29.45** | **40.77** | 17.72 (12.04%) | — | **2,183 / 2,232** |
| **`top_3gram_edge_4lane`** | **2,832,044** | **0.00%** | — | **11.34** | **29.45** | **40.79** | 17.72 (12.04%) | — | **2,182 / 2,187** |
| `fbucket_top1_band_1lane` | 15,667,867 | 0.00% | 1,221,374 (925,100) | 19.54 | 17.63 | 37.18 | 9.45 (1.80%) | 0.8834 (4) | 3,025 / 2,929 |
| `top_2gram_band_1lane` | 4,749,592 | 0.00% | 960,384 (799,383) | 15.37 | 25.17 | 40.54 | 14.90 (7.37%) | 0.7812 (4) | 2,846 / 2,699 |
| `top_2gram_rank_band_1lane` | 4,749,592 | 0.00% | 960,384 (799,383) | 15.37 (+2.68 KB dir) | 25.17 | 40.54 | 14.90 (7.37%) | 0.7812 (4) | 2,620 / 2,672 |
| `top_2gram_band_4lane` | 4,749,592 | 0.00% | 960,384 (799,383) | 15.38 | 25.17 | 40.56 | 14.90 (7.37%) | 0.7812 (4) | 2,606 / 2,887 |
| **`top_3gram_band_1lane`** | **2,832,044** | **0.00%** | **868,627 (741,512)** | **13.90** | **29.45** | **43.35** | 17.72 (12.04%) | **0.6620 (4)** | 2,612 / 2,668 |
| `top_3gram_band_4lane` | 2,832,044 | 0.00% | 868,627 (741,512) | 13.91 | 29.45 | 43.36 | 17.72 (12.04%) | 0.6620 (4) | 2,608 / 2,696 |

*(Decimal MB = `10^6` B; `dict` includes `inline16` (16 B/entry, 256 literal slots included) + `lens` + `spelling`; `struct` includes `edges`/`band_lo`+`band_body` + sentinel + `12 * comps` + `Lane4`/`BandLane4` metadata.)*

### Consumer wall times (7 interleaved repeats, median `[min..max]` ms, ratio vs `ctrl_open_fwd_4lane`)

| arm | baseline warm (ratio) | baseline cold (ratio) | native warm (ratio) | native cold (ratio) | frozen gate |
|---|---:|---:|---:|---:|---|
| `ctrl_open_fwd_1lane` | 120.11 `[118.74..122.46]` (1.295x) | 208.44 `[202.40..217.09]` (1.560x) | 130.48 `[126.41..135.12]` (1.393x) | 215.09 `[208.42..217.36]` (1.579x) | control |
| `ctrl_open_fwd_4lane` | 92.75 `[91.73..99.65]` (1.000x) | 133.59 `[132.86..137.46]` (1.000x) | 93.66 `[92.29..95.58]` (1.000x) | 136.22 `[134.13..137.50]` (1.000x) | baseline |
| `ref_f1a_1lane` | 46.11 `[45.42..51.23]` (0.497x) | 70.15 `[69.66..70.91]` (0.525x) | 48.40 `[47.82..50.71]` (0.517x) | 72.67 `[72.15..81.63]` (0.534x) | ref `F1a` |
| `ref_f1b_1lane` | 31.82 `[31.13..32.80]` (0.343x) | 51.96 `[51.25..53.52]` (0.389x) | 33.94 `[32.79..38.50]` (0.362x) | 54.27 `[53.11..56.03]` (0.398x) | ref `F1b` |
| `ref_f4a_4lane` | 29.38 `[29.00..29.78]` (0.317x) | 44.04 `[43.61..46.55]` (0.330x) | 29.69 `[29.17..31.79]` (0.317x) | 44.52 `[44.07..47.86]` (0.327x) | ref `F4a` |
| **`top_2gram_edge_1lane`** | **44.71** `[43.70..47.09]` (**0.482x**) | **74.97** `[74.02..76.66]` (**0.561x**) | **44.34** `[43.50..47.24]` (**0.473x**) | **73.70** `[72.37..82.83]` (**0.541x**) | beats `F1a` warm |
| `top_2gram_edge_4lane` | 73.93 `[73.30..75.46]` (0.797x) | 96.23 `[95.24..104.20]` (0.720x) | 75.94 `[75.41..77.51]` (0.811x) | 97.40 `[96.09..100.48]` (0.715x) | Q1:FAIL (4L regresses) |
| **`top_3gram_edge_1lane`** | **33.14** `[32.35..33.88]` (**0.357x**) | **52.82** `[52.11..54.56]` (**0.395x**) | **31.92** `[31.70..38.56]` (**0.341x**) | **52.03** `[51.89..53.63]` (**0.382x**) | **matches/beats `F1b`** |
| **`top_3gram_edge_4lane`** | **49.03** `[48.42..49.95]` (**0.529x**) | **67.11** `[65.66..68.49]` (**0.502x**) | **49.25** `[48.09..51.26]` (**0.526x**) | **66.77** `[65.69..67.27]` (**0.490x**) | **Q1:PASS (`<=0.65x`)** |
| `fbucket_top1_band_1lane` | 198.61 `[196.47..206.84]` (2.141x) | 210.68 `[207.96..211.96]` (1.577x) | 199.19 `[197.75..206.60]` (2.127x) | 209.22 `[208.46..211.61]` (1.536x) | **Q2:OBSTRUCTION** |
| `top_2gram_band_1lane` | 86.16 `[85.36..90.69]` (0.929x) | 99.94 `[99.42..100.78]` (0.748x) | 84.48 `[83.79..86.34]` (0.902x) | 98.74 `[97.41..105.13]` (0.725x) | Q2:FAIL warm / PASS cold |
| `top_2gram_rank_band_1lane` | 85.91 `[84.89..89.05]` (0.926x) | 99.98 `[99.27..107.40]` (0.749x) | 84.26 `[83.63..84.79]` (0.900x) | 97.42 `[96.85..98.58]` (0.715x) | Q3:null vs orig |
| `top_2gram_band_4lane` | 118.43 `[118.19..120.52]` (1.277x) | 131.60 `[130.82..138.46]` (0.985x) | 125.90 `[123.11..145.19]` (1.344x) | 136.96 `[136.22..140.16]` (1.005x) | Q2:FAIL (4L regresses) |
| **`top_3gram_band_1lane`** | **58.15** `[57.36..61.48]` (**0.627x**) | **73.26** `[72.32..78.47]` (**0.548x**) | **58.41** `[56.69..60.70]` (**0.624x**) | **71.83** `[70.65..79.98]` (**0.527x**) | **Q2:PASS (`<=0.75x`)** |
| `top_3gram_band_4lane` | 74.21 `[73.37..78.85]` (0.800x) | 88.76 `[87.89..94.87]` (0.664x) | 77.51 `[77.04..79.20]` (0.828x) | 92.57 `[92.16..96.70]` (0.680x) | Q2:FAIL warm |

## Key mechanisms established and honest caveats

1. **A single contiguous 3-gram BWT interval (`top_3gram_edge_1lane`) replicates `F1b`'s consumer speed without any grammar pass:** `31.92–33.14 ms` warm / `52.03–52.82 ms` cold (`0.341–0.357x` warm, `0.382–0.395x` cold vs shipped 4-lane Open), matching or beating RePair `F1b` (`31.82–33.94 ms` warm, `51.96–54.27 ms` cold) at `20.2%` smaller total bytes (`40.77` vs `51.08 MB`). Its `12.04%` (`17.72 MB`) 1-use visit tail does not degrade the cold/warm ratio (`1.59–1.63x` vs `F1b`'s `1.60–1.63x`).
2. **Band navigation overhead vs direct row edges:** On the exact same anchor sets (1-lane), `d = 2` balanced band navigation adds `+40–41 ms` warm / `+25 ms` cold on `top_2gram` (`1.91–1.93x` warm, `1.33–1.34x` cold) and `+25–26 ms` warm / `+20 ms` cold on `top_3gram` (`1.76–1.83x` warm, `1.38–1.39x` cold). While `top_3gram_band_1lane` earns the first verified prebuilt band witness (`0.53–0.63x` vs shipped 4-lane Open), direct `4 B/anchor` edges on `top_3gram` are both faster (`1.76–1.83x` warm) and smaller (`40.77` vs `43.35 MB`). Conversely, high-visit `fbucket_top1_band_1lane` (`15.67 M` visits) is an explicit consumer obstruction (`2.13–2.14x` slower warm).
3. **Unexpected 4-lane regression on `k`-gram arms (diagnostic lead):** Whereas 4-lane speeds up `ctrl_open` (`0.72–0.77x`) and `F1b -> F4a` (`0.87–0.92x` warm, `0.82–0.85x` cold), our 4-lane loop *slowed down* `top_3gram_edge` (`+48–54%` warm, `+27–28%` cold), `top_2gram_edge` (`+65–71%` warm), and both `k`-gram band arms (`+27–49%` warm). Because `k`-gram return words have `0%` literals and mean length `22–37 B`, a large share hit the `len == LONG` (`> 16 B`) `copy_from_slice`/`memcpy` path inside the 4-lane loop (inducing four interleaved long-word copies and live-lane register spills per iteration, unlike `F1b`'s `83.2%` `<= 16 B` inline fast path). Diagnosing and testing an inline-32B or spilled-copy-free 4-lane loop for `top_3gram_edge` is a distinct next experiment, not assumed here.
4. **Original vs rank coordinates (`Q3`):** On `a <= 2` contiguous `k`-gram intervals (`top_2gram`), rank coordinates save zero bands (`799,383` base / `960,384` balanced identical on 116/116 blocks), add `12a` bytes for the component directory, and show no consumer speed difference (`0.997x` warm, `0.987–1.000x` cold).
5. **Caveats:** Prebuilt consumer evidence on the 2-vCPU Haswell VM only; not a decoder price, not an online constructor, and not i9-10900K evidence. Note that `top_3gram_edge` has a far simpler anchor definition than RePair `F1b` (one single contiguous BWT interval `I(w)`, zero grammar pass, zero `l_le_16` edge graph), making it an immediately compelling target for both **valuation** (catalogue import & current matched pricing) and **constructor golf** (building `top_3gram` direct edges from `L`-runs without full row chasing!).

## Smallest distinct next questions

1. **For `permutation-constructor-golf`:** Can `top_3gram_edge` (the `4 B/anchor` direct return map on a single contiguous 3-gram BWT interval `A = I(w) U {orig_ptr}`, which now has a verified `0.34–0.39x` prebuilt consumer witness matching `F1b`) be constructed online directly from `L`-runs / `Open`-style chunked `OutQ` without chasing a full row graph — and how does its paid constructor cost compare against `F1b` and shipped `Open`?
2. **For `permutation-product-discovery`:** Diagnose the `+48–71%` 4-lane regression on `top_3gram_edge_4lane` / `top_2gram_edge_4lane` (measuring `long%` and testing whether 32-byte inline / copy-loop emission unlocks `F4a`-grade 4-lane scaling below `30 ms` warm / `44 ms` cold).
3. **For `permutation-atlas-valuation`:** Audit and import `top_3gram_edge_1lane`, `top_3gram_edge_4lane`, `top_2gram_edge_1lane`, and `top_3gram_band_1lane` as verified prebuilt witnesses, and record `fbucket_top1_band_1lane` as a scoped high-visit band obstruction.
