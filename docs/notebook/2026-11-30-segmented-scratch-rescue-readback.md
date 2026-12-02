# Physical i9 Readback: `segmented-scratch-rss-trim-rescue` (#1819) — Valid STOP

- **Claim:** `segmented-scratch-rss-trim-rescue` (PR #1819, `build/segmented-scratch-rss-trim-rescue` at `0e422376d2abf3317c20c05d1ec106402bc8cdf5` vs merge base `a176654b8c45a3b6c811d9f7d4dea962987cd507`)
- **Evidence bundle:** `origin/evidence` `485aec45ba6d388533975f85dcb82989d57ce646` (`segmented-scratch/run-20261130T180042Z.tar.gz`, 224,801 bytes)
- **SHA-256:** `da0d4b7dbdb561f5867412b02e8ab8d7e3c6fc2e73f410e396ee86cb8b200d74` (verified against `.sha256` and #145)
- **Registration:** `docs/journal/2026-11-30-segmented-scratch-rescue/registration.md` (byte-identical to the bundle's archived copy)
- **Verdict:** **STOP** (valid run; 36 of 37 frozen gates pass; fails only `pattern/1 secondary wall <= 1.050` at `1.1225 [1.0841, 1.1623]`). Re-scoring `runs.jsonl` from scratch with `bench/segmented_scratch_i9.py score` reproduces `summary.json` and `outcome.txt` byte-for-byte.

## 1. Validity & Environment Audit

- **Host:** Intel Core i9-10900K (10 cores, 20 CPUs, `cpus_allowed = 0-19`, unpinned, `cpu_quota = unlimited`, `throttling = false`, `intel_pstate`, `powersave`, `balance_performance`, `turbo = true`).
- **Allocator & THP:** `glibc 2.39`, `THP enabled = always [madvise] never`, `defrag = [madvise]`, `khugepaged/defrag = 1`, `max_ptes_none = 511`; `GLIBC_TUNABLES` and all `MALLOC_*` unset.
- **Compiler & binaries:** `rustc 1.99.1 (58cf8f9c3 2026-10-13)`; base `813f5dc26ff9...` (`a176654b`), head `f749eadefd54...` (`0e422376`).
- **Pre-timing parity:** 36/36 exact matches (length, hash, and SHA-256) against `libbzip2` in `references.json` across all 7 corpora (including `wikidata` x4, 838,800,784 B, SHA-256 `02949df216035724...`).
- **Timed rows:** 576/576 (`18 cells x 16 paired rounds x 2 arms`), 0 non-success terminations, 576/576 exact output length and hash, 576/576 full 20-CPU unpinned mask, exact `(8, 8)` arm-order balance in every cell, max `others_busy = 1.25 <= 1.50`.

## 2. Full 18-Cell Results (Paired Geometric Means, head / base)

| cell | wall ratio [95% CI] | wall med (ms) | cpu ratio | cyc ratio | inst ratio | IPC b→h | rss ratio [95% CI] | rss med (KiB) | gate |
|---|---|---:|---:|---:|---:|---:|---|---:|---|
| `text/1` | 1.0170 [0.9994, 1.0349] | 87.6 → 88.9 | 1.0166 | 1.0210 | **1.0890** | 1.82 → 1.93 | **0.8375 [0.8355, 0.8395]** | 24,960 → 20,960 | PASS (gain) |
| `text/4` | **0.9595 [0.9448, 0.9744]** | 38.5 → 36.9 | 0.9704 | 0.9818 | 1.0479 | 1.43 → 1.52 | 0.9129 [0.8917, 0.9347] | 64,152 → 58,390 | PASS |
| `text/8` | **0.9247 [0.9009, 0.9492]** | 42.5 → 39.6 | 0.9370 | 0.9409 | 1.0219 | 0.76 → 0.82 | 0.9009 [0.8781, 0.9244] | 106,280 → 95,266 | PASS |
| `text/10` | **0.9336 [0.9011, 0.9673]** | 43.1 → 40.5 | 0.9448 | 0.9497 | 1.0191 | 0.76 → 0.82 | 0.8944 [0.8751, 0.9140] | 107,256 → 95,502 | PASS |
| `wikidata/1` | 1.0107 [0.9854, 1.0366] | 1343.5 → 1357.7 | 1.0107 | 1.0109 | 1.0240 | 2.29 → 2.32 | **0.8882 [0.8859, 0.8905]** | 29,688 → 26,416 | PASS |
| `wikidata/4` | 1.0025 [0.9953, 1.0098] | 306.5 → 307.1 | 1.0009 | 1.0023 | 1.0000 | 2.20 → 2.19 | 1.0014 [0.9972, 1.0057] | 48,960 → 48,960 | PASS |
| `wikidata/8` | 1.0006 [0.9754, 1.0265] | 174.7 → 173.6 | 0.9899 | 0.9899 | 1.0001 | 1.99 → 2.01 | 1.0020 [0.9866, 1.0177] | 63,200 → 63,600 | PASS |
| `wikidata/10` | 0.9966 [0.9813, 1.0121] | 174.4 → 173.8 | 0.9869 | 0.9866 | 1.0000 | 1.99 → 2.00 | 0.9887 [0.9715, 1.0061] | 63,520 → 62,560 | PASS |
| `records/1` | 1.0086 [1.0013, 1.0160] | 192.8 → 194.2 | 1.0084 | 1.0067 | 1.0221 | 2.29 → 2.34 | 0.8538 [0.8514, 0.8562] | 24,160 → 20,640 | PASS |
| `records/8` | 1.0012 [0.9948, 1.0076] | 62.7 → 62.9 | 0.9765 | 0.9764 | 1.0063 | 2.06 → 2.12 | 0.8886 [0.8785, 0.8989] | 85,726 → 76,954 | PASS |
| `random/1` | 0.9959 [0.9840, 1.0079] | 166.6 → 165.4 | 0.9960 | 0.9957 | 1.0247 | 1.99 → 2.05 | 0.8601 [0.8576, 0.8627] | 24,000 → 20,640 | PASS |
| `random/8` | 0.9975 [0.9829, 1.0123] | 52.3 → 51.9 | 0.9786 | 0.9721 | 1.0026 | 1.82 → 1.88 | 0.8665 [0.8612, 0.8718] | 83,874 → 72,220 | PASS |
| **`pattern/1`** | **1.1225 [1.0841, 1.1623]** | **41.7 → 46.9** | **1.1193** | **1.1453** | **1.2193** | 2.38 → 2.52 | 0.8699 [0.8637, 0.8762] | 12,320 → 10,720 | **FAIL (>1.050)** |
| `pattern/8` | **0.8907 [0.8797, 0.9018]** | 26.9 → 24.1 | 0.8986 | 0.8999 | **1.0997** | 0.67 → 0.82 | **0.8207 [0.8105, 0.8311]** | 68,480 → 56,240 | PASS |
| `runs/1` | 0.9960 [0.9816, 1.0106] | 12.4 → 12.3 | 0.9982 | 0.9889 | 1.0066 | 1.23 → 1.24 | 0.9837 [0.9817, 0.9857] | 31,200 → 30,720 | PASS |
| `runs/8` | 0.9718 [0.9609, 0.9828] | 18.1 → 17.6 | 0.9896 | 0.9853 | 0.9906 | 1.22 → 1.23 | 0.9843 [0.9811, 0.9875] | 32,400 → 31,840 | PASS |
| `onebyte/1` | 0.9863 [0.9676, 1.0053] | 20.1 → 19.9 | 0.9846 | 0.9939 | 1.0090 | 1.21 → 1.23 | 0.9822 [0.9806, 0.9838] | 52,320 → 51,360 | PASS |
| `onebyte/8` | 0.9905 [0.9782, 1.0031] | 26.1 → 25.9 | 0.9927 | 1.0000 | 0.9972 | 1.21 → 1.20 | 0.9831 [0.9808, 0.9853] | 53,200 → 52,320 | PASS |

## 3. Causal Dissection of `pattern/1` (+12.25% Wall, +21.93% Instructions)

The `pattern/1` failure is neither thermal noise nor frequency drift — `eff_ghz` is `5.28 → 5.29 GHz`, and every single one of the 16 paired rounds retires **+21.90% to +21.98% more instructions** (`1.2193` GM; cycles `+14.53%`, wall `+12.25%`, both orders `B-first` and `H-first` regressing consistently).

Inspecting `src/bwt.rs` on PR #1819 pinpoints the exact mechanism in `room_segments::<FLAGGED_LANES, PREFETCH, BACK>` (`FLAGGED_LANES = 32`, `TILE = 256`, `SEG_CHUNK = 512`):

1. **Before (`base`, `Vec<Vec<u8>>`):** each segment buffer started at `cap = 2 * n / ns + 64` (`3,579 B` at `n = 900,000, ns = 512`). The outer `'full: loop` computed `room = min_{k in 0..32} (cap - len_k)`, which stayed above `TILE = 256` across many full 256-step tiles.
2. **In #1819 (`SEG_CHUNK = 512`):** `'full: loop` sets `room = min_{k in 0..32} (SEG_CHUNK - l.off)` across all **32 staggered lanes** in a 512-byte chunk (`src/bwt.rs:1790-1796`). Because segment finishes stagger the 32 lanes' chunk offsets across `0..512`, the minimum remaining space across 32 lanes has expected value `~512 / 33 ≈ 15.5` steps — roughly **16× smaller than `TILE = 256`**.
3. **Cost:** every ~15–16 steps, `room_segments` exits the inner tile loop early (`w = room < TILE`), flushes all 32 lanes via bounds-checked `s.arena[base..base+len].copy_from_slice(&row[from..to])`, recomputes `room` over all 32 lanes, and calls `grow` (`alloc_chunk`). In addition, `for_each_chunk` traverses ~3.5× as many linked chunks per segment during assembly/RLE1.
4. **Why it fails only at `pattern/1` while winning big at 8–10T:**
   - On `pattern/1`, the repetitive BWT stays L1/L2-resident (`IPC = 2.38 → 2.52`), so there is no memory-bandwidth stall to hide `+21.93%` retired instructions (`+14.53%` cycles, `+12.25%` wall).
   - On `text/1`, the same mechanism adds `+8.90%` instructions, mostly masked by L3/DRAM walk latency (`+1.70%` wall, `-16.25%` RSS).
   - At 4–10 threads (`text/4` `-4.1%`, `text/8` `-7.5%`, `text/10` `-6.6%`, `pattern/8` `-10.9%`), the flat bounded arena + capped `tt` slash L3/DRAM footprint and page-fault pressure across concurrent workers (lifting `pattern/8` IPC `0.67 → 0.82` and `text/8` IPC `0.76 → 0.82`), turning a pure memory rescue into a **simultaneous 4–11% wall speedup and 10–18% RSS reduction** despite still retiring `+1.9%..+10.0%` extra instructions.

## 4. Next Rescue Lever (Distinct Algorithm, New `idea` Claim)

The frozen C2 STOP on #1819 (`0e422376`) stands permanently. The underlying computational advantage (flat bounded segment arena + capped `tt` capacity) is strongly validated on the i9 — not only `-16.25%` `text/1` RSS and `-11.2%` `wikidata/1` RSS, but `-7.5%` `text/8`, `-6.6%` `text/10`, and `-10.9%` `pattern/8` wall — and is blocked only by the instruction overhead of coupling `room_segments`'s pass length across 32 lanes to a 512-byte chunk size.

Opened `frontier/claims/segmented-scratch-decoupled-flush-rescue.toml` (`status = "idea"`): decouple `room_segments`'s pass/tile length from `SEG_CHUNK` by letting `flush` split across at most one chunk boundary (valid whenever `TILE <= SEG_CHUNK`), removing the `min_{k=0..31}(SEG_CHUNK - l.off)` truncation and restoring full `TILE = 256`-step passes, optionally paired with a larger `SEG_CHUNK` (e.g. `1024` or `2048`) to cut chunk-chain hops during assembly while preserving the tight bounded arena and `-10..-18%` RSS / `-4..-11%` multi-thread wall gains.
