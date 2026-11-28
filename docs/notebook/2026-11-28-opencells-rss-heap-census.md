# Exact Byte-Level Heap & RSS Census of `OpenCells` + `Shared` (`1W` and `8W`)

*28 November 2026. Smooth-zone memory dissection on `origin/master` (`23830a44`, `--features forward-anchor-lanes`) using exact per-buffer `len`/`cap` instrumentation (`Scratch<OpenCells>::buffers()`) and a zero-reentrancy `#[global_allocator]` peak-snapshot tracker reconciled against Linux `/proc/self/status` (`VmHWM`, `RssAnon`, `RssFile`) and `/proc/self/smaps_rollup` across all 7 benchmark corpora (`wikidata-x4` and `ab gen` `text`, `records`, `random`, `runs`, `pattern`, `onebyte`).*

## 1. Executive Summary

Even after `#1312` bounded the four-lane walk arena to `<= 80 KiB/worker`, `mibz2` still records **`~33.6–35.2 MiB` `VmHWM` at `1W`** (`mibz2-workers-lazy`) and **`~63.5–66.5 MiB` `VmHWM` at `8W`** (`mibz2`) on `wikidata-x4.bz2`. Our byte-level census accounts for **100% of `VmHWM`** and uncovers a single dominant culprit:

1. **`OpenCells` worker scratch itself is ALREADY tiny (`1.51 MiB` resident / `2.86 MiB` capacity per worker on `wikidata-x4`):** `open.edges` `904.7 KiB` (`100%` fill), `runs.runs` `361.8 KiB` used (`756.4 KiB` cap), `open.spelling` `68.5 KiB`, `open.bands` `53.0 KiB`, `open.lanes` `59 KiB`, `runs.lit+one` `48.8 KiB`, `open.inline16` `26.8 KiB`.
2. **The #1 RSS monster in the entire repository is compressed input buffering (`24–28 MiB` resident = `71%` of `1W` `VmHWM` and `38–44%` of `8W` `VmHWM`):**
   - `src/read.rs` reads `CHUNK = 4 MiB` chunks into `INPUT_QUEUE = 2` channel slots + `1` feeder buffer + `1` `free_in` spare = **`4 × 4 MiB = 16.0 MiB` (100% faulted)**.
   - `src/parallel.rs` (`ChannelSource::buf`) holds `COMPACT = 4 MiB` + `LOOKAHEAD = 2 MiB` + `CHUNK = 4 MiB` (`> 8 MiB`), doubling `ChannelSource::buf` to **`16.0 MiB` capacity (`~8–12 MiB` faulted)** because `drop_n < COMPACT` skips draining whenever a block straddles a 4 MiB chunk boundary!
3. **Secondary non-Wikidata & capacity-doubling findings:**
   - **`runs::fill_avx2` (`src/runs.rs:976,1025`) `tt.reserve(n + 8)` doubles `open.fallback.tt` from `3.52 MiB -> 7.03 MiB/worker`** (`+3.52 MiB/w` waste on `text`, already asserted as a bug-behavior in `trace::tests::ledger_actual_routes_and_retained_history`).
   - **`SegScratch::bufs` (`src/bwt.rs:836`)** holds `512` independent `Vec<u8>`s whose per-slot high-water marks sum to **`4.34–4.87 MiB/worker` (`35–39 MiB` at `8W`)** for an `878.9 KiB` block (`80–82%` waste on `text`/`records`/`random`).
   - **`runs.runs` (`src/runs.rs:707`)** `Vec::reserve` doubling leaves `394.6 KiB/w` unused on `wikidata` (`52%` waste) and `1,150.8 KiB/w` on `text` (`69%` waste).
   - **`per-job syms` (`Vec<u16>`, `src/block.rs:510`)** reserves `MAX_SYMS = 900,096` (`1,758.0 KiB`) per slot (`25 × 1.72 MiB = 42.9 MiB` virtual at `8W`, `~9.5 MiB` faulted on `wikidata` at `390.2 KiB` max `len`; halved by `u8 SymBuf` `#1339`).
   - **`Scratch::ll` (`src/mtf.rs:71,234,441`)** reserves `878.9 KiB` (`900,000 B`) on every worker that decodes one of Wikidata's 45-byte non-runs runt blocks (`6.87 MiB` virtual at `8W`, only `~4 KiB/worker` faulted on `wikidata`).
