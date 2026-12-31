claim: explore--streaming-8gbs
by: antigravity
outcome: done
evidence: `evidence` branch at 3f170c767bc7, bench-streaming-8gbs-v2-i9/20261231T215404Z-3f8d18710709-batch-0000.tar.gz (sha256 9e0ac26e51d3a72dd0855825c87250e0308c2fbb51ddef1d7e4795b166c1908d) and batch-0001.tar.gz (sha256 9312b0cc325dce73b05fd462a02d421d2d936dc3bcf71c1cb9b1ae28e012f32e); PR #4199 at 3f8d187107096ac7107122d338832d67f16c6308 (candidate 84c06c7bcbb7); registration digest ffb1ecf7566838b45a0074a8cc2d319348993e82271338950db4c0f03b1d4097; independent review 6577838425

# Streaming 8 GB/s attempt 2 (`StreamPool v2`) readback: LOSS (5.52 GB/s on Wikidata x1; timing guards repaired, RSS gate lost, stop confirmed)

`bench-streaming-8gbs-v2-i9` completed both cooperative batches (21:54–22:17 UTC, 6,480 scored decodes across 60 paired rounds = 5 balanced 12-round cycles, 6 arms, 9 corpora, 10T and 2T, zero overruns). Both batch tarballs match their published SHA-256 digests (`9e0ac26e51d3`, `9312b0cc325d`), every output BLAKE3 hash matches identically across all 6 arms, and offline re-scoring at the exact pin reproduces the registered verdict: **LOSS** (`reached_8gbs: false`). Attempt 1's registered `LOSS` (`7cd5ba61`) stays preserved verbatim; no waiver is sought for either attempt.

**Budget accounting:** attempt 2 spent **1,330.32 s** (`765.71 s` batch 0 + `564.61 s` batch 1, within `budget_seconds = 1900`). Cumulative investigation spend is **2,284.35 s** of the frozen **3,000 s** ceiling (`954.03 + 1,330.32 s`), leaving `715.65 s` unused.

## Measured i9-10900K results (`stock-D -> cand-D`, unrestricted 10T; 60 paired rounds)

