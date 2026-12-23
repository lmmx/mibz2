# First-call output-memory cost in `decode_parallel`

22 December 2026. Research only (`explore--first-call-output-memory`): zero edits to `src/`,
`Cargo.toml`, `Cargo.lock`, `Justfile`, `.just/`, `bench/workstation-queue.txt`, or
`research/whole-output-provisioning/`. No workstation queue changes, no release work, and no
duplication of PR `#3871`'s `bench-direct-prefault-r2-i9` recipe, review, or admission.

**Environment note.** All new timings below were measured on a 4-vCPU Intel Xeon KVM VM
(`Skylake-SP`, family 6 model 85, Linux `6.18.65`, 2 MiB L2/core, 38.5 MiB L3,
`thp=[madvise]`, `defrag=[madvise]`). **VM results are not i9-10900K results.**

| Pin | |
|---|---|
| Staged decoder source | `4d84d9448edd36b86dda62a448cad677af9017c6` (`master` after `#3875`) |
| Frozen predictions commit | `3362137326439e0739d496b547d869f0e950ada6` (committed before any `K1`/`K2` timing) |
| Wikidata ×4 | SHA-256 `0b820d14…9ce08e`, 838,800,784 B out (matches `#3871`) |
| Wikidata distinct (1,200 blocks) | SHA-256 `7a5e6d1c…27ba2`, 853,199,974 B out (matches `#3871`) |
| Breadth guards | `text-x8`, `text`, `random`, `records`, `runs`, `pattern` (`inputs.sha256`) |

Artifacts: `research/explorations/first-call-output-memory/`.

---

## 1. What `#3872`'s `16.14 GB/s` / `52 ms` estimate actually measures

PR `#3872` takes `16.14 GB/s` from `research/composition-probes/i9-bandwidth-budget` (`bw.c`,
10T, i9-10900K) and computes `838.8 MB / 16.14 GB/s ≈ 52 ms`, then adds `≈ 8.4 ms` for
first-touch faults sequentially (`≈ 60.4 ms` of the `83.88 ms` 10 GB/s target).

Inspecting `bw.c` (`alloc_region`, lines 141–146) shows that `16.14 GB/s` measures a
**prefaulted, cold-DRAM write-allocate (RFO) + dirty writeback ceiling**:

