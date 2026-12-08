# Constructor pre-screen: fusion with the RLE2 pass (derived-BWT lead 0b)

- **Date:** 2026-12-07. **Investigation:** `permutation-constructor-golf--rle2-fusion-marginal-price`,
  mechanism `rle2-run-emission-marginal-price`.
- **Kind:** input-stage pricing and paper pre-screen; no constructor built, no catalogue row.
  **Disposition: FUSION-CHEAP, already shipped; no fused derived constructor admissible on input cost.**
- **Frozen registration:** [`registration.md`](../../../research/permutation-constructor-probes/rle2-fusion-marginal-price/registration.md),
  commit `3c0e7077`, SHA-256 `15d55765bccadd9c26b4f0c944af2db3955e168a502d50ba328459aa0d36a69d`, before any data.
- **Record and raw evidence:** [`README.md`](../../../research/permutation-constructor-probes/rle2-fusion-marginal-price/README.md),
  `data/run.tsv` (431 blocks × 3 arms × 7 repeats), `data/summary.txt`, `data/SHA256SUMS`.
- **Input:** `wikidata.bz2` SHA-256 `82f65ace…c29915` from `bench-data` `a0692452`, all 431 blocks.
- **Machine:** 4-vCPU KVM, Xeon @ 2.30 GHz (AVX2), `rustc 1.99.1`, CPU 0. Not the i9.

## Result

- Exact on 431/431 blocks: `runs::front`'s records expand to `mtf::mtf`'s `L`, and merged across
  127-row cuts they equal `L`'s maximal runs.
- `front/mtf = 0.373` (per-repeat 0.375–0.385), 0.154 against 0.412 ns a row. The post-hoc route
  (`L`, then a run scan) costs 2.49× `mtf`. The cell is valid (spread 1.036). This repeats the
  10 November 0.409 (`docs/journal/2026-11-10-run-front-production.md`) on current code.
- Identity: `r = literals + [block opens with RUNA/RUNB]` (430 blocks `r = literals`, one `n = 1`
  block `+1`). The registration's `literals + 1` was misstated and is reported as it fell.

## What it means

Open reads runs (`InverseBwt::reads_runs`), and `decode_block` routes every `takes_runs` block
through `runs::front`, so the shipped decoder's input is already the RLE2-fused run records.
Fusion supplies only depth-zero data: records, counts and `LF` at run granularity (`runs::fill`).
That data is Open's own input. A derived column `L_D` needs return words, which depend on the
orbit and so need traversal. Fusion is therefore symmetric between Open and any derived
constructor, and it cannot narrow their measured 2.46–3.00× gap. Lead 0b stays open only for a
fused orbit-dependent datum that names the Open edges it displaces (lead 0r).
