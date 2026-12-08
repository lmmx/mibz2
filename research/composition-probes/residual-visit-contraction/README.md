# Residual-Visit Contraction & Band-Level Marginal Accounting Probe

Standalone `#![forbid(unsafe_code)]` research crate for investigation `decoder-composition--residual-visit-contraction`, addressing both owner-commissioned offshoots in [`research/encounters/2026-12-02-residual-contraction/findings.tsv`](../../encounters/2026-12-02-residual-contraction/findings.tsv):

1. **Q0 (`src/marginal.rs`):** Exact combinatorial marginal accounting in band space (Model A greedy overlapping shortcuts vs Model B first-return subset elimination; stride-folded safe upper bound, exact band-level sweep, Model B band elimination, 4 minimal counterexamples, verified against explicit-walk oracle on `5,913` exhaustive bijections `n=1..=7`, `500` seeded multi-cycle bijections `n=8..=128`, and `2,335` real Wikidata block-family runs).
2. **Q1 (`src/residual_oracle.rs`):** Exact baseline-conditioned residual-visit anatomy and oracle on real `OpenCells(L=16)` Wikidata blocks (`F0` frequency-ranked vs `F1` residual-visit-ranked $k$-grams at `tau >= 2, U_1 = 0%`, `F2` pre-wire strip elimination inside `endpoint::induced`, `F3` band-space Model B elimination).
3. **Q2 (`src/open/prewire.rs`):** Paid end-to-end pre-wire residual-elimination challengers (`V1` compact Model B, `V2` zero-remap in-place 1-hop 4-way MLP, `V3` adaptive-probe zero-branch 8-way MLP) benchmarked against verbatim `mibz2::bwt::OpenCells + RLE1 + CRC32` and `ctrl_open_u16`.

See [`PROTOCOL.md`](PROTOCOL.md) for the pre-data frozen protocol, [`RESULTS.md`](RESULTS.md) for full Stage 0–3 results and C2 verdicts, [`findings.tsv`](findings.tsv) for structured findings, and [`data/MANIFEST.sha256`](data/MANIFEST.sha256) for archived raw tables.

## Reproduction

```bash
# Stage 0 exhaustive unit test (n=1..=7, 500 random multi-cycle, CE1..CE4)
cargo test --release --manifest-path research/composition-probes/residual-visit-contraction/Cargo.toml

# Verify archived data integrity
sha256sum -c research/composition-probes/residual-visit-contraction/data/MANIFEST.sha256

# Run CLI subcommands (requires pinned target/corpora/wikidata.bz2)
cargo build --release --manifest-path research/composition-probes/residual-visit-contraction/Cargo.toml
./target/release/residual-visit-contraction stage0
./target/release/residual-visit-contraction stage1-train target/corpora/wikidata.bz2 /tmp/rvc-out
./target/release/residual-visit-contraction stage3-confirm target/corpora/wikidata.bz2 /tmp/rvc-out baseline warm
```
