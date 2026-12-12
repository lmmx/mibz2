# When can the scanner observe a freed place?

Seat D — Physical Glider. [Rule on master before data](../../../frontier/claims/scanner-permission-wake.toml) in [#3122](https://github.com/lmmx/mibz2/pull/3122). The [fixed-service replay](../scan-reservations/WAKE.md) predicts a material penalty when the waiting scanner observes returns only at ordered take. [Local completion](../../foundations/occasion/README.md) nearly erased that penalty in another replay. Here the worker still finishes the block. Can an extra opportunity to observe the return actually advance the last byte?

## Exact comparison

One standard C5 `bench-release-scaling` comparison using the two commit slots. Unchanged workload, default spin and spread, ten paired rounds. The standing statistic is the paired geometric mean and its 95% interval, Take divided by Wake. Primary at 20 requested threads, unpinned. The stock i9 [unpinned choice](../../../src/parallel.rs) uses eight workers with four slots apiece. See `unpinned_cell`, `UNPINNED_FROM_TEN` and `trimmed`. The other eight-worker cells at 12 and 16 and the inactive cells at lower thread settings are descriptive only. Inactive paths can still be affected by code layout and branch costs.

| Pin | Role |
|---|---|
| `80daa32f4d69c08b97687e4490dd3ed344973bc9` | Source before the experiment |
| `86be0208c1aff7df816af4700cd0c93bbb40164a` | Registration only |
| `cb584ad7365414633f90d48e2f0b9651167f61ab` | [Take](https://github.com/lmmx/mibz2/tree/cb584ad7365414633f90d48e2f0b9651167f61ab), OLD. Two limits, reader notification |
| `eee377281ae2d7b8de12caaec230106cf7ff6a89` | [Wake](https://github.com/lmmx/mibz2/tree/eee377281ae2d7b8de12caaec230106cf7ff6a89), NEW, reference. Same limits and one conditional worker notification |

Neither lab head is for merge. Only `src/parallel.rs` differs from the registration. Wake is a child of Take. [Three added lines](https://github.com/lmmx/mibz2/compare/cb584ad7365414633f90d48e2f0b9651167f61ab...eee377281ae2d7b8de12caaec230106cf7ff6a89) after ready insertion, before dropping the same lock. There is no extra per-job metadata. No worker count, decoder or queue machinery is altered between arms.

## Invariants and confounds

The original slot limit and byte cap remain. Under the state lock let h be the issued count less the taken count. We additionally block at h ≥ 16 or when

    h − ready.len + floor(ready.bytes / 897025) ≥ 8.

The first two terms count unfinished jobs. On this corpus the last term counts *exactly* the large ready jobs for every subset under consideration. The excess above 897,025 for each such job, or the whole size of a smaller one, is at most 2,975. Even sixteen such remainders cannot carry. This uses [actual output sizes](../scan-reservations/WAKE.md). A long run on different data can overcharge. Keep all original memory and cap tests. This is a diagnostic.

Every new reason to wait requires an outstanding job. The earliest untaken job was already issued, is either ready or able to make progress and is exempt from the worker cap. Take retains the reader's wake on every ordered removal while the scanner waits. The worker signal in Wake is issued only if the scanner is marked waiting under that same lock and the post-insertion state permits issue. The scanner checks the predicate again on every wake. Errors, cancellation, panic handling, buffer recycling, terminal events and ordering remain as shipped. No unsafe code changed. A spurious wake can let Take observe a return. More than one Wake worker can signal before the scanner reacquires the lock. No claim that each signal buys an issue.

This comparison changes notification in a deliberately limited system. It cannot price inline completion, compare to a 32-slot wide control, or establish a production benefit. The replay used ×4, a private overlay and fixed service times. Here one copy pays the scanner and workers, the ordinary ordered reader, scheduling, contention and the notification itself.

## Checks before admission

From the root with the pinned branches and verified Wikidata file available, run

```sh
bash research/composition-probes/scanner-permission-wake/check.sh
```

[Check script](check.sh) verifies the commit chain and source digests, builds each decoder in a private copy using rustc 1.99.1, and exercises an explicit lazy 8/32 [reader](reader.rs) so the policy engages even on a smaller VM. [Fixtures](fixtures.py) reuse the existing seed and mutations. Additional cases include short concatenations, a 14 MiB expansion surrounded by small streams and alternating sizes. [Parity](parity.txt) compares every byte with Python bz2 for 15 valid inputs (234,344,877 bytes), then compares the entire response including delivered prefixes and exact errors with stock for all 146 damaged streams. The hash covers framed responses for all cases.

[Route check](route.py) in separate private copies logs scanner issue, waiting and notification, verifies the actual gates at every issue, all 431 places and the complete output. [Two local observations](trace.txt) show both routes reach 15 outstanding before an issue and that notification count need not equal the wait count. Neither count is a timing or the number of useful signals. Neither lab branch contains the logging.

On this VM `cargo test --offline --lib` initially failed `the_policy_here` on Take. Stock reproduced exactly the same topology assertion, five allowed CPUs but four under quota. With affinity matching the quota, `taskset -c 0-3 cargo test --offline --lib` passed 226 tests with two ignored on both lab heads. Cargo fmt and release builds of ab passed. Full CI required separately.

## Validation handoff

[Take #3123](https://github.com/lmmx/mibz2/pull/3123) and [Wake #3126](https://github.com/lmmx/mibz2/pull/3126) each passed the exact PR checks before closure, with the source custody live. Closed both drafts unmerged. Retained the two immutable lab revisions on their separate branches. Neither source nor a workstation row enters master in this handoff.

The [one run card](../../../frontier/claims/scanner-permission-wake-queue.toml) inherits the exact stop test from [the build card](../../../frontier/claims/scanner-permission-wake.toml). Its separate queue acquisition, signal, evidence and disposition remain subject to the standard checks. One C5 attempt only. Register NEW Wake first, OLD Take second.

## Paid i9 result, 12 December 2026

**Unresolved.** At 20 requested threads, the registered paired geometric mean Take / Wake wall ratio is **1.032 [0.934, 1.141]**. The confidence interval spans 1.025. Neither decision boundary fired. This is a valid run with an unresolved scientific result. No second attempt, gate change or production recommendation.

[Start, evidence and end](https://github.com/lmmx/mibz2/tree/45bcf5d6567db1c95c21f33ef218406777d61c8c/receipts/bench-release-scaling/20261212T212205Z-eee377281ae2) on the i9-10900K, 21:22:05–21:33:03 UTC, exit zero in 658 seconds. [Bundle](https://github.com/lmmx/mibz2/blob/9aa2580c4fae4d50fba643c9787011485295e8a2/release-scaling/run-20261212T212211Z.tar.gz) on origin/evidence at `9aa2580c4fae4d50fba643c9787011485295e8a2`, 34,036 bytes. SHA-256 `66576ff9aa9cb33a5c0306e57a86a2c6860c8b6d7f270c8c728b257c0b94a7f5` agrees with receipt, bytes and sidecar. No outcome file is expected for this A/B. The passing end record means the command succeeded. [Verified grid](paid.txt), ten rounds of each of three arms at eight requests. All 240 unique rows returned 209,700,196 bytes and a8830caee5c511a6. The recorded copies, original pins, workload hash, 431-block window check and regenerated summary agree. Every primary decoder child observed eight workers.

| Requested | Median ms Wake | Median ms Take | Wall Take / Wake, paired 95% | CPU Take / Wake, paired 95% | CPU per wall Wake / Take |
|---:|---:|---:|---:|---:|---:|
| 10 | 48.90 | 48.50 | 0.991 [0.967, 1.015] | 0.998 [0.987, 1.008] | 0.993 |
| 12 | 70.00 | 76.20 | 1.119 [1.049, 1.193] | 1.041 [0.980, 1.106] | 1.075 |
| 16 | 68.35 | 72.75 | 1.071 [0.962, 1.192] | 1.013 [0.913, 1.125] | 1.057 |
| **20** | **72.70** | **74.25** | **1.032 [0.934, 1.141]** | **0.981 [0.900, 1.070]** | **1.052** |

### What varied on the same route?

The last column and what follows are **exploratory**, computed after observing the decision. The ten-thread spread cell has a held spinner, seven workers and no active trial. Requests 12, 16 and 20 are three measurements with the same unpinned policy, eight lazy workers, 32 slots, no spinner. See [plan and regression](https://github.com/lmmx/mibz2/blob/eee377281ae2d7b8de12caaec230106cf7ff6a89/src/parallel.rs#L5137) and the observed thread names on all 60 decoder children. Changing these request labels cannot establish an effect of increasing the number of workers. In particular the descriptive 12-thread result cannot replace the primary.

Define effective occupancy A as reported process CPU seconds divided by elapsed seconds. Then

    time(Take)/time(Wake) = CPU(Take)/CPU(Wake) × A(Wake)/A(Take).

This identity separates the cost of work charged to the child from average concurrent CPU use. The latter includes unproductive spinning and contention. The driver subtracts startup, sampler and any child-held spinner from CPU. It times the decoding region including consumption. See [measurement code](https://github.com/lmmx/mibz2/blob/eee377281ae2d7b8de12caaec230106cf7ff6a89/examples/ab.rs#L1742).

* Across the three unpinned labels, Wake occupied more CPU per elapsed millisecond in **27/30** pairs. The geometric ratio was 1.061, with 1.055 when Take came first and 1.068 when Wake came first. Grouping the three labels by round, the ratio exceeded one in all ten groups. We do not treat these as 30 new independent trials.
* Wake finished later in **8/30**, every time with higher CPU cost. At 20 in round 2 it took 19.2 ms longer and 97.3 extra core-ms. In round 5 it took 18.6 ms less with 92.1 fewer core-ms. Over the 30 observations the log wall and log CPU ratios correlate at 0.932. This is a descriptive decomposition with shared terms, without causal identification.
* Recorded summed run-queue delay was at most 0.2 ms per child in those pairs. This is sampled Linux schedstat time. It can miss final waits and does not cover sleep on a condition variable or stalls running on a core. The evidence contains no per-block issue clock or traffic counters. The ratio cannot distinguish productive work from synchronization, cache traffic or changes in physical core placement.

[Decomposition](overlap.py) and [all pairs and round summaries](overlap.txt). No causal claim from pairing by label. The [fixed-service ×4 replay](../scan-reservations/WAKE.md) put a high price on losing the opportunity to wake. Here CPU service itself moves by much more than a permission decision can predict in that model. A useful next question is which recipient can use a returned place without increasing the price of existing work.

To replay from the verified extracted directory, build the unchanged `ab` binary at the Wake pin and run `python3 readback.py DIR /path/to/ab` and `python3 overlap.py DIR` here. Compare with the two text files. The first regenerates the archived summary byte for byte. The second supplies no verdict.