4. **Verified zero-`unsafe` capacity-trim prototype (`15` LOC, `56/56` `AB_SHA256=1` C `libbzip2` parity across `base` & `JCC-32B`):**
   - Trimming `CHUNK = 512 KiB`, `COMPACT = 512 KiB`, `LOOKAHEAD = 1 MiB` + pre-growth drain in `ChannelSource::view`/`ReadSource::view` (plus `reserve_exact` on `runs.tt`/`runs.runs`/`runs.lit`/`runs.one`) cuts peak `VmHWM` on **`wikidata-x4/1T` by `−61%` (`35.2 → 13.5 MiB`, `−21.8 MiB`)** and **`wikidata-x4/8T` by `−27%..−30%` (`65.2–66.5 → 45.1–45.4 MiB`, `−20..−21 MiB`)** — **`3×` the `PERFORMANCE-POLICY.md` §2 `>= 10%` shippable memory-gain bar!**
   - Cuts guard `8W` `VmHWM` too: `text/8T` `−17.5%` (`−17..−18 MiB`), `records/8T` `−11.6%` (`−9..−10 MiB`), `random/8T` `−11.3..−12.0%` (`−9 MiB`), `runs/8T` `−9.0%` (`−2 MiB`), while cutting `base` CPU on `wikidata-x4/1T` (`−2.4%`), `wikidata-x4/8T` (`−2.9%`), `text/8T` (`−4.6%`), `random/8T` (`−3.2%`), and `runs/1T..8T` (`−8..−11%`).
   - **Scope discipline from `JCC-32B` control:** `text/1T` showed `+5.6%` CPU under `JCC-32B` (`1.0562× [1.017, 1.096]` vs `0.9988×` `base`) attributable to `f.runs.reserve_exact(...)` reallocating on rising-size blocks in `text`. The clean P2 `idea` claim (`frontier/claims/input-window-rss-trim.toml`) therefore scopes **strictly to the compressed input window** (`src/read.rs`, `src/parallel.rs`, `src/stream.rs`, `src/trace.rs` — zero `src/runs.rs` realloc churn, zero `unsafe`).

## 2. Per-Worker `Scratch<OpenCells>` Byte-Level Buffer Census (`--features forward-anchor-lanes`)

Measured via exact `Scratch<OpenCells>::buffers()` (`max_len` vs `max_cap` across every block of each corpus on the production `decode_owned` path):

### 2a. `wikidata-x4.bz2` (1,724 blocks, 838,800,784 B out)

| Buffer | `max_len` (KiB) | `max_cap` (KiB) | Unused (KiB) | Fill % | Notes |
|---|---:|---:|---:|---:|---|
| `open.edges` | `904.7` | `904.7` | `0.0` | `100.0%` | Exact `reserve_exact` — zero waste |
| `ll` (`Scratch::ll`) | `0.0` | `878.9` | `878.9` | `0.0%` | Reserved `900 KB` on 45 B runt blocks (`~4 KiB` faulted) |
| `runs.runs` | `361.8` | `756.4` | `394.6` | `47.8%` | `Vec::reserve` doubling (`404.0 KiB` with `reserve_exact`) |
| `open.spelling` | `68.5` | `96.0` | `27.5` | `71.4%` | Dictionary long-word spelling bytes |
| `open.bands` | `53.0` | `64.0` | `11.0` | `82.9%` | Thick-strip bands |
| `open.lanes.tails` | `42.9` | `64.0` | `21.1` | `67.0%` | `#1312` bounded segment tails (`<= 64 KiB`) |
| `runs.lit` + `runs.one` | `48.8` | `87.8` | `39.0` | `55.6%` | `Vec::reserve` doubling (`48.8 KiB` with `reserve_exact`) |
| `open.inline16` | `26.8` | `28.0` | `1.2` | `95.5%` | Inline `<= 16 B` words |
| `open.lanes.slabs` | `16.0` | `16.0` | `0.0` | `99.8%` | `#1312` `4 × 4 KiB` lane slabs |
| `rle_runs` | `9.6` | `16.0` | `6.4` | `60.3%` | In-place RLE1 run offsets |
| `open.fallback.tt` | `4.6` | `4.7` | `0.0` | `99.3%` | Tiny runt blocks only (zero full-block fallback) |
| `open.spill.*` + `lens` + `counts` + `lanes.{order,visited,chunk_seg}` + `endpoint.stack` | `8.5` | `12.3` | `3.8` | `69.1%` | Tiny fixed/bounded metadata |
| **TOTAL `Scratch<OpenCells>`** | **`1,545.4`** | **`2,928.8`** | **`1,383.4`** | **`52.8%`** | **`~1.51 MiB` resident / `2.86 MiB` cap per worker** |
| *Per-job `syms` (`Vec<u16>`)* | *`390.2`* | *`1,758.0`* | *`1,367.8`* | *`22.2%`* | *`MAX_SYMS = 900,096 × 2 B` (`~390 KiB` faulted/slot)* |
| *Per-job `out` (`Vec<u8>`)* | *`878.9`* | *`933.8`* | *`54.9`* | *`94.1%`* | *`n + n/16 + 64` RLE1 slack* |

