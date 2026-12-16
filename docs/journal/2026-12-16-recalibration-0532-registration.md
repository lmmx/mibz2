# Worker-count recalibration for the 0.5.32 candidate

The 0.5.32 candidate is master `631ac4bf1da8` (the merge of #3577; `src/`, `Cargo.toml` and `Cargo.lock` equal to every later master head that changes only research, bench and frontier files). The base for the subsequent §3.5 preflight is `v0.5.31` (`020a96d397ab`). It contains one default-path change since 0.5.31: the reviewed #3491 candidate (independent B5 reviews 6376703959 and 6376940869) in the worker's output stage, direct-page spelling with packed `u16` evacuation, a bounds-free chase and an AVX2 slot8 kernel, and an 8 KiB local fused RLE1 + CRC settlement of the freshly spelled bytes, behind the existing eligibility checks with the stock path as the fallback. Its whole-output screen (Wikidata x4, 10 unrestricted threads, API 0.9307, wall 0.956, CPU 0.936 against 0.5.31) and the integrated comparison of the candidate against 0.5.31 (API 0.9363, wall 0.9595, CPU 0.938, both on the direct route; `2026-12-16-direct-spell-port-x4-readback.md`) are the cost evidence.

Run `bench-recalibrate-0532` from `bench/recalibrate-0532`. The recipe verifies its decoder, Cargo files and `.github/ci_scope.py` against the pin.

## Why the sweep is required

The release changes what a worker costs: the work per block in the output stage (spelling, evacuation and settlement) and the CPU per output byte (0.94 of 0.5.31 at the measured cell), so §5c.1's first trigger applies even though the routes and admission counts are unchanged. The integrated x4 comparison measured the candidate against 0.5.31 at the shipped trim; it is not the worker-count sweep.

## Frozen design

The 0.5.31 design is reused unchanged (`2026-12-16-recalibration-0531-registration.md`, and through it the 0.5.30 and earlier designs): pinned grid 4, 6, 8, 10; unpinned grid 4, 6, 8, 10, 12, 16, 20; Wikidata x4, text and random; twelve paired rounds; the same placements, settles, guards and memory gate; each placement one Holm family at alpha 0.025; and the in-memory dispatch family scored by `bench/two_arm.py`. Only the recipe name, output directory and decoder pin change. `tests/recalibrate_arms.rs` is carried unchanged.

Nothing about the rule moves: an ADOPT is recorded (C2) and needs its C6 review and then the §3.5 preflight on the retuned pin; a VOID family is repaired under the existing rule. The objective metric remains the fully paid complete `decode_parallel` return on Wikidata x4; other corpora are guards.

## Prediction, recorded before the data

Per-block cost fell by about 6% with unchanged memory traffic and unchanged admission, so the best counts should not move: the 0.5.31 sweep found no neighbouring count winning Wikidata x4 and the candidate is uniformly cheaper per worker. The likeliest finding is no adoption in any family. No MONODROMY contention-model prediction is computed (§5c.3); that is recorded as not run, not as agreement.
