# Critical-Path Analysis & Frozen Forecast: Composed Chunk-Indexed `StreamDecoder`

**Base commit:** exact published `mibz2 0.5.42` (`origin/master` at `c704e5516f9b485b4f3928c1dadb29c3cc532de8`, zero library diff from `v0.5.42`).
**Scope:** ordinary public `BzReader::parallel` (`std::io::Read`) and `StreamDecoder::new`, zero new `unsafe`, C4 fresh-output (`src/placed/contiguous.rs`) untouched.

## 1. Measured Critical-Path Diagnosis (Physical i9 `v0.5.42` + Actual Corpora)

From `research/cost-map/calibrations/v0.5.42/calibration.json` (i9-10900K, 10T) and our exact per-block census across all 8 real corpora:

1. **Serial Huffman dependency caps shipped `StreamDecoder` at ~5.4–6.1 GB/s:**
   - On Wikidata x4 (`137.89 ms` lent wall), the single `mibz2-scan` thread is busy for **`135.56 ms` (98.3% of wall)** decoding Huffman symbols serially (`33.26 ms/x1`).
   - Because the serial scanner binds, `StreamDecoder::new(10, ...)` trims to 6 workers (`shared_workers_at(10, 10)`), achieving only `6.04x` occupancy on x1 (`39.10 ms` / `5.36 GB/s`, `236.2 ms` CPU).
2. **Two-pass symbol double work across cores:**
   - `mibz2-scan` writes 25 MB of `SymBuf` per x1 (`33.26 ms`) and sends it across cores; workers then re-read all 25 MB in `runs::ranks::try_front` (`43.40 ms/x1`). Combined front-end cost is **`76.66 ms/x1` (`306.66 ms/x4`)**.
   - Composing Huffman decoding with the dense rank front via already-shipped B5-reviewed `src/joined::Front` cuts single-core decode time on real corpora by:
     - **`wikidata` (431 blocks, 232 `joined-dense` hits, 0 false magics):** `435.15 -> 320.71 ms` (**`0.737x`, `-26.3%`**).
     - **`distinct-400` (400 blocks, 305 `joined-dense` hits, 0 false magics):** `982.05 -> 776.92 ms` (**`0.791x`, `-20.9%`**).
     - **`text` (30 blocks, 0 `joined-dense`):** Huffman `28.18 -> 20.57 ms` (**`-27.0%`**), total `189.52 -> 185.85 ms` (`0.981x`) with zero dense-front allocation when gated after `perhaps()`.
     - **`records` (22 `all256`), `random` (18 `all256`), `pattern` (44 `<4k`), `onebyte` (1 `<4k`):** `0.981–1.003x` (bypassed in O(1)).
   - AVX2 stride-2 magic discovery (`find_blocks`) over all 11.85 MB of `wikidata.bz2` takes **`1.54 ms`** on 1 VM core (`~0.8 ms` on i9, **40x faster** than serial Huffman) with **0 false positives** across all 947 real blocks in all 8 corpora.
3. **Actual block structure & why `StreamPool v1/v2` (`#4218`, `#4229`) lost:**
   - Wikidata contains **197 tiny flush blocks (`11–62 B`, `< 4096` bits, `3–8 us` each)** interspersed among **233 full blocks (`~900 KiB`, `~1.3 ms` each)**.
   - `StreamPool v2` starved 9 workers down to **`6.45x` occupancy (x1) / `6.52x` (x4)** because `READY_BYTE_CAP = 4 MiB` with `floor = 1` blocked all workers whenever 4.5 ready blocks waited behind an in-flight head block (reproduced to `< 0.5x` by our discrete-event critical-path simulator: `5.97x / 6.37x`).
   - `StreamPool v2` also bloated every ready and pooled output buffer to `ROOM = 1.36 MiB` (instead of exact `~900 KiB`) while keeping per-worker `syms` + `ranks` + `scratch` privately on 10 threads, driving peak RSS to `44.4–58.8 MiB` (`1.21–1.39x` LOSS).
   - `FIRST_CHUNK = 256 KiB` contained only 1 complete block of `text` (~200 KiB/block), delaying worker wakeups on short `text` inputs.

## 2. Candidate Algorithms Compared (i9-10900K Calibrated Critical-Path Simulation)

