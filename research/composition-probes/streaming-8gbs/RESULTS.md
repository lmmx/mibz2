# Streaming 8 GB/s (`explore--streaming-8gbs`): Physical i9 Results & Repricing

## Attempt 1 — Registered `LOSS` (`bench-streaming-8gbs-i9`, pin `7cd5ba61c667`)

- **Run:** `bench-streaming-8gbs-i9/20261231T115221Z-7cd5ba61c667` (2026-12-31 11:52–12:11 UTC, 4 batches × 32 rounds = 128 paired rounds, 4,608 scored decodes across default `D` and JCC32 `J` layouts on physical i9-10900K at unrestricted 10 threads).
- **Evidence:** `origin/evidence` (`cb773e762`), `bench-streaming-8gbs-i9/20261231T115221Z-7cd5ba61c667-batch-0003.tar.gz` (SHA-256 `5f3dbec898bda013a6b01d142e72068767509608a34627acae48cf277e1df561`); PR #4199; independent readback comment #8256396968.
- **Registered verdict:** **`LOSS`** (`reached_8gbs: false`). No waiver sought; preserved verbatim.
- **Budget:** `954.03 s` spent of `3,000 s` ceiling (`2,045.97 s` remaining).

### Attempt 1 i9-10900K summary (`stock-D -> cand-D`, unrestricted 10T)

| Corpus | `stock-D` wall | `cand-D` wall | Pooled ratio `[95% CI]` | `cand-D` GB/s | `drop` ms (`stock -> cand`) | `cpu` ms (`stock -> cand`) | `occ` (`stock -> cand`) | `peak_rss` max ratio |
|---|---:|---:|---|---:|---:|---:|---:|---:|
| **`wikidata`** | 39.20 ms | 35.35 ms | `0.9024 [0.8968, 0.9080]` | **5.932** (vs 5.349) | `0.923 -> 0.229` | `237.1 -> 258.7` (+8.9%) | `6.06x -> 7.39x` | `1.088x` |
| `wikidata-x4` | 140.30 ms | 127.95 ms | `0.9047 [0.8986, 0.9108]` | — | `1.128 -> 0.428` | `908.6 -> 981.4` (+7.8%) | `6.47x -> 7.73x` | `1.059x` |
| `wikidata-h06` | 39.50 ms | 30.85 ms | `0.7903 [0.7842, 0.7965]` | — | `0.834 -> 0.228` | `218.3 -> 252.0` (+15.1%) | `5.52x -> 8.18x` | `1.261x` |
| `text` | 16.00 ms | 15.00 ms | `0.9449 [0.9383, 0.9515]` | — | `2.897 -> 0.406` | `56.4 -> 74.7` (+32.6%) | `3.54x -> 4.98x` | `1.097x` |
| **`pattern`** | 6.70 ms | **7.20 ms** | **`1.0870 [1.0770, 1.0972]`** | — | `0.191 -> 0.143` | `28.0 -> 31.2` (+12.2%) | `4.17x -> 4.31x` | `1.004x` |
| `runs` | 4.00 ms | 3.80 ms | `0.9512 [0.9426, 0.9599]` | — | `0.212 -> 0.138` | `7.6 -> 7.8` (+2.6%) | `1.92x -> 2.05x` | `1.262x` |
| `records` | 16.80 ms | 15.20 ms | `0.9484 [0.9309, 0.9663]` | — | `0.204 -> 0.329` | `35.9 -> 39.5` (+10.4%) | `2.15x -> 2.58x` | `1.132x` |
| `random` | 16.50 ms | 14.90 ms | `0.9201 [0.9098, 0.9305]` | — | `0.181 -> 0.333` | `30.7 -> 34.1` (+11.5%) | `1.87x -> 2.30x` | `1.121x` |
| `onebyte` | 6.40 ms | 5.20 ms | `0.8067 [0.8017, 0.8118]` | — | `0.460 -> 0.202` | `9.9 -> 9.3` (-6.1%) | `1.54x -> 1.78x` | `0.908x` |

Hidden regression on `text`: `last_byte_s` worsened from `13.10 ms` to `14.59 ms` (`+1.51 ms`), masked in `wall` only by faster teardown (`2.897 -> 0.406 ms`). On CI hosted runs at 2T, `pattern` also regressed `+24%`.

### Forecast miss reconciliation (`27.14 ms` forecast vs `35.35 ms` measured)

Attempt 1 assumed additive wall savings across levers L1–L5. Paired diagnostics (`stream_diag`) comparing `Read` vs `fill_buf` against shipped `v0.5.42` (`parallel` and `parallel_in_memory`) isolated five concrete root causes:

