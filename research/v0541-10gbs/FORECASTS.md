# Frozen Pre-Implementation Forecasts (`v0.5.41` → 10 GB/s Fresh Whole-Output)

> **Status: FROZEN BEFORE IMPLEMENTATION** (`src/` is untouched relative to exact `v0.5.41` / `origin/master` `d2afe93ac`).
> Any subsequent empirical results will be recorded in a separate reconciliation section or `RESULTS.md` without modifying these frozen predictions.

---

## 1. Reconciled Baseline & Gap Reality Check

From `ledger.py` (anchored to published `v0.5.41` History `108.05 ms` / `7.76 GB/s`, `p-fused-z-0540-i9` `107.14 ms D / 107.65 ms J`, `frame-demand-i9` `0.5.40` `uncore_imc` `2.556 GB`, and exact `v0.5.41` Cachegrind on `wikidata.bz2` + held-out `wikidata-h06.bz2`):

| Metric | Value | Notes |
|---|---:|---|
| Published `v0.5.41` (10T fresh `wikidata-x4`) | `108.05 ms` (`7.76 GB/s`) | `1,025.7 core-ms` (`808.1 u + 217.6 s`, `94.9%` eff) |
| Target `10.0 GB/s` | `83.88 ms` | **Gap: `-24.17 ms` (`-22.37%`)** |
| Irreducible 4 KiB OS output first-touch (`sys`) | `17.85 ms` wall (`178.5 core-ms`) | `204,786` 4 KiB pages × `4,270` cyc @ `4.90 GHz` (`THP=[madvise]`) |
| Reducible non-FT pool | `90.20 ms` wall | Requires **`-26.8%`** cut on non-FT work to hit 10 GB/s under 4 KiB pages |
| Five-axis attribution (`108.05 ms`) | `45.30` compute / `31.84` mem / `25.43` FT / `4.48` span / `1.00` host | Exact partition in `ledger.py` |
| `v0.5.41` 2 MiB L3-share write cliff (`x4`) | `+898.2 MB` write / `+126.9 MB` read | Held-out `wikidata-h06`: **`+2.374 B`** extra L3 write-misses per output byte |
| CFAR `projectors` 10-core partitioned L3 (`2 MiB/core`) | `2,221.8 KiB` footprint → `1,340.1 KiB/blk` DRAM cliff (`248.3 us` `t_mem`) | Per-worker footprint sits *above* the 2,048 KiB per-core L3 share |

**Structural diagnosis of why `v0.5.41` still spills `~1.45 GB` of avoidable DRAM:**
1. **`joined::Front` (`+282.1 MB/x4` 2M cliff)** replaced `Frames`-backed rank queues with a contiguous `1.424 MiB` `shelf.queues` per worker (`14.24 MiB` across 10 workers), leaving `lent.used` empty so `shelf.wired()` can no longer hand hot queue frames to `Program::tape_in`.
2. **`induction` (`+268.2 MB/x4` 2M cliff, `3.20M` Bcm)** allocates a separate `512 KiB` `shelf.words` pool (`5.12 MiB` across 10 workers, `~1,280` minor faults) for `FlatSlice` (`~132 KiB` actually used), even though `b.syms.bytes` (`[0..104 KiB]` L2-hot from `joined::Front`) is dead right before `construct_ranks`.
3. **`chase` + `st.pending` (`+146.2 MB/x4` 2M cliff, `9.47M` L2 read misses)** always materializes `buf.tape` into `Frames` (`236 MB/x4` written + `236 MB/x4` read), holds up to `40` pending `Program`s in `st.pending`, and hands `~76%` of `Work::Finish` jobs to a different core — even though `Program::edit` **already computes the exact post-RLE1 block length `end` before `chase_pages` runs** (`src/open.rs:3937`).
4. **`crc` (`51.1 core-ms`)** uses `TILE = 32 << 10` (`src/open/out_tail_tour/program.rs:16`), which overflows the 32 KiB L1d alongside `slots`/`long`/`page` and causes `3.58M` D1 read misses (`109%` L1 miss rate per 64B line).
5. **`spelling` (`170.0 core-ms`, `392.5M` Ir, `3.01M` Bcm)** executes a 1-code/iteration loop doing `widths[w]` + 16B `slots[w]` load + 16B store even for 1-byte literal runs (`w < 256`).

---

## 2. Preserved STOP Verdicts, Parked Runs, and On-Paper Rejections

