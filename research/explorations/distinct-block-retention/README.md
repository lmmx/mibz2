# Distinct-block retention

Why distinct Wikidata blocks retain about twice as many rows as the repeated benchmark, and
whether that opens a cheaper algorithm. Write-up:
[`docs/journal/2026-12-22-distinct-block-retention.md`](../../../docs/journal/2026-12-22-distinct-block-retention.md).
Verdict: STOP, the same machine fed 1.7× the entropy per byte. Kernel K's collective band
constructor is exact but needs 1.24–1.33 interval operations per retained row for a bound of
about 2%.

## Reproduce

- **Distinct prefix:** cut `origin/bench-data:prefix/wikidata-20261214/c00..c07` with
  `examples/cut`. Its SHA must match `bench/wikidata-distinct.json`.
- **Windows:** 1 MiB byte ranges of the 2026-12-14 dump at floor(104412760500·j/24),
  j = 0..23, cut to whole blocks. The 2026-10-19 benchmark windows w00–w11 concatenate to
  `wikidata.bz2` (SHA `82f65ace…`).
- **Commands:**
  - `python3 census.py results/blocks.tsv NAME=PATH...` builds a scratch copy of the crate with
    the census injected; `src/` is never edited. Set `DBR_FIELDS=FILE` for the per-field table.
  - `summarize.py`, `fields.py`, `price_groups.py`, `route_bound.py` produce `results/*.txt`.
  - `cargo build --release --manifest-path kernel/Cargo.toml`, then
    `kernel/target/release/dbr-kernel results/blocks.tsv NAME=PATH... > results/kernel.tsv`.
