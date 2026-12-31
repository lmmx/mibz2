claim: explore--streaming-8gbs
by: antigravity
outcome: partial
evidence: `evidence` branch at cb773e762, bench-streaming-8gbs-i9/20261231T115221Z-7cd5ba61c667-batch-0003.tar.gz (sha256 5f3dbec898bda013a6b01d142e72068767509608a34627acae48cf277e1df561); PR #4199 at 7cd5ba61c667f8ca0e67d969c1356f7a295a3368; review 6573666172; independent readback comment 8256396968

# Streaming 8 GB/s attempt 1 readback: LOSS (5.93 GB/s on Wikidata x1; pattern +8.7%, text last-byte +1.51 ms)

`bench-streaming-8gbs-i9` completed all four batches (11:52 to 12:11 UTC, 4,608 scored decodes across 128 paired rounds in default `D` and JCC32 `J` layouts). All four batch archives match their published SHA-256 digests (`42e124e7aacc`, `6f00fbc99aac`, `dd99546b6a3d`, `5f3dbec898bd`), every output hash matches, and offline re-scoring at the exact pin reproduces the registered verdict: **LOSS** (`reached_8gbs: false`). No waiver is sought; the `LOSS` stands verbatim.

**Budget accounting:** attempt 1 spent **954.03 s** of the frozen **3,000 s** investigation ceiling, leaving **2,045.97 s (~34.1 min)** for one decisive repaired qualification inside `explore--streaming-8gbs`.

## Measured i9-10900K results (`stock-D -> cand-D`, unrestricted 10 threads)

- **Wikidata x1 (primary):** wall `39.20 -> 35.35 ms` (**5.35 -> 5.93 GB/s**, pooled ratio `0.9024 [0.8968, 0.9080]`, D `0.9036`, J `0.9012`), `drop` `0.923 -> 0.229 ms`, `cpu` `237.1 -> 258.7 ms` (`1.089x`), occupancy `6.06x -> 7.39x`, median RSS `35.8 -> 43.4 MiB` (`peak_rss` max ratio `1.088x`).
- **Wikidata x4:** wall `140.30 -> 127.95 ms` (pooled `0.9047 [0.8986, 0.9108]`), `drop` `1.128 -> 0.428 ms`, `cpu` `908.6 -> 981.4 ms` (`1.078x`), occupancy `6.47x -> 7.73x`, `peak_rss` `1.059x`.
- **Wikidata h06:** wall `39.50 -> 30.85 ms` (pooled `0.7903 [0.7842, 0.7965]`), `drop` `0.834 -> 0.228 ms`, `cpu` `218.3 -> 252.0 ms` (`1.151x`), occupancy `5.52x -> 8.18x`, `peak_rss` `1.261x`.
- **pattern (MATERIAL LOSS):** wall `6.70 -> 7.20 ms` (J `6.60 -> 7.30 ms`, pooled **`1.0870 [1.0770, 1.0972]`**), `cpu` `28.0 -> 31.2 ms` (`1.122x`), `peak_rss` `1.004x`.
- **text (hidden last-byte regression):** wall `16.00 -> 15.00 ms` (pooled `0.9449 [0.9383, 0.9515]`) solely because `drop` shrank `2.897 -> 0.406 ms`, while **`last_byte` worsened `13.10 -> 14.59 ms` (+1.51 ms)** with `+32.6%` CPU (`56.4 -> 74.7 ms`), `peak_rss` `1.097x`.
- **runs:** `4.00 -> 3.80 ms` (`0.9512 [0.9426, 0.9599]`), `peak_rss` `1.262x`.
- **records:** `16.80 -> 15.20 ms` (`0.9484 [0.9309, 0.9663]`), `peak_rss` `1.132x`.
- **random:** `16.50 -> 14.90 ms` (`0.9201 [0.9098, 0.9305]`), `peak_rss` `1.121x`.
- **onebyte:** `6.40 -> 5.20 ms` (`0.8067 [0.8017, 0.8118]`), `peak_rss` `0.908x`.

## Forecast miss and isolated root causes

Attempt 1 forecast `27.14 ms` (`7.73 GB/s`) by assuming additive gains across levers L1-L5, whereas `cand-D` landed at `35.35 ms` (`5.93 GB/s`)—slightly slower than shipped `v0.5.42` `parallel_in_memory Read` (`34.10 ms`, `6.15 GB/s`; `fill_buf` `29.80 ms`, `7.04 GB/s`). Controlled paired `Read` vs `fill_buf` diagnostics (`stream_diag`) against shipped `v0.5.42` isolated five concrete defects:

1. **Concatenated stream `EOS` repair bug (`rep=11` on `wikidata`, `rep=47` on `wikidata-x4`):** `Scanner::at_block()` returned `Ok(None)` at every `END_MAGIC` stream boundary, discarding the worker-decoded block at `cands.front()` and re-decoding it serially on the calling thread via `next_compact` + `decode_owned`. Fixing `at_block()` reduces `rep` to `0`.
2. **Pre-`perhaps()` allocation of `ROOM` (`1.42 MiB`) and `ranks.strips` (`450 KiB`) in `par_fused.rs`:** `text` (8 non-Open blocks) allocated and faulted `ROOM` + `strips` on all 8 blocks before `Front::read` checked `perhaps()`. Lazy allocation inside `Front::read_lazy` eliminates 100% of `ROOM`/`strips` allocation on non-Open blocks (`ov_try=0`).
3. **`FallbackGate(6)` throttling `text`:** already shown to lose on i9 in `bench-stream-pool-gate-i9` (`text 1.178`, `pattern 1.128`), `FallbackGate(6)` capped 8-block `text` to 6 concurrent worker walks, forcing 2 waves instead of 1 on 10 cores.
4. **Excess startup workers + `T=2` admission:** `7cd5ba61` spawned 9 workers + 1 feeder on 6-block `pattern` (314 bytes) and 1-block `runs`/`onebyte`, and admitted `threads=2` (causing CI `+24%` on `pattern` at 2T). Backlog-driven worker spawning (`ensure_workers(pending - 1)`), zero feeder when the entire file fits in `FIRST_CHUNK`, and `threads >= 4` admission eliminate excess threads and 2T regressions.
5. **L3 residency bypass (`floor = cores + 2 = 12`):** bypassing `READY_BYTE_CAP` until 12 ready blocks (`10.8 MiB`) + 10 in-flight `ROOM` buffers (`14.2 MiB`) overflowed L3 cache (`20 MiB` on i9), inflating copy latency, page faults, and RSS. Strict `ready_byte_cap` (`4 MiB`), tighter `free_cap`, and `steal_byte_cap` (`2 MiB`) cut VM `copy` time by 31% and RSS by 24-39% (`wikidata` `145.3 -> 106.3–115.1 ms`, `28.3 -> 21.3 MiB`; `text` beats stock on both `wall` and `last_byte`).

## Next

Retire the completed `bench-streaming-8gbs-i9` row, rebase PR #4199 onto `v0.5.42` (`origin/master`), implement `StreamPool v2` with C4 (`src/placed/contiguous.rs`) untouched and zero new `unsafe`, and register one decisive follow-up qualification (`bench-streaming-8gbs-v2-i9`, budget `<= 1,800 s` inside the remaining `2,045.97 s`) pairing `cand-read` (`Read`), `cand-lent` (`fill_buf`), shipped `v0.5.42` `parallel_in_memory` controls, `text` last-byte check, and `pattern` at both 2T and 10T under evidence-repriced forecasts.

incidents: none
