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

# Read back (run 51763957522, 25 December 2026): FIXED

Two of the eight jobs drew an EPYC 9V45 and agree. The other six stopped at once: two EPYC 9V74, one EPYC 7763, two Xeon 8573C, one Xeon 6975P-C. Both jobs pooled, wall time,
`score.py` over `results/`:

| cell | `head/base` | `fix/base` | `fix/head` |
|---|---|---|---|
| **`random`, 2 threads (decides)** | **1.028 [1.020, 1.035]** | **0.994 [0.987, 1.001]** | **0.967 [0.960, 0.974]** |
| `random`, 1 | 1.036 [1.032, 1.041] | 1.001 [0.997, 1.006] | 0.966 [0.962, 0.970] |
| `records`, 2 | 1.022 [1.014, 1.030] | 0.996 [0.988, 1.003] | 0.974 [0.967, 0.982] |
| `records`, 1 | 1.020 [1.016, 1.025] | 1.004 [0.998, 1.010] | 0.984 [0.979, 0.989] |

- The old head loses in all four cells, in both jobs. With the front's data out of `Runs` none loses, and `fix/base` is within 1% in each. CPU time says the same.
- **A missed prediction.** `head/base` at 2 threads was to be 1.05 to 1.08, as CI's bench had it three times. Here it is 1.028. The loss is real and smaller in this
  harness. The two differ in rounds (200 against 10), in the pause before each decode and in what runs around it. This test does not explain CI's larger figure.
- **What it shows:** `85303eb5` removes the loss that this harness sees. **What it does not:** which of the two things that commit restores matters, the
  layout of the scratch or the workers' code, nor how the processor makes either cost time. The commit moves every function's address as well.
- `text` and Wikidata were not timed. CI's bench had them 4.0% and 3.3% slower once on this CPU at 2 threads, at `21115bc3`, and level in a later run of
  the same source (51749575432).
