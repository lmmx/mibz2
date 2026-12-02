# `fused-scan-mtf`: Zero-`Vec<u16>` Fused Huffman-to-MTF & Parallel 48-Bit Magic Scanning

Standalone capability investigation crate for claim `fused-scan-mtf-capability` (zero edits to root `src/`).

## Modules
- `src/magic.rs`: Single-pass AVX2 2-nibble `vpshufb` + 2-byte exact-shift bit-unaligned 48-bit `BLOCK_MAGIC` (`0x3141_5926_5359`) & `END_MAGIC` (`0x1772_4538_5090`) finder across all 8 bit alignments (~5.4 GB/s on 1 core, ~14× scalar) + portable scalar twin.
- `src/fused_huff.rs`: Zero-`Vec<u16>` canonical Huffman decoder (`B=10, K=3, SubLut`, BMI2 `shlx`/`shrx`) streaming 64B-aligned `4 KiB` L1d byte chunks + `Patches` (for `alpha == 258` literal symbol `256`) directly into a `ChunkSink`.
- `src/fused_mtf.rs`:
  - `V1RunsSink`: L1d-chunk fused `Huffman -> u8-bitmap AVX2 MTF -> Runs` (`CAP=127`) / `Column ll`, with O(1) header-time routing, exact cross-chunk `RUNA/RUNB` carry, zero `&mut self` calls / zero `Vec::reserve` in the hot loop, and portable scalar twin.
  - `V2MaximalSink`: L1d-chunk fused `Huffman -> u8-bitmap AVX2 MTF -> maximal packed u32 runs ((c << 24) | w)` with zero `CAP=127` splitting and exact `cap_127_recs` tracking.
- `src/l2_fused.rs`: `V4L2Scratch` — `64 KiB` L2-resident `u8` symbol buffer swept in `4 KiB` L1d tiles with focused `Runs`/`Maximal`/`Column` AVX2 kernels, stack-local `cnt: [u32; 256]`, and `(f0, f1)` / `out_ptr` register-pinned across all 16 tiles.
- `src/parallel_pool.rs`: `V3` parallel magic-indexed fused `Scan+MTF+Invert+RLE1+CRC` worker pool with exact bit-end chain verification, false-magic rejection, combined stream CRC checking, and matched-BWT `ctrl_seg` control.
- `src/corpora.rs`: Deterministic pinned generator for all 8 corpora (`keyed_r08`, `keyed_r13`, `text`, `runs`, `records`, `random`, `pattern`, `onebyte`), `alpha258_patch`, `cross_chunk_run`, `multistream_4x`, crafted 8-alignment `false_magic_8x`, and 13 malformed-input `ErrorKind` parity fixtures.

## Reproduction
```bash
cd research/fused-scan-mtf
cargo test --release
cargo clippy --all-targets -- -D warnings
cargo run --release -- --verify

# Paired rotating benchmarks (n=11, steal-free CLOCK_THREAD_CPUTIME_ID, warm + 32 MiB L3-cold):
cargo run --release -- --bench 11 default
RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" \
  cargo run --release --target-dir target_jcc -- --bench 11 jcc32
```

See [INVESTIGATION.md](INVESTIGATION.md) for the frozen pre-data contract, Attempts 1–5 execution log, mechanistic `S`-vs-`M` attribution, and archived raw outputs in `data/`.
