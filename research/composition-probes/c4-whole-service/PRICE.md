# What would have to get cheaper?

## Use whole-output service

The [release calls](data/release.tsv) give median API times 104.1725
and 103.614 ms for 10 and 20 requested threads respectively. The direct
decoder caps workers at ten. The latter median yields 8.0954 decimal
GB/s. The independent [physical calibration](data/whole.json) is **whole**
mode of 0.5.42 on the same 838,800,784 bytes. It is the reference for
the following estimates. No new physical runs were taken.

* Target 83.8800784 ms. From 8.10 GB/s the required time reduction is
  19%. From the 103.972735 ms calibration it is 20.093 ms or 19.33%.
* 1,002.013 core ms at effective 5.04957 GHz. Mean parallelism 9.637.
  Ten perfectly busy workers at the same total CPU time would need
  100.201 ms. The 3.771 ms gap includes every source of non-utilization,
  even work outside the worker epoch. There is no 20 ms balancing win
  at fixed service and worker count.
* Divide work savings by ten. For the conservative composed price multiply
  positive savings by 0.8359, following the empirical
  [overlap convention](../../cost-map/plan.py). It comes from historical
  multi-stage stacks and includes some tail effects. The replay also
  models tail effects. Present the unadjusted numbers alongside it.
  The factor is a sensitivity, especially for single-stage changes.
* At fixed slack, required gross CPU savings for the target are
  200.927 core ms at unit conversion or **240.372 core ms** adjusted.
  Five percent of baseline wall needs 51.986 or **62.192** core ms.
  These are screens, not mathematical lower bounds on a new algorithm.

Measured physical stage estimates are inclusive of current optimizations.
The user-mode categories below subtract each stage's kernel-mode samples.
Costs that execute jointly may not be separable in code. The second column
is paid once. The last two show the fraction of each named cost needed
in isolation under the conservative conversion before any new work.

| Whole ×4 component | Core ms | Wall ms if entirely free, adjusted | For 5% | For 10 GB/s |
| --- | ---: | ---: | ---: | ---: |
| Header/Huffman, joined front and MTF | 150.37 | 12.57 | 41% | 160% |
| Unfused rank-front and pass one | 38.70 | 3.24 | 161% | 621% |
| Induction | 118.11 | 9.87 | 53% | 204% |
| Wiring | 97.29 | 8.13 | 64% | 247% |
| Inverse-BWT chase with tape | 138.73 | 11.60 | 45% | 173% |
| Expansion with user stores | 167.57 | 14.01 | 37% | 143% |
| Dictionary run edits and CRC | 9.81 + 38.13 | 4.01 | 130% | 501% |
| Kernel samples in chase and spelling | 40.93 + 169.73 | 17.61 | 30% | 114% |
| Candidate scan, user only | 13.84 | 1.16 | 449% | 1,737% |

Rank work after the joined front, induction and wiring together cost
254.10 core ms. They would need a 24.5% reduction to buy five percent of
wall, or 94.6% to fill the gap. The kernel row is a proxy for output
provisioning. It also includes other kernel work. Faults can occur in
other stages. The simulator keeps the entire scan, 0.15 core ms of
fallback BWT and 18.58 core ms of other costs, including all remaining
kernel time. The [calculator](evidence.py) first reproduces the older
count-based price in [budget.txt](data/budget.txt). The actual C4
projection below supersedes that initial screen.

## Check the representation before transferring a count

