# `interval-first-elimination-bound`

Standalone `#![forbid(unsafe_code)]` research crate for
`decoder-composition--interval-first-elimination-bound` (owner line III-T1): can any elimination
order that leaves Open's residual singletons until last keep the intermediate map at 6.1 or more
rows per affine one-code piece? No edits to root `src/` or `Cargo.toml`. `src/corpora.rs`,
`src/open1.rs`, `src/open2.rs`, `src/packed.rs` and `src/pairs.rs` are copies from
`piecewise-pair-composition` at `6c750482`; `src/main.rs` adds the `bound`, `bound-held`,
`prefix` and `prefix-held` modes.

```bash
cargo build --release
B=./target/release/interval-first-elimination-bound  # windows dir from origin/bench-data:windows/wikidata-20261019
$B bound       <windows_dir> <cache.bz2>   # train [0..117)
$B bound-held  <windows_dir> <cache.bz2>   # held-out [117..233), run once for the verdict
$B prefix-held <windows_dir> <cache.bz2>   # outside the verdict: pieces keyed without the final byte
```

See [registration.md](registration.md) and [RESULTS.md](RESULTS.md).
