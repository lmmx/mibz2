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
