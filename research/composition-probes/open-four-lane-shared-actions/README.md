# Transferring Shared-Action Laws into Open's Existing Four-Lane Evaluator

**Investigation:** `decoder-composition--open-four-lane-shared-actions`
**Mechanism:** `open-four-lane-law2-term-share-law6-long-outbuf`
**Draws on:** `1f7a547d533ac73fb84e9f828a551867108e0e19:research/synthesis/shared-path-interval-calculus`, `6cc05c32c2e5d0dc95f436ad0beeac68f7afab25:research/synthesis/onsite`, `0fd17c492740fb1ea2543d244810ddcab31744ec:research/synthesis/widths`
**Base commit:** `1f7a547d533ac73fb84e9f828a551867108e0e19` (`origin/master`)
**Verdict:** **SCOPED STOP** (no production edit, no i9 workstation dispatch)

---

## Executive Summary

We tested whether three distinct shared-action laws from the shared path/interval action calculus ($\mathcal{A}$) and absorbing-sentinel composition eliminate enough work **inside Open's existing bounded-slab evaluator** (`src/open/endpoint.rs` + `src/open/lanes.rs`, `#![forbid(unsafe_code)]`, zero 2.2 MB code tape) to deliver a net fully paid improvement in real public `OpenCells` (`Seq`) and `BzReader` (`w2`), distinct from `onsite`'s all-product on-demand memoization:

1. **Law 2 — Descriptor-Attached Terminal Byte `(spelling[start..end], Lit(c))` (`L2`, `L2_KeepDict`):**
   - `L2` (skipping `Dictionary::contents` on `LONG` words): **`1.0397×`** CPU vs `C` (0/7 wins).
   - `L2_KeepDict` (keeping `Dictionary::contents` on `LONG` words): **`1.0347×`** CPU vs `C` (1/5 wins).
   - **Proved cause:** Already-memoized top-level `LONG` rule reuse across distinct terminal bytes (`long_append_already_memo`) is only `1,495` calls (`57.4 KiB` across 233 blocks, `< 0.1 ms`), while `Dictionary::contents` deduplicates `41,414 / 105,728` (39.2%) distinct-rule `LONG` collisions, keeping visited `spelling` L1/L2-hot (~26 KiB/block). Splitting off the terminal byte adds a branch + byte store on `1,708,133` `LONG` walk visits for negligible construction savings.
