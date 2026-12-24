# Charged screen before implementation

Results from `ceiling.py`, default release 1.99.1, cloud Xeon 8573C, Linux 100 ticks/s, 4 CPU quota. Five fresh serial BzReader calls per arm alternating order, equality against lbzip2 after each timed read. T is uninstrumented. C and E are medians of per-call sums with clocks in a separate diagnostic build, whose extra copy and record census stay outside C and E. The supplied-output charge copies all inverted bytes into a new vector per block. The AVX2 fill and 32-lane T0-prefetch walk were present with identical instruction counts in the two disassemblies. These are noisy screen prices, not additive predictions of streaming wall.

| train | fallback blocks | M rows | T ms | fill C | walk E incl join | supplied copy | C+E budget for 5% |
|---|---:|---:|---:|---:|---:|---:|---:|
| text-x8 | 56 | 48.97 | 498.92 | 63.24 | 159.18 | 7.32 | 197.48 |
| pattern | 112 | 100.40 | 431.22 | 35.29 | 280.44 | 14.38 | 294.17 |
| enwiki e | 108 | 95.69 | 799.14 | 103.81 | 333.39 | 20.96 | 397.25 |

The e windows have 109 complete blocks, 108 calls to Segmented::invert_runs. Count only those that reach it. On text and enwiki the paired layout including 256-row bucket rounding and 8,224 extra bytes/block projects 35.34% and 34.84% less table storage. At most 965,280 rows after padding (900000+256×255), below 2^20−512. The unchanged hop price and 20 MiB spill multiplier in plan.py still charge a spill at ten full tables. As a separate optimistic sensitivity only, if 360 ms × (1−0.2273/0.6489) of contention disappears, charging extra 0.5C, 1 ns/row extra walk and even the copy leaves 146 ms (22.1% of 660). This mixes VM overhead and physical headroom deliberately as a hurdle. At least (31.62+48.97+7.32+33)/360 = 33.6% of the excess would have to disappear. Low-pressure paid limit 278.03 ms on text and 546.50 ms on e. For a paired measurement the limit is 1.25 times its matched control. A working-set change by itself is insufficient.

On pattern, `witness.rs` followed all 100,400,000 entries including every row predicted by a translation, checking addresses and bytes. Just 44,427 non-copied steps. At 32 B × 812,097 records across the call, 50 ns per record plus 100 ns per step and supplied copy costs 59.42 ms. For full blocks 7,280 records collapse to 252 bands. No assumption of a global period or divisible block length.

Both screens license implementation. First screen the sparse route below 1/64 records/row with a hard step and search budget, then paired links on dense refusals. Frozen thresholds in PLAN.md stand. No parallel prediction from the single-worker totals.
