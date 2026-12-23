# hot-loop-chain-induction-setup

Standalone critical-path screen of Open's induction **outside** the elimination step on `0.5.35` (`0164e72d`), following `docs/journal/2026-12-19-elimination-chain.md`.

- **Journal:** `docs/journal/2026-12-23-hot-loop-chain-induction-setup.md`
- **Frozen contract & predictions:** `results/CONTRACT.md` (committed at `b6faab605`, before any variant code)
- **Capture patch:** `capture.patch` (applied temporarily to dump `SU01`/`AS01`/`SL01` records from `wikidata.bz2`, `c00_4m.blocks.bz2`, `c07_4m.blocks.bz2`; reverted immediately so `src/` is untouched)
- **Harness:** `harness/` (`src/types.rs`, `src/verbatim.rs`, `src/variants.rs`, `src/main.rs`)
- **LLVM-MCA (Skylake, `-iterations=100 -bottleneck-analysis`):** `mca/`
- **Raw outputs:** `results/baseline-default.txt`, `results/screen-default.txt` (`r1`, 15 rounds, quiet VM), `results/screen-jcc32.txt` (`r1`, 15 rounds, quiet VM), `results/screen-r2-default.txt` (`r2`, 25 rounds, loaded VM), `results/screen-r2-jcc32.txt` (`r2`, 25 rounds, loaded VM), `results/spill-audit.tsv`.

## Reproducing

```sh
# Build corpora from origin/bench-data into /tmp/mibz2-wikidata-185de0-2 (needs lbzip2)
# Apply capture.patch, build bzcat --release, dump with MIBZ2_DUMP_SETUP=..., then git checkout -- src/
cargo build --release --manifest-path research/explorations/hot-loop-chain-induction-setup/harness/Cargo.toml --target-dir /tmp/ind-setup-def
RUSTFLAGS="-C llvm-args=-x86-branches-within-32B-boundaries" cargo build --release --manifest-path research/explorations/hot-loop-chain-induction-setup/harness/Cargo.toml --target-dir /tmp/ind-setup-jcc32
taskset -c 0 /tmp/ind-setup-def/release/induction-setup-screen /tmp/mibz2-wikidata-185de0-2/capture 15
taskset -c 0 /tmp/ind-setup-jcc32/release/induction-setup-screen /tmp/mibz2-wikidata-185de0-2/capture 15
```
