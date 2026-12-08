# Coarse directory result independently verified; current prices remain unknown

- **Claim:** permutation-atlas-valuation.
- **Default baseline:** `10a0022c9179be1fb8b0400874b05d2e4ce780ea`; performance-input fingerprint `fd39ab7da67d46c7d0e8889b3429b237caa6ce5f0f50e3729a6abbd6fbdc0f37`, unchanged from the preceding valuation.
- **New receipt:** `10a0022c9179be1fb8b0400874b05d2e4ce780ea:frontier/atlas/constructors/2026-12-01-band-bipartite-v7-coarse-directory.md`.
- **Disposition:** imported as the scoped `sampled-band-coarse-directory` obstruction; constructor remains **unpriced**, with no new record, target or untried lever. Prior v1–v6 verdicts and all historical products remain intact.
- **Audit boundary:** independent immutable-source and raw-repeat arithmetic, code inspection, and the directory partition test on Rust 1.99.1. No new timings or full real-corpus exactness rerun; the producer's Rust 1.90.0 exactness/parity logs remain archived attestations.

## What the evidence supports

The frozen protocol at `4dfb4171c4843a224295f4aaf1a39b897127c31b` precedes implementation `0ed03c95d90edf36c3a5ee492519d8a379a9c647` on the preserved `research/constructor-coarse-directory` branch. Protocol bytes are unchanged (SHA-256 `a7e18bdfa76cd2202307f8f5fd6f5d3f01687552e88c085a4118d915dd79aec9`), as is the implementation's source tree at the receipt pin. The constructor specializes the same code at directory shifts five and seven; the sampled cut, dictionary, rank, wiring and consumer are shared. A destination directory starts at the containing band for the bucket lower bound and advances through ordered, covering intervals. Since a queried row is no smaller than that bound, forward correction cannot skip its containing band. The existing exhaustive partition/bucket test passes independently, including scales crossing both bucket widths.

The independent `audit.py` reads Git blobs at the receipt pin, checks unique repeat indices, reconstructs constructor totals without double-counting `qdec`, and takes medians of each repeat's summed phases. All **580 raw timing rows** agree with **100 displayed C/E/C+E rows** to their printed precision. All eight primary cells preserve displayed visits, literal fraction, representation, edge bytes and one-use counts. Both archived parity logs contain 4,310 corpus comparisons and three sets of 80 guard comparisons, as reported; this is a log verification, not an independent reproduction of those comparisons.

| Frozen requirement, all eight single-lane cells | Independently verified result |
|---|---|
| At least 5% lower median sort plus census | **1/8**; only baseline WARM LitOnly passes, at 0.935837 of v6. |
| At most 2% higher full constructor plus consumer | **5/8**; baseline FullShort WARM/EVICT64 and LitOnly EVICT64 fail, at 1.028928, 1.064060 and 1.029634. |
| Lower tracked scratch | **8/8**; 18.2–18.7 KiB less, about 1.1%, with the existing estimator's limitations. |

The conjunctive frozen decision is **NO ESTABLISHED BENEFIT / scoped STOP**. A smaller directory is not a demonstrated faster constructor. The scope is exactly this 32-to-128-row change, sampled BandBipartite products, two builds, WARM/EVICT64 regimes and one frozen invocation per build. It does not exclude all coarse directories or index designs. The original receipt already states the appropriate verdict; no correction or unchanged rerun is needed. The source's machine, toolchain, cache and scheduling qualifications remain binding. In particular, EVICT64 is smaller than the exposed LLC and is not a verified cold-cache cell.

## Why no current price or online record follows

The receipt's FullShort/LitOnly products are unchanged between v6 and v7 but are not RePair F1a/F1b/F4a. Historical constructor and consumer numbers from different products, Rust versions or machines cannot supply missing quantities. The diagnostic's forward controls use the standalone probe's existing `open_core.rs`; this audit establishes neither equivalence to the current default constructor nor the default consumer contract. Consequently current matched C0, E0, target prebuilt E and required saving g remain unestablished, and Cmax stays unknown. The catalogue's price and record arrays remain empty.

At this checkpoint, `construction-oracle-lanes-replay` PR #1943 at `860844053657d2dd8d2f91803e76a060f41d067a` and `ideal-parts-model-renewal` PR #1903 at `df852fd7fd649616d0c2f5d884225e2cf40c2aa3` remain open. Their existing review/recovery paths are the smallest dependencies for faithful current phase/model evidence. After those change, a normal valuation acquisition can freeze one matched price cell; another instrumentation claim or synthetic price is unnecessary. Constructor research can independently test the already identified rank/materialisation lever with a new registration, preserving this STOP. Revisit valuation for new receipts or material dependency changes, not the same unchanged missing price.

Reproduce arithmetic with `python3 research/permutation-valuation-probes/2026-12-01-v7-directory/audit.py`; its retained output includes both raw-log SHA-256 values. The reader's catalogue validation and atlas tests pass. No default decoder, acceptance rule, queue or release change is made.
