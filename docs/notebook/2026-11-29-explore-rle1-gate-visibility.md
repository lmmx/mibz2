# What the CI wall gate can see of the RLE1 2-load filter: text yes, runs and onebyte no

**In one line:** the preserved prototype (`origin/build/rle1-2load-filter`, `e82a7785`, `src/rle.rs` only) was dropped onto master (`7ee1731b`) and A/B'd **end to end**, the way CI's wall table measures (`ab child mibz2 T FILE`: `BzReader`, drain, hash). At one thread it is **`text` −3.8% (−5.2, −2.2), −4.6% (−7.0, −1.9) and −4.1% (−6.5, −1.5)** on three independent batches, the last with both arms JCC-32B aligned, but only **`runs` −1.7% / −1.9%** and **`onebyte` −1.2% / −2.0%**, with every interval including zero. Those are 3–5× below the claim's projections (runs −7.0..−9.0%, onebyte −4.8..−5.7% "1W"). So of `rle1-2load-filter-build`'s two stop-test routes to a measurable win (≥1.5% on `text`, or ≥5% on `runs`/`onebyte`), the `runs`/`onebyte` route does not exist end to end on this VM. `text`, a primary corpus, is the only route. No regressions anywhere.

Explore claim, 29 November 2026. It tries to falsify the value case of the top build claim, `rle1-2load-filter-build`, whose holder (a sibling session) decides what to do with it. Its claim file is not edited here.

## Method

- **Machine:** 4-vCPU Intel Xeon @ 2.30 GHz VM, AVX2/BMI2/PCLMULQDQ, no PMU. It is the same class as the original dissection's VM, not CI's AMD EPYC 7763 and not the i9.
- **Corpora:** `ab gen` at its default scale, so 2× CI's sizes (text 31.2 MB, runs 20.0 MB, onebyte 40 MB out). The same generators and libbzip2 −9.
- **Builds:** `base` is master `7ee1731b` (`ab` example, release). `head` is the same tree with `src/rle.rs` replaced by `e82a7785`'s. `src/rle.rs` on master is byte-identical to the prototype's parent (`63cfc924`). `base2` is a byte-copy of `base`'s binary, an A/A control. The prototype's `rle` unit tests pass on master.
- **Protocol:** `abloop.sh`. Each round runs every corpus with all three binaries, the order rotating over three permutations. 1T is pinned to CPU 1; 2T to CPUs 0,2; 4T to 0–3. `an.py` reports the geometric mean of the paired ratios with a 4,000-resample bootstrap 95% interval. The raw walls are in this note's directory.

## Results (head over base; A/A in brackets)

| corpus | 1T batch A (n=30) | 1T batch B (n=40) | 1T JCC-32B (n=40) | 2T (n=20) | 4T (n=20) |
|---|--:|--:|--:|--:|--:|
| `text` | **−3.84% (−5.22, −2.22)** [+0.35%] | **−4.55% (−6.96, −1.86)** [+1.56%] | **−4.10% (−6.47, −1.49)** [−0.24%] | −0.07% (−3.65, +4.20) [+4.31% flagged] | −3.43% (−7.36, +1.06) [+1.04%] |
| `runs` | −1.72% (−5.47, +2.42) [+0.01%] | −1.87% (−6.39, +3.04) [−0.15%] | −0.96% (−4.77, +3.24) [−1.34%] | −4.76% (−7.51, −1.58) [−0.73%] | −4.15% (−7.96, −0.22) [−2.39%] |
| `onebyte` | −1.18% (−3.85, +1.79) [+0.48%] | −2.02% (−4.47, +0.63) [+0.29%] | −1.95% (−3.46, −0.40) [−0.32%] | −6.51% (−10.74, −2.13) [−1.09%] | −0.09% (−4.65, +5.52) [+2.02%] |
| `records` | – | **−2.90% (−4.28, −1.51)** [−0.85%] | **−2.03% (−4.11, −0.19)** [−0.75%] | – | – |
| `random` | – | −1.15% (−2.73, +0.37) [+0.26%] | – | – | – |
| `pattern` | +0.03% (−2.63, +3.70) [+0.99%] | – | – | – | – |

The JCC-32B column rebuilds both arms with `-C llvm-args=-x86-align-branch-boundary=32 -C llvm-args=-x86-align-branch=fused+jcc+jmp` (DECODER.md's alignment control). A byte-copy A/A cannot catch a layout shift between two different builds; this can. The `text` gain survives it, so it is not an alignment artefact.

**`records` is unexplained.** The dissection puts `A9` at 0.68% of `records`' 1W (2 runs a pass), yet head is 2–3% faster end to end under both codegens. One candidate is the out-of-place `unrle` path (`lib.rs` `finish`, `rle::unrle`), which `U2` also replaces and which the dissection's `A9` may not count: the shipped `unrle_avx2`'s `resize`/`extend_from_slice`. This was not checked. It is a secondary corpus and in head's favour, but it means the end-to-end effect is not just the in-place `A9` the claim priced.

The 2T/4T cells are noisy on this VM: the A/A flags +4.3% on `text` at 2T. Read them only as showing no primary loss, not as gains.

## Why runs and onebyte shrink end to end

`phases` (master, 1T, same corpora) puts RLE1 at 26% of `runs`' stage sum and 67% of `onebyte`'s. The dissection's "1W" is a decode-only `CLOCK_THREAD_CPUTIME_ID` figure of that kind, and its `A9` includes the CRC: its `runs` share, 48–54%, matches `phases`' RLE1 + CRC, 54%. But the end-to-end wall is much larger than the stage sum on run-heavy data. On `runs`, the stage sum is 0.64 c/B (about 5.6 ms) against a 15–16 ms `ab` wall. The difference is copy-out to the reader, the harness's hash and first-touch of the output; the `ab` hash is identical across arms. So RLE1 is ≈10% of what the gate times on `runs`. On `onebyte` the RLE1 stage is mostly the run *fill*, and the claim deliberately keeps shipped `copy_within` + `fill` inside `unrle_in_place` (its point 3). The new `find_runs` and `unrle_avx2` touch only a small part of it there. CI's own wall table shows the same dilution: `runs` 1T 848 MB/s and `onebyte` 1,055 MB/s there, against `phases`-style multi-GB/s stage sums.

## What it means for the claim (for its holder; not an edit)

- **The value case is `text` (primary), plus an unexplained `records` gain.** The predicted "−2.3..−2.6% total 1W" on `text` is, if anything, conservative end to end here (−3.8..−4.6%). CI's 1T `text` wall half-width is about ±0.85% (#1505's bench, typical). Clearing the stop test's ≥1.5% needs a VM→EPYC transfer of at least ~0.35–0.4×. For a worker-ALU lever the ledger's VM→i9 median is 0.45×, and VM→EPYC is unmeasured for this mechanism. Zen 3's cheap `vzeroupper` and FSRM `memcpy` are exactly what `U2` removes, so the transfer could be lower than on Intel. The CI run on the PR is the test.
- **Do not count on the `runs`/`onebyte` ≥5% route.** End to end it is ≈1–2% here. The stop test's "measurable win" leg then rests on `text` alone. If CI's `text` 1T comes in under 1.5%, the frozen rule says STOP even though the kernel is faster. That is the rule working, not a reason to move it (C2).
- **Not shown:** CI EPYC or i9 behaviour, wikidata (not generated locally), or the stage-level cause split. The prototype was not reviewed for B5 here.
