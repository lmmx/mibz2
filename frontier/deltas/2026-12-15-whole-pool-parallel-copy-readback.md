claim: decoder-composition--whole-pool-parallel-copy
by: codex
outcome: done
verdict: not-adopted
evidence: origin/evidence:3c590ec41414cc42d78f1253080bf5b59c663f00 bench-whole-pool-parallel-copy-i9/20261215T140301Z-1827a6b3ec8f-batch-0001.tar.gz SHA-256 eebef7e13f8a1772c5dc0ba9524db56dd39bc1d6fb39918106e4093f7761d2dc, pin 1827a6b3ec8fcfe56688ed5833eac5fff81d7459, receipts/bench-whole-pool-parallel-copy-i9/20261215T140301Z-1827a6b3ec8f/

**NOT-ESTABLISHED** under the [registered transfer rule](../../research/composition-probes/whole-pool-parallel-copy/README.md).
Verified the two receipts and archives, SHA-256, successful end, roles
and budget. Ran test_score.py and score.py on the exact pin against
the final bundle. Neither primary API nor wall has a winning cell.

Wikidata ×1, 16 i9 pairs per setting, complete fresh Vec. Ratios are
candidate / shipped with paired 95% intervals.

| Threads | API ms, stock → candidate | API ratio | CPU ratio | RSS change |
| --- | --- | --- | --- | --- |
| 4 | 65.54 → 65.31 | 1.0041 [0.9907, 1.0177] | 1.0037 | −0.13% |
| 10 | 52.37 → 51.80 | 0.9962 [0.9802, 1.0125] | 1.1114 | +4.42% |
| 20 | 52.07 → 51.66 | 0.9945 [0.9804, 1.0089] | 1.1259 | +4.25% |

The 10T CPU ratio interval is [1.0931, 1.1301], the 20T interval
[1.1090, 1.1430]. Text, text ×8 and random use the ordinary route.
The lending advantage does not establish a fresh-Vec gain with the
extra pool and copiers. Preserve the shipped path and the #3317 and
#3340 blocks. No rerun, queue edit or promotion.
