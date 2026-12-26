# Pre-submission correction to the batch budget

26 December 2026, before any registration, machine attempt or API
measurement. This supersedes **only** the batch boundaries, number of
discarded warm rounds, cumulative comparison budget and queue estimate
in [RULE.md](RULE.md), frozen at `a8e6880de`. Keep the original file
and the miss. No rule, estimator, timing threshold or hypothesis change.
Include this correction in the first reviewed registration.

The forecast of about 30 minutes total for the draft was impossible.
The draft uses the same two-second pre-run settle as the whole-output
screen. `examples/ab.rs` runs it for **each arm**, including warmups.
Each round contains 6 × 4 × 4 = 96 child processes. The 100 ms pre-spin
also precedes each child. The two batches of seven rounds alone cost
2 × 7 × 96 × 2.1 = **2,822.4 s** in fixed starts. In one batch only
388.8 s of the 1,800 s allocation would remain even before the initial
machine settle, child builds and corpus assembly. No short pause. The
[settle comparison](../../../../docs/notebook/2026-12-17-settle-zero-verdict.md)
reported much wider pair noise in the unpinned ten-thread Wikidata
cell when the regular pause was dropped. This experiment is looking
for a sub-percent effect. Keep the two-second sample in every cell.

Use **four batches of three measured global rounds** each plus one
discarded warm round per batch. Global round IDs 0–11 and each arm's
two appearances at every position are unchanged. Each batch contains
384 launches, 806.4 s of fixed starts. The mandatory bound remains
1,800 s a batch. Register 6,000 s cumulative within the original
7,200 s investigation ceiling. Charge any later mechanism against
the actual remaining investigation allowance. No other reservation
or repeat attempt is implicit.

For queue planning, budget child wall seconds across the four requests
1, 8, 10, 20 as follows. These are deliberately rounded allowances
from the release and historical scales, not new timing samples.

| File | 1 | 8 | 10 | 20 | Total |
|---|---:|---:|---:|---:|---:|
| Wikidata | 0.30 | 0.08 | 0.08 | 0.08 | 0.54 |
| ×4 | 1.20 | 0.25 | 0.23 | 0.23 | 1.91 |
| Distinct | 3.80 | 0.90 | 0.72 | 0.72 | 6.14 |
| Text | 0.09 | 0.04 | 0.04 | 0.04 | 0.21 |

With 45 s for the initial machine gate in each batch, a batch costs
806.4 + 24 × 8.80 + 45 = 1,062.6 s before staging. Allow 400 s on
first use, 30 s at later boundaries, about 79 minutes total. Advertise
**80 minutes**. Doubling all child allowances and charging 500 s of
setup leaves 26.2 s of first-batch headroom. This is a sensitivity,
no guarantee. The registration can still time out on slow hardware,
repeated cold builds or a busy system. Respect the cap. A partial,
invalid or inconclusive outcome confers no further attempt.

The full grid still has 1,152 measured records, with 384 discarded
warmup calls. The thread and file totals, distribution across arms,
primary comparison, guardrails and diagnostics are unchanged.
