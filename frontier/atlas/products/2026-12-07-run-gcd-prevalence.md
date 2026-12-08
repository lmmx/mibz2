# Run-gcd quotient prevalence: q = 1 on every real block (STOP)

**Investigation:** `permutation-product-discovery--run-gcd-prevalence` (mechanism
`run-gcd-quotient-prevalence-census`). **Kind:** exact per-block census; no timing, no consumer,
no construction cost, no `src/` or `frontier/atlas/catalog.json` edits. **Draws on:**
[`2026-12-02-run-gcd-quotient.md`](2026-12-02-run-gcd-quotient.md), whose next eligible use was
"first determine q>1 prevalence on a pinned workload".

**Frozen registration:**
[`registration.md`](../../../research/permutation-product-probes/run-gcd-prevalence/registration.md),
commit `d5eec55310` (SHA-256 `65302128…71d8`), base `origin/master` `cc5ce8cb`, pushed before any
data. Record:
[`INVESTIGATION.md`](../../../research/permutation-product-probes/run-gcd-prevalence/INVESTIGATION.md);
raw rows `data/census.tsv`; manifest `data/SHA256SUMS`; environment `data/env.txt`.

## Operation and population

Per block, the BWT column `L` exactly as `mibz2::mtf::mtf` rebuilds it, its canonical run lengths
`t_1..t_r` and `q = gcd(t_1..t_r)`, the factor of the receipt's uniform aligned quotient
`L[q i + a] = K[i]`. Every block of `wikidata.bz2` (SHA-256 `82f65ace…9915`, 431 blocks,
209,706,557 column bytes) and of the six `ab gen DIR 1` corpora, with no admission filter.

## Result

`q = 1` on **453 / 453** blocks, so on 100% of blocks and bytes of every corpus. Each verdict is
certified by a length-1 run. Wikidata has 10,856,868 length-1 runs among 15,148,086 (71.7%), and
at least 40% of the runs in every block are length one; text has 54.5%. The periodic synthetic
corpora (`pattern`, `onebyte`) miss by exactly one length-1 run per block, where the period does
not divide the block length; that is the receipt's own `L = [0,1,0]` separation, and the existing
`repeat_cycle` path already covers short marked cycles.

**Verdict (frozen rule): STOP** for the whole-block uniform run-gcd quotient on real workloads.
The proof and reference operation of the 2 December receipt stand unchanged; no workload here
gives it anything to reduce.

## Scope and next question

Not measured: quotients over a sub-interval's or a derived column's runs, and non-uniform lifts
with exceptional runs. Both are different mechanisms. With length-1 runs making up 40–100% of
every real block's runs, neither is a credible next step for this line; no successor is opened.
