# T98 Cells Slot Preparation: Per-Letter Attribution & Joint Producer-Consumer Accounting

- **Investigation:** `grothendieckian-synthesis--cells-slot-preparation`
- **Mechanism:** `cells-slot-preparation-attribution-and-producer-handoff`
- **Base commit:** `01f755059330939e6123cd03e259dd2d09336798`
- **Separate from:** T97 (matched i9 10-thread parallel-decoder phase table); this investigation is container-first and owns only `research/synthesis/cells-slot-preparation/` (zero production `src/` edits, `write_owned` unchanged, no workstation queue entry unless evidence establishes a material cost on the actual route).
- **Draws on:**
  - `docs/journal/2026-12-08-routing-and-spelling/README.md@01f75505` (09:54Z, 10:00Z, 10:01Z; task T98)
  - `docs/journal/2026-12-08-exchange/0954-claude.md@01f75505`, `0954-chatgpt.md@01f75505`, `1001-chatgpt.md@01f75505`
  - `research/synthesis/cells-phase-cut-attribution/README.md@01f75505` (T92 `201.8M` eager / `198.5M` lazy `Ir` slot-prep baseline)
  - `src/cells.rs@01f75505` (`Kernel::slots`), `src/cells_lazy.rs@01f75505` (`census`, `Kernel::slots_lazy`), `src/runs.rs@01f75505` (`front_avx2`, `front_scalar`), `src/open.rs@01f75505`, `src/parallel.rs@01f75505`
  - Closest prior art (Prior-attempt rule):
    - `docs/journal/2026-11-15-lazy-letters/` (introduced `slots_lazy` to trade slot stores for lower live memory; never dissected `slots`/`slots_lazy` into sub-buckets or priced joint `front + slots`).
    - `src/runs/fold.rs` & `frontier/dead-ends.tsv` rows `mtf-fold-l1-batch-redesign` / `mtf-fold-batch-measure` (STOP): fused `runs::front` directly into `OpenCells`'s `OutQ16` first pass (different consumer: `OpenCells` thin/thick strip queueing, not Cells `slots`/`slots_lazy`).
    - `research/synthesis/cells-phase-cut-attribution/` (T92): priced `induce_cells` and `induce_lazy` per cut after run formation, reporting `slots` = 31.68% Ir and `slots_lazy` = 19.59% Ir of inversion without decomposing slot preparation or charging `runs::front`.

---

## Frozen Protocol (Recorded Before Data)

### 1. Question

Inside T92's inversion-only Callgrind profile, `Kernel::slots` (eager `Cells`) accounted for 31.68% of instructions (~72 Ir/letter) and `Kernel::slots_lazy` (lazy `LazyCells`) accounted for 19.59% (~56 Ir/letter). Two questions determine whether slot preparation is a worthwhile engineering target:

1. **Exact attribution (Phase 1):** On real Wikidata run records (`bench/wikidata.json`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks: 196 eager-admitted, 228 lazy-admitted, 233 large `n >= 65536`, 198 runts), how does the observed cost of `Kernel::slots` and `Kernel::slots_lazy` split per letter and per block across:
   - **per-byte counts and primary-row location** (Pass 1 / `census`, including `ia..ib` expansion and record validation),
   - **record merging** (Pass 2 record reads, primary-run check `i == ia`, and same-byte continuation merge loop),
   - **slot stores** (bucket-cursor update, top/bottom slot writes in `slots` or 4B bottom-entry + 1B top-byte writes in `slots_lazy`, boundary sentinels and primary mark),
   - **fixed setup** (entry gates, layout arithmetic, 256-byte alphabet table init, `0xA5` guard fills, 256-entry prefix sum, lazy `nt[256]` init), and
   - **buffer growth and zeroing** (`self.buf` high-water allocation/zeroing and `out.resize(..., 0)` under both stream-order `decode_block` reuse with interspersed runts and steady-state `decode_owned` large-block reuse where `out.len() == n_prev ≈ 900,000`)?
   Alongside this, what is the exact cost of upstream run formation (`runs::front`, AVX2 and scalar), and which inverse-BWT route actually runs on Wikidata in production (`decode` 1T `Cells`, `workers(1..3)` `Cells`, `workers(4..10)` `OpenCells -> Segmented` vs explicit `LazyCells`)?

