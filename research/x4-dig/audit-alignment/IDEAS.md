# audit-alignment: candidate verdicts to re-open (round 1 list)

Lens: old STOPs and passes whose margin was within ~8% and that rested on default
(non-JCC-32B) VM builds. "Best case" is what a reversal could be worth toward the 10%
in-API core-ms goal on Wikidata x4, priced from the stage shares in
`research/composition-probes/x4-core-ms-ledger` (VM, default build) and each record's own
stage attribution. Ceiling step = the record's own work-removed number, divided by total
call work, i.e. what the mechanism could buy if the paired whole-call ratio told the
truth about work.

Context that sets the priority. #3630 showed unchanged Qbase gets 8.5% faster (wall) /
8.7% (user CPU) under JCC-32B on this VM, because two macro-fused branches in
`Program::spell` cross 32 B boundaries. dead-ends.tsv row 47 (#1119) shows the i9-10900K
carries the silicon fix (JCC-32B there is +0..3% slower). So JCC-32B VM numbers are the
i9-like ones, and any default-build arm that only reshuffles code layout around
`spell` can inherit part of an 8.7% gift. A default-only gain below ~9% is not evidence.

| # | verdict (source) | default-build margin | best case if reversed / if real | ceiling reasoning | priority |
|---|---|---|---|---|---|
| 1 | #3629 P0: #3449 paired-gap + hoisted `v` on Qbase, "VM working prototype" | API 0.948, CPU 0.953 W=4 (default only) | ~4.7% if real | W=1 stage diag says -28.7 ms of ~2.8 s (~1.0%); the W=4 gain is 5x the work removed: alignment suspect | **1** |
| 2 | #3627 H: unpruned #3449 paired-gap on Qbase | CPU 1.0052 (default) | ~1% | same family as #1 without hoisted v; contradicts #1 at 5%: one of them is layout | 2 (staged with 1 if cheap) |
| 3 | #3629 M1: exact strip-chain precollapse, STOP neutral | CPU 0.994 | ~2.6% (downstream -71.6 ms if discovery free) | paid: +85.3 disc vs -71.6 => net +0.5%; JCC cannot rescue paid net unless disc loop itself is misaligned | 3 |
| 4 | #3629 M1P (M1 + P0) | CPU 0.979 | ~3.5% | composes 1 and 3 | 4 |
| 5 | direct-route-wall-ledger MADV_HUGEPAGE on fresh destination: missed bar | Qbase 0.969 [0.954, 0.986]; 0.5.32 0.931 | 3-7% | provisioning 17% of core-ms; x4-ledger arm H says core-ms flat (1759.4 vs 1757.7). Kernel path, so JCC should not move it; conflict between the two records is the audit item | 5 |
| 6 | #3627 R1G gap-only pre-construction rescue | CPU 1.0215 | ~0.9% | -26.1 ms downstream vs +43.9 ms discover_build; reversal needs >2% swing | 8 |
| 7 | #3630 B: `copy_long_slice` + `spell_codes_until_long` (default 0.976, JCC 1.015) | already JCC-controlled | - | confirmed STOP under JCC; listed for completeness, not re-run | done by #3630 |
| 8 | #3630 next step (untested): LONG-only inline copy keeping Q's branchless literal loop | none (never run) | <=2.5% | 6.83M memcpy PLT calls for 681.8 MB; diag B saved 74 ms of 485 prefaulted finish but B also changed literals | 6 |
| 9 | x4-core-ms-ledger stage shares (all VM rankings of 17 Dec use default build) | shares, not a ratio | ranking, not core-ms | `spell` alone carries an 8.7% JCC penalty; aligned shares re-rank spell vs construction for every other lens | 7 |
| 10 | dead-end 101 default-a5a6a-fast-build (JCC 0.94 4W, STOP on 4%-with-margin bar) | JCC-controlled already | first pass ~9% x 6% = 0.5% | OVF_BIT/EPOCH guard zone now in src/open/outq.rs: likely landed in another form; no re-run | low |
| 11 | dead-end 136 register-lean-wide-lanes S8_a16 0.947 T4 (default only) | 0.947 | <0.5% | lanes walk is no longer the Qbase x4 emission path (deferred tour chase ~8%) | low |
| 12 | dead-end 81 two-lane Huffman scanner B=10 wikidata 0.949 (default and JCC) | JCC-controlled | ~0.5% | huff 10.7% x 5% | low |
| 13 | dead-end 108 two-cursor same-table scan (kernel 0.958-0.989) | kernel only | <0.5% | huff kernel share | low |
| 14 | dead-end 166 CompactFlat production port (pool), 0.971 at 4W | pool route, memory-bound on i9 | <1% | not on the full-buffer direct route | low |
| 15 | dead-end 123 RLE1 piece summary (sumC 0.986 4W) | default | 0 now | superseded by the deferred tour's interval RLE1 + tile CRC | none |
| 16 | interval-rle1-tilecrc-production W 4W 0.9925 neutral | JCC dir | <1% | shipped in E form already | none |

Ranked for paid re-runs: 1 (with 2 if stageable), 3/4, 5, then 9 as a ranking repair.
Rule for this audit: a verdict counts as reversed only if the JCC-32B pair moves it
across its decision line; the default pair is reported beside it.