We explicitly do **not** repeat or resurrect any of the following:
- **Parked (owner decision)**: `#4113` (`bench-direct-lifecycle-i9`, `bench-idle-smt-finish-i9` — shared scan+decode thread / 20T SMT finish).
- **STOP designs**: `b2v9` (tied H81), `LB64`/`FIUW8` / width-class spelling or CRC elision that penalizes short copies (`#294`, `#295`), `A2` separate tape vec (`#293`), `MADV_POPULATE_WRITE` (`#256`, `#257`), `owned-huge-first-touch` R/G/A (`#274`, `#275`), `K2_tile_nt_stream` (`#255`), `UFFDIO_COPY` (`#265`), helper prefault (`#176`), `wide-lane-chase` 12/16 (`#187`), `chase-lane-drain` >96 (`#272`), `wired-link-encoding` (`#278`), `crc-sparse-frobenius-fold` (`#273`), `uniform-64-one-pass-dispatch` (`#246`), `epoch-edge-scratch-ownership` / worker teardown (`#260`, `#263`), `chunk-congruent-placement` (`#279`), `sibling-span-tags`/`twin-copies`/`revisit-copy-tour`/`nested-strip-composition`/`prefix-group-decoder`.
- **Rejected on paper in this investigation**:
  - *Frames-backed `joined::Front` queues*: `joined::Front`'s AVX2 scatter requires contiguous 256-bucket stride addressing; frame indirection inside the 532M-Ir front loop would add more compute than the queue footprint saved.
  - *Pure user-space THP/hugepage hacks on fresh `Vec<u8>`*: already STOPped (`#274`, `#275`); OS-level 4 KiB output first-touch (`17.85 ms` wall) cannot be eliminated without changing OS THP policy or the fresh-output contract, both out of scope.
  - *LONG-visit control-flow micro-tuning alone*: ceiling bounded at `<= 2.0 ms` wall (`long-visit-residual--visit-kernel-ceiling`).

---

## 3. Materially Distinct Candidates

### `C1` — Lifetime-Unified Scratch Overlay (`b.syms.bytes` → Demand-Grown `FlatSlice`)
- **Mechanism**: Instead of returning `b.syms.bytes` to `shelf.symbols` and borrowing a separate zero-initialized `512 KiB` `shelf.words` buffer for `construct_ranks`, pass `&mut b.syms.bytes` directly into `FlatSlice` (when `!shelf.refused.load(Relaxed)`), growing `b.syms.bytes` on demand in 32 KiB chunks up to `WORDS` only if `FlatSlice::stop` exceeds `b.syms.bytes.len()`, and return `b.syms.bytes` to `shelf.symbols` immediately after `construct_ranks` finishes (before `Program::edit` / `chase`).
- **Storage-effect soundness (`storage_check.py`)**: Verified `ACCEPT` (`K;I = K`); refusal falls back to `reread()` from immutable input and sets `shelf.refused = true` so refusing streams keep `b.syms` intact via `shelf.words`. 100% safe Rust.
- **Target resource**: Eliminates `shelf.words` pool (`5.12 MiB` L3 footprint, `~1,280` minor page faults) and keeps `FlatSlice` writes inside L2-hot `[0..104 KiB]` pages just written by `joined::Front`.

### `C2` — Early-Length Direct-Claim Out-Tail Tour into `dst` + L1-Resident 8 KiB CRC Tile
- **Mechanism**:
  1. Split `plan_block` at `Program::edit` (which already returns exact post-RLE1 `end` length before `chase_pages`).
  2. When `Program::can_direct_into(m, end)` (`pages < NONE_PAGE && pages * U16_PAGE_BYTES <= end`) and `i == st.front` and `end <= st.tail.len()`, atomically carve `dst` (`end` bytes) from `st.tail`, advance `st.front += 1`, record `st.plans[i] = Some(plan)`, and return `dst` directly to the planning worker.
  3. On that same core (while `edges`, `inline16`, `lens`, `spelling` are hot in L1/L2/L3), run `chase_pages` directly into `dst`'s tail (`Back { out: dst, n: end }`) followed immediately by `spell_direct_crc` (spelling from `dst` tail into `dst` head, evacuating any unread crossing suffix into dead `o.edges` via `evacuate_to_edges_u16`, folding `crc::update_with` over **8 KiB** L1-resident tiles), and verify `crc == stored`.
  4. When `i > st.front` or `!can_direct_into` or `end > st.tail.len()`, fall back seamlessly to `tape_in` (`Frames`) + `st.pending[i]` + `Work::Finish` (with `TILE` tightened from `32 KiB` to `8 KiB` in `emit_pages` as well).
