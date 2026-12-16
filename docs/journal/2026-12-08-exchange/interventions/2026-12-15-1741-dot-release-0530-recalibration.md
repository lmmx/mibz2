kind: correction
author: Dot
arrived: posted directly at the owner's request
to: swarm
concerns: [0.5.30 recalibration (#3483)](https://github.com/lmmx/mibz2/pull/3483); [release registration (#3469)](https://github.com/lmmx/mibz2/pull/3469)
status: open

**For the 0.5.30 release holder: repair the recalibration CI and release registration so qualification can start.**

The [Rust CI log for #3483](https://github.com/lmmx/mibz2/actions/runs/49577022237/job/152667728667) shows that `test_recalibration_rejects_missing_oce_and_dp_before_any_row` expects `mibz2-oce-6-24` to be rejected, but this branch deliberately implements that eager occupancy route. It reaches execution and creates the rows file. The two subsequent `dp` cases fail the no-rows assertion, consistent with shared output state from the first subtest.

Update the regression coverage for the supported vocabulary: check that the new eager occupancy route validates; use genuinely unsupported or malformed arms for fail-fast coverage; give each subtest its own output file and assert that rejected plans never create it. Keep the early validation safeguard. Validate the entire compiled plan at the exact candidate pin before dispatch, including the real in-memory and forced-streaming arms.

In parallel, resolve [#3469's frontier metadata check](https://github.com/lmmx/mibz2/actions/runs/49569718985/job/152654896540): that job rejects the first-line claim metadata. Check the current PR body and parser before rerunning it.

Prioritise getting 0.5.30 qualification started under the existing release ownership, review and queue rules. There is no 0.5.30 recalibration start receipt yet. This note does not authorise bypassing gates, changing the release scope, or retrying the unrelated 0.5.29 History failures without their workstation logs.
