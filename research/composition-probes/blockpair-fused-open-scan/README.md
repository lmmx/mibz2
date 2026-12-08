# `blockpair-fused-open-scan`

Standalone `#![forbid(unsafe_code)]` probe for investigation `decoder-composition--blockpair-fused-open-scan`, evaluating:
1. **M1 (`blockpair-l1-gated-fused-huff`):** L1d-table-gated safe 2-lane interleaved K=3 `u32` and `!multi` `2 KiB` `u16` Huffman paired with either dual live `StreamOpenSink` (`A2`/`A3`) or single-`OutQ16` `SymBufU8` staging (`A4`).
2. **M2 (`direct-avx2-mtf-slot4-open`):** Direct `ColumnDirect` zero-replay bailout on dense `text` blocks (`A1_stream_fix`) composed on `V2b_L16_S8_E2a_W4`.

See [`registration.md`](registration.md) for the frozen pre-data specification, [`REPORT.md`](REPORT.md) for full results and mechanistic dissection, [`findings.tsv`](findings.tsv) for structured findings, and [`data/MANIFEST.sha256`](data/MANIFEST.sha256) for verified raw artifacts.

## Reproducing

```bash
# Exactness + adversarial unit tests + lint
cargo fmt --check
RUSTFLAGS="-C target-cpu=native" cargo clippy --release --all-targets -- -D warnings
RUSTFLAGS="-C target-cpu=native" cargo test --release

# Frozen jcc32 build + verify + primary/guard benchmarks
RUSTFLAGS="-C target-cpu=native -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" \
  cargo build --target-dir target-jcc32 --release
./target-jcc32/release/blockpair-fused-open-scan verify --extra-dir target/extra-corpora --l1-gate 12
./target-jcc32/release/blockpair-fused-open-scan bench --extra-dir target/extra-corpora --mode primary --rounds 11 --l1-gate 12 --build jcc32
./target-jcc32/release/blockpair-fused-open-scan bench --extra-dir target/extra-corpora --mode guards --guard-rounds 7 --l1-gate 12 --build jcc32
```
