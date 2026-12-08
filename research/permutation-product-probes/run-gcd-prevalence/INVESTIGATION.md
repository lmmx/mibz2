# run-gcd-prevalence: how often real blocks admit the run-gcd uniform quotient

Investigation `permutation-product-discovery--run-gcd-prevalence`, mechanism
`run-gcd-quotient-prevalence-census`. Frozen registration: [`registration.md`](registration.md),
commit `d5eec55310` (SHA-256 `653021284b4c716ba667b862f2b739013097389494685868d9e02b39090071d8`),
pushed before the probe existed or any census row was produced.

## Why

The [run-gcd quotient receipt](../../../frontier/atlas/products/2026-12-02-run-gcd-quotient.md)
proves that a column whose run lengths share `q = gcd(t_1..t_r) > 1` is the `q`-fold aligned
expansion of a column of length `n/q`, with `LF_L(q i + a) = q LF_K(i) + a`. It left one gate
before any pricing: "first determine q>1 prevalence ... A gcd of one stops this mechanism's
reduction immediately."

## Method

`src/main.rs` (`#![forbid(unsafe_code)]`) scans each `.bz2` file with `mibz2::stream::Scanner`,
rebuilds each block's column with `mibz2::mtf::mtf`, and computes exactly, with no early exit:
`n`, `r`, `q`, minimum run length and the number of length-1 runs. Two unit tests cover the
receipt's `[0,1,0,1]` falsifier and `q`-fold expansions. `cargo fmt --check`,
`cargo clippy --release --all-targets -- -D warnings` and `cargo test --release` are clean.

Population, every block with no admission filter:

- `wikidata.bz2` (SHA-256 `82f65ace…9915`, rebuilt from `origin/bench-data` windows through
  `bench/wikidata.py build`; its SHA-256 check passed). The lbzip2 cross-check inside
  `examples/windows.rs` was satisfied by a `bzip2 -dc` stand-in because lbzip2 is not installed
  here; the libbzip2 oracle check and the final corpus SHA-256 are unchanged.
- The six crate bench corpora from `ab gen DIR 1`: `onebyte`, `pattern`, `random`, `records`,
  `runs`, `text` (SHA-256 in `data/env.txt`).

## Result

Raw rows: [`data/census.tsv`](data/census.tsv) (one row per block plus a `#` summary per corpus).

| corpus | blocks | bytes `n` | runs `r` | length-1 runs | `q > 1` blocks | `q > 1` bytes |
|---|---:|---:|---:|---:|---:|---:|
| wikidata | 431 | 209,706,557 | 15,148,086 | 10,856,868 (71.7%) | 0 | 0 |
| text | 8 | 6,635,267 | 1,463,304 | 798,102 (54.5%) | 0 | 0 |
| records | 3 | 2,400,002 | 2,392,369 | 2,384,761 | 0 | 0 |
| random | 3 | 2,000,001 | 1,984,310 | 1,968,751 | 0 | 0 |
| pattern | 6 | 4,900,000 | 48 | 6 | 0 | 0 |
| runs | 1 | 63,372 | 11,430 | 8,333 | 0 | 0 |
| onebyte | 1 | 98,040 | 3 | 1 | 0 | 0 |

`q = 1` on every one of the 453 blocks, so on 100% of blocks and bytes of every corpus. Every
block has a run of length one, which certifies `q = 1`. On Wikidata the smallest share of
length-1 runs in any block is 40% of its runs (median 75%). The only Wikidata blocks with at
most two length-1 runs are five tail blocks of 1 to 4 bytes at window ends.

**Frozen rule: STOP.** The uniform aligned quotient never applies on these workloads.

## The one structured near-miss

The periodic `pattern` corpus (r = 8 per block) and `onebyte` (r = 3) miss only by **one**
length-1 run per block: a period does not divide the block length, so one run is short. That is
the case the receipt's falsifier `L = [0,1,0]` already separates: the marked cycle can still be
periodic when the uniform certificate fails, and production's existing `repeat`/`repeat_cycle`
handles short marked cycles. A quotient "up to one exceptional run" would be a different
mechanism (a non-uniform lift with a correction band); nothing here measures it, and on real
text and Wikidata blocks, with hundreds of thousands of length-1 runs each, no bounded number of
exceptions brings it within reach.

## Limits

Census only: no timing, no consumer, no construction cost. Sub-interval quotients (gcd over the
runs of one section or band set) are a different mechanism and are not measured here; neither
are quotients of derived columns. The ab corpora are synthetic bench inputs, not workloads.
