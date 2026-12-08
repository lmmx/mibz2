# Sparse three-gram consumers enter the atlas; current construction price is still open

- **Claim:** permutation-atlas-valuation.
- **Default baseline:** `b7c881dc938752213c6699e140144d0560b7620a`; performance-input fingerprint `a3608a9babf26a8bebe07d3f11048afc05b7ae1665c9303965333878dfdeac4e`.
- **Receipt:** `6c6cb151ab9874eb71934e934ed35100cfc4dc21:frontier/atlas/products/2026-12-01-return-band-consumer-witness.md`.
- **Disposition:** import three historical measured targets: single-lane and four-lane direct three-gram edges, and single-lane balanced three-gram bands. Add the high-visit F-bucket band obstruction as a separate scoped family record. No price or online constructor record is added.
- **Audit boundary:** immutable-source review, registration ancestry, hashes, all 45 archived summary rows (including the VOID attempt), exact representation arithmetic, and Q1/Q2/Q3 re-evaluation. The source stores median/minimum/maximum, not seven individual repeats; the summaries cannot independently establish paired distributions. Original 240 synthetic and 1,740 corpus exactness checks per build remain archived producer attestations. Independent Rust reproduction did not start because Cargo is unavailable (incident `2026-12-01T202256Z-4db810`).

## What is established, and for which consumer

The registration at `62c5a35045e9591239f067a10e41928ec667efaf` precedes implementation `a8aa7bd326899ad5b83661fb1f6ec2e419d2a28f`; its bytes match the receipt digest. The merged source and summaries match that implementation. The audit verifies the declared source and three TSV hashes and reads the immutable logs. Seven completion markers and both exactness PASS lines occur in each log. All three attempts have identical structural counts and byte totals.

| Literal frozen decision | Independent summary read-back |
|---|---|
| Control spread at most 1.25 | Valid baseline: 1.0863 warm / 1.0346 cold; native: 1.0356 / 1.0251. First baseline remains VOID: warm 1.4220. |
| Q1, four-lane direct edges at most 0.65 of control in every cell | Only `top_3gram_edge_4lane` passes all four build/cache cells, with disjoint repeat ranges and smaller representation. `top_2gram_edge_4lane` fails. |
| Q2, balanced bands at most 0.75 of control in every cell | Only `top_3gram_band_1lane` passes all four cells, including the recorded fast-forward maximum of four. |
| Q3, original versus rank coordinates | Equal 799,383 raw and 960,384 balanced bands; rank adds exactly 2,676 bytes for 223 components. Aggregate summaries support no band saving; per-block claims remain source attestations. |

The imported baseline warm cell is the receipt's reported Haswell VM, one pinned thread, 116 held-out Wikidata blocks, seven interleaved repeats, and per-block warm-up. Its control costs 92.75 ms and 59,792,625 logical representation bytes:

| Target | Warm consumer | Logical bytes | Visits | Offline builder |
|---|---:|---:|---:|---:|
| Three-gram direct edges, one lane | 33.14 ms | 40,774,702 | 2,832,044 | 2,183.4 ms |
| Three-gram direct edges, four lanes | 49.03 ms | 40,787,694 | 2,832,044 | 2,182.4 ms |
| Three-gram balanced bands, one lane | 58.15 ms | 43,345,022 | 2,832,044 | 2,611.7 ms |

The single-lane edge observation is supporting evidence, not a relabelled Q1 PASS: that rule explicitly names the four-lane arms. Native and cold/streaming numbers remain separate cells in the source and audit output; the catalogue's historical scalar does not pool them. The three-gram single-lane consumer is about comparable to the contemporaneous RePair F1b reference (baseline warm 33.14 versus 31.82 ms; native 31.92 versus 33.94 ms), not uniformly faster. All earlier F1a/F1b/F4a observations stay unchanged.

The product contracts are first-return maps of FL on the per-block most frequent three-gram interval plus `orig_ptr`, with ordered source labels and periodic-orbit repetition. The direct form stores four-byte edges, the band form balanced affine transitions plus shared words. Their nonzero one-use dictionary tail distinguishes them from the reused-word RePair targets. Byte totals charge dictionary arrays, transition arrays, sentinels and lane/component metadata; they are logical representation lengths, not allocator capacity, peak RSS or whole-decoder memory. The common output vector is disclosed and reused, not included in those totals. Cold means one 64 MiB eviction sweep before a whole streaming pass, not a demonstrated cache state for every access. Hardware details are the receipt's attestation, not independently recovered environment metadata.

The compact F-bucket band consumer is a meaningful scoped obstruction: baseline warm 198.61 ms at 37,175,276 bytes, versus control 92.75 ms at 59,792,625 bytes. Fewer representation bytes alone do not establish a cheaper consumer. For the same three-gram anchors, direct edges are both faster and smaller than balanced bands in this implementation. That favors a first exact online direct-edge constructor; it does not invalidate generic band operations or every band consumer.

## Current price: the dependency changed

The receipt calls `ctrl_open_fwd_4lane` production Open, but its source constructs a standalone `DictReturnMap` and writes four precomputed quarter-orbit output ranges. It does not call the current production bounded-slab lane consumer. It supplies a useful matched prebuilt control, **not current-default E0**, and its offline builder is not production C0. Therefore none of these consumer differences is a current constructor budget or released speedup. Matching anchor definitions does not establish implementation equivalence.

Since the preceding v7 valuation, PR #1943 has merged: `construction-oracle-lanes-replay` is done and `src/ideal/construction.rs` exposes construction/walk counts and summed worker nanoseconds through `phase_stats`, `take_phase_stats` and `reset_phase_stats`. The performance-input fingerprint changed with those research-feature files. The old statement that pricing must wait for #1943 is now obsolete. PR #1903 remains open and the model matrix remains stale; that still matters to composed application validation, but is not a reason to postpone the first local matched C0/E0/E/g cell once the new counters' scope is checked.

The smallest next normal acquisition is **permutation-atlas-valuation on a Rust-capable runtime**: freeze one current source pin, the exact admitted 116-block population, worker/route, codegen, cache/placement and gain rule; measure production C0 and E0 with the new counters, this exact prebuilt target E, and a matched whole-decode basis for g. Confirm the counters measure the selected production route and charge instrumentation/copy work where applicable. No old i9 gain threshold or another probe's constructor time may fill a missing term. This checkout collected no new timing, so Cmax remains unknown. Constructor golf can separately pursue the direct-edge builder or the observed four-lane long-copy penalty under its ordinary registration.

The new v8 constructor receipt at `b7c881dc:frontier/atlas/constructors/2026-12-01-band-bipartite-v8-transposed-elim-fused-wire.md` remains **pending independent valuation**, not imported here. Its sampled BandBipartite product differs from these three-gram targets and from RePair F1a; neither set of timings supplies the other's missing price. Prior v1-v7 verdicts remain intact.

Reproduce the summary audit with `python3 research/permutation-valuation-probes/2026-12-01-consumer-witness/audit.py`; retained `summary.json` includes immutable source hashes and per-build decisions. Atlas validation and its 13 hermetic tests pass. No decoder, queue, acceptance rule or release is changed.
