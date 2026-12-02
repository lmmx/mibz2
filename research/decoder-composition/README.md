# decoder-composition: investigation record

This directory keeps the append-only investigation log (`LOG.md`) and raw outputs (`results/`) for the claim `decoder-composition-capability`.

The executable challenger (a standalone research crate with arms `check`, `census`, `bench`, `rss` and `finder`) is preserved on two remote branches under `research/decoder-composition/`:
- V1–V6 baseline: `preserve/decoder-composition-capability-20261202-c2ed63-code` at `7f666d7d6f1546f260ff24d7899c9b6ef38c9f67`.
- V7+V8 (adaptive `u16` Runs rescue, fused zero-permute/zero-shift `RleCrcStream` post-walk, and chunked-input streaming seam-aware equal-core pool): `preserve/decoder-composition-capability-20261202-v7v8-code` at `4f2f08882c5ed55b2c0271d1025274b4406494d3`.

Neither branch is merged into master because the prototype crate contains unreviewed SIMD `unsafe` sites (`finder.rs`, `chunk_mtf.rs`, `adaptive_mtf.rs`, `seg_runs.rs`) that have not had the RULES B5 safety argument, Miri/fuzz/mutation testing or adversarial review (`rle_crc.rs`, `open/lanes.rs::walk_to_rle_crc`, and `stream_pool.rs` are `#![forbid(unsafe_code)]`). Any production path built from it carries those obligations.

Reproduce (V7+V8):

```sh
git fetch origin preserve/decoder-composition-capability-20261202-v7v8-code
git checkout 4f2f08882c5ed55b2c0271d1025274b4406494d3 -- research/decoder-composition
cargo test --manifest-path research/decoder-composition/Cargo.toml
cargo build --release --manifest-path research/decoder-composition/Cargo.toml
research/decoder-composition/target/release/decoder-composition check corpora/gen1
research/decoder-composition/target/release/decoder-composition bench corpora/gen4 --rounds 11 --pin 0 --arms unfused_local_1t,prod_open_1t,v2_fused_2k_early,v7a_rescue_u16,v7b_fused_postwalk
research/decoder-composition/target/release/decoder-composition bench corpora/gen4 --rounds 11 --unpinned --corpora wikidata,text,random,records --arms prod_open_w1,unfused_pool_t2,stream_unfused_pool_t2,v7b_pool_t2,stream_v7b_pool_t2,stream_v7b_64k_t2
```
