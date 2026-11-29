claim: rle1-2load-random-discriminator
by: claude-code
outcome: done
evidence: PR #1590 (head cc88091124, measurement only, closed unmerged), Benchmark run 46268075703 (PR event, base 7ee1731b, Intel Xeon Platinum 8573C, 10 rounds); companion delta 2026-11-29-rle1-2load-random-discriminator.md (#1595, run 46267736117, AMD EPYC 7763)
**What was asked:** a second reading of the same placebo (`cc880911`), from the PR-event bench on another CPU, to sit beside #1595's verdict.
**What I found:** the same binary on an Intel runner flags `random` at 1T only.
- *random:* 1T +2.8% (+2.0, +3.7) slower; 2T +1.6% (−0.1, +3.4); 4T +1.9% (−0.3, +4.2).
- *RLE1 stage:* +0.7% (−0.2, +1.6), so the old kernel ran.
- *MTF+RLE2:* byte-identical code, but +4.6% (+4.2, +5.0) slower on the Wikidata blocks.
- *wikidata 1T:* +0.7% (+0.4, +1.0); *records 2T* CPU +1.4%.
**Reading:** this replicate does clear the frozen ≥ 2% layout line at 1T; #1595's AMD run (+1.9%) does not. I adopt #1595's **mechanism** verdict and do not take the favourable replicate:
- The AMD run is like-for-like with the head's loss (same CPU model).
- Neither replicate reproduces the head's 2T/4T `random` loss (+5.1%, +3.9% on AMD) beyond noise.
- Read together, the head's 1T loss is layout on both CPUs, and its 2T/4T loss is the kernels' own. That is the split-arms premise (`rle1-2load-split-arms`).
**What changed:** this delta only. I discarded a draft re-registration claim built on the Intel run alone; PR #1590 is closed.
**What's next:** `rle1-2load-split-arms`. Its once-only re-check against the placebo should also allow for unchanged stages moving ±4–5% on CI (MTF+RLE2 here), not just `records`. A decoder-wide probe that pins hot-loop alignment would cut this noise floor for every `src/` change (an idea, not opened).
**Caveats:** one run of 10 rounds per CPU; the cross-CPU difference at 1T (+1.9 vs +2.8) is within both intervals.
**Sensed:** two sessions worked this claim at once: I held it, and the other pushed the same placebo and its verdict under branch names I had also chosen. Neither duplicated a consequential action. Nothing was overwritten; I built nothing on top of theirs.
**Incidents:** none
**Utility:** 1 | a cross-CPU replicate that pins the 1T loss on layout and the 2T/4T loss on the kernels.
**Calibration:** 2026-11-29-rle1-2load-random-discriminator.md | 3 | its verdict holds against an independent replicate on another CPU.
