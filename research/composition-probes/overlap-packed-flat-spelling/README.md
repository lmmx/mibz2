# Overlap-Packed & DAG-Inherited Flat Spelling Arenas

Standalone `#![forbid(unsafe_code)]` probe for investigation `decoder-composition--overlap-packed-flat-spelling` (programme `decoder-composition`, mechanisms `overlap-packed-flat-spelling` and `dag-span-inheritance-dict`).

## Research Questions

1. **Q1 (Structural Overlap & Containment Census):** How much physical byte redundancy survives after exact word deduplication in flat spelling arenas across four Wikidata BWT contraction regimes — `R1: Open^1(L=16)`, `R2a: Open^1(L=4)`, `R2b: Open^2(16,4)` (PR #2319's `~295–328 KiB/blk` spelling-explosion regime), and `R3: top_3gram_flat_c32_1lane` — under exact substring containment (`S1`), Matchtigs-style greedy suffix-prefix superstrings (`S2`), cache-aware hot-cold superstrings (`S3`), exact zero-probe-cap prefix/suffix anatomy, and paid online zero-search DAG span inheritance (`S5a`/`S5b`)?
2. **Q2 (Oracle Consumer & Cache Dissection):** On identical permutation edges and single-copy contiguous emission semantics, do `S1`/`S2`/`S3` beat unpacked `S0` and a pure frequency-sorted locality control (`S4_hot_only`) in pinned thread-CPU time (`{default, JCC-32B} × {WARM, COLD64M}`) and deterministic Valgrind Callgrind cache simulations matching Intel i9-10900K (`32 KiB 8-way L1d`, `256 KiB 4-way L2`, `2 MiB 16-way 8W-slice L3`)? Does overlap packing rescue `Open^2(16,4)` against `Open^1(16)`?
3. **Q3 (Paid Online Zero-Search DAG Span Inheritance):** Does online top-down DAG span inheritance with zero-dead-byte truncation and right-spine memo refresh (`S5a`/`S5b`) beat `S0` in paid construction + walk (`C + E`) across `Open^1(16)`, `Open^1(4)`, and `top_3gram_flat_c32`?

## Files

- `PROTOCOL.md` — frozen pre-data protocol (`2c5bfb36c235ae19952b30bce5910f92012e1876`, SHA-256 `9082b71a...`)
- `src/packer.rs` — exact zero-hash-trust `S0`–`S4` flat-arena packers + byte-exact verifier + unit tests
- `src/open/{mod,endpoint,lanes,outq,open2}.rs` — `Open^1(16)`, `Open^1(4)`, `Open^2(16,4)`, 4-lane walk, and online `DagMode::{Standard, TopDown, TopDownHot}` with `rel_memos` zero-dead-byte truncation & right-spine memo refresh
- `src/v5_opt.rs` — verbatim `v5h_fused_surgical` + `V5MatOrder::{BandOrder, TopDown, TopDownShortMemo, TopDownHot}`
- `src/main.rs` — `build-wikidata`, `verify`, `census`, `anatomy`, `bench`, and `callgrind` CLI subcommands
- `run_callgrind.py` — deterministic Valgrind Callgrind runner (`L1d 32 KiB`, `L2 256 KiB`, `L3 2 MiB`)
- `RESULTS.md` — full empirical report and disposition under frozen Rules 0, A, B, C
- `findings.tsv` — append-only structured findings answering `research/encounters/2026-12-02-pandedup-spectrum-spelling/findings.tsv`
- `data/` — archived raw evidence (`stage0_verify.txt`, `environment.txt`, `binaries.sha256`, `census_{train,heldout}.tsv`, `anatomy_{train,heldout}.tsv`, `bench_train_warm.tsv`, `heldout_{default,jcc32}_{warm,cold64m}.{tsv,log}`, `callgrind_heldout.tsv`, `MANIFEST.sha256`)

## Reproduction

```bash
cd research/composition-probes/overlap-packed-flat-spelling
cargo fmt --check
cargo clippy --release --all-targets -- -D warnings
cargo test --release
cargo build --release
RUSTFLAGS="-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp" \
  cargo build --release --target-dir target-jcc32

./target/release/overlap-packed-flat-spelling verify /tmp/overlap_spelling_bench/wikidata.bz2
./target/release/overlap-packed-flat-spelling census /tmp/overlap_spelling_bench/wikidata.bz2 heldout data/census_heldout.tsv
./target/release/overlap-packed-flat-spelling anatomy /tmp/overlap_spelling_bench/wikidata.bz2 heldout data/anatomy_heldout.tsv
taskset -c 0 ./target/release/overlap-packed-flat-spelling bench /tmp/overlap_spelling_bench/wikidata.bz2 heldout warm 7 data/heldout_default_warm.tsv
taskset -c 0 ./target/release/overlap-packed-flat-spelling bench /tmp/overlap_spelling_bench/wikidata.bz2 heldout cold64m 7 data/heldout_default_cold64m.tsv
taskset -c 0 ./target-jcc32/release/overlap-packed-flat-spelling bench /tmp/overlap_spelling_bench/wikidata.bz2 heldout warm 7 data/heldout_jcc32_warm.tsv
taskset -c 0 ./target-jcc32/release/overlap-packed-flat-spelling bench /tmp/overlap_spelling_bench/wikidata.bz2 heldout cold64m 7 data/heldout_jcc32_cold64m.tsv
```
