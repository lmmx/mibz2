# An earlier finish can make the ordered caller more expensive

[Design fixed before reducing the caller](PLAN.md) at `a3b24d30acdf2db078a4ea412fb2fa2136eeb734`. Historical i9 measurements, no new executions. The three original decisions stand. The [table](result.tsv) gives every selected cell and paired change, including all single injections. Ranks 3 and 10 are descriptive order statistics of twelve within-round values, not confidence limits.

**Correction to the plan.** “Supplied construction” misdescribed the clock. All three drivers pre-load compressed input, then time `decode_pooled_timed`, including `decode_pooled_window`. In [the actual library](https://github.com/lmmx/mibz2/blob/5ba9b1e5e4313f9ad10749f0871fe62abec3edc3/src/pooled.rs#L585-L664) this pays for candidate discovery (`block_magics`), the workers reading and decoding their own blocks, the ordered chain, borrowing and folding every output byte. It differs from both supplied symbols and the production scanner. The injections add synthetic competitors. No data selection, arithmetic or rule changed.

## Prediction

Let X be the worker invert L3-miss stall count and Y all counted main-thread cycles. P admits 36 candidates, B admits nine. Both use nine pool workers. In the primary combined run every X(P)−X(B) was positive, at least 391.07M cycles rounded. Use just those two points within each round to predict Y for the two withheld doses. Results in reference core-ms at 4.905 GHz.

| Nine-place injection | Error, observed less predicted | Rank 3 | Rank 10 | Signs +/− |
|---|---:|---:|---:|---:|
| cap6+write | +0.35 | −3.54 | +1.87 | 7/5 |
| read+write | −1.56 | −7.00 | +4.26 | 5/7 |

**Unresolved.** Neither median crossed five core-ms and the signs disagree. This does not establish a transferable price. The contemporaneous costs also conceal different behaviour. In the same archive, paired medians relative to B were

| Change from B | Wall ms | X M cycles | Y core-ms | Main M instructions | Main L3 stall core-ms | Main LLC misses M | Main demand misses M |
|---|---:|---:|---:|---:|---:|---:|---:|
| P | −59.32 | +424.96 | +12.81 | −7.82 | +10.35 | +1.045 | +0.120 |
| cap6+write | +70.73 | +397.01 | +12.86 | +0.01 | +3.22 | +0.226 | +0.031 |
| read+write | +92.37 | +453.88 | +10.64 | +0.32 | +1.90 | +0.060 | +0.011 |

All timings and stalls above use H1. LLC misses use H2 and offcore demand L3 misses H3, separately paired. They count different events on different passes. Neither identifies the addresses touched. Similar X did not buy similar delivery. Narrowing changes the work available to real workers. The injections spend resources without producing a single deliverable byte.

## What changed in the natural contrasts?

Exploratory decomposition of the main thread. Use the perf group enabled time as a measure of scheduled time and subtract it from the thread span. This remainder includes sleeping and scheduling gaps and does not distinguish their causes. For natural cells the measured span exceeded wall by at most 4.43 microseconds in the H1 runs. P−B paired medians follow. Medians need not add.

| Archive | Wall ms | Caller core-ms | Enabled ms | Remainder ms | GHz change | M instructions | Total stall core-ms | L3 stall core-ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Natural | −50.52 | +12.70 | +12.40 | −69.23 | +0.145 | −7.81 | +13.11 | +10.60 |
| Single | −52.22 | +12.59 | +12.30 | −63.56 | +0.131 | −7.51 | +12.83 | +9.53 |
| Combined | −59.32 | +12.81 | +12.53 | −72.64 | +0.126 | −7.82 | +13.34 | +10.35 |

All 36 pairs finished earlier, used more caller cycles and retired fewer caller instructions. Stalls rose in all 36. Faster clocking alone would not explain the rise in enabled time. More expensive service can be worthwhile if it replaces a much longer gap. All three are related experiments on one workload and library.

The counter window covers setup and worker management as well as ordered delivery. [Injections also count aggressor join](../pool-contention-combined/src/main.rs#L735-L767) beyond wall. Median excess span is 16.75 and 34.72 ms for the withheld arms. That duration cannot be subtracted from on-CPU cycles. No separation of fold cycles, address attribution, inferred cache residency, or transfer of these magnitudes to the live eight-worker scanner.

## Reproduce

All successful starts name lmmx/mibz2, i9-10900K, empty arguments and the pins below. I checked the matching started, evidence and ended events under `origin/evidence:receipts/bench-<recipe>/<attempt>/`, exact branch, exit 0, bundle commit in evidence history, size and SHA-256 against both receipt and sidecar. The three archives identify the same pinned Wikidata ×4 (838,800,784 output bytes, 1,724 blocks). Their original validity checks and scope apply. No new codec path, malformed-input claim or adoption.

| Archive | Recipe, branch and attempt | Controller and evidence commits | Bundle path, bytes and SHA-256 |
|---|---|---|---|
| Natural | pool-thread-counters, research/pool-thread-counters, 20261208T112858Z-5ba9b1e5e431 | `5ba9b1e5e4313f9ad10749f0871fe62abec3edc3` / `be4033cb7bf929c0a7c47c90405bd7ea86957253` | `pool-thread-counters/run-20261208T112903Z.tar.gz` 259392 `0504257cfbf80f70e372af51350a6d944abfdb368d9290c04ce63b277003818f` |
| Single | pool-contention-competitor, claude/project-thread-co7ody, 20261208T142325Z-199156f1e366 | `199156f1e3662b24cdad792d885efd62893df2f1` / `d63fd66eace14d4a9860008bae15a3a1d924a2c0` | `pool-contention-competitor/run-20261208T142330Z.tar.gz` 391739 `15b63e2aa840f33b568b0e39aac075e2a4f7e15ac746901e3c97336386a677f8` |
| Combined | pool-contention-combined, master, 20261209T113637Z-298f8ee8c664 | `298f8ee8c664c2653cb5a77dcd30815408debff1` / `f146a9fd0b5adcf5ce347ed920ac7b57f668ef7e` | `pool-contention-combined/run-20261209T113641Z.tar.gz` 399129 `16585355776c2f44840d3fd977e6366475f5be2ac92cfefa823974200a247d66` |

For each extracted directory verify the head in `commits.txt` and the controller digest in `provenance.json`. Use that controller's tree, including its bench helpers. On a copy of the run, `python3 -B research/composition-probes/<recipe>/physical.py score COPY` reproduced score.json and outcome.txt byte for byte in all three cases. The secondary reducer takes the three run directories in table order. It checks the exact raw grids (144, 180, 180 rows) by digest. Run from this directory.

```sh
python3 -B test_reader.py
python3 -B reader.py "$natural" "$single" "$combined" > /tmp/borrower.tsv
cmp result.tsv /tmp/borrower.tsv
```
