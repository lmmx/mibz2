# input-window-rss-trim: gates 1 and 2 on the rebased head

Date: 2026-11-29
Claim: `input-window-rss-trim`. Branch `build/input-window-rss-trim-v2` is the preserved prototype `d72a1b96` cherry-picked unchanged onto master `8904c6a9` (v0.5.20 plus the changelog). The four owned files on master are byte-identical to the prototype's base `b4135e21`, so the pick is exact. Prior: `2026-11-28-input-window-rss-trim-preview.md`, `2026-11-28-opencells-rss-heap-census.md`.

## Gate 1 (exactness and safety): PASS except Miri, which is left to CI

- `cargo fmt --all --check` passes. `cargo clippy --all-targets -- -D warnings` passes on default, `forward-anchor-lanes` and `trace`.
- `cargo test --release`: 217 unit tests pass (2 ignored), and so do all integration suites. That includes the new `read_source_pre_growth_compaction_bounds_capacity`, `incompressible_900k_straddling_512k_chunks_and_multistream`, `channel_source_pre_growth_compaction_bounds_capacity` and `miri_scanner_lookahead_doubles_on_oversized_block`, plus `trace::tests::*`.
- Zero new `unsafe`.
- Miri was not run locally: this VM's stable 1.99.1 toolchain has no `miri` component. The PR's Miri job is the record for gate 1's Miri clause.
- Parity: all 560 paired runs (below) have a SHA-256 equal to `bzip2 -dc` (C libbzip2) on all 7 corpora at 1T and 8T, for all 4 binaries.

## Gate 2 (local paired VM gate): PASS

Setup: a 4-vCPU Xeon @ 2.10 GHz VM. There are 10 alternating rounds per matrix, and the order is reversed on odd rounds. Each run is a fresh `ab child` process: 1T is `mibz2-workers-lazy` pinned to CPU 1, and 8T is `mibz2` unpinned. Binaries were built with `CARGO_PROFILE_RELEASE_LTO=thin`. The control is master `8904c6a9` and the candidate is `7997b311`. JCC-32B adds `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp`. Corpora: `wikidata-x4` is `bench/wikidata.json`'s corpus (SHA-256 checked) concatenated 4 times; the others come from `ab gen DIR 16`. Ratios are paired geometric means of cand/ctrl with 95% Student-t intervals (df = 9). RSS is `ru_maxrss`.

| Bar (frozen) | base | JCC-32B |
|---|---:|---:|
| `wikidata-x4` 1W peak RSS <= 0.50x | **0.4698** [0.454, 0.487] (34.37 -> 16.52 MiB) | **0.4482** [0.432, 0.465] (38.30 -> 16.55 MiB) |
| `wikidata-x4` 8W peak RSS <= 0.75x | **0.6674** [0.661, 0.674] (64.30 -> 42.88 MiB) | **0.6627** [0.656, 0.670] (64.53 -> 42.41 MiB) |
| any CPU `t_ci95_lo > 1.020` (28 cells) | none | none |

The 1W ratio is weaker than the preview's 0.386x. The candidate's floor is about 16.5 MiB here against about 13.3 MiB there, but the bar is still cleared at the upper CI bound. The VM is noisier than the preview's (CPU intervals of about ±5-10% on the small corpora), so "no regression" here means no interval lies wholly above +2%. It is not a tight neutrality claim. The physical i9 run (gate 3) is the wall-time judge.

### base (`ctrl_base` 4504b786 vs `cand_base` d6751fc9)

| cell | n | ctrl CPU | cand CPU | CPU GM [95% CI] | wall GM | ctrl RSS | cand RSS | RSS GM [95% CI] |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `onebyte/1T` | 10 | 0.429s | 0.419s | `0.9381 [0.847, 1.039]` | `0.9313` | 96.63M | 92.05M | `0.9526 [0.952, 0.954]` |
| `onebyte/8T` | 10 | 0.450s | 0.432s | `0.9806 [0.886, 1.085]` | `0.9924` | 99.93M | 94.04M | `0.9531 [0.918, 0.990]` |
| `pattern/1T` | 10 | 0.559s | 0.538s | `0.9364 [0.811, 1.081]` | `0.9324` | 15.69M | 15.68M | `0.9991 [0.994, 1.005]` |
| `pattern/8T` | 10 | 0.708s | 0.676s | `0.9581 [0.859, 1.069]` | `0.9438` | 73.47M | 72.80M | `0.9959 [0.987, 1.005]` |
| `random/1T` | 10 | 0.760s | 0.690s | `0.9122 [0.843, 0.987]` | `0.9210` | 44.22M | 26.49M | `0.5977 [0.582, 0.614]` |
| `random/8T` | 10 | 0.785s | 0.782s | `0.9658 [0.908, 1.027]` | `0.9993` | 99.66M | 91.85M | `0.9183 [0.892, 0.946]` |
| `records/1T` | 10 | 0.801s | 0.780s | `0.9290 [0.855, 1.009]` | `0.9265` | 44.64M | 27.23M | `0.6021 [0.593, 0.611]` |
| `records/8T` | 10 | 0.911s | 0.881s | `0.9700 [0.923, 1.019]` | `0.9601` | 107.05M | 91.11M | `0.8642 [0.821, 0.909]` |
| `runs/1T` | 10 | 0.221s | 0.219s | `1.0267 [0.908, 1.161]` | `1.0540` | 58.99M | 54.66M | `0.9256 [0.921, 0.930]` |
| `runs/8T` | 10 | 0.239s | 0.234s | `0.9396 [0.853, 1.035]` | `0.9574` | 59.53M | 52.68M | `0.8851 [0.884, 0.886]` |
| `text/1T` | 10 | 0.555s | 0.541s | `1.0029 [0.923, 1.089]` | `0.9971` | 35.89M | 25.65M | `0.7170 [0.701, 0.733]` |
| `text/8T` | 10 | 0.697s | 0.667s | `0.9587 [0.923, 0.996]` | `0.9943` | 117.19M | 96.84M | `0.8244 [0.802, 0.847]` |
| `wikidata-x4/1T` | 10 | 5.700s | 5.962s | `1.0242 [0.980, 1.071]` | `1.0231` | 34.37M | 16.52M | `0.4698 [0.454, 0.487]` |
| `wikidata-x4/8T` | 10 | 6.299s | 6.546s | `1.0027 [0.957, 1.051]` | `1.0008` | 64.30M | 42.88M | `0.6674 [0.661, 0.674]` |
CPU regressions (t_ci95_lo > 1.020): none

