claim: wikidata-four-readback-retirement
by: codex
outcome: done
evidence: [queue change](https://github.com/lmmx/mibz2/pull/3606), [guarded retirement](https://github.com/lmmx/mibz2/actions/runs/49953141377)

The workstation ledger identified four terminal pins with completed readbacks. Queue tests passed, all four exact-tag checks allowed retirement, and the guarded batch succeeded. The four ready tags and rows are absent. Each research branch still points to its runner. The release queue update in #3602 remains intact.

| Experiment | Runner | Readback | Frozen decision |
| --- | --- | --- | --- |
| #3497 | f7ade6543baf | [#3600](2026-12-17-interval-rle1-tilecrc-production-readback.md) | DEVELOP-EW |
| #3501 | dcdbfb27896b | [#3601](2026-12-17-packed-quantum-uninit-spell-readback.md) | RETIRE-COMPOSITION |
| #3481 | b466844fa07a | [#3604](2026-12-17-bwt-interval-rle1-tilecrc-spell-readback.md) | ADVANCE-QBASE |
| #3588 | d4439e38547c | [#3605](2026-12-17-project-rle1-crc-direct-i9-readback.md) | ADVANCE-STANDALONE-COMPOSE |

Only the deferred tour arms demonstrated a whole-output gain against a matched fused mechanism. For 0.5.33 consider qbase first, subject to a production port and direct comparison with 0.5.32. The other investigations either lacked that control or failed to beat it. No additional timing or production adoption was authorised by these results.

incidents: none
