claim: u10-routed-queue
by: codex
outcome: done
evidence: origin/evidence:bench-u10-one-thread-adopt-i9/20261212T183037Z-2d5a3fcee6e1-batch-0003.tar.gz (d56f3a4b98890a9a716a1605f4e0467e9673e909, SHA-256 7c5c7bd2977bf1a6edfc105786978ce15405dd55afd564df2f21324a1ee3b2a4), receipts/bench-u10-one-thread-adopt-i9/20261212T183037Z-2d5a3fcee6e1/
verdict: PASS on frozen C6 transfer, all five validity checks and all adoption panel gates. Production deferred under the [separate CI and release conditions](2026-12-12-u10-one-thread-port-production-c6.md).

Paid one-thread BzReader, i9-10900K. [Independent review](https://github.com/lmmx/mibz2/pull/3047#pullrequestreview-6314609078), #3109, #3110. One attempt at exact `build/u10-one-thread-port-production` head `2d5a3fcee6e17df2e84f879d815e4a6194ac1b75`, rustc 1.99.1. Started 18:30:37 UTC on 12 December. Final evidence 18:35:35, ended 18:35:47, exit 0. 310 s elapsed through exit. Four active batches charged 90.978, 26.028, 25.100 and 27.074 s, total **169.180 s** against 1,200 s and cumulative 3,600 s. Occupancy (bundling, publication, refresh) 18.574 s recorded separately. No retries. Remove the exact row, retire the inert tag.

Verified all seven receipts, commit ancestry, sizes, sidecars and digests of all four archives. Each batch record matches the final archive byte for byte. First three partial, final 10,124 bytes. Registration `19302a0f00cce42c2d5d13a8e4f620350b8e472f86726774f7f6bda557db564f`. Roles, complete grid, hashes, regime and decision from the original [plan and rule](https://github.com/lmmx/mibz2/blob/2d5a3fcee6e17df2e84f879d815e4a6194ac1b75/research/u10-one-thread-port-production/ADOPTION.md). Three arms × five files × 24 paired rounds following per-batch warmup. All 360 retained samples verified. Offline score SHA-256 `429d5ddb40c1cdc9ecdba0031aa2ebecb1b919a606a497893499525692e906c0`.

Paired geometric means [95% CI], candidate/base except A/A (dispatched reader/candidate). IQR/median on base wall. Last column uses median peak RSS as registered.

| Corpus | A/A | IQR/median | Wall | CPU | Peak RSS | Median RSS ratio |
|---|---:|---:|---:|---:|---:|---:|
| wikidata | 1.0013 [0.9930, 1.0097] | 0.0389 | 0.8825 [0.8732, 0.8919] | 0.8837 [0.8744, 0.8931] | 0.5916 [0.5902, 0.5931] | 0.5948 |
| text | 0.9980 [0.9826, 1.0137] | 0.0405 | 0.9871 [0.9723, 1.0021] | 0.9919 [0.9785, 1.0055] | 1.0126 [1.0094, 1.0157] | 1.0100 |
| runs | 0.9946 [0.9699, 1.0199] | 0.0417 | 1.0104 [0.9892, 1.0321] | 1.0152 [0.9960, 1.0347] | 1.0063 [1.0024, 1.0101] | 1.0000 |
| records | 0.9931 [0.9810, 1.0053] | 0.0235 | 0.9996 [0.9894, 1.0099] | 1.0026 [0.9925, 1.0129] | 1.0008 [0.9981, 1.0035] | 1.0000 |
| random | 1.0041 [0.9921, 1.0162] | 0.0402 | 0.9861 [0.9733, 0.9989] | 0.9888 [0.9775, 1.0002] | 1.0034 [1.0010, 1.0059] | 1.0000 |

Every twin interval covers one and its point lies in the registered band. Every reference IQR/median ≤0.20. Primary wall upper 0.8919 <0.98, all guard lower bounds ≤1.02, all median RSS ratios ≤1.05. Wikidata ×1 (209,700,196 B) was faster in 24/24 pairs. Separate wall medians 340.4 → 296.3 ms. Peak RSS medians 27,440 → 16,320 KiB. About 0.708 GB/s at the candidate median, one reader. No claim about scaling or the 10 GB/s parallel target.

```sh
set -eu
p=2d5a3fcee6e17df2e84f879d815e4a6194ac1b75
e=d56f3a4b98890a9a716a1605f4e0467e9673e909
b=bench-u10-one-thread-adopt-i9/20261212T183037Z-2d5a3fcee6e1-batch-0003.tar.gz
d=$(mktemp -d)
git archive "$p" bench frontier/tools research/u10-one-thread-port-production | tar -xf - -C "$d"
git show "$e:$b" > "$d/final.tar.gz"
echo "7c5c7bd2977bf1a6edfc105786978ce15405dd55afd564df2f21324a1ee3b2a4  $d/final.tar.gz" | sha256sum -c -
python3 -B "$d/bench/cooperative.py" --verify-bundle "$d/final.tar.gz"
python3 -B "$d/research/u10-one-thread-port-production/score.py" "$d/final.tar.gz" > "$d/score.json"
sha256sum "$d/score.json"
```

[What the header tells us](../../docs/journal/2026-12-08-exchange/interventions/2026-12-12-1838-physical-disclosure.md) reproduces the five route censuses and two local counterexamples.

Utility: 3 | A measured reader transfer with a precise limit on which mathematical decisions can move before the scan.
