# Write Output Once (`decoder-composition--write-output-once`)

- **Verdict:** **KILLED (DECISIVE STOP)** against the frozen kill rule in [`PROTOCOL.md`](PROTOCOL.md).
- **i9 run:** **Not registered** (failed the frozen VM kill rule on both `default` and `JCC-32B` builds, non-Wikidata guards, and fragmented-memory stability).
- **Base pin:** `origin/master` @ `21a7b15bc0856cf9a6d7481130f632b470e3d833` (zero edits to `src/` or `Cargo.*`).
- **Frozen protocol:** [`PROTOCOL.md`](PROTOCOL.md) (committed at `fbf270c01` before any timing run).
- **Originating rank:** Moonshots Rank 1 (`docs/journal/2026-12-17-moonshots/README.md`: Neon 7 & 8, Carbon 1, Claude 11).
- **Host:** 4-vCPU Intel Xeon VM (`AVX2`, `BMI2`, `PCLMULQDQ`), 15 GiB RAM, Linux with `transparent_hugepage/enabled = [madvise]`, `transparent_hugepage/defrag = [madvise]`, `nr_hugepages = 0`.

---

## Executive Summary

We tested whether combining **2 MiB transparent huge pages prepared ahead** (`MADV_HUGEPAGE` + `MADV_POPULATE_WRITE`, synchronously in `HN` and asynchronously on dedicated/idle hardware threads in `HNA`), **zero-tile cache-bypassing non-temporal streaming stores** (`_mm256_stream_si256`), and **in-register 4×128-bit `PCLMULQDQ` CRC-32 folding** (`NtCrcWriter`) in the direct whole-output route (`attempt_budget` + `Program::emit` + `Buffer::finish`) cuts **inside-API** wall and CPU time on fresh memory across Wikidata ×4 and non-Wikidata corpora (`records_x16`, `random_x16`) in both `default` and `JCC-32B` builds.

**Key findings:**

1. **Inside-API wall time regressed across every primary cell:**
   - Quiet-host Wikidata ×4 (`W = 4`, `838.8 MB` decoded):
     - `default`: `Q` `708.99 ms`, `H` `837.22 ms` (`1.1809×`), `N` `772.58 ms` (`1.0925×`), `HN` `2525.79 ms` (`3.5718×`), `HNA` `807.64 ms` (`1.1421×`, `0/5` wins).
     - `JCC-32B`: `Q` `887.03 ms`, `H` `1259.85 ms` (`1.4411×`), `N` `972.13 ms` (`1.1303×`), `HN` `3046.86 ms` (`3.2845×`), `HNA` `990.53 ms` (`1.1725×`, `0/5` wins).
   - Idle-hardware-thread regime (`W = 2` decode workers + `2` dedicated async prep threads on 4-vCPU VM, quiet host, `JCC-32B`):
     - `Q` `1352.43 ms` vs `HN` `1727.05 ms` (`1.2020×`, `1/5` wins) and `HNA` `1305.43 ms` (paired ratio `1.0224× [0.8977, 2.0433]`, `2/5` wins) — still fails the `<= 0.94×` (CI upper `< 0.98`) kill rule.
2. **Inside-API vs `munmap`/release (`drop_ms`) separation exposes where the microbenchmark gain lived:**
   - Huge pages (`H`, `HN`, `HNA`) consistently cut **outside-API** `drop(out)` (`munmap`) time by **96%** (`65.9–74.5 ms -> 2.5–2.8 ms`, ~25× faster) and cut minor page faults by **97%** (`211K -> 4K–7K`).
   - On `HNA`, inside-API `sys_s` also fell by ~48% (`0.466–0.526 s -> 0.247–0.289 s`), trimming median inside-API total CPU to `0.937×–0.968×` on quiet unfragmented runs.
   - However, **userspace compute (`user_s`) did NOT beat `JCC-32B` `Q::spell`**: on 4 KiB pages, zero-tile `NtCrcWriter` (`N`) added `+137..+245 ms` user CPU (`1.075×–1.079×` total CPU, `1.09×–1.13×` API wall), and on 2 MiB pages `HNA` user CPU (`2.230 s` vs `2.226 s` at `W = 4`; `2.136 s` vs `2.169 s` at `W = 2`) was essentially flat.