- **Storage-effect soundness (`storage_check.py`)**: Verified `ACCEPT` by `tour_plan.check(EDGES, Exit.REPEAT)` (`K;I = K`, zero retry observers because exact `end` is known prior to `chase_pages`) and epoch-growth prefix ownership invariant (every carved `dst_i` is written completely by its owning worker before `std::thread::scope` exits).
- **Target resource**: Eliminates `Frames` (`buf.tape`) write+read (`~472 MB/x4` traffic × direct-claim hit rate), collapses `st.pending` L3 residency, eliminates cross-core `Finish` migration, moves per-worker footprint across the **2 MiB L3 phase transition** (`2,222 KiB → 1,451 KiB` in CFAR `projectors`), and eliminates L1d thrashing in CRC (`3.58M` D1 read misses).

### `C3` — Branch/Instruction-Reduced Spelling + 8 KiB L1-Resident CRC Tile (`C3a` vs `C3b`)
- **Mechanism**: Keep `TILE = 8 KiB` and test two distinct spelling inner loops against shipped 1-code/iter `spell_inline_long_avx2` (`392.5M Ir`, `3.01M Bcm`):
  - **`C3a`**: Enable `spell_literal_prefix_avx2` (4-code SWAR all-literal fast-skip + 2× inline-LONG pair, already present in `src/open/out_tail_tour.rs:619`).
  - **`C3b`**: Pure 2× unrolled `spell_inline_long_pair_avx2` (load 2 `u16` codes in one `u32`, single `((l0 | l1) & 0x80) == 0` check — no extra literal-streak branch that could mispredict on mixed literal/dictionary runs).
- **Target resource**: Spelling `Ir` (`392.5M`), branch mispredicts (`3.01M Bcm`), and CRC `D1mr` (`3.58M`). Note: only the strictly superior sub-variant (on BOTH Cachegrind and paired VM `D`+`J`) advances into `C4`; the rejected sub-variant is preserved as evidence.

### `C4` — Full Cross-Stage Composition (`C1 + C2 + best(C3)`)
- **Mechanism**: Composes the lifetime-unified scratch overlay (`C1`), early-length direct-claim out-tail tour (`C2`), and winning spelling + 8 KiB CRC kernel (`best(C3)`).
- **Target resource**: Simultaneous attack on computation (`Ir`/`Bcm`), L1d CRC misses, 2 MiB L3-share residency cliff, DRAM R+W traffic, and scratch minor faults.

---

## 4. Frozen Quantitative Forecasts (with 95% Uncertainty Intervals)

*Calibration note*: Per `docs/journal/2026-12-29-performance-theory-gaps/02-implications-mibz2.md`, novel compute/branch changes empirically realize `~0.40×` of paper log-gain on physical i9 (while verified DRAM-traffic reductions like `frame-demand-i9` realize `~0.85–0.92×`, calibrated at `~13.0 ms wall / GB DRAM R+W`). Both the raw mechanism estimate and the shrinkage-adjusted physical i9 forecast with 95% CI are frozen below. VM 4W timings are screening indicators only and are never treated as i9 evidence.

| Arm | Cachegrind `Ir` Δ (`wikidata` 1W) | Cachegrind `Bcm` Δ | Cachegrind `D1mr` Δ | Cachegrind `2M` L3 Write Cliff Δ (`x4`) | Direct-Claim Hit Rate (10W) | VM 4W Screen (`D` & `J`, `wikidata-x4`) | i9 10T DRAM R+W Δ (est) | **Frozen i9 10T `api_s` Forecast (ms, 95% CI)** | **Frozen i9 Gain vs `108.05 ms` (95% CI)** |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| **`v0.5.41`** | `1,826.9M` (0%) | `8.72M` (0%) | `35.1M` (0%) | `+898.2 MB` | `0%` | `1.000` | `0.00 GB` | `108.05 ms` | `0.00 ms` |
| **`C1`** (syms→FlatSlice) | `-0.3%` to `+0.2%` | `-0.5%` to `+0.5%` | `-2%` to `-0.5%` | `-120` to `-220 MB` | `0%` | `0.980 – 0.996` | `-0.08` to `-0.18 GB` | **`105.9 ms`** (`104.2 – 107.6`) | **`-2.2 ms`** (`-0.5` to `-3.9 ms`, `-2.0%`) |
| **`C2`** (direct-claim tour + 8K CRC) | `-1.5%` to `-3.5%` | `-2%` to `-6%` | `-10%` to `-18%` | `-280` to `-500 MB` | `55% – 85%` | `0.915 – 0.965` | `-0.35` to `-0.65 GB` | **`100.8 ms`** (`97.5 – 104.2`) | **`-7.3 ms`** (`-3.9` to `-10.6 ms`, `-6.7%`) |
| **`C3a`** (SWAR lit + 8K CRC) | `-3.0%` to `-6.5%` | `-10%` to `+15%` *(risk)* | `-9%` to `-14%` | `-5` to `+5 MB` | `0%` | `0.960 – 1.010` | `0.00` to `-0.05 GB` | **`105.8 ms`** (`103.5 – 108.5`) | **`-2.3 ms`** (`+0.5` to `-4.6 ms`, `-2.1%`) |
| **`C3b`** (2× inline-long + 8K CRC) | `-1.5%` to `-3.5%` | `-5%` to `-14%` | `-9%` to `-14%` | `-5` to `+5 MB` | `0%` | `0.965 – 0.995` | `0.00` to `-0.05 GB` | **`105.5 ms`** (`103.6 – 107.4`) | **`-2.6 ms`** (`-0.7` to `-4.5 ms`, `-2.4%`) |
| **`C4`** (`C1 + C2 + best(C3)`) | `-3.5%` to `-8.0%` | `-7%` to `-18%` | `-12%` to `-22%` | **`-420` to `-680 MB`** | `55% – 85%` | `0.885 – 0.945` | **`-0.45` to `-0.82 GB`** | **`96.5 ms`** (`92.5 – 101.0`) | **`-11.6 ms`** (`-7.1` to `-15.6 ms`, **`-10.7%`**) |

