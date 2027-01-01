# i9 readback of the in-memory pool with the joined front end

- `verdict.json`: `i9/score.py` at cc7ac4d4 on `bench-inmem-lent-delivery-i9/20270101T160202Z-cc7ac4d462c0-batch-0001.tar.gz` (sha256 d9acc9ac…). Verdict: LOSS. The scorer, plan and review are on #4243's branch.
- `declines.patch`: prints, per block, whether c72a380f's rank route took it, and the microseconds spent before a refusal. Built as `examples/ab`, run as `ab child mibz2-inmem-lent 4 FILE` on a 4-core VM; the counts are in the delta.

Read `frontier/deltas/2027-01-01-inmem-lent-delivery-readback.md` first.

Pooled wall time, candidate over 0.5.42, 60 paired rounds in each layout. `Read` was timed in the default layout only.

| file | 10 threads, lent | 10 threads, `Read` | 2 threads, lent | 2 threads, `Read` |
|---|---|---|---|---|
| wikidata | 0.994 [0.981, 1.006] | 1.010 [0.999, 1.021] | **0.858 [0.856, 0.860]** | 0.863 [0.857, 0.868] |
| wikidata-x4 | 0.986 [0.981, 0.992] | 1.001 [0.991, 1.012] | **0.849 [0.846, 0.852]** | 0.861 [0.856, 0.865] |
| text | 1.020 [0.999, 1.042] | 1.011 [0.972, 1.053] | 0.982 [0.972, 0.993] | 0.985 [0.975, 0.995] |
| **json-x16** | **1.028 [1.018, 1.037]** | **1.047 [1.040, 1.053]** | 0.989 [0.986, 0.993] | 0.980 [0.968, 0.993] |
| **pattern (six blocks)** | 0.991 [0.973, 1.009] | 0.981 [0.929, 1.036] | **1.043 [1.031, 1.054]** | **1.048 [1.019, 1.079]** |
| pattern-gen (44 blocks) | 1.002 [0.992, 1.013] | 0.998 [0.988, 1.008] | 0.999 [0.996, 1.002] | 1.002 [0.997, 1.007] |
| records | 0.991 [0.970, 1.012] | 1.013 [1.000, 1.026] | 1.007 [0.997, 1.016] | 1.014 [0.997, 1.030] |
| random | 0.991 [0.978, 1.005] | 0.998 [0.978, 1.019] | 0.993 [0.987, 0.999] | 1.008 [0.992, 1.023] |
| runs | 0.950 [0.935, 0.964] | 0.961 [0.946, 0.976] | 0.982 [0.968, 0.997] | 0.990 [0.973, 1.008] |
| onebyte | 0.927 [0.900, 0.955] | 0.976 [0.955, 0.998] | 0.990 [0.980, 1.000] | 0.991 [0.977, 1.004] |
