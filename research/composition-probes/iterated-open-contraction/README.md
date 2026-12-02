# `iterated-open-contraction`: Exact `Open^2` / `Open^d` Iterated Strip Contraction & `OneHop` Probe

Standalone `#![forbid(unsafe_code)]` research crate for investigation `decoder-composition--iterated-open-contraction` (zero edits to root `src/` or `Cargo.*`).

## Modules
- `src/open1.rs`: Parameterized Level-1 `Open(L1)` constructor (`Open1Kernel`, 15-byte inline rules + memoized long rules) and shipped-speed 4-lane bounded-slab forward walk (`walk_perm`).
- `src/open2.rs`: Exact general labelled-bijection translation-strip contraction (`Level2Scratch::contract`, `Open^2`/`Open^d`, with spiral contraction, memoized DAG expansion, and live-word-only dictionary pruning), arrival-labelled strip census (`census_strips_arr`), and non-recursive `O(m)` 1-hop strip bypass (`contract_onehop`).
- `src/corpora.rs`: Pure-Rust SHA-256 verifier and deterministic loader for canonical pinned `wikidata.bz2` (`bench/wikidata.json` SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`, 431 blocks, 233 Open blocks: 117 train / 116 held-out) plus 5 guard corpora (`text`, `runs`, `records`, `random`, `onebyte`).
- `src/main.rs`: Stage 0 exactness + malformed `.bz2` `ErrorKind` parity (`exact`), Stage 1 structural census (`compare`), Stage 2 dev timing (`bench_dev`, `diag`), and Stage 3 held-out confirmation (`bench_confirm`).

## Reproduction
```bash
# Build canonical wikidata.bz2 from origin/bench-data windows into a local scratch path
cd research/composition-probes/iterated-open-contraction
cargo test --release
cargo clippy --release --all-targets -- -D warnings
cargo build --release
./target/release/iterated-open-contraction exact <windows_dir> <cache_wikidata_bz2>
./target/release/iterated-open-contraction compare <windows_dir> <cache_wikidata_bz2>
./target/release/iterated-open-contraction bench_confirm <windows_dir> <cache_wikidata_bz2>
```

See [INVESTIGATION.md](INVESTIGATION.md) for the frozen pre-data contract, exact quantitative laws, held-out confirmation tables, and raw archives in `data/` (`data/MANIFEST.sha256`).
