# `rle2-bitmap-huff-scanner`

Standalone research probe for investigation `decoder-composition--rle2-bitmap-huff-scanner` (mechanisms `rle2-run-collapsed-huff-lut` and `direct-bitmap-accumulator-huff-mtf`).

## Outcome Summary
Both mechanisms are **decisively falsified** against frozen Rules 1 and 2 on held-out canonical Wikidata (`blocks[215..431]`) and all 6 guard corpora across `BASE_BMI2` & `JCC32_BMI2` (`WARM` & `COLD32M`, `n = 11` pinned CPU 0), with 100% exactness verification (Rule 0: `490/490` blocks, `47,904,722` symbols, `0` mismatches) and deterministic Valgrind Callgrind attribution:

1. **Scalar-vs-64-wide-SIMD work-conservation obstruction (`V1`, `V2`, `V3`, `V4a`, `V4b`):** Eliminating Pass 1 (`prescan`) in `front_avx2_dense` cuts MTF L1d read misses by `-78.5%` (`839.6k -> 180.7k`) and saves `4.12M Ir` (`~1.0 ms`). However, building `(lit, one, dense_lits)` inside scalar Huffman (`V4a`/`V4b`, zero `Vec::push`, fixed L1 staging) adds `+141M..+175M Ir` (`+11.4..+14.2 Ir/sym`, `34x–43x` AVX2 prescan's `0.33 Ir/sym`), paying `+18..+19 ms` in `S` to save `~1.0 ms` in `M` (`S = 1.57–1.63x`, `S+M = 1.27–1.29x` vs `C0`).
2. **Strict `32 KiB` L1d Pareto optimality of `(B=10, 4 B/entry, 4 KiB/table, K<=3)` (`V5a`, `V5b`):** Relaxing `K <= 3` to `K <= 6..10` at `B=10` caps lookup reduction at `-5.0%` on Wikidata (`-6.8%` on `text`). Widening entries to `64 bit` (`8 KiB/table`, `V5a`) captures `-5.9%` `A3` `Ir` (`134.5M` vs `C1` `142.9M`) but explodes L1d read misses `3.42x` (`253.8k -> 867.5k D1mr`) and `A2` build `2.42x`, losing `1.09–1.10x` vs `C0` (`1.12x` vs `C1`, `1.24x` on 6-table `records`). Shrinking to `B=9` (`4 KiB/table`, `V5b`) eliminates the L1d misses (`249.8k`) but adds `+7.6%` lookups (`1.10–1.12x` slower).

See [INVESTIGATION.md](INVESTIGATION.md), [findings.tsv](findings.tsv), and archived raw TSVs + SHA-256 manifest under [data/](data/).

## Reproduction
Stage canonical `wikidata.bz2` (SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`) and `gen/{text,runs,records,random,pattern,onebyte}.bz2` (from `ab gen --scale 4`) under `<CORPUS_DIR>`, then from this crate directory:

```bash
RUSTFLAGS='-C target-cpu=x86-64-v3 -C target-feature=+bmi2,+avx2 -C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp' \
  cargo build --release
target/release/rle2-bitmap-huff-scanner verify <CORPUS_DIR>
target/release/rle2-bitmap-huff-scanner census <CORPUS_DIR> heldout
taskset -c 0 target/release/rle2-bitmap-huff-scanner bench <CORPUS_DIR> --split heldout --mode full --rounds 11 --arms c0,c1,v1,v4a,v4b,v5a,v5b
```
