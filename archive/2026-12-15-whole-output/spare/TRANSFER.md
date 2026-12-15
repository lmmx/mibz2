# Transfer the #3430 gain into the public call

**Keep REDESIGN on the reviewed arm.** The [full paired table](../evidence/placement.csv) and [384 observations](../evidence/placement-raw.csv) preserve the two balanced i9 batches. The [frozen rule](https://github.com/lmmx/mibz2/blob/a5ae4b37e3a961a3e2a38b159eeaed4508ca7640/research/composition-probes/pool-contiguous-output/README.md#L119-L167) compares each arm with the public control at the same request. It found a whole-call win at ten on Wikidata ×1 and a blocking text ×8 loss. Peak memory rose 16.25 MiB at the focal cell and the known speculative allocation failure independently excludes that implementation. No trial in this comparison measured this architecture on ×4.

[The separate #3480 readback](https://github.com/lmmx/mibz2/blob/3c3584936dd121d5eddbead1f0c753f586415781/frontier/deltas/2026-12-15-pool-contiguous-output-readback.md) reports nine passing scorer tests at the exact dispatch pin and the same REDESIGN verdict from the registered scorer. Direct placement won all 16 focal API pairs. Leave the measured benchmark on its research branch.

## What the new results suggest

Here are candidate medians only. Each batch contributed eight observations. Worker count includes the caller. Both ten and twenty requests used the same maximum of ten. The direction at eight workers versus ten repeats in both batches on each input.

| File | Request | Pool workers | Batch 0 API ms | Batch 1 API ms | API ms | Process CPU ms | Peak MiB |
|---|---:|---:|---:|---:|---:|---:|---:|
| wikidata | 8 | 8 | 49.957 | 50.346 | 50.047 | 402.6 | 254.8 |
| wikidata | 10 | 10 | 46.665 | 46.794 | 46.728 | 456.9 | 265.7 |
| wikidata | 20 | 10 | 46.825 | 46.925 | 46.888 | 456.0 | 264.7 |
| text-x8 | 8 | 8 | 68.042 | 64.635 | 65.615 | 498.1 | 145.7 |
| text-x8 | 10 | 10 | 80.859 | 78.024 | 78.483 | 735.6 | 165.5 |
| text-x8 | 20 | 10 | 76.883 | 80.951 | 78.149 | 729.1 | 166.9 |

On text ×8, increasing workers from eight to ten coincided with an extra 237 ms of process CPU and 12.9 ms of API time. The same change bought 3.3 ms of API time on Wikidata ×1. Ten independent decoders and their scratch may compete for cache or other shared resources. The two requested counts also change discovery, the admission window and scheduling. These observations do not isolate the cause. Do not combine cells from different thread counts into a synthetic verdict.

## Optional worker-count draft

[worker-count.patch](worker-count.patch) is an independent overlay on the fallible reference. It can also be applied over the [spare writer](STATUS.md). The draft is uncompiled and unmeasured. No default entry point changes. Keep it out of the existing #3430 attempt and review it with fresh ownership before using it.

The [#3429 hypothesis](https://github.com/lmmx/mibz2/blob/1827a6b3ec8fcfe56688ed5833eac5fff81d7459/research/composition-probes/whole-pool-parallel-copy/README.md#L23-L32) used one candidate per worker per 512 KiB of compressed data. Placement has already discovered all candidate offsets. The draft reuses their count with no sampling or extra input pass. After the existing clamp, only a ten-worker request can change. When density is below ten candidates per 512 KiB, the draft starts eight decoders including the caller. The scan count stays unchanged. The existing pool still caps running decoders by the number of jobs.

| Input | Compressed bytes | Candidate positions | Per 512 KiB | Decoders for 10/20 |
|---|---:|---:|---:|---:|
| Wikidata ×1 | 11,854,933 | 431 | 19.061 | 10 |
| Wikidata ×4 | 47,419,732 | 1,724 | 19.061 | 10 |
| Text | 1,191,795 | 8 | 3.519 | 8 |
| Text ×8 | 9,534,360 | 64 | 3.519 | 8 |
| Random | 1,774,781 | 3 | 0.886 | 3 |

These are deterministic predictions of the proposed selector. Counts use the existing Wikidata census and a separate bit-level marker search on SHA-256-verified text, text ×8 and random. False markers can alter the count and can never confer validity. Preserve the per-item and candidate limits, order, CRC and exact stream-chain verification and stock fallback. Many tiny streams can inflate the density. Test larger sparse streams and highly fragmented data separately. This is a prospective choice from an observed pattern with no independent validation.

## Recover and test

From the full clone with the [archive variables](../README.md) set, start with the two unchanged reference and spare arms from [STATUS.md](STATUS.md). The following adds two new directories. The flag applies the same optional hunk to either arm and verifies the resulting SHA-256. Keep all four local variants separate so the writer can be tested without changing the worker count.

```sh
python3 "$d/spare/stage.py" "$tmp/bounded-count" --reference --adaptive
python3 "$d/spare/stage.py" "$tmp/spare-count" --adaptive
for name in bounded-count spare-count; do
    (
        cd "$tmp/$name"
        cargo test --locked --release --features pooled-division --lib pooled
        cargo build --locked --release --features pooled-division --example ab
    )
done
```

The new tests check the equality boundary, integer extremes, smaller worker requests, two twelve-member streams with different densities, forced reservation refusal and two corrupt block CRCs after good members. Run the pressure, mutation, Miri, cancellation and growth checks from the writer instructions as well. Validate the patched source against the actual intended release on the then-current branch. The archive protects the historical bases only.

## Decision for the next production comparison

First confirm the allocation repair, eliminate unsafe exposure of uninitialized bytes and check that the candidate pays for scanning and exact fallback. Keep the pressure-tested bounded reference as the control for the new writer. Compare the two counts locally for route and cost diagnosis. Avoid tuning thresholds on more cells from this same grid.

Seek one independently reviewed comparison of the strongest resulting production implementation against the then-current public default. Use the primary unrestricted i9 ten-thread Wikidata ×4 **API time to fresh vector return**. Include ×1, text ×8, text, random, controls for unchanged dispatch, pressure and the applicable policy grid. Verify code path and fallback separately. Charge ordinary allocation, copy, joins, verification, CPU, peak memory and failure behavior. Distinguish process costs from the API clock. Any public integration must keep a separate stock entry for recovery. Calling the newly routed public entry recursively from the existing research fallback can retry the same failed attempt.

The [concurrent #3478 proposal](https://github.com/lmmx/mibz2/pull/3478) covers page provisioning, economical growth and an unrestricted ×4 stock control. Coordinate with its owner. Its staged stock result, if returned, could corroborate the absolute baseline. Its allocator changes and pooled-copier arms answer a different question. Keep the existing [paired release request](https://github.com/lmmx/mibz2/pull/3463#issuecomment-7738288500) distinct.
