# `compact-huff-lut`

Standalone `#![forbid(unsafe_code)]` research crate testing compact `u16` multi-symbol Huffman root LUTs (`2 KiB/table`, `12 KiB/block`, `24–27 KiB` for 2 lanes fitting inside 32 KiB L1d), `B = 11` single-lane `u16`, and post-`#1343` two-lane interleaved decoding against production `src/huff.rs` (`C0`, `B = 10`, `K = 3`, `u32`).

See [`INVESTIGATION.md`](INVESTIGATION.md) for the frozen pre-data contract, three-phase append-only results across 14 verified arms, disassembly audit, and final verdict (**SCOPED OBSTRUCTION** against the frozen adoption gate; proves both the 16-bit multi-symbol payload wall and the x86-64 15-GPR / 2-load-port ceiling for post-`#1343` two-lane `K = 3` interleaving).

## Reproducing

1. Generate the 7 pinned corpora (`wikidata.bz2` via `bench/wikidata.py` from `origin/bench-data`, plus `text`, `records`, `random`, `runs`, `pattern`, `onebyte` via `cargo run --release --example ab -- gen <CORPUS_DIR> 4`).
2. Build with `BASE_BMI2` and `JCC32_BMI2` (keeping `CARGO_TARGET_DIR` outside the repo):

```bash
CARGO_TARGET_DIR=/tmp/compact-huff-base RUSTFLAGS="-C target-feature=+bmi2" \
  cargo build --release --manifest-path research/compact-huff-lut/Cargo.toml

CARGO_TARGET_DIR=/tmp/compact-huff-jcc \
  RUSTFLAGS="-C target-feature=+bmi2 -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" \
  cargo build --release --manifest-path research/compact-huff-lut/Cargo.toml
```

3. Run exactness verification, structural/lookup census, and paired interleaved benchmarks:

```bash
/tmp/compact-huff-base/release/compact-huff-lut verify <CORPUS_DIR>
/tmp/compact-huff-base/release/compact-huff-lut census <CORPUS_DIR>
taskset -c 0 /tmp/compact-huff-jcc/release/compact-huff-lut bench <CORPUS_DIR> \
  --suite v7 --mode full --out u8 --rounds 15 --tsv /tmp/v7_jcc32_u8.tsv
```

## Layout

- `INVESTIGATION.md` — Pre-data frozen contract, Phase 0–3 append-only findings, disassembly audit, and architectural conclusions.
- `src/bits.rs`, `src/parse.rs` — Safe bitstream reader (`Reg`) and one-pass bzip2 block-header + reference-symbol parser.
- `src/huff_u32.rs` — `C0` (production `#1343` 1L) and `V1` (Phase 1 2L `u32`).
- `src/huff_u16.rs` — `V2a`/`V2b` (`B=10` branchless `K=1/2/3`), `V3a`/`V3b` (`B=10` zero-`and` `K=1/2`), `V4` (`B=11` 1L).
- `src/huff_rescue.rs` — `V5` (Phase 2 register-minimal 2L `u32`), `V6a`/`V6b`/`V6c` (zero-`and` `shlx` + `3 KiB` static `UNPACK_U16`).
- `src/huff_v7.rs` — `V7a`/`V7b` (zero-bounds-check, zero-div 2L `u32`/`u16`), `V7c` (dynamic per-block top-16 palette `u16`).
- `src/main.rs` — `verify`, `census`, and `bench` CLI (`--suite phase1|rescue|v7`, `--mode full|a2`, `--out u8|u16`).
- `data/*.tsv` — Raw paired per-round timings (`cpu_ms` and `wall_ms`) for all three phases across `BASE_BMI2` and `JCC32_BMI2`.
