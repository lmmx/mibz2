# `parallel-fused-open-pipeline`

Standalone `#![forbid(unsafe_code)]` paid decoder composition probe (`decoder-composition--parallel-fused-open-pipeline`) uniting:
1. Parallel 48-bit magic-indexed block discovery (`Avx2` 5.4 GB/s or `#![forbid(unsafe_code)]` `SafeF4` 3.5 GB/s) + exact `O(blocks)` bit-chain reconciliation and dynamic 1-block work stealing (`AtomicUsize`).
2. Zero-`Vec<u16>`, zero-`CAP=127`, zero-`Vec<u32>` (Open blocks) chunk-streamed `Huffman -> L1d MTF -> Open::Pass (OutQ16 + thick strips)` -> `Endpoint` -> 4-lane bounded-slab forward emission + AVX2 RLE1 + PCLMULQDQ CRC32.
3. Unbiased bit-0 `est_syms` + 1-chunk `r/n < 0.28` guard with exact cold chimeric fallback and 100% SHA-256 / `ErrorKind` parity vs `mibz2`.

See [`INVESTIGATION.md`](INVESTIGATION.md) for the frozen contract, Attempt 1–4 progression, raw measurements (`data/attempt{2,3,4}_default.{txt,tsv}`, `data/attempt4_jcc32.{txt,tsv}`), and scoped `text` crate-boundary obstruction.

## Reproduce
```bash
cargo test --release -- --nocapture
cargo build --release
./target/release/parallel-fused-open-pipeline --build default --rounds 11 --warmup 2 --tsv data/attempt4_default.tsv
RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" \
  cargo build --release --target-dir target-jcc32
./target-jcc32/release/parallel-fused-open-pipeline --build jcc32 --rounds 11 --warmup 2 --tsv data/attempt4_jcc32.tsv
```
