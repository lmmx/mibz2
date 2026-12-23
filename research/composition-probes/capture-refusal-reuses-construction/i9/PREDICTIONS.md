# i9 comparison: one construction a block, and a 0.33 n cap. Frozen before the run

`bench-one-construction-i9`: i9-10900K, public `decode_parallel(data, 10)`, a new process a call, 20 rounds,
default and branch-aligned builds. Arms: `base` and `base2` (v0.5.35 twice, the A/A), `one` (a refused
capture walks its own construction; a cap refusal is not counted twice), `both` (`one` plus
`Cap::dense` at min(297,000, 0.33 n)). Ratios are to the round's two base calls, 95% bootstrap over
rounds, call time.

Why the i9: the direct route runs from eight physical cores up. CI and the VM never take it publicly.

| | input | arm | prediction | interval |
|---|---|---|---|---|
| I1 | json (this repository's JSON at v0.5.35, 10 blocks, four times over: 20 of 40 blocks refused) | one | 0.90 | 0.82 to 0.97 |
| I2 | wikidata-distinct-1200 (21 of 948 full blocks past the old cap) | both | 0.972 | 0.955 to 0.990 |
| I3 | wikidata-x4 (no block changes path) | one, both | 1.000 | 0.990 to 1.010 |
| I4 | wikidata-distinct-1200 | one | 1.000 | 0.990 to 1.010 |
| I5 | text-x8, text, records, random, runs, pattern, rust | one, both | 1.000 | 0.985 to 1.015 |
| I6 | peak RSS, distinct, both | below base: fewer workers allocate Segmented's vectors | 0.97 | 0.92 to 1.00 |

VM readings behind them (four workers, one binary, 14 to 16 rounds): json 0.884 with an A/A of 1.025;
distinct 0.967 [0.929, 1.009] default and 0.975 [0.952, 0.997] aligned. The VM's L2 is eight times the i9's and
its L3 thirteen times, which favours Segmented here, so I2 may be low.

Rule (`score.py`, frozen):

- **ADOPT ONE CONSTRUCTION** if json's interval is wholly below 1 in both builds, neither Wikidata input is
  slower beyond noise, and no other input is more than 1.5% slower beyond noise.
- **ADOPT CAP 0.33** if distinct is faster beyond noise in the default build and below 1 in the aligned
  one, under the same limits.
- Otherwise that commit is not merged as a performance change, and the result is recorded.

## Amended before any i9 run, after CI's bench on #3935

`both` is now the branch's head, which adds the settle's early decline. CI showed the cap alone making the
`runs` guardrail 51% slower at 4 threads, against I5: it let in a block of long runs, which the settle searched
again for every page. With the early decline `runs` is back level on the VM (26.7 against 28.4 ms). I5
stands as written and now also tests that repair. The checked-in `runs.bz2` here is a different file from
CI's, so CI's bench remains a gate of its own.
