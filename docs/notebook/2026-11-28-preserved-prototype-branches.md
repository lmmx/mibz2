# Preserved Local Prototype Branches on `origin` (Durable Handoff Catalog)

**Date:** 2026-11-28  
**Master at preservation:** `d7f1e388` (`v0.5.19`)  
**Scope:** Durable remote preservation of 19 previously local-only prototype branches (14 parked pre-builds from the 28 November session plus 5 additional active-claim prototype branches identified during the full worktree audit). None of these pushes modify `master`, alter any frozen verdict (`RULES C2`), open premature PRs, or bypass any hold, review, or hardware-adoption gate. Every branch was pushed without `--force` and verified with `git ls-remote --heads origin` to match its exact 40-character commit SHA.

---

## 1. Summary Table (All 19 Verified Remote Branches)

| # | Remote Branch (`origin/...`) | Exact HEAD SHA | Merge Base | Commits | Existing Claim | Status |
|---|---|---|---|---:|---|---|
| 1 | `build/promote-forward-anchor-lanes` | `a79d3b886ad2a3abd1b7903f951c8a2b83332b6c` | `c3b8f708314f` | 1 | `forward-emission-promote-decision` | `blocked` (P1, `needs_louis`) |
| 2 | `build/input-window-rss-trim` | `d72a1b9635a583aaeab97ec08ba6d032bd34dd06` | `b4135e21aa41` | 1 | `input-window-rss-trim` | `idea` (P2) |
| 3 | `explore/seg-scratch-rss` | `02dd5b954023b06c8f834142f3f694f2e8b366ea` | `b4135e21aa41` | 1 | `segmented-scratch-rss-trim` | `idea` (P2) |
| 4 | `build/aarch64-neon-pmull` | `ba4afe199273ca430314753d2c3c3232460ff385` | `44c31e134348` | 1 | `aarch64-neon-pmull-kernels` | `idea` (P2) |
| 5 | `build/scanner-post-a3-direct-u8` | `fe95e11e24a0d2305d1c503a98e782dbd97d3535` | `60db33374e26` | 5 | `scanner-post-a3-direct-u8-avx2` | `idea` (P2; supersedes `#1475` lost-build note) |
| 6 | `build/u8-syms-handover` | `ffac2b97433ee264301b5fb4b92f7b41a9a9bde7` | `60db33374e26` | 1 | `u8-syms-handover-build` | `idea` (P2; recovers `ffac2b97` noted missing in `#1475`) |
| 7 | `build/a6b-post1328-residual` | `7ff8ce27f53b90544fd18287ed0fdbdfbc04597c` | `c8f76d63567a` | 3 | `a6b-post1328-fast-build` | `idea` (P2) |
| 8 | `build/default-a5a6a-fast` | `b1299350c8e32fe8c954e66f71d3a2e86aeb655b` | `a5b51da269c1` | 2 | `default-a5a6a-fast-build` | `idea` (P2) |
| 9 | `build/mtf-fold-full-f8` | `16f37aa2596273911d02219ad9d8da6da78c8fb8` | `60db33374e26` | 1 | `mtf-fold-streaming-admission` / `mtf-fold-run` / `fold-a5a6a-fast-pass1-pass2` | `idea` / `blocked` (P2) |
| 10 | `build/low-thread-open-on-1312` | `34930ba79d3ff8e361137308dc8475a67f7647bd` | `701366e11f88` | 1 | `low-thread-open-unification` | `idea` (P3) |
| 11 | `build/scanner-adaptive-seam-composed` | `d6552b296add362efdeee53d5e4ba595db29acc2` | `540fb14282fe` | 1 | `scanner-adaptive-seam-composed` | `idea` (P2) |
| 12 | `explore/runt-window` | `0d2cf1896cf9883ecb6b4d0621291715ec49e9f5` | `3c7212bb56a7` | 1 | `runt-exempt-window-rows` | `idea` (P3) |
| 13 | `chore/remove-lapsed-research-features` | `23ed42bccf11b012ef48dbb85cf9850319c95020` | `07a1b1d09f8a` | 1 | `release-0-5-19` (§3.3 follow-up) | `open` (P1, follow-up chore) |
| 14 | `ops/frontier-hardening` | `667eb508b1a9bae83c74104c5d6668dbd3717b19` | `16cf96ff3b1b` | 4 | `frontier-damage-hardening` / `frontier-cold-loop-fixes` | `idea` (P2) |
| 15 | `build/rle1-2load-filter` | `e82a77859b8d6574a83a13eefcc6aa15c8dd30b7` | `63cfc92415b5` | 1 | `rle1-2load-filter-build` | `idea` (P2) |
| 16 | `build/sysfs-cache-and-zero-copy-slice` | `d00cad45190cb5443341485c2b96ad00c4436b57` | `c20bd7376426` | 1 | `parallel-decoder-pool-and-sysfs-cache` | `idea` (P2, `needs_louis`) |
| 17 | `build/allocator-fixed-threshold-buffers` | `965087bc47ce351968e12fbbff5f7b79289bf088` | `555c21c1bae2` | 1 | `allocator-fixed-threshold-buffers` | `idea` (P3) |
| 18 | `build/scanner-two-lane-interleave` | `82ddf946611b7eb6f1963ab4f6542eb7f03af598` | `dcda47f6c5b9` | 1 | `scanner-two-lane-interleave` | `idea` (P2) |
| 19 | `build/fold-a5a6a-fast-pass1-pass2` | `4fe4f865e128dc104d39d5e1c94c6a2b6c8b8a00` | `c11df034f683` | 1 | `fold-a5a6a-fast-pass1-pass2` | `idea` (P2) |

