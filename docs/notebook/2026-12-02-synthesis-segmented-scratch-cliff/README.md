# Reconciling physical i9 `SegScratch` gains with the compact-LF simulator, quantifying the `room_segments` flush explosion, and sequencing the 10T/8W unlock

**Date:** 2 December 2026
**Claim:** `synthesise` (recurring; stays `open`)
**Master baseline read:** `f8aa8180` (post-`#1864`, `#2170`, `#2178`, `#2180`)
**Reproducibility:** `python3 docs/notebook/2026-12-02-synthesis-segmented-scratch-cliff/verify.py --check` verifies the SHA-256 digests of `origin/evidence` bundles `485aec45`, `93df8c47`, and `60b963b4`, recomputes all 36 paired wall/RSS CIs (`max_abs_diff = 7.72e-13`), validates 36/36 parity rows and 576/576 timed rows, runs the exact deterministic `room_segments` replay on a 900,000-row cycle, checks `src/rle.rs::find_runs_avx2`, and matches `summary.json` byte-for-byte.

## 1. Primary evidence checked cold

- `origin/evidence 485aec45ba6d` (`segmented-scratch/run-20261130T180042Z.tar.gz`, SHA-256 `da0d4b7d...` verified): `0e422376` (`1.11 MiB` flat `SEG_CHUNK = 512` `SegScratch` arena + `reserve_tt` cap) vs `a176654b` on unrestricted i9-10900K, 18 cells × 16 order-balanced paired rounds (`288/288` exact alternating, `36/36` parity, `576/576` exact hash/length/success, `36/37` gates PASS, frozen verdict `STOP` solely on `pattern/1` `1.1225 [1.0841, 1.1623]`).
- `origin/evidence 93df8c47` (`text-walk-l3`, SHA-256 `9bdebca0...` verified) and `60b963b4` (`text-walk-snoop`, SHA-256 `1cea4cbe...` verified): `docs/notebook/2026-11-30-explore-compact-lf-walk/audit_pmu.py` reproduces every cell in PR `#1864`'s Table 1 verbatim.
- `docs/notebook/2026-11-30-explore-compact-lf-walk/probe.rs` (`fbcab63a`, PR `#1864`), `docs/notebook/2026-11-30-segmented-scratch-rescue-readback.md` (`05677694`, PR `#2170`), `docs/notebook/2026-12-02-explore-machine-capacity/` (`9d002003`, PR `#2178`), `frontier/claims/fallback-walk-footprint.toml` (`a3a90de7`, PR `#2180`), and `src/rle.rs:352-377` (confirmed still executing 4 overlapping 32 B AVX2 loads per iteration in `find_runs_avx2` after PR `#1703` deleted 4-load `unrle`, keeping `#1864`'s `8.25 B/B` `out`-read attribution valid on current `master`).
- Exact scale-8 corpus block census (`ab gen 8`, pinned `v0.5.22` text SHA-256 `9a0864f7...`, matching `485aec45`'s `references.json`): `text` (`30` blocks, `26,541,110` BWT rows, `dbl8 = 3`), `pattern` (`44` blocks, `39,200,000` BWT rows, `r/n = 0.00001`, `dbl8 = 0`), `records` (`22` blocks, `19,200,003` BWT rows, `dbl8 = 0`), `random` (`18` blocks, `16,000,004` BWT rows, `dbl8 = 0`).

## 2. Relation 1 — Reconciling `#1864`/`#2180` (`-1.1%` L3 sim) against physical i9 `485aec45` (`text/8 -7.53%`, `pattern/8 -10.93%`)

PR `#1864` (`probe.rs:964-965`) reported that replacing `3.26 MiB` `s.bufs` with a `1.0 MiB` flat arena cuts `W = 8` `text` walk L3 misses by only `-1.1%` (`0.4406 -> 0.4360 / step`), concluding `SegScratch` is not a cliff driver; `#2180` absorbed that into `fallback-walk-footprint` Q4 without checking `485aec45`. Yet physical i9 silicon in `485aec45` measured large, disjoint multi-thread wall and cycle wins on the exact `SegScratch` arena even while retiring `+25.5M..+64.1M` extra walk instructions:

| Cell (`485aec45`) | Wall GM `[95% CI]` | Cycles GM `[95% CI]` | `dCyc` (M) | `dIns` (M) | IPC `b -> h` | `dRSS` (MiB) | `cyc / saved 4 KiB page` | Regime |
|---|---|---|---:|---:|---|---:|---:|---|
| `random/8` | `0.9975 [0.9829, 1.0123]` | `0.9721 [0.9658, 0.9785]` | `-32.8` | `+5.5` | `1.82 -> 1.88` | `-11.40` | **`11,224`** | Scanner-bound (~3–4W) |
| `records/8` | `1.0012 [0.9948, 1.0076]` | `0.9764 [0.9698, 0.9830]` | `-26.4` | `+16.7` | `2.06 -> 2.12` | `-8.72` | **`11,839`** | Scanner-bound (~3–4W) |
| `text/8` | **`0.9247 [0.9009, 0.9492]`** | **`0.9409 [0.9274, 0.9546]`** | **`-73.8`** | `+25.5` | `0.76 -> 0.82` | `-10.72` | **`26,886`** | 8-walker cliff |
| `text/10` | **`0.9336 [0.9011, 0.9673]`** | **`0.9497 [0.9259, 0.9740]`** | **`-75.0`** | `+21.2` | `0.76 -> 0.82` | `-10.85` | **`26,990`** | 8-walker cliff |
| `pattern/8` | **`0.8907 [0.8797, 0.9018]`** | **`0.8999 [0.8877, 0.9123]`** | **`-95.8`** | `+64.1` | `0.67 -> 0.82` | `-12.11` | **`30,898`** | 8-walker cliff (`dbl8=0`) |

Three mechanisms reconcile the simulator and the i9:

1. **Cold page-fault and `512 × Vec` allocator savings explain only ~40% of the 8-walker cycle drop.** In the same bundle, scanner-bound `random/8` (`-11.40 MiB`) and `records/8` (`-8.72 MiB`) save `11,224` and `11,839` cycles per saved 4 KiB page (`~31–36M` cycles at `text/8` / `pattern/8` RSS deltas, plus `~35–48M` fewer allocator/fault instructions at 8W vs 1W). `text/8`, `text/10`, and `pattern/8` save **`2.3–2.7×` more cycles per saved page** (`26,886–30,898 cyc/page`), and `pattern` has `dbl8 = 0` (zero `tt` doubling), isolating `SegScratch` itself as the source.
2. **Two blind spots in `probe.rs` explain why its `-1.1%` simulation missed that extra `~53–92M` cycle relief:**
   - *Single-block half-walk scope (`probe.rs:923-924`):* `warmup = 150k, measure = 350k` ran half of one block per worker (`~0.48 MiB` written in both `flat1M` and `bufs3.3M`), so changing `seg_stride_bytes` (`3584 -> 1024`) never exposed multi-block `s.bufs` high-water-mark sprawl (`2.68`/`2.48 MiB/w` HWM, `1.72`/`1.44 MiB/w` touched across 30/44 blocks vs `1.11 MiB/w` flat arena, plus `dbl8 = 3` `tt` doublings on `text/8`).
   - *No L2 STLB model:* Comet Lake has a **1,536-entry 4 KiB L2 STLB**. `tt` (`3.43 MiB` = `879` pages) plus `base` `s.bufs` (`691` touched 4 KiB pages/w on `text/8`, `646` on `pattern/8`, plus `out` and metadata) exceeds `1,536` pages (`1,570+ > 1,536`). The contiguous `1.11 MiB` flat arena uses `284` 4 KiB pages (`879 + 284 = 1,163 < 1,536`), returning the walk+buffer working set inside the L2 STLB.
3. **Both levers remain complementary:** even after the flat arena, `text/8` stays at `IPC = 0.824` (vs `1.82` at 1T) and `pattern/8` at `0.823` (vs `2.385` at 1T), confirming `#1864`'s core finding that `tt` (`W × 3.43 MiB`) plus 128 B spatial prefetching leaves the larger remaining cliff for `fallback-walk-footprint` Q4's `C = 6` walk-only concurrency cap.

## 3. Relation 2 — Exact quantification of `room_segments` pass collapse and why decoupled flush dominates `#2170`'s `§2a` waiver path

PR `#2170` left `segmented-scratch-rss-trim-rescue` open to ship `0e422376` unchanged under a `PERFORMANCE-POLICY` `§2a` exception (`#2048`) waiving `pattern/1` (`+12.25%`), keeping `segmented-scratch-decoupled-flush-rescue` as a fallback because the `room_segments` diagnosis was unquantified.

Normalising `485aec45`'s 1T retired-instruction deltas by exact scale-8 `tot_bwt` reveals a **universal constant `+2.75 ± 0.08` extra instructions per BWT row** across every `Segmented` corpus (while `OpenCells` `wikidata/4,8,10` sit at `1.0000×`):

| Corpus (`1T`, `485aec45`) | Exact `tot_bwt` | `dIns` (M) | `ins GM` | Extra insns / BWT row | Extra insns / extra flush | Wall GM |
|---|---:|---:|---:|---:|---:|---:|
| `pattern/1` | `39,200,000` | `+112.2` | `1.2193` | **`+2.86`** | `71.4` | **`1.1225`** (FAIL) |
| `text/1` | `26,541,110` | `+73.5` | `1.0890` | **`+2.77`** | `69.1` | `1.0170` |
| `records/1` | `19,200,003` | `+52.0` | `1.0221` | **`+2.71`** | `67.2` | `1.0086` |
| `random/1` | `16,000,004` | `+43.0` | `1.0247` | **`+2.69`** | `67.3` | `0.9959` |

Exact deterministic replay of `src/bwt.rs::room_segments` (`L = 32`, `ns = 512`, `TILE = 256`, `n = 900,000`, production `random_rows(900_000, 511)`):

| Variant | Outer `'full` passes | Tile iters | `mean_w` | Flushes / 900k block | Mean flush (B) | Grows | Arena (MiB) |
|---|---:|---:|---:|---:|---:|---:|---:|
| `base` (`cap = 3579`) | `75` | `146` | `178.21` | `5,144` | `161.86` | `67` | ratcheting (`2.5–5.1`) |
| `head` (`0e422376`, `SEG_CHUNK = 512`, coupled) | **`1,274`** (`17.0×`) | **`1,275`** (`8.73×`) | **`20.41`** | **`41,231`** (`8.02×`) | `20.19` | `1,379` | `1.107` |
| `SEG_CHUNK = 2048` coupled | `209` | `244` | `106.64` | `8,277` (`1.61×`) | `100.59` | `208` | `1.857` (`+768 KiB`) |
| **`decoupled` (`SEG_CHUNK = 512`, `w = TILE = 256`)** | **`102`** (`-92%` vs head) | **`102`** (`-30%` vs base) | **`255.09`** | **`3,741`** (`-91%` vs head, **`-27%` vs base**) | **`222.56`** | `1,379` | **`1.107`** (zero extra) |

Two operational consequences follow directly:
1. **`SEG_CHUNK = 512` decoupled strictly dominates both `0e422376` (`§2a` waiver) and `SEG_CHUNK = 2048` coupled.** Because `TILE = 256 <= SEG_CHUNK = 512`, any tile flush crosses at most one chunk boundary; decoupling `flush` from `room` eliminates all `+36,087` extra flushes/block (`67–71` insns/extra flush) at zero memory cost (`1.107 MiB`), removing not only the `pattern/1` `+12.25%` gate failure but also the `+8.9%` `text/1` and `+25.5M` `text/8` instruction tax without needing `#2048` or a regression waiver.
2. **Do not enlarge `SEG_CHUNK` to `2048` merely to fix `room_segments`:** coupled `2048` still runs `1.61×` as many flushes as `base` while sacrificing `768 KiB/w` (`6 MiB` at 8W); decoupled `512` beats `base` by `-27.3%` flushes at `1.107 MiB`.

## 4. Relation 3 — Connecting `#2178` (`10 GB/s` work floor) to the blocked pinned-10T `8W` step

`#2178` (`9d002003`) established from `9b1d9dc2` that pinned-10T `occ-8-32` (`174.9 ms`, `4.80 GB/s`) runs at `87%` machine utilisation (`1,525 ms / 10 = 152.5 ms` = `5.5 GB/s` work floor; `10 GB/s` requires `<= 4.9 cyc/B` vs `8.9 cyc/B` today, with `OpenCells` construction at `7.64 Ir/B = 40.7%`). Notice that today's **shipped** pinned-10T plan is `7W` (`188.2 ms`, `4.46 GB/s`), not `8W` (`174.9 ms`), blocked in §5c solely by `text` `1.1464` (`W +53%`). Composing the decoupled `SegScratch` arena (`-7.5%..-9%` `text/8` wall, `-10..-16%` RSS) with `fallback-walk-footprint` Q4 (`C = 6` walk-only cap, `-20%` `text` `8-32 @ 10c`) removes that `text` cliff and captures the immediate `-6.75%` pinned-10T Wikidata step without adding CPU work — after which every step past `5.5 GB/s` toward `10 GB/s` requires work removal (`default-a5a6a-fast-build`, `a6b-overlay-dict-route-scoped-rescue`, `u8-syms-handover-build`, `fused-scan-mtf-capability`, `decoder-composition-capability`, and `#2169`'s selective multi-use-only permutation constructors).

## 5. Caveats

- Replay and deterministic discrete simulation only; no new `src/` code, benchmark run, claim status change, or frozen verdict change.
- `485aec45`'s `STOP` verdict stands permanently under C2 (`frontier/dead-ends.tsv`).
- `room_segments_replay_900k` models a single 900,000-row cycle with production `random_rows(900_000, 511)` starts; actual instruction savings of decoupled flush on real hardware remain to be verified by the striated taker of `segmented-scratch-decoupled-flush-rescue` once `hold/low-thread-open-unification` releases `src/parallel.rs`.
- STLB pressure (`879 + 691 > 1,536` vs `879 + 284 = 1,163`) is derived from exact touched 4 KiB page counts and Comet Lake's published 1,536-entry L2 STLB; it has not yet been directly measured with `dtlb_load_misses.stlb_hit` / `walk_active` PMU counters.