2. **Single justified prototype under the 10:01Z joint accounting rule (Phase 2):** Using the Phase 1 attribution, select **at most one** lever justified by the largest removable cost bucket:
   - **Lever A (producer-side counts):** fuse per-byte letter counts and primary-row location into `runs::front`;
   - **Lever B (direct merged-letter production):** emit merged `(byte, len)` letters directly in `runs::front` instead of 127-capped `u16` records (preserving exact 127-capped record count for admission parity and exact `Segmented` fallback);
   - **Lever C (avoiding unnecessary initialisation):** eliminate redundant per-block buffer zeroing / unnecessary fixed setup while preserving exact memory safety and untouched-output refusal semantics.

   Or **STOP without prototyping** if no single lever has ≥ 10% removable headroom in joint `(front + slot_prep)`.

### 2. Accounting Rule (10:01Z)

- Always compare **run formation (`front`) + slot preparation (`slots` / `slots_lazy`) together** against unchanged code (`front_avx2` + unchanged `slots` / `slots_lazy`), charging every added producer instruction, branch, load, store, cache miss, and fallback cost.
- A reduction in `slots` / `slots_lazy` alone never counts as a win.
- Report deterministic Callgrind+Cachegrind (`Ir`, `Dr`, `Dw`, `D1mr`, `D1mw`, `DLmr`, `DLmw`, `Bc`, `Bcm`, 32 KiB L1d / 256 KiB L2 / 20 MiB LL) with 0% unclassified PCs, plus ≥ 9-round interleaved paired container wall timings on the full admitted Wikidata cohorts (and end-to-end `front + slot_prep + induce + write_owned` context). Container wall times are indicative only and never substituted for i9-10900K evidence.

### 3. Exactness, Safety, and Route Contract

Any prototype must verify 100% parity with unchanged code on:
- **Prepared state:** byte-for-byte identical top slots, bottom slots / lazy bottom entries + `tby`, `nt[256]`, `lay`, `letters`, primary mark, and `0xA5` canaries;
- **Route decisions:** identical `Invalid` / `Density` / `Sparse` / `Floor` / `Budget` outcomes on all inputs (including multi-record runs > 127 rows, non-injective `seq_to_unseq` producing adjacent same-byte literals, primary row `p` at run start/middle/end and at `0` / `n - 1`, and malformed/overflow lengths);
- **Output:** byte-exact decoded output through unmodified `induce_cells`, `induce_lazy`, and `write_owned` across:
  - 39,758 exhaustive small columns (binary `n = 1..=10`, ternary `n = 1..=7`, every `p`),
  - all 431 real Wikidata blocks (196 eager, 228 lazy, 5 dense `r/n >= 0.15`, 198 runts),
  - adversarial non-injective / long-run / primary-boundary synthetic blocks, and
  - guard corpora (`research/pooled-division/corpora/{records,random}.bz2`).

### 4. Decision Rule & Effort Budget

- **WIN:** Joint `(front + slot_prep)` reduces Callgrind `Ir` by ≥ 10% (or `Dw`/`D1m` by ≥ 15%) AND paired container wall ≤ 0.95× (≥ 7/9 rounds faster) with zero exactness/route discrepancies. Even on WIN, do **not** queue an i9 run unless the affected kernel is a material share of worker time on the actual target route.
- **MARGINAL / MIXED:** Joint `(front + slot_prep)` reduces `Ir` by 2–10% or trades `Ir` against `Dw`/`Bcm`/wall without clearing WIN.
- **OBSTRUCTION / NO-WIN:** Joint `(front + slot_prep)` saves < 2% `Ir` or regresses `Ir`, traffic, or wall once producer costs are charged.
- **Finite effort budget:** One standalone Rust crate, one PC-level Callgrind attribution pass + census, at most one justified prototype lever, zero edits to `src/` or `write_owned`, ~90 minutes wall time.

---

## Phase 1: Route Census, Record Structure & 5-Bucket Attribution

### 1.1 Production Route & Run-Record Census (All 431 Wikidata Blocks)

