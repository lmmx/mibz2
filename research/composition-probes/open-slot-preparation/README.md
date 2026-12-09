# `OpenCells` Run Formation + Slot/Queue Preparation Attribution & Producer Handoff

- **Investigation:** `decoder-composition--open-slot-preparation`
- **Mechanism:** `open-cells-slot-preparation-attribution-and-producer-handoff`
- **Base commit:** `47760f30780a9cc97fd2763adbcc833ed669dcf2` (post-`#2663` guarded A6a V2 + `#1775` four-lane forward walk)
- **Scope & separation:** Container-first attribution and single-lever prototype for shipped **`OpenCells`** (`src/open.rs`, `src/open/outq.rs`) priced jointly with **`runs::front`** (`src/runs.rs`) — the actual primary parallel worker engine on 4–12 threads. Completely separate from **T97** (`decoder-composition--shipped-parallel-phase-table`, matched i9 10-thread whole-decoder phase table) and from **T98** (`grothendieckian-synthesis--cells-slot-preparation` and `cells-slot-consumer-fastpath`, which cover `Cells::slots` and `LazyCells::slots_lazy`). The writer (`lanes::walk` / `Walk::run<4>`) and `endpoint::eliminate` are untouched; no i9 run is queued.
- **Raw evidence & digests:** `data/census.txt`, `data/wall_shipped.txt`, `data/callgrind_shipped.txt`, `data/proto_verify.txt`, `data/proto_bench_base.txt`, `data/proto_bench_jcc.txt`, `data/callgrind_proto_compare.txt`, `data/SHA256SUMS`, `findings.tsv`.

---

## Executive Verdict

1. **Exact PC-level attribution of shipped `runs::front` + `OpenCells` slot preparation (`A5 + A6a`, post-`#2663`):**
   - Across the stride-4 Wikidata sample (**59/233 Open blocks**, `53,099,667` rows, `4,038,445` records, `3,739,769` maximal runs, steady-state recycled `out`), unmodified `runs::front` + `OpenCells::invert_runs` executes **`660,664,117 Ir` (`12.44 Ir/byte`)**:
     - **`A5` (`runs::front_avx2`):** **`106.86M Ir`** (**16.18%**, `28.57 Ir/run`), `567.8k D1m`, `265.9k Bcm`.
     - **`A6a` (`OpenCells` slot/queue preparation):** **`~132.76M Ir`** (**20.10%**, `35.50 Ir/run`), `~552k D1m`, `~340k Bcm`.
     - Combined **`A5 + A6a`** = **`239.62M Ir` (`36.27%` of `A5 + OpenCells`, `64.07 Ir/run`)**, against `A6b` `endpoint` (`166.04M`, `25.13%`), `A6c` wiring (`~23.5M`, `3.55%`), and `A7` forward walk (`~223M`, `33.76%`).
   - Inside `A6a`, **fixed per-block setup (`0.57%`)**, **recycled `out.resize` zeroing (`0.0006%`, `736 Ir`)**, **batch-hoisted primary-row mark checks (`0.38%`, `153 Bcm`)**, and **slow chunk allocation (`1.1%`)** are already negligible on the steady-state parallel worker path. **79.2%** of `A6a` is `process_chunk_slot8`'s zero-spill 22-instruction thin-run scatter loop, **13.2%** is `take_thick` (only `3.5%` is `CAP = 127` record merging, though it accounts for `99.86%` of `take_thick`'s mispredicts), and **6.6%** is the two pre-scans (`records_injective` `4.5%` + `within_cap` `2.1%`).
   - Meanwhile, inside `runs::front_avx2`, **`cnt[c] += total` (`src/runs.rs:756`) costs `7.30M Ir` (`6.83%` of `front_avx2`) and `3.50M` L1d RMW stores (`29.5%` of `front_avx2` `Dw`)** even though **`OpenCells` never reads `Runs::counts`** (deriving `all[a] = thin[a] + thick_rows[a]` from `Slot8` and `StripState`), while `OpenCells::invert_runs` pays **`5.31M Ir` / `1.01M Dr` / `126.6k D1m`** in `records_injective(recs)` re-scanning all 32.64 MB of records despite `b.seq_to_unseq` being available in `O(256)` at the producer.