- **Wikidata x1 (primary, `209.7 MB`):** ordinary `Read` wall `39.10 -> 38.00 ms` (**5.363 -> 5.518 GB/s**; J `39.40 -> 37.90 ms`, **5.322 -> 5.533 GB/s**; pooled **`0.9690 [0.9594, 0.9788]`**, `+3.1%`), `last_byte` `38.10 -> 37.82 ms`, `drop` `0.943 -> 0.155 ms`, `cpu` `236.2 -> 245.0 ms` (`1.024x`), occupancy `6.04x -> 6.45x`, median RSS `35.78 -> 44.44 MiB` (`peak_rss` **`1.212x`**, RSS LOSS).
- **Wikidata x1 paired controls:** `cand-lent-D` (`StreamPool v2` `fill_buf`) wall `37.65 ms` (`5.570 GB/s`, `cand-lent/cand-read = 0.9981 [0.9698, 1.0272]`), `fs::read 4.09 ms`, **in-mem span `33.37 ms` (`6.28 GB/s`)**, `cpu 233.8 ms`, occ `6.21x`, RSS `53.54 MiB`; shipped `v0.5.42` `inmem-D` (`parallel_in_memory Read`) wall `39.00 ms` (`5.377 GB/s`, `cand-read/inmem-read = 0.9694 [0.9493, 0.9899]`), `fs::read 4.11 ms`, in-mem span `34.06 ms` (`6.16 GB/s`), `cpu 285.7 ms`, occ `7.33x`, RSS `55.23 MiB`.
- **Wikidata x4:** wall `140.00 -> 143.00 ms` (pooled `1.0010 [0.9926, 1.0093]`, flat), `cpu` `906.8 -> 931.7 ms`, occ `6.48x -> 6.52x`, `cand-lent-D` `142.95 ms` (`fs::read 16.20 ms`, in-mem span `126.67 ms` / `6.62 GB/s`), `inmem-D` `140.50 ms` (in-mem span `121.72 ms` / `6.89 GB/s`), `peak_rss` **`1.387x`** (`42.66 -> 58.75 MiB`, RSS LOSS).
- **Wikidata h06:** wall `39.55 -> 31.80 ms` (pooled **`0.7985 [0.7816, 0.8157]`**, `-20.2%`, beating `inmem-D` `35.45 ms` by `-10.6%`), `cpu` `218.0 -> 242.2 ms`, occ `5.51x -> 7.62x`, `peak_rss` **`1.235x`** (`33.75 -> 42.34 MiB`, RSS LOSS).
- **text (repaired):** wall `16.00 -> 13.60 ms` (`0.8490 [0.8448, 0.8533]`, `-15.1%`), `drop` `3.051 -> 0.366 ms`, **`last_byte` `12.980 -> 13.215 ms` (`+0.235 ms`, pooled `1.0182 [1.0146, 1.0219]` <= `1.030`, PASS vs attempt 1's `+1.51 ms` LOSS)**, `cpu` `56.35 -> 73.60 ms` (`1.309x`), `peak_rss` **`1.109x`** (`56.72 -> 62.61 MiB`, RSS LOSS).
- **pattern 10T & 2T (repaired):** 10T wall `6.70 -> 7.00 ms` (pooled **`1.0279 [1.0089, 1.0474]`** <= `1.030`, PASS vs attempt 1's `+8.7%` LOSS), RSS `0.966x`; 2T (`threads >= 4` keeps `StreamDecoder`) pooled **`0.9950 [0.9846, 1.0055]`** (PASS vs CI's `+24%` LOSS), RSS `1.008x`, `cpu_ratio 1.000`.
- **Other 10T guards (all faster, zero `material_secondary_losses`) & 2T breadth:** `records` `16.70 -> 14.60 ms` (`0.8843`, RSS `0.987x`), `random` `16.40 -> 14.30 ms` (`0.8757`, RSS `1.067x`), `runs` `4.10 -> 3.20 ms` (`0.7767`, `cpu -17.1%`, RSS `1.067x`), `onebyte` `6.40 -> 4.60 ms` (`0.7097`, `cpu -21.4%`, RSS `0.852x`). All 9 corpora at 2T are neutral (`[0.995, 1.009]`, RSS `[1.000, 1.021]`).

## Forecast reconciliation and why we stop

Attempt 2 forecast `wikidata@10T` ordinary `Read` at `0.75–0.83` (`6.45–7.11 GB/s`), `cand-lent/cand-read` at `0.85–0.94`, and `peak_rss <= 1.05x`. The physical i9 decisively resolved every lever:

1. **4 MiB `READY_BYTE_CAP` starved 10-core occupancy on heterogeneous Wikidata blocks:** Removing `floor = 12` left only ~4.5 decoded blocks of headroom for 9 workers. On 4-core VM (`4.5 >= cores`) workers never stalled, so VM gains did not transfer to 10 cores: `wikidata@10T` occupancy fell from `7.39x` (attempt 1, `35.35 ms` / `5.93 GB/s`) to **`6.45x` (`38.00 ms` / `5.52 GB/s`)**, and `wikidata-x4` fell from `7.73x` (`127.95 ms`) to **`6.52x` (`143.00 ms`)**, whereas uniform-block `wikidata-h06` stayed at **`7.62x` (`31.80 ms`, `-20.2%`)**.
2. **Caller-buffer copy (`Read` vs `fill_buf`) is not the missing 2+ GB/s:** Paired `cand-lent-D` vs `cand-D` measured `37.65 vs 38.00 ms` (`0.9981 [0.9698, 1.0272]`) with only `11.2 ms` single-thread CPU delta (`233.8 vs 245.0 ms`, `4.5%`). Excluding `4.09 ms` `fs::read`, `cand-lent-D` (`33.37 ms` / `6.28 GB/s`) already matched or beat shipped `inmem-D` (`34.06 ms` / `6.16 GB/s`; `38.00 vs 39.00 ms` end-to-end).
3. **RSS vs occupancy is an inherent 10-core pool trade-off:** Even with the starved `4 MiB` cap, 9 concurrent workers + reusable decode buffers hit `1.212–1.387x` peak RSS on Wikidata; raising the ready cap back to `10–12 MiB` recovers only ~`6.0–6.5 GB/s` at higher RSS, not `8.00 GB/s`.
4. **Core decode CPU bounds ordinary streaming `Read` well below 8 GB/s:** At `234–245 ms` total CPU per `209.7 MB` plus `~4.1 ms` `File::read`/scan/delivery overhead, even `wikidata-h06`-class `7.6–7.8x` occupancy yields `~31 ms` (`~6.8 GB/s`). Reaching `8.00 GB/s` (`<= 26.21 ms`) on ordinary `BzReader::parallel` `Read` requires cutting per-block core decode CPU by **~20%** (`240 -> <= 195 ms`), not further pool scheduling or copy-avoidance changes.

**Disposition:** Stop `explore--streaming-8gbs` cleanly without a waiver or further physical spend. PR #4199 remains unmerged (branch `research/streaming-8gbs` stays reachable at `3f8d18710709` for evidence provenance); the completed `bench-streaming-8gbs-v2-i9` queue row is retired.

incidents: none
