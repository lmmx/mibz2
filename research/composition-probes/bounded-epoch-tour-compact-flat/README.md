# Bounded-Epoch Direct-to-`out` Touring, Variable-Width Packed Touring & Disjoint-Lifetime Shared-Arena Paged `u16` Touring × Selective-LONG Compact Flat Spelling

**Investigation:** `decoder-composition--bounded-epoch-tour-compact-flat`  
**Mechanism:** `epoch-direct-out-tour-selective-long-flat`  
**Base pin:** `origin/master` `4a099ad671c4f08ca6ab8c06fd35eaf7c1795347` (continuing preserved prototype `4a327771ec1e6b077b34280c8f324b43fb503606` from `preserve/20261212T163951Z-e16abd/bounded-epoch-tour-compact-flat`)  
**Safety & isolation:** `#![forbid(unsafe_code)]`; zero edits to repository `src/`, public APIs, or defaults. Every arm compiles as a dedicated compile-time-specialized binary (`-Copt-level=3 -Ccodegen-units=1 --cfg feature="pooled-division"`, zero runtime mode-switch tax) in `target/bounded-epoch-tour/`.  
**Corpus:** Pinned `wikidata.bz2` (`SHA-256 82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, `209,700,196 B`, reference raw `SHA-256 3f075e30f4f8c73414150655afbf57caa2647c7927e743fc0635b4912d65cdaf`), evaluated at `×4` resident (`1,724` blocks, `838,800,784 B`, ordered little-endian `u64` fold `2207528678264994632`).

## Verdict Summary (Frozen Decision Rules D1–D4)

1. **`CF_PT16S` (Selective-LONG Compact Flat + Disjoint-Lifetime Shared-Arena 64-Anchor 512B-Paged `u16` Tour) — DECISIVE PASS ON D3 & D4 CANDIDATE:**
   - **Beats unmodified stock `S` on 35/35 paired confirmation trials** (`5/5` on every route) by **`-9.9%` to `-12.1%` process CPU** (`CF_PT16S/S = 0.8792–0.9011`, timed ticks `0.8776–0.8983`), and **beats unbounded PR #3070/#3072 `FT` on every route by `-4.4%` to `-8.6%` CPU** (`CF_PT16S/FT = 0.914–0.956`).
   - **Cuts extra per-worker retained memory `5.0×` vs `FT`:** `FT` retains `2,168 KiB` (96 fragmented `Vec<u16>` tapes) + `512 KiB` (`spelling` with dead intermediates) = `+2,584 KiB/worker` above stock's `96 KiB` `spelling`. `CF_PT16S` exploits the disjoint lifetime of `induced_flat()` and `walk()`: `flat_scratch` (`512 KiB`, keeping `[0..256]` = `0..=255` permanently intact) is reused in-place from byte offset `256` as `PT16S`'s 64-anchor × 512 B paged `u16` arena, leaving only `4 KiB` of non-shared `next_page` metadata and exact stock `96 KiB` `spelling` (`+516 KiB/worker` total extra).
   - **Peak RSS (`VmHWM`) slashes `FT`'s bloat:** `seq` `1.0084×` (vs `FT` `1.0434×`), `bz_w3` `1.0265×` (vs `1.0540×`), **`bz_w8` `1.0146×`** (vs `1.0723×`), `bz_w8_2w` (`slots = 16`) `126.1 MiB` (`-8.8 MiB` below default `S @ 32 slots`), `pool_w3` `1.0168×` (vs `FT`'s `1.0875×`), and **`pool_w8` `1.0610×`** (vs `FT`'s `1.2101×`, saving **`-15.3 MiB`** at 8 workers while winning `5/5` on both CPU `0.8876×` and wall `0.9099×`).
   - **Why `CF_PT16S` beats both stock `S` and unbounded `FT`:** (a) Selective-LONG compaction (`CF`) achieves exact `276.0` mean `LONG` words/block parity with stock `C` (`39.2%` `LONG` dedup preserved vs `FT`'s `458.7`) while never writing dead intermediate DAG strings into `self.spelling`, shrinking mean live `spelling` to **`28.7 KiB`** (max `58.2 KiB`) — **`-32.3%` smaller than stock `C` (`42.4 KiB`, max `68.5 KiB`) and `4.8×` smaller than `FT` (`138.2 KiB`, max `306.1 KiB`)** — and eliminating `FLAT_LONG`'s extra trailing-byte copy; (b) `PT16S` preserves pure two-phase temporal separation without 96-`Vec` heap fragmentation and immediately reuses the `512 KiB` buffer just warmed in L2/L3/TLB by `induced_flat()`; (c) exact 2×2 factorial `(S, CF, PT16S, CF_PT16S)` proves super-additive synergy `I = (CF_PT16S/S)/((CF/S)(PT16S/S)) = 0.9320–0.9694` across all 7/7 routes.
   - `CFS_PT16S` (adding 1-probe `8 KiB` `short_ht` short-word dedup) restores `inline16` to exact stock `28 KiB` and wins `34/35` vs `S` (`0.8950–0.9399× S`), but trails `CF_PT16S` by `1–4%` CPU because pure 2-phase separation already absorbs `CF`'s `56 KiB` `inline16` without walk penalty, making short-word hashing pure overhead.

2. **D1 (Standalone Compact Flat Rescue on stock `lanes.rs`) — PARTIAL (`CF` rescues `Flat` from regression to consistent win, narrowly misses `<= 0.965` on `pool_w3`):**
   - Unlike raw `Flat` (`F/S = 0.993–1.029` regression in PR #3070/#3072), compacting ONLY live `LONG` words into L2-resident `28.7 KiB` mean / `96 KiB` cap `spelling` (`CF`) turns standalone `lanes.rs` into a consistent win: `seq` `0.9570` (`4/5`), `bz_w2` `0.9610` (`4/5`), `bz_w3` `0.9596` (`5/5`), `pool_w3` `0.9762` (`4/5`), `pool_w8` `0.9710` (`4/5`), `bz_w8` `0.9747` (`5/5`), with RSS `0.997–1.012×` on `w2/w3/seq`. `CFS` fails D1 (`seq` `1.0020`, `1/3` in Phase 0 screen).

3. **D2 (Bounded L1-Resident Zero-Tape Epoch Direct-to-`out` Tour `ET` / `CF_ET` / `CFS_ET`) — FAIL (SCOPED STOP):**
   - Cuts retained tour scratch `16×–23×` (`2,168 -> 92–134 KiB/worker`) and writes `0.00 MiB` heap tape with 100% byte-exact output across all edge/malformed and Wikidata `×4` tests.
   - **However, regresses CPU `+5.3%..+17.4%` across every route** (`seq` screen `ET/S = 1.1736`, `CF_ET/S = 1.0795`, `CFS_ET/S = 1.0934`; 5-round confirmation `CF_ET/S = 1.0526–1.0966`, **`0/35` wins**). Stage dissection (`diag.tsv`) locates the exact cause in `Walk`: `CF_ET` spends `1,735.3 ms` in `Walk` vs `CF_PT16S`'s `1,067.1 ms` (`+62.6%`) due to the two extra full-block `out` memory passes (in-place 4 KiB chunk cycle permutation + backward tail insertion) and repeated epoch L1/L2 thrashing between `edges` and `inline16`/`out`.

4. **Variable-Width 1B/2B Packed Paged Tour (`CF_PT`, `CFS_PT`, `CFS_PT224`) — FAIL (SCOPED STOP):**
   - Exact code-width census across all `106,270,324` visits shows **`81.6%` have `code < 128`** and `0.0%` lie in `128..223` (`<224% = 81.6%`), cutting tape bytes written by **`-40.8%`** (`202.69 -> 120.02 MiB/pass`).
   - **However, regresses CPU `+8.0%..+22.4%`** (`CF_PT/S = 1.0802`, `CFS_PT/S = 1.1095`, `CFS_PT224/S = 1.2242`, `0/9` wins in Phase 0 screen) from ~20M/pass unpredictable branch mispredictions (`code < PACK_CUT`) and loop-carried byte-offset dependencies in `spell()`. Fixed-stride `u16` (`PT16S`) avoids both penalties completely.

5. **Premise Reconsideration (Seat D `2026-12-12-1607-physical-issue.md`, #3173, #3183) & D4 Hardware Gate:**
   - **No physical i9 run is queued from this VM-only study** (per frozen rule D4).
   - Per Seat D (`2026-12-12-1607-physical-issue.md`) and our own `diag.tsv` (`bz_w8` serial `Scan = 324 ms` invariant while `Work` drops `2,581 -> 2,349 ms`), **do not propose `CF_PT16S` on serial-scanned `BzReader D10`**, where faster workers stall behind the single issuer.
   - Instead, `CF_PT16S` targets **parallel-scanned whole-block `decode_pooled` (`PSHL`)**, which removes the sole serial issuer (`Scan = 0 ms`, our best paid baseline at 151.92 ms / 5.52 GB/s per #3183) and preserves whole-block coarse delivery (avoiding `#3171`/`#3178`'s 184 ms fine-piece reader-fold penalty). The next justified physical experiment is a paired i9 `PSHL` vs `PSHL + CF_PT16S` comparison measuring wall time, RSS, and IMC DRAM traffic (testing whether the 64-anchor 512B-paged contiguous shared arena eliminates `FT`'s `+0.43..+0.55 GB/pass` DRAM traffic penalty).

## Pre-Timing Exactness Gate (`results/verify.tsv`)

All **16 compiled arms** (`S`, `C`, `FT`, `CF`, `CFS`, `ET`, `CF_ET`, `CFS_ET`, `CF_PT16`, `CFS_PT16`, `CF_PT`, `CFS_PT`, `CFS_PT224`, `PT16S`, `CF_PT16S`, `CFS_PT16S`) passed 100% before any timed scoring:
- **`test_edge` (16/16 arms):** `PASS test_edge: valid=11 damaged=45 (errs=45)` — byte-exact on empty, 1-byte, single-run, alternating, Fibonacci 500k, periodic mixed (levels 1 & 9, crossing 4 KiB slabs), doubling 880k, random 300k, all-256-byte, and multi-stream inputs, and exact `Ok/Err` parity on 45 truncated/corrupted/bit-flipped streams across `seq`, `bz_w2`, and `pool_w2`.
- **Full Wikidata `×4` byte parity (48/48 runs = `40.26 GB` checked byte-for-byte against independent `wikidata.raw`):** `838,800,784 B`, `1,724` blocks, fold `2207528678264994632`, `932/932` Open admissions, `0` Flat overflows, `0` fallback walks, `106,270,324` tour visits on every tour arm across `seq`, `bz_w2`, and `pool_w2`.

## Measured Results (`2-vCPU Xeon 2.30 GHz VM, AVX2, rustc 1.99.1, Wikidata ×4`)

### 1. Phase 0 Sequential Screen (`results/screen.tsv`, 13 arms, 3 balanced rounds, 39 trials)

| Arm | `ru_cpu_ms / S` (wins) | `ticks / S` (wins) | `RSS / S` | Tour Cap | Spell Cap | Flat Scratch | Inline16 Cap | Tape Written |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `S` (unmodified stock) | 1.0000 | 1.0000 | 1.0000 | 0 KiB | 0 KiB | 0 KiB | 0 KiB | 0 MiB |
| `C` (overlay control) | 1.0028 (1/3) | 1.0039 (1/3) | 1.0011 | 0 KiB | 96 KiB | 0 KiB | 28 KiB | 0 MiB |
| `FT` (PR #3072 ref) | 0.9513 (3/3) | 0.9459 (3/3) | 1.0432 | 2,167.8 KiB | 512 KiB | 0 KiB | 112 KiB | 202.69 MiB |
| `CF` (selective-LONG) | 0.9684 (3/3) | 0.9803 (3/3) | 1.0081 | 0 KiB | 96 KiB | 512.2 KiB | 56 KiB | 0 MiB |
| `CFS` (`CF` + short HT) | 1.0020 (1/3) | 1.0075 (1/3) | 1.0073 | 0 KiB | 96 KiB | 512.2 KiB | 28 KiB | 0 MiB |
| `ET` (zero-tape epoch) | 1.1736 (0/3) | 1.1457 (0/3) | 1.0043 | 92.7 KiB | 96 KiB | 0 KiB | 28 KiB | 0 MiB |
| `CF_ET` | 1.0795 (0/3) | 1.0811 (0/3) | 1.0083 | 92.7 KiB | 96 KiB | 512.2 KiB | 56 KiB | 0 MiB |
| `CFS_ET` | 1.0934 (0/3) | 1.1024 (0/3) | 1.0095 | 92.7 KiB | 96 KiB | 512.2 KiB | 28 KiB | 0 MiB |
| `CF_PT` (1B/2B cut=128) | 1.0802 (0/3) | 1.0927 (0/3) | 1.0106 | 518.0 KiB | 96 KiB | 512.2 KiB | 56 KiB | 120.02 MiB |
| `CFS_PT` (1B/2B cut=128) | 1.1095 (0/3) | 1.1102 (0/3) | 1.0102 | 518.0 KiB | 96 KiB | 512.2 KiB | 28 KiB | 120.02 MiB |
| `CFS_PT224` (cut=224) | 1.2242 (0/3) | 1.2355 (0/3) | 1.0125 | 518.0 KiB | 96 KiB | 512.2 KiB | 28 KiB | 120.02 MiB |
| `CF_PT16` (sep. paged16) | 0.9529 (3/3) | 0.9567 (3/3) | 1.0150 | 516.0 KiB | 96 KiB | 512.2 KiB | 56 KiB | 202.69 MiB |
| `CFS_PT16` (sep. paged16) | **0.9285** (3/3) | **0.9291** (3/3) | 1.0164 | 516.0 KiB | 96 KiB | 512.2 KiB | 28 KiB | 202.69 MiB |

### 2. Phase 1 & 2 Multi-Route Confirmation Grid (`results/observations.tsv`, 7 arms × 7 routes × 5 balanced rounds = 245 trials)

| Route | `S` CPU ms | `CF/S` CPU | `PT16S/S` CPU | `FT/S` CPU | `CF_ET/S` CPU | `CFS_PT16S/S` CPU | **`CF_PT16S/S` CPU (wins)** | Synergy $I$ (`CF×PT16S`) | `S` RSS MiB | `FT/S` RSS | **`CF_PT16S/S` RSS** | `CF_PT16S/S` Wall |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `seq` | 3475.2 | 0.9570 (4/5) | 0.9653 (5/5) | 0.9405 (5/5) | 1.0886 (0/5) | 0.9173 (5/5) | **0.8955** (5/5) | 0.9694 | 62.1 | 1.0434 | **1.0084** | 0.7291 (5/5) |
| `bz_w2` | 3561.3 | 0.9610 (4/5) | 0.9732 (5/5) | 0.9485 (5/5) | 1.0653 (0/5) | 0.9236 (5/5) | **0.8977** (5/5) | 0.9599 | 96.6 | 1.0347 | **1.0184** | 0.8521 (3/5) |
| `bz_w3` | 3619.2 | 0.9596 (5/5) | 0.9572 (5/5) | 0.9523 (5/5) | 1.0966 (0/5) | 0.9193 (5/5) | **0.8892** (5/5) | 0.9681 | 102.2 | 1.0540 | **1.0265** | 1.1945 (2/5) |
| `bz_w8` | 3768.3 | 0.9747 (5/5) | 0.9575 (5/5) | 0.9548 (5/5) | 1.0870 (0/5) | 0.9203 (5/5) | **0.8792** (5/5) | 0.9420 | 134.9 | 1.0723 | **1.0146** | 0.9453 (3/5) |
| `bz_w8_2w` | 3752.3 | 0.9974 (4/5) | 0.9693 (5/5) | 0.9597 (5/5) | 1.0927 (0/5) | 0.9345 (4/5) | **0.9011** (5/5) | 0.9320 | 120.2 | 1.1205 | **1.0493** | 0.9278 (4/5) |
| `pool_w3` | 3673.7 | 0.9762 (4/5) | 0.9691 (5/5) | 0.9742 (5/5) | 1.0896 (0/5) | 0.9399 (5/5) | **0.8907** (5/5) | 0.9415 | 75.0 | 1.0875 | **1.0168** | 0.9071 (4/5) |
| `pool_w8` | 3909.9 | 0.9710 (4/5) | 0.9719 (4/5) | 0.9280 (5/5) | 1.0526 (0/5) | 0.8950 (5/5) | **0.8876** (5/5) | 0.9405 | 102.6 | 1.2101 | **1.0610** | **0.9099** (5/5) |

### 3. Dictionary & Stage Dissection (`results/diag.tsv`)

| Route | Arm | CPU ms | Scan ms | Work ms | Induce ms | Walk ms | Max Codes | Mean Codes | Mean Long | Max Spell | Mean Spell | `<128`% |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `seq` | `C` | 3465.4 | 0.0 | 0.0 | 874.7 | 1311.5 | 1,712 | 1,058.7 | 276.0 | 68.5 KiB | 42.4 KiB | 81.6% |
| `seq` | `FT` | 3161.0 | 0.0 | 0.0 | 538.4 | 893.6 | 3,891 | 1,839.1 | 458.7 | 306.1 KiB | 138.2 KiB | 81.6% |
| `seq` | `CF` | 3210.0 | 0.0 | 0.0 | 456.1 | 863.5 | 3,541 | 1,656.5 | 276.0 | 58.2 KiB | 28.7 KiB | 81.6% |
| `seq` | `CF_ET` | 3610.5 | 0.0 | 0.0 | 683.4 | 1735.3 | 3,541 | 1,656.5 | 276.0 | 58.2 KiB | 28.7 KiB | 81.6% |
| `seq` | `CF_PT16S` | 3151.0 | 0.0 | 0.0 | 675.2 | 1067.1 | 3,541 | 1,656.5 | 276.0 | 58.2 KiB | 28.7 KiB | 81.6% |
| `bz_w8` | `C` / `FT` / `CF_PT16S` | 3915 / 3657 / 3581 | 368 / 326 / 324 | 2581 / 2388 / 2349 | 1830 / 1358 / 1202 | 5202 / 3800 / 4891 | 1712 / 3891 / 3541 | — | 276 / 459 / 276 | 69 / 306 / 58 | 42 / 138 / 29 | 81.6% |
| `pool_w8` | `C` / `FT` / `CF_PT16S` | 3984 / 3713 / 3614 | 0 / 0 / 0 | 2948 / 2761 / 2677 | 2799 / 2257 / 2233 | 4419 / 4961 / 4472 | 1712 / 3891 / 3541 | — | 276 / 459 / 276 | 69 / 306 / 58 | 42 / 138 / 29 | 81.6% |

*(Pilot 9-arm round `results/observations_pilot_r1.tsv` also retained unmodified with `pool_w1`, `pool_w2`, `bz_w1`, `CFS`, `CFS_PT16` comparisons.)*

## Reproduction

```sh
P=research/composition-probes/bounded-epoch-tour-compact-flat
python3 "$P/build.py" --edge S C FT CF CFS ET CF_ET CFS_ET CF_PT16 CFS_PT16 CF_PT CFS_PT CFS_PT224 PT16S CF_PT16S CFS_PT16S
python3 "$P/run_grid.py" verify S C FT CF CFS ET CF_ET CFS_ET CF_PT16 CFS_PT16 CF_PT CFS_PT CFS_PT224 PT16S CF_PT16S CFS_PT16S
python3 "$P/run_grid.py" screen S C FT CF CFS ET CF_ET CFS_ET CF_PT16 CFS_PT16 CF_PT CFS_PT CFS_PT224
for r in 1 2 3 4 5; do python3 "$P/run_grid.py" confirm_round "$r"; done
python3 "$P/build.py" --diag C FT CF CF_ET CF_PT16S
python3 "$P/analyze.py" "$P/results/observations.tsv"
```