2. **Law 6 — Selective `LONG >= 16 B` Chunk-Safe Output-Buffer `first_pos` Memoization (`L6`, keeping Open's `u128` `< 16 B` eager inline packing intact):**
   - Directly answers `research/synthesis/shared-path-interval-calculus` §5 without `onsite`'s short-word L3 back-copy confound.
   - **Result:** **`1.1492×`** CPU vs `C` (0/7 wins), despite eliminating 100% of `append()` and `self.spelling` and achieving a 92.3% (`1,517,896 / 1,643,819`) post-flush hit rate directly in immutable `out`.
   - **Proved cause:** Stock Open's deduplicated `self.spelling` is only **43.5 KiB/block mean (max 70.1 KiB)** (L2-resident; hot words L1-resident), whereas `out` is **900 KiB** (3.5× L2, spilling into L3). Eliminating `< 20 ms` of `append()`/`spelling` moves **147.7 MB** of `LONG` reads from L1/L2 `spelling` into L3-distance `out`, plus `~112 KiB/block` `lazy_rules` retention and `168k` first-use/in-slab lazy expansions.
3. **Monoid Absorbing Identity $\varepsilon = \mathsf{Lit}(\text{""})$ (`lens[stop] = 0`) Multi-Lane Bounded-Slab Walk (`L0_*` fused, `QD_*` quantum-decoupled):**
   - Fused 4-lane (`L0_4`, `K=4, Q=16`): **`1.0000×`** CPU tie (removing the 99.94%-not-taken per-step `TAG` branch alone buys ~0%).
   - Fused 8-lane (`L0_8_4K`, `L0_8_2K`): **`1.0488×` / `1.0556×`** CPU loss (0/7 wins) from x86-64 register spilling and 8-slab (32 KiB) L1d saturation.
   - **Quantum-Decoupled (`QD_8_4K_A64`, `QD_8_4K_A64_Q128` — 512 B to 2 KiB L1-hot stack `batch: [[u16; Q]; K]`):** Recovers **~3.8 percentage points of CPU** over fused 8-lane (`1.0488 -> 1.0100`), confirming register-clean decoupling works with zero 2.2 MB code tape (`rss/C = 1.002`), **but still trails stock 4-lane `C` in 9-round confirmation (`seq`: `1.0100×` CPU [0.9677, 1.0460], 2/9 wins; `w2`: `1.0109×` CPU [0.9801, 1.0332], 3/9 wins)**.
   - **Architectural discrimination:** Local quantum decoupling (`Q = 32..128` into bounded slabs) cannot capture the serial win of whole-block tape separation (`sentinel-tour-paid`: `0.9126×` `Seq` at `+10.8%` D8 RSS), because only whole-block separation (a) keeps `edges` alone in L2/L3 during Pass 1 without periodic slab/`inline16`/`out` eviction, and (b) writes `out` once sequentially in cycle order, eliminating slab copies, chunk permutation (`13.66 ms`), and backward tail shift (`8.33 ms`).

---

## 1. Exact Structural Census & Stage Split of Stock Open (`OpenCells`)

Pinned Wikidata (`wikidata.bz2` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 209,700,196 decoded bytes; `wikidata.raw` SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`; 233 Open-admitted blocks = 209,697,662 inverse bytes). Full dump in [`results/census.txt`](results/census.txt).

| Metric | Count / Value | Share / Implication |
|---|---:|---|
| Open-admitted / 4-lane blocks | `233` / `233` | 100% of Open blocks use `lanes::walk` |
| Retained rows (`total_m` = `walk_steps_total`) | `26,567,581` | Mean `114,024` retained rows/block |
| Bands (`literal` / `short <=16` / `LONG >=17`) | `458,991` / `262,001` / `106,866` | `LONG` = `12.9%` of bands |
| `Dictionary::pairs` hits (`short` / `LONG`) | `51,821` / `1,138` | `1.1%` of `LONG` bands hit `pairs` |
| `Dictionary::contents` hits (`short` / `LONG`) | `87,462` / `41,414` | **39.2%** of `LONG` bands are cross-rule duplicates |
| Distinct `inline16` inserts (`short` / `LONG`) | `122,718` / `64,314` | **100.0%** (`64,314/64,314`) of `LONG` codes visited in walk |
| `long_append_already_memo` calls / bytes | `1,495` / `57,423 B` | Negligible (`< 0.1 ms`) headroom for Law 2 top-level reuse |
| `long_append_inner_copies` / bytes | `135,560` / `6,996,925 B` | Internal DAG reuse inside `append()` |
| `self.spelling` sum / max per block | `10.13 MB` / `70.16 KiB` | Mean **43.5 KiB/block** (L2-resident!) |
| `walk_short_visits` / bytes | `24,859,448` / `39.24 MB` | `93.6%` of steps, `18.7%` of bytes (`1.58 B/visit`) |
| `walk_long_visits` / bytes | `1,708,133` / `170.46 MB` | `6.4%` of steps, **`81.3%` of bytes** (`99.8 B/visit`) |
| `walk_long_repeat_visits` / post-flush hits in `out` | `1,643,819` / `1,517,896` | **92.3%** (`147.72 MB`) land after slab flush; `103,220` in-slab; `1,333` slab-crossing firsts |
| Full 4 KiB chunks / moved in permute | `49,365` / `48,793` (`98.8%`) | `13.66 ms` (`1.8%` of decode) |
| Backward tail shift bytes / tail bytes | `190.07 MB` / `7.50 MB` | `8.33 ms` (`1.1%` of decode) |

**Instrumented 1T `OpenCells` stage split (`x1`, median of 5 runs, `776.43 ms` total; uninstrumented `~622 ms`):**
- `lanes_walk_loop_ms`: **`250.81 ms` (32.3%)**
- `open_pass1_ms` (derived `construct_total - sub_stages`): **`104.67 ms` (13.5%)**
- `open_elim_loop_ms`: **`82.24 ms` (10.6%)**
- `open_dict_bands_ms`: **`52.35 ms` (6.7%)**
- `open_wire_ms`: **`23.80 ms` (3.1%)**
- `open_elim_setup_ms`: **`23.32 ms` (3.0%)**
- `lanes_permute_ms`: **`13.66 ms` (1.8%)**
- `lanes_tail_shift_ms`: **`8.33 ms` (1.1%)**
- Remaining (Scanner + MTF/RLE2 + RLE1 + CRC32 + non-Open): **`217.25 ms` (28.0%)**

---

## 2. Correctness & Malformed-Input Verification

All 11 private-overlay arms (`C`, `L2`, `L2_KeepDict`, `L6`, `L0_4`, `L0_8_2K`, `L0_8_4K`, `QD_4_4K`, `QD_4_4K_Q128`, `QD_8_2K`, `QD_8_4K`, `QD_8_4K_A64`, `QD_8_4K_A64_Q128`) are `#![forbid(unsafe_code)]`, leave checkout `src/` untouched, and passed:
- **100% byte-for-byte parity** against `bzip2 -dc` (`wikidata.raw`) on `x1` (`431` blocks, `209,700,196` B) and `x4` (`1,724` blocks, `838,800,784` B, ordered `u64` fold `2207528678264994632`) on both `seq` (`OpenCells` `decode_block`) and `w2` (`BzReader::parallel_workers`, 2 lazy workers).
- **Malformed-stream parity (`MALFORMED_OK rejected=49`):** 8 truncated prefixes (`0..len-1`) and 49 single-bit flips across the first 200 KiB checked identically on sequential `decode()` and parallel `BzReader::parallel(..., 2)`.
- **Isolated `cargo test --lib open::`** (standalone `[workspace]` overlay crates):
  - `L2`: **52 passed; 0 failed** (including `open::lanes::tests::lanes_on_periodic_and_full_blocks`, `open::checks`, `open::b5`, `open::endpoint`, `open::spirals`, `open::mux`, `open::outq`).
  - `QD_8_4K_A64_Q128`: **47 passed; 0 failed** (all non-`lanes::tests` `open::` tests including B5 arbitrary columns, `open::checks` exhaustive binary/ternary arrows, `open::dense`, `open::spirals`, `open::mux`, `open::outq`).

---

## 3. Paired Experimental Results (Pinned Wikidata `x4`, 838.8 MB / pass)

Host: 2-vCPU Intel Xeon @ 2.30 GHz (AVX2, BMI2, PCLMULQDQ; L1d 32 KiB, L2 256 KiB, L3 45 MiB), Rust `1.100.0`, `-Copt-level=3 -Ccodegen-units=1 -Clto=fat`. Each observation runs in a fresh process: 1 untimed warmup pass + 1 timed pass (`2 × 838.8 MB = 1,677.6 MB` total process CPU measured via `os.wait4` `ru_utime + ru_stime` in Stage 1b/2, and timed-pass `/proc/self/stat` ticks + wall ms + `VmHWM` in all stages). Because the 2-vCPU VM was shared with concurrent peer sessions during Stage 1/1b (load 2.8–6.4), **paired process CPU ratio** is the primary noise-resistant discriminator alongside wall and `VmHWM`.

### Stage 1: Initial Shared-Action Screen (`Seq`, 7 balanced rounds, [`results/stage1_screen.tsv`](results/stage1_screen.tsv))

| Arm | Description | Median ticks | Paired `ticks/C` [min, max] | Paired `rss/C` | Decision |
|---|---|---:|---:|---:|---|
| `C` | Stock Open 4-lane (`16A, 4K, TAG`) | `248.0` | `1.0000` | `1.0000` | Control |
| `L0_4` | Fused absorbing-identity (`K=4, 16A, 4K, Q=16`) | `249.0` | `1.0000` `[0.9761, 1.0714]` | `0.9997` | Tie -> decouple |
| `L2` | Law 2 terminal byte + skip `LONG` `Dictionary::contents` | `258.0` | **`1.0397`** `[1.0238, 1.1210]` | `0.9982` | STOP (+4.0%) |
| `L0_8_4K` | Fused absorbing-identity (`K=8, 32A, 4K, Q=16`) | `258.0` | **`1.0488`** `[1.0159, 1.0968]` | `0.9739` | STOP (+4.9%) |
| `L0_8_2K` | Fused absorbing-identity (`K=8, 32A, 2K, Q=16`) | `264.0` | **`1.0556`** `[1.0122, 1.0947]` | `0.9995` | STOP (+5.6%) |
| `L6` | Law 6 selective `LONG>=16B` chunk-safe `out` `first_pos` | `285.0` | **`1.1492`** `[1.0359, 1.1984]` | `1.0001` | STOP (+14.9%) |

### Stage 1b: Quantum-Decoupled Rescue + `L2_KeepDict` Ablation (`Seq`, 5–6 rounds, [`results/stage1b_qd_screen.tsv`](results/stage1b_qd_screen.tsv))

| Arm | Description | Median `proc_cpu` (ms) | Paired `cpu/C` [min, max] | Wins | Paired `rss/C` | Decision |
|---|---|---:|---:|---:|---:|---|
| `C` | Stock Open 4-lane | `5533.22` | `1.0000` | — | `1.0000` | Control |
| `QD_8_4K_A64` | Decoupled `K=8, 64A, 4K, Q=32` (512 B stack batch) | `5408.04` | `0.9875` `[0.9467, 1.0365]` | 4/5 | `1.0021` | Confirm |
| `QD_4_4K` | Decoupled `K=4, 16A, 4K, Q=32` (256 B stack batch) | `5374.35` | `0.9874` `[0.9486, 1.0298]` | 3/5 | `1.0018` | Confirm |
| `QD_8_2K` | Decoupled `K=8, 32A, 2K, Q=32` (80 KiB scratch) | `5504.90` | `0.9915` `[0.9765, 1.0454]` | 3/6 | `1.0011` | Marginal |
| `QD_8_4K` | Decoupled `K=8, 32A, 4K, Q=32` | `5578.18` | `1.0032` `[0.9725, 1.0495]` | 2/6 | `0.9755` | STOP |
| `L2_KeepDict` | Law 2 terminal byte **keeping** `LONG` `Dictionary::contents` | `5777.15` | **`1.0347`** `[0.9964, 1.0728]` | 1/5 | `0.9997` | STOP (+3.5%) |

### Stage 2: 9-Round Paired Multi-Route Confirmation (`Seq` & `w2`, [`results/stage2_confirm_seq_w2.tsv`](results/stage2_confirm_seq_w2.tsv))

| Route | Arm | Median `proc_cpu` (ms) | Paired `cpu/C` [ord 2..8] | CPU Wins | Paired `wall/C` | Paired `rss/C` |
|---|---|---:|---:|---:|---:|---:|
| `seq` | `C` (Stock Open 4-lane) | `4978.56` | `1.0000` | — | `1.0000` | `1.0000` |
| `seq` | `QD_8_4K_A64` (`Q=32`, 512 B batch) | `5039.66` | **`1.0123`** `[0.9760, 1.0405]` | 2/9 | `1.0360` | `1.0019` |
| `seq` | `QD_8_4K_A64_Q128` (`Q=128`, 2 KiB batch) | `5059.52` | **`1.0100`** `[0.9677, 1.0460]` | 2/9 | `1.0515` | `1.0021` |
| `w2` | `C` (`BzReader` 2 lazy workers) | `5296.45` | `1.0000` | — | `1.0000` | `1.0000` |
| `w2` | `QD_8_4K_A64` (`Q=32`, 512 B batch) | `5474.62` | **`1.0396`** `[1.0121, 1.0531]` | 1/9 | `1.0903` | `1.0033` |
| `w2` | `QD_8_4K_A64_Q128` (`Q=128`, 2 KiB batch) | `5381.01` | **`1.0109`** `[0.9801, 1.0332]` | 3/9 | `1.0816` | `1.0057` |

All Stage 2 arms missed the frozen `<= 0.980` gate on both `seq` and `w2`. Verdict: **SCOPED STOP** (no production change, no i9 dispatch).

---

## 4. Elimination vs Moving & Architectural Consequence

| Operation / Mechanism | Classification | Quantified Evidence |
|---|---|---|
| Law 2 top-level `LONG` terminal split (`L2`, `L2_KeepDict`) | **MOVED & REGRESSED (+3.5%..+4.0%)** | Eliminates only `1,495` top-level memo re-copies (`57.4 KiB`), while splitting `(word, c)` adds work across `1.71M` walk visits and skipping `Dictionary::contents` inflates visited `spelling` by `+64%`. |
| Law 6 selective `LONG >= 16 B` `out`-buffer `first_pos` (`L6`) | **MOVED TO L3 (+14.9%)** | Eliminates `append()` + `10.13 MB` `self.spelling` (`43.5 KiB/block` L1/L2-hot), but moves `147.7 MB` of `LONG` reads into `900 KiB` L3 `out` and adds `~112 KiB/block` `lazy_rules` copy + `168k` lazy expansions. |
| Per-step `TAG = 1<<31` check (`L0_4`) | **NEGLIGIBLE (~0.0%)** | Predicted not-taken 99.94% of steps (`16` hits per `114k` steps); removing it yields `1.0000×` CPU. |
| Local quantum decoupling (`QD_8_4K_A64_Q128`, 2 KiB stack batch) | **RECOVERED SPILLS BUT NET +1.0%** | Eliminates fused 8-lane register spilling (`1.0488 -> 1.0100`), proving zero-tape local decoupling cannot replicate whole-block tape separation (`sentinel-tour-paid` `0.913×`): retaining 8 slabs + chunk permute (`13.66 ms`) + tail shift (`8.33 ms`) + L1/L2 `edges`/slab eviction still loses to stock 4-lane `C` (`1.010×`). |

---

## 5. Reproduction

With pinned `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) and its `bzip2 -dc` expansion `wikidata.raw` (SHA-256 `3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`):

```sh
P=research/composition-probes/open-four-lane-shared-actions
# 1. Exact OpenCells structural census & stage split (x1)
python3 "$P/census.py" "$WIKI_BZ2" "$WIKI_RAW" 5
# 2. Stage 1 screen (C, L2, L6, L0_4, L0_8_2K, L0_8_4K)
python3 "$P/build_arms.py" screen "$WIKI_BZ2" "$WIKI_RAW" C,L2,L6,L0_4,L0_8_2K,L0_8_4K 7
# 3. Stage 1b QD rescue + L2_KeepDict ablation
OUT_TSV="$P/results/stage1b_qd_screen.tsv" REUSE_BUILT=1 \
  python3 "$P/build_arms.py" screen "$WIKI_BZ2" "$WIKI_RAW" C,QD_4_4K,QD_8_4K,QD_8_2K,QD_8_4K_A64,L2_KeepDict 7
# 4. Stage 2 9-round confirmation (seq, w2)
OUT_TSV="$P/results/stage2_confirm_seq_w2.tsv" REUSE_BUILT=1 \
  python3 "$P/build_arms.py" confirm "$WIKI_BZ2" "$WIKI_RAW" C,QD_8_4K_A64,QD_8_4K_A64_Q128 9 seq,w2
```
