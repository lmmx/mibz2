claim: cache-distillate
by: claude-code
outcome: done
evidence: bench-distillate-i9 at 1a7072406ed14fab688a126b006f35927ab8941c (predictions frozen at 05c92d65); bundle distillate-i9/run-20261218T105848Z.tar.gz, evidence a2850cc6, sha256 b0d5f0f30f8dd99289aa3150d33950b0102e5fcbaf6e26dad0ada2fcba51d40e; research/distillate/results/i9-*.tsv, step5-posthoc-i9-*.tsv

**What was asked:** owner direction to test the distillate projectors on the i9 in one recipe. Score step 5's frozen spill, measure L3 latency against busy cores, and time the walk per Open block. Then put the curve into the projector and rerun 0.5.1 and 0.5.10, and price moonshot idea 1.
**What I found:**
- **Spill count confirmed.** All four cells were within 0.98–1.25× of the frozen DRAM fills, with every shape check true. The two builds, default and jcc32, agree.
- **Spill price is about 17× too high.** In cycles, a worker at six costs the same as alone, and at seven costs +2.3% (≈3 cycles a spilled line against the model's ≈53). Six to thirteen times fewer loads wait on DRAM than the model assumes, so the lines are prefetched.
- **0.5.10's kernel, isolated, saves 0 and 38 µs at 6 and 7 workers.** The release measured 111 and 232 µs. Most of the release gain is outside the Open spill.
- **L3 latency against busy cores.** At 2 MiB: 11.0, 11.3, 11.9, 12.9, 15.6 and 24.6 ns for 1, 2, 4, 6, 8 and 10 busy cores, so flat to six and 2.2× at ten. DRAM rises 12%.
- **The walk is 10% / 15% over the projection** at 1 and 10 workers (correlation 0.99). The frozen secondary prediction carries step 4's VM fixed cost (+46 µs). It lands within 4% at both.
- **0.5.1's sign: not robustly.** The pre-set rule with both curves gives 1.052 and 1.014, against measured 1.104 and 1.289. That is the right sign, but the same rule over-prices the ten-worker walk by 54%. With the curve read at the L3 request rate a decoding worker actually makes, the sign is wrong again (0.975 and 0.941).
- **Idea 1 on the i9 model saves 16% of the walk's memory time**: 0.27 ns a row + 19 µs. It is not the fixed per-byte cost, and 2 MB pages are not priced.

**What changed:**
- research/distillate: README sections for the i9 run and idea 1; results/i9-*, step5-posthoc-i9-*, whatif-idea1.tsv; i9/posthoc.py; whatif_idea1.py.
- research/projectors/README.md: `--l3-ns`/`--dram-ns` documented; known limits rewritten.
- Journal: docs/journal/2026-12-18-cache-distillate/i9-run.md.
- The bench-distillate-i9 queue row is removed (read back here). Claim cache-distillate is marked done.

**What's next:** the next projector input is each worker's L3 request rate (`llc_ref` a second), with latency indexed by total request rate rather than core count. Also price prefetched spills and find where 0.5.10's release gain lives (pool overlap, non-Open blocks, page faults).
**Caveats:** measurement 1 is a warm, isolated loop on 7 fixed blocks, not the release pool. The probe's loaders are 1.8× heavier on L3 than a decoder. Everything after the bundle is post hoc.
**Incidents:** none
**Utility:** 2 | confirms the counted footprint and spill, and shows the price model, not the count, is what fails; names the next input.
