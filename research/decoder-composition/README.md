# decoder-composition: investigation record

This directory keeps the append-only investigation log (`LOG.md`) and raw outputs (`results/`) for the claim `decoder-composition-capability`.

The executable challenger (a standalone research crate with arms `check`, `census`, `bench`, `rss` and `finder`) is preserved on the remote branch `preserve/decoder-composition-capability-20261202-c2ed63-code` at commit `7f666d7d6f1546f260ff24d7899c9b6ef38c9f67`, under `research/decoder-composition/`. It is not merged into master because it contains about 100 `unsafe` sites (an AVX2 magic finder and copied OutQ/lane kernels) that have not had the RULES B5 safety argument, Miri/fuzz/mutation testing or adversarial review. Any production path built from it carries those obligations.

Reproduce:

```sh
git fetch origin preserve/decoder-composition-capability-20261202-c2ed63-code
git checkout 7f666d7d6f1546f260ff24d7899c9b6ef38c9f67 -- research/decoder-composition
bash bench/corpus.sh                                   # corpora/wikidata.bz2, SHA-256 checked
cargo build --release --example ab && target/release/examples/ab gen corpora/gen4 4 && cp corpora/wikidata.bz2 corpora/gen4/
(cd research/decoder-composition && cargo build --release)
research/decoder-composition/target/release/decoder-composition check corpora/gen4
research/decoder-composition/target/release/decoder-composition bench corpora/gen4 --rounds 15 --unpinned --arms prod_open_w3,unfused_pool_t4,fused_pool_t4
```