3. **Catastrophic fragmented-memory compaction stalls under Linux default `defrag = [madvise]`:**
   - Under explicit 4 GiB checkerboard fragmentation (`--frag-mb 4096`, `JCC-32B`, `W = 4`), `Q` stayed completely immune at **`712.13 ms`**, while `H` stalled to **`1648.66 ms` (`2.47×`)**, `HN` stalled to **`2563.24 ms` (`3.17×`, worst round `8.65×`)**, and `HNA` stalled to **`3430.92 ms` (`4.15×`, worst round `9.60×` = 6.8 s)**.
   - Even *without* our artificial fragmenter, during normal multi-process VM load (`buddyinfo` order-9 `48..234`), `H`, `HN`, and `HNA` suffered intermittent **3–6.7 second** kernel compaction stalls (`sys_s = 3.8–6.5 s`).
4. **Non-Wikidata corpora (`records_x16` 307.2 MB, `random_x16` 256.0 MB) regressed heavily:**
   - `records_x16` (`JCC-32B`, `W = 4`): `Q` `1791.75 ms`, `N` `1934.45 ms` (`1.0808×`), `HN` `4108.74 ms` (`1.9463×`), `HNA` `2175.31 ms` (`1.1691×`).
   - `random_x16` (`JCC-32B`, `W = 4`): `Q` `1873.56 ms`, `N` `1918.48 ms` (`1.0321×`), `HN` `3107.25 ms` (`1.6550×`), `HNA` `2812.72 ms` (`1.5142×`).
5. **Peak RSS (`VmHWM`) inflation:** Pre-populating `shape.capacity` touched the speculative unused tail, inflating peak RSS by **`+116 MiB`** on Wikidata ×4 (`870.8 -> 986.8 MiB`), `+57 MiB` on `records_x16`, and `+41 MiB` on `random_x16`.

---

## 1. Verification & Safety

- All 10 staged binaries (`Q`, `H`, `N`, `HN`, `HNA` × `default` & `JCC-32B`) were verified to have **10 distinct SHA-256 hashes**.
- `cargo test --release --lib -- --skip room_walk_crafted_permutations` on `HNA`: **295 passed, 0 failed**.
- `woo_bench verify` on all 10 binaries: **100% byte-exact** vs `mibz2::decode` at `W in {1, 2, 4}`, direct whole-output route confirmed (`workers_used > 0`), and **100% malformed-input error parity** (empty, header-only, truncations, mid-stream bit-flips) on `wikidata.bz2`, `records.bz2`, and `random.bz2`.
- All `unsafe` code in staged copies (`src/nt_crc.rs` and `src/demand_zero.rs::hugepage`) carries explicit B5 invariants while keeping `src/placed/` and `src/open/out_tail_tour/program.rs` under `#![forbid(unsafe_code)]`. No production `src/` files were modified.

---

## 2. All VM Measurements

### 2a. Quiet-host Wikidata ×4 (`838,800,784 B` decoded, unfragmented, `n = 5` interleaved rounds)

#### `default` build, `W = 4` (`raw/wikidata-x4-default-w4-quiet.jsonl`)

| Arm | API ms | API ratio [95% CI] | Wins | Drop ms | Total ms | CPU s | CPU ratio [95% CI] | User s | Sys s | MinFlt | HWM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `Q` | 708.99 | 1.0000 (control) | — | 65.92 | 777.16 | 2.8052 | 1.0000 (control) | 2.3077 | 0.5048 | 210,427 | 868.5 |
| `H` | 837.22 | 1.1809 [0.9097, 1.2869] | 2/5 | 2.52 | 839.75 | 3.2818 | 1.1699 [0.8957, 1.2758] | 2.2798 | 0.9751 | 7,113 | 871.1 |
| `N` | 772.58 | 1.0925 [1.0636, 1.1433] | 0/5 | 67.81 | 853.45 | 3.0168 | 1.0790 [1.0494, 1.1305] | 2.5523 | 0.5472 | 210,864 | 870.2 |
| `HN` | 2525.79 | 3.5718 [1.4462, 4.9196] | 0/5 | 2.53 | 2528.25 | 4.2838 | 1.5186 [0.9680, 1.8599] | 2.3026 | 1.9276 | 6,974 | 986.1 |
| `HNA` | 807.64 | 1.1421 [1.0900, 3.3174] | 0/5 | 2.62 | 810.26 | 2.6326 | 0.9416 [0.8989, 1.5202] | 2.3055 | 0.2608 | 7,145 | 986.6 |

#### `JCC-32B` build, `W = 4` (`raw/wikidata-x4-jcc-w4-quiet.jsonl`)

