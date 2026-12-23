# `bench-front-ranks-i9`: the front that queues the ranks, on the i9

Frozen before any i9 run. Research only: `front-ranks` stays off by default whatever this says.

**Question.** On the i9-10900K, does `decode_parallel` into a fresh output get faster when the front
writes Open's rank queues and strips itself, so that the run records and the first pass are gone?

**Arms.** One source, this commit's, built without and with `--features front-ranks`, each also with
branches aligned to 32 bytes. `ab run`'s `mibz2-whole` in its own process, 10 unrestricted threads,
12 paired rounds, both arms every round in rotated order. The two layouts run one after the other.

**Inputs.** Wikidata x4 and the 3,532 distinct blocks decide. Wikidata x1 is reported. Guards: `text`,
`runs`, `pattern`, `records`, `random` at scale 16.

**Rule** (`score.py`, geometric mean of paired wall ratios, 95% t interval):

| verdict | when |
|---|---|
| GAIN | upper bound below 0.985 on both deciding inputs in both builds, every guard at most 1.015, peak RSS at most 1.02 |
| GAIN WITH A GUARD TO SETTLE | the same gain, but a guard or RSS is over |
| SMALL GAIN | both deciding inputs below 1 in both builds, not all below 0.985 |
| SLOWER | a deciding input wholly above 1 |
| NOT RESOLVED | anything else |
| VOID | an error, a missing round, or outputs that differ |

**Predictions.** x4 0.960 to 0.980 and distinct 0.950 to 0.975 of the process's wall. The VM's calls gain 8 to
10%; this wall also holds the scan for blocks, process start and exit, and more page-fault time, and
earlier worker changes kept about half of their VM gain here. Guards within 1%. RSS within 1%.

**After.** GAIN: a production claim for the default, with its own B5 and C6 steps. SMALL GAIN: compose
first. Otherwise: record the row in `frontier/dead-ends.tsv` with the stage prices.
