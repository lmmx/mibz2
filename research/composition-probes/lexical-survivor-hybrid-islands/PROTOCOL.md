# Protocol: `decoder-composition--lexical-survivor-hybrid-islands`

- **Investigation ID:** `decoder-composition--lexical-survivor-hybrid-islands`
- **Programme:** `decoder-composition`
- **Mechanisms:** `lexical-uorder-survivor-mask-acquisition`, `compact-selective-hybrid-island-representation`
- **Base pin:** `origin/master` `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e`
- **Branch / Checkpoint:** `research/lexical-survivor-hybrid-islands`
- **Draws on (provenance only):**
  - `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:research/composition-probes/island-loans-i9` (PR #3053, readback #3090)
  - `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:research/composition-probes/loan-residency` (PR #3101)
  - `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:docs/journal/2026-12-08-exchange/interventions/2026-12-12-1514-inverse-lexical.md`
  - `6d091fe6e5d92ec7cc954ee69b006f8a70a4cd9e:docs/journal/2026-12-08-exchange/interventions/2026-12-12-1536-inverse-survivors.md`
- **Status:** FROZEN before any timing data collection.

## 1. Research Questions

The physical i9 diagnostic (`island-loans-i9`, #3053/#3090) established a lower supplied-evaluation destination (`P`: 44.18 ms grouped 9W; exploratory `C`: 28.89 ms single 9W at 0.4515 GB IMC traffic for 838.8 MB output; `F`: 26.21 ms 5W), while `loan-residency` (#3101) showed that `P`'s 9-worker grouped rotation exceeds 20 MiB L3 on **915/916** windows (median 21.91 MB) specifically because the supplied programme adds **301.33 MB** (`156.4 MB` source pool + `144.4 MB` 4-byte 32B-split commands + `0.4 MB` count stops), and dense reference preparation takes `2.88 s` on a single copy.

This investigation tests four concrete, disjoint constructive questions on an executable `#![forbid(unsafe_code)]` Rust crate with a complete acquisition-to-delivery cost ledger:

1. **Unlabelled Survivor-Mask Rendezvous & Iterative Run-of-Edges Closure (`1536-inverse-survivors` open question):**
   Can Persistent III's unlabelled prefix-XOR survivor mask (`<= 133.6 KiB` packed bitset + 512-row popcount directory) feed its Round-1 translated edge runs directly into a Round-2 contraction **without** materialising the dense $m$-entry `edge` array? What is the exact run-fragmentation ratio, probe count, and wall/CPU cost across `h ∈ {1, 2, 4, 8, 16}` on all 431 Wikidata blocks?
2. **Paid Zero-HashMap Lexical `U`-Order Naming (`1514-inverse-lexical` open question):**
   Can zero-HashMap lexical `U`-order naming (`last[len]` + byte equality + two-monotone-stack prefix coverage) be paid directly on top of already-sorted `Open`-style bands without dense LF or `HashMap` interning? Which acquisition obligations actually disappear versus merely move?
3. **Compact Alternative Island Representations & 20 MiB L3 Rotation Residency (`loan-residency` #3101):**
   Across a selective `(h, min)` Pareto grid (`h ∈ {4, 8, 16, 32, 64}`, `min ∈ {8, 16, 32}`) and two compact representations that preserve 32-byte burst + sparse-count evaluation without building the 301.3 MB supplied programme:
   - `R_StreamLit`: monotonic literal stream (zero literal offsets) + whole-span wide-ref commands (one command per entire wide excursion, no 32B command splitting) + L2-hot per-block wide dictionary + sparse count stops;
   - `R_InOut_Donor`: same streaming literals + whole-span commands, with **zero separate wide-spell pool** — RLE1-clean wide excursions are inlined at first occurrence into `out` and back-copied directly from already-written `out[donor_pos[id]..]` via a tiny L1-hot `donor_pos` table (while count-touching excursions stay literal for exactness);
   can we cut the ×4 supplied programme by `>= 35%`, pull 9-worker grouped `P` rotation residency strictly below 20 MiB (`0/916` windows over 20 MiB under `#3101`'s exact logical charge), and preserve or improve evaluation CPU?
4. **Hybrid Open-for-Irregular / Island-for-High-Reuse Routing & Complete Cost Ledger:**
   Using a pre-inversion block statistic (`runs/n` and `n`) frozen strictly on training windows `w00..w03` and scored on held-out windows `w04..w11`, does content-adaptive hybrid routing (paid `OpenCells` for irregular/small/low-reuse blocks, compact island evaluation for high-reuse blocks) beat both pure arms on a complete acquisition-to-delivery cost ledger (MTF/runs -> construct -> evaluate + RLE1 + CRC + ordered fold) and pass synthetic guards (`text`, `random`, `runs`)?

## 2. Scope, Safety, and Hardware Honesty

- **Zero production or queue edits:** No edits to root `src/`, root `Cargo.toml`, `Cargo.lock`, `bench/workstation-queue.txt`, or `frontier/atlas/catalog.json`. All code lives in `research/composition-probes/lexical-survivor-hybrid-islands/`.
- **Memory safety:** `#![forbid(unsafe_code)]` across the entire probe crate. Calls only safe public APIs of the root `mibz2` crate (`read_item`, `mtf::mtf`, `runs::Runs`, `OpenCells`, `rle::unrle`, `crc::crc32`).
- **Hardware scope:** All timings run on this **2-vCPU virtualised Xeon 2.30 GHz Linux VM** (`rustc 1.99.1`, `--release --locked`). Every timed cell reports BOTH elapsed wall time (`Instant`) and steal-free CPU time (from `/proc/self/schedstat` nanosecond `sum_exec_runtime` and `run_delay`, verified available on this host, zero `unsafe`). **VM timings are mechanistic screens, never physical Core i9-10900K wall claims.** No i9 queue entry is authorised by this protocol.

## 3. Inputs & Exactness Contract (Pre-Timing Gate)

- **Primary corpus:** Pinned `corpora/wikidata.bz2` rebuilt from `origin/bench-data` (`windows/wikidata-20261019/w00..w11.bin`), verified SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915` (`11,854,933` compressed bytes, `431` blocks, `209,700,196` decoded bytes, `209,706,557` pre-RLE1 bytes, `12` streams).
  - Training split for hybrid router threshold freeze: windows `w00..w03` (first `152` blocks).
  - Held-out evaluation split: windows `w04..w11` (remaining `279` blocks).
  - Full-stream totals reported across all `431` blocks (and ×4 logical equivalents matching `#3053`/`#3101`).
- **Synthetic adversarial & guard suite (unit tests + exactness pass):**
  1. Single-byte block (`n=1`), two-byte block, all-same-byte block (`n=500`, periodic `k=1` with dense RLE1 runs).
  2. Periodic multi-symbol blocks (`"abcabc..."`, `"aaaa\x00aaaa\x00..."`, `"aaaa\xffaaaa\x01..."`).
  3. Overlapping RLE1 conflict chains (`aaaaa` + counts, `aaaabbbb` + counts, run starting at `n-4` / `n-5`).
  4. Count-inside-wide-excursion witness (verifying `R_InOut_Donor` never corrupts a reused donor when an RLE1 count lies inside or adjacent to a wide excursion).
  5. High-entropy pseudorandom guard (`256 KiB` LCG/xorshift compressed with bzip2-level-9) and structured text guard (`256 KiB` Rust source).
- **Exactness requirement:** Every executable arm MUST match `mibz2` / `bzip2` **byte-for-byte** on all 431 Wikidata blocks (including exact per-block CRC-32, all 12 combined stream CRCs, total length `209,700,196`, and exact ×4 wrapping little-endian `u64` fold `2207528678264994632`) and on 100% of synthetic cases before any timing is accepted. Any mismatch aborts the run.

## 4. Controls, Metrics, and Complete Cost Ledger

- **Controls:**
  - `B0_Open_Shipped`: Paid `mibz2` (`mtf` -> `OpenCells` / `LazyCells` -> `unrle` -> `crc32` -> ordered `fold`), timed per stage and end-to-end (plus separate `read_item` Huffman scan time for full compressed-to-delivered context).
  - `B1_Island_Ref`: Exact port of `island-loans-i9` (`Lap` dense LF -> `HashMap` `Tape(h=8, min=8)` -> `Cursor::classify` -> `Cursor::attach` -> `Cursor::direct` -> `crc32` -> ordered `fold`), timed both supplied-only and full acquisition-to-delivery.
- **Complete Acquisition-to-Delivery Cost Ledger (per arm, 5 interleaved shuffled rounds after 1 warm round):**
  1. Stage wall ms & steal-free CPU ms (`schedstat` ns): `(a) Entropy/MTF` (shared context), `(b) Construction / Acquisition`, `(c) Sparse-count acquisition / classification`, `(d) Evaluation + RLE1 + CRC + ordered fold`, `(e) Total post-MTF (b+c+d)`.
  2. Logical programme & working-set bytes (×1 and ×4): literal pool, wide-spell pool, commands, stops, donor/auxiliary tables, peak scratch.
  3. Exact `loan-residency` (#3101) 9-worker grouped `P` rotation residency census (`933` groups on ×4, `916` 18-group rotations): median B, max B, and windows exceeding `20 MiB` (`20,971,520 B`).

## 5. Frozen Decision Rules

- **D1 (`T1A_Survivor_Rendezvous` — Iterative Survivor-Mask Closure):**
  - **PASS** iff Round-2 run-of-edges contraction (without writing an $m$-entry array) reduces surviving transitions by `>= 25%` with Round-2 mean run width `>= 4.0` AND Round-1+Round-2 total CPU `< 1.0x` `B0_Open_Shipped` construction.
  - Otherwise record exact scoped **OBSTRUCTION** (`SURVIVOR-RUN-SHATTER` if Round-2 mean run width `< 4.0` or transition reduction `< 25%`, or `SURVIVOR-COST-FLOOR` if work merely moves).
- **D2 (`T1B_LexU_Paid` — Paid Zero-HashMap Lexical `U`-Order Acquisition):**
  - **PASS** iff paid `T1B_LexU_Paid` full post-MTF CPU beats `B0_Open_Shipped` (`< 0.95x`) OR reduces `B1_Island_Ref` acquisition CPU by `>= 5.0x` while keeping total post-MTF CPU `<= 1.20x` `B0_Open_Shipped`.
  - Otherwise record **OBSTRUCTION (`LEXU-ACQUISITION-BARRIER`)** with exact millisecond attribution of every remaining obligation (induction, naming, order recovery, count sites, evaluation).
- **D3 (`T2B_Compact_Reps` — 20 MiB L3 Residency & Compact Programme):**
  - **PASS** iff `R_StreamLit` or `R_InOut_Donor` reduces ×4 supplied programme bytes by `>= 35%` (`<= 195 MB` vs `301.33 MB`), reduces 9-worker grouped `P` rotation windows over `20 MiB` from `915/916` to **`0/916`**, AND keeps supplied evaluation+CRC+fold CPU `<= 1.05x` `B1_Island_Ref` (on all 431 blocks, 5 interleaved rounds).
  - Otherwise record exact trade-off / obstruction (`COMPACT-EVAL-TAX` or `RESIDENCY-MISS`).
- **D4 (`R_Hybrid_Open_Island` — Content-Adaptive Hybrid Routing):**
  - Freeze routing rule on `w00..w03` only; score on held-out `w04..w11` + synthetic guards.
  - **PASS** iff on held-out `w04..w11`, hybrid total post-MTF CPU beats BOTH pure `B0_Open_Shipped` (`< 0.98x`) and pure island acquisition (`< 0.98x`) while keeping synthetic `random`/`text` guards `<= 1.05x` `B0_Open_Shipped`.
  - Otherwise record exact negative/nuanced result (`HYBRID-DOMINATED-BY-OPEN` or `HYBRID-SUPPLIED-ONLY`).

## 6. Finite Budget

- One standalone crate, one exactness & census pass, one frozen 5-round interleaved timing grid on all 431 Wikidata blocks (plus optional targeted rescue variant if a clear bottleneck appears, logged append-only under the same protocol). Total runtime budget: `<= 45` minutes wall; depart cleanly well before the `18:40:59Z` custody deadline.
