claim: decoder-composition--stream-decode-footprint
by: stream-decode-footprint
outcome: done
evidence: PR #4219, research/composition-probes/stream-decode-footprint/README.md and results/, tag 139e39d32f45, receipts cb773e76297e, forecasts 22813be730c and ef0345b861a, paired rows 12e5fdb3ef5

**Question.** Can retiring live values at the rank wire cut enough work or
cache competition for ordinary parallel Read on Wikidata ×1 at T10?

**Decision.** Stop both independent decoder schedules. Neither met the
frozen two-layout 5% screen. No physical request, queue row, StreamPool
composition or C4 change. The 8.00 GB/s physical goal remains open.

All 233 settled counts match the old ledger at 8,143,013 relocated codes.
Keeping the permutation and retiring queues removes 8,047,264 relocations
but increases warm shared fills. Placing the table in future output and
pages in the induction arena removes 7,788,330. Ten-block CFAR warm fills
fall by 40,160, only 411 of them demand loads. The 26.37 M retained visits
and the ordered rank front remain. Text uses eight LF tables of 25.31 MiB
combined and takes neither schedule.

T10 VM wall ratios, 32 balanced pairs per layout with 95% paired intervals.
Q D 1.013 [0.918, 1.134], J 1.036 [0.955, 1.132].
Overlay D 1.082 [0.971, 1.209], J 0.905 [0.809, 1.015].
Overlay CPU D 1.053 [0.972, 1.145], J 0.932 [0.872, 0.992].
Rank-stage simulated instructions fall only 0.07% / 0.22% on Overlay.
RSS falls about 4.4%. Layout disagreement and guard noise prevent promotion.
Both schedules match 79 cases including 54 errors. See CONTRACT.md for
retry witnesses, release tests and the VM topology rerun.

**Handoff.** The recurring programme stays open. #4199 comment 8261005727
reports synthetic EOF and rounding edge cases on f164396a4. Preserve the
first LOSS. QUALIFICATION.md records the changed buffer obligations and
future combined controls. A distinct proposal would need to remove an
actual enumeration or dependent visit, including the cost of its recovery
source. No extension of this bounded test.