---

## 2. Detailed Provenance, Evidence, and Next Legitimate Action

### 1. `build/promote-forward-anchor-lanes` (`a79d3b886ad2a3abd1b7903f951c8a2b83332b6c`)
- **Claim:** `frontier/claims/forward-emission-promote-decision.toml` (`blocked`, `needs_louis`, P1).
- **Files:** `Cargo.toml`, `src/open.rs`, `src/open/lanes.rs`, `frontier/DECODER.md`, `frontier/surface.tsv` (`+17 / -23`).
- **Evidence:** Turnkey default promotion of `#1312`'s bounded-slab 4-lane forward walk (`#![forbid(unsafe_code)]`, `<= 80 KiB/worker` `Arena`). Locally verified with 10/10 clippy matrices, 6/6 Miri tests, 70/70 integration tests, and 28/28 corpus parity; physical i9 bundle `22f2d7d6` passed 10/11 C6 clauses (`-12.3%` 1W, `-12.7%` 6W, `-8.13%` 8W, `-8.25%` 10W, `-8.68%` 12W; 12/12 guard cells clean; sole miss was sub-quantum `+868 KiB > +512 KiB` median on 3-thread `mibz2-workers-lazy -t 1`).
- **Next legitimate action:** Do not open or merge until the owner resolves `forward-emission-promote-decision` (`needs_louis`). On Option 1 approval, rebase onto current `master` and open the promotion PR under ordinary exact-head CI gates; on Option 2, run the fresh calibrated i9 C6 adoption run first.

### 2. `build/input-window-rss-trim` (`d72a1b9635a583aaeab97ec08ba6d032bd34dd06`)
- **Claim:** `frontier/claims/input-window-rss-trim.toml` (`idea`, P2).
- **Files:** `src/read.rs`, `src/parallel.rs`, `src/stream.rs`, `src/trace.rs` (`+211 / -8`, zero new `unsafe`).
- **Evidence:** Recorded in `docs/notebook/2026-11-28-input-window-rss-trim-preview.md` (`#1439`). `cargo fmt`, 3-matrix clippy, `215/215` unit tests, `73/73` integration tests, `8/8` Miri (default + AVX2), `168/168` `AB_SHA256=1` C `libbzip2` parity. Cuts `wikidata-x4` peak `VmHWM` `-61%` (`0.386x`, `-21.9 MiB`) at 1T and `-28..-30%` (`0.703-0.729x`, `-20..-21 MiB`) at 8T across all 12/12 matrix × thread cells with `0/84` CPU regressions.
- **Next legitimate action:** Once `plan-schedule-and-lazy-threshold` (`#1282`) settles on `src/parallel.rs`, admit `input-window-rss-trim` to `open`, claim atomically, rebase `d72a1b96` onto `master`, and qualify under `PERFORMANCE-POLICY.md` §2 (primary memory-gain route, ordinary CI paired bench).