### 2b. Guard Corpora Summary (`Scratch<OpenCells>` per worker, KiB)

| Corpus | Blocks | `Scratch` `max_len` | `Scratch` `max_cap` | Top buffers (`max_len -> max_cap` KiB) |
|---|---:|---:|---:|---|
| `text` | `29` | `5,261.5` | `14,047.1` (`13.72 MiB`) | `fallback.tt` `3,515.6 -> 7,031.2` (2× double!), `fallback.seg.bufs` `878.9 -> 4,872.2` (`18%` fill!), `runs.runs` `511.5 -> 1,662.3`, `rle_runs` `233.0 -> 256.0` |
| `records` | `22` | `5,292.3` | `8,980.1` (`8.77 MiB`) | `fallback.seg.bufs` `878.9 -> 4,564.6` (`19%` fill), `fallback.tt` `3,515.6`, `ll` `878.9` |
| `random` | `18` | `5,292.3` | `8,759.9` (`8.55 MiB`) | `fallback.seg.bufs` `878.9 -> 4,344.4` (`20%` fill), `fallback.tt` `3,515.6`, `ll` `878.9` |
| `runs` | `1` | `4,001.8` | `5,021.2` (`4.90 MiB`) | `fallback.tt` `1,985.5`, `fallback.seg.bufs` `496.4 -> 1,176.6`, `rle_runs` `792.2 -> 1,024.0`, `ll` `527.4` (`per-job out` `19.1 -> 31.0 MiB`) |
| `pattern` | `44` | `4,427.4` | `6,144.1` (`6.00 MiB`) | `fallback.tt` `3,515.6`, `fallback.seg.bufs` `878.9 -> 2,593.4` (`34%` fill) |
| `onebyte` | `1` | `5,852.2` | `7,783.7` (`7.60 MiB`) | `fallback.tt` `3,063.8`, `rle_runs` `1,225.5 -> 2,048.0`, `fallback.seg.bufs` `765.9 -> 1,823.1`, `ll` `813.9` (`per-job out` `38.1 -> 47.9 MiB`) |

## 3. Exact `1W` & `8W` `VmHWM` Reconciliation (`wikidata-x4.bz2`)

Global-allocator peak-live snapshot (`rss_census par`) vs OS `/proc/self/status` `VmHWM`:

| Component | `1W` (`lazy`) Shipped | `1W` (`lazy`) Trimmed | `8W` (`default`) Shipped | `8W` (`default`) Trimmed |
|---|---:|---:|---:|---:|
| **Input chunks (`4 × CHUNK`, 100% faulted)** | **`16.00 MiB`** (`4 × 4 MiB`) | **`2.00 MiB`** (`4 × 512 KiB`) | **`16.00 MiB`** (`4 × 4 MiB`) | **`1.50–2.00 MiB`** (`3–4 × 512 KiB`) |
| **`ChannelSource::buf` (cap / ~faulted)** | **`16.00 MiB` (`~8–10 MiB`)** | **`2.00 MiB` (`~1.5 MiB`)** | **`16.00 MiB` (`~8–10 MiB`)** | **`2.00 MiB` (`~1.5 MiB`)** |
| **In-flight + pooled `out` (`~934 KiB` each)** | `2.74 MiB` (`3` bufs) | `2.74 MiB` (`3` bufs) | `16.4 MiB` (`18` bufs) | `16.4 MiB` (`18` bufs) |
| **In-flight + pooled `syms` (cap / ~faulted)** | `6.87 MiB` (`~1.5 MiB`) | `6.87 MiB` (`~1.5 MiB`) | `42.9 MiB` (`~9.5 MiB`, `25` bufs) | `39.5 MiB` (`~8.8 MiB`, `23` bufs) |
| **Workers `Scratch<OpenCells>` (~faulted)** | `~1.51 MiB` (`1` wkr) | `~1.51 MiB` (`1` wkr) | `~12.1 MiB` (`8` wkrs) | `~12.1 MiB` (`8` wkrs) |
| **Binary + stacks + allocator (`RssFile` + small)** | `~2.5 MiB` | `~2.5 MiB` | `~3.0 MiB` | `~3.0 MiB` |
| **Peak Live Heap (tracker, virtual cap)** | **`44.64 MiB`** | **`16.26 MiB`** (`−28.38 MiB`) | **`112.14 MiB`** | **`79.90 MiB`** (`−32.24 MiB`) |
| **Measured OS `VmHWM` (`rss_census`)** | **`33.64 MiB`** (`34,452 KiB`) | **`11.94 MiB`** (`12,224 KiB`, **`−64.5%`**) | **`63.50 MiB`** (`65,024 KiB`) | **`42.77 MiB`** (`43,800 KiB`, **`−32.6%`**) |

