claim: decoder-composition--inmem-lifecycle-consolidation
by: claude-code
outcome: partial
evidence: research/composition-probes/inmem-lifecycle-consolidation/README.md; source 0ba617824c503251e6487e805a7a14240048cdec; VM only

**What was asked:** reconcile the five in-memory reader branches into one safe lifecycle, and prepare, unqueued, a diagnostic of the old 13.58 ms between the public lent reader and the internal pool, and an i9 screen of the change.
**What I found:** the branches fit together as one set of threads that scans and then decodes, one lock to recycle and take, no lock to count a small block, and a counted wakeup for each block that opens. Three branches and one patch hang or leak threads when a scan panics; master and the new version do not. On a 4-CPU VM the change is resolved faster only on `runs` and `onebyte` (0.86 to 0.95); Wikidata x4 at ten threads reads 0.966 [0.929, 1.005], unresolved.
**The 13.58 ms:** it is a difference of medians from two sessions (12.26 ms by geometric means), and the 9.43 ms residual moves between 8.31 and 9.43 with the reference chosen. Neither is an attribution.
**What changed:** nothing in the library. Louis parked the change on 27 December; its source stays at 0ba61782 in PR #4119's history (`refs/pull/4119/head`). Two registrations are kept: `bench-inmem-lent-gap-i9`, which has run (frontier/deltas/2026-12-27-inmem-lent-gap-readback.md), and `bench-inmem-lifecycle-i9`, which has not and is not approved.
**Review:** an independent reader found the first version sound with two smaller faults, both fixed and re-checked. It refused both registrations: a CPU clock too coarse for small files would have voided the finished screen, untimed work looked like another program and cost 2 s a run, and the memory guard failed on 0.6 MB. All are repaired.
**What's next:** nothing is owed. The heavy checks passed with the change in place at 6db96b4c; Miri does not cover the file. To revive the change, first register a screen that can resolve it: the present one gives about ±1.2 ms on x4 for a forecast of 0.4 ms.
**Caveats:** no i9 figure for the change. The forecast is about 0.4% on x4.
**Incidents:** none
**Utility:** 2 | one reviewed lifecycle in place of five partial ones, and a fair test of an old discrepancy.
