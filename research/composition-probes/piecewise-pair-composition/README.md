# `piecewise-pair-composition`

Standalone `#![forbid(unsafe_code)]` research crate for
`decoder-composition--piecewise-pair-composition`: how wide are the pieces on which Open's
retained map, and its `Q1` pair-doubled map, are affine with one code? No edits to root `src/` or
`Cargo.toml`. `src/corpora.rs`, `src/open1.rs`, `src/open2.rs`, `src/packed.rs` and `src/pairs.rs`
are copies from `packed-pair-walk-l3` at `e4c581b9`; `src/main.rs` adds the `pieces` and
`pieces-held` modes.

```bash
cargo build --release
B=./target/release/piecewise-pair-composition   # windows dir from origin/bench-data:windows/wikidata-20261019
$B pieces      <windows_dir> <cache.bz2>   # train [0..117)
$B pieces-held <windows_dir> <cache.bz2>   # held-out [117..233), run once for the verdict
```

See [registration.md](registration.md) and [RESULTS.md](RESULTS.md).