### JCC-32B (`ctrl_jcc` 3e489c87 vs `cand_jcc` 4609f236)

| cell | n | ctrl CPU | cand CPU | CPU GM [95% CI] | wall GM | ctrl RSS | cand RSS | RSS GM [95% CI] |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| `onebyte/1T` | 10 | 0.408s | 0.396s | `0.9745 [0.881, 1.078]` | `0.9789` | 96.68M | 92.08M | `0.9522 [0.952, 0.953]` |
| `onebyte/8T` | 10 | 0.421s | 0.430s | `0.9866 [0.910, 1.070]` | `0.9908` | 100.12M | 95.23M | `0.9610 [0.944, 0.978]` |
| `pattern/1T` | 10 | 0.511s | 0.519s | `0.9884 [0.950, 1.029]` | `0.9867` | 15.68M | 15.69M | `1.0011 [0.996, 1.006]` |
| `pattern/8T` | 10 | 0.631s | 0.640s | `1.0045 [0.930, 1.084]` | `0.9935` | 73.00M | 73.53M | `1.0030 [0.996, 1.010]` |
| `random/1T` | 10 | 0.677s | 0.656s | `0.9725 [0.926, 1.021]` | `0.9642` | 44.32M | 26.88M | `0.5979 [0.591, 0.605]` |
| `random/8T` | 10 | 0.737s | 0.748s | `1.0209 [0.971, 1.073]` | `1.0455` | 99.07M | 89.62M | `0.8800 [0.850, 0.911]` |
| `records/1T` | 10 | 0.784s | 0.783s | `1.0307 [0.956, 1.112]` | `1.0316` | 44.65M | 27.29M | `0.6063 [0.595, 0.618]` |
| `records/8T` | 10 | 0.878s | 0.846s | `0.9527 [0.909, 0.998]` | `0.9375` | 105.95M | 88.75M | `0.8398 [0.817, 0.863]` |
| `runs/1T` | 10 | 0.221s | 0.216s | `0.9470 [0.860, 1.042]` | `0.9541` | 59.02M | 54.78M | `0.9282 [0.927, 0.929]` |
| `runs/8T` | 10 | 0.228s | 0.223s | `0.9914 [0.870, 1.130]` | `0.9891` | 59.55M | 52.81M | `0.8867 [0.885, 0.888]` |
| `text/1T` | 10 | 0.518s | 0.516s | `1.0011 [0.955, 1.050]` | `0.9998` | 35.97M | 25.29M | `0.7025 [0.694, 0.711]` |
| `text/8T` | 10 | 0.653s | 0.641s | `0.9897 [0.938, 1.045]` | `1.0061` | 116.92M | 99.26M | `0.8274 [0.796, 0.860]` |
| `wikidata-x4/1T` | 10 | 5.629s | 5.705s | `1.0062 [0.971, 1.042]` | `1.0109` | 38.30M | 16.55M | `0.4482 [0.432, 0.465]` |
| `wikidata-x4/8T` | 10 | 5.983s | 5.939s | `1.0012 [0.975, 1.028]` | `1.0098` | 64.53M | 42.41M | `0.6627 [0.656, 0.670]` |
CPU regressions (t_ci95_lo > 1.020): none

## Next

Gate 3 is a physical i9-10900K C6 adoption run (`n >= 16` paired rounds, wikidata at 1/6/8/10/12T plus the 6 guard corpora at 1/8T, with the peak RSS and wall bars in the claim). It needs a frozen recipe, reviewed by a different agent before it is queued. The PR stays unmerged until that verdict returns.
