# The current full vector on the i9

**4.718 GB/s** is the median-time result of the paid `decode_parallel` arm in [#3437](https://github.com/lmmx/mibz2/pull/3437). It returned 838,800,784 bytes in 177.773 ms. All twelve runs used a 10-thread request with all 20 logical CPUs available on the physical i9-10900K. The compact decoder's source tree `9747fed2cff1fe6110ac5ec6b416f1c0be1de68d` is identical to [the released v0.5.29 commit](https://github.com/lmmx/mibz2/commit/13b237d20a709695efcf6a3af989b752d162aa4a). The [release](https://github.com/lmmx/mibz2/releases/tag/v0.5.29) was published at 14:36:56 UTC. Tag object `bfde3917cf94f5b7e40fa70e73b29ea5c5d885f8` peels to `13b237d20a709695efcf6a3af989b752d162aa4a`. Cargo.toml and Cargo.lock differ only by the package's own version. The release harness example also changed. This is an actual public call using that source, in a different executable from release scaling. Do not label the rate as a 0.5.28 result or a two-tag comparison.

| Goal | Time for the whole call | Time to recover from this median |
|---|---:|---:|
| 6 GB/s | 139.800 ms | 37.973 ms |
| 7.5 GB/s | 111.840 ms | 65.933 ms |
| 10 GB/s | 83.880 ms | 93.893 ms |

## What ran

The [default-feature control](https://github.com/lmmx/mibz2/blob/6874d0bf1d927eeb85b67949dd9ce24fdcefdff0/research/composition-probes/pool-ideal-delivery/main.rs#L22-L51) calls [the public decoder](https://github.com/lmmx/mibz2/blob/13b237d20a709695efcf6a3af989b752d162aa4a/src/lib.rs#L1077-L1111). The scanner and owned compressed chunks feed eight OpenCells workers with 32 slots. Four scoped copiers write the caller's vector. The zero workers and window in the whole arm's raw JSON are placeholders. The unmodified code and host identify this route, and the matched streaming control reported 8/32. No forced plan, precomputed length, block offsets, predecoded data, caller output allocation or replay is used for the whole arm.

The [clock](https://github.com/lmmx/mibz2/blob/6874d0bf1d927eeb85b67949dd9ce24fdcefdff0/research/composition-probes/pool-ideal-delivery/main.rs#L191-L220) starts with compressed input resident in memory, covers a fresh returned vector and stops before destruction. Each arm runs in a fresh process, warms up with a full comparison and verifies again after the timed pass. The timed vector itself is observed at return and dropped outside the clock. The verification passes check content. Process CPU and RSS cover all passes. The median whole-process peak was 940.58 MiB. The timed interval ranged from 175.421 to 189.878 ms. Threads denote the request, never the total number of live threads.

| Paid control | Output delivered | Median ms | Decimal GB/s |
|---|---|---:|---:|
| **Whole** | **One fully materialized vector** | **177.773** | **4.718** |
| Stream Read | Reusable consumer buffer | 151.525 | 5.536 |
| In-memory pool Read | Reusable consumer buffer | 134.790 | 6.223 |
| In-memory pool lend | Borrowed blocks | 131.911 | 6.359 |

## Implication for engineering

The call returning a vector took 1.1641 [1.1258, 1.2037] times the streaming reader's time, a median 25.12 ms within-round difference. This comparison shares the stream worker family but also changes consumption, ownership and scheduling. The whole call recorded about 5.89 million timed LLC load misses against 1.64 million for the streaming reader. The contrast includes first touch, retains the output, and cannot isolate one copy. The pool changes scanning and scheduling too. The median whole-to-lending gap is 45.86 ms. Even erasing that entire difference would still leave 48.03 ms to recover. These comparisons describe different contracts. Their cost differences need a paid transfer test.

The registered model selected **construction plus emission**. Supplying both on the instrumented reader reduced paired wall by about 32.9% versus its own instrumented control. The measured joint log saving was 0.3990 [0.3822, 0.4158] with interaction −0.1202 [−0.1474, −0.0931]. The arm replayed 838,790,648 bytes and supplied decoder state. Both conditions disqualify its absolute throughput from the whole-output target. The instrumented baseline recorded 932 flat tours. This identifies a reason to reduce work across construction and emission together and to keep the final consumer in a paid test. The separate wakeup-only candidate missed its advance rule. Read ratio 1.0112 [0.9945, 1.0282], loan ratio 1.0039 [0.9856, 1.0225]. Stop that variant.

## Reproduction

* [Receipt](https://github.com/lmmx/mibz2/tree/451befeba2367dde827a74c8163e6d393b5563bd/receipts/bench-pool-ideal-delivery/20261215T142824Z-6874d0bf1d92) for the exact reviewed pin `6874d0bf1d927eeb85b67949dd9ce24fdcefdff0` and [raw bundle](https://github.com/lmmx/mibz2/blob/0c3947eaff66c9fce005b71c5ecf7609cf716e3e/pool-ideal-delivery/run-20261215T142829Z.tar.gz), SHA-256 `d53a153bbcd247bc3cd38dfc697f11aa0a7f7f2be8a1321e575f1baaabfce0ef`.
* Control executable SHA-256 `f95f7fc82f7a0de39f116b5b36a9bed63a36ac093866a626760a0c074c61e90d`. Rust 1.99.1. The attempt ended at 14:34:02 UTC on 15 December 2026, exit zero, 321.96 seconds measured by the runner.
* The workstation scorer returned VALID DIAGNOSTIC. The readback independently checked digest, recipe and build pins, host and quota, all 336 outcomes and the 12 randomized rounds of 28 arms, counters and paid medians. Clock spread was 1.00018 and instrumented/control geometric ratio 1.01506. [Paid control rows](whole-x4.csv) reproduce the reported medians. Intervals are two-sided paired log-time t intervals. The whole-to-stream ratio is an additional descriptive comparison between different contracts.
* [Release measurement request](https://github.com/lmmx/mibz2/pull/3463#issuecomment-7738288500) for both released builds. Record their own affinity, warmup, input and hash, separate API time and full harness wall. The [initial two-tag attempt](https://github.com/lmmx/mibz2/tree/0af4fbe6bb3a1289fe44fb6d2fe50eff087b738e/receipts/bench-release-decode-parallel/20261215T151952Z-13b237d20a70) failed without a bundle. Do not infer an unmeasured release or thread count.
