# Frozen diagnostic: v7 coarse destination directory

Claim: `permutation-constructor-golf`. Written before v7 timing. Existing v1–v6
protocols, scoped STOPs and records remain unchanged.

## Question and mechanism

The v6 receipt names its 32-row destination directory as about 5 ms of added
construction cost. Test exactly one distinct parameterized implementation:
a 128-row directory, retaining the same sorted bands, sampled rows, lookup
correction loop, partition, contraction, rank build, wiring and real consumer.
A directory entry points to the first destination band whose end exceeds its
bucket's lower bound (or the last band for the terminal sentinel). Lookup
advances to the unique band covering the queried row. Coarsening saves three
quarters of directory entries but can add correction steps. No training sweep,
rank rewrite or further parameter tuning belongs to this attempt.

The product must be identical to v6 for every input: a sampled-cut, single-round
BandBipartite labelled first-return map, distinct from RePair's exact F1a/F1b
witnesses. Original-coordinate bijection library code is not duplicated.

## Frozen comparison and limits

Use one process with v6 (32-row) and v7 (128-row) arms for compact FullShort and
LitOnly, each with one- and four-lane output, plus forward controls. Parameters
remain sample stride 16, mean reuse 8, min cut 0.15. Preserve the v6 entry point
and specialize a shared implementation at compile time; no other behavior changes.
Before timing, test the directory lookup against direct band lookup on exhaustive
small interval partitions and boundary rows, all existing exactness suites, and
v6/v7 equality of emitted bytes and all product metrics on the real corpus.

Corpus is bench/wikidata.json's SHA-256
`82f65ace0731962d04443bbda4cebfdccd336106049751060f477941c2c29915`.
The first 117 admitted blocks remain the historical development split; evaluate
only the final 116, without parameter selection. Include the existing deterministic
runs (8 x 200k), text (8 x 40k BWT), and random (8 x 100k forced) guards.
Use seven interleaved repeats, WARM and the existing 64 MiB eviction COLD regime;
guards have five WARM repeats. Record actual CPU/cache/affinity/toolchain.
Use the available Rust 1.90.0 with baseline x86-64 and native builds. These are
new local indicative cells, never comparable to the previous 1.99.1 Haswell
numbers. If 64 MiB does not exceed this machine's LLC, call the regime EVICT64,
not an established cold-cache measurement.

## Decision rule and accounting

Exactness or product mismatch rejects the candidate. A useful directory tradeoff
requires median (band_sort + census_cut) at least 5% lower than matched v6 in both
builds and both regimes, for FullShort and LitOnly single-lane arms, with full C+E
no more than 2% higher and peak scratch lower. Otherwise report no established
benefit or a scoped regression; never retune or repeat to pass. Report every
phase, actual full C+E, representation and peak scratch, visits/fallback/one-use
metrics, medians and repeat ranges. Directory construction and correction are
charged inside existing phases; no assumed consumer price or decoder adoption.

At most one held-out timing invocation per build; no post-data tuning or rerun.
A compilation or exactness failure may be fixed before timing and all fixes
recorded. If required corpus/build/exactness cannot be established within this
bounded contribution, preserve implementation and explicit incomplete verdict.
The next possible question is whether a band-index search removes enough of the
remaining lookup cost, only if these measurements warrant it; no successor here.