### 3. `explore/seg-scratch-rss` (`02dd5b954023b06c8f834142f3f694f2e8b366ea`)
- **Claim:** `frontier/claims/segmented-scratch-rss-trim.toml` (`idea`, P2).
- **Files:** `src/bwt.rs`, `src/coop.rs`, `src/parallel.rs`, `src/runs.rs`, `src/trace.rs` (`+605 / -316`, net `-26` `unsafe` lines).
- **Evidence:** Recorded in `docs/notebook/2026-11-28-segmented-scratch-rss-dissection.md` (`#1433`). Flat `512 B` chunked arena (`-3.64 MiB/w`, `-76.3%` `SegScratch`) + level-9 `MAX_TT_CAP = 900_008`. Verified with 4-feature clippy, `4/4` Miri (`0 UB`, incl. multi-threaded `coop` race detector and exact `511`/`512` boundaries), `56/56` `AB_SHA256=1` parity, cutting steady-state `8W` RSS `-15.3%..-19.6%` (`-15.8..-21.0 MiB`) on `text-x4`/`records-x4`/`random-x4` and `-18.6%` (`-12.7 MiB`) on `pattern/8W`.
- **Next legitimate action:** Admit `segmented-scratch-rss-trim` when `src/bwt.rs` and `src/parallel.rs` are free (coordinates cleanly with `segmented-fused-postwalk-powered` via `for_each_chunk_rev`), claim atomically, rebase `02dd5b95`, and run B5 review + paired CI qualification.

### 4. `build/aarch64-neon-pmull` (`ba4afe199273ca430314753d2c3c3232460ff385`)
- **Claim:** `frontier/claims/aarch64-neon-pmull-kernels.toml` (`idea`, P2).
- **Files:** `src/lib.rs`, `src/crc.rs`, `src/mtf.rs`, `src/runs.rs`, `src/rle.rs`, `src/parallel.rs`, `tests/kernels.rs` (`+932 / -10`, zero `x86_64` codegen change).
- **Evidence:** Recorded in `docs/notebook/2026-11-28-aarch64-neon-pmull-design.md` (`#1421`). Cross-compiled with `aarch64-unknown-linux-gnu` (`0` clippy warnings on `--lib --tests --bins`), `objdump` hot-loop audit (`29 insns/64 B` PMULL CRC, `2 tbl` MTF/runs), `qemu-aarch64` full tests + `20/20` `AB_SHA256=1` parity across all 7 corpora.
- **Next legitimate action:** Admit `aarch64-neon-pmull-kernels` once `src/crc.rs`/`src/rle.rs`/`src/mtf.rs` are unheld, claim atomically, rebase `ba4afe19`, obtain independent B5 review of all NEON/`PMULL` `unsafe` blocks, and measure paired native `aarch64` throughput (`macos-15` Apple Silicon / `ubuntu-24.04-arm`).

### 5. `build/scanner-post-a3-direct-u8` (`fe95e11e24a0d2305d1c503a98e782dbd97d3535`)
- **Claim:** `frontier/claims/scanner-post-a3-direct-u8-avx2.toml` (`idea`, P2). **Supersedes `#1475`'s lost-build note:** all 5 commits (`02fe4c90..fe95e11e`) are now live on `origin/build/scanner-post-a3-direct-u8`.
- **Files:** 23 files (`+6,751 / -339`, stacked on `#1343` + `u8-syms-handover`, includes `bench/scanner_post_a3_i9.py` + `bench/test_scanner_post_a3_i9.py`).
- **Evidence:** Recorded in `docs/notebook/2026-11-28-explore-post-a3-u8-scanner.md` (`#1377`) and `docs/notebook/2026-11-28-post-a3-u8-composed-e2e-preview.md` (`#1403`). `G3_ptr_sub` cuts `wikidata-x4` `mibz2-scan` `-6.76%..-7.37%` `JCC-32B` (`random-x4` `-11.03%`, `records-x4` `-9.22%`, `2,282` insns, `0 vzeroupper`, `5/5` default+AVX2 Miri PASS, `92/92` parity, `13/13` recipe tests).
- **Next legitimate action:** Sequenced strictly after `#1343` (`scanner-a3-k3-pipe-u8`) and `u8-syms-handover-build` qualify. Admit, claim, rebase onto their landed heads, undergo independent B5/C6 review (evaluating `G1_safe_sub` vs `G3_ptr_sub`), and run the frozen i9 recipe.