2. **Single justified prototype (`front_open_handoff`) — verified gain on Wikidata, guard caveat on fallback corpora, do NOT queue an i9 run yet:**
   - **Mechanism:** Replace `front_avx2` Pass-2 `cnt[c] += total` (and the 1 KiB `[u32; 256]` stack array + 256-way sum) with a single scalar `n_total: u64` accumulator, compute exact `injective` in `O(256)` via Pass-1 `max_sym <= 256` + `s2u_injective(&b.seq_to_unseq, used)` so `OpenCells` skips `records_injective(recs)`, and reconstruct `counts` lazily (`ensure_counts`) only on `Segmented` runs-fallback blocks.
   - **Parity:** **100% bit-exact** (`runs`, `FirstOut` slots/counts/primary mark, `edges`, `spill.cuts`, every byte's `OutQ16` rank stream, route decisions, and `counts`) across **431/431 Wikidata blocks**, **21/21 guard blocks** (`text`, `runs`, `pattern`, `records`, `random`), and **4/4 synthetic non-injective & malformed edge cases**.
   - **Joint `A5 + A6a` pricing (`n = 15` interleaved rounds, recycled `out`):**
     - **`wikidata-233-open`:** **`0.8764× [0.8651, 0.8878]`** `base` (`148.11 → 129.92 ms`, `-18.19 ms`, **15/15 wins**) and **`0.9151× [0.8873, 0.9439]`** `JCC-32B` (`136.02 → 127.30 ms`, **`-8.72 ms`**, **15/15 wins**: `front 0.8977×`, `slots 0.9690×`).
     - **Deterministic Callgrind (59 blocks):** joint `Dw` **`-11.73%`** (`-3.50M` stores), `D1m` **`-10.98%`** (`-127.7k`; `D1mr -18.23%`), `Ir` **`-1.63%`** (`-3.94M`: `-5.31M` `records_injective` + `-7.30M` `cnt[c]` offset by LLVM rematerialising `lea STEPS(%rip)` for `+3.74M` ALU `Ir` + Pass-1 `vpmaxuw`).
     - **Guard corpora (100% `Segmented` fallback, `ensure_counts` charged):** under `JCC-32B`, **`text.bz2` regresses `1.1132× [1.0740, 1.1539]` (`7.47 → 8.21 ms`, `+0.74 ms`, 0/15 wins)** because `ensure_counts` adds `+1.30 ms` while `front` saves `-0.48 ms`.
   - **Materiality & next action:** On Wikidata, the `JCC-32B`-invariant `-8.72 ms` saving is **`~1.79%` of `A5 + OpenCells` (`487.45 ms`)** and **`~1.4–1.5%` of full worker CPU** — genuine and clean, but **below standalone i9-run materiality**. Wait for **T97** to measure the actual 10-thread i9 share of `A5 + A6a`; if bundled into a later `src/runs.rs` + `src/open.rs` edit, gate lazy `counts` on Pass-1 literal density (`lits * 100 < max_len * 21`) so non-Open fallback corpora (`text`, `runs`, `pattern`) keep inline `cnt[c]` and incur zero fallback penalty.

---

## 1. Real Wikidata Census (431 Blocks, `bench/wikidata.json`)

Extracted from the 12 pinned windows (`origin/bench-data`, `w00.bin..w11.bin`), verified 100% against block CRCs and `209,700,196` decoded bytes (`data/census.txt`):

| Route | Blocks | Rows | Share of rows | Notes |
|---|---:|---:|---:|---|
| `OpenOutright` (`1/64 <= r/n < 0.10`) | 198 | 178,198,940 | 84.98% | `Cap::NONE`, skips `within_cap` |
| `OpenLazyDense` (`0.10 <= r/n < 0.15`) | 30 | 26,998,854 | 12.88% | `Cap::dense(n)`, skips `within_cap` |
| `OpenDenseBand` (`0.15 <= r/n < 0.21`) | 5 | 4,499,868 | 2.15% | Runs `within_cap` pre-scan |
| **Total `OpenCells`** | **233** | **209,697,662** | **99.996%** | **16,320,934 records (`32.64 MB`), 15,141,602 maximal runs** |
| `SegmentedRunsFallback` (runts) | 150 | 8,430 | 0.004% | Needs `Runs::counts` |
| `ColumnFallback` (`!takes_runs`) | 48 | 465 | 0.0002% | Never enters `runs::front` |

Inside the 233 Open blocks:
- **Thin runs (`w <= 16`):** `14,386,587` (**95.01%** of maximal runs), `26,567,581` retained rows (`m`).
- **Thick runs (`w > 16`):** `755,015` (**4.99%** of maximal runs).
- **Continuation records (`CAP = 127` merges):** `1,179,332` (**7.226%** of `u16` records).
- **`out.resize(n + 16, 0)` zero-fill volume:**
  - **Steady-state recycled `out` (`parallel.rs::pop_free_out`):** `911,277 B` (**`3.82 KiB/blk`**, `0.435%` of cleared).
  - **Cleared `out` (`out.clear()` per block, e.g. `decode_block_into` / `read.rs`):** `209,701,390 B` (**`878.91 KiB/blk`**; adds **`+14.48 ms`** on the 233-block VM baseline: `487.45 → 501.58 ms`, `data/wall_shipped.txt`).

---

## 2. Phase 1: PC-Level Callgrind+Cachegrind Attribution (`47760f30`)

Collected on unmodified `mibz2::runs::front` + `mibz2::bwt::OpenCells::invert_runs` (stride-4 sample: `59/233` Open blocks, `53,099,667` rows, `4,038,445` records, `3,739,769` maximal runs, steady-state recycled `out`, `data/callgrind_shipped.txt`):

| Stage / Bucket | `Ir` (59 blks) | `Ir / run` | `% A6a` | `% A5+A6a` | `% Total` | `D1m` | `Bcm` |
|---|---:|---:|---:|---:|---:|---:|---:|
| **`A5` Run formation (`runs::front_avx2`)** | **106,863,081** | **28.57** | — | **44.6%** | **16.18%** | **567,843** | **265,862** |
| — Pass 1 bitmaps (`build_bitmaps`) | ~3.4M | 0.9 | — | 1.4% | 0.5% | ~194k | ~0.2k |
| — Pass 2 MTF + RLE2 (`STEPS`, `seek!`, `count!`) | ~79.5M | 21.3 | — | 33.2% | 12.0% | ~247k | ~161k |
| — Pass 2 `u16` record emission (`emit!` + `long!`) | ~16.6M | 4.4 | — | 6.9% | 2.5% | ~126k | ~94k |
| — **Pass 2 `cnt[c] += total` (`runs.rs:756`, unread by `OpenCells`)** | **7,302,216** | **1.95** | — | **3.0%** | **1.11%** | 421 | 0 |
| **`A6a` `OpenCells` slot/queue prep (sum)** | **~132,761,000** | **35.50** | **100.0%** | **55.4%** | **20.10%** | **~552k** | **~340k** |
| 1. **Thin slot stores (`process_chunk_slot8`)** | 105,147,000 | 28.12 | 79.2% | 43.9% | 15.92% | 340k | 233k |
| — `write_iota16` (16-rank iota + bounds + 2×16 B stores) | ~35.4M | 9.46 | 26.7% | 14.8% | 5.36% | 224k | 0 |
| — `Slot8` load / check / update | ~21.1M | 5.64 | 15.9% | 8.8% | 3.19% | 1k | 11k |
| — Record load & decode (`rec`, `w`, `a`, `i += 1`) | ~18.7M | 5.00 | 14.1% | 7.8% | 2.83% | 116k | 0 |
| — `if w <= LIMIT` + loop control | ~15.0M | 4.01 | 11.3% | 6.3% | 2.27% | 0 | 223k |
| — `m += w; pos += w;` + `take_thick` call setup | ~14.9M | 3.98 | 11.2% | 6.2% | 2.26% | 0 | 0 |
| 2. **Primary-row mark checks (`NO_MARK` hoisted)** | ~500,000 | 0.13 | 0.38% | 0.21% | 0.08% | 0 | 153 |
| 3. **Thick runs & record merging (`take_thick`)** | 17,530,486 | 4.69 | 13.2% | 7.3% | 2.65% | 51k | 95k |
| — `width == 127` record merging (`open.rs:399-405`) | ~4.66M | 1.25 | 3.5% | 1.9% | 0.71% | 11k | **94.9k** |
| — `push_strip` + `thin_of` + mark split + call overhead | ~12.87M | 3.44 | 9.7% | 5.4% | 1.95% | 40k | 0.1k |
| 4. **Pre-scans (`records_injective` + `within_cap`)** | ~8,750,000 | 2.34 | 6.6% | 3.7% | 1.32% | 131k | 4k |
| — **`records_injective(recs)` (every Open block)** | **~5.95M** | **1.59** | **4.5%** | **2.5%** | **0.90%** | **126k** | **0.3k** |
| — `within_cap(recs)` (only 2/59 dense-band blocks) | ~2.80M | 0.75 | 2.1% | 1.2% | 0.42% | 4k | 3.5k |
| 5. **Slow chunk allocation & epoch cuts (`push_slow`)** | 1,523,406 | 0.41 | 1.1% | 0.6% | 0.23% | 20k | 18.6k |
| 6. **Fixed per-block setup & summary** (`construct_first_slot8`, 8 KiB stack memsets, `all_thin`, `starts`) | ~754,000 | 0.20 | 0.57% | 0.31% | 0.11% | 13k | 2k |
| 7. **Buffer growth & zeroing** (`out.resize` recycled) | **736** | 0.0002 | 0.0006% | 0.0003% | 0.0001% | 0.07k | 0.06k |
| *Denominator context:* `A6b` `endpoint` (`induced_with`) | 166,043,765 | 44.40 | — | — | 25.13% | 1,505k | 1,129k |
| *Denominator context:* `A6c` wiring (`wire_fwd_*` + strip sort) | ~23.5M | 6.28 | — | — | 3.55% | ~717k | ~344k |
| *Denominator context:* `A7` walk (`Walk::run<1..4>` + `memcpy`) | ~223M | 59.64 | — | — | 33.76% | ~11.1M | ~1.1M |
| **Total `A5 + OpenCells`** | **660,664,117** | **176.66** | — | — | **100.0%** | **14,632k** | **3,218k** |

### Why Only One Lever Is Justified
- **Fixed setup & buffer zeroing (ruled out):** `0.57%` + `0.0006%` of `A6a` on steady-state recycled `out`. Nothing material to save on the parallel worker path.
- **Direct merged-width records (`u32`, ruled out):** `take_thick` `127`-merging (`4.66M Ir`, `94.9k Bcm`) + `front_avx2` `long!` (`~1.4M Ir`) is `~2.5%` of `A5+A6a`, but widening `runs: Vec<u16>` (`32.64 MB`) to `u32` (`60.57 MB`) would add `+28 MB` (`+85%`) of run-buffer write + read traffic.
- **Selected single lever (`front_open_handoff`):** Defer `cnt[c] += total` (`7.30M Ir`, `3.50M` L1d RMW stores, completely unused by `OpenCells`) out of `front_avx2` Pass 2 (reconstructing `counts` lazily on `Segmented` fallback only), AND replace `records_injective(recs)` (`5.31M Ir`, `1.01M Dr`, `126.6k D1m`) with an `O(256)` producer-side `s2u_injective` flag guarded by Pass-1 `max_sym <= 256`.

---

## 3. Phase 2: Prototype Verification & Joint `A5 + A6a` Pricing (`front_open_handoff`)

Implemented in `harness/src/proto.rs` (zero `src/` edits, writer untouched). Both `Control` (exact shipped `front_avx2` + `records_injective` + `construct_first_slot8`) and `Candidate` (`front_open_handoff` + lazy `ensure_counts` on every fallback block) live in the same binary and run interleaved (`A, B, B, A, ...`).

### 3.1 Exact Parity (`data/proto_verify.txt`)
- **`wikidata-431`:** 431/431 blocks (233 Open + 150 `SegmentedRunsFallback` + 48 `ColumnFallback`) — 100% identical `runs`, `FirstOut` (slots, `thin`, `thick`, `thick_rows`, `starts`, `m`, `mark`, `mark_byte`, `runs`, `ns`, `heads`, `over`, `used_fast_slot8`), `edges[..3*ns]`, `spill.cuts`, decoded `OutQ16` rank streams for all 256 bytes, route decisions, and `counts`.
- **Guard corpora:** `text.bz2` (8/8), `runs.bz2` (1/1), `pattern.bz2` (6/6), `records.bz2` (3/3), `random.bz2` (3/3) — 100% identical.
- **Synthetic edge cases (4/4):** duplicate `seq_to_unseq` entries (`injective == false` triggers exact generic fallback), `max_len` overflow (`None`), missing EOB (`None`), zeroed unused tail of `seq_to_unseq` (`injective == true` triggers exact `Slot8` path).

### 3.2 Deterministic Callgrind Comparison (`59/233` Wikidata Open Blocks, `data/callgrind_proto_compare.txt`)

| Metric (Joint `A5 + A6a`) | Control | Candidate (`front_open_handoff`) | Delta |
|---|---:|---:|---:|
| **`Ir`** | `241,100,434` | `237,163,228` | **`-3,937,206` (`-1.63%`)** |
| **`Dr`** | `44,949,140` | `44,258,139` | **`-691,001` (`-1.54%`)** |
| **`Dw`** | `29,862,783` | `26,360,188` | **`-3,502,595` (`-11.73%`)** |
| **`D1m` (`D1mr + D1mw`)** | `1,162,813` | `1,035,085` | **`-127,728` (`-10.98%`; `D1mr -18.23%`)** |
| **`Bcm`** | `615,966` | `615,111` | `-855` (`-0.14%`) |

Disassembly (`objdump -d`) explains the exact `Ir` vs `Dw` split:
- `records_injective` drops `5,305,527 → 0 Ir` (`-1.01M Dr`, `-126.6k D1m`).
- Inside `front_avx2`, removing `add %edx, 0x180(%rsp,%r12,4)` eliminates `3,498,988` L1d RMW stores (`-29.5% Dw` in `front_avx2`) and replaces them with `add %rdx, %r10` (1-cycle GPR add, zero spills); however, holding `n_total` in `%r10` causes LLVM to rematerialise `lea STEPS(%rip), %rax` inside the literal loop (`+3.74M` cheap ALU `Ir`), plus `+0.39M Ir` for Pass-1 `vpmaxuw`, leaving net `front_avx2` `Ir` `+1.38M` while wall time drops sharply from the relieved L1d RMW port pressure.

### 3.3 Paired Interleaved Container Wall (`n = 15`, `base` & `JCC-32B`, `data/proto_bench_*.txt`)

| Corpus (`n = 15` interleaved, recycled `out`) | `base` Ctl → Cnd (GM [95% CI], wins) | `JCC-32B` Ctl → Cnd (GM [95% CI], wins) |
|---|---|---|
| **`wikidata-233-open`** (joint `A5+A6a`) | **`148.11 → 129.92 ms`** (`0.8764× [0.8651, 0.8878]`, **15/15**) | **`136.02 → 127.30 ms`** (`0.9151× [0.8873, 0.9439]`, **15/15**) |
| — `front` (`A5`) sub-stage | `77.18 → 61.32 ms` (`0.7945×`, `-15.86 ms`) | `67.66 → 60.74 ms` (`0.8977×`, `-6.92 ms`) |
| — `slots` (`A6a`) sub-stage | `70.77 → 68.60 ms` (`0.9694×`, `-2.17 ms`) | `68.62 → 66.49 ms` (`0.9690×`, `-2.13 ms`) |
| **`wikidata-383-all-runs`** (+150 fallback) | **`148.15 → 129.48 ms`** (`0.8640× [0.8386, 0.8903]`, **15/15**) | **`136.63 → 126.69 ms`** (`0.9351× [0.9222, 0.9482]`, **15/15**) |
| **`guard-text.bz2`** (8/8 fallback, `ensure_counts` charged) | `9.15 → 8.80 ms` (`0.9400× [0.9175, 0.9630]`, 14/15) | **`7.47 → 8.21 ms`** (`1.1132× [1.0740, 1.1539]`, **0/15**) |
| **`guard-runs.bz2`** (1/1 fallback) | `0.13 → 0.14 ms` (`0.9921× [0.9112, 1.0802]`, 6/15) | `0.12 → 0.13 ms` (`1.1331× [1.0503, 1.2224]`, 1/15) |
| **`guard-pattern.bz2`** (6/6 fallback) | `0.05 → 0.12 ms` (`2.6657× [2.3972, 2.9643]`, 0/15) | `0.05 → 0.13 ms` (`2.7896× [2.3641, 3.2916]`, 0/15) |

---

## 4. Reproduction

```bash
# 1. Extract pinned Wikidata windows from origin/bench-data into /tmp/wd
git fetch -q origin refs/heads/bench-data
mkdir -p /tmp/wd && git archive FETCH_HEAD | tar -x -C /tmp/wd

# 2. Build base and JCC-32B harnesses
cargo build --release --manifest-path research/composition-probes/open-slot-preparation/harness/Cargo.toml
CARGO_TARGET_DIR=/tmp/target-jcc RUSTFLAGS="-C llvm-args=-x86-branches-within-32B-boundaries" \
  cargo build --release --manifest-path research/composition-probes/open-slot-preparation/harness/Cargo.toml

# 3. Run census, verification, and 15-round paired benchmarks
BIN=research/composition-probes/open-slot-preparation/harness/target/release/open-slot-preparation
W=/tmp/wd/windows/wikidata-20261019
GUARDS="research/composition-probes/a6b-aos6fp-ship-i9/corpora/text.bz2 research/composition-probes/a6b-aos6fp-ship-i9/corpora/runs.bz2 research/composition-probes/a6b-aos6fp-ship-i9/corpora/pattern.bz2 research/pooled-division/corpora/records.bz2 research/pooled-division/corpora/random.bz2"
$BIN census $W
$BIN wall-shipped $W 7
$BIN proto-verify $W $GUARDS
$BIN proto-bench $W 15 $GUARDS
/tmp/target-jcc/release/open-slot-preparation proto-bench $W 15 $GUARDS

# 4. Reproduce Callgrind+Cachegrind PC-level attribution
valgrind --tool=callgrind --dump-instr=yes --cache-sim=yes --branch-sim=yes --collect-atstart=no \
  --toggle-collect='*run_shipped_front*' --toggle-collect='*run_shipped_invert*' \
  --callgrind-out-file=/tmp/cg_shipped.out $BIN cg-shipped $W 4 recycled
python3 research/composition-probes/open-slot-preparation/attribute_callgrind.py /tmp/cg_shipped.out $BIN
```
