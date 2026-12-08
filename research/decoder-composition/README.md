# decoder-composition: investigation record

This directory keeps the append-only investigation log (`LOG.md`), raw outputs (`results/`), and reproducible `#![forbid(unsafe_code)]` demand-driven crate (`demand-driven/`) for the claim `decoder-composition-capability`.

## Preserved branches (V1–V8, SIMD `unsafe` unreviewed for B5)

The V1–V8 challenger (with arms `check`, `census`, `bench`, `rss` and `finder`) is preserved on two remote branches under `research/decoder-composition/`:
- V1–V6 baseline: `preserve/decoder-composition-capability-20261202-c2ed63-code` at `7f666d7d6f1546f260ff24d7899c9b6ef38c9f67`.
- V7+V8 (adaptive `u16` Runs rescue, fused zero-permute/zero-shift `RleCrcStream` post-walk, and chunked-input streaming seam-aware equal-core pool): `preserve/decoder-composition-capability-20261202-v7v8-code` at `4f2f08882c5ed55b2c0271d1025274b4406494d3`.

Neither V1–V8 branch is merged into master because the prototype crate contains unreviewed SIMD `unsafe` sites (`finder.rs`, `chunk_mtf.rs`, `adaptive_mtf.rs`, `seg_runs.rs`). Any production path built from it carries RULES B5 obligations.

## Reproducible on `master` (V9–V11, `#![forbid(unsafe_code)]`)

`demand-driven/` implements the 2 December owner-directed demand-driven selective construction & consumption challengers (`V9` pure demand-driven forward `FL` interval exchange + bounded `128 KiB` reuse-gated cache + direct `RleCrcStream`, `V10` forward-`FL` selective `Open` with lazy low-reuse fallback, and `V11` tandem-endpoint demand-patched `FL` with `64 KiB` unified-tag16 dictionary) against matched `mibz2::bwt::OpenCells` and `mibz2::bwt::Segmented` controls:

```sh
cargo test --release --manifest-path research/decoder-composition/demand-driven/Cargo.toml
cargo build --release --manifest-path research/decoder-composition/demand-driven/Cargo.toml
research/decoder-composition/demand-driven/target/release/demand-driven check <corpora/gen1>
research/decoder-composition/demand-driven/target/release/demand-driven census <corpora/gen4>
research/decoder-composition/demand-driven/target/release/demand-driven block-bench <corpora/gen4> --rounds 9
```