### 6. `build/u8-syms-handover` (`ffac2b97433ee264301b5fb4b92f7b41a9a9bde7`)
- **Claim:** `frontier/claims/u8-syms-handover-build.toml` (`idea`, P2). **Recovers `ffac2b97`** previously noted missing from `origin` in `#1475`.
- **Files:** 20 files (`+3,964 / -149`, includes `src/block.rs`, `src/open.rs`, `src/runs.rs`, `bench/u8_syms_i9.py`, `docs/journal/2026-11-28-u8-syms-handover/registration.md`).
- **Evidence:** Compact `u8` + sparse `pos256` `SymBuf` symbol handover (`-50%` handover traffic, `4/4` AVX2 Miri clean, `56/56` parity, live `--smoke` pass).
- **Next legitimate action:** Sequenced after `#1343` (`scanner-a3-k3-pipe-u8`) finishes on `src/block.rs`. Admit, claim, rebase `ffac2b97` onto post-`#1343` `master`, undergo independent B5/C6 review, and run the frozen i9 adoption recipe.

### 7. `build/a6b-post1328-residual` (`7ff8ce27f53b90544fd18287ed0fdbdfbc04597c`)
- **Claim:** `frontier/claims/a6b-post1328-fast-build.toml` (`idea`, P2).
- **Files:** 12 files (`+3,793 / -59`, stacked on `#1328`, includes `bench/a6b_post1328_i9.py`, `bench/test_a6b_post1328_i9.py`).
- **Evidence:** Recorded in `docs/notebook/2026-11-28-post-1328-a6b-dict-dissection.md` (`#1379`). `#![forbid(unsafe_code)]`, `0 B` extra RSS; cuts `dict_aos` `-32.5%` (`646 -> 291` insns, `0` BC), isolated `A6b` `-15.7%`, `4W/8W JCC` E2E `-2.42%/-1.87%`; `4/4 + 3/3` Miri PASS, `56/56` parity, `14/14` C6 recipe tests, live `--smoke` PASS.
- **Next legitimate action:** Sequenced after `#1328` (`a6b-zero-rss-endpoint-build`) qualifies on `src/open/endpoint.rs`. Admit, claim, rebase `7ff8ce27` onto `#1328`, complete independent C6 review, and run on physical i9.

### 8. `build/default-a5a6a-fast` (`b1299350c8e32fe8c954e66f71d3a2e86aeb655b`)
- **Claim:** `frontier/claims/default-a5a6a-fast-build.toml` (`idea`, P2).
- **Files:** 9 files (`+1,909 / -28`, includes `src/open.rs`, `bench/default_a5a6a_i9.py`, `docs/journal/2026-11-28-default-a5a6a-fast/registration.md`).
- **Evidence:** Zero new `unsafe` lazy `thin[a]` + `Slot8` Pass 1/Pass 2 redesign on default `OpenCells` (`-7.3..-10.0%` CPU on `wikidata`), with frozen C6 i9 registration and recipe tests.
- **Next legitimate action:** Admit once `src/open.rs` is free (coordinates with `#1328` and `#1395`), claim, rebase `b1299350`, run independent C6 review, and queue the i9 recipe.

### 9. `build/mtf-fold-full-f8` (`16f37aa2596273911d02219ad9d8da6da78c8fb8`)
- **Claim:** `frontier/claims/mtf-fold-streaming-admission.toml` (`idea`, P2), `frontier/claims/mtf-fold-run.toml` (`blocked`, P2), `frontier/claims/fold-a5a6a-fast-pass1-pass2.toml` (`idea`, P2).
- **Files:** 13 files (`+2,974 / -305`, includes `src/bwt.rs`, `src/open.rs`, `src/runs/fold.rs`, `bench/mtf_fold_i9.py`, `docs/journal/2026-11-28-mtf-fold-f8-i9/registration.md`).
- **Evidence:** Composes streaming admission + `F8` Pass 1/2 + `bitmap_prescan_bmi2` + lazy `thin[a]` on `#1312` (`16/16` Miri clean, `-7.5..-8.1%` on `#1312`).
- **Next legitimate action:** Sequenced after `forward-emission-promote-decision` (`#1395`) settles default `OpenCells`. Rebase onto promoted `#1312`, complete independent B5/C6 review, and evaluate against `default-a5a6a-fast` (`b1299350`) before spending an i9 slot.