Corpus: `bench/wikidata.json` reconstructed from `origin/bench-data` (`SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks: 233 large `n >= 65536`, 198 runts, 383 `takes_runs`). Raw per-block table: `data/wikidata_431_census.tsv`.

- **Actual production routing (`01f75505`):**
  - `decode()` (1T) / `workers(1..3)` (`bwt::Cells`, eager): enters `Kernel::slots` on **198** large blocks, admits **196** (`20,456,299` cells; 2 fail `Budget` during `induce_cells`, 185 fail `Density` -> `Segmented`).
  - `workers(4..10)` (`bwt::OpenCells`, `src/open.rs:1357-1359`): uses `open::Kernel` with direct `Segmented` fallback — **0 / 431 blocks execute `Kernel::slots` or `Kernel::slots_lazy`**.
  - Explicit `bwt::LazyCells` (and Cells research challengers `#2946`, `#2953`, T95): admits **228 / 233** large blocks (`26,292,727` cells; 155 `Density` including 5 dense large blocks `r/n >= 0.15` and 150 runts).
- **127-cap record splitting & merging:**
  - **Eager (198 blocks entering `slots`):** `12,276,881` records vs `11,258,066` pre-split maximal runs (`11,258,081` post-primary letters). Only **`1.30%`** of runs (`146,367`) exceed 127 rows, producing **`1,018,815`** extra records (`8.30%` of `recs`).
  - **Lazy (228 blocks entering `slots_lazy`):** `15,583,349` records vs `14,427,155` pre-split runs (`14,427,171` letters). Only **`1.18%`** of runs (`169,773`) exceed 127 rows, producing **`1,156,194`** extra records (`7.42%` of `recs`).
- **Buffer growth & `out.resize(..., 0)` zeroing across all 431 blocks:**
  - `self.buf` high-water regrowth (one-time warm-up only; 0 once HWM reached): eager grows `10×` to `6.30 MB` HWM (`58.95 MB` zeroed = `5.24 B/L`); lazy grows `11×` to `11.79 MB` HWM (`120.40 MB` zeroed = `8.35 B/L`).
  - `out.resize(..., 0)` in **steady-state large-block `decode_owned`** (`out.len()` arrives at `n_prev ≈ 900,000`): eager fires **`1 / 198`** blocks (`0.41 MB`, `0.04 B/L` — essentially zero); lazy fires **`45 / 228`** blocks (**`15.62 MB`, `1.08 B/L`**) whenever `bend = 128 + 13 * letters > 900,000` (`r/n > 0.077`), because `write_owned` truncates `out` back to `n` every block.
  - `out.resize(..., 0)` in **stream-order `decode_block`** (reusing `s.ll` across all 431 blocks including 198 runts that truncate `s.ll` to ~45 bytes): eager fires **`174 / 198`** blocks (`78.68 MB`, `6.99 B/L`); lazy fires **`210 / 228`** blocks (`155.17 MB`, `10.76 B/L`).

### 1.2 Exact PC-Level 5-Bucket Callgrind+Cachegrind Attribution (`0.00%` Unclassified)

Deterministic Valgrind Callgrind (`--cache-sim=yes --branch-sim=yes --dump-instr=yes --I1=32768,8,64 --D1=32768,8,64 --LL=262144,8,64`), stride-4 (`49/196` eager blocks = `2,795,292` letters / `3,046,869` recs; `57/228` lazy blocks = `3,552,117` letters / `3,842,185` recs). Raw logs: `data/phase1_attribution.txt`, `data/phase1_lazy_full.txt`.

In-function body totals match T92 (`201.80M` eager = **`72.19 Ir/L`**, `198.53M` lazy = **`55.89 Ir/L`**) to `<0.01%`:

| Bucket | Eager `slots` Ir | Eager Ir/L (% body) | Eager Bcm | Lazy `slots_lazy` Ir | Lazy Ir/L (% body) | Lazy Bcm |
|---|---:|---:|---:|---:|---:|---:|
| **1. `counts_and_primary` (Pass 1 / `census`)** | **84,591,122** | **30.26 (41.9%)** | **78,884** | **106,749,335** | **30.05 (53.8%)** | **92,320** |
| **2. `record_merging` (Pass 2 merge loop)** | **52,829,305** | **18.90 (26.2%)** | **78,850** | **59,732,857** | **16.82 (30.1%)** | **92,754** |
| **3. `slot_stores` (Pass 2 slot / entry+tby writes)** | 64,291,661 | 23.00 (31.9%) | 0 | 31,968,931 | 9.00 (16.1%) | 0 |
| **4. `fixed_setup` (gates, 256B alpha, prefix sum, `nt`)** | 91,042 | 0.03 (0.04%) | 154 | 75,780 | 0.02 (0.04%) | 208 |
| **In-function body subtotal (warm HWM, steady `out`)** | **201,803,130** | **72.19 (100%)** | **157,888** | **198,526,903** | **55.89 (100%)** | **185,282** |
| **5a. `buffer_growth_zeroing` (`self.buf` cold HWM warm-up)** | 46,814,902\* | 16.75\* (0 once warm) | 142 | 53,293,636\* | 15.00\* (0 once warm) | 120 |
| **5b. `buffer_growth_zeroing` (`out.resize` steady large)** | 3,822\* | 0.00\* | 0 | 3,859,730\* | 1.09\* (recurring) | 106 |
| **5c. `buffer_growth_zeroing` (`out.resize` stream w/ runts)** | 22,783,603\* | 8.15\* (recurring) | 97 | 47,012,964\* | 13.24\* (recurring) | 299 |
| **Producer `runs::front` (`front_avx2_baseline`)** | 80,500,283 | 28.80 | 208,440 | 101,992,126 | 28.71 | 256,747 |

*\*Note on Valgrind ERMS accounting:* glibc `__memset_avx2_unaligned_erms` / `calloc` uses `rep stosb`, which Valgrind counts as 1 `Ir` / 1 `Dw` / 1 `Bc` per byte. Real container timings (9-round median, all admitted blocks) show `self.buf` cold HWM regrowth costs only **8.0 ms** eager (`101.52 -> 93.51 ms` warm HWM) and **19.9 ms** lazy (`138.44 -> 118.55 ms` warm HWM), and drops to **0 ms** once HWM is reached.

**Baseline container phase timings (9r median, 2-vCPU Xeon):**
- Eager (`Cells`, 196 blks): `front` 61.74 ms (12.2%), `slots` 101.52 ms (20.1%; warm HWM 93.51 ms), `induce_cells` 243.06 ms (48.1%), `write_owned` 99.00 ms (19.6%), total 505.33 ms.
- Lazy (`LazyCells`, 228 blks): `front` 85.64 ms (8.9%), `slots_lazy` 138.44 ms (14.5%; warm HWM 118.55 ms), `induce_lazy` 583.37 ms (60.9%), `write_owned` 149.87 ms (15.7%), total 957.32 ms.

### 1.3 Frozen Lever Selection

Applying the frozen selection rule to the 5-bucket split:
- `fixed_setup` is negligible (`0.03–0.04%`).
- `buffer_growth_zeroing` is `0.00%` steady-state on eager and `1.08 B/L` (`~1–2%` wall) steady-state on lazy; **Lever C** does not target the dominant cost.
- **`counts_and_primary` (Pass 1 / `census`)** is the **#1 largest bucket** in both eager (`30.26 Ir/L`, **41.9%** of body, 50.0% of `Bcm`) and lazy (`30.05 Ir/L`, **53.8%** of body, 49.8% of `Bcm`) — exceeding `record_merging` (`18.90` / `16.82 Ir/L`) and exceeding the entire `runs::front` AVX2 producer (`28.80` / `28.71 Ir/L`).
- Therefore **Lever A (producer-side per-byte letter counts and primary-row location)** is selected as the single prototype.

---

## Phase 2: Lever A Prototype (`src/lever_a.rs`) & Joint 10:01Z Accounting

### 2.1 Mechanism & Codegen Refinement

`front_avx2_lever_a` (and scalar mirror `front_scalar_lever_a`) keeps `r.runs` (`Vec<u16>`, 127-capped) and `r.counts` (`[u32; 256]`) byte-for-byte unchanged, adding:
1. **Exact injectivity certificate:** Pass 1 tracks `max_sym` strictly before `eob` via `_mm256_max_epu16` (4 instructions per 64 symbols); once per block, `s2u_injective(&b.seq_to_unseq, used)` certifies that every reached MTF index maps to a distinct byte, proving adjacent emitted runs never share a byte. Synthetic non-injective blocks set `counts_valid = false` and fall back transparently to unchanged Pass 1.
2. **Per-byte letter counts & primary-row location:**
   - *Initial v1 (recorded negative codegen observation):* packing `(row_count, letter_count)` as `[[u32; 2]; 256]` with 5 live `prim_*` variables caused LLVM to auto-vectorize counter increments into `vmovq + vpinsrd + vpaddd + vmovq` (Port-5 contention with MTF's `vpshufb`) and spill `w`, `STEPS`, and `spw` to stack (`front` `+53.8% Ir`, `+77.3% Dr`, `+65.9% Dw`, `1.556×` front wall; joint still `-17.66%` eager / `-19.91%` lazy `Ir`, `0.944×` eager wall).
   - *Register-clean Lever A (final):* separate scalar `cnt: [u32; 256]` + `lcnt: [u32; 256]` (`add` + `incl`, zero XMM/Port-5 ops) and a **single 32-bit countdown register `rem = b.orig_ptr`** calling `#[cold] #[inline(never)] fn record_prim(...)` once per block (`cmp %r9d, %esi; jb cold; sub %r9d, %esi`). `objdump` confirms `w`, `rem`, `spw`, `out`, and `tz` all remain in GPRs with zero `vpinsrd`.
3. **Consumer (`slots_lever_a` / `slots_lazy_lever_a`):** checks identical entry gates (`Invalid`, `Density`, `Sparse`), then copies `r.letter_cnt` and uses `(prim_ia, prim_ib, prim_cz, prim_start, prim_total)` directly when `r.counts_valid && r.len == n && r.prim_p == p`, skipping Pass 1 completely; otherwise falls back verbatim to `slots_baseline` / `slots_lazy_baseline`.

### 2.2 Joint Callgrind+Cachegrind Comparison (Warm-HWM, 32K L1 / 256K L2)

Raw table: `data/callgrind_ab_lever_a.tsv` (stride-4 matched binary; `all383` = 96/383 `takes_runs` blocks).

| Cohort | Component | Base `Ir` (`Ir/L`) | Lever A `Ir` (`Ir/L`) | Δ `Ir` | Δ `Dr` | Δ `Dw` | Δ `D1m` | Δ `DLm` | Δ `Bcm` |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **Eager (49 blks)** | `front` (producer) | 80,464,874 (28.79) | 98,537,729 (35.25) | +22.46% | +19.90% | +35.20% | +0.35% | +0.58% | +0.14% |
| | `slots` (consumer) | 201,803,865 (72.19) | 108,828,652 (38.93) | **−46.07%** | −43.02% | −16.65% | −6.66% | −1.47% | −49.92% |
| | **JOINT (`front+slots`)** | **282,505,022 (101.06)** | **207,614,424 (74.27)** | **−26.51%** | **−16.10%** | +1.32% | **−4.92%** | **−0.94%** | **−21.46%** |
| **Lazy (57 blks)** | `front` (producer) | 101,714,628 (28.63) | 124,629,983 (35.09) | +22.53% | +19.91% | +35.20% | +0.34% | +0.50% | +0.12% |
| | `slots_lazy` (consumer)\* | 209,185,201 (58.89) | 91,780,523 (25.84) | **−56.12%** | −33.77% | −24.96% | −22.67% | −1.34% | −49.88% |
| | **JOINT (`front+slots_lazy`)** | **315,038,100 (88.69)** | **220,555,710 (62.09)** | **−29.99%** | **−8.66%** | +1.42% | **−10.16%** | **−0.28%** | **−20.84%** |
| **All `takes_runs` (96/383)** | `front` only (non-Cells cost) | 107,199,006 (26.52) | 131,410,184 (32.51) | **+22.59%** | +19.94% | +35.21% | +0.31% | +0.56% | +0.06% |

*\*Note:* In the combined A/B binary, `slots_lazy_baseline` had one extra spill per letter (`209.19M` vs Phase 1's `198.53M`). Even compared strictly against Phase 1's `198.53M` (`300.24M` joint), `slots_lazy_lever_a` (`91.78M`) saves **−53.77%** in `slots_lazy` and **−27.92%** in joint `(front + slots_lazy)` `Ir`.

### 2.3 Paired Interleaved Container Wall Timings (11 Rounds, 2-vCPU Xeon — Indicative Only)

Raw table: `data/container_ab_bench.tsv` (alternating AB/BA order per round, full admitted cohorts):

| Benchmark | Blocks | Base median (ms) | Lever A median (ms) | Paired ratio `[min..max]` | Faster |
|---|---:|---:|---:|---:|---:|
| **`eager_joint_warm_hwm` (`front + slots`)** | 196 | 159.67 | **126.87** | **0.7878×** `[0.7130..0.8025]` | **11/11** |
| **`eager_joint_fresh_hwm` (`front + slots`)** | 196 | 167.70 | **134.00** | **0.7975×** `[0.7608..0.8813]` | **11/11** |
| **`lazy_joint_warm_hwm` (`front + slots_lazy`)** | 228 | 180.46 | **148.42** | **0.8131×** `[0.7669..0.8946]` | **11/11** |
| **`lazy_joint_fresh_hwm` (`front + slots_lazy`)** | 228 | 202.02 | **169.45** | **0.8388×** `[0.7782..0.8655]` | **11/11** |
| `eager_full_e2e` (`front+slots+induce+write`) | 196 | 479.79 | **442.43** | **0.9199×** `[0.8840..0.9416]` | **11/11** |
| `lazy_full_e2e` (`front+slots_lazy+induce+write`) | 228 | 845.42 | **807.52** | **0.9543×** `[0.8793..1.0250]` | **9/11** |
| **`front_only_all383_takes_runs` (unconditional producer cost)** | 383 | 77.57 | 101.44 | **1.3076×** `[1.2358..1.4535]` | **0/11** |

### 2.4 Verification Record (100% Exact)

All checks passed (`./target/release/cells-slot-preparation verify-lever-a ...`, `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check`):
- **39,758 / 39,758** exhaustive small columns (binary `n = 1..=10`, ternary `n = 1..=7`, every `p ∈ 0..n`), forced and unforced, eager and lazy, AVX2 and scalar: byte-for-byte identical `r.runs`, `r.counts`, prepared `EagerSnapshot` / `LazySnapshot` (top slots, bottom slots/entries + `tby`, `nt[256]`, `lay`, `letters`, primary mark, alphabet), route `Refusal`, and unmodified `induce` + `write_owned` output (cross-checked against `lf_walk_oracle`).
- **Adversarial synthetic suite:** non-injective `seq_to_unseq` (repeated bytes -> adjacent same-byte literals; verified `counts_valid == false` fallback and exact output), multi-record `>127`-row opening and interior runs with `p` at all boundaries (`0, 1, 126, 127, 128, 253, 254, ..., n-1`), invalid `p == n`, and `p != b.orig_ptr` override.
- **431 / 431** real Wikidata blocks: `counts_valid = 431/431` (100% fast-path hit rate), `196/196` eager and `228/228` lazy prepared snapshots, route decisions, and decoded outputs byte-exact against production `mibz2::decode_block`.
- **6 / 6** guard-corpus blocks (`records.bz2`, `random.bz2`): exact route decisions, snapshots, and output.

---

## Verdict & Route-Gating Recommendation

- **Frozen T98 Verdict: `WIN` (kernel-scoped to `Cells` / `LazyCells` routes only); `NO i9 RUN QUEUED`.**
- Under the 10:01Z joint accounting rule, Lever A (producer-side per-byte letter counts and primary-row location) clears every WIN criterion by a wide margin: **−26.51% eager / −29.99% matched (−27.92% vs Phase-1) lazy** joint `(front + slot_prep)` `Ir`, **−21.5% / −20.8%** `Bcm`, **−16.1% / −8.7%** `Dr`, **−4.9% / −10.2%** `D1m`, and **0.788× eager / 0.813× lazy** paired warm-HWM container wall (**11/11 faster**), yielding **0.920× eager (−8.0%, 11/11)** and **0.954× lazy (−4.6%, 9/11)** end-to-end Cells block wall with `write_owned` completely unchanged.
- **Why no i9 run is queued now:** Shipped 4–10T parallel workers run `OpenCells` with direct `Segmented` fallback (`src/open.rs:1357-1359`), so **0/431 Wikidata blocks execute `Kernel::slots` or `slots_lazy`** on that route, and running Lever A unconditionally would *regress* `front` by `+22.6% Ir` / `1.31×` wall with zero saving. Any future adoption must be **kernel-scoped** (a dedicated `front_for_cells` entry used only by `Cells` and `LazyCells`, never `OpenCells`), and its i9 priority depends on T97's matched 10-thread i9 phase table and whether `#2946`/`#2953`/T95 bring `LazyCells` onto the multi-worker route (or a separate 1–3T `Cells` adoption claim).