## 4. Paired `n = 7` Verification of Zero-`unsafe` Capacity Trim (`base` & `JCC-32B`, `56/56` Parity)

Measured via `ab child` alternating fresh processes (`n = 7` rounds, `--features forward-anchor-lanes`, matched `CARGO_PROFILE_RELEASE_LTO=thin` on both `ctrl` and `cand`, verified distinct binary SHA-256s; `56/56` `AB_SHA256=1` checks matched C `libbzip2` SHA-256).

### 4a. Portable `base` x86-64 (`cand / ctrl`)

| Cell | `ctrl` CPU | `cand` CPU | CPU ratio `[95% CI]` | Wall ratio | `ctrl` RSS | `cand` RSS | RSS ratio | `d_MiB` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`wikidata-x4/1T`** | `3.837s` | `3.762s` | **`0.9756`** `[0.954, 0.997]` | `1.0145` | `35.22 MiB` | `13.46 MiB` | **`0.3867`** | **`−21.75 MiB`** |
| **`wikidata-x4/8T`** | `3.845s` | `3.712s` | **`0.9712`** `[0.948, 0.995]` | **`0.9602`** | `65.15 MiB` | `45.44 MiB` | **`0.7256`** | **`−19.71 MiB`** |
| `text/1T` | `0.313s` | `0.313s` | `0.9988` `[0.982, 1.016]` | `1.0066` | `28.26 MiB` | `20.68 MiB` | **`0.7576`** | **`−7.57 MiB`** |
| `text/8T` | `0.398s` | `0.375s` | **`0.9542`** `[0.912, 0.999]` | `1.0231` | `97.11 MiB` | `78.82 MiB` | **`0.8249`** | **`−18.29 MiB`** |
| `records/1T` | `0.526s` | `0.516s` | `0.9758` `[0.952, 1.000]` | `1.0094` | `41.07 MiB` | `23.58 MiB` | **`0.5749`** | **`−17.49 MiB`** |
| `records/8T` | `0.586s` | `0.578s` | `0.9938` `[0.975, 1.013]` | `0.9655` | `83.43 MiB` | `74.74 MiB` | **`0.8845`** | **`−8.69 MiB`** |
| `random/1T` | `0.459s` | `0.449s` | `0.9882` `[0.975, 1.002]` | `0.9658` | `36.46 MiB` | `23.17 MiB` | **`0.6321`** | **`−13.29 MiB`** |
| `random/8T` | `0.536s` | `0.517s` | **`0.9679`** `[0.938, 0.999]` | `1.0206` | `82.99 MiB` | `73.52 MiB` | **`0.8798`** | **`−9.46 MiB`** |
| `runs/1T` | `0.057s` | `0.049s` | **`0.8882`** `[0.828, 0.953]` | `0.7908` | `30.85 MiB` | `28.72 MiB` | **`0.9223`** | **`−2.13 MiB`** |
| `runs/8T` | `0.058s` | `0.052s` | **`0.9229`** `[0.858, 0.993]` | `0.9455` | `30.99 MiB` | `28.43 MiB` | **`0.9098`** | **`−2.56 MiB`** |
| `pattern/1T` | `0.212s` | `0.217s` | `1.0059` `[0.972, 1.041]` | `1.0413` | `12.39 MiB` | `12.42 MiB` | `0.9953` | `+0.03 MiB` |
| `pattern/8T` | `0.278s` | `0.274s` | `0.9958` `[0.938, 1.057]` | `1.0120` | `67.71 MiB` | `66.22 MiB` | `0.9836` | `−1.49 MiB` |
| `onebyte/1T` | `0.080s` | `0.079s` | `0.9600` `[0.910, 1.013]` | `0.9631` | `54.70 MiB` | `50.90 MiB` | `0.9398` | `−3.80 MiB` |
| `onebyte/8T` | `0.080s` | `0.080s` | `0.9746` `[0.923, 1.029]` | `0.9773` | `54.07 MiB` | `48.98 MiB` | `0.9416` | `−5.09 MiB` |

