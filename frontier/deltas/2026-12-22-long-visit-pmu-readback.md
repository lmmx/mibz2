claim: long-visit-pmu-i9-queue
by: claude-code
outcome: done
evidence: evidence branch long-visit-pmu-i9/run-20261223T001034Z.tar.gz (sha256 e96f17ea9d0e1050a435b5e6fc8001ce7e5c57beb6e1dd489873e5efca47291b, receipts/bench-long-visit-pmu-i9/20261223T001027Z-cacf92d0f0f8/); research/explorations/long-visit-residual/pmu-i9/readback/; docs/journal/2026-12-22-long-visit-residual.md "Round 4"

**What was asked:** run the registered i9 PMU split on the 0.5.35 spelling kernels (x1 plus two distinct chunks), keep the frozen 5% rule and predictions, replace the stale LONG price only where identified, separate first touch, reconcile with #3895 and #3892, journal, merge after review. No production change.

**Result:** run passed (9 min of the 60 allowed; exit 0, 918 counted runs, all seven counter groups counted, 934 blocks exact in all three builds). Offline rescore of the bundle is byte-identical to its own score.txt. Verdict `EXPLANATION_REJECTED` (P1, P4, P5 missed on x1, c00, c07; the rule pre-empts closing and naming). Identified price: a long visit costs 46 cycles = 8.5 to 8.8 ns = 15.1 to 15.7 short codes (not 14.1 ns; 14.1 stays a regression coefficient, 3.8 to 6.5 ns of it unattributed). Split: floor (57.6 instr, IPC 2.8 to 3.0) 0.42 to 0.45, ordering (about 25 cycles per extra mispredict) 0.44 to 0.49, bytes 0.06 to 0.15. Whole visit 4.1 to 4.2% of the fresh x4 call, control flow alone 1.8 to 2.0% (Cf 0.019 to 0.021, looser 0.024 to 0.025, transfer 1.00): recorded headroom, nothing promoted.

**First touch:** kernel 3,049 to 3,163 cycles per 4 KiB page (0.58 to 0.60 us, equal across streams), plus about 890 to 915 user cycles per page; x4 output 204,785 pages = 15.2 to 15.6 ms wall at ideal ten-way scaling, 10.6 to 10.9% of the fresh call. Matches #3892's 14.5 ms kept-buffer gain; #3895's 231 to 254 ms system CPU is about twice the single-thread price (ten-thread contention not measured here).

**Not done:** Track T evacuation and settle (unmeasured); ten-thread contended first touch; no provisioning arm, no extension of the registered experiment. Queue row retired in this PR; ready tag left for the retirement plan.
