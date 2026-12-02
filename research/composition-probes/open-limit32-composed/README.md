# open-limit32-composed: Open's thin-strip LIMIT 16 -> 32 in the whole decoder

Investigation `decoder-composition--open-limit32-composed` (hold of the same name), drawing on
[explore-open-limit-landscape](../../../docs/notebook/2026-12-02-explore-open-limit-landscape/README.md)
@f9113c95. That probe measured only the Open kernel (Callgrind Ir and 1T paired wall on its
233 Open Wikidata blocks): `LIMIT = 32` with a `w > 16` OutQ16 fast path and a recalibrated
`Cap::dense` cut Open Ir by 3.34% and Open wall by ~2.5% (VM). The question here is whether that
survives in the **whole decoder** (headers, scan, MTF, routes, walk, RLE1, CRC, the parallel
reader) on real `wikidata.bz2`, and what it costs elsewhere.

Branch-only research: the candidate is `limit32.patch` applied to master `f9113c95`. Nothing
here changes `src/` on master (`src/open.rs`/`src/open/outq.rs` are owned by
`default-a5a6a-fast-build` while it is held); an adoption would go through that surface's owner
and the ordinary C6 gates.

## The patch (`limit32.patch`)

1. `open::LIMIT` 16 -> 32.
2. `OutQ16::push` (shipped unguarded path): a second fast branch for `17 <= w <= 32` writing one
   fixed 32-rank iota block when `f + 32 <= C`, so 17..32-row thin runs avoid `push_slow`
   (the probe's "coupled invariant #1": without it they all go cold, +15.7% Pass1 Ir).
3. `Cap::dense`: `DENSE_M` 256,000 -> 288,000 and the ratio 0.27 -> 0.30, so the dense
   Wikidata blocks whose retained rows grow at LIMIT 32 (probe max m 258,542) stay in
   OpenCells (the probe's "coupled invariant #2"); high-m/n text blocks (m/n ~0.42) still
   route to Segmented.
4. `mtf-fold`'s guarded `push_thin_fast` defers `w > 16` to `push` (research feature only;
   keeps that build correct).

## Frozen before data (2 December 2026, ~17:10Z)

- **Exactness:** candidate `cargo test --release --lib` passes; every `ab` run's output hash is
  identical across arms on every file (ab checks it).
- **Measurement:** `examples/ab` built once per arm (base = master f9113c95, cand = patch),
  `ab run --arms mibz2,cand@CAND_AB --threads 1,4 --rounds 12` on `wikidata.bz2`
  (bench/wikidata.json, SHA-256 checked, 431 blocks, 209.7 MB decoded) and on the `ab gen`
  corpora at default scale; this 4-vCPU cloud VM, default codegen, idle-gated by ab's
  `--max-busy` default.
- **Decision:** PROMISING (worth an i9 confirmation through the surface's owner) only if all hold:
  (a) wikidata 1T paired wall ratio cand/base geometric-mean 95% CI upper bound < 1.000;
  (b) wikidata 4T CI upper bound <= 1.005;
  (c) wikidata 4T peak-RSS median ratio <= 1.01;
  (d) every other corpus at 1T and 4T has point ratio <= 1.02.
  Otherwise NO WHOLE-DECODER GAIN for this patch on this VM, recorded as a scoped finding.
- **Budget:** about 2 hours wall; at most two distinct rescue variants (e.g. LIMIT 24) if (a)
  fails narrowly with an identified cost; no unchanged rerun to pass.

## Log

### 1. Candidate tests (17:15Z)

`cargo test --release --lib` on the candidate: 219 passed, 4 failed, 2 ignored. Every failing
test's exactness assertion (`out == plain(...)`) passes before it fails; the failures are
fixture calibrations to LIMIT 16, not wrong output:
- `open::dense::dense_band_gate_edges`: pins `Cap::dense` (expects m 243,000 at the test's n;
  the patch gives 270,000), the intended change.
- `open::b5::wide_links_on_full_blocks`: "0 thick strips": its mean-40 synthetic column has
  no strip wider than 32, so the wide-link path it exists to cover is not reached.
- `open::mux::regions_live_before_their_last_read`: poisoning `OrderBeforeNodes` goes
  undetected on the n = 900,000 column for the same reason (no thick strips use the order).
- `open::b5::queues_fit_in_out_on_full_blocks`: 888 overflow chunks (expects 0) on a
  synthetic mean-60, 12-byte-alphabet full block: at LIMIT 32 most of its rows are retained,
  so the thin queues outgrow `out` and spill to `Spill::ovf` (extra heap on such blocks). Real
  Wikidata's max m (probe: 258,542 of ~900k) fits; a production version must re-fixture these
  four tests and price the spill on run-heavy inputs.
