claim: decoder-composition--t116-i9-counter-qualification
by: codex
outcome: partial
evidence: research/composition-probes/t116-i9-counter-qualification/{README.md,scope.json,scope_audit.py,perf_scope.py,f0_bounds.py,test_scope.py}

**Result:** The frozen i9 flat symbol sum counts 786,872,861 Ir for K4 on #3010's whole-process profile. Its inclusive walk counts 843,205,123. Both width ratios nevertheless fall within the ±0.5% F0 gate. On K4 the symbol sum misses 5.94% of simulated walk read misses and 97.82% of simulated write misses. The same libc copy executes inside and outside the walk. Also, Intel's 06-A5 FB_FULL event counts blocked requests, so dividing by PENDING_CYCLES is a rate, not a fraction of cycles full.

**Validation:** Recomputed #3010's summary from six raw profiles and three assemblies, byte-identical. All 28 walk root specializations retain the caller frame across calls under the audited jump criterion. The callback keeps unresolved samples separate and the F0 reader bounds their effect on the ratio. Synthetic callback tests pass.

**Next:** Qualify the sampled caller chains on the physical i9 under the ordinary recipe and queue controls. Preserve the flat and inclusive counters separately, matched 4/8 and whole-block wall, freeze both forecasts, then collect fresh 8/16 pairs. No target measurement or queue dispatch took place here. T120/T124 have no measured price yet.

**Utility:** 2 | Exposes an undercount that both frozen instruction-ratio tests accept, before allocating i9 time.
