# 0.5.42 induction and wiring

**STOP.** The saving on ordinary exposed output in D (9.14%) did not repeat
in J (0.23% slower). Both intervals include parity. Difficult exposed medians
regressed 26.02% D and 2.05% J. Native whole on wiki regressed 15.43% D and
28.46% J. The frozen speed and regression requirements fail. No candidate
handoff, integration, i9 request or unchanged retest. The measurements are
too noisy to attribute those individual wall changes to the patch or to rule
out a small effect. The structural evidence is much smaller than the target.

The [forecast and rule](FORECAST.md) at
`4d77a9afe71f3b57c14ff52dda945afc6042cebb` preceded implementation.
The joint prediction was a **0.55% whole-time saving** on ordinary input and
0.6% on difficult input. The handoff required at least 5% on ordinary exposed
whole output in **both** layouts, plus structural, parity, API and RAM checks.
The [diagnostic](DIAGNOSTIC.md) was separately fixed before wall timing.

[IW.patch](IW.patch) at `119673c094dd8a2720f03fcf35e5bbd416e85509`
applies to the published 0.5.42 source at
`139e39d32f452fc86df4fcc0b93f2b9b2301da32`. It defers tail-link clears in
BM8 and feeds chunk and epoch fragments through one vector writer. No new
unsafe block, function, intrinsic or unchecked access. The control flow and
operation order **inside existing unsafe paths change**. This is branch-only
research and lacks independent safety review. It does not change spelling,
traversal, streaming logic, feature selection or machine policy.

## What the profiles explain

[Instruction totals](prices.tsv) include all sites in the release's induction
and wiring categories. [Site analysis](sites.tsv) separates executed alignment
padding. [Mechanism and dependencies](MECHANISM.md) gives the invariants,
branch sites, control-flow census and remaining opportunity.

* On 233 ordinary BM8 blocks the loop eliminated 3,065,757 hot link clears.
  Excluding reported padding, induction saved 5.94M instructions in each
  layout. The two empty tests survived. Stack traffic did not fall as expected.
* Wiring kept split bands in the vector path but introduced a serial clamped
  index and additional fragment tests. On ordinary data its adjusted instruction
  count was flat and it added 1.58M conditional branches. On the 136 difficult
  BM8 blocks it saved about 0.98M adjusted instructions.
* Combined simulated conditional misses fell 2.62% D and 2.35% J on ordinary
  data, 2.65% D and 2.62% J on difficult data. The observed instruction and
  simulated miss changes reprice to only 0.17% D and 0.20% J of whole wall on
  the original i9 scale. Hardware prediction, data stalls and concurrency may
  differ substantially. There was no local CPU PMU or new i9 measurement.

## Full calls

Local Xeon Platinum 8573C VM, four CPUs, default D and 32-byte branch-aligned
J. The [layout audit](audit.json) found 3,046 and 3,054 unfused 32-byte
crossings in base D and IW D, zero in both J builds. `direct` is the full
`decode_parallel` API with the release ledger's four-core machine override
and general route enabled. It exposes the constructor under this quota.
`whole` keeps native policy with four threads. `one` is `decode`, and
`memory` and `stream` drain the two parallel readers. The input and output
bytes are fixed. Wiki comprises 431 whole blocks, h06 comprises 142 distinct
difficult blocks, and x4 repeats wiki four times. These are diagnostic inputs.

Median milliseconds, then median paired IW/base elapsed ratios with
descriptive 95% pair-bootstrap intervals. Lower is better. The ratio is
computed before the median. All pairs and outliers are retained.

