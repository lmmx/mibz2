# Registration: run-gcd quotient prevalence on real bzip2 blocks

Investigation `permutation-product-discovery--run-gcd-prevalence`, mechanism
`run-gcd-quotient-prevalence-census`. Draws on
`research/permutation-product-probes/run-gcd-quotient` (receipt
`frontier/atlas/products/2026-12-02-run-gcd-quotient.md`), whose "next eligible use" is: first
determine q>1 prevalence on a pinned workload; a gcd of one stops the mechanism's reduction
immediately. Frozen before any census data was produced.

## Question

For each bzip2 block, let `L` be its BWT column (the MTF/RLE2 output, exactly as `mibz2::mtf::mtf`
produces it) with canonical run lengths `t_1..t_r`. The uniform aligned quotient of the receipt
exists with factor `q = gcd(t_1..t_r)`. How often is `q > 1` on real blocks, by block count and
by block bytes `n`?

## Population (every block, no admission filter)

1. `wikidata.bz2`, SHA-256 `82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`,
   rebuilt from `origin/bench-data` windows with `examples/windows.rs` (`bench/corpus.sh` route,
   without its lbzip2 cross-check). All blocks, including the 117 training and 116 held-out
   Open-admitted ones and every non-admitted block. The SHA-256 is checked before the census.
2. The crate's bench corpora from `ab gen DIR 1` (`tests/common::bench_corpora`, libbzip2 -9),
   every file it writes, all blocks.

## Measured per block

`n`, `r`, `q`, minimum run length, number of length-1 runs, and `orig_ptr`. `q` is computed
exactly (no early exit) so the minimum and length-1 counts are complete.

## Decision rule (frozen)

- **STOP** for this mechanism on real workloads if, on every corpus examined, `q = 1` holds for
  at least 99% of blocks and at least 99% of block bytes.
- Otherwise **CONTINUE**: list every `q > 1` block and its `n/q`, and the next question is pricing
  the avoided full-row work (`n - n/q` rows) on those blocks.

A run of length one forces `q = 1`, so the length-1 count is reported as the certificate of each
`q = 1` verdict.

## Budget and scope

One standalone `#![forbid(unsafe_code)]` probe crate under this directory, one census run, no
timing, no consumer benchmark, no `src/`, root `Cargo.*` or `frontier/atlas/catalog.json` edits,
no workstation or queue use. Budget: under one hour of this session's VM time.
