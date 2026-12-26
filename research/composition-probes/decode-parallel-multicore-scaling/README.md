# Multicore scaling of public Rust `decode_parallel` on `origin/master` (v0.5.38)

Investigation of why public Rust `mibz2::decode_parallel` on `origin/master` (`29ce1ebc8`, v0.5.38) takes **125.77 ms** (6.67 GB/s) on 838,800,784 fresh contiguous Wikidata ×4 bytes on the i9-10900K (10 physical cores / 20 threads) versus the **83.88 ms** (10.00 GB/s) destination — a **41.89 ms (33.3%)** gap — focusing on multicore scaling of the *same* exact decoder across ten workers.

Excludes by scope (no duplication):
- A2 (#4104): separate page-tape allocation to remove `buf.pre` zeroing.
- #4105 / #4106: narrow-ID / `b2v9` / `LB64` / `H81` strip constructor and dictionary width-class buckets.
- #3923: `BzReader::parallel` streaming scheduler.

No i9 dispatches, heavy CI runs, production merges, or release changes were performed. All research artifacts live solely under this probe directory; `src/` on the research branch is untouched.

---

## 1. Reconciliation of archived physical i9-10900K traces

All figures below are read directly from archived `origin/evidence` bundles extracted offline:

| Evidence bundle (`origin/evidence`) | Commit / Build | Workload | Key physical measurements |
|---|---|---|---|
| `release-scaling/decode-parallel-20261225T233125Z.tar.gz` | v0.5.38 (`d89d109f`) vs v0.5.37 (`72607217`) | Wikidata ×4, 10T & 20T unpinned (`direct`), fresh output | `10T`: **125.77 ms** vs 136.04 ms (CPU **1,314.2** vs 1,415.5 ms, RSS 904.2 vs 900.9 MB, read 17.2 ms, verify 55.0 ms). `20T`: **126.02 ms** (CPU 1,314.8 ms). All 10 workers busy (`main=0.23s`, 9× `ab=0.10–0.11s`, `runq=0.2ms`). |
| `release-scaling/decode-parallel-20261225T225923Z.tar.gz` | v0.5.38 vs v0.5.37 | Wikidata ×1, 1..10T pinned 1/core (`pool`), 12/16/20T unpinned (`direct`) | `2T` `pool`: 151.77 ms (CPU 316.2, runq 249.7). `4T` `pool`: 87.44 ms (CPU 335.3, runq 104.8). `8T` `pool`: 52.16 ms (CPU 351.9, runq 39.8). **`10T` pinned `pool`: 47.80 ms (CPU 370.6, runq 0.3)**. **`12T` unpinned `direct`: 36.93 ms (CPU 360.9, runq 0.2)** (`16T`: 36.78, `20T`: 36.68). |
| `release-scaling/in-memory-20261225T230622Z.tar.gz` | v0.5.38 | Wikidata ×4, `mibz2-inmem-lent` (no fresh output, includes hash) | `1T`: 849 ms (CPU 853). `2T`: 447 ms (CPU 873, +2.3%). `4T`: 252 ms (CPU 932, +9.3%). `8T`: 147 ms (CPU 990, +16.1%). `10T`: 132 ms (CPU 1,050, +23.1%). `12–20T`: 132–133 ms. |
| `contended-first-touch/run-20261223T164557Z.tar.gz` | v0.5.35 (`4ec4a8a9`) | Fresh vs populated micro (1..10W) + `insitu-10` / `insitu-8` | **`insitu-10`**: 135.89 ms (`ut=1,063.1`, `st=248.3`, **util 96.5%**, gap **4.75 ms**, `minflt=218,127`, `switches=104`, `free=25.0 ms`). **`insitu-8`** (8 pinned 1/core): fell back to `StreamDecoder` (`switches=2,736`, 189.72 ms) — **not** direct-route 8W scaling. Micro paced fresh: `1W` 1,104.8 ms (`st=156.0`, κ=3,685 @ 5.29 GHz) → `10W` 115.2 ms (`st=186.4`, κ=4,214 @ 4.90 GHz). Unpaced DRAM ceiling: fresh 33.2 ms (5.17 KiB/page), populated 52.3 ms (8.00 KiB/page, RFO). |
| `stage-counters-i9/run-20261219T092751Z.tar.gz` | v0.5.33 (`3271d52f`) | Wikidata ×4, `1t` vs `10t_stream` vs `10t_direct` (PMU `cpu`, both `default` and `jcc32`) | `10t_direct` had +490 M cycles vs `10t_stream` across `mtf_rle2..chase_or_walk`, led by **`wiring` CPI 1.622× (`default`) / 1.621× (`jcc32`)** (220.9M → 399.4M cyc, +33.5 core-ms; alignment-independent). `chase_or_walk` BE% rose 11.7% (`1t`) / 13.8% (`10t_stream`) → 21.7% (`10t_direct`). |
| `par-fused-i9/run-20261219T211146Z.tar.gz` | Pre-0.5.34 (`par_fused`) | Wikidata ×4, 10W recycled buffers vs 8W stream | Pure 10W-vs-8W concurrency cost without `Program`/fresh pages: `mtf_rle2` +6.3, `pass1` +11.3, `wiring` +7.2, `chase_or_walk` +4.6, `spell_settle` +10.1, `induction` +2.3 = **+41.8 core-ms (+4.2 ms wall)**. Subtracting this from `10t_direct` shows **+64.9 core-ms** of `induction` (+21.2), `wiring` (+26.3), `chase_or_walk` (+17.5) in v0.5.33 was *unique to `direct`* (largely addressed by #3940 `front-ranks`/`program-ranks` in v0.5.38). |
| `worker-resident-decode-i9/run-20261218T163334Z.tar.gz` | 2026-12-18 (`none` consumer) | Wikidata ×4, 1/4/7/10W | **L3/IMC cliff from 4W → 7W → 10W**: `lent` (no dest) `Ir/B` stays flat (13.15 → 13.17) while `LLCmiss/KB` **2.1×** (7.94 → 14.12 → 16.88) and `IMC B/B` **2.3×** (0.488 → 0.918 → 1.105). Adding arenas (`resw0`/`resw2`) makes `IMC B/B` **3.3×/3.6×** (0.49 → 1.61 / 2.12) and `cpu_ms` **+16.8% / +18.4%**. Fresh `base`: `LLCmiss/KB` 38.0 → 49.6 → 83.3 → 73.4; `IMC B/B` **2.39 → 3.12 → 5.24 → 4.46 B/B**. |
| `front-ranks-adopt/run-20261225T004239Z.tar.gz` | PR #3940 (`21115bc3`) | `decode_parallel` fresh 10T/20T | x4 10T `0.9608 [0.9486, 0.9731]`, 20T `0.9601 [0.9517, 0.9687]`, distinct `0.9533`, b1/b2 `0.802`/`0.824`. |

### Classification: what scales, what grows with concurrency, what serializes

1. **Serial / idle / barrier (4.5–5.0 ms wall, 3.6–4.0% of v0.5.38 call):**
   - `10 × 125.77 = 1,257.7 core-ms` available; `decode_parallel` uses `~1,210 core-ms` (**~96.2% CPU utilization**; `cft` measured 96.5%, gap 4.75 ms, `switches=104`).
   - Includes `candidates()` parallel scan (~2.4 ms wall, counted in `ut`), thread spawn/join, `valid()` serial walk (`1.04 ms` on 396 blocks in VM census), `dst.shrink_to_fit()` (`0–88 µs` on Linux `mremap`), and tail straggler idle (replayed at 0.72% on x4, 0.50% distinct, 1.84% x1 at `window=40`).
   - **Implication:** pure block reordering, work stealing, or lock tweaks alone cannot save more than ~1–3 ms wall.

2. **Grows with concurrency (1W → 10W):**
   - **All-core turbo clock droop:** 5.29 GHz (1W) → 4.89 GHz (10W) (**+8.2%** wall per cycle, ~9.5 ms on current call; silicon limit).
   - **Fresh-page fault kernel cost (`κ`):** 3,685 cyc/p (1W) → 4,214 cyc/p (10W) (+14% κ, ~2.4–3.2 ms co-running cost; shared VMA/PT lock is only 0.8 ms).
   - **L3 capacity cliff (20 MiB L3 on i9) & DRAM traffic:** flat `Ir/B` from 4W → 10W, yet `LLCmiss/KB` and `IMC B/B` jump 2.1–3.6× once worker scratch + retained `Buffer`s exceed 20 MiB L3.
   - **10W-vs-8W CPU inflation inside decoder stages (`par_fused`):** +41.8 core-ms (+4.2 ms wall) even without `Program` or fresh pages (`pass1` +11.3, `spell_settle` +10.1, `wiring` +7.2, `mtf_rle2` +6.3, `chase_or_walk` +4.6, `induction` +2.3).
   - **Extra minor faults (`cft`):** 218,452 total vs 204,785 output pages = **13,666 extra faults (56.0 MB, ~11.8 core-ms / ~1.2 ms wall)**.
   - **Unnamed kernel residual (`cft`):** +49 core-ms (~4.9 ms wall) above `faults × κ`.

3. **Scales cleanly (1W → 10W) but dominates user CPU (~962–973 core-ms):**
   - Exact per-block work (`huffman_scan`, `mtf_rle2` / `front-ranks`, `retained-ranks` construction, `wire_fwd_edges`, `edited_length`, `chase_pages`, `Program::emit` + CRC).
   - **Secondary sweep finding (`pinned 10T` `shared_cores` gate):** in `release-scaling/decode-parallel-20261225T225923Z`, pinned 10 threads (1 CPU/core, `cpus=0-9`) fell back to `StreamDecoder` (`pool`) at **47.80 ms** (CPU 370.6 ms) because `whole_output_workers` (`src/parallel.rs:3974`) requires `shared_cores(t)` (SMT siblings in affinity), whereas unpinned `direct` (same 10 physical cores) took **36.40–36.93 ms (-11.4 ms, -23.8%)**.

---

## 2. Local baseline census (`origin/master`, `29ce1ebc8`)

Environment: 4 vCPU Intel Xeon @ 2.30 GHz (KVM, 15 GiB RAM, 32 KiB L1d/core, 256 KiB L2/core, 45 MiB L3, `avx2`/`bmi2`/`lzcnt`/`popcnt`), `rustc 1.99.1`, `valgrind`/`callgrind_annotate`. Full verbatim output in [`results/census-baseline.txt`](results/census-baseline.txt).

Key root-cause findings:
- **Root cause of `1.8 MB` `buf.pre` bloat (NOT `contiguous.rs:192`):** [`src/open/out_tail_tour.rs:1854-1855`](../../../src/open/out_tail_tour.rs#L1854-L1855) calls `out.reserve_exact(need); out.resize(ceiling + INLINE, 0);` with `ceiling = 2 * n = 1,800,000 B` on non-`Program` Open blocks, leaving ~1.72 MiB pinned in `st.free` `Buffer`s (`wiki_like_x4 W=10`: `buf_created=32`, `pre=56,248.8 KiB`; `wiki_mix_80 W=10`: `buf_created=40`, `pre=51,520.4 KiB` for a 36.8 MB output — **2.6–2.8× the i9's 20 MiB L3**).
- **On 100% Open-`Program` blocks (`prog_pure60`):** `Program::record` allocates `max_pages * 512` = **612 KiB/buf** (`tot=699 KiB/buf`). At `W=4`, `buf_created=10` (`tot=6,987.1 KiB`, `owner_same=58.3%`, `front_hits=51.7%`). At `W=8`, `buf_created=24` (`tot=16,759.5 KiB`, `owner_same=35.0%`, `front_hits=25.0%`), adding `+5,265` minor faults (+20.6 MiB for +4 workers).
- **`prog_stream_x4` (160 blocks, `W=10`):** `142.4 MB` output (34,766 pages), `buf_created=27`, `pre=46,416.4 KiB`, `minflt=66,834` (32,068 extra faults = 125.3 MiB), `rss=282.7 MB`, `owner_same=37.5%`, `front_hits=30.6%`.
- `shrink_us` is only 0–88 µs on Linux `mremap`; `valid_us` is 43–192 µs normally (1,038–1,076 µs on 396-block `wiki_like_x4`).

---

## 3. Candidate evaluation & verification

### 3.1 Callgrind cache simulation (`prog_cg4.bz2`: 4 Open-`Program` blocks, 3.56 MB raw)

Model: `--cache-sim=yes --I1=32768,8,64 --D1=32768,8,64 --LL=16777216,16,64` (exact 32 KiB 8-way L1d matching i9-10900K; power-of-2 16 MiB LL since Callgrind rejects 20 MiB). Verbatim data in [`results/callgrind-tile-sweep.tsv`](results/callgrind-tile-sweep.tsv).

| Variant | `Ir` | Δ`Ir` | `D1mr` | Δ`D1mr` | `D1mw` | `DLmr` | `DLmw` | FNV-1a |
|---|---:|---:|---:|---:|---:|---:|---:|---|
| `TILE=32K` (v0.5.38) | 67,207,297 | 0 (0.000%) | 1,186,097 | 0 (0.000%) | 307,784 | 6,186 | 148,445 | `aad88a1afbe50590` |
| **`TILE=16K` (knee)** | **67,238,752** | **+31,455 (+0.047%)** | **1,151,891** | **-34,206 (-2.884%)** | **307,448** | **6,186** | **148,445** | `aad88a1afbe50590` |
| `TILE=8K` | 67,295,300 | +88,003 (+0.131%) | 1,148,116 | -37,981 (-3.202%) | 307,450 | 6,186 | 148,445 | `aad88a1afbe50590` |
| `TILE=4K` | 67,395,787 | +188,490 (+0.280%) | 1,153,590 | -32,507 (-2.741%) | 307,449 | 6,185 | 148,445 | `aad88a1afbe50590` |
| `cand_v2_32K` | 67,180,747 | -26,550 (-0.040%) | 1,186,568 | +471 (+0.040%) | 307,741 | 6,193 | 149,099 | `aad88a1afbe50590` |

`TILE=16K` captures 90% of the `D1mr` reduction at `TILE=8K` for 36% of the `Ir` overhead (`16K → 8K` spends +56,548 `Ir` for only -3,775 `D1mr`).

### 3.2 Paired rotated A/B VM benchmarks (uninstrumented release binaries)

Exact 95% t-CI of geometric mean ratio (cand/base) on quiet VM. Verbatim data in [`results/paired-ab.tsv`](results/paired-ab.tsv).

| Comparison | Corpus & width | `n` | Base (ms) | Cand (ms) | Ratio `[95% CI]` |
|---|---|---:|---:|---:|---|
| **`TILE=16K / 32K`** | **`prog_pure60 W=4`** | **20** | **82.01** | **79.12** | **`0.9785 [0.9406, 1.0180]`** |
| `comb / 32K` | `prog_pure60 W=4` | 20 | 79.02 | 83.22 | `1.0203 [0.9792, 1.0631]` *(regressed vs `16K`)* |
| `TILE=16K / 32K` | `hetero_stress W=4` | 16 | 133.01 | 133.12 | `1.0031 [0.9690, 1.0383]` |
| `comb / 32K` | `hetero_stress W=4` | 16 | 137.78 | 132.70 | `0.9882 [0.9433, 1.0353]` |
| `comb / 32K` | `prog_stream_x4 W=4` | 12 | 316.30 | 318.14 | `0.9831 [0.9511, 1.0161]` |
| `comb / 32K` | `text-x8 W=4` | 12 | 148.02 | 145.95 | `0.9681 [0.9275, 1.0105]` |
| `comb / 32K` | `prog_mix_x4 W=10` | 12 | 227.41 | 224.05 | `0.9879 [0.9261, 1.0537]` |
| `comb / 32K` | `wiki_mix_80 W=10` | 12 | 77.62 | 78.37 | `0.9872 [0.9024, 1.0800]` |

### 3.3 Unit tests, exactness, and 500-case malformed-input differential parity

- **Exactness (valid corpora):** `14/14` corpus/width cases matched FNV-1a identically (`ALL EXACT: True`), and `27/27` `placed::contiguous` release unit tests passed on Candidate 3 v2 (`comb`).
- **500-case malformed-input differential test** (`prog_cg4.bz2`: 5 edge + 59 trunc + 240 single-byte + 196 multi-byte, seed `20261226`, `W=1:250, W=4:250`, verbatim log in [`results/malformed-parity.txt`](results/malformed-parity.txt)):
  - **`bin_32k` vs `bin_16k` (`patches/01-program-emit-tile-16k.patch`):** **`mismatches=0 / 500`** — exact error parity (`kind`, `stored`, `computed`, `block`, `bit`).
  - **`bin_32k` vs `bin_comb` (`patches/02` and `patches/03`):** **`mismatches=10 / 500` — SILENT `BlockCrc` BYPASS.** On 10 corrupted inputs (7 at `W=4`, 3 at `W=1`), `bin_comb` returned `OK` with corrupted output length and `fb=false` instead of `Error { kind: BlockCrc }`.
    - **Root cause:** `claim_early_dst()` mutates `st.front = i + 1` and writes `st.plans[i] = Some(Plan { .., crc: b.crc })` inside `capture_or_direct()` **before** `Program::record()` and `emit_slices()` execute. When a corrupted block causes `record()`/`emit_slices()` to return `None`, `capture_or_direct()` returns `None` and `Decoder::plan()` silently falls through to `runs::front_compact` / `invert_and_unrle_runs` / `rle::plan`. When that returns `Some((plan, false))`, `Pool::worker` sees `i < st.front`, parks `buf` in `st.pending[i]` where it is never finished or CRC-checked, and `valid()` accepts `st.plans[i].crc` (the header's `b.crc`).
    - **Required fix before any future re-test:** never fall through after `claim_dst()` succeeds (return `PlanOutcome::Failed` and cancel immediately), plus assert `i >= st.front && st.pending[i].is_none()`.

---

## 4. Patches, verdicts, and frozen forecasts

All patches apply cleanly on `origin/master` (`29ce1ebc8`) via `git apply --check`:

| Patch | Files | Safety | Verdict |
|---|---|---|---|
| [`patches/01-program-emit-tile-16k.patch`](patches/01-program-emit-tile-16k.patch) | `src/open/out_tail_tour/program.rs` (+1/-1) | `#![forbid(unsafe_code)]`, 0 extra memory, 0 warnings | **RECOMMEND for i9 qualification.** Zero overlap with #4104/#4105/#4106/#3923; `0/500` malformed mismatches; `-2.88%` `D1mr` (`-34,206`) for `+0.047%` `Ir`; VM `prog_pure60 W=4` `0.9785`. |
| [`patches/03-early-place-only.patch`](patches/03-early-place-only.patch) | 3 files (+485/-92) | 0 added `unsafe`; **4 dead-code warnings**; **10/500 silent `BlockCrc` bypass** | **HOLD / DO NOT APPLY AS-IS (draft archive only).** Needs fatal-after-claim fix + isolated `spare`-only vs no-extra-lock ablation. |
| [`patches/02-combined-tile16k-early-place.patch`](patches/02-combined-tile16k-early-place.patch) | 3 files (+486/-93) | Same as `03` | **HOLD / DO NOT APPLY AS-IS (draft archive only).** Regressed vs `01` alone on `prog_pure60 W=4` (`1.0203` vs `0.9785`). |

### Frozen forecast for `01-program-emit-tile-16k.patch` on i9-10900K (Wikidata ×4, 10T unpinned `direct`)

- **Point estimate:** **`-1.9 ms` (`-1.5%`)** vs v0.5.38 `125.77 ms` → `~123.9 ms`.
- **Expected range:** **`-0.5% to -2.0%`** (`-0.6 ms` to `-2.5 ms`).
- **Mechanism:** `TILE=32 KiB` equals the entire 32 KiB 8-way L1d on i9-10900K, causing `crc::update_with` to evict `slots`/`widths`/`long`/`scratch` lines during `Program::emit`; halving to `16 KiB` keeps the working set resident during each CRC fold with negligible extra call overhead (`+0.047% Ir`).
- **Decision rule for physical qualification:**
  - **Accept** if Wikidata ×4 10T fresh `decode_parallel` upper 95% CI `< 1.000` across both `default` and `jcc32` layouts, with no guard regression `> 1.010` on `x1`, `distinct`, `text`, `runs`, `pattern`, `records`, or `random`.
  - **Reject** if either layout crosses `>= 1.005` or PMU `L1-dcache-load-misses` fails to drop on `Program::emit`.
  - **Composition:** orthogonal to A2 (#4104, `buf.pre` zeroing) and #4105/#4106 (strip constructor / width buckets).

---

## 5. Stress cases and explicit next steps for physical qualification

1. **Qualify `01-program-emit-tile-16k.patch` on i9-10900K** (paired rotated A/B, both `default` and `jcc32` layouts, Wikidata ×4 10T & 20T plus guards `x1`, `distinct`, `text`, `runs`, `pattern`, `records`, `random`, plus PMU `L1-dcache-load-misses` and `instructions`).
2. **Qualify `pinned 10T` `shared_cores` gate (separate follow-up, no patch shipped here):** test relaxing `shared_cores(t)` in [`src/parallel.rs:3974`](../../../src/parallel.rs#L3974) for pinned 1-per-core affinities at `>= 8` physical cores (`dp_sweep_0538` showed pinned 10T `pool` at **47.80 ms** vs unpinned `direct` at **36.40–36.93 ms**, **-23.8%** on x1).
3. **If revisiting `early-place` / `spare` handoff:**
   - First fix the `claim_early_dst` fall-through bug documented in §3.3 and add a unit test that injects a corrupted block whose `record()` fails after `claim_dst()` succeeds.
   - Split `spare`-only buffer handoff (keeping `buf` hot on the same worker without touching `st.free`) from `early-place` so each mechanism is priced separately on `prog_pure60`, `hetero_stress`, `prog_stream_x4`, `prog_mix_x4`, `wiki_mix_80`, and `text-x8`.
4. **Structural gap reminder (125.77 → 83.88 ms):** pure multicore scheduling/locality gains on v0.5.38 are bounded (~1–3 ms wall at 96.2% utilization). Reaching 83.88 ms requires cutting user CPU (`~962–973 core-ms` → `~650–680 core-ms`, e.g., #4105/#4106 and algorithmic work reduction), cutting extra minor faults / `buf.pre` zeroing (A2 #4104), and avoiding the 20 MiB L3 capacity cliff across 10 workers.
