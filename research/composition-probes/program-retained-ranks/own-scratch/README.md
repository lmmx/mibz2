# Does taking the front's data out of `Runs` remove `random`'s loss on an EPYC 9V45?

Registered before any data, 25 December 2026. A new question: the closed test in `../placement/` asked whether code placement explained the
loss, and never drew that CPU. This one asks whether one source change removes it. Branch only: `sweep.yml` here is replaced by this job.

**Why.** Three CI benches on an EPYC 9V45 have `random` at 2 threads 6.5% to 7.5% slower with #3940's source than without it, though the
front never runs there. Up to `e130308b` the front kept its data in `runs::Runs`, so every decoder's `Scratch` grew from 6,096 to 10,328 bytes, its
count table moved and the streaming workers' code changed. `85303eb5` puts all of that back to master's. The hottest functions were master's already,
and in every arm they start at other addresses, so the change need not be the cause.

**Arms.** `examples/ab`, `cargo build --release --locked`, one binary each: `base` (master `eef547f6`), `head` (`e130308b`), `fix` (`85303eb5`).

**Cells.** `random` and `records`, scale 4 as CI, at 1 thread (pinned) and 2. 200 rounds a cell after a warm-up, a process a decode, the three
arms side by side in every round, all six orders in turn.

**Machines.** One dispatch of eight jobs. A runner's CPU cannot be chosen. A job on any other CPU stops before it builds, and counts for nothing. One more
dispatch is allowed only if no EPYC 9V45 was drawn.

**Rule** (`score.py`): wall time, paired within a round, geometric mean with a 95% interval, all rounds of all EPYC 9V45 jobs together. `random` at 2 threads decides:

| verdict | when |
|---|---|
| FIXED | `head/base` wholly above 1, `fix/head` wholly below 1, and `fix/base` wholly below 1.05 |
| NOT FIXED | `head/base` wholly above 1, and `fix/base` wholly above 1 with either its point over 1.05 or `fix/head` not wholly below 1 |
| NOT REPRODUCED | `head/base` not wholly above 1: this says nothing about the cause |
| UNRESOLVED | anything else, no such CPU drawn, or two jobs whose `fix/base` intervals do not meet |

The other three cells do not change the verdict. Any of them with `fix/base` wholly above 1 is printed, and one with its point over 1.05 is printed as **over the limit**.
CPU time is reported beside wall time and decides nothing. The pooled interval treats rounds of different machines as independent, so it is too narrow where jobs
disagree: every job is printed beside it.

**What each verdict is worth.** FIXED: at `85303eb5` this cell has no loss over PERFORMANCE-POLICY section 2 rule 3's 5% on that CPU, in this harness. It does not by itself waive the
flag CI raised: that is for the policy's reader and the owner. NOT FIXED: the loss has another cause, and the owner's decision stands as asked. In
either case `85303eb5` stays, because the front should not change decoders that never use it.

**Prediction.** `head/base` 1.05 to 1.08. For the fix I have no better than even odds: `fix/head` 0.93 to 1.00.