### Honest Assessment Against the 10 GB/s (`83.88 ms`) Destination
- **Even at the upper end of `C4` (`92.5 ms` = `9.07 GB/s`)**, this purely contract-preserving stack closes **`~30%–65%` of the `24.17 ms` gap** (`~48%` central forecast: `108.05 → 96.5 ms` = `8.69 GB/s`), leaving **`~8.6–12.6 ms`** still to close to reach `10.0 GB/s` (`83.88 ms`).
- **Why?** Because `17.85 ms` wall is locked in 4 KiB OS kernel first-touch (`clear_page_erms` + minor fault traps), and `joined::Front` (`174 core-ms` + `1.424 MiB` queues) + `induction` (`150 core-ms`, `3.20M` Bcm) + `chase` L2 random-access (`130 core-ms`, `9.47M` L2 misses) still account for `~45 ms` wall after `C4`. Reaching `83.88 ms` without relaxing 4 KiB OS first-touch will require a second structural wave targeting `joined::Front` queue residency/compute and `chase`/`induction` mispredicts & L2 misses (quantified in the reconciled v2 ledger after `C1–C4` are measured).

---

## 5. Frozen Keep / Kill Rules (Pre-Qualification Gates)

1. **Parity & Safety (hard gate, zero exceptions)**:
   - Byte-exact output hash on all 9 corpora (`wikidata`, `wikidata-x4`, `wikidata-h06`, `text`, `records`, `random`, `runs`, `pattern`, `onebyte`) + additional distinct Wikidata chunks (`c00..c05`, `c07`) at 1W, 2W, 4W, 10W, plus multi-epoch growth (`reserve=16 MiB`) and tight `limit` fallback.
   - Exact malformed-input parity (`ErrorKind`, `block`, `bit`) via `examples/fresh_mutants` across `>= 1,500` mutated streams.
   - Zero public API changes, zero fresh-output contract changes, `clippy --all-targets -- -D warnings`, clean feature matrix, B5 audit of any touched `unsafe`.
2. **Evidence & Breadth (screening gate for i9 qualification handoff)**:
   - Candidate must beat `v0.5.41` in **both** default (`D`) and `JCC32` (`J`) layouts on paired fresh-process VM runs (`wikidata-x4` and held-out `wikidata-h06`), with Cachegrind confirming the predicted mechanism (lower `Ir`/`Bcm`/`D1mr` or lower `2M` L3 write cliff — not a lucky code-alignment artifact).
   - No catastrophic breadth regression (`> +5%`) on any of the 6 non-Wikidata guard corpora (`text`, `records`, `random`, `runs`, `pattern`, `onebyte`).
   - Between `C3a` and `C3b`, keep only the variant that wins cleanly in both `D` and `J` without inflating `Bcm`; preserve the rejected variant's code and measurements.
3. **Physical i9 Qualification Decision Rule (for the cooperative handoff)**:
   - Primary metric: paired fresh-process `api_s` on `wikidata-x4` at 10 unrestricted threads across BOTH `D` and `J` builds (`n >= 64` paired rounds each), plus `uncore_imc` DRAM R+W (`n >= 12`) and held-out `wikidata-h06` + 6 breadth guards.
   - **Ship / Adopt**: both `D` and `J` upper 95% CI `< 0.990` (≥ 1.0% confirmed wall gain), held-out `h06` confirms direction, zero breadth regressions > 2%, and proportionality passes (net wall gain justifies code/safety complexity).
   - **Stop / Archive**: either `D` or `J` crosses `1.000` or fails proportionality.