|Input and API|Pairs per layout|D base → IW ms|D ratio [95%]|J base → IW ms|J ratio [95%]|
|---|---:|---:|---:|---:|---:|
|wiki direct|12|186.3 → 178.0|0.909 [0.664, 1.090]|192.9 → 193.4|1.002 [0.932, 1.220]|
|h06 direct|12|146.2 → 170.8|1.260 [0.916, 1.600]|148.0 → 155.6|1.020 [0.817, 1.171]|
|x4 direct|6|837.4 → 730.8|0.837 [0.762, 1.053]|744.8 → 726.5|1.050 [0.809, 1.189]|
|wiki one|6|593.1 → 520.3|0.916 [0.766, 1.071]|511.6 → 652.7|1.324 [0.985, 1.477]|
|h06 one|6|519.1 → 444.1|0.990 [0.692, 1.052]|515.9 → 449.3|0.922 [0.718, 1.143]|
|wiki whole|6|262.6 → 326.2|1.154 [0.986, 1.444]|262.2 → 353.2|1.285 [0.836, 2.333]|
|h06 whole|6|220.4 → 196.4|0.942 [0.818, 1.102]|204.4 → 188.4|0.915 [0.872, 1.146]|
|wiki memory|6|201.2 → 182.8|0.857 [0.613, 0.985]|180.2 → 186.8|1.060 [0.840, 1.176]|
|h06 memory|6|158.5 → 163.0|1.014 [0.914, 1.179]|152.0 → 174.1|1.142 [1.012, 1.306]|
|wiki stream|6|177.1 → 183.2|0.950 [0.610, 1.146]|192.6 → 312.1|1.447 [0.909, 2.514]|
|h06 stream|6|150.0 → 155.8|1.018 [0.760, 1.128]|160.4 → 177.3|1.045 [0.944, 1.467]|

[All 32 cells](wall.tsv) include wins, RSS and the five additional breadth
inputs. Wiki x4 also splits by layout. The J reader and serial wiki medians
lose 6.0% to 44.7%, while their D counterparts improve. With six pairs each
and substantial VM variability these are guardrail failures, not stable
estimates of decoder regressions. No selection by layout or input.

No new heap allocation or buffer. Median peak RSS in KiB on exposed wiki
was 237,170 → 237,174 D and 236,642 → 236,632 J. On h06 it was
149,164 → 149,718 D and 149,322 → 148,796 J. On x4 it was
891,582 → 891,436 D and 891,700 → 891,160 J. The largest median RSS
increase anywhere was 2.09% (records J). These are process high-water
marks including verification, not a measure of allocator traffic.

## Inside the two loops

[Worker clocks](stage.tsv) cover eight further pairs per cell. The counts
matched on all measured calls. Elimination includes bottom assignment and
the wire scope covers the forward writer, excluding gap projection.
The ratios include any time workers were descheduled.

|Scope|wiki D|wiki J|h06 D|h06 J|
|---|---:|---:|---:|---:|
|Elimination|1.099|0.927|1.027|1.030|
|Wire|1.021|0.891|1.015|1.013|
|All four timed regions|1.044|0.931|1.020|1.059|

Neither loop reached the prespecified <0.97 in all four cells. The ordinary
direction by layout even reverses relative to uninstrumented full-wall
timing. This diagnostic cannot isolate the two changes' individual wall
effects.

**Budget reassessment, 11:21 UTC, about 34 minutes after start.** The screen
finished before the planned 60-minute checkpoint. The original price needs
79.1M saved cycles per ordinary copy for 5%, against 2.75M to 3.17M observed
in the model. Even removing every simulated miss at zero instruction cost
prices below that threshold. See [remaining opportunity](MECHANISM.md#remaining-opportunity).
There is no priced follow-up of the required size. Stop early. Retain this
negative record, with no production change and no workstation reservation.

## Correctness and replication

All four builds matched lbzip2 byte for byte on seven files over seven
routes, including sequential reader and block-range calls. In each layout
69 malformed cases × seven routes matched baseline on returned errors and
every delivered byte. This includes 84 route/case combinations with nonempty
prefixes. See [parity.log](parity.log) and [errors.tsv](errors.tsv).

The D run passed 409 library tests and 34 integration tests, with seven
ignored library tests. The one unpinned library failure, CPU topology, also
failed on the unmodified release and passed on both pinned to four CPUs.
The extended J Open tests passed 89 with five ignored. They compare 6,284
intermediate list states to the general loop and cover reversed destinations,
canaries, chunk, spill and epoch boundaries. See [test excerpts](tests.log).

[Reproduction](REPRODUCE.md) includes pins, builds, timing and verification.
Run `python3 verify.py` here for the offline consistency checks.
[Raw elapsed and RSS observations](IW.jsonl) and
[raw instrumented observations](clocks.jsonl) are separate.
