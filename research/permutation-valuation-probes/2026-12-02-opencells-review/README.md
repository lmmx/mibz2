# Independent review of the production OpenCells price

Review scope: the immutable pricing receipt at `eeb0fa4ee174026d8ac4f2f6546337d8380f9793`, not the eight other receipts it audited. Bounded to raw-data recomputation, source/protocol comparison and one correctness-only replay; no new timings or adoption judgment.

`python3 research/permutation-valuation-probes/2026-12-02-opencells-review/audit.py` reads immutable Git blobs and prints `summary.json`. It checks all 25 manifest entries, all 448 timing rows (including Run 1), distinct repeat identities, route counters, reported medians and constructor budgets. It uses the protocol's **phase C+E** contention gate; the old summarizer uses block outer wall instead. All four Run 2 instrumented cells pass both, so that discrepancy does not change their contention disposition. The pre-data protocol commit `ab41933297ad0ace514f1dc095e6ca3b78a1a927` is the parent of the original result head `224cb1262c4a5784e3cacc1111ed6b6306de57e5`; its pricing subtree is unchanged by squash into `eeb0fa4e`.

For a correctness-only replay, fetch `bench-data` and the protocol commit if absent, then run from the checkout root:

```sh
python3 research/permutation-valuation-probes/2026-12-02-opencells-review/prepare_exactness.py
cargo +1.90.0 build --release --features ideal-construction --manifest-path target/opencells-review/Cargo.toml
target/opencells-review/target/release/opencells-review build-wikidata target/opencells-review-data/wikidata.bz2 target/opencells-review-data/windows/*.bin
target/opencells-review/target/release/opencells-review bench target/opencells-review-data/wikidata.bz2
python3 research/permutation-valuation-probes/2026-12-02-opencells-review/check_exactness.py
```

The preparation script copies the immutable harness and constructor modules, removes the timing section, and exports the compressed held-out stream and reference output. It leaves the mandatory poison-prefilled block comparisons intact. The root dependency was master `43340e7d` during this replay, with the same production performance fingerprint as `edadb7ed`; the compiler/host differ from the timing source. This is a new correctness check, not a replay or replacement of its benchmark binaries. `exactness.json` records the independent libbzip2 comparison and SHA-256 identities. Full corpus reconstruction matches the frozen input digest; all 116 block comparisons and route counters pass.

**Disposition:** numerical audit and independent exactness pass; timing-control provenance is incomplete. Protocol §3 requires a seven-repeat interleaved comparison of instrumented versus uninstrumented binaries. Each immutable TSV instead comes from its binary's own seven-repeat loop (four algorithm arms interleaved *within* the binary). No cross-binary interleaving/order record is present. Consequently the reported feature deltas cannot isolate instrumentation overhead from between-run variation. Native block wall differs by up to +3.20%, exceeding the disclosure threshold. Merely labeling that margin does not establish the required matched control or charge it. Do not import these as protocol-complete `reviewed: true` prices.

The smallest repair is one fresh, pre-data-frozen matched price cell on a sufficiently quiet machine, with alternating instrumented/uninstrumented executions and persisted order, binary/source pins, phase counters, full paid C+E, libbzip2/output digest and the actual emitted-byte count. Reuse the existing harness and this exactness extraction; choose the finite repeat budget before data. It is a diagnostic-control correction, not an unchanged rerun to reverse the existing constructor's guard failure. No new claim or workstation run is necessary. The current host is shared with concurrent workers, and the original Haswell timing host is not this review's runtime; no replacement timings were collected.

Append-only corrections to the original prose: **104,398,845 is the BWT row count; decoded stream length is 104,396,034 bytes**, as every original exactness log already records. The original harness used Segmented as its stream reference and recorded FNV-1a, not the required SHA-256; this independent replay supplies the missing libbzip2 comparison and SHA-256. `peak_scratch_B = 1,667,934` is tracked scratch, excluding persistent map, output and allocator capacity; it must not be silently imported as full peak memory. The saved row `wall_ms` is outer C+E wall, not identically the sum of separately timed phase medians.
