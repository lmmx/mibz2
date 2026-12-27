claim: decoder-composition--inmem-lifecycle-consolidation
by: claude-code
outcome: partial
evidence: research/composition-probes/inmem-lifecycle-consolidation/README.md; source 0ba617824c503251e6487e805a7a14240048cdec; VM only

**What was asked:** reconcile the five in-memory reader branches into one safe lifecycle, and prepare, unqueued, a diagnostic of the old 13.58 ms between the public lent reader and the internal pool, and an i9 screen of the change.
**What I found:** the branches fit together as one set of threads that scans and then decodes, one lock to recycle and take, no lock to count a small block, and a counted wakeup for each block that opens. Three branches and one patch hang or leak threads when a scan panics; master and the new version do not. On a 4-CPU VM the change is resolved faster only on `runs` and `onebyte` (0.86 to 0.95); Wikidata x4 at ten threads reads 0.966 [0.929, 1.005], unresolved.
**The 13.58 ms:** it is a difference of medians from two sessions (12.26 ms by geometric means), and the 9.43 ms residual moves between 8.31 and 9.43 with the reference chosen. Neither is an attribution.
**What changed:** `src/pooled/par_fused.rs` only, no `unsafe`; and two registrations, `bench-inmem-lent-gap-i9` (diagnostic, adopts nothing) and `bench-inmem-lifecycle-i9` (screen: PASS, LOSS or STOP).
**Review:** an independent reader found the first version sound with two smaller faults, both fixed and re-checked. It refused both registrations: a CPU clock too coarse for small files would have voided the finished screen, untimed work looked like another program and cost 2 s a run, and the memory guard failed on 0.6 MB. All are repaired.
**What's next:** full CI, Miri and a recorded review on the exact head, then one attempt of the diagnostic, which Louis approved on 27 December. The screen is not approved. The change merges only through the normal gates after a PASS, never on the diagnostic.
**Caveats:** no i9 figure for the change. The forecast is about 0.4% on x4, near what the run can resolve.
**Incidents:** none
**Utility:** 2 | one reviewed lifecycle in place of five partial ones, and a fair test of an old discrepancy.