### 10. `build/low-thread-open-on-1312` (`34930ba79d3ff8e361137308dc8475a67f7647bd`)
- **Claim:** `frontier/claims/low-thread-open-unification.toml` (`idea`, P3).
- **Files:** 8 files (`+1,281 / -149`, includes `src/lib.rs`, `src/parallel.rs`, `src/read.rs`, `bench/low_thread_open_i9.py`, `docs/journal/2026-11-28-low-thread-open-unification/registration.md`).
- **Evidence:** Recorded in `#1393` (`67455f27`). Unifies `t = 1..3` onto `OpenCells` (`-18.8..-28.9%` CPU & `-44..-52%` RSS on `#1312`, `-28.9..-34.2%` composed, `0/21` guard regressions, `12/12` C6 recipe tests; enables retiring `5,154 LOC` across 11 `src/cells*.rs` files).
- **Next legitimate action:** Sequenced after `#1282` (`plan-schedule-and-lazy-threshold`) and `#1395` (`forward-emission-promote-decision`). Admit, claim, rebase `34930ba7`, undergo independent C6 review, and run the i9 recipe.

### 11. `build/scanner-adaptive-seam-composed` (`d6552b296add362efdeee53d5e4ba595db29acc2`)
- **Claim:** `frontier/claims/scanner-adaptive-seam-composed.toml` (`idea`, P2).
- **Files:** 9 files (`+2,287 / -101`, includes `src/parallel.rs`, `src/stream.rs`, `bench/scanner_adaptive_seam_composed.py`, `docs/journal/2026-11-28-scanner-adaptive-seam-composed/registration.md`).
- **Evidence:** Ports `#1144`'s adaptive lookahead + one-shot seam window with `free_in = 1` spare cap onto post-`#1312` decoder with C6 i9 registration and tests.
- **Next legitimate action:** Sequenced after `#1395` (where 8W Wikidata becomes scanner-bound) and `#1282`/`input-window-rss-trim` on `src/parallel.rs`/`src/stream.rs`. Rebase, run independent C6 review, and test on i9.

### 12. `explore/runt-window` (`0d2cf1896cf9883ecb6b4d0621291715ec49e9f5`)
- **Claim:** `frontier/claims/runt-exempt-window-rows.toml` (`idea`, P3).
- **Files:** `src/parallel.rs`, `src/parallel/plateau_tests.rs` (`+200 / -27`).
- **Evidence:** Recorded in `#1381` (`77de5b69`). `RUNT_ROWS = 1200` captures `198/198` Wikimedia runts and `0/68` expansive run-only blocks (`1.000x` `zeros-20blk` 977 MB RSS, `72/72` parity), cutting `t4 s16` `-3.3..-4.9%` and `4x t8 lanes` `-5.0%`.
- **Next legitimate action:** Sequenced after `#1282` on `src/parallel.rs`. Admit, claim, rebase `0d2cf189`, and qualify via ordinary CI paired bench (`PERFORMANCE-POLICY.md` §2).

### 13. `chore/remove-lapsed-research-features` (`23ed42bccf11b012ef48dbb85cf9850319c95020`)
- **Claim:** `docs/RELEASING.md` §3.3 follow-up noted in `frontier/deltas/2026-11-28-release-0-5-19-prep.md` (`release-0-5-19` completed at `v0.5.19`).
- **Files:** 28 files (`+24 / -2,358`: removes lapsed features `memory-lever`, `grammar-replay`, `owned-writer`, `wait-stats` and their dead benches/CI arms).
- **Evidence:** Clean feature-removal chore (`-2,334 LOC` net).
- **Next legitimate action:** Rebase onto `v0.5.19` (`d7f1e388`), fold in any additional lapsed features noted in `release-0-5-19-prep.md` (e.g. `a6b-endpoint-redesign`), verify full CI (`rust`, `clippy`, `miri`), and integrate under ordinary chore PR gates.

