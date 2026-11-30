claim: lane-walk-text-regression-repair
by: codex
outcome: partial
evidence: candidate c0e9725a41b21c9982ea11db3c4758e169eb370b; v0.5.22 88178376434fea67bcdb08db1eecc4f73f2ed1f6; recipe bench/recalibrate-0523-r2 at a1e58ca221a6d90d6921643ecb86cbfabe61941a; previous preflight evidence d82e1a34 and trim adoption evidence 4730cd2d; recipe Test 46462270408; paired CI Benchmark 46462303211

**What changed:** The 0.5.23 release claim now pins the accepted decoder with the four-lane walk and #1783's i9 pinned 7T/9T dispatch. The earlier candidate d025effb failed text at 10T and remains failed. The next candidate has a real default-path change in src/parallel.rs. The overlay-dictionary candidate stopped unmerged. On the previous gate's exact text every block used the Segmented fallback, so changing the lane threshold cannot affect that execution path.

**Recalibration:** The dedicated recipe branch reuses d491f020's arms, scorer, placements, settles, guards and alpha for the new decoder. The two changed pinned counts have separate adoption evidence. The recipe's decoder and Cargo files match c0e9725a exactly, and its benchmark binary source and arm tests match d491f020. Both scorer invocations passed the local suite (161 checks). The registration freezes a prediction that all reference trims hold. No hardware verdict is claimed here.

**What's next:** Check Test 46462270408 at the exact recipe pin. Once green, verify the active claim and queue the recalibration with the ready tag at a1e58ca2. Read both physical verdicts and verify the archive digest. A retune requires C6 and a final candidate pin. If trims stay, run the unchanged full preflight at c0e9725a against v0.5.22, covering text at 8T and 10T. Read paired CI Benchmark 46462303211 separately and record its CPU. The release stays blocked while that evidence is outstanding.

**Incidents:** none