| Algorithm | Serial Bound (x1) | Front-End CPU (x1) | Est. i9 Total CPU (x1) | Est. i9 Wall x1 (GB/s) | Est. i9 Wall x4 (GB/s) | Disposition |
|---|---:|---:|---:|---:|---:|---|
| 0. Shipped `v0.5.42` `StreamDecoder` (6W+1S) | 33.9 ms | 76.7 ms | 236.2 ms (meas.) | 39.10 ms (5.36) | 140.0 ms (5.99) | Baseline |
| 1. Faster serial scanner (`Lane` only 1S + 8W) | ~25 ms | ~69 ms | ~235 ms | ~31–33 ms (6.4–6.8) | ~110–118 ms (7.1–7.6) | Rejected: serial cap & double pass |
| 2. Multi-scanner Huffman-only (no `joined::Front`) | ~1.5 ms | ~81.6 ms | ~260–280 ms | ~30–32 ms (6.6–7.0) | ~108–114 ms (7.4–7.8) | Rejected: keeps 43 ms double pass |
| 3. `StreamPool v2` (`READY=4M, flr=1, ROOM` in `out`) | Starved 6.45x | ~43 ms + waste | 245.0 ms (meas.) | 38.00 ms (5.52) | 143.0 ms (5.87) | Frozen LOSS; not revived |
| 4. **Chunk-Indexed Composed `StreamDecoder`** (self-feeding `512 KiB -> 1 MiB` chunks, zero dedicated scanner/feeder threads, LIFO `Shelf` for `queues` & `syms` returned immediately after `Front`/`construct_ranks`, exact `~900 KiB` output buffers, `READY=12 MiB` with `floor=W+2`, single-pass `Machine::here`, 1-block sync bypass, exact ordered chain verification & shipped `Scanner` repair) | **~0.24 ms** first chunk | **~43.1 ms** (single fused pass) | **~215–228 ms** | **26.5–29.5 ms (7.1–7.9)** | **95–106 ms (7.9–8.8)** | **Selected** |

## 3. Frozen Realistic Forecast (Prior to Implementation)

### Physical i9-10900K (10T unrestricted, ordinary `BzReader::parallel` `Read`)
- **Wikidata x1 (`209.7 MB`):** **`26.5–29.5 ms` (`7.11–7.91 GB/s`, ratio `0.68–0.76`)** vs `39.10 ms` (`5.36 GB/s`). Note: hitting `<= 26.21 ms` (`8.00 GB/s`) on x1 sits near the optimistic edge of the `~216 ms` CPU floor (`216 / 8.3 = 26.0 ms`); x4 is forecast to cross `8.0 GB/s`.
- **Wikidata x4 (`838.8 MB`):** **`95–106 ms` (`7.91–8.83 GB/s`, ratio `0.68–0.76`)** vs `140.0 ms` (`5.99 GB/s`).
- **Distinct Wikidata blocks (`distinct-1200` / `wikidata-distinct`):** **`0.72–0.80x`**.
- **`text` (10T):** wall **`0.82–0.94x`**, `last_byte` **`<= 1.01x`**.
- **`pattern` (10T / 2T):** **`0.90–1.02x`** at 10T; **`0.99–1.01x`** at 2T (`threads < 4` stays on shipped `StreamDecoder`).
- **`records` & `random` (10T):** **`0.84–0.93x`**.
- **`runs` & `onebyte` (10T):** **`0.65–0.85x`** (single-block synchronous fast path, zero background threads).
- **Peak RSS (10T):** **`<= 1.10x`** on Wikidata x1 (`<= 39 MiB`), **`<= 1.12x`** on x4 (`<= 48 MiB`), strictly bounded per-worker + LIFO shelf + `READY_BYTE_CAP = 12 MiB` + `HELD_CAP = 6 MiB`.

### 4-Core VM Immediate Gate (`T=4` & `T=2`, ordinary `BzReader::parallel` `Read`)
- **Wikidata x1 (`T=4`):** **`95–112 ms`** vs `~180–185 ms` (`0.53–0.62x`, beating shipped `parallel_in_memory` `126.5 ms`), CPU `~365–395 ms` vs `~595 ms`, peak RSS `<= 32 MiB` (`<= 1.05x`).
- **Wikidata x4 (`T=4`):** **`0.55–0.65x`**.
- **`distinct-400` (`T=4`):** **`0.62–0.74x`**.
- **`text` (`T=4`):** **`0.80–0.95x`** wall and `<= 1.00x` `last_byte`.
- **`records` & `random` (`T=4`):** **`0.78–0.92x`**.
- **`pattern`, `runs`, `onebyte` (`T=4` & `T=2`):** **`<= 1.02x`** (gains on `runs`/`onebyte`).