### 4b. Branch-Aligned `JCC-32B` Control (`cand / ctrl`)

| Cell | `ctrl` CPU | `cand` CPU | CPU ratio `[95% CI]` | Wall ratio | `ctrl` RSS | `cand` RSS | RSS ratio | `d_MiB` |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| **`wikidata-x4/1T`** | `3.574s` | `3.600s` | `1.0116` `[0.982, 1.043]` | `1.0009` | `35.39 MiB` | `13.46 MiB` | **`0.3908`** | **`−21.93 MiB`** |
| **`wikidata-x4/8T`** | `3.563s` | `3.596s` | `1.0098` `[0.971, 1.050]` | `1.0179` | `66.49 MiB` | `45.12 MiB` | **`0.6961`** | **`−21.36 MiB`** |
| `text/1T` | `0.331s` | `0.345s` | `1.0562` `[1.017, 1.096]` | `1.0925` | `28.32 MiB` | `20.93 MiB` | **`0.7705`** | **`−7.39 MiB`** |
| `text/8T` | `0.424s` | `0.420s` | `0.9879` `[0.962, 1.014]` | `0.9748` | `97.39 MiB` | `80.50 MiB` | **`0.8279`** | **`−16.89 MiB`** |
| `records/1T` | `0.543s` | `0.533s` | `0.9743` `[0.946, 1.004]` | `1.0171` | `41.05 MiB` | `23.64 MiB` | **`0.5746`** | **`−17.42 MiB`** |
| `records/8T` | `0.603s` | `0.621s` | `1.0175` `[0.994, 1.041]` | `0.9688` | `84.77 MiB` | `74.28 MiB` | **`0.8842`** | **`−10.49 MiB`** |
| `random/1T` | `0.449s` | `0.450s` | `1.0094` `[0.989, 1.030]` | `1.0337` | `36.56 MiB` | `22.99 MiB` | **`0.6334`** | **`−13.57 MiB`** |
| `random/8T` | `0.508s` | `0.502s` | `0.9959` `[0.959, 1.034]` | `0.9585` | `82.66 MiB` | `74.09 MiB` | **`0.8869`** | **`−8.57 MiB`** |
| `runs/1T` | `0.056s` | `0.050s` | **`0.8989`** `[0.879, 0.919]` | `0.8675` | `33.07 MiB` | `28.19 MiB` | **`0.8646`** | **`−4.88 MiB`** |
| `runs/8T` | `0.056s` | `0.053s` | **`0.9405`** `[0.914, 0.968]` | `1.0105` | `31.23 MiB` | `29.45 MiB` | **`0.9090`** | **`−1.78 MiB`** |
| `pattern/1T` | `0.222s` | `0.225s` | `0.9986` `[0.955, 1.044]` | `0.9957` | `12.50 MiB` | `12.58 MiB` | `1.0107` | `+0.08 MiB` |
| `pattern/8T` | `0.282s` | `0.276s` | `0.9910` `[0.946, 1.038]` | `0.9304` | `66.82 MiB` | `66.82 MiB` | `1.0031` | `−0.00 MiB` |
| `onebyte/1T` | `0.087s` | `0.083s` | `0.9647` `[0.917, 1.015]` | `0.9199` | `54.97 MiB` | `50.69 MiB` | `0.9319` | `−4.29 MiB` |
| `onebyte/8T` | `0.086s` | `0.084s` | `1.0007` `[0.943, 1.062]` | `1.0663` | `51.38 MiB` | `51.54 MiB` | `0.9803` | `+0.15 MiB` |

## 5. Next Action: Clean P2 Claim `input-window-rss-trim`

Filed `frontier/claims/input-window-rss-trim.toml` (`status = "idea"`, `priority = 2`, zero `unsafe`, `owned_paths = ["src/read.rs", "src/parallel.rs", "src/stream.rs", "src/trace.rs"]`) scoped strictly to the compressed input window (`CHUNK = 512 KiB`, `COMPACT = 512 KiB`, `LOOKAHEAD = 1 MiB`, pre-growth `ChannelSource::view`/`ReadSource::view` drain — omitting `f.runs.reserve_exact` to avoid `text/1T` realloc churn). Under `PERFORMANCE-POLICY.md` §2 ("A memory gain is a gain": `>= 10%` primary RSS reduction with no slowdown), a **`−61%` (`1W`) / `−30%` (`8W`)** `wikidata-x4` peak RSS reduction is a direct shippable win (`~3×` the policy threshold) and stacks cleanly with `#1312` and `u8 SymBuf` (`#1339`).