### 14. `ops/frontier-hardening` (`667eb508b1a9bae83c74104c5d6668dbd3717b19`)
- **Claim:** `frontier/claims/frontier-damage-hardening.toml` (`idea`, P2) and `frontier/claims/frontier-cold-loop-fixes.toml` (`idea`, P2).
- **Files:** `frontier/tools/frontier.py`, `tests/test_frontier.py`, `frontier/README.md` (plus ancestor `#1341` commits; `4` commits over `16cf96ff`, `115/115` `test_frontier.py` passed locally when built).
- **Evidence:** Implements the 35 combined `frontier.py` cold-loop and hand-edit-damage fixes from `#1385` and `#1386` (the `continuation.py` fixes already merged in `#1387`).
- **Next legitimate action:** Strictly sequenced after `#1341` (`ship-completion-pressure`), `lease-and-consolidation-freshness`, and `#1484` (`producer-identity-kind`) land on `frontier/tools/frontier.py`. Admit, claim, cherry-pick/rebase only the remaining unlanded hardening fixes onto current `master`, and obtain independent review for any safety-gate enforcement changes (`RULES O`).

### 15–19. Additional Active-Claim Prototype Branches Preserved During Full Worktree Audit
- **15. `build/rle1-2load-filter` (`e82a77859b8d6574a83a13eefcc6aa15c8dd30b7`):** Claim `rle1-2load-filter-build` (`idea`, P2). `src/rle.rs` (`+400 / -49`): 128B-unrolled 2-load `m1` AVX2 `find_runs_avx2` + zero-`vzeroupper` raw-AVX2 `unrle_avx2`. **Next action:** admit when `src/rle.rs` is unheld, rebase onto `master`, obtain independent B5 review, and qualify via paired CI bench (`PERFORMANCE-POLICY.md` §2).
- **16. `build/sysfs-cache-and-zero-copy-slice` (`d00cad45190cb5443341485c2b96ad00c4436b57`):** Claim `parallel-decoder-pool-and-sysfs-cache` (`idea`, P2, `needs_louis`). `src/lib.rs`, `src/parallel.rs` (`+687 / -69`): sysfs topology caching + zero-copy `SliceSource`. **Next action:** wait for owner API decision (`needs_louis`) before admitting or merging; rebase onto `master` after `#1282`.
- **17. `build/allocator-fixed-threshold-buffers` (`965087bc47ce351968e12fbbff5f7b79289bf088`):** Claim `allocator-fixed-threshold-buffers` (`idea`, P3). `src/block.rs`, `src/read.rs`, `src/stream.rs` (`+261 / -32`): preserves `syms` across `Item::End` and in-place `Seq::read_to_end`. **Next action:** consolidate against already-merged `#1398` (`BzReader::read_to_end` direct decode) and `input-window-rss-trim` before admitting; keep only any non-overlapping `Item::End` buffer-reuse win.
- **18. `build/scanner-two-lane-interleave` (`82ddf946611b7eb6f1963ab4f6542eb7f03af598`):** Claim `scanner-two-lane-interleave` (`idea`, P2). `src/block.rs`, `src/huff.rs`, `src/stream.rs` (`+1,782 / -38`): rolling two-lane Huffman scanner + safe magic finder Step 1/2 probe. **Next action:** evaluate under consolidation after `#1343` (`scanner-a3-k3-pipe-u8`) and `scanner-post-a3-direct-u8-avx2` before admitting.
- **19. `build/fold-a5a6a-fast-pass1-pass2` (`4fe4f865e128dc104d39d5e1c94c6a2b6c8b8a00`):** Claim `fold-a5a6a-fast-pass1-pass2` (`idea`, P2). `src/open.rs`, `src/open/outq.rs`, `src/runs/fold.rs` (`+791 / -216`): 64-sym `vptest` Pass 1, hoisted `Slot8` `OutQ16`, and `NO_MARK` batching (precursor also composed into `build/mtf-fold-full-f8`). **Next action:** consolidate with `build/mtf-fold-full-f8` (`16f37aa2`) and `build/default-a5a6a-fast` (`b1299350`) once `#1395` settles.