| Arm | API ms | API ratio [95% CI] | Wins | Drop ms | Total ms | CPU s | CPU ratio [95% CI] | User s | Sys s | MinFlt | HWM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `Q` | 887.03 | 1.0000 (control) | — | 69.38 | 956.41 | 2.6707 | 1.0000 (control) | 2.2264 | 0.4659 | 211,045 | 870.8 |
| `H` | 1259.85 | 1.4411 [0.8968, 1.4806] | 1/5 | 2.53 | 1262.39 | 3.8186 | 1.4184 [0.8619, 1.4957] | 2.0599 | 1.8336 | 7,552 | 873.0 |
| `N` | 972.13 | 1.1303 [1.0257, 1.1846] | 0/5 | 69.12 | 1067.62 | 2.8789 | 1.0748 [1.0652, 1.1698] | 2.3635 | 0.5493 | 210,980 | 870.6 |
| `HN` | 3046.86 | 3.2845 [1.0560, 6.2576] | 0/5 | 2.56 | 3049.40 | 4.4301 | 1.6588 [0.8688, 2.6180] | 2.1303 | 2.3529 | 7,131 | 986.6 |
| `HNA` | 990.53 | 1.1725 [1.0608, 4.0206] | 0/5 | 2.62 | 993.16 | 2.5027 | 0.9371 [0.9175, 2.0066] | 2.2303 | 0.2465 | 7,188 | 986.8 |

#### `JCC-32B` build, `W = 2` decode workers + `2` idle hardware prep threads (`raw/wikidata-x4-jcc-w2-idle2-quiet.jsonl`)

| Arm | API ms | API ratio [95% CI] | Wins | Drop ms | Total ms | CPU s | CPU ratio [95% CI] | User s | Sys s | MinFlt | HWM MiB |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `Q` | 1352.43 | 1.0000 (control) | — | 74.50 | 1422.81 | 2.6624 | 1.0000 (control) | 2.1685 | 0.5259 | 207,850 | 858.3 |
| `HN` | 1727.05 | 1.2020 [0.9755, 3.1225] | 1/5 | 2.66 | 1729.68 | 2.7827 | 1.0026 [0.8906, 1.9535] | 2.0594 | 0.6574 | 3,827 | 973.8 |
| `HNA` | 1305.43 | 1.0224 [0.8977, 2.0433] | 2/5 | 2.75 | 1308.19 | 2.4380 | 0.9676 [0.8830, 1.6966] | 2.1356 | 0.2885 | 4,059 | 974.8 |

### 2b. Loaded-host Wikidata ×4 (`n = 7` for `W = 4`, `n = 5` for `W = 2 + 2 idle prep`)

- `default` `W = 4` (`raw/wikidata-x4-default-w4.jsonl`): `Q` `1755.99 ms` (drop `58.38 ms`, CPU `3.8921 s`); `H` `3026.01 ms` (`1.7098×`, `0/7`); `N` `1613.53 ms` (`0.8407× [0.8233, 1.2955]`, `4/7`); `HN` `1558.54 ms` (`0.9516× [0.8130, 0.9877]`, `6/7`, drop `2.65 ms`, CPU `2.8619 s`); `HNA` `1741.25 ms` (`1.0146× [0.8455, 1.9166]`, `3/7`, drop `2.87 ms`, CPU `2.6768 s`).
- `JCC-32B` `W = 4` (`raw/wikidata-x4-jcc-w4.jsonl`): `Q` `1324.15 ms` (drop `61.42 ms`, CPU `2.8849 s`); `H` `3277.52 ms` (`2.4094×`, `0/7`); `N` `1288.53 ms` (`0.9970×`, `4/7`); `HN` `1845.05 ms` (`1.3934×`, `2/7`, worst round `6681.7 ms`); `HNA` `1180.37 ms` (`1.0043× [0.8512, 1.1350]`, `3/7`, worst round `6207.5 ms`).
- `default` `W = 2 + 2 idle` (`raw/wikidata-x4-default-w2-idle2.jsonl`): `Q` `1781.06 ms` vs `HN` `4234.34 ms` (`2.4380×`, `1/5`), `HNA` `1940.34 ms` (`0.9349× [0.8093, 2.1188]`, `4/5`).
- `JCC-32B` `W = 2 + 2 idle` (`raw/wikidata-x4-jcc-w2-idle2.jsonl`): `Q` `1407.46 ms` vs `HN` `5277.33 ms` (`3.7495×`, `2/5`), `HNA` `2216.88 ms` (`1.6992× [0.8465, 2.0063]`, `2/5`).

### 2c. Fragmented-memory behaviour (`--frag-mb 4096`, `JCC-32B`, `W = 4`, `n = 3`, `raw/wikidata-x4-jcc-w4-frag4g.jsonl`)

