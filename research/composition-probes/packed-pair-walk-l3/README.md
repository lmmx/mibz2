# `packed-pair-walk-l3`

Standalone `#![forbid(unsafe_code)]` research crate for `decoder-composition--packed-pair-walk-l3`:
selective pair doubling of Open's retained map (8-byte broadword records; pair codes in shipped
4-byte edges), its exactness gate and its timing. No edits to root `src/` or `Cargo.toml`.
`src/corpora.rs`, `src/open1.rs`, `src/open2.rs` are unmodified copies from
`iterated-open-contraction` at `408fba1c`.

```bash
cargo test --release
cargo build --release
B=./target/release/packed-pair-walk-l3   # windows dir from origin/bench-data:windows/wikidata-20261019
$B census  <windows_dir> <cache.bz2>      # train census
$B exact   <windows_dir> <cache.bz2>
$B floor   <windows_dir> <cache.bz2>      # round-cost floor diagnostic
taskset -c 1 $B bench <windows_dir> <cache.bz2> {train|held} {l2|l3} 9
```

See [registration.md](registration.md) and [RESULTS.md](RESULTS.md).
