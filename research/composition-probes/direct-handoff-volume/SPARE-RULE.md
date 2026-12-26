# Price of adding one place with the mask unchanged

26 December. Further analysis of **existing** i9 data, separate
from the [breadth run](POOL.md). Searches included `par-fused-lowt`,
`getrusage`, `spare core`, `paid scanner`, `fault scaling` and
`worker counts`. The old registration and dispatch decisions stand.
The previous breadth sweep implies about 16 worker-ms and 960 minor
faults per extra place between four and ten on ×4. Are those
charges visible for a single extra place **within one set of
interleaved rounds**, at fixed mask, across a change to the kernels?

* Read the two `par-fused-lowt-i9` receipts for 20 and 24 December
  at `6d1c8efa410a` and `06f2cce2d376`. Use all twelve measured
  rounds in both builds in each. Validate order, source and binary
  provenance, inputs, digest, recorded correctness and clock fields.
  The harness prose says microseconds. Its source reads
  `/proc/self/stat` and divides by 100. Keep the tick allowances.
  Measured rows import a thread sample from a **different** invocation
  that keeps the bytes. Do not treat it as an observed route.
* Only compare the two cooperative paths to themselves. See
  [the first reading](POOL.md) for the different input lifetimes
  and fallbacks. Exclude the baselines with different policies.
  On an unpinned request n in {2,3,4,6} the strict pool pays n
  places and the spare pool n+1, including the caller and assuming
  no fallback. At one only strict exists. ×4 has four and six
  here. Use **paid widths**, never n+1 active *plus* a scanner.
* First, on ×1 compare spare at requests two and three with strict
  at three and four respectively. Each pair should do the same
  work at equal width. Different modes and different placement
  groups can differ in time. Predict absolute mean differences
  below 2% of strict wall and 300 minor faults in each. A miss
  warns against transferring prices across groups. No round pairing
  between them, nor a deduction for these differences.
* Then use strict vs spare **in the same rounds**. For a=n, b=n+1
  let K = bT_b − aT_a in worker-ms. Report the mean and both
  six-round halves, the CPU and residual parts with the same
  unconditional and conditional intervals as [before](POOL.md),
  the fraction of positive K, and changes in fault count. A
  capacity conflict invalidates that conditional calculation.
  Within-width user and system readings keep their full allowances.
  Contrast paid widths one to four separately on unpinned ×1.
* On ×4 at both steps, expect the extra place to reduce mean wall
  by at least 80% of the ideal saving T_a/b (with b=a+1) but
  increase total elapsed worker time. Predict K of 4–22 worker-ms,
  strictly positive in both halves and at least 8/12 rounds.
  Expect both signs of the total CPU change possible at ±21
  worker-ms per call after the capacity cut. Predict +800 to
  +1,100 faults, and more faults in every round. Predict less
  than 800 additional faults **in at least one** individual
  comparison in each cell, retaining the minima.
* On ×1 from four to five and six to seven expect 1–14 worker-ms
  and 1,000–1,450 extra faults. On ×1 one to four expect a
  positive aggregate K below 35 worker-ms, and more than 2,800
  additional minor faults. Retain all shorter steps too. Evaluate
  each prediction in each applicable cell, inclusively unless
  stated otherwise. Report misses. A per-width slope can price
  the historical cost of moving to a wider pool. It cannot be
  multiplied by ten as a removable charge on the direct decoder.
