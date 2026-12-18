# Whole-output timing fidelity: read, API return and verification split out of `wall`

`ab`'s whole-output arms now record `read_s`, `api_s` and `verify_s` beside an unchanged `wall`, and the streaming arms `last_byte_s`; the harness's serial hash of the returned buffer costs a near-constant ~37 ms per 210 MB here (~5.7 GB/s) whatever the thread count, so its share of whole-output `wall` grows as the decode speeds up.

Claim `whole-output-timing-fidelity`; owner direction 14 December 2026, strand 2 (#3350).

## The problem

`mibz2-whole`, `mibz2-whole-append` and `mibz2-oneshot` time `std::fs::read` + the decode call + `Hash::update` over the whole output in one region. The streaming arms hash each 4 MiB read on the reader thread while workers decode, so their consumer cost is overlapped and cache-warm; the whole-output arms pay theirs serially, after return, as a DRAM re-read of the entire `Vec`. So `wall` vs `wall` compares *consumed* boundaries correctly (both include a real consumer) but says nothing about how fast `decode_parallel` returns, and the recorded 0.5.26 whole-output figure (Wikidata 209,700,196 B in 86–87 ms at 8–20T, 2.4 GB/s; bundle 2027a69e) is not the API's return throughput.

## What changed (examples/ab.rs only)

- `whole()` runs a whole-output arm and marks after the file read, after the call returns and after the hash. `drain()` marks the read that returns EOF.
- The child record gains `read_s`, `api_s`, `verify_s` (whole arms) or `last_byte_s` (streaming arms), on the same `Instant` clock, inside the existing region. `wall`, `cpu`, `hash` and the region's extent are unchanged, so every scorer, History asset and recorded bundle keeps its meaning. Program arms and unmarked arms emit nothing.
- Boundaries, as the header now states: `read_s + api_s` = public-API return latency on a file read whole; `verify_s` = the verification a whole-output consumer pays serially; `wall` = total elapsed. Compare `wall` with `wall`, or a whole arm's `read_s + api_s` with a streaming arm's `last_byte_s` *less its consumer's hash*; never a mixture, and no span replaces `wall` as a throughput figure.
- Tests: `marks_tests::whole_spans_partition_inside_wall`, `marks_tests::whole_marks_in_order` (spans ordered, inside `wall`, hash unchanged).

## Local split (indicative only: 4-vCPU Xeon @ 2.1 GHz, synthetic Wikidata-shaped JSON)

Corpus: 210,000,456 B of generated JSON entities, `bzip2 -9` to 11.9 MB (much more compressible than real Wikidata; not the primary workload). 5 interleaved rounds, medians, every run's hash identical (`research/whole-output-timing-fidelity/local-sweep.jsonl`).

| T | arm | wall ms | read | api | verify | verify share | return GB/s | wall GB/s |
|---|---|---|---|---|---|---|---|---|
| 1 | whole | 919.8 | 6.8 | 862.3 | 38.0 | 4% | 0.24 | 0.23 |
| 2 | whole | 517.3 | 7.3 | 458.9 | 39.5 | 8% | 0.45 | 0.41 |
| 4 | whole | 366.7 | 6.8 | 312.5 | 37.5 | 10% | 0.66 | 0.57 |
| 4 | whole-append | 366.5 | 7.4 | 308.2 | 37.4 | 10% | 0.67 | 0.57 |
| 4 | streaming (`mibz2`) | 295.4 | — | — | — | — | (last byte 294.0) | 0.71 |

Streaming teardown after the last byte is 0.9–1.4 ms. A standalone run of the same `Hash` over a 209.7 MB buffer measured 30–39 ms (5.4–6.9 GB/s) on this machine.

## What it implies for the i9 (estimate, not a measurement)

`verify_s` is set by single-core DRAM read bandwidth, not by the decoder, so it does not shrink with threads. On the i9 at 86 ms whole-output `wall`, a hash at the i9's single-core read bandwidth (order 10–13 GB/s) would be ~16–21 ms, about 20–25% of `wall`; `read_s + api_s` would then be roughly 65–70 ms, i.e. ~3.0–3.2 GB/s API return throughput against 2.4 GB/s quoted. That is an estimate to be replaced by the next i9 run that uses `ab` (no new workstation recipe registered for it): every whole-output run from now on reports the split directly.

## For the campaign

- Comparing a whole-output architecture with streaming at `wall` is fair (both consume), but the whole-output consumer's serial DRAM re-read is a real cost users pay too if they verify or scan the result single-threaded; a faster `decode_parallel` return does not remove it.
- Reporting 6 GB/s "through a public API" must say which boundary: API return (`read_s + api_s`) or consumed (`wall`). Both are now in every record.