| Arm | API ms | API ratio [95% CI] | Wins | Drop ms | Total ms | CPU s | User s | Sys s | MinFlt |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `Q` | 712.13 | 1.0000 (control) | — | 71.19 | 783.32 | 2.7530 | 2.1089 | 0.5402 | 210,884 |
| `H` | 1648.66 | 2.4698 [0.8847, 2.5012] | 1/3 | 2.63 | 1651.11 | 6.4014 | 2.0746 | 4.3400 | 7,296 |
| `HN` | 2563.24 | 3.1690 [2.7343, 8.6520] | 0/3 | 2.95 | 2568.84 | 3.9458 | 2.1501 | 1.9252 | 7,074 |
| `HNA` | 3430.92 | 4.1529 [3.6599, 9.5957] | 0/3 | 2.81 | 3433.53 | 5.0071 | 2.1517 | 2.8031 | 7,276 |

### 2d. Non-Wikidata corpora (`W = 4`, `n = 5` interleaved rounds)

- **`records_x16` (`307.2 MB` decoded) `default`** (`raw/records-x16-default-w4.jsonl`): `Q` `3272.90 ms` (drop `25.62 ms`, CPU `7.2104 s`); `N` `3191.77 ms` (`0.9168× [0.8775, 1.3742]`, CPU `1.0074×`); `HN` `4866.35 ms` (`1.3623×`, drop `0.94 ms`, CPU `1.2800×`); `HNA` `3298.25 ms` (`1.0077× [0.8047, 1.9813]`, drop `0.92 ms`, CPU `0.9867×`).
- **`records_x16` (`307.2 MB` decoded) `JCC-32B`** (`raw/records-x16-jcc-w4.jsonl`): `Q` `1791.75 ms` (drop `21.67 ms`, CPU `6.8533 s`); `N` `1934.45 ms` (`1.0808× [1.0075, 1.2624]`, `0/5`, CPU `1.0120×`); `HN` `4108.74 ms` (`1.9463×`, drop `0.92 ms`, CPU `1.3157×`); `HNA` `2175.31 ms` (`1.1691× [0.9727, 1.2565]`, `1/5`, drop `0.94 ms`, CPU `1.0133×`).
- **`random_x16` (`256.0 MB` decoded) `JCC-32B`** (`raw/random-x16-jcc-w4.jsonl`): `Q` `1873.56 ms` (drop `21.14 ms`, CPU `5.7583 s`); `N` `1918.48 ms` (`1.0321×`, CPU `1.0320×`); `HN` `3107.25 ms` (`1.6550×`, drop `0.75 ms`, CPU `1.2046×`); `HNA` `2812.72 ms` (`1.5142×`, drop `0.75 ms`, CPU `1.1617×`).

---

## 3. What Could Still Be Wrong

1. **VM vs bare-metal i9 DRAM/L2/compaction behaviour:** The 4-vCPU VM shares host memory and runs with `defrag = [madvise]` and `nr_hugepages = 0`. A bare-metal 128 GiB i9 with freshly booted, unfragmented RAM (or pre-reserved `MAP_HUGETLB` 2 MiB / 1 GiB pages, or `defrag = defer`) would not suffer the 3–6.8 s direct compaction stalls seen here, and has 10 real SMT siblings rather than 4 shared vCPUs.
2. **Allocator-only / `MADV_FREE` reuse (Rank 3) is NOT killed by this result:** When output memory is reused across decodes (eliminating kernel zeroing and compaction entirely), NT stores + in-register CRC on warm 2 MiB pages would avoid both the compaction penalty and the `+116 MiB` speculative-tail RSS inflation.
3. **`NtCrcWriter` short-word overhead:** On Wikidata, 81.56% of codes are 1-byte literals. Pushing short runs through a 64-byte stack line buffer added `+137..+245 ms` user CPU on 4 KiB pages (`N` vs `Q`). A future attempt targeting *warm* (reused) 2 MiB pages would still need to prove that NT stores + in-register CRC beat `JCC-32B` `Q::spell` in userspace compute.

## 4. i9 Run Assessment

**No i9 run is warranted or registered** for this fresh-contract `MADV_HUGEPAGE` + `MADV_POPULATE_WRITE` + `NtCrcWriter` mechanism. Any future i9 experiment on huge pages must first solve the Linux default `defrag = [madvise]` compaction landmine (e.g. non-blocking huge-page allocation or `MAP_HUGETLB` / reused `MADV_FREE` slabs) and demonstrate a clean `JCC-32B` inside-API win without regressing non-Wikidata corpora.