1. **Concatenated-stream `EOS` repair bug (`rep=11` on `wikidata`, `rep=47` on `wikidata-x4`):** `Scanner::at_block()` returned `Ok(None)` at every `END_MAGIC` boundary, discarding worker-decoded blocks and serially re-decoding them on the calling thread while stalling workers.
2. **Pre-`perhaps()` allocation of `ROOM` (`1.42 MiB`) + `ranks.strips` (`450 KiB`) in `par_fused.rs`:** `text` (8 non-Open blocks) allocated and faulted `ROOM` + `strips` on all 8 blocks before `Front::read` checked `perhaps()`.
3. **`FallbackGate(6)` throttling `text`:** previously shown to lose in `bench-stream-pool-gate-i9` (`text 1.178`, `pattern 1.128`); capped 8-block `text` to 6 concurrent walks (2 waves instead of 1 on 10 cores).
4. **Excess startup workers & `T=2` admission:** spawned 9 workers + 1 feeder on 6-block `pattern` (314 bytes) and 1-block `runs`/`onebyte`, and admitted `threads=2` (causing CI `+24%` on `pattern` at 2T).
5. **L3 residency bypass (`floor = cores + 2 = 12`):** allowed 12 ready blocks (`10.8 MiB`) + 10 in-flight `ROOM` buffers (`14.2 MiB`) > 20 MiB L3 cache on i9, inflating `memcpy` time, page faults, and peak RSS (`35.8 -> 43.4 MiB`).

## Attempt 2 — `StreamPool v2` Repair & Repriced Forecast (`bench-streaming-8gbs-v2-i9`)

### Measured 4-core VM diagnostics (`StreamPool v2` vs shipped `v0.5.42`, T=4 & T=2)

- **`wikidata` (T=4):** `ship stream-read` `145.33 ms` (`28.3 MiB`, `493.5 ms` CPU) -> `StreamPool v2 Read` **`106.30–115.12 ms`** (`0.73–0.79x`, `rep=0`, `21.3 MiB` `-24%` RSS, `380–390 ms` CPU `-21%`, beating shipped `inmem-read` `127.14 ms` and `inmem-lent` `131.29 ms`!). Paired `v2 lent`: `105.07–114.39 ms` (`20.5 MiB`).
- **`wikidata-x4` (T=4):** `ship stream-read` `524.80 ms` (`38.1 MiB`) -> `StreamPool v2 Read` **`434.16 ms`** (`0.827x`, `rep=0`, `23.4 MiB` `-39%` RSS, beating shipped `inmem-lent` `495.28 ms`).
- **`i9-text` (T=4, 8 blocks):** `ship` `wall=34.40 ms, last=31.61 ms` -> `v2` **`wall=30.67 ms, last=30.00 ms`** (`ov_try=0`, beats `ship` on BOTH `wall` and `last_byte`!).
- **`i9-records` (T=4):** `35.59 -> 34.37 ms` (`24.7 -> 24.3 MiB`, `w=2`).
- **`i9-random` (T=4):** `36.53 -> 32.50 ms` (`w=2`).
- **`i9-runs` (T=4):** `7.60 -> 7.14 ms` (`w=0, f=0`, `10.2 MiB`).
- **`i9-onebyte` (T=4):** `14.73 -> 11.14 ms` (`w=0, f=0`, `14.3 -> 11.9 MiB`).
- **`i9-pattern` (T=2):** `17.19 -> 16.60 ms` (`StreamDecoder`, `threads >= 4` admission -> zero regression).
- **`i9-pattern` (T=4):** `17.13 -> 17.72 ms` (`last=17.12` vs `16.95`, `w=3, f=0`; on 10T, `w=5, f=0` = 1 wave matching `ship`'s 6 active workers with 2 fewer threads).

### Evidence-repriced physical i9-10900K forecast (NOT assumed additive gains)

Anchored directly to attempt 1 (`35.35 ms` `Read`, `5.93 GB/s`) and `v0.5.42` shipped `parallel_in_memory` controls (`34.10 ms` `Read` / `6.15 GB/s`; `29.80 ms` `fill_buf` / `7.04 GB/s`):

- **`wikidata` x1 `cand-D` (`Read`, 10T):** **`29.5–32.5 ms` (`6.45–7.11 GB/s`, ratio `0.75–0.83`)**, beating shipped `parallel_in_memory Read` (`34.10 ms`) from an ordinary streaming `File` without assuming `8.00 GB/s` is reached on `Read` unless L3-resident copy eliminates the entire 4.3 ms `Read`–`fill_buf` gap.
- **`wikidata` x1 `cand-lent-D` (`fill_buf`, 10T):** **`26.0–28.5 ms` (`7.36–8.07 GB/s`)** — directly settles on physical i9 whether the remaining gap to 8.00 GB/s is `Read`'s caller copy or 10-core decode contention.
- **`wikidata-x4` (10T):** **`108–120 ms` (`0.77–0.86`)**.
- **`wikidata-h06` (10T):** **`27.5–30.5 ms` (`0.70–0.78`)**.
- **`text` (10T):** `wall` **`0.82–0.92`**, **`last_byte` `<= 1.00` (fixing the +1.51 ms regression)**.
- **`pattern` (10T & 2T):** **`0.92–1.02` at 10T** and **`0.98–1.02` at 2T**.
- **Peak RSS (10T):** **`<= 1.05x`** across all 9 corpora (eliminating attempt 1's `+21–26%` RSS growth on `wikidata`, `wikidata-h06`, `runs`, `records`, `random`).