C4 enables position edges and gap projection, then edits the dictionary
before it can establish an output length. The [stopped Read study](https://github.com/lmmx/mibz2/tree/1812689a95111c8b0d23be76f0966479d05539f1/research/composition-probes/worker-return-cost)
used another graph construction path. The 25.9% band discrepancy triggered
the [read-only check](FOLLOWUP.md). The two-sweep constructor was never
built, timed or searched in this investigation.

On each real rank cycle, start at the protected root. Check valid targets,
no early return, closure at exactly m visits, exact expanded length and
all 96 anchors. Mandatory boundaries are the original anchors, self-loops
and local rank minima. Between them, count maximal prefixes fitting either
five literals or one nonliteral plus up to three literals. No packet or
index is emitted. The allowed strings are closed under taking contiguous
substrings. In an optimal partition, lengthening the first piece to the
maximum valid prefix can only remove complete pieces or shorten the next
one to a valid suffix. Repeating this proves prefix greedy is optimal.
The same argument backwards gives the same count as suffix greedy.
[The checker](count.py) also compares both with exact dynamic programming
on every binary sequence up to length 13.

| Actual C4 quantity | ×4 before edits | ×4 after | Disjoint h06 after |
| --- | ---: | ---: | ---: |
| Rank blocks | 928 | 928 | 136 |
| Bands | 2,451,480 | 2,451,480 | 622,241 |
| Retained visits | 105,473,568 | 105,473,568 | 27,896,313 |
| Mandatory starts | 34,397,380 | 34,397,380 | 9,143,505 |
| Bounded groups | 43,290,884 | 43,297,024 | 11,981,132 |
| Long words | 6,796,728 | 6,796,400 | 1,425,268 |
| Long bytes | 679,048,556 | 679,026,412 | 75,729,595 |
| All rank bytes | 835,190,648 | 835,165,292 | 122,399,905 |

D and J agree block for block. Before edits, mandatory and bounded
counts match the old graphs exactly, despite different band counts.
Edits add 6,140 bounded starts on ×4 and 2,783 on h06. This gives
**58.95%** and **57.05%** fewer rank visits. The four additional
199,189-visit blocks bring total ×4 program visits to 106,270,324.
Credit only the 62,176,544 removed rank visits. This is a count of
possible groups on these complete cycles. It supplies no gather,
payload, address, storage, fallback or construction implementation.

## Price an exposed saving and the price of getting it

For a same-size comparison take the earlier 30.4151 **gross** core ms
per copy, scale to four and distribute by removable visits. In the
earlier ordered x1 Read model, worker savings of that order advanced
the wall by only 0.104 / 0.340 ms in D/J. Those are [historical conditional
estimates](https://github.com/lmmx/mibz2/blob/1812689a95111c8b0d23be76f0966479d05539f1/research/composition-probes/worker-return-cost/VERDICT.md),
with a different caller and scan path. Do not multiply those wall figures
by four.

For a C4-specific comparison, price a long visit at 8.685 ns × 5.3 GHz
divided by the calibrated GHz. This is a transferred
[46-cycle reference](../../../frontier/deltas/2026-12-22-long-visit-pmu-readback.md)
from an earlier version. Hold 61.954 core ms in place. Allocate the
rest of the user spelling and chase by original visits. This deliberately
gives credit for short expansion proportional to the visit reduction,
including overhead that probably survives. Keep all run edits, CRC,
destination page work, discovery and fallback. For a block with m visits
and r bounded starts remove (m−r)/m of the eligible service in that
block only. The more conservative variant changes just the chase.

Replay on the actual 1,724 lengths and W10 scheduling rules. Anchor the
unchanged part of wall at the calibration. Charge the 13.91 core ms scan
separately and keep at least its CPU / 10 outside the epoch. Distribute
CRC and the output kernel proxy by decoded bytes. Attribute the page
charge to the final part of the task. A direct claim occupies the same
worker continuously through both chase and expansion. The placement of
this charge inside that interval therefore does not affect the replay.
Treat non-rank blocks as pending. Three shapes price the other pre-claim costs.

* The medians of measured VM block service by stage, separately for W4
  and W10, D and J. Non-rank planning provides a proxy for its front.
* A structural sensitivity using retained counts, with output size for
  the front and residual. This is the same vector in four rows.
* The [documented correction](SHAPES.md) using combined front and rank
  durations to apportion those two physical prices.

Of 12 baseline rows, both W4 stage transfers and W4 D after combining
front and rank fail the scan check. Their deficits are 1.547, 2.084 and
0.164 ms respectively. [All 360 projections](data/forecast.tsv) include
them. The following ranges cover the nine compatible rows, six distinct
shapes. No trial is removed from the raw timings. A compatible shape
only satisfies work conservation and the scan bound. Ranges are scenario
sensitivity, not confidence intervals or observed speedups.

| What changes | Saved core ms | Work / 10 ms | Replay wall ms saved | With overlap adjustment | Resulting GB/s |
| --- | ---: | ---: | ---: | ---: | ---: |
| Earlier gross work ×4 | 121.66 | 12.17 | 10.27–12.21 | 8.58–10.21 | 8.79–8.95 |
| C4 bounded groups, traversal only | 81.17 | 8.12 | 6.28–8.12 | 5.25–6.79 | 8.50–8.63 |
| Also half the proportional short expansion | 112.07 | 11.21 | 9.43–11.19 | 7.89–9.35 | 8.73–8.87 |
| Also all proportional short expansion | 142.96 | 14.30 | 11.90–14.36 | **9.95–12.00** | **8.92–9.12** |
| Same, pay one additional wiring equivalent | 45.68 | 4.57 | 2.06–4.85 | 1.72–4.06 | 8.20–8.40 |
| Also scale long cost, free bounded construction | 179.46 | 17.95 | 15.30–17.98 | 12.79–15.03 | 9.20–9.43 |
| Unlimited payload, fixed long cost | 163.43 | 16.34 | 14.08–16.83 | 11.77–14.06 | 9.10–9.33 |
| Unlimited payload and proportional long cost | 205.17 | 20.52 | 18.60–20.93 | 15.55–17.49 | 9.49–9.70 |

The last sensitivity just touches the target in some unadjusted shapes.
It gives away the payload limit, construction and a portion of copying
long words that must still be produced. It is no route to a paid win.

On W10-derived stage shapes, the bounded case saves 11.90 / 12.61 ms
before adjustment in D/J. Window idle grows from 2.15 / 2.07 to
4.34 / 3.40 ms, and the remaining tail changes from 0.41 / 0.29 to
0.61 / 0.64 ms. About **83% / 88%** of work / 10 still converts.
This accounts for the cost of ordered length discovery without
introducing an ordered delivery bottleneck.

### What a design would have to pay

At 5.04957 GHz a single added cycle per original rank costs 20.89 core
ms. All construction and consumption overhead together can cost at most
3.87 cycles per original rank to save 5%, or 0.89 cycles to save 10%,
under the optimistic proportional spelling assumption at ideal scheduling
and the specified overlap adjustment. The 10 GB/s allowance is already
**negative 4.66 cycles**. If only chase scales, the 5% allowance shrinks
to 0.91 cycles per rank, or 1.54 per successful merge. With half of
proportional short expansion it is 2.39 cycles per rank.

The existing wire costs 4.66 cycles per rank. A separate pass as costly
as wire already misses 5% even before considering new traversal format
decoding. That charge is a comparator, not a proved lower bound. A fused
replacement would have at most 8.52 cycles per rank including today's
wire, or 5.57 if only chase scales. It must establish directions and
boundaries, locate suffixes, combine and index their variable payloads,
keep edited commands available, protect every anchor and preserve retry.
Cross-band queue access and a dependent target read survive. The measured
band reduction does not reduce the number of those joins. No fused
design was identified with an independently supported price in this
range.

Volume matters. Across all rank blocks, the old indexed u32 entries
total 421.89 MB. An indexed u64 array totals 843.79 MB, while dense u64
roots alone would total 346.38 MB and need a mapping or changed successor
construction. These are sums across blocks. At the largest measured
m of 231,600, widening in place would require 926,400 more bytes per
active table and can overwrite an unread source. Keeping the original
for fallback and adding a full indexed array instead costs 1,852,800
extra bytes on that block. A code tape using one full u64 per group
would exceed the current u16 tape volume by 135.43 MB across the job.
No credit for a hypothetical packed tape is included. These are costs
of specific representations, not an impossibility claim.

## Alternatives screened before an implementation

* **Keep 32-bit links and only pair literals.** Even if every one of
  the 85,930,436 literals could be paired with another literal, at most
  42,965,218 visits disappear. That gives 56.09 core ms of chase, below
  62.19. Including proportional short expansion gives 98.79 core ms,
  leaving 1.75 cycles per rank at the 5% screen. Two unrestricted bytes
  plus a 17–18 bit target already exceed 32 bits without a tag. A
  restricted alphabet, boundary handling, tags and escape decoding would
  all need payment. No constructor search follows this counting bound.
* **Faster induction or wiring.** Halving either alone gives 3.69–4.91
  or 3.40–4.08 adjusted ms. A quarter off all three post-front rank
  stages gives 4.72–5.43 ms. The physical profiles report significant
  bad-speculation slots (30.11% induction, 23.11% wiring), which are
  neither time savings nor an implementable removal. The
  [one-pass strip result](../../../frontier/deltas/2026-12-26-strip-constructor-lb64-readback.md)
  was about 0.8% wall. A larger gain needs a different way to avoid
  work, beyond the version already shipped.
* **Cheaper emission.** All RLE1 edits and CRC together buy less than
  the 5% screen. Removing every long visit would just approach it, but
  would leave 679 MB to produce. The earlier 46-cycle experiment put
  44–49% of that visit price in ordering. Removing just that fraction
  here gives 2.28–2.54 adjusted ms. The same physical strip comparison
  measured width-class spelling at 1.0332 [1.0290, 1.0373] on ×4.
  Halving *both* chase and emission, with no new bill, projects
  11.64–12.87 adjusted ms.
* **Fresh destination.** The full output-associated kernel proxy
  removed from this profile would buy 16.76–17.75 adjusted ms. Even
  5% requires about 1,534 cycles saved per 4 KiB output page, inclusive
  of any new user instructions. The [earlier paced experiment](../../../frontier/deltas/2026-12-23-contended-first-touch-readback.md)
  isolated about 12.5 ms for first touch with another 4.9 ms residual
  on an older call. It did not find a large contended serialization.
  [128 KiB batch requests](../../../frontier/deltas/2026-12-22-direct-prefault-128k-i9-readback.md)
  had a ×4 call ratio of 0.9911 [0.9701, 1.0126] and lost on distinct
  blocks despite lower system CPU. [Owned huge-page preparation](../../../frontier/deltas/2026-12-24-owned-huge-first-touch.md)
  failed fragmented-memory or speed gates. Here the paid page control
  lacks a consistent win. Neither the subtracted oracle nor reuse of
  a prior destination satisfies a fresh-return contract.
* **Balance or more workers.** A zero-slack CPU model buys only 3.77
  ms. Shortening the planning window can delay work. Lengthening it
  increases live scratch. Eliminating all modeled window delay would
  save at most 2.97 ms in the compatible baselines. Taking 20 threads
  rather than 10 in the release harness still invokes at most ten
  workers. No resizing experiment is warranted by this price.
* **A combined change.** Removing a third of front, construction, chase
  and spelling simultaneously with no added cost saves 236.92 core ms.
  The resulting scenario range is 9.98–10.13 GB/s. That indicates the
  scale of joint avoidance required. It is not evidence for a method
  that can remove those operations.

Even the free bounded scenario leaves 97.41 gross core ms to find at
ideal scheduling with the overlap adjustment. That is another 38.3%
of the entire post-front construction bill or 46.2% of the output
kernel proxy. Paying a wiring equivalent raises the remaining requirement
to 194.69 core ms (76.6% or 92.4% respectively). A proposal combining
construction and visit reductions must avoid double-counting the wire
it replaces.

The partial gain is conditional on avoiding visits cheaply. A credible next proposal would have to
show where the saved service comes from and pay for every new operation
and byte within these allowances. None of the priced designs has that
property. The stopped constructor remains stopped.