- `bw.c` allocates 64 MiB per thread (3× the i9's 20 MiB L3) and runs `memset(p, 0x5A, n)`
  *before* starting the timer. Every store misses L2 and L3, fetches a 64-byte line from DRAM
  for ownership, overwrites it, and writes it back dirty on eviction (~2× DRAM bytes per logical
  byte).
- It takes **zero page faults** and performs **zero kernel `clear_page_erms`** during timing.
- It is **not** additive with fresh-page zero-fill or decoding work: on fresh anonymous memory,
  Linux's `clear_page_erms` places each zeroed 4 KiB page directly into cache, so the immediately
  following spelling stores hit L1/L2 instead of issuing DRAM RFOs.

On the **i9-10900K** (`stage-counters-i9`, `research/cost-map/results/i9-prices.json`):

- `10t_direct` `spelling + rle1 + crc` = `2,174 + 71 + 254 = 2,499 M` cycles (~511 core-ms at
  4.88 GHz), vs `10t_stream` fused `spell_settle` = `1,139 M` cycles (~232 core-ms).
- The entire fresh-output + un-fused cycle excess is `1,360 M` cycles (~279 core-ms ≈ **28 ms
  wall at 10T**, or ~32 ms including `other_overhead`'s `+199 M` cycles) — **not** `52 + 8.4 =
  60.4 ms`.

So `#3872`'s `52 ms` is **neither** the true first-call fresh-output wall cost **nor** an
irreducible bandwidth ceiling: it conflates cold-DRAM RFO with fresh-page provisioning and adds
it sequentially to fault costs instead of accounting for cache reuse after `clear_page_erms` and
overlap with decoding.

---

## 2. Tracing `decode_parallel` and separating the costs (VM, matched runs)

### 2a. Public path trace (`src/lib.rs:1261`, `src/placed/contiguous/budget.rs`)

- **Direct route (`≥8` shared physical cores, AVX2+CLMUL, no CPU quota; forced `workers=4` here):**
  1. `candidates()` scans 48-bit block magics in parallel.
  2. `budget()` computes a conservative upper bound `shape.capacity` (1.147× on Wikidata ×4,
     1.165× on distinct-1200, 1.057× on `text-x8`).
  3. `demand_zero::try_zeroed(shape.capacity)` allocates a single anonymous `mmap` (zero
     `madvise` calls, verified by `strace`).
  4. Workers run `Work::Plan` (Huffman, MTF/RLE2, pass 1, induction, wiring, chase,
     `interval_rle::edited_length` / `Program::capture`) and `Work::Finish` (spelling straight
     into the carved `dst` slice, plus 32 KiB tiled CRC-32).
  5. `valid()` checks the block chain and combined CRC.
  6. `dst.truncate(len); dst.shrink_to_fit()` shrinks in place via a single `mremap`.
- **Fallback route (`<8` cores, quota, or direct refusal such as `runs`/`pattern`):**
  `decode_parallel_shaped` (`src/whole.rs`), which copies completed blocks through `Arc<Vec<u8>>`
  and 2–4 copier threads. On Wikidata ×4 (`default`, `n=3`), fallback ran **894.94 ms** vs direct
  **668.03 ms** (separate API/path, shown for path trace only).

### 2b. Route & handoff census (`results/census.md`) and `strace` audit (`results/strace_audit.md`)

- `wikidata-x4`: **100.00% `Program`** (932 blocks, 838.77 MB; **0 `SettledCopy`**; 784 tiny
  `LiteralCopy` 30.6 KB; 8 tiny `RlePlan` 4.9 KB). Cross-worker handoffs: **42.9% (740/1,724)**.
  `shape_capacity = 962,315,200 B` (1.147×).
- `wikidata-distinct-1200`: **97.78% `Program`** (927 blocks, 834.29 MB) / **2.215% `RlePlan`**
  (24 blocks, 18.90 MB) / **0 `SettledCopy`**. Cross-worker handoffs: **28.6% (343/1,200)**.
  `shape_capacity = 994,320,584 B` (1.165×).
- `text-x8` / `text`: **100.00% `RlePlan`** (`cap/out = 1.057`). `random`: 55% `LiteralCopy` /
  45% `RlePlan`. `records`: 25% `LiteralCopy` / 75% `RlePlan`. `runs` and `pattern`: direct
  refused (expected), fallback exact.
- `strace`: All 5 traced corpora allocate `dst` via `mmap` and shrink via a single in-place
  `mremap(..., MREMAP_MAYMOVE)` with **`mremap_errs = 0`** and **0 `madvise` calls on `dst`**.
  Per-worker `Scratch` vectors emit dozens of `mremap` growth calls (196 KiB → 7.2 MiB) during
  `Plan`.

### 2c. Standalone memory physics & overlap (`results/mem_model.md`, 838.8 MB, 204,786 pages, VM)

Fresh subprocess per `(arm, threads, round)`, `n=7` rotated rounds at `T=4` (`n=5` at `T=1`):

| First-call arm (`T=4`) | call_ms med | GB/s | vs `fresh_write` [95% CI] | user_ms | sys_ms | minflt | drop_ms |
|---|---:|---:|---|---:|---:|---:|---:|
| `prefault_write` (`bw.c` analog) | 61.92 | 13.55 | 0.252 [0.189, 0.336] | 150.5 | 2.3 | 43 | 53.51 |
| `prefault_ntwrite` | 38.72 | 21.66 | 0.201 [0.155, 0.261] | 108.1 | 1.1 | 43 | 54.42 |
| `fresh_touch_1b` (1 B/page) | 209.18 | 4.01 | 1.255 [0.711, 2.216] | 145.4 | 542.6 | 204,831 | 53.03 |
| `fresh_write` | 213.81 | 3.92 | 1.000 | 154.1 | 578.9 | 204,830 | 52.99 |
| `fresh_write_crc32k` / `crc8k` | 192.38 / 192.84 | 4.36 / 4.35 | 0.974 / 1.162 | 190.8 / 167.5 | 521.6 / 570.1 | 204,831 | 52.01 / 53.01 |
| `fresh_ntwrite` | 277.76 | 3.02 | 1.392 [1.220, 1.588] | 275.0 | 705.7 | 204,832 | 52.62 |
| `fresh_mpw_only_880k` | 118.67 | 7.07 | 0.569 [0.491, 0.660] | 0.0 | 407.8 | 204,830 | 53.44 |
| **`fresh_mpw_write_128k`** | **119.42** | **7.02** | **0.600 [0.538, 0.669]** | 51.0 | 408.4 | 204,833 | 51.91 |
| `fresh_mpw_write_64k` | 127.58 | 6.58 | 0.686 [0.549, 0.858] | 54.6 | 402.2 | 204,830 | 54.08 |
| `fresh_mpw_write_880k` | 131.61 | 6.37 | 0.732 [0.533, 1.006] | 75.0 | 407.6 | 204,831 | 54.19 |
| `fresh_mpw_write_4m` (L2 spill) | 156.44 | 5.36 | 0.780 [0.614, 0.989] | 100.4 | 433.2 | 204,831 | 51.28 |
| `fresh_mpw_ntwrite_880k` | 178.76 | 4.69 | 0.878 [0.756, 1.021] | 179.9 | 426.3 | 204,832 | 52.30 |
| `fresh_all_mpw_then_write` | 154.95 | 5.41 | 0.762 [0.692, 0.838] | 132.1 | 423.7 | 204,832 | 51.15 |
| `fresh_all_mpw_then_ntwrite` | 135.62 | 6.18 | 0.730 [0.602, 0.885] | 101.5 | 406.7 | 204,833 | 54.32 |
| `ptl_adjacent` vs `ptl_strided` | 201.64 vs 176.03 | 4.16 vs 4.76 | 0.956 vs 0.895 | 145.2 / 151.3 | 665.2 vs 546.9 | 204,832 | 53.76 / 53.27 |

- **Reusable-buffer pass 2 (strictly separate, `T=4`):** `reuse_pass2_write` = **38.99 ms**
  (21.51 GB/s), `reuse_pass2_ntwrite` = **27.01 ms** (31.06 GB/s).
- **Overlap (`T=4`, 932 synthetic blocks):** `compute_only` = **150.08 ms**, `fresh_write_only` =
  **186.47 ms**, `interleaved` = **375.60 ms** (**+39.06 ms / 111.6% of sequential sum 336.54
  ms**). Fresh-page zeroing interferes with cache-resident compute rather than hiding behind it.
- **L2 spill cliff & single-pass zero-fill:** `fresh_mpw_write_128k` (119.42 ms) adds only
  **+0.75 ms** over `fresh_mpw_only_880k` (118.67 ms), beats `880 KiB` (131.61 ms), and beats
  `4 MiB` (156.44 ms, past the VM's 2 MiB L2). Upfront `fresh_all_mpw_then_write` pays an extra
  **35.56 ms** to re-fetch evicted zeroed pages.
- **VM fault anomaly:** `fresh_touch_1b` records `user=145.4, sys=542.6 ms` whereas
  `fresh_mpw_only_880k` records `user=0.0, sys=407.8 ms`, showing per-fault trap overhead dominates
  unbatched fresh-page writes on this VM.

### 2d. Matched `decode_parallel` decomposition (`results/decomp.md`, VM `workers=4`)

First-call arms (`default` / `jcc32`, `n=7` on Wikidata, `n=5` on guards):

| Corpus | `D0_fresh` ms | `D1_prefault_cold` ms (ratio) | `D2_scratch_sink` ms (ratio) | `prog_spell` fresh→prefault (`default`, summed) | `prog_crc` (`default`, summed) |
|---|---:|---:|---:|---:|---:|
| `wikidata-x4` | 668.03 / 670.78 | 536.14 / 510.94 (0.818 / 0.775) | 513.97 / 486.70 (0.773 / 0.727) | 1010.85 → 318.80 (+692.1 ms) | 71.78 → 70.69 |
| `wikidata-distinct-1200` | 992.27 / 917.67 | 806.89 / 786.30 (0.830 / 0.839) | 830.06 / 753.76 (0.811 / 0.818) | 1150.60 → 508.16 (+642.4 ms) | 73.02 → 69.45 |
| `text-x8` (100% `RlePlan`) | 146.33 / 135.75 | 135.03 / 122.67 (0.869 / 0.906) | 141.45 / 128.48 (0.921 / 0.963) | `rle_plan` 89.81 → 42.02 | — |

- `D0 - D1` (page-fault + zero-fill): **131.9 / 159.8 ms** on `wikidata-x4`.
- `D1 - D2` (cold DRAM RFO + dirty writeback): **22.2 / 24.2 ms** on `wikidata-x4` (64% less than
  standalone `prefault_write`'s 61.92 ms — overlapped/absorbed by `Plan`).
- `try_zeroed_ms = 0.01 ms`, `candidates_ms = 3.34 ms`, `valid_ms = 0.32 ms`, `shrink_ms = 0.01 ms`
  on fresh (`4.69 ms` on prefaulted, because fresh tail pages past `out_len` are never faulted).
- **Eager zeroing landmine (`D4_reuse_p0`):** calling `Vec::resize(shape.capacity, 0)` instead of
  `try_zeroed` took **1520.56 / 2678.76 ms** (2.90× / 3.36× slower, `sys 804–1980 ms`).
- **Reusable-buffer pass 1 (strictly separate):** `D4_reuse_p1` = **496.50 / 510.32 ms**
  (`0.758 / 0.777` vs `D0_fresh`) on `wikidata-x4`, **829.60 / 745.91 ms** (`0.814 / 0.803`) on
  `wikidata-distinct-1200`.

---

## 3. Research kernels and frozen-prediction results

Full single-call pricing of all 6 mechanisms (and prior STOPs not repeated: `MADV_HUGEPAGE` /
`MAP_HUGETLB` `#3655`/`#3709`, helper-thread prefaulting `#3247`/`#3709`, upfront full-capacity
`MADV_POPULATE_WRITE`, `mremap` slab stitching, eager `Vec::resize(0)`) is in `PRICING.md`.

Predictions and kill rules were frozen and committed at `3362137326439e0739d496b547d869f0e950ada6`
**before** compiling or running any kernel timing. Both staged release binaries have distinct
SHA-256 hashes (`default` `59300c32…`, `jcc32` `0f4068df…`).

### 3a. Selected kernels

1. **`K1_chunked_mpw_128k`:** page-aligned 128 KiB `madvise(MADV_POPULATE_WRITE)` issued just
   ahead of writes inside `Program::emit` and `Buffer::finish` (`RlePlan`/`LiteralCopy`/
   `SettledCopy`), gated on `shape.capacity >= 16 MiB`. Designed specifically for **L2-resident
   provisioning** (i9 L2 is 256 KiB; `#3871`'s ~880 KiB whole-block request exceeds it by 3.5×).
2. **`K2_tile_nt_stream`:** keep `spell_program_page` unmodified writing into a recycled 64 KiB
   per-worker hot tile → `crc::update_with` on the hot tile → 32 B-aligned AVX2
   `_mm256_stream_si256` into `dst` (ordinary copy for unaligned `<32 B` edges) + one
   `_mm_sfence()` per block before worker return. Distinct from `#3655` (no `NtCrcWriter`
   literal-loop overhead, no `MADV_HUGEPAGE`).

### 3b. First-call results (`results/kernels.md`, `workers=4`, fresh subprocess per arm/round)

| Corpus | Build | `K0_stock` ms | `K1_chunked_mpw_128k` [95% CI] | `K2_tile_nt_stream` [95% CI] | `K1` RSS / `mpw_calls` |
|---|---|---:|---|---|---|
| `wikidata-x4` | `default` | 638.73 | **0.9337 [0.8918, 0.9775]** (6/7) | 1.1020 [1.0825, 1.1218] | +0.04% / 6,524 |
| `wikidata-x4` | `jcc32` | 658.47 | **0.9479 [0.9121, 0.9850]** (7/7) | 1.1523 [1.0964, 1.2111] | +0.07% / 6,524 |
| `wikidata-distinct-1200` | `default` | 962.54 | **0.9387 [0.9024, 0.9765]** (6/7) | 1.0533 [1.0135, 1.0947] | −0.02% / 6,627 |
| `wikidata-distinct-1200` | `jcc32` | 966.96 | **0.8931 [0.8141, 0.9799]** (7/7) | 1.0246 [0.9705, 1.0816] | −0.12% / 6,627 |
| `text-x8` | `default` / `jcc32` | 136.75 / 173.44 | 0.9556 / 0.8745 (both cover 1.0) | 0.9433 / 0.9842 | 0% / 520 |
| `text` | `default` / `jcc32` | 31.20 / 43.01 | 0.9263 / 0.9358 | 0.9291 / 0.9486 | 0 / 0 (`<16 MiB`) |
| `random` | `default` / `jcc32` | 29.11 / 32.64 | 1.0150 / 0.9685 | 0.9357 / 0.9875 | 0 / 0 |
| `records` | `default` / `jcc32` | 28.72 / 32.19 | 1.0105 / 0.9758 | 0.9974 / 1.1005 [1.003, 1.207] | 0 / 0 |

Independent replication from pass 0 of the separate reuse suite (fresh `try_zeroed` output):
`K1/K0` = **0.9184** (`6/7`) / **0.9243** (`6/7`) on `wikidata-x4` (`default`/`jcc32`) and
**0.9093** (`7/7`) / **0.9120** (`7/7`) on `wikidata-distinct-1200` — **52/56 paired wins total**
for `K1` across all 8 first-call Wikidata cells!

Exact unrounded CI upper bound for `K1` on `wikidata-x4` `jcc32`: **`0.984967`** (`< 0.985` TRUE).

### 3c. Reusable-buffer results (pass 1 = second call, **strictly separate**)

| Corpus | Build | `K0_reuse` p1 ms | `K1_reuse` p1 [95% CI] | `K2_reuse` p1 [95% CI] |
|---|---|---:|---|---|
| `wikidata-x4` | `default` | 487.01 | 1.0313 [0.9942, 1.0698] (`sys` +32 ms) | 1.0404 [0.9948, 1.0881] (`user` +65 ms) |
| `wikidata-x4` | `jcc32` | 509.74 | 0.9842 [0.9027, 1.0730] (`sys` +50 ms) | 1.0269 [0.9654, 1.0924] (`user` +76 ms) |
| `wikidata-distinct-1200` | `default` | 786.35 | **1.0458 [1.0054, 1.0878]** (`sys` +41 ms) | 1.0930 [0.9898, 1.2070] |
| `wikidata-distinct-1200` | `jcc32` | 795.80 | 0.9983 [0.9250, 1.0773] (`sys` +25 ms) | 0.9982 [0.9346, 1.0663] |
| `text-x8` | `default` / `jcc32` | 121.08 / 123.42 | 1.1179 / 1.0478 | 1.0216 / 1.0928 |

**Important reusable-buffer caveat:** Unconditional `MADV_POPULATE_WRITE` on an *already-populated*
buffer adds **+25..+50 ms of system time** (`1.0458` on `distinct` `default`). Any future
caller-owned buffer reuse API (`decode_parallel_into`) must **skip** `MADV_POPULATE_WRITE` on
reused memory (or track fresh vs populated state).

### 3d. Frozen verdicts

- **`K1_chunked_mpw_128k` (first-call): KEEP** (VM screen cleared all 5 rules in both builds;
  eligible for next decisive i9 test after `#3871`).
- **`K2_tile_nt_stream` (first-call): STOP** (`1.1020` / `1.1523` on `wikidata-x4`, confirming
  prediction `[1.03, 1.18]`). Scoped `dead-ends.tsv` row added.
- **`K2_tile_nt_stream` (reusable-buffer pass 1, VM): STOP** (`1.0404` / `1.0269` on
  `wikidata-x4`: the 64 KiB hot-tile copy added `+65..+76 ms user`, exceeding the VM's 12 ms
  `prefault_write` vs `prefault_ntwrite` gap). Scoped `dead-ends.tsv` row note included; does not
  close a *direct* zero-extra-copy NT emitter or bare-metal i9 10T (where the RFO vs NT gap is
  ~30 ms).

---

## 4. Verification, safety, and B5 status

All checks recorded in `research/explorations/first-call-output-memory/results/checks.txt`:

- **Exact output & CRC:** 16/16 `verify` PASS across all 8 corpora × both builds (`default`,
  `jcc32`), both fresh and reuse passes 0 & 1 (`runs` and `pattern` refuse direct identically and
  match `decode_parallel_fallback`).
- **Simulated `madvise` refusal (`K1`):** 3/3 PASS (`wikidata-x4` 6,524/6,524, `distinct-1200`
  6,627/6,627, `text-x8` 520/520 refused → `mpw_bytes = 0`, 100% byte-exact).
- **Malformed-input parity:** 1,000/1,000 seeded mutants (`wikidata.bz2`, `text.bz2`,
  `random.bz2`) match `mibz2::decode` on exact `ErrorKind`, `block`, and `bit` across `K0`, `K1`,
  `K2` (`k1_mpw_calls = 67,437`).
- **`RLIMIT_AS` & `strace`:** identical exit codes across `K0`/`K1`/`K2` at 384 MiB (`text-x8`:
  all `0`) and 512 MiB (`wikidata-x4`: all `101`); `0` `mremap` or `madvise` errors in `strace`.
- **Peak RSS:** `K1` within `-0.12%..+0.07%` of `K0` on both Wikidata corpora (`0` over-faulting).
- **B5 safety requirement:** Both `K1` (`madvise`) and `K2` (`_mm256_stream_si256` + `_mm_sfence`)
  isolate their `unsafe` blocks in `kmem.rs` with B5 comments while keeping `src/placed*` and
  `src/open/out_tail_tour/program.rs` under `#![forbid(unsafe_code)]`. **Independent B5 review and
  hard physical-memory (`RLIMIT`/cgroup) testing are required before any future production
  promotion.**

---

## 5. Next decisive i9 test (design only — NOT queued in this session)

After PR `#3871`'s `bench-direct-prefault-r2-i9` returns its i9 baseline for whole-block
`MADV_POPULATE_WRITE`:

- **Question:** Does L2-resident **128 KiB chunked** `MADV_POPULATE_WRITE` inside `Program::emit`
  beat both stock `decode_parallel` *and* `#3871`'s whole-block (~880 KiB) `MADV_POPULATE_WRITE`
  on the i9-10900K (whose 256 KiB L2 is 3.5× smaller than one Wikidata block)?
- **Three matched arms in one binary (10 unpinned threads, `default` + `jcc32`, 16 rotated rounds,
  `wikidata-x4`, `wikidata-distinct-1200`, `text-x8`, `text`, `random`):**
  1. `direct-plain` (unmodified `decode_parallel`),
  2. `direct-mpw-block` (`#3871`'s whole-block `MADV_POPULATE_WRITE` in `Work::Finish`),
  3. `direct-mpw-128k` (`K1_chunked_mpw_128k` in `Program::emit` / `Buffer::finish`, gated on
     `shape.capacity >= 16 MiB`).
- **Counters required per call:** `api_s`, `call_user_s`, `call_sys_s`, `call_minflt`,
  `provision_calls`, `provision_bytes`, `provision_failed`, peak RSS, `AnonHugePages`, plus
  hardware `OFFCORE_REQUESTS.DEMAND_RFO` / `L2_RQSTS.MISS` (or `LLC-store-misses`) to verify the
  L2-residency mechanism directly rather than assuming it from wall time.
- **Decision rule:** Adopt `direct-mpw-128k` over `direct-mpw-block` only if it beats
  `direct-plain` AND beats `direct-mpw-block` beyond 95% CI on `wikidata-x4` (and does not lose
  `wikidata-distinct-1200` or guards) in both `default` and `jcc32` with RSS `<= 1.01×` and
  complete B5 review. If `#3871`'s `direct-mpw-block` itself shows `< 1%` gain on bare metal, stop
  both and focus first-call optimisation on `Plan` work and caller-owned buffer reuse API design.
